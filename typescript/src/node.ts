/** The entry for Node.js. */
import { Worker } from 'node:worker_threads';
import { startWorkerWith } from './engine.ts';
import './node-files.ts';

startWorkerWith((reply, failed) => {
	// Not the program's own flags: `--input-type`, for one, stops a worker that is a file.
	const worker = new Worker(new URL('./node-worker.ts', import.meta.url), { execArgv: [] });
	return worker.on('message', reply).on('error', failed);
});

export * from './index.ts';
