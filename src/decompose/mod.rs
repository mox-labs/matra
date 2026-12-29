//! Reading port. A reader turns one format's bytes into blocks, each
//! with its span in the analysed text, and lists what it skipped.
//!
//! This module holds the [`Decomposer`] trait and what a reader returns,
//! [`Read`] and its [`ReadBlock`]s, a paragraph's text given whole or as
//! [`TextPiece`]s, built through their constructors so the block
//! vocabulary can grow without breaking a reader. The readers
//! matra ships live in submodules (markdown.rs, plain.rs, blocks.rs) and
//! are registered by the composition root; a reader of your own reaches
//! the pipeline through `Engine::with_reader`.

pub(crate) mod blocks;
pub(crate) mod markdown;
pub(crate) mod plain;

use crate::domain::{self, Format, ParagraphKind, Skipped, Span};

/// A reader: one format's bytes in, the document's headings and
/// paragraphs out, each with where it lies in the analysed text.
///
/// The engine looks up the reader registered for the input's
/// [`Format`], hands it the input's bytes, builds the section tree from
/// the blocks it returns, and parses each paragraph that is not a quote.
///
/// # What `decompose` returns
///
/// A [`Read`]: the blocks in document order, and the constructs the
/// reader saw and did not analyse (a table, a code block) as
/// [`Skipped`] values in document order.
///
/// - The analysed text is `input` decoded as UTF-8, unless the reader
///   names another with [`Read::with_text`]: the text it extracted from a
///   binary format, or a text it assembled. Every span points into the
///   analysed text, in UTF-8 bytes.
/// - Every span lies within the analysed text, starts at or before its
///   end, and falls on character boundaries.
/// - Blocks are in document order, and no two spans among the blocks and
///   the skipped constructs overlap.
/// - A heading's level is 1 or more. Its text is what the heading says,
///   markers dropped; its span covers the heading, markers included.
/// - The blocks' texts together, headings and paragraphs, are no longer
///   than [`domain::limits::MAX_INPUT_BYTES`]: the text read from an
///   input is held to the same cap as the input. A reader that decodes
///   can reach it from an input under the cap, as the markdown reader
///   does on text made largely of character references that decode to
///   more bytes than they take, and the document fails as it does for
///   any reader.
/// - A paragraph's text is the analysed text at its span, byte for byte
///   ([`ReadBlock::paragraph`]), or is put together from pieces that
///   each say where they came from ([`ReadBlock::assembled`], which
///   states what holds of them), for a reader that drops markup or
///   decodes entities.
///
/// The engine checks every rule above before a block reaches a
/// [`domain::Document`], and fails the document when one breaks: text
/// over the cap with [`domain::Error::InputTooLarge`], its `what`
/// `input`, and anything else with [`domain::Error::ParseFailed`], its
/// `reason` naming the check (`block_span_invalid`, `block_span_order`,
/// `heading_level` or `paragraph_text_mismatch`) and its `cause` the
/// block. A conforming reader is one whose output passes those checks on
/// every input it accepts.
///
/// # Errors
///
/// A reader of a text syntax is total: malformed markup is read as best
/// it can be. A failure is an `Err`, never a panic:
///
/// - [`domain::Error::UnsupportedFormat`] with `format` `None` when the
///   bytes are not text the reader reads (not UTF-8, for a text format).
/// - [`domain::Error::InvalidInput`] when the input does not have the
///   shape its format names (block input that is not a block array),
///   with a `reason` naming the check.
/// - [`domain::Error::ParseFailed`], with `reason` `None`, when the
///   reader cannot read input of its format (a PDF its extractor
///   cannot open).
///
/// A reader does no I/O of its own: the bytes are already read.
///
/// # Threads
///
/// `Send`, because an engine holds its readers and moves to a worker
/// thread.
pub trait Decomposer: Send {
    /// Read `input` into blocks and skipped constructs, satisfying the
    /// contract above.
    fn decompose(&self, input: &[u8]) -> domain::Result<Read>;

    /// Who this reader is, as the parser reports itself
    /// ([`domain::Identity`]): its name, and the model it runs with that
    /// model's digest and licence where it has one. The engine records it
    /// in the `provenance.reader` of every document the reader read. Two
    /// readers that read the same input differently must not report the
    /// same identity, so a reader of your own with no model puts its
    /// version in its name; matra's readers are versioned by
    /// `provenance.matra`.
    fn identity(&self) -> domain::Identity;
}

/// What a reader produces from one input: built with [`Read::new`], and
/// [`Read::with_text`] when the analysed text is not the input itself.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Read {
    /// The analysed text, when it is not the input itself. `None` means
    /// the input, decoded as UTF-8, is the analysed text.
    pub(crate) text: Option<String>,
    /// Headings and paragraphs, in document order.
    pub(crate) blocks: Vec<ReadBlock>,
    /// What the reader saw and did not analyse, in document order.
    pub(crate) skipped: Vec<Skipped>,
}

impl Read {
    /// The headings and paragraphs of an input, in document order, and
    /// the constructs the reader skipped, in document order. Every span
    /// points into the input decoded as UTF-8, unless
    /// [`Read::with_text`] names another analysed text.
    ///
    /// ```
    /// use matra::decompose::{Read, ReadBlock};
    /// use matra::domain::{ParagraphKind, Span};
    /// let read = Read::new(
    ///     vec![
    ///         ReadBlock::heading(1, "Notes", Span::new(0, 7)),
    ///         ReadBlock::paragraph(ParagraphKind::Paragraph, "The river rose.", Span::new(9, 24)),
    ///     ],
    ///     Vec::new(),
    /// );
    /// ```
    pub fn new(blocks: Vec<ReadBlock>, skipped: Vec<Skipped>) -> Read {
        Read {
            text: None,
            blocks,
            skipped,
        }
    }

    /// The same read, with `text` as the analysed text: what the reader
    /// extracted from a format that is not text, or assembled. Every span
    /// then points into `text`, and the document's provenance records its
    /// length and digest.
    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Read {
        self.text = Some(text.into());
        self
    }

    /// The length in bytes of the blocks' texts together, headings and
    /// paragraphs: what the engine holds to the input cap.
    pub(crate) fn text_len(&self) -> usize {
        self.blocks
            .iter()
            .map(|block| match &block.0 {
                BlockKind::Heading { text, .. } | BlockKind::Paragraph { text, .. } => text.len(),
            })
            .sum()
    }
}

/// One heading or paragraph a reader emits: built with
/// [`ReadBlock::heading`], [`ReadBlock::paragraph`] or
/// [`ReadBlock::assembled`], and opaque, so a new kind of block is an
/// additive change.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ReadBlock(pub(crate) BlockKind);

/// What a [`ReadBlock`] holds. Crate-private, so the vocabulary and how a
/// paragraph's map is held can change.
#[derive(Debug, Clone)]
pub(crate) enum BlockKind {
    /// A heading, which opens a section.
    Heading {
        /// 1 or more.
        level: usize,
        /// The heading's text, normalized.
        text: String,
        /// The heading in the analysed text, markers included.
        span: Span,
    },
    /// A paragraph of prose, a quote or a list item's text.
    Paragraph {
        /// The kind of block it was read from.
        kind: ParagraphKind,
        /// The text the parser reads.
        text: String,
        /// The paragraph in the analysed text.
        span: Span,
        /// How offsets in `text` map back to the analysed text.
        map: TextMap,
    },
}

impl ReadBlock {
    /// A heading at `level` (1 for a top-level heading) saying `text`,
    /// lying at `span` in the analysed text, markers included. A heading
    /// opens a section; its text is not parsed.
    pub fn heading(level: usize, text: impl Into<String>, span: Span) -> ReadBlock {
        ReadBlock(BlockKind::Heading {
            level,
            text: text.into(),
            span,
        })
    }

    /// A paragraph of `kind` whose text is `text`, the analysed text at
    /// `span` byte for byte. The parser reads `text`, and the engine maps
    /// each token's span from it into the analysed text. A
    /// [`ParagraphKind::Quote`] is kept and not parsed.
    pub fn paragraph(kind: ParagraphKind, text: impl Into<String>, span: Span) -> ReadBlock {
        ReadBlock::assembled(kind, span, [TextPiece::verbatim(text, span)])
    }

    /// A paragraph of `kind` lying at `span`, markup included, whose text
    /// is the texts of `pieces` joined in order: for a reader whose
    /// paragraph is not a slice of the analysed text, because it drops
    /// markup or decodes entities. The parser reads the joined text, and
    /// the engine maps each token's span back through the pieces, exactly
    /// in a [`TextPiece::verbatim`] piece and to the whole of its `from`
    /// in a [`TextPiece::whole`] one.
    ///
    /// Of the pieces, in order:
    ///
    /// - Each `from` is a span of the analysed text: in order, inside the
    ///   text, on character boundaries.
    /// - Each `from` lies within `span`, and starts at or after the end of
    ///   the one before it. Pieces follow the source, so a token's span
    ///   never runs backwards.
    /// - A verbatim piece's text is the analysed text at `from`, byte for
    ///   byte.
    /// - A whole piece with text stands for at least one byte, so no token
    ///   has a span that covers nothing.
    /// - A piece with no text adds nothing to the paragraph, and the rules
    ///   above hold for it all the same. No pieces, or none with text, is
    ///   an empty paragraph.
    ///
    /// Nothing is checked here. The engine checks every rule when the
    /// reader returns, and fails the document with
    /// [`domain::Error::ParseFailed`], its `reason`
    /// `paragraph_text_mismatch` and its `cause` the piece's `from`.
    ///
    /// ```
    /// use matra::decompose::{ReadBlock, TextPiece};
    /// use matra::domain::{ParagraphKind, Span};
    /// // The analysed text is `<p>Wind &amp; <b>rain</b></p>`.
    /// let block = ReadBlock::assembled(
    ///     ParagraphKind::Paragraph,
    ///     Span::new(0, 29),
    ///     [
    ///         TextPiece::verbatim("Wind ", Span::new(3, 8)),
    ///         TextPiece::whole("&", Span::new(8, 13)),
    ///         TextPiece::verbatim(" ", Span::new(13, 14)),
    ///         TextPiece::verbatim("rain", Span::new(17, 21)),
    ///     ],
    /// );
    /// ```
    pub fn assembled(
        kind: ParagraphKind,
        span: Span,
        pieces: impl IntoIterator<Item = TextPiece>,
    ) -> ReadBlock {
        let mut text = String::new();
        let pieces = pieces
            .into_iter()
            .map(|piece| {
                let text_start = text.len();
                text.push_str(&piece.text);
                Piece {
                    text_start,
                    len: piece.text.len(),
                    source: piece.from,
                    verbatim: piece.verbatim,
                }
            })
            .collect();
        ReadBlock(BlockKind::Paragraph {
            kind,
            text,
            span,
            map: TextMap {
                origin: span.byte_start,
                pieces,
            },
        })
    }

    /// The block's span, to adjust in place.
    pub(crate) fn span_mut(&mut self) -> &mut Span {
        match &mut self.0 {
            BlockKind::Heading { span, .. } | BlockKind::Paragraph { span, .. } => span,
        }
    }

    /// The block's span.
    pub(crate) fn span(&self) -> Span {
        match &self.0 {
            BlockKind::Heading { span, .. } | BlockKind::Paragraph { span, .. } => *span,
        }
    }
}

/// One piece of a paragraph's text and where it came from in the analysed
/// text, for [`ReadBlock::assembled`].
#[derive(Debug, Clone)]
pub struct TextPiece {
    text: String,
    from: Span,
    verbatim: bool,
}

impl TextPiece {
    /// `text`, which is the analysed text at `from`, byte for byte. A
    /// token inside it lands on its own bytes.
    pub fn verbatim(text: impl Into<String>, from: Span) -> TextPiece {
        TextPiece {
            text: text.into(),
            from,
            verbatim: true,
        }
    }

    /// `text`, which stands for all of `from`: the character an entity
    /// names, a space for a line break or a tag. A token that touches it
    /// covers the whole of `from`.
    pub fn whole(text: impl Into<String>, from: Span) -> TextPiece {
        TextPiece {
            text: text.into(),
            from,
            verbatim: false,
        }
    }
}

/// The text of `input`, for a reader of a text format: bytes that are
/// not UTF-8 are not text it reads, and fail as an unsupported format
/// rather than as a read error, since nothing went wrong reading them.
pub(crate) fn text_of(input: &[u8]) -> domain::Result<&str> {
    std::str::from_utf8(input).map_err(|_| domain::Error::UnsupportedFormat {
        format: None,
        feature: None,
    })
}

/// Format-indexed table of readers. Lookup is the partial step; which
/// formats an engine reads is a question asked of a value, and a miss is
/// `Error::UnsupportedFormat`. Population happens in the composition
/// root, the only place that names the adapters, and through
/// `Engine::with_reader`.
///
/// Backed by a `Vec` keyed on [`Format`] equality. The table holds a
/// handful of entries, so a linear lookup is not a cost worth a `Hash`
/// bound on a `#[non_exhaustive]` enum.
#[derive(Default)]
pub(crate) struct Decomposers {
    entries: Vec<(Format, Box<dyn Decomposer>)>,
}

impl Decomposers {
    /// An empty table: every format is unsupported.
    pub(crate) fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Register `decomposer` for `format`, replacing any existing entry
    /// for that format.
    #[must_use]
    pub(crate) fn with(mut self, format: Format, decomposer: Box<dyn Decomposer>) -> Self {
        if let Some(slot) = self.entries.iter_mut().find(|(f, _)| *f == format) {
            slot.1 = decomposer;
        } else {
            self.entries.push((format, decomposer));
        }
        self
    }

    /// The reader registered for `format`, if any.
    pub(crate) fn get(&self, format: &Format) -> Option<&dyn Decomposer> {
        self.entries
            .iter()
            .find(|(f, _)| f == format)
            .map(|(_, d)| d.as_ref())
    }
}

/// How a block's text maps back to the analysed text.
///
/// The text a reader hands the parser is not always a slice of the
/// analysed text: a markdown paragraph drops its inline markup and
/// decodes entities. The map records, for each piece of the text, where
/// it came from. A verbatim piece maps byte for byte; an opaque piece (a
/// decoded entity, a line break that became `\n`) maps as a whole, so an
/// offset inside it maps to its start or its end. A span mapped through
/// it is exact for verbatim text and widens to whole pieces otherwise,
/// never to a position the text did not come from.
#[derive(Debug, Clone)]
pub(crate) struct TextMap {
    /// Where an empty text maps: the block's own start.
    origin: usize,
    /// Pieces in text order, contiguous and covering the whole text.
    pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Copy)]
struct Piece {
    /// Where the piece starts in the text.
    text_start: usize,
    /// Its length in the text.
    len: usize,
    /// Where it came from in the analysed text.
    source: Span,
    /// Whether the text equals the source byte for byte.
    verbatim: bool,
}

impl TextMap {
    /// The first rule of [`ReadBlock::assembled`] this map breaks, as the
    /// map of a paragraph whose text is `text` and which lies at `span`, a
    /// span of `analysed`; `None` when it breaks none. A map that holds
    /// maps every token span to a span of `analysed` inside `span`.
    pub(crate) fn mismatch(&self, text: &str, analysed: &str, span: Span) -> Option<String> {
        let mut earliest = span.byte_start;
        for piece in &self.pieces {
            let own = text.get(piece.text_start..piece.text_start + piece.len);
            let from = piece.source;
            let source = analysed.get(from.byte_start..from.byte_end);
            let wrong = if source.is_none() {
                "not a span of the analysed text".to_string()
            } else if from.byte_start < earliest || from.byte_end > span.byte_end {
                format!(
                    "not within {earliest}..{}, what the paragraph's span leaves after the text before it",
                    span.byte_end
                )
            } else if piece.verbatim && source != own {
                "not that text, byte for byte".to_string()
            } else if piece.len > 0 && source == Some("") {
                "empty, and that text is not".to_string()
            } else {
                earliest = from.byte_end;
                continue;
            };
            return Some(format!(
                "it takes text from {}..{}, which is {wrong}",
                from.byte_start, from.byte_end
            ));
        }
        None
    }

    /// The span of the analysed text that `local`, a span of the text,
    /// came from.
    pub(crate) fn map(&self, local: Span) -> Span {
        let start = self.map_start(local.byte_start);
        if local.byte_end <= local.byte_start {
            return Span::new(start, start);
        }
        let end = self.map_end(local.byte_end).max(start);
        Span::new(start, end)
    }

    /// Where the byte at `at` of the text came from. Both lookups are
    /// binary searches: pieces are contiguous in the text, so their starts
    /// and their ends never decrease.
    fn map_start(&self, at: usize) -> usize {
        let next = self.pieces.partition_point(|p| p.text_start + p.len <= at);
        match self.pieces.get(next) {
            Some(piece) if piece.verbatim => piece.source.byte_start + (at - piece.text_start),
            Some(piece) => piece.source.byte_start,
            None => self
                .pieces
                .last()
                .map_or(self.origin, |p| p.source.byte_end),
        }
    }

    /// Where the text up to `at` (exclusive) ends in the analysed text.
    fn map_end(&self, at: usize) -> usize {
        let past = self.pieces.partition_point(|p| p.text_start < at);
        match self.pieces[..past].last() {
            Some(piece) if piece.verbatim && at < piece.text_start + piece.len => {
                piece.source.byte_start + (at - piece.text_start)
            }
            Some(piece) => piece.source.byte_end,
            None => self.origin,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Marker(&'static str);
    impl Decomposer for Marker {
        fn decompose(&self, _input: &[u8]) -> domain::Result<Read> {
            Ok(Read::new(
                vec![ReadBlock::heading(1, self.0, Span::default())],
                Vec::new(),
            ))
        }
        fn identity(&self) -> domain::Identity {
            domain::Identity::new(self.0, None, None, None)
        }
    }

    fn marker_of(d: &dyn Decomposer) -> String {
        match d.decompose(b"").unwrap().blocks.into_iter().next() {
            Some(ReadBlock(BlockKind::Heading { text, .. })) => text,
            _ => String::new(),
        }
    }

    #[test]
    fn empty_table_supports_nothing() {
        let table = Decomposers::new();
        assert!(table.get(&Format::Markdown).is_none());
        assert!(table.get(&Format::PlainText).is_none());
    }

    #[test]
    fn lookup_finds_the_registered_decomposer() {
        let table = Decomposers::new()
            .with(Format::Markdown, Box::new(Marker("md")))
            .with(Format::PlainText, Box::new(Marker("plain")));
        assert_eq!(marker_of(table.get(&Format::Markdown).unwrap()), "md");
        assert_eq!(marker_of(table.get(&Format::PlainText).unwrap()), "plain");
        assert!(table.get(&Format::Pdf).is_none());
    }

    #[test]
    fn with_replaces_on_duplicate_key() {
        let table = Decomposers::new()
            .with(Format::Markdown, Box::new(Marker("first")))
            .with(Format::Markdown, Box::new(Marker("second")));
        assert_eq!(marker_of(table.get(&Format::Markdown).unwrap()), "second");
    }

    /// The text of the paragraph `pieces` make at `span`, and its map.
    fn assembled(span: Span, pieces: Vec<TextPiece>) -> (String, TextMap) {
        match ReadBlock::assembled(ParagraphKind::Paragraph, span, pieces).0 {
            BlockKind::Paragraph { text, map, .. } => (text, map),
            BlockKind::Heading { .. } => panic!("a paragraph"),
        }
    }

    #[test]
    fn a_verbatim_piece_shifts_by_its_start() {
        let span = Span::new(10, 15);
        let (_, map) = assembled(span, vec![TextPiece::verbatim("river", span)]);
        assert_eq!(map.map(Span::new(1, 4)), Span::new(11, 14));
        assert_eq!(map.map(Span::new(0, 5)), span);
    }

    /// `a **b**` read as `a b`: the `a ` piece is verbatim at 0, `b` at
    /// 4. A token spanning both covers the markup between them.
    #[test]
    fn a_map_skips_markup_between_pieces() {
        let (text, map) = assembled(
            Span::new(0, 7),
            vec![
                TextPiece::verbatim("a ", Span::new(0, 2)),
                TextPiece::verbatim("b", Span::new(4, 5)),
            ],
        );
        assert_eq!(text, "a b");
        assert_eq!(map.map(Span::new(2, 3)), Span::new(4, 5));
        assert_eq!(map.map(Span::new(0, 3)), Span::new(0, 5));
    }

    /// `&amp;` read as `&` maps as a whole, and pieces with no text, before
    /// it, after it and between, move no span that covers text.
    #[test]
    fn a_whole_piece_maps_whole_and_an_empty_one_moves_nothing() {
        let (text, map) = assembled(
            Span::new(0, 12),
            vec![
                TextPiece::whole("", Span::new(0, 1)),
                TextPiece::verbatim("a ", Span::new(1, 3)),
                TextPiece::whole("", Span::new(3, 5)),
                TextPiece::whole("&", Span::new(5, 10)),
                TextPiece::whole("", Span::new(10, 12)),
            ],
        );
        assert_eq!(text, "a &");
        assert_eq!(map.map(Span::new(2, 3)), Span::new(5, 10));
        assert_eq!(map.map(Span::new(0, 1)), Span::new(1, 2));
        assert_eq!(map.map(Span::new(0, 3)), Span::new(1, 10));
    }

    #[test]
    fn a_paragraph_of_no_pieces_maps_to_its_start() {
        let (text, map) = assembled(Span::new(42, 50), Vec::new());
        assert_eq!(text, "");
        assert_eq!(map.map(Span::new(0, 0)), Span::new(42, 42));
    }
}
