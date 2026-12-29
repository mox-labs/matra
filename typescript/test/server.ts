/**
 * What both runners share: the inputs of the parser's test, and a local server
 * that serves the tree with its types stripped, and the parsing model from the
 * place the command line keeps it (scripts/ and CI fetch it; it is in no
 * repository and no package).
 */
import { readdir, readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { stripTypeScriptTypes } from 'node:module';
import type { AddressInfo } from 'node:net';
import { homedir } from 'node:os';
import { extname, join } from 'node:path';

const root = new URL('../../', import.meta.url);
const json = async (path: string) => JSON.parse(await readFile(new URL(path, root), 'utf8'));

const { MATRA_MODEL_DIR, MATRA_DATA_DIR, XDG_DATA_HOME } = process.env;
const data = MATRA_DATA_DIR ?? join(XDG_DATA_HOME ?? join(homedir(), '.local/share'), 'matra');
export const model = await readFile(
	join(MATRA_MODEL_DIR ?? join(data, 'models'), 'english-ewt-ud-2.5-191206.udpipe')
);

const tests = (await readdir(new URL('spec/tests/', root))).filter((file) => file.endsWith('.json'));
export const inputs = {
	fixtures: await Promise.all(tests.map((file) => json(`spec/tests/${file}`))),
	parity: await json('spec/tests/parity/parity.json'),
	long: await readFile(new URL('site/inputs/federalist-10.txt', root), 'utf8')
};

const TYPES: Record<string, string> = {
	'.html': 'text/html',
	'.js': 'text/javascript',
	'.json': 'application/json',
	'.ts': 'text/javascript',
	'.wasm': 'application/wasm'
};

/** Serve `written` and the tree. */
export async function serveTree(written: Record<string, string> = {}) {
	const server = createServer(async (request, response) => {
		const { pathname } = new URL(request.url ?? '/', 'http://localhost');
		const type = extname(pathname);
		if (pathname === '/model') return response.end(model);
		if (pathname === '/cut') {
			response.writeHead(200, { 'content-length': model.length });
			return response.write(model.subarray(0, 1000), () => response.destroy());
		}
		if (pathname === '/endless') {
			const more = () => {
				while (!response.destroyed && response.write(Buffer.alloc(1 << 20)));
			};
			response.on('drain', more).on('close', () => response.destroy());
			return more();
		}
		try {
			const body = written[pathname] ?? (await readFile(new URL(`.${pathname}`, root)));
			response.setHeader('content-type', TYPES[type] ?? 'text/plain');
			response.end(type === '.ts' ? stripTypeScriptTypes(String(body)) : body);
		} catch (error) {
			response.writeHead(404).end(String(error));
		}
	});
	await new Promise<void>((listening) => server.listen(0, '127.0.0.1', listening));
	return { server, origin: `http://127.0.0.1:${(server.address() as AddressInfo).port}` };
}
