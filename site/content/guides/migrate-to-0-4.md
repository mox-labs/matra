# Migrate from 0.3 to 0.4

Most code moves from 0.3 to 0.4 by changing the version number, but a few answers change with no warning. If you call matra on files or ordinary text, let it choose the format or name one it reads, and never read a token's `deps` or compare the schema version, you have nothing to change but the version.

To find out, run this at the root of your code. No match means you have no code to change. Each match names the section to read.

```bash
grep -rnE --exclude-dir={.git,target,.venv,node_modules} "\bdeps\b|['\"]2\.0['\"]|format_unknown|--format|format ?=|Input::text|analyze(_all)?\(|--depth|serde_json::from_|<(Document|Summary|Keyphrases|Clusters)>|summary_method\(|keyphrases_method\(|Decomposer for|NlpProvider for|Provenance::new|HearstPattern|FormatName|defs/(Heading|Paragraph)" .
```

| Match | Section |
|---|---|
| `deps` | [An absent `deps` is empty](#an-absent-deps-is-empty) |
| `"2.0"` | [The schema is 2.1](#the-schema-is-21) |
| `Input::text`, `analyze(`, `analyze_all(` | [Text that opens like a PDF](#text-that-opens-like-a-pdf), only if you pass text you did not write |
| `format_unknown`, `--format`, `format=` | [An unknown format](#an-unknown-format), only if you handle the failure |
| `--depth`, `serde_json::from_`, `<Document>` and its siblings | [Saved documents](#saved-documents), only if you read them back in Rust |
| `summary_method(`, `keyphrases_method(` | [The configured method](#the-configured-method) |
| `Decomposer for`, `NlpProvider for` | [A reader or parser of your own](#a-reader-or-parser-of-your-own) |
| `Provenance::new` | [Provenance built by hand](#provenance-built-by-hand) |
| `HearstPattern`, `FormatName`, `defs/` | [Python types and schema names](#python-types-and-schema-names) |

## Update the version

```bash
cargo add matra@0.4                                   # was matra@0.3
cargo install matra --version '^0.4' --features cli   # was '^0.3'
pip install 'matra>=0.4'                              # was 'matra>=0.3'
```

## Silent changes

Nothing warns you about these: the code runs and gives a different answer.

### An absent `deps` is empty

Affects Rust, Python and the command line. matra's parser has no enhanced dependency graph to report. 0.3 wrote `_` in every token's `deps`; 0.4 leaves it empty, as `misc` already was. A comparison with `_` is now always false.

```rust
if token.deps == "_" { /* 0.3: absent */ }
if token.deps.is_empty() { /* 0.4: absent */ }
```

```python
if token["deps"] == "_": ...  # 0.3: absent
if not token["deps"]: ...     # 0.4: absent
```

```bash
jq '.. | objects | select(.deps == "_")'   # 0.3: absent
jq '.. | objects | select(.deps == "")'    # 0.4: absent
```

Code that writes a CoNLL-U file now writes the `_` itself, or column 9 comes out empty. Documents you saved with 0.3 still hold `_`, so code that reads both tests for both.

### The schema is 2.1

Affects code that compares `provenance.schema` with `"2.0"`, or refuses a key it does not know. The schema is `"2.1"`, and `provenance` gains `reader`, which names what read the input. Compare the major only, and ignore unknown keys.

```rust
doc.provenance.schema == "2.0";            // 0.3
doc.provenance.schema.starts_with("2.");   // 0.4
```

```python
doc["provenance"]["schema"] == "2.0"            # 0.3
doc["provenance"]["schema"].startswith("2.")    # 0.4
```

```bash
jq -e '.result.provenance.schema == "2.0"'            # 0.3
jq -e '.result.provenance.schema | startswith("2.")'  # 0.4
```

### Some markdown gives more text

There is nothing to edit. Markdown with a lone carriage return after an indented code block lost the paragraph that followed, and 0.4 reads it. Counts and scores for such a file change, so refresh any you saved.

## Failures at run time

### Text that opens like a PDF

Affects Rust's `Input::text` and Python's `analyze(text)` and `analyze_all(texts=...)`. Text that starts with `%PDF`, or with a DOCX file's signature, is now refused as that format, as the same bytes always were. 0.3 analysed it as prose. You see `Error::UnsupportedFormat` or `matra.UnsupportedFormatError`, `kind` `unsupported_format`, with `format` `pdf` or `docx` in `details`. From `analyze_all` it is one failed item.

If the text really is prose, pass it as a block:

```rust
engine.analyze(Input::text(text, Format::PlainText))?;       // 0.3
engine.analyze(Input::blocks([Block::paragraph(text)]))?;    // 0.4
```

```python
engine.analyze(text)                                             # 0.3
engine.analyze(blocks=[{"kind": "paragraph", "text": text}])     # 0.4
```

A block is one paragraph, so split the text at its blank lines first if it has several.

### An unknown format

Affects Python and the command line, where code handles the failure. A format name matra cannot read is now `unsupported_format` everywhere, with the name in `details.format`.

| Call | 0.3 | 0.4 |
|---|---|---|
| Python, `format="html"` | `InvalidInputError`, `reason` `format_unknown` | `UnsupportedFormatError` |
| Python, `analyze_all(texts=..., format="pdf")` | one failed item per text | `UnsupportedFormatError` from the call |
| command line, `--format pdf` or `--format html` | `kind` `invalid_input`, `reason` `usage` | `kind` `unsupported_format` |

An `except matra.InvalidInputError` no longer catches it. `except ValueError` still does, and the command line still exits 2.

```python unchecked: two except clauses without their try
except matra.InvalidInputError as e:        # 0.3
    print(e.details["reason"])              # format_unknown
except matra.UnsupportedFormatError as e:   # 0.4
    print(e.details["format"])              # html
```

```bash
matra analyze a.txt --format html --json | jq -e '.error.details.reason == "usage"'       # 0.3
matra analyze a.txt --format html --json | jq -e '.error.kind == "unsupported_format"'    # 0.4
```

### Saved documents

Affects Rust code that deserializes a document. Documents saved by 0.3 still read. Two that used to pass now fail:

- A document cut by `matra analyze --json --depth` still reads, but `summarize`, `keyphrases` and `clusters` refuse it when the cut removed what they need, with `kind` `invalid_input` and `reason` `document_cut`. 0.3 returned an empty result. Save the whole document: leave `--depth` out.
- A document, summary, keyphrases or clusters whose `provenance.schema` is not `2.` and a number fails to deserialize, with a `serde` error naming the version.

### Markdown that decodes past the size cap

Affects markdown close to 8 MiB made mostly of character references. The text read from it is now held to the same cap as the input, so it can fail with `kind` `input_too_large` and `what` `input`. Split the file.

## Compile errors in Rust

### The configured method

`Config::summary_method()` and `Config::keyphrases_method()` return the method, not its name. The error is `error[E0308]`, mismatched types. Drop your own match on the name, or call `.name()` for the string.

```rust unchecked: 0.3 code
// 0.3
let method = match cfg.summary_method() {
    "textrank" => SummaryMethod::TextRank,
    _ => SummaryMethod::TfIdf,
};
let name: &str = cfg.keyphrases_method();
```

```rust
// 0.4
let method = cfg.summary_method();
let name: &str = cfg.keyphrases_method().name();
```

### A reader or parser of your own

A reader needs a new method, `identity`, or you see `error[E0046]`, missing `identity`. It is recorded in `provenance.reader`. Put a version in the name, and change it when the reader's output changes.

```rust
impl Decomposer for MyHtml {
    fn decompose(&self, input: &[u8]) -> Result<Read> { todo!("as before") }
    fn identity(&self) -> Identity {                                // new in 0.4
        Identity::new("my-html 1.2", None, None, None)
    }
}
```

Two outputs that 0.3 let through now fail the document with `kind` `parse_failed`:

- `reason` `paragraph_text_mismatch`: a reader's `ReadBlock::paragraph` holds only the start of the text its span covers. End the span where the text ends, or use [`ReadBlock::assembled`](rust.md#bring-your-own-parser-or-reader) if you drop markup.
- `reason` `token_form_mismatch`: a parser returned a token with an empty form. Leave that token out.

A parser of your own should also leave a column empty where it has no value, not `_`. Nothing checks this.

### Provenance built by hand

`Provenance::new` takes the reader's identity second. The error is `error[E0061]`, wrong number of arguments.

```rust unchecked: 0.3 code
// 0.3
Provenance::new(parser, format, source)
```

```rust
// 0.4
Provenance::new(parser, reader, format, source)
```

## Python types and schema names

These change nothing at run time. A type checker or a code generator reports them.

- `HearstPair["pattern"]` is `HearstPattern | str`. Code that passes it on as a `HearstPattern` needs a check first, or a `str` annotation.
- `FormatName` gains `pdf` and `docx`. An exhaustive `match` over it needs a case for them.
- In `matra --schema blocks`, the definitions `Heading` and `Paragraph` are `HeadingBlock` and `ParagraphBlock`. Update a `$ref` to `#/$defs/Heading`.
