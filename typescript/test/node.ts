/** Both lanes in Node: `node test/node.ts`, after scripts/build-wasm.sh. */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { Worker } from 'node:worker_threads';

import fixture from '../../spec/tests/outcomes/outcomes.json' with { type: 'json' };
import errorSchema from '../../spec/schema/v2/error.schema.json' with { type: 'json' };
import * as matra from '../src/node.ts';
import { run as runEngine } from './engine.ts';
import { run } from './outcomes.ts';
import { inputs, serveTree } from './server.ts';

const debugBuild = new URL('../../target/wasm-debug/', import.meta.url);
const { ask, readCoreWith }: typeof import('../src/core.ts') = await import(`${debugBuild}src/core.ts`);
const { startWorkerWith }: typeof import('../src/engine.ts') = await import(`${debugBuild}src/engine.ts`);
const debug: typeof import('../src/index.ts') = await import(`${debugBuild}src/index.ts`);

// A core that could not be read is asked for again by the next call.
readCoreWith(() => Promise.reject(new Error('unread')));
await assert.rejects(debug.summarize({} as matra.Document), /unread/);
readCoreWith(() => readFile(new URL('wasm/matra_bg.wasm', debugBuild)));

console.log(`node ${process.version}: ${await run(matra, { ...debug, ask }, fixture, errorSchema)}`);

const { server, origin } = await serveTree();

// A Buffer's `slice` copies nothing, and the caller's stays the caller's.
const model = Buffer.from(await (await fetch(`${origin}/model`)).arrayBuffer());
(await matra.Engine.load({ model })).close();
assert.equal(model.length, 16_309_608);
await assert.rejects(matra.Engine.load({ model: './a/path.udpipe' }), /pass its bytes/);

const answer = await runEngine({
	matra,
	debug: { ...debug, startWorkerWith },
	startFaulty: (load) => (reply, failed) =>
		new Worker(new URL('./faulty-node-worker.ts', import.meta.url), { workerData: load })
			.on('message', reply)
			.on('error', failed),
	origin,
	...inputs
});
console.log(`node ${process.version}, the parser: ${answer}`);
// With every engine closed, nothing but the server keeps this process alive.
server.close();
server.closeAllConnections();
