/** The core compiled to WebAssembly: started once, and asked one thing at a time. */
import start, * as core from '../wasm/matra.js';
import { MatraError, MatraPanicError } from './error.ts';

let read: (() => Promise<BufferSource>) | undefined;

/** Take the compiled core from `source`, where it cannot be fetched from beside this module. */
export function readCoreWith(source: () => Promise<BufferSource>): void {
	read = source;
}

let started: Promise<unknown> | undefined;

/** What `call` returns, read from its JSON. */
export async function ask(call: (glue: typeof core) => string): Promise<unknown> {
	return JSON.parse(await answer(call));
}

/**
 * What `call` returns.
 *
 * The core throws the text of a failure it reports. Anything else thrown means
 * it stopped where it should not have, so the instance is discarded and the
 * next call runs on a fresh one.
 */
export async function answer(call: (glue: typeof core) => string): Promise<string> {
	started ??= start(read && { module_or_path: read() });
	try {
		await started;
	} catch (error) {
		started = undefined; // The next call tries again.
		throw error;
	}
	try {
		return call(core);
	} catch (cause) {
		if (typeof cause === 'string') throw new MatraError(JSON.parse(cause));
		const { message, location } = JSON.parse(core.discard() ?? '{}');
		throw new MatraPanicError(message ?? String(cause), location ?? '', cause);
	}
}
