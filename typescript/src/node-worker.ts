/** The worker an `Engine` runs in, in Node.js. */
import { parentPort } from 'node:worker_threads';
import { read } from './node-files.ts';
import { serve } from './serve.ts';

const parser = new WebAssembly.Module(await read('udpipe.wasm'));
parentPort?.on(
	'message',
	serve((reply) => parentPort?.postMessage(reply), {
		instantiateWasm: (imports, started) => started(new WebAssembly.Instance(parser, imports))
	})
);
