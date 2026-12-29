# matra

Text in, structured analysis out, in Node.js and in the browser: sentences, tokens with lemmas and parts of speech, dependency trees, readability and other text metrics, summaries and keyphrases. matra's Rust core and the UDPipe parser run as WebAssembly in a worker, so there is no server.

```bash
npm install @mox-labs/matra
```

```js
import { readFile } from 'node:fs/promises';
import { Engine, Input, keyphrases, summarize } from '@mox-labs/matra';

const engine = await Engine.load({ model: await readFile('english-ewt-ud-2.5-191206.udpipe') });
const doc = await engine.analyze(Input.text('The river rose overnight. The old bridge held.'));
const summary = await summarize(doc, { n: 1 });
const phrases = await keyphrases(doc);
engine.close();
```

**The parsing model is not in this package, and is not licensed for commercial use.** You download it once and your program reads it, or your site serves it: 16 MB, by ÚFAL, Charles University, under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). An engine holds about 156 MB of memory until you close it.

- [Analyze text in Node.js or a web page](https://mox-labs.github.io/matra/guides/typescript.html): where to get the model, and a page to copy.
- [Reference](https://mox-labs.github.io/matra/reference/typescript.html): every call, type and error, and the runtimes matra is tested on.

The same analysis is a Rust crate, a Python package and a command line: [matra](https://github.com/mox-labs/matra).

## Licenses

matra is MIT. The two compiled modules in `wasm/` carry their own notices beside them: `udpipe.LICENSE` for UDPipe (Mozilla Public License 2.0, with where to get its source), `matra.LICENSE` for the Rust crates in matra's core, and `rust-std.LICENSE.html` for the Rust standard library.
