/** The entry for Node.js. */
import { Worker } from 'node:worker_threads';
import { startWorkerWith } from './engine.ts';
import './node-files.ts';

startWorkerWith((reply, failed) => {
	const worker = new Worker(new URL('./node-worker.ts', import.meta.url));
	return worker.on('message', reply).on('error', failed);
});

export * from './index.ts';
