# TypeScript

The npm package `@mox-labs/matra`: its calls, types, errors, limits and tested runtimes. [Analyze text in Node.js or a web page](../guides/typescript.md) has the steps, from the install to a working page.

The package says what Rust and Python say, in TypeScript's case. Every call returns a promise, because the parser runs in a worker, and a `Document` is plain data: the JSON `matra analyze --json` prints as `result`, with no methods.

## Exports

| Export | What it is |
|---|---|
| `Engine` | The parser and its model, in a worker |
| `Input` | One document to analyze |
| `summarize`, `keyphrases` | Outcomes of a document; neither needs an engine or the model |
| `isDocumentError` | Tells a failed item of `analyzeAll` from a document |
| `MatraError`, `MatraPanicError`, `MatraClosedError` | [What a call rejects with](#errors) |
| `limits` | [The bounds matra keeps](#limits) |
| `Document`, `Token`, `Summary`, `Keyphrases`, `Provenance` and the rest | Types only, generated from the [JSON Schemas](https://github.com/mox-labs/matra/tree/main/spec/schema/v2) |

`clusters`, a file or directory input, and configuration are in Rust, Python and the command line only.

## `Engine`

| Call | Returns | Behavior |
|---|---|---|
| `Engine.load({ model })` | `Promise<Engine>` | `model` is the pinned parsing model: its bytes (an `ArrayBuffer` or a `Uint8Array`), or an address `fetch` can read, relative to the page. Any other bytes are refused before they are loaded. There is no default address. |
| `engine.analyze(input)` | `Promise<Document>` | One document. Calls run one at a time, in the order they are made. |
| `engine.analyzeAll(inputs)` | `AsyncGenerator<Document \| DocumentError>` | One item for each input, in order. An input is taken when its item is asked for. A document that fails is an item, `{ path, kind, message, details }`, and the rest go on. |
| `engine.close()` | nothing | Ends the worker and gives its memory back. A call it has not answered rejects. Closing again does nothing. |

A closed engine does not reopen. In Node.js an open engine keeps the process running.

## `Input`

| Constructor | Reads |
|---|---|
| `Input.text(text, { format })` | A string, as `plain_text` unless `format` says otherwise |
| `Input.bytes(data, { format })` | A file's bytes, whose format is detected unless `format` names one |
| `Input.blocks(blocks)` | Headings and paragraphs you supply, in the shape of the [blocks schema](https://github.com/mox-labs/matra/blob/main/spec/schema/v2/blocks.schema.json) |

`format` is `markdown`, `plain_text` or `blocks`. Pass a file's bytes rather than its decoded text, so that text that is not UTF-8 is reported and not replaced. Spans count UTF-8 bytes, not the units of a JavaScript string.

## Outcomes

| Call | Returns | `method` |
|---|---|---|
| `summarize(doc, { n = 3, method })` | `Promise<Summary>` | `tfidf` (the default) or `textrank` |
| `keyphrases(doc, { n = 10, method })` | `Promise<Keyphrases>` | `rake` (the default) or `yake` |

`doc` may come from anywhere matra wrote it: this package, a file of `matra analyze --json`, a server running Python. The result's `provenance` is what that document says of itself. Both run on the calling thread. A document may be at most 64 MiB of JSON.

## Errors

| Class | When | Carries |
|---|---|---|
| `MatraError` | A failure matra reports | `kind`, `message` and `details`, as [Errors](errors.md) lists them |
| `MatraPanicError` | A defect in matra; please report it | `message`, `location` in matra's source, and `cause` |
| `MatraClosedError` | A call on a closed engine | `cause`: the error that closed it, or `undefined` when `close()` did |

A panic, or a stop inside the parser, closes the engine: the call that met it rejects with that error, and every later call with a `MatraClosedError`. An ordinary failure leaves the engine working. Each class sets its own `name`, for a program that holds two copies of the package.

## Limits

`limits` holds the bounds Rust's `domain::limits` holds, in TypeScript's case: `limits.maxInputBytes` is 8,388,608. No setting changes one.

## Runtimes

| Runtime | Tested in continuous integration |
|---|---|
| Node.js | 26 |
| Browsers | The Chromium, Firefox and WebKit builds Playwright ships, and Chrome |
| Bundler | Vite 8, its development server and its build |

The parser needs a WebAssembly instruction for exceptions that is recent, so an older runtime fails to load it with a `CompileError`. Node.js 24.0.0 does; 24.24.0 and 22.24.0 ran the guide's first program when tried by hand. Safari itself, phones, other bundlers, Deno, Bun and edge runtimes are untested.

## Costs

| | Size |
|---|---|
| The parsing model, which you serve | 16.3 MB, and compression does not reduce it |
| The parser and matra's core | 2.5 MB of WebAssembly; about 760 KB with brotli |
| Memory an open engine holds | about 156 MB, more after a long document |

The model is by ÚFAL, Charles University, under CC BY-NC-SA 4.0, which does not permit commercial use; [Model licenses](platforms.md#model-licenses) has its source. The package holds no copy of it.

## What the package holds

The compiled JavaScript and its type declarations in `src/`, and in `wasm/` the two modules, `matra_bg.wasm` and `udpipe.wasm`, each with the notices of what is compiled into it. It has no dependencies. `package.json` exports one entry, which is Node.js's in Node.js and the browser's elsewhere. npm shows the build each version came from; [Verifying a release](https://github.com/mox-labs/matra/blob/main/SECURITY.md#verifying-a-release) has the check to run yourself.
