/**
 * UDPipe compiled to WebAssembly, holding one model: the only file that calls
 * the parser module. The core reaches it through this class (src/nlp/wasm.rs),
 * decides whether the bytes it holds are the pinned model, and only then has it
 * load them.
 */
import start, { type Module, type ModuleOptions } from '../wasm/udpipe.js';
import { MODEL_BYTES } from '../wasm/generated.ts';
import { MatraError } from './error.ts';

/** The C interface's word: seven strings, then id, head and sentence, four bytes each. */
const STRINGS = 7;
const COLUMNS = 10;

export class Udpipe {
	/**
	 * How many bytes arrived. Past the pinned size, the rest was not read and
	 * this is one more than that size.
	 */
	length = 0;

	/** The parser stopped where it should not have, so its memory is not to be trusted. */
	trapped = false;

	readonly #module: Module;
	/** The bytes to load, and once they are loaded, the model. */
	#model: number;
	/** `ignoreBOM` keeps a byte order mark that begins a form. */
	readonly #utf8 = new TextDecoder('utf-8', { ignoreBOM: true });

	private constructor(module: Module) {
		this.#module = module;
		this.#model = this.#allocate(MODEL_BYTES);
	}

	/** Start the parser and give it the model: its bytes, or the address to read them from. */
	static async holding(model: string | Uint8Array, options?: ModuleOptions): Promise<Udpipe> {
		const udpipe = new Udpipe(await start(options));
		if (typeof model === 'string') await udpipe.#fetch(model);
		else udpipe.#take(model);
		return udpipe;
	}

	/** Each piece goes straight into the parser's memory, so no second copy of the model is held. */
	async #fetch(url: string): Promise<void> {
		try {
			const response = await fetch(url);
			if (!response.ok) throw new Error(`http status: ${response.status}`);
			const body = response.body?.getReader();
			for (let read = await body?.read(); read && !read.done; read = await body?.read())
				if (!this.#take(read.value)) return void body?.cancel();
		} catch (error) {
			const cause = `download ${url}: ${error instanceof Error ? error.message : error}`;
			const details = { io_kind: 'other', url, retryable: true, cause };
			throw new MatraError({ kind: 'io', message: `io error: ${cause}`, details });
		}
	}

	/** Whether there may be more to take. */
	#take(bytes: Uint8Array): boolean {
		const fits = this.length + bytes.length <= MODEL_BYTES;
		if (fits) this.#module.HEAPU8.set(bytes, this.#model + this.length);
		this.length = fits ? this.length + bytes.length : MODEL_BYTES + 1;
		return fits;
	}

	piece(from: number, to: number): Uint8Array {
		return this.#module.HEAPU8.subarray(this.#model + from, this.#model + to);
	}

	load(): void {
		const bytes = this.#model;
		this.#model = this.#call((m) => m._udpipe_model_load_from_memory(bytes, this.length));
		this.#module._free(bytes);
	}

	/** The words of `text`, each its columns in the C interface's order, as JSON. */
	parse(text: Uint8Array): string {
		if (text.includes(0)) throw 'Invalid text (contains null byte)';
		return this.#call((m) => {
			const input = this.#allocate(text.length + 1);
			m.HEAPU8.set(text, input);
			m.HEAPU8[input + text.length] = 0;
			let result: number;
			try {
				result = m._udpipe_parse(this.#model, input);
			} catch (error) {
				// The engine goes on after an exception, so the text is given back; after a trap nothing is touched.
				if (error instanceof WebAssembly.Exception) m._free(input);
				throw error;
			}
			m._free(input);
			if (!result) return 0;
			const word = m.stackAlloc(COLUMNS * 4);
			const words = Array.from({ length: m._udpipe_result_word_count(result) }, (_, i) => {
				m._udpipe_result_get_word(word, result, i);
				const columns = m.HEAP32.subarray(word / 4, word / 4 + COLUMNS);
				return Array.from(columns, (value, at) => (at < STRINGS ? this.#string(value) : value));
			});
			m._udpipe_result_free(result);
			return JSON.stringify(words);
		});
	}

	#allocate(bytes: number): number {
		const at = this.#module._malloc(bytes);
		if (at === 0) throw new RangeError('out of memory');
		return at;
	}

	#string(at: number): string {
		const { HEAPU8 } = this.#module;
		return this.#utf8.decode(HEAPU8.subarray(at, HEAPU8.indexOf(0, at)));
	}

	/**
	 * What `run` returns, and 0 is the C interface's failure. Whatever goes
	 * wrong is thrown as its message. After an exception the parser is as it
	 * was, save for its stack pointer, which is put back; anything else is a trap.
	 */
	#call<T extends string | number>(run: (module: Module) => T): Exclude<T, 0> {
		const stack = this.#module.stackSave();
		let result: T;
		try {
			result = run(this.#module);
		} catch (error) {
			if (!(error instanceof WebAssembly.Exception)) {
				this.trapped = true;
				throw `the parser stopped: ${error}`;
			}
			this.#module.stackRestore(stack);
			throw 'the parser threw an exception';
		}
		this.#module.stackRestore(stack);
		if (result === 0) throw this.#string(this.#module._udpipe_get_error());
		return result as Exclude<T, 0>;
	}
}
