/** `src/node-worker.ts` around faults.ts. */
import { parentPort, workerData } from 'node:worker_threads';
import { read } from '../../target/wasm-debug/src/node-files.ts';
import { serve } from '../../target/wasm-debug/src/serve.ts';
import { faulty } from './faults.ts';

const parser = new WebAssembly.Module(await read('udpipe.wasm'));
const options = faulty(workerData, {
	instantiateWasm: (imports, started) => started(new WebAssembly.Instance(parser, imports))
});
parentPort?.on('message', serve((reply) => parentPort?.postMessage(reply), options));
