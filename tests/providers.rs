//! The provider ports from outside the crate: a parser, a reader and a
//! source of a caller's own, plugged into an `Engine` through the public
//! surface alone, and the engine's checks on what each hands back.
//!
//! What a conforming implementation must pass is what these tests hold
//! the broken ones to. A parser conforms when, on every paragraph, each
//! sentence's ids run `1..=n` in order (`token_id_sequence`), every head
//! is `0` or a token of the sentence (`head_out_of_range`), exactly one
//! token is the root (`root_count`), the heads form no cycle
//! (`head_cycle`), and every span is a span of the paragraph
//! (`token_span_invalid`), follows the previous token's
//! (`token_span_order`), and covers the token's form
//! (`token_form_mismatch`). A reader conforms when every span is a span
//! of the analysed text (`block_span_invalid`), blocks are in document
//! order and no two spans overlap (`block_span_order`), every heading
//! is at level 1 or more (`heading_level`), every paragraph's text is the
//! analysed text at its span, or its pieces hold the rules of
//! `ReadBlock::assembled` (`paragraph_text_mismatch`), and the blocks'
//! texts together are within the input cap (`input_too_large`). A
//! source conforms by returning the bytes of the path it was given, or
//! an error. An implementation that passes these checks over its own
//! inputs, run through `Engine::analyze`, holds the contract.
//!
//! Runs with no parser in the build (`cargo test --no-default-features`):
//! the traits and `Engine::with_parser` depend on nothing optional.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use matra::decompose::{Decomposer, Read, ReadBlock, TextPiece};
use matra::domain::limits::MAX_INPUT_BYTES;
use matra::domain::{
    DetailValue, Error, Format, Identity, ParagraphKind, Result, Skipped, SkippedKind, Span, Token,
};
use matra::nlp::NlpProvider;
use matra::source::Source;
use matra::{Block, Engine, Input};

/// A conforming parser: one sentence per paragraph, one token per
/// whitespace-separated word, the first word the root and every other
/// attached to it.
struct Words;

fn words(text: &str) -> Vec<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut at = 0;
    for word in text.split_whitespace() {
        let span = Span::of_form(text, at, word).expect("the word is next in the text");
        at = span.byte_end;
        let id = tokens.len() + 1;
        let head = usize::from(id > 1);
        tokens.push(
            Token::builder(
                id,
                word.to_string(),
                word.to_lowercase(),
                "X".to_string(),
                head,
                "dep".to_string(),
            )
            .span(span)
            .build(),
        );
    }
    if tokens.is_empty() {
        Vec::new()
    } else {
        vec![tokens]
    }
}

impl NlpProvider for Words {
    fn parse(&self, text: &str) -> Result<Vec<Vec<Token>>> {
        Ok(words(text))
    }

    fn identity(&self) -> Identity {
        Identity::new("words", Some("v1".to_string()), None, None)
    }
}

/// A parser that breaks one rule of the contract on every paragraph
/// holding three words or more.
#[derive(Clone, Copy, Debug)]
enum Broken {
    IdsSkip,
    HeadPastTheEnd,
    TwoRoots,
    NoTokens,
    Cycle,
    SpanPastTheText,
    SpansOutOfOrder,
    FormElsewhere,
    EmptyForm,
}

impl NlpProvider for Broken {
    fn parse(&self, text: &str) -> Result<Vec<Vec<Token>>> {
        let mut sentences = words(text);
        let tokens = &mut sentences[0];
        match self {
            Broken::IdsSkip => tokens[1].id = 3,
            Broken::HeadPastTheEnd => tokens[2].head = 9,
            Broken::TwoRoots => tokens[2].head = 0,
            Broken::NoTokens => tokens.clear(),
            Broken::Cycle => {
                tokens[1].head = 3;
                tokens[2].head = 2;
            }
            Broken::SpanPastTheText => tokens[2].span = Span::new(text.len() - 1, text.len() + 4),
            Broken::SpansOutOfOrder => {
                tokens[1].text = tokens[0].text.clone();
                tokens[1].span = tokens[0].span;
            }
            Broken::FormElsewhere => tokens[2].text = "fell.".to_string(),
            Broken::EmptyForm => {
                tokens[2].text = String::new();
                tokens[2].span.byte_end = tokens[2].span.byte_start;
            }
        }
        Ok(sentences)
    }

    fn identity(&self) -> Identity {
        Identity::new("broken", None, None, None)
    }
}

/// The check a failure names, its `reason` detail, and its `cause`.
fn check_of(err: &Error) -> (Option<String>, String) {
    assert_eq!(err.kind(), "parse_failed", "{err}");
    let details = err.details();
    let reason = match details.get("reason") {
        Some(DetailValue::Text(reason)) => Some(reason.clone()),
        _ => None,
    };
    let Some(DetailValue::Text(cause)) = details.get("cause") else {
        panic!("a parse failure carries its cause: {err}");
    };
    (reason, cause.clone())
}

const PROSE: &str = "The river rose overnight.\n\nThe bridge held.";

#[test]
fn a_parser_of_your_own_runs_through_the_engine() {
    let doc = Engine::with_parser(Words)
        .analyze(Input::text(PROSE, Format::PlainText))
        .expect("a conforming parser analyses");
    assert_eq!(doc.provenance.parser.name, "words");
    assert_eq!(doc.provenance.parser.model.as_deref(), Some("v1"));
    assert_eq!(doc.metrics.total_sentences, 2);
    let first = doc.sentences().next().expect("a sentence");
    assert_eq!(first.text, "The river rose overnight.");
    assert_eq!(first.tree_depth, Some(1));
    assert_eq!(
        &PROSE[first.span.byte_start..first.span.byte_end],
        first.text
    );
    let last = doc.tokens().last().expect("a token");
    assert_eq!(&PROSE[last.span.byte_start..last.span.byte_end], "held.");
}

/// Token spans are relative to the paragraph the parser was given, and
/// the engine maps them into the analysed text, through markup too.
#[test]
fn spans_relative_to_the_paragraph_land_in_the_document() {
    let md = "# Title\n\nSome **bold** words.";
    let doc = Engine::with_parser(Words)
        .analyze(Input::text(md, Format::Markdown))
        .expect("analyse");
    let tokens: Vec<&str> = doc
        .tokens()
        .map(|t| &md[t.span.byte_start..t.span.byte_end])
        .collect();
    assert_eq!(tokens, ["Some", "bold", "words."]);
}

#[test]
fn every_broken_rule_is_caught_and_named() {
    for (parser, reason) in [
        (Broken::IdsSkip, "token_id_sequence"),
        (Broken::HeadPastTheEnd, "head_out_of_range"),
        (Broken::TwoRoots, "root_count"),
        (Broken::NoTokens, "root_count"),
        (Broken::Cycle, "head_cycle"),
        (Broken::SpanPastTheText, "token_span_invalid"),
        (Broken::SpansOutOfOrder, "token_span_order"),
        (Broken::FormElsewhere, "token_form_mismatch"),
        (Broken::EmptyForm, "token_form_mismatch"),
    ] {
        let err = Engine::with_parser(parser)
            .analyze(Input::text("The river rose.", Format::PlainText))
            .expect_err("a broken parse fails the document");
        let (got, cause) = check_of(&err);
        assert_eq!(got.as_deref(), Some(reason), "{parser:?}: {err}");
        assert!(cause.contains("paragraph 1"), "{parser:?}: {cause}");
        assert!(matches!(err, Error::ParseFailed { .. }), "{parser:?}");
    }
}

/// A broken parse names the token, so whoever wrote the parser can find
/// it.
#[test]
fn a_broken_parse_names_the_token() {
    let err = Engine::with_parser(Broken::HeadPastTheEnd)
        .analyze(Input::text("The river rose.", Format::PlainText))
        .expect_err("refused");
    let (_, cause) = check_of(&err);
    assert!(cause.contains("token 3 (\"rose.\")"), "{cause}");
    assert!(cause.contains("head 9"), "{cause}");
}

/// A parser's own failure reaches the caller as it was raised, with no
/// check named.
#[test]
fn a_parsers_own_failure_passes_through() {
    struct Refuses;
    impl NlpProvider for Refuses {
        fn parse(&self, _text: &str) -> Result<Vec<Vec<Token>>> {
            Err(Error::ParseFailed {
                reason: None,
                cause: "the service is down".to_string(),
            })
        }
        fn identity(&self) -> Identity {
            Identity::new("refuses", None, None, None)
        }
    }
    let err = Engine::with_parser(Refuses)
        .analyze(Input::text("Text.", Format::PlainText))
        .expect_err("refused");
    assert_eq!(check_of(&err), (None, "the service is down".to_string()));
}

/// Every non-empty line is a paragraph: a reader for a format matra has
/// no name for.
struct Lines;

impl Decomposer for Lines {
    fn decompose(&self, input: &[u8]) -> Result<Read> {
        let text = std::str::from_utf8(input).map_err(|_| Error::UnsupportedFormat {
            format: None,
            feature: None,
        })?;
        let mut blocks = Vec::new();
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let own = line.trim_end();
            if !own.is_empty() {
                blocks.push(ReadBlock::paragraph(
                    ParagraphKind::Paragraph,
                    own,
                    Span::new(at, at + own.len()),
                ));
            }
            at += line.len();
        }
        Ok(Read::new(blocks, Vec::new()))
    }

    fn identity(&self) -> Identity {
        Identity::new("lines 1.0", None, None, None)
    }
}

#[test]
fn a_reader_of_your_own_reads_a_format_you_name() {
    let lines = Format::named("lines");
    let engine = Engine::with_parser(Words).with_reader(lines.clone(), Lines);
    let doc = engine
        .analyze(Input::text("One line.\nAnother line.\n", lines))
        .expect("analyse");
    assert_eq!(doc.paragraphs().count(), 2);
    assert_eq!(doc.provenance.format, Format::named("lines"));
    let json = serde_json::to_value(&doc).expect("serialize");
    assert_eq!(json["provenance"]["format"], "lines");
}

#[test]
fn a_format_with_no_reader_is_unsupported_by_name() {
    let err = Engine::with_parser(Words)
        .analyze(Input::text("x", Format::named("html")))
        .expect_err("no reader for html");
    assert_eq!(err.kind(), "unsupported_format");
    assert_eq!(
        err.details().get("format"),
        Some(&DetailValue::Text("html".to_string()))
    );
    assert!(err.to_string().contains("no reader is registered"), "{err}");
}

/// A PDF reader gets the bytes, not text, and names the text it
/// extracted as the analysed text.
#[test]
fn a_reader_for_a_binary_format_names_its_own_text() {
    struct FakePdf;
    impl Decomposer for FakePdf {
        fn decompose(&self, input: &[u8]) -> Result<Read> {
            assert!(input.starts_with(b"%PDF"), "the reader sees the bytes");
            let text = "Extracted prose.";
            let block = ReadBlock::paragraph(ParagraphKind::Paragraph, text, Span::new(0, 16));
            Ok(Read::new(vec![block], Vec::new()).with_text(text))
        }
        fn identity(&self) -> Identity {
            Identity::new("fake-pdf 1.0", None, None, None)
        }
    }
    let bytes = b"%PDF-1.7 \xff\xfe not text".to_vec();
    let doc = Engine::with_parser(Words)
        .with_reader(Format::Pdf, FakePdf)
        .analyze(Input::bytes(bytes, None))
        .expect("a registered PDF reader reads a PDF");
    assert_eq!(doc.provenance.format, Format::Pdf);
    assert_eq!(doc.provenance.source.bytes, 16);
    assert_eq!(doc.metrics.total_words, 2);
}

/// A reader that hands back one fixed read, to break its rules.
struct Fixed(Read);

impl Decomposer for Fixed {
    fn decompose(&self, _input: &[u8]) -> Result<Read> {
        Ok(self.0.clone())
    }

    fn identity(&self) -> Identity {
        Identity::new("fixed", None, None, None)
    }
}

#[test]
fn every_broken_reader_rule_is_caught_and_named() {
    let text = "Alpha beta.\n\nGamma delta.";
    let first = || ReadBlock::paragraph(ParagraphKind::Paragraph, "Alpha beta.", Span::new(0, 11));
    let second =
        || ReadBlock::paragraph(ParagraphKind::Paragraph, "Gamma delta.", Span::new(13, 25));
    let cases = [
        (
            Read::new(
                vec![first(), ReadBlock::heading(1, "x", Span::new(20, 99))],
                vec![],
            ),
            "block_span_invalid",
        ),
        (
            Read::new(vec![second(), first()], vec![]),
            "block_span_order",
        ),
        (
            Read::new(
                vec![first()],
                vec![Skipped::new(SkippedKind::Code, Span::new(5, 15))],
            ),
            "block_span_order",
        ),
        (
            Read::new(
                vec![ReadBlock::heading(0, "Alpha", Span::new(0, 5))],
                vec![],
            ),
            "heading_level",
        ),
        // At the far end of the address range, where adding a length to
        // the span's start would overflow.
        (
            Read::new(
                vec![ReadBlock::paragraph(
                    ParagraphKind::Paragraph,
                    "Alpha",
                    Span::new(usize::MAX, usize::MAX),
                )],
                vec![],
            ),
            "block_span_invalid",
        ),
        // The text is a start of what the span covers, not all of it.
        (
            Read::new(
                vec![ReadBlock::paragraph(
                    ParagraphKind::Paragraph,
                    "Alpha",
                    Span::new(0, 11),
                )],
                vec![],
            ),
            "paragraph_text_mismatch",
        ),
        (
            Read::new(
                vec![ReadBlock::paragraph(
                    ParagraphKind::Paragraph,
                    "Alpha beta!",
                    Span::new(0, 11),
                )],
                vec![],
            ),
            "paragraph_text_mismatch",
        ),
    ];
    for (read, reason) in cases {
        let err = Engine::with_parser(Words)
            .with_reader(Format::PlainText, Fixed(read))
            .analyze(Input::text(text, Format::PlainText))
            .expect_err("a broken read fails the document");
        let (got, _) = check_of(&err);
        assert_eq!(got.as_deref(), Some(reason), "{err}");
    }
}

const HTML: &str = "<p>The <b>river</b> rose &amp; fell.</p>";

/// The document `pieces` make as the one paragraph of [`HTML`].
fn read_html(pieces: Vec<TextPiece>) -> Result<matra::domain::Document> {
    let block = ReadBlock::assembled(ParagraphKind::Paragraph, Span::new(0, HTML.len()), pieces);
    let html = Format::named("html");
    Engine::with_parser(Words)
        .with_reader(html.clone(), Fixed(Read::new(vec![block], vec![])))
        .analyze(Input::text(HTML, html))
}

/// A reader that drops markup and decodes entities keeps the caller's
/// bytes as the analysed text: the parser reads prose, and every span
/// lands in the HTML.
#[test]
fn a_reader_of_markup_keeps_its_spans_in_the_source() {
    let doc = read_html(vec![
        TextPiece::verbatim("The ", Span::new(3, 7)),
        TextPiece::verbatim("river", Span::new(10, 15)),
        TextPiece::verbatim(" rose ", Span::new(19, 25)),
        TextPiece::whole("&", Span::new(25, 30)),
        TextPiece::verbatim(" fell.", Span::new(30, 36)),
    ])
    .expect("a conforming read");
    let paragraph = doc.paragraphs().next().expect("a paragraph");
    assert_eq!(paragraph.text, "The river rose & fell.");
    let at = |span: Span| &HTML[span.byte_start..span.byte_end];
    assert_eq!(at(paragraph.span), HTML);
    let tokens: Vec<(&str, &str)> = doc.tokens().map(|t| (&*t.text, at(t.span))).collect();
    assert_eq!(
        tokens,
        [
            ("The", "The"),
            ("river", "river"),
            ("rose", "rose"),
            ("&", "&amp;"),
            ("fell.", "fell."),
        ]
    );
    let sentence = doc.sentences().next().expect("a sentence");
    assert_eq!(at(sentence.span), "The <b>river</b> rose &amp; fell.");
    assert_eq!(doc.provenance.source.bytes, HTML.len());
}

/// A token across markup covers it, and a piece with no text, a tag the
/// reader chose to list, changes neither the text nor a span.
#[test]
fn a_piece_with_no_text_adds_nothing() {
    let doc = read_html(vec![
        TextPiece::whole("", Span::new(0, 3)),
        TextPiece::verbatim("The", Span::new(3, 6)),
        TextPiece::whole("", Span::new(7, 10)),
        TextPiece::verbatim("river", Span::new(10, 15)),
        TextPiece::verbatim("", Span::new(15, 15)),
        TextPiece::whole("", Span::new(36, 40)),
    ])
    .expect("a conforming read");
    let token = doc.tokens().next().expect("a token");
    assert_eq!(token.text, "Theriver");
    assert_eq!(token.span, Span::new(3, 15));

    for pieces in [vec![], vec![TextPiece::whole("", Span::new(0, 3))]] {
        let doc = read_html(pieces).expect("an empty paragraph");
        assert_eq!(doc.paragraphs().next().map(|p| p.text.as_str()), Some(""));
    }
}

/// Each rule `ReadBlock::assembled` states, broken once from outside the
/// crate: the document fails naming the piece, and nothing panics.
#[test]
fn every_broken_piece_rule_is_caught_and_named() {
    let the = || TextPiece::verbatim("The ", Span::new(3, 7));
    let river = || TextPiece::verbatim("river", Span::new(10, 15));
    let not_a_span = "not a span of the analysed text";
    let not_within = "not within";
    let cases = [
        // `from` is a span of the analysed text.
        (
            vec![the(), TextPiece::whole("x", Span::new(9, 8))],
            not_a_span,
        ),
        (
            vec![the(), TextPiece::whole("x", Span::new(39, 41))],
            not_a_span,
        ),
        (
            vec![
                the(),
                TextPiece::whole("x", Span::new(usize::MAX, usize::MAX)),
            ],
            not_a_span,
        ),
        (
            vec![the(), TextPiece::verbatim("x", Span::new(8, usize::MAX))],
            not_a_span,
        ),
        // Pieces follow the source and do not overlap.
        (vec![river(), the()], not_within),
        (
            vec![the(), TextPiece::whole("x", Span::new(6, 10))],
            not_within,
        ),
        (vec![the(), the()], not_within),
        // A verbatim piece is the analysed text it names.
        (
            vec![the(), TextPiece::verbatim("River", Span::new(10, 15))],
            "not that text",
        ),
        (
            vec![the(), TextPiece::verbatim("", Span::new(10, 15))],
            "not that text",
        ),
        // Text stands for at least one byte.
        (
            vec![the(), TextPiece::whole("x", Span::new(8, 8))],
            "empty, and that text is not",
        ),
        // A piece with no text is held to the rules too.
        (
            vec![the(), TextPiece::whole("", Span::new(0, 3))],
            not_within,
        ),
    ];
    for (pieces, wrong) in cases {
        let err = read_html(pieces.clone()).expect_err("a broken read fails the document");
        let (reason, cause) = check_of(&err);
        assert_eq!(reason.as_deref(), Some("paragraph_text_mismatch"), "{err}");
        assert!(
            cause.contains("block 1, a paragraph: it takes text from "),
            "{cause}"
        );
        assert!(cause.contains(wrong), "{pieces:?}: {cause}");
    }
}

/// Inside the analysed text is not enough: a piece splits no character
/// and comes from inside its own paragraph.
#[test]
fn a_piece_outside_its_paragraph_or_inside_a_character_is_refused() {
    let text = "é one two";
    for (span, piece) in [
        (Span::new(0, 6), TextPiece::whole("e", Span::new(1, 2))),
        (Span::new(3, 6), TextPiece::verbatim("é", Span::new(0, 2))),
        (
            Span::new(3, 6),
            TextPiece::verbatim("one two", Span::new(3, 10)),
        ),
    ] {
        let block = ReadBlock::assembled(ParagraphKind::Paragraph, span, [piece]);
        let err = Engine::with_parser(Words)
            .with_reader(Format::PlainText, Fixed(Read::new(vec![block], vec![])))
            .analyze(Input::text(text, Format::PlainText))
            .expect_err("a broken read fails the document");
        assert_eq!(
            check_of(&err).0.as_deref(),
            Some("paragraph_text_mismatch"),
            "{err}"
        );
    }
}

/// The analysed text's length does not bound a text a reader made, so the
/// blocks' texts together are held to the input's cap, a heading's and a
/// quote's included, before the parser is reached.
#[test]
fn text_a_reader_made_is_held_to_the_input_cap() {
    struct Unreached;
    impl NlpProvider for Unreached {
        fn parse(&self, _text: &str) -> Result<Vec<Vec<Token>>> {
            panic!("the parser was reached with text over the cap");
        }
        fn identity(&self) -> Identity {
            Identity::new("unreached", None, None, None)
        }
    }
    let half = MAX_INPUT_BYTES / 2 + 1;
    let made = |kind, at| {
        ReadBlock::assembled(
            kind,
            Span::new(at, at + 1),
            [TextPiece::whole("x".repeat(half), Span::new(at, at + 1))],
        )
    };
    let heading = ReadBlock::heading(1, "x".repeat(half), Span::new(0, 1));
    for blocks in [
        vec![
            made(ParagraphKind::Paragraph, 0),
            made(ParagraphKind::Paragraph, 1),
        ],
        vec![heading, made(ParagraphKind::Quote, 1)],
    ] {
        let err = Engine::with_parser(Unreached)
            .with_reader(Format::PlainText, Fixed(Read::new(blocks, vec![])))
            .analyze(Input::text("abc", Format::PlainText))
            .expect_err("over the cap");
        match err {
            Error::InputTooLarge {
                limit,
                actual,
                what,
            } => assert_eq!((limit, actual, what), (MAX_INPUT_BYTES, 2 * half, "input")),
            other => panic!("expected InputTooLarge, got {other:?}"),
        }
    }
}

/// Replacing a shipped reader replaces it.
#[test]
fn a_shipped_reader_can_be_replaced() {
    let doc = Engine::with_parser(Words)
        .with_reader(Format::Markdown, Lines)
        .analyze(Input::text("# Not a heading\nprose", Format::Markdown))
        .expect("analyse");
    assert_eq!(
        doc.paragraphs().count(),
        2,
        "read line by line, not as markdown"
    );
}

/// Every document names the reader that read it: the last one registered
/// for its format, and matra's own `blocks` for `Input::blocks`, which no
/// registered reader reads.
#[test]
fn a_document_names_the_reader_that_read_it() {
    let engine = Engine::with_parser(Words)
        .with_reader(Format::Markdown, Fixed(Read::new(vec![], vec![])))
        .with_reader(Format::Markdown, Lines)
        .with_reader(Format::Blocks, Lines);
    for (input, reader) in [
        (Input::text("Prose.", Format::Markdown), "lines 1.0"),
        (Input::text("Prose.", Format::PlainText), "plain_text"),
        (Input::text("[]", Format::Blocks), "lines 1.0"),
        (Input::blocks([Block::paragraph("Prose.")]), "blocks"),
    ] {
        let doc = engine.analyze(input).expect("analyse");
        let expected = Some(Identity::new(reader, None, None, None));
        assert_eq!(doc.provenance.reader, expected);
        let summary = matra::summarize(&doc, 1).expect("summarize");
        assert_eq!(summary.provenance.reader, expected, "copied with the rest");
    }
}

/// Documents held in memory, under paths.
struct Memory(HashMap<PathBuf, Vec<u8>>);

impl Source for Memory {
    fn read(&self, path: &Path) -> Result<Vec<u8>> {
        self.0.get(path).cloned().ok_or_else(|| {
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("no document at {}", path.display()),
            ))
        })
    }
}

#[test]
fn a_source_of_your_own_reads_the_paths_inputs_name() {
    let store = Memory(HashMap::from([(
        PathBuf::from("store/notes.md"),
        b"# Notes\n\nThe river rose.".to_vec(),
    )]));
    let engine = Engine::with_parser(Words).with_source(store);
    let doc = engine
        .analyze(Input::file("store/notes.md"))
        .expect("read from the store");
    assert_eq!(
        doc.provenance.format,
        Format::Markdown,
        "the extension still decides"
    );
    assert_eq!(
        doc.provenance.source.path.as_deref(),
        Some(Path::new("store/notes.md"))
    );
    assert_eq!(doc.sections[0].heading.as_deref(), Some("Notes"));

    let missing = engine
        .analyze(Input::file("store/absent.md"))
        .expect_err("not in the store");
    assert_eq!(missing.kind(), "io");
}

/// What a source returns is capped like any other input.
#[test]
fn a_source_cannot_pass_the_size_cap() {
    struct Huge;
    impl Source for Huge {
        fn read(&self, _path: &Path) -> Result<Vec<u8>> {
            Ok(vec![b'a'; MAX_INPUT_BYTES + 1])
        }
    }
    let err = Engine::with_parser(Words)
        .with_source(Huge)
        .analyze(Input::file("anything.txt"))
        .expect_err("over the cap");
    assert_eq!(err.kind(), "input_too_large");
}

/// An engine with parts of your own still moves to a worker thread.
#[test]
fn an_engine_with_your_parts_is_send() {
    fn assert_send<T: Send>(_: &T) {}
    let engine = Engine::with_parser(Words)
        .with_reader(Format::named("lines"), Lines)
        .with_source(Memory(HashMap::new()));
    assert_send(&engine);
}
