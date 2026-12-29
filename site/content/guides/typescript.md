# Analyze text in Node.js or a web page

Install matra from npm, give it the parsing model, and analyze text in a Node.js program or in a page. matra runs as WebAssembly in a worker, so there is no server and nothing to compile. [TypeScript](../reference/typescript.md) lists every call, type and error, and the runtimes matra is tested on.

## Before you ship it: the model

The npm package does not contain the parsing model and never downloads one on its own. You supply it: you download the file once, and your program reads it or your site serves it. Two things follow.

- **The model is not licensed for commercial use.** matra's code is MIT. The model is a separate work from [ÚFAL, Charles University](https://hdl.handle.net/11234/1-3131), under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). Whoever serves the file to visitors is distributing it, and its terms on attribution, sharing alike and non-commercial use apply to them. Read the license first.
- **It is large.** A page that analyzes text downloads the model, 16 MB that compression does not reduce, and then holds about 156 MB of memory until you close the engine. Load it when a visitor asks for an analysis, not when the page opens. A page that only calls `summarize` or `keyphrases` on a document analyzed elsewhere needs no model.

## Install matra and download the model

Start in an empty directory, with [Node.js](https://nodejs.org/) 26:

```bash
npm init --yes --init-type module
npm install @mox-labs/matra@0.4
curl -Lo english-ewt-ud-2.5-191206.udpipe "https://lindat.mff.cuni.cz/repository/server/api/core/bitstreams/handle/11234/1-3131/english-ewt-ud-2.5-191206.udpipe?sequence=17&isAllowed=y"
```

matra checks the file against a pinned SHA-256 before it loads it and refuses any other, so a download that was cut short fails as `model_invalid`. If you have used matra from Python, Rust or the command line, the same file is already in `~/.local/share/matra/models/`, or where `matra config show` says.

## Analyze text in Node.js

`analyze.mjs`:

```javascript
import { readFile } from 'node:fs/promises';
import { Engine, Input, keyphrases, summarize } from '@mox-labs/matra';

const model = await readFile('english-ewt-ud-2.5-191206.udpipe');
const engine = await Engine.load({ model });

const doc = await engine.analyze(Input.text('The river rose overnight. The old bridge held.'));
console.log(doc.metrics.total_words, 'words');

const [sentence] = doc.sections[0].paragraphs[0].sentences;
for (const { text, lemma, pos, dep } of sentence.tokens) console.log(text, lemma, pos, dep);

const { sentences } = await summarize(doc, { n: 1 });
console.log(sentences[0].text);
const { phrases } = await keyphrases(doc);
console.log(phrases.map(({ phrase }) => phrase));

engine.close();
```

```bash
node analyze.mjs
```

It prints:

```text
8 words
The the DET det
river river NOUN nsubj
rose rise VERB root
overnight overnight ADV advmod
. . PUNCT punct
The river rose overnight.
[ 'old bridge', 'river' ]
```

Until you call `engine.close()`, its worker keeps the process running. To analyze a file, pass its bytes: `Input.bytes(await readFile('essay.md'))` detects Markdown and plain text.

## Use it from TypeScript

The package carries its own types, so a typed program needs only the compiler and Node.js's types:

```bash
npm install --save-dev typescript @types/node
```

`tsconfig.json`:

```json
{
	"compilerOptions": {
		"strict": true,
		"module": "nodenext",
		"target": "es2024",
		"types": ["node"]
	},
	"include": ["failures.ts"]
}
```

A failure matra reports is a `MatraError`. Branch on its `kind`, not its message:

`failures.ts`:

```typescript
import { readFile } from 'node:fs/promises';
import { Engine, Input, isDocumentError, MatraError, type Document } from '@mox-labs/matra';

async function open(path: string): Promise<Engine> {
	try {
		return await Engine.load({ model: await readFile(path) });
	} catch (error) {
		if (error instanceof MatraError && error.kind === 'model_invalid')
			console.error(`${path} is not the model matra pins: download it again`);
		throw error;
	}
}

const engine = await open('english-ewt-ud-2.5-191206.udpipe');
const analyzed: Document[] = [];

// One item for each input, in order. A document that fails is an item, not the end.
const inputs = [Input.text('The bridge held.'), Input.bytes(new TextEncoder().encode('%PDF-1.7'))];
for await (const item of engine.analyzeAll(inputs)) {
	if (isDocumentError(item)) console.log(item.kind, item.details.format);
	else analyzed.push(item);
}
console.log(analyzed.length, 'analyzed');
engine.close();
```

```bash
npx tsc
node failures.js
```

It prints:

```text
unsupported_format pdf
1 analyzed
```

## Analyze text in a page

A page needs a bundler, which finds the worker and the two `.wasm` files inside the package and gives each an address. This one uses [Vite](https://vite.dev/), with no configuration:

```bash
npm install --save-dev vite
mkdir public
cp english-ewt-ud-2.5-191206.udpipe public/
```

Vite serves what is in `public/` from the root of the site, so the page reads the model from your own origin. The model's publisher refuses requests from other sites, so a page cannot fetch it from there. If the file is on another origin of yours, that server has to allow the page with a CORS header.

`index.html`:

```html
<!doctype html>
<html lang="en">
	<meta charset="utf-8" />
	<title>matra</title>
	<textarea>The river rose overnight. The old bridge held.</textarea>
	<button>Analyze</button>
	<output></output>
	<p>
		Parsing model: <a href="https://hdl.handle.net/11234/1-3131">english-ewt-ud-2.5-191206</a>, ÚFAL,
		Charles University, <a href="https://creativecommons.org/licenses/by-nc-sa/4.0/">CC BY-NC-SA 4.0</a>.
	</p>
	<script type="module" src="/main.ts"></script>
</html>
```

`main.ts`:

```typescript
import { Engine, Input } from '@mox-labs/matra';

const text = document.querySelector('textarea')!;
const button = document.querySelector('button')!;
const output = document.querySelector('output')!;

let loading: Promise<Engine> | undefined;

button.onclick = async () => {
	output.textContent = 'Loading…';
	try {
		loading ??= Engine.load({ model: '/english-ewt-ud-2.5-191206.udpipe' });
		const doc = await (await loading).analyze(Input.text(text.value));
		output.textContent = `${doc.metrics.total_words} words, ${doc.metrics.total_sentences} sentences`;
	} catch (error) {
		loading = undefined; // The next click tries again.
		output.textContent = String(error);
	}
};
```

```bash
npx vite
```

Open the address it prints and press **Analyze**: the page says `8 words, 2 sentences`. `npx vite build` writes the site to `dist/`, the model with it.

The engine is loaded once and kept, because loading takes about a second after the download. Call `engine.close()` when the page is done with it, and the memory is given back.

matra is tested with Vite 8. Other bundlers are untested; one has to turn `new Worker(new URL('./worker.js', import.meta.url))` and `new URL('x.wasm', import.meta.url)` into files it serves. Importing matra from a CDN does not work: a browser does not start a worker from another origin.

## When it fails

| What you see | What it means |
|---|---|
| `MatraError`, `model_invalid` | The bytes are not the pinned model: a partial download, another model, or a server's error page sent with status 200. |
| `MatraError`, `io` | The model's address gave no model; `details.cause` has the HTTP status or the network error. |
| `TypeError`, `` `model` is not a URL `` | In Node.js, `model` was given a file's path. Pass the file's bytes. |
| `CompileError` naming `exnref` or `noexternref` | The runtime is too old for the parser's WebAssembly. [Runtimes](../reference/typescript.md#runtimes) lists what is tested. |
| `MatraClosedError` | The engine was closed, by you or by what its `cause` names. Load another. |
