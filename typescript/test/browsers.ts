/**
 * Both lanes in Chromium, Firefox and WebKit, on a page and in a module
 * worker: `node test/browsers.ts`, after scripts/build-wasm.sh. The browsers are
 * the builds the pinned playwright-core names, installed on the first run.
 * With MATRA_TEST_CHROME set, the Chrome installed on this machine runs them too.
 */
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { chromium, firefox, webkit, type BrowserType } from 'playwright-core';
import { inputs, serveTree } from './server.ts';

const cli = fileURLToPath(new URL('../node_modules/playwright-core/cli.js', import.meta.url));
const browsers = ['chromium-headless-shell', 'firefox', 'webkit'];
const install = [cli, 'install', '--no-remove', ...browsers];
if (spawnSync(process.execPath, install, { stdio: 'inherit' }).status !== 0)
	throw new Error('could not install the browsers');

/** What the page and the worker both run: the package as it lies in the tree, its types stripped. */
const LANES = `
	const json = async (path) => (await fetch(path)).json();
	const matra = await import('/typescript/src/index.ts');
	const debug = {
		...(await import('/target/wasm-debug/src/index.ts')),
		...(await import('/target/wasm-debug/src/core.ts')),
		...(await import('/target/wasm-debug/src/engine.ts'))
	};
	const failed = (error) => error + '\\n' + error.stack;
	export async function run(brief) {
		const outcomes = await (await import('/typescript/test/outcomes.ts')).run(
			matra,
			debug,
			await json('/spec/tests/outcomes/outcomes.json'),
			await json('/spec/schema/v2/error.schema.json')
		).catch(failed);
		const engine = await (await import('/typescript/test/engine.ts')).run({
			matra,
			debug,
			startFaulty: (load) => (reply, failed) => {
				const url = '/typescript/test/faulty-worker.ts?load=' + load;
				const worker = new Worker(url, { type: 'module' });
				worker.onmessage = ({ data }) => reply(data);
				worker.onerror = (event) => failed(new Error(event.message));
				return worker;
			},
			origin: location.origin,
			brief,
			...(await json('/inputs.json'))
		}).catch(failed);
		return [outcomes, engine];
	}
`;
const { server, origin } = await serveTree({
	'/index.html': '<!doctype html><title>matra</title>',
	'/inputs.json': JSON.stringify(inputs),
	'/lanes.js': LANES,
	'/worker.js': `import { run } from '/lanes.js'; postMessage(await run(true));`
});

const IN_PAGE = `import('/lanes.js').then(({ run }) => run(false))`;
const IN_WORKER = `new Promise((resolve, reject) => {
	const worker = new Worker('/worker.js', { type: 'module' });
	worker.onmessage = ({ data }) => resolve(data);
	worker.onerror = (event) => reject(new Error(event.message));
})`;
const runs: { engine: BrowserType; channel?: string }[] = [chromium, firefox, webkit].map((engine) => ({ engine }));
if (process.env.MATRA_TEST_CHROME) runs.push({ engine: chromium, channel: 'chrome' });
const answers = await Promise.all(
	runs.map(async ({ engine, channel }) => {
		const browser = await engine.launch(channel ? { channel } : {});
		const page = await browser.newPage();
		await page.goto(`${origin}/index.html`);
		const lines = [];
		for (const [where, lane] of Object.entries({ page: IN_PAGE, worker: IN_WORKER }))
			for (const answer of (await page.evaluate(lane)) as string[])
				lines.push(`${channel ?? engine.name()} ${browser.version()}, ${where}: ${answer}`);
		await browser.close();
		return lines;
	})
);
server.close();
const lines = answers.flat();
console.log(lines.join('\n'));
if (lines.length !== 4 * runs.length || !lines.every((line) => line.includes(': ok; '))) process.exit(1);
