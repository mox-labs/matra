"""Runtime-available type shapes for matra's domain types.

Generated from `spec/schema/v2/` by `scripts/gen-types.ts`. Do not edit:
change the schema and run `just types`. What the schema does not describe
is written by hand in `matra/_types.py` and exported here.

Each shape mirrors the type of the same name in `src/domain.rs`, as
`pythonize` writes it; `DocumentDict` mirrors `Document`, `ErrorInfo`
mirrors `Error`, and the block types mirror `Block`. They are defined here
and not in `_core.pyi`, so they can be imported at runtime.
"""

from __future__ import annotations

from typing import Literal, NotRequired, TypedDict

from matra._types import (
    ERROR_KINDS,
    Embedder,
    FormatName,
    KeyphraseMethodName,
    Parser,
    SummaryMethodName,
)


class Span(TypedDict):
    """A stretch of the analysed text in UTF-8 bytes, `byte_start` inclusive
    and `byte_end` exclusive. Bytes, not characters: a language that indexes
    strings by character converts before slicing. In Python the stretch is
    `matra.span_text(text, span)`, or
    `text.encode()[span["byte_start"]:span["byte_end"]].decode()`. Slicing the
    string itself by these numbers is right on ASCII and silently wrong after
    the first character outside it.
    """

    byte_start: int
    byte_end: int


class Skipped(TypedDict):
    """A construct the reader saw and did not analyse, with where it lies."""

    kind: str
    """The construct: `table`, `code`, `front_matter`, `html`, `thematic_break`
    or `link_definition` today. An open set.
    """
    span: Span


class Provenance(TypedDict):
    """Where a result came from and what produced it. `reader` is absent only
    on a document written before schema 2.1. A document carries no `method` or
    `parameters`; a result derived from a document (a summary, keyphrases,
    clusters) carries the document's provenance with both added. No timestamp:
    matra's outputs are deterministic.
    """

    matra: str
    """The matra version that produced the result."""
    schema: str
    """The schema version, "major.minor". The one place a schema version
    appears; reject a major you do not know.
    """
    parser: Identity
    reader: NotRequired[Identity]
    """The reader that read the input into headings and paragraphs: `markdown`,
    `plain_text` or `blocks` for the readers matra ships, or the name a
    caller's reader reports. An open set. Absent on a document written before
    schema 2.1.
    """
    format: str
    """The format the input was read as: `markdown`, `plain_text` or `blocks`
    from the readers matra ships, `pdf` or `docx` from a reader a caller
    registered, or the name of another format a caller's reader reads. An open
    set.
    """
    source: ProvenanceSource
    method: NotRequired[str]
    """The method that produced a derived result: `tfidf`, `textrank`, `rake`,
    `yake` or `cosine` today. An open set. Absent on a document.
    """
    parameters: NotRequired[Parameters]


class Parameters(TypedDict, total=False):
    """The parameters that shaped a derived result, as it ran. Only those the
    method takes are present: `n` for a summary and keyphrases, `threshold` and
    `embedder` for clusters. Absent on a document.
    """

    n: int
    """How many sentences a summary keeps, or how many phrases keyphrase
    extraction returns at most.
    """
    threshold: float
    """The cosine similarity an edge between two sentences cleared to join them
    in a cluster.
    """
    embedder: Identity
    """The embedder whose vectors were clustered, as it reports itself: the
    same shape as `provenance.parser`, so the embedding model's name, digest
    and licence travel with the scores.
    """


class Identity(TypedDict):
    """Who produced a result: a component's name, and the model it ran with
    that model's digest and licence, each null when not known. matra's own
    parser and embedder know the digest of any model they load, and the name
    and licence only of a model matra pins. matra's own readers run no model
    and give a name alone. A caller's parser, reader or embedder reports its
    own.
    """

    name: str
    model: str | None
    sha256: str | None
    license: str | None


class ProvenanceSource(TypedDict):
    """The analysed input: its path, and the length and digest of the analysed
    text every span points into.
    """

    path: str | None
    """The path the input was read from, null for in-memory text. Bytes of a
    path that are not UTF-8 are U+FFFD in JSON, and in Python what
    `os.fsdecode` makes of them, so `os.fsencode` gives the path back.
    """
    bytes: int
    sha256: str


class DocumentMetrics(TypedDict):
    """The document's aggregates. The counts are always present; each ratio is
    null when its condition was not met: a mean and the passive ratio need a
    sentence, the sample deviation two, the type-token and nominalization
    ratios a word.
    """

    total_words: int
    total_sentences: int
    paragraph_count: int
    mean_sentence_length: float | None
    sentence_length_std: float | None
    vocabulary_ttr: float | None
    """The type-token ratio, with no length correction: documents of different
    lengths are not comparable on it.
    """
    nominalization_ratio: float | None
    passive_ratio: float | None


class Section(TypedDict):
    """One section: a heading and the paragraphs under it."""

    heading: str | None
    level: int
    span: Span | None
    """The heading in the analysed text, markers included; null with no
    heading.
    """
    paragraphs: list[Paragraph]


class Paragraph(TypedDict):
    """One paragraph."""

    span: Span
    """Where the paragraph lies in the analysed text."""
    text: str
    """The paragraph's text, normalized: a markdown paragraph's inline markup
    is removed.
    """
    kind: str
    """The block the paragraph was read from: `paragraph`, `quote` (never
    parsed or measured) or `list_item` today. An open set.
    """
    sentences: list[Sentence]
    """Always present, except under `matra analyze --depth document` or
    `paragraph`.
    """
    metrics: ParagraphMetrics


class ParagraphMetrics(TypedDict):
    """The paragraph's measures; each is null when its condition was not met."""

    readability_grade: float | None
    lexical_density: float | None
    compression_ratio: float | None


class Sentence(TypedDict):
    """One parsed sentence."""

    span: Span
    """Where the sentence lies in the analysed text."""
    text: str
    """The sentence's text, normalized."""
    tokens: list[Token]
    """Always present, except under `matra analyze --depth` above `token`."""
    word_count: int
    tree_depth: int | None
    """Longest path from a token to the root; null when the parse's head
    references loop.
    """
    passive: bool
    negations: list[Negation]
    modals: list[Modal]
    clausal_complements: list[ClausalComplement]
    root_adverbials: list[RootAdverbial]
    hearst_pairs: list[HearstPair]
    root_mood: RootMood | None


class Token(TypedDict):
    """One CoNLL-U token."""

    id: int
    span: Span
    """Where the token's form lies in the analysed text."""
    text: str
    lemma: str
    pos: str
    xpos: str
    features: dict[str, str]
    """CoNLL-U column 6 as a map from feature name to value, {"Mood": "Ind"}; a
    multi-valued feature keeps its value unsplit ("Nom,Acc").
    """
    head: int
    dep: str
    deps: str
    misc: str
    is_punct: bool


class Negation(TypedDict):
    """One negation cue, referenced by token id. Reports structure only: which
    token carries the cue, its lemma, and the head it attaches to. What the
    negation means is the consumer's reading.
    """

    cue_id: int
    cue_lemma: str
    head_id: int


class Modal(TypedDict):
    """One modal auxiliary, referenced by token id. Reports structure only:
    which token carries the modal, its lemma (closed class: can, could, may,
    might, must, ought, shall, should, will, would), and the head it attaches
    to. The epistemic, deontic or dynamic reading is the consumer's, not
    matra's.
    """

    aux_id: int
    aux_lemma: str
    head_id: int


class ClausalComplement(TypedDict):
    """One clausal complement. Reports structure only: a verb governing a
    clausal complement (`ccomp`), with its subject when the parse has one in
    the same sentence. Fires for every verb that fills the construction; which
    verb lemmas count as reporting or evidential is the consumer's lexicon, and
    whether the source is credible is the consumer's reading. The subject is
    null when upstream sentence segmentation strands the attribution in a
    previous sentence ("Smith et al. reported ..." splits at the period in "et
    al.").
    """

    verb_id: int
    verb_lemma: str
    ccomp_id: int
    subject_id: int | None
    subject_lemma: str | None


class RootAdverbial(TypedDict):
    """One root-attached adverbial. Reports structure only: the `advmod` arc
    into the root, where sentence-scope adverbs land. The parse does not
    distinguish sentence scope from manner, so every root-attached adverbial is
    reported and the consumer's lexicon selects the evidential ones.
    """

    adv_id: int
    adv_lemma: str


class RootMood(TypedDict):
    """The root clause's mood and the root's token id. `mood` is the `Mood`
    feature read off the root, or off its first `cop`, `aux` or `aux:pass`
    child when the root carries none. An open set: `Ind`, `Imp`, ...
    """

    root_id: int
    mood: str


class HearstSpan(TypedDict):
    """One noun phrase in a Hearst pair. `head_id` is the syntactic head noun;
    `first_id..last_id` is the contiguous token range of that noun plus its
    adjacent nominal modifiers, with the pattern's own marker words (`such`,
    `other`) excluded. Ids are sentence-scoped token ids.
    """

    head_id: int
    head_lemma: str
    first_id: int
    last_id: int


HearstPattern = Literal[
    "such_as",
    "such_np_as",
    "including",
    "especially",
    "and_other",
    "or_other",
]
"""Which Hearst (1992) construction matched. An open set; the values listed are
the ones known today. Each tag names a surface construction, not a semantic
verdict; whether the hypernymy relation actually holds is the consumer's
reading.
"""


class HearstPair(TypedDict):
    """One candidate hypernymy pair: the two spans and the construction that
    connected them. It is a candidate by design: matra does not build a
    taxonomy or assert the relation is true, it reports that the sentence used
    a construction which conventionally signals one.
    """

    pattern: HearstPattern | str
    hypernym: HearstSpan
    hyponym: HearstSpan


class DocumentDict(TypedDict):
    """One analysed document as matra emits it: the `result` of `matra analyze
    --json`, what Python's `Document.to_dict()` returns, and the serde form of
    `matra::domain::Document`. Schema 2.x: `provenance.schema` is "2.minor". A
    minor adds optional fields only, so a reader ignores fields it does not
    recognize and rejects a major it does not know. Every string set a reader
    receives is open (`format`, `kind`, `pos`, `dep`, `mood`, `pattern`,
    feature names): treat an unknown value as data, not as an error. Every key
    listed here is always present, except the two a provenance carries only on
    a derived result (`method`, `parameters`), and the three `matra analyze
    --json --depth` removes below the level it is asked for: `sections` at
    `document`, each paragraph's `sentences` at `paragraph`, each sentence's
    `tokens` at `sentence`. Every library call, and Python, returns all three,
    and Rust's `Document` reads a cut document back with the removed keys as
    empty; an outcome function refuses one that lacks what it reads
    (`invalid_input`, reason `document_cut`), and reading a `provenance.schema`
    that is not `2.minor` fails. A value that does not apply is null rather
    than absent. Every `span` counts UTF-8 bytes of the analysed text: for
    markdown and plain text the input itself, for block input the blocks' texts
    joined by a blank line. The text fields are normalized; a span is the
    authority on where a value came from. The aggregates arrive computed, in
    `metrics`: a method does not cross into another language, a field does.
    Schema 2.x reserves two names, so a reader can tell a document from a
    failed item: no minor adds a top-level `kind` to a document or a
    `provenance` to a failed item.
    """

    provenance: Provenance
    sections: list[Section]
    """Always present, except under `matra analyze --depth document`."""
    metrics: DocumentMetrics
    skipped: list[Skipped]
    """What the reader saw and did not analyse, in document order. Never
    silently dropped.
    """


class SummarySentence(TypedDict):
    """One sentence a summary keeps."""

    index: int
    """The sentence's position among the document's sentences, in document
    order, counting from 0.
    """
    span: Span
    text: str
    """The sentence's text, as on the document's sentence."""
    score: float
    """The method's score, higher is more representative."""


class Summary(TypedDict):
    """The sentences that best represent a document: the serde form of
    `matra::domain::Summary`, from `matra::summarize` and `summarize_with`, and
    the `result` of `matra summarize --json`. Schema 2.x, read by the same
    rules as the document schema: ignore fields you do not recognize, treat
    every string set as open (`method` among them), and reject a major you do
    not know. Every key listed here is always present. Each method scores on
    its own scale, so a score compares only with another score from the same
    method.
    """

    provenance: Provenance
    """The document's provenance, with the method that ran and the parameters
    that shaped the result.
    """
    sentences: list[SummarySentence]
    """At most `n` sentences, in document order."""


class Keyphrase(TypedDict):
    """One ranked phrase and where it occurs."""

    phrase: str
    """The lowercased lemmas of the phrase's words, joined by a space."""
    score: float
    """The method's score, higher is more relevant."""
    occurrences: list[Span]
    """Every stretch of the analysed text the phrase was found in, in document
    order, from its first word's start to its last word's end.
    """


class Keyphrases(TypedDict):
    """The phrases that best name what a document is about: the serde form of
    `matra::domain::Keyphrases`, from `matra::keyphrases` and
    `keyphrases_with`, and the `result` of `matra keyphrases --json`. Schema
    2.x, read by the same rules as the document schema: ignore fields you do
    not recognize, treat every string set as open (`method` among them), and
    reject a major you do not know. Every key listed here is always present.
    Each method scores on its own scale, so a score compares only with another
    score from the same method.
    """

    provenance: Provenance
    """The document's provenance, with the method that ran and the parameters
    that shaped the result.
    """
    phrases: list[Keyphrase]
    """At most `n` phrases, highest score first."""


class Cluster(TypedDict):
    """One connected component of the above-threshold similarity graph.
    Co-membership is transitive: two members can share a cluster without
    sharing an edge, and must never be read as pairwise similar.
    """

    members: list[int]
    """Sentence indices (positions among the document's sentences), ascending;
    at least two.
    """


class SimilarityEdge(TypedDict):
    """A pair of sentences whose similarity cleared the threshold, `a < b`."""

    a: int
    """The lower sentence index."""
    b: int
    """The higher sentence index."""
    score: float
    """Their cosine similarity, in the embedder's geometry."""


class Clusters(TypedDict):
    """A document's sentences grouped by the similarity of their embeddings:
    the serde form of `matra::domain::Clusters`, from `matra::clusters`. Model
    opinion, not structure, so it stands alone and is never attached to a
    document (RFC-0010): the scores belong to the embedder
    `provenance.parameters.embedder` names. A cluster is a connected component
    of the graph of sentence pairs whose cosine similarity is at least the
    threshold, so co-membership is transitive and never pairwise similarity; a
    sentence in no cluster had no edge. Schema 2.x, read by the same rules as
    the document schema: ignore fields you do not recognize, treat every string
    set as open (`method` among them), and reject a major you do not know.
    Every key listed here is always present. Each method scores on its own
    scale, so a score compares only with another score from the same method.
    """

    provenance: Provenance
    """The document's provenance, with the method that ran and the parameters
    that shaped the result.
    """
    clusters: list[Cluster]
    """The clusters, ordered by their smallest member."""
    edges: list[SimilarityEdge]
    """Every sentence pair whose similarity cleared the threshold, ordered by
    `a`, then `b`.
    """


ErrorKind = Literal[
    "model_not_found",
    "model_invalid",
    "parse_failed",
    "input_too_large",
    "unsupported_format",
    "invalid_input",
    "io",
]
"""The stable name of a failure, to branch on. An open set; the values listed
are the ones known today.
"""


type ErrorDetails = dict[str, str | int | bool]
"""The values a caller acts on, by name: every dynamic value in `message`,
except on `invalid_input` (see `message`). The keys depend on `kind`; each
value is a string, a whole number or a boolean. `path` for `model_not_found`;
`cause` for `model_invalid`; `cause` for `parse_failed`, with `reason` when the
engine's checks on what the parser or a reader returned failed; `reason` for
`invalid_input`; `what`, `limit` and `actual` for `input_too_large`; `format`
(when one was recognised) and `feature` (when one would read it) for
`unsupported_format`; and for `io`, `io_kind` and `cause`, with `path` when the
failure concerns a path matra named, and `url` and `retryable` when a download
did not arrive. One word, one meaning: `reason` is always the stable snake_case
name of a check that failed, to branch on (`threshold_not_finite`,
`head_out_of_range`, ...; the errors reference lists them, an open set), and
`cause` is always free text for a person. A key that does not apply is absent,
and new keys may be added, so read the ones you know and ignore the rest.
"""


class ErrorInfo(TypedDict):
    """One failure as matra reports it: the serde form of
    `matra::domain::Error` (`kind`, `message`, `details`), and of
    `matra::domain::DocumentError`, which adds `path`. Python's
    `Engine.analyze_all` yields the second for a document that failed, and
    every Python exception matra raises carries the first as `kind`, `str(exc)`
    and `details`. Read by the same rules as the document schema: ignore fields
    you do not recognize, treat every string set as open (`kind` and `io_kind`
    among them), and reject a major you do not know. Branch on `kind` (in
    Python, `matra.ERROR_KINDS` lists those known today), read values from
    `details`, and never parse `message`, which is for a person and may change.
    A detail that does not apply is absent; a key a kind carries keeps
    appearing in later versions. Schema 2.x reserves two names, so a reader can
    tell a document from a failed item: no minor adds a top-level `kind` to a
    document or a `provenance` to a failed item.
    """

    kind: ErrorKind | str
    message: str
    """The error's text, for a person. Every dynamic value in it is also in
    `details`, except on `invalid_input`, whose `details.reason` names the
    check that failed and whose message adds, for a person, the values that
    failed it.
    """
    details: ErrorDetails


class DocumentError(ErrorInfo):
    """One document that failed: the error's own keys plus `path`. A failure
    reading or parsing one input does not end a walk over many (`analyze_all`):
    it arrives as one of these, in the position the document would have held.
    In Python, tell the two apart with `isinstance(item, matra.Document)`.
    """

    path: str | None
    """On a per-document failure only: the file the document came from, or null
    for input that never came from disk.
    """


type BlockDict = HeadingBlock | ParagraphBlock
"""One block of the `blocks` input format, a heading or a paragraph. A `kind`
or a key matra does not know is refused by name (`invalid_input`). The analysed
text is the blocks' texts joined by a blank line, in order, and every span in
the result points into it.
"""


class HeadingBlock(TypedDict):
    """A heading a caller supplies, which opens a section at its level."""

    kind: Literal["heading"]
    level: int
    """1 for a top-level heading, 2 below it, and so on. 0 is refused: it is
    the level of a section with no heading.
    """
    text: str


class ParagraphBlock(TypedDict):
    """A paragraph of prose a caller supplies, parsed into sentences."""

    kind: Literal["paragraph"]
    text: str


__all__ = [
    "ERROR_KINDS",
    "BlockDict",
    "ClausalComplement",
    "Cluster",
    "Clusters",
    "DocumentDict",
    "DocumentError",
    "DocumentMetrics",
    "Embedder",
    "ErrorDetails",
    "ErrorInfo",
    "ErrorKind",
    "FormatName",
    "HeadingBlock",
    "HearstPair",
    "HearstPattern",
    "HearstSpan",
    "Identity",
    "Keyphrase",
    "KeyphraseMethodName",
    "Keyphrases",
    "Modal",
    "Negation",
    "Paragraph",
    "ParagraphBlock",
    "ParagraphMetrics",
    "Parameters",
    "Parser",
    "Provenance",
    "ProvenanceSource",
    "RootAdverbial",
    "RootMood",
    "Section",
    "Sentence",
    "SimilarityEdge",
    "Skipped",
    "Span",
    "Summary",
    "SummaryMethodName",
    "SummarySentence",
    "Token",
]
