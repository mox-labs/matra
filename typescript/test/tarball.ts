/**
 * The npm package as a user gets it: `node test/tarball.ts TARBALL`, after
 * scripts/build-npm.sh. Follows site/content/guides/typescript.md in an empty
 * directory, with its files and its commands' tools, and holds each program to
 * the output the guide prints: a Node.js program, a strict TypeScript one, and
 * a page Vite serves and builds, in Chromium.
 */
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdir, mkdtemp, readFile, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { model } from './server.ts';

const tarball = resolve(process.argv[2]!);
const tools = fileURLToPath(new URL('../node_modules/', import.meta.url));
const guide = await readFile(new URL('../../site/content/guides/typescript.md', import.meta.url), 'utf8');

const project = await mkdtemp(join(tmpdir(), 'matra-npm-'));
const run = (command: string, ...args: string[]) =>
	execFileSync(command, args, { cwd: project, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
const node = (...args: string[]) => run(process.execPath, ...args);

run('npm', 'init', '--yes', '--init-type', 'module');
run('npm', 'install', '--offline', '--no-audit', '--no-fund', tarball);
// The guide installs these from npm; here they are the pinned ones.
await symlink(join(tools, '@types'), join(project, 'node_modules/@types'));

// A block under a line that names a file is that file.
const files = [...guide.matchAll(/^`([\w.]+)`:\n\n```\w+\n(.*?)^```$/gms)];
assert.deepEqual(
	files.map(([, name]) => name),
	['analyze.mjs', 'tsconfig.json', 'failures.ts', 'index.html', 'main.ts']
);
assert.equal(guide.match(/^ *```(type|java)script/gm)?.length, 3, 'a program in the guide has no file name, so nothing runs it');
const readme = await readFile(new URL('../../README.md', import.meta.url), 'utf8');
const typed = [...readme.matchAll(/^```(?:ts|typescript)\n(.*?)^```$/gms)].map(([, text], n) => ['', `readme${n}.ts`, text!]);
assert.ok(typed.length > 0, 'the README has no TypeScript example');
for (const [, name, text] of [...files, ...typed]) await writeFile(join(project, name!), text!);
const printed = [...guide.matchAll(/^It prints:\n\n```text\n(.*?)^```$/gms)].map(([, text]) => text);
const name = 'english-ewt-ud-2.5-191206.udpipe';
await mkdir(join(project, 'public'));
for (const at of [name, `public/${name}`]) await writeFile(join(project, at), model);

const tsc = join(tools, 'typescript/bin/tsc');
assert.equal(node('analyze.mjs'), printed[0]);
// A program given on the command line, whose flags its worker must not take.
node('--input-type=module', '--eval', files[0]![2]!);
node(tsc);
assert.equal(node('failures.js'), printed[1]);
node(tsc, '--noEmit', '--strict', '--ignoreConfig', '--module', 'preserve', '--target', 'es2024', '--lib', 'es2024,dom', 'main.ts', ...typed.map(([, name]) => name!));
console.log(`node ${process.version}: a program, and a strict TypeScript one, from ${tarball}`);

const vite = join(tools, 'vite/bin/vite.js');
node(vite, 'build', '--logLevel', 'warn');
const browser = await chromium.launch({ channel: 'chromium' });
for (const [command, port] of [['dev', 5291], ['preview', 5292]] as const) {
	const server = spawn(process.execPath, [vite, command, '--port', `${port}`, '--strictPort'], {
		cwd: project,
		stdio: ['ignore', 'pipe', 'inherit']
	});
	try {
		for await (const line of server.stdout) if (`${line}`.includes(`${port}`)) break;
		const page = await browser.newPage();
		await page.goto(`http://localhost:${port}/`);
		await page.click('button');
		await page.waitForFunction(() => !/^(Loading…)?$/.test(document.querySelector('output')!.textContent!));
		assert.equal(await page.textContent('output'), '8 words, 2 sentences');
		console.log(`chromium ${browser.version()}: the page, from vite ${command}`);
	} finally {
		server.kill();
	}
}
await browser.close();
