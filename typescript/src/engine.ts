import { limits } from '../wasm/generated.ts';
import { MatraClosedError, MatraError, MatraPanicError } from './error.ts';
import { bytesOf, contents, type Input } from './input.ts';
import type { Reply, Request } from './serve.ts';
import type { Document, DocumentError } from './types.ts';

/** @internal */
interface EngineWorker {
	postMessage(request: Request, transfer: ArrayBuffer[]): void;
	terminate(): unknown;
}
/** @internal */
type StartWorker = (reply: (reply: Reply) => void, failed: (error: unknown) => void) => EngineWorker;

let startWorker: StartWorker = (reply, failed) => {
	const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
	worker.onmessage = ({ data }) => reply(data);
	worker.onerror = ({ message }) => failed(new Error(message || 'the worker did not start'));
	return worker;
};

/**
 * Start workers with `start`, where they are not started as a browser starts them.
 * @internal
 */
export function startWorkerWith(start: StartWorker): void {
	startWorker = start;
}

/**
 * matra with its parser and a parsing model, in a worker of its own.
 *
 * Calls run one at a time, in the order they are made. Until `close`, the
 * worker holds about 156 MB of WebAssembly memory, more after a long document,
 * and in Node.js keeps the process alive.
 */
export class Engine {
	readonly #worker: EngineWorker;
	/** The calls the worker has not answered, oldest first: it answers in order. */
	readonly #waiting: { resolve: (json: string) => void; reject: (error: unknown) => void }[] = [];
	#loaded = false;
	#closed = false;
	/** What closed the engine, unless `close` did. */
	#cause: MatraError | MatraPanicError | undefined;

	private constructor() {
		this.#worker = startWorker(
			(reply) => this.#settle(reply),
			(error) => this.#settle({ failure: error })
		);
	}

	/**
	 * Start an engine with the parsing model matra pins, and no other: anything
	 * else is refused as `model_invalid` before it is loaded. The package holds
	 * no copy of the model and knows no address for one.
	 *
	 * `model` is the model's bytes, or an address `fetch` can read, relative to
	 * the page. In Node.js, whose `fetch` reads no file, pass a file's bytes. An
	 * address that gives no model is an `io` failure.
	 */
	static async load({ model }: { model: string | URL | ArrayBuffer | Uint8Array }): Promise<Engine> {
		const base = globalThis.document?.baseURI ?? globalThis.location?.href;
		if (typeof model === 'string' && !URL.canParse(model, base))
			throw new TypeError(`\`model\` is not a URL: ${model}. For a file in Node.js, pass its bytes, as readFile gives them`);
		const copy =
			typeof model === 'string' || model instanceof URL
				? new URL(model, base).href
				: new Uint8Array(bytesOf(model)); // Not `slice`, which on a Node.js Buffer copies nothing.
		const engine = new Engine();
		try {
			await engine.#ask({ model: copy }, typeof copy === 'string' ? [] : [copy.buffer]);
		} catch (error) {
			engine.close();
			throw error;
		}
		engine.#loaded = true;
		return engine;
	}

	/** Analyze one document. */
	async analyze(input: Input): Promise<Document> {
		this.#check();
		const { input: bytes, format } = contents(input);
		const [limit, actual] = [limits.maxInputBytes, bytes.length];
		if (actual > limit)
			throw new MatraError({
				kind: 'input_too_large',
				message: `input too large: ${actual} > limit ${limit}`,
				details: { what: 'input', limit, actual }
			});
		const copy = new Uint8Array(bytes);
		return JSON.parse(await this.#ask({ input: copy, format }, [copy.buffer])) as Document;
	}

	/**
	 * Analyze many documents, one item for each, in order. An input is taken
	 * when its item is asked for. A document that fails is an item, which
	 * `isDocumentError` tells from a document; an engine that closes, or
	 * `inputs` throwing, ends the iteration.
	 */
	async *analyzeAll(
		inputs: Iterable<Input> | AsyncIterable<Input>
	): AsyncGenerator<Document | DocumentError, void, undefined> {
		this.#check();
		for await (const input of inputs) {
			let item: Document | DocumentError;
			try {
				item = await this.analyze(input);
			} catch (error) {
				if (!(error instanceof MatraError) || error === this.#cause) throw error;
				const { kind, message, details } = error;
				item = { path: null, kind, message, details };
			}
			yield item;
			this.#check();
		}
	}

	/**
	 * End the worker, which gives its memory back. A call it has not answered
	 * rejects with a `MatraClosedError`, as every later call does. Closing again
	 * does nothing.
	 */
	close(): void {
		this.#end(undefined);
	}

	#check(): void {
		if (this.#closed) throw new MatraClosedError(this.#cause);
	}

	#ask(request: Request, transfer: ArrayBuffer[]): Promise<string> {
		return new Promise((resolve, reject) => {
			this.#worker.postMessage(request, transfer);
			this.#waiting.push({ resolve, reject });
		});
	}

	/** Answer the oldest call, and close the engine after a failure nothing can follow. */
	#settle(reply: Reply): void {
		if (this.#closed) return;
		const call = this.#waiting.shift();
		if ('json' in reply) return call?.resolve(reply.json);
		if ('error' in reply) {
			const error = new MatraError(reply.error);
			call?.reject(error);
			if (reply.trapped) this.#end(error);
		} else if ('panic' in reply) {
			const { message, location, cause } = reply.panic;
			const error = new MatraPanicError(message, location, cause);
			call?.reject(error);
			this.#end(error);
		} else {
			// While loading, the package's own files; after that, the runtime ending the worker.
			const { failure } = reply;
			const error = new MatraPanicError(String(failure), '', failure);
			call?.reject(this.#loaded ? error : failure);
			this.#end(error);
		}
	}

	#end(cause: MatraError | MatraPanicError | undefined): void {
		if (this.#closed) return;
		this.#closed = true;
		this.#cause = cause;
		this.#worker.terminate();
		for (const call of this.#waiting.splice(0)) call.reject(new MatraClosedError(cause));
	}
}

/** Whether an item of `analyzeAll` is a document that failed. */
export function isDocumentError(item: Document | DocumentError): item is DocumentError {
	return 'kind' in item && !('provenance' in item);
}
