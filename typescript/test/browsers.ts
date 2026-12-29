/**
 * The outcome lane in Chromium, Firefox and WebKit, on a page and in a module
 * worker: `node test/browsers.ts`, after scripts/build-wasm.sh. The browsers are
 * the builds the pinned playwright-core names, installed on the first run.
 */
import { spawnSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { stripTypeScriptTypes } from 'node:module';
import type { AddressInfo } from 'node:net';
import { extname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium, firefox, webkit } from 'playwright-core';

const cli = fileURLToPath(new URL('../node_modules/playwright-core/cli.js', import.meta.url));
const browsers = ['chromium-headless-shell', 'firefox', 'webkit'];
const install = [cli, 'install', '--no-remove', ...browsers];
if (spawnSync(process.execPath, install, { stdio: 'inherit' }).status !== 0)
	throw new Error('could not install the browsers');

/** What the page and the worker both run: the package as it lies in the tree, its types stripped. */
const LANE = `
	const json = async (path) => (await fetch(path)).json();
	const { run } = await import('/typescript/test/outcomes.ts');
	const debug = {
		...(await import('/target/wasm-debug/src/index.ts')),
		...(await import('/target/wasm-debug/src/core.ts'))
	};
	const answer = await run(
		await import('/typescript/src/index.ts'),
		debug,
		await json('/spec/tests/outcomes/outcomes.json'),
		await json('/spec/schema/v2/error.schema.json')
	).catch((error) => error + '\\n' + error.stack);
`;
const written: Record<string, string> = {
	'/index.html': '<!doctype html><title>matra</title>',
	'/page.js': `${LANE} export default answer;`,
	'/worker.js': `${LANE} postMessage(answer);`
};
const TYPES: Record<string, string> = {
	'.html': 'text/html',
	'.js': 'text/javascript',
	'.json': 'application/json',
	'.ts': 'text/javascript',
	'.wasm': 'application/wasm'
};
const server = createServer(async (request, response) => {
	const { pathname } = new URL(request.url ?? '/', 'http://localhost');
	const type = extname(pathname);
	try {
		const body = written[pathname] ?? (await readFile(new URL(`../..${pathname}`, import.meta.url)));
		response.setHeader('content-type', TYPES[type] ?? 'text/plain');
		response.end(type === '.ts' ? stripTypeScriptTypes(String(body)) : body);
	} catch (error) {
		response.writeHead(404).end(String(error));
	}
});
await new Promise<void>((listening) => server.listen(0, '127.0.0.1', listening));
const origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;

const IN_PAGE = `import('/page.js').then((lane) => lane.default)`;
const IN_WORKER = `new Promise((resolve, reject) => {
	const worker = new Worker('/worker.js', { type: 'module' });
	worker.onmessage = ({ data }) => resolve(data);
	worker.onerror = (event) => reject(new Error(event.message));
})`;
const answers = await Promise.all(
	[chromium, firefox, webkit].map(async (engine) => {
		const browser = await engine.launch();
		const page = await browser.newPage();
		await page.goto(`${origin}/index.html`);
		const lines = [];
		for (const [where, lane] of Object.entries({ page: IN_PAGE, worker: IN_WORKER }))
			lines.push(`${engine.name()} ${browser.version()}, ${where}: ${await page.evaluate(lane)}`);
		await browser.close();
		return lines;
	})
);
server.close();
const lines = answers.flat();
console.log(lines.join('\n'));
if (lines.length !== 6 || !lines.every((line) => line.includes(': ok; '))) process.exit(1);
