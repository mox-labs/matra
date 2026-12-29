# Conformance spec

Language-agnostic fixtures that every matra crust must satisfy identically.

matra ships one Rust core behind several bindings: the Rust library, the Python
wheel via PyO3 and pythonize, and TypeScript via wasm-bindgen and UDPipe
compiled to WebAssembly. They all call the same core, so a difference between them is
never a difference of behaviour. It is a binding defect: a renamed field, a
dropped value, a number that lost precision on the way across, an ordering that
was stable on one side and not the other.

These fixtures exist to make that class of defect loud.

## Layout

```
spec/
  README.md          this file
  tests/*.json       one fixture per file (parse conformance)
  tests/semantic/    embedding-tier fixtures: the FFI shape fixture
                     (modelless in Rust) and the pinned reference-model
                     conformance (potion-base-8M by artifact digest)
  tests/outcomes/    the outcome lane: a whole document the pinned parser
                     produced, and what summarize, keyphrases and
                     clusters return over it
  tests/corpus/      the corpus item shapes and the error kind vocabulary
  tests/cli/         the command line's JSON envelope
  tests/parity/      the cross-surface lane: the same files through Rust,
                     Python, the command line and TypeScript, one
                     expectation
  schema/v2/         the JSON Schemas for schema 2.x documents, the
                     three outcomes (summary, keyphrases, clusters) and
                     errors, and the schema of the `blocks` input format
```

Each crust has a runner that loads every fixture in `spec/tests/` and asserts
the same expectations:

| Crust | Parse runner | Semantic runner | Corpus runner | Outcome runner | CLI runner | Parity runner |
|---|---|---|---|---|---|---|
| Rust | `tests/conformance.rs` | `tests/semantic_conformance.rs` | `tests/corpus_conformance.rs` and `src/lib.rs` | `tests/outcome_conformance.rs` | `tests/cli.rs` | `tests/parity.rs`, for the library and the command line |
| Python | `python/tests/test_conformance.py` | `python/tests/test_semantic_conformance.py` | `python/tests/test_corpus_conformance.py` | `python/tests/test_outcome_conformance.py` | `python/tests/test_cli.py` | `python/tests/test_parity.py` |
| TypeScript, in Node.js (`node.ts`) and three browser engines (`browsers.ts`) | `typescript/test/engine.ts` | | | `typescript/test/outcomes.ts` | | `typescript/test/engine.ts` |

Run them with `just conformance`. Both model lanes fetch on first use and
load from disk after: the parse lane the UDPipe model, the semantic
reference lane potion-base-8M through `Model2Vec::potion_base_8m`, into
the resolved model directory or into the models directory
`MATRA_MODEL2VEC_DIR` names when that is set (in its `potion-base-8M`
subdirectory). Each download is pinned by a digest in the source and verified
before anything loads, so what a lane can obtain is exactly the artifact
its fixture names. The semantic shape fixture runs in Rust with no model
at all. Python has no constructor for a `Document` from data, so its runner
parses one sentence per fixture vector first, and needs the parsing model.

## Fixture format

```json
{
  "name": "passive-voice",
  "input": "The committee approved the proposal.",
  "format": "plain_text",
  "expect": {
    "metrics": {
      "total_sentences": 1,
      "total_words": 5,
      "paragraph_count": 1,
      "vocabulary_ttr": 1.0,
      "nominalization_ratio": 0.0
    },
    "sentences": [
      {
        "text": "The committee approved the proposal.",
        "token_count": 6,
        "root_mood": { "root_id": 3, "mood": "Ind" },
        "tokens": [
          { "id": 1, "text": "The", "lemma": "the", "pos": "DET", "head": 2, "dep": "det" }
        ]
      }
    ]
  }
}
```

`format` is `plain_text` or `markdown`, the format vocabulary every surface shares, selecting which reader runs. `expect.metrics` mirrors the document's `metrics`, and a sentence pins only the detections it names: an absent key is not checked, and a `root_mood` of `null` pins "no mood".

The optional `expect.sections` (each heading's `heading`, `level` and `span`), `expect.paragraphs` (each paragraph's `kind` and `span`) and `expect.skipped` pin the reader's output, and a `span` on a sentence or a token pins where it lies. Every span counts UTF-8 bytes of `input`. Whatever a fixture pins, every runner also checks two things over every fixture: each token's span slices `input` to the token's text, and the accounting law L8, that every byte of `input` that is not whitespace lies in exactly one heading, paragraph or skipped span. `markdown-structure.json` is the markdown fixture: front matter, a `## References` heading, inline markup, a quote, a list item and a table.

## The schema

`schema/v2/document.schema.json` is the published JSON Schema for a document whose `provenance.schema` is `2.x`, and `summary.schema.json`, `keyphrases.schema.json` and `clusters.schema.json` are the schemas of the three outcomes, which take the provenance and span definitions from the document schema by its `$id`. On a document the provenance has no `method` or `parameters`; on an outcome it has both. A minor version adds optional fields only, so the schema leaves objects open: a reader of `2.0` accepts a `2.1` document. `2.1` added `provenance.reader`: every document written since carries it, and the schema does not require it, so a saved `2.0` document still validates and reads back. Every runner that produces a document or an outcome validates it against its schema with every object closed, so a field matra emits but the schema does not list fails the run that emitted it: `tests/document_schema/mod.rs` for the Rust lanes and `python/tests/document_schema.py` for the Python ones. The crate's own tests in `src/lib.rs` do the same with a stand-in parser and no model, so the check runs in every `cargo test`.

`schema/v2/error.schema.json` is the schema of a failure: the serde form of `matra::domain::Error`, `{kind, message, details}`, and of `DocumentError`, which adds `path`, with the details each kind carries. The corpus lanes validate every error item and every raised error they produce against it, closed, and the crate's own lanes do so for the I/O failures only the crate can build, so a detail matra emits but the schema does not list fails the run.

`schema/v2/blocks.schema.json` is the schema of an input, not an output: the JSON array of headings and paragraphs the `blocks` format reads. It is closed, since matra refuses a `kind` or a field it does not know; the crate's schema lane in `src/lib.rs` holds the reader and the schema to the same refusals.

## The types generated from the schema

The schemas are the one place a field and its prose are written for a language other than Rust. `scripts/gen-types.ts` reads `schema/v2/` and writes two committed files: `python/matra/types.py`, the `TypedDict`s Python exports, and `typescript/src/types.ts`. Neither is edited by hand. To change a type or its documentation, change the schema (a `description` becomes the docstring) and run `just types`, which needs bun. `just check` and CI generate both again and fail when a committed file differs.

What the schemas do not describe is written by hand: in Python the `Embedder` protocol, `ERROR_KINDS` and the names a `format=` or `method=` takes, in `python/matra/_types.py`, which `matra.types` exports; in TypeScript the error classes, in `typescript/src/error.ts`; the names a `format` or a `method` takes there are written from the core's own lists when it is built. The three keys only `--depth` removes are typed as present in both languages, because everything else matra returns carries them: a program that reads a document cut by `--depth` checks for them itself.

`typescript/` is private and not published. `typescript/test/reads-cli-output.ts` is a program that reads two committed outputs of the command line through the types: the envelope in `site/examples/first-analysis/cli.json`, and the failure in `tests/cli/missing-file.json`. `just typescript` type-checks it, which compares the JSON itself with the types, and runs it, then the outcome lane and the parser's.

## The outcome lane

`tests/outcomes/outcomes.json` carries a whole `Document`, produced once by the pinned parser from the fixture's `input`, and cases for `summarize`, `keyphrases` and `clusters` over it: a summary's sentences by index, span and score, keyphrases by phrase, score and every occurrence, clusters by members and edges. `clusters` takes the fixture's own vectors, one per sentence, through an embedder that returns them, so the case pins the clustering rather than a model. The outcome functions need no parser, so `tests/outcome_conformance.rs` runs in a build without one (`cargo test --no-default-features`), and validates every result against its schema. Its one ignored test checks the committed document against the pinned parser, and with `MATRA_REGENERATE_OUTCOMES=1` rewrites the document and every expectation from the implementation; read what changed before committing it. The Python runner, `python/tests/test_outcome_conformance.py`, parses the fixture's `input`, checks it gets the committed document, and runs every case over it, so it needs the model. The TypeScript runner hands the committed document to the core compiled to WebAssembly (`scripts/build-wasm.sh`), so it needs none. It runs every summary and keyphrases case in Node.js and, on a page and in a worker, in Chromium, Firefox and WebKit, and beside them the errors, the bound on a document handed in, and what a caller sees when the core panics. `clusters` is not on that surface yet.

## The parity lane

`tests/parity/parity.json` holds the same files through four surfaces: the Rust library, Python, the command line, and TypeScript. Each runner writes a case's `input` to a file named by `file`, analyzes it through its own surface, and compares the whole `Document`, every summary and every keyphrase result to the fixture's `expect`, after setting `provenance.matra` to the fixture's and clearing `provenance.source.path` (checked first to be the path passed). A case with no `n` or `method` runs each surface's default, so the defaults are held together too: Python's keyword defaults, the library's default method, and the command line's configuration defaults, run with no configuration file. An error case pins the failure's `kind`, `message` and `details`; Python raises them, and the command line writes them as the `error` of its `--json` envelope beside a null `result`, prints `matra: FILE: MESSAGE` on stderr and exits 2.

`tests/parity.rs` runs the library and the command line binary (`cargo test --features cli --test parity -- --ignored`), and `python/tests/test_parity.py` runs Python. `typescript/test/engine.ts` hands over bytes and text rather than a file, so there an oversized input fails the gate on inputs and not the one on reading a file. A surface that drifts fails its own runner. All need the model. With `MATRA_REGENERATE_PARITY=1` the Rust library test rewrites every expectation; read what changed before committing it.

## The CLI lane

There is one command line, compiled into the library and reached from two
launchers: the Rust binary and the Python entry point. They cannot drift in
behaviour, because there is only one implementation. What they can drift on is
the handoff: an exit code lost on the way back, output written to the wrong
stream, a launcher that mangles its arguments.

`tests/cli/missing-file.json` is what `matra analyze` writes under `--json` for
a file that does not exist, byte for byte; `tests/cli.rs` holds it to the
command, and the TypeScript test reads it.

`tests/cli/envelope.json` pins the `--json` envelope for a fixed input. Each
runner writes the fixture's `input` to a file named by `filename`, runs the
`args` against it, and asserts the envelope's five keys, its `format_version`,
its `command`, its `input` (the path it passed), and the structure of `result`:
which keys the domain value carries, how many sections, how many sentences.
`result` is compared structurally rather than byte for byte, because its
contents are the parse, which the parse fixtures already pin.

Token expectations cover the six fields that carry meaning across every
binding: `id`, `text`, `lemma`, `pos`, `head`, `dep`. The remaining CoNLL-U
columns are passed through unmodified and are not asserted, because a model
upgrade may legitimately change them without any binding being at fault.

Floating-point expectations compare within `1e-6`.

## The corpus lane

`tests/corpus/items.json` pins what one document's result looks like when it
crosses a binding: the two item shapes a walk yields (the document itself, or
`DocumentError`'s serde form, `{path, kind, message, details}`), and the kind
vocabulary a consumer branches on instead of reading a message. Both shapes
come from serde, and a binding still puts the path back through its own
filesystem decoding, which is where a key could be renamed or a detail lost on
one side only.

Each runner asserts the vocabulary against its own surface, `Error::kind` in
Rust and `matra.ERROR_KINDS` in Python, and then walks a directory holding one
readable file and one whose bytes are not UTF-8, which is an
`unsupported_format` item with no details, validated against the error schema. The Rust walk stubs the
parser with a provider that returns no sentences, so it needs no model; what it
pins is the shape and the order, not the parse, which the parse fixtures
already cover. That walk runs inside the crate, beside the engine's other
tests (`src/lib.rs`, `a_directory_walk_yields_one_item_per_file`), and
`tests/corpus_conformance.rs` holds the rest of the lane. The Python runner reaches the walk through `Engine.analyze_all(dir=...)`, a
method on a loaded engine, so its directory expectation carries the `model`
marker while the vocabulary and shape assertions run everywhere.

## The model is part of the contract

Every expectation here was produced by UDPipe `english-ewt-ud-2.5-191206`,
verified by SHA-256 at load time. A different model produces a different parse
and these fixtures will fail, correctly. When the pinned model version changes,
regenerate the fixtures in the same commit that changes the pin, and say so in
the commit message.

## Adding a fixture

1. Write the input and the case you want to protect.
2. Generate the expectations from the implementation, then read them. A
   generated expectation you have not checked is not a test, it is a snapshot
   of a bug.
3. Confirm every crust passes before committing.

A fixture earns its place by covering a behaviour a binding could plausibly
break: a field name that differs between languages, a nested structure that
could flatten, a number that could round, an ordering that could drift.
