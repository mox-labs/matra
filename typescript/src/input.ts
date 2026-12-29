import type { Format } from '../wasm/generated.ts';
import type { Block } from './types.ts';

export type { Format };

/**
 * What the engine reads from an `Input`, whose own surface does not say.
 * @internal
 */
export let contents: (input: Input) => { input: Uint8Array; format: Format | undefined };

/** One document to analyze. It is read when it is analyzed, not when it is made. */
export class Input {
	readonly #data: string | ArrayBuffer | Uint8Array;
	readonly #format: Format | undefined;

	private constructor(data: string | ArrayBuffer | Uint8Array, format: Format | undefined) {
		this.#data = data;
		this.#format = format;
	}

	/**
	 * Text, read as plain text unless `format` says otherwise. Spans in the
	 * document count UTF-8 bytes. Half a surrogate pair, which has no UTF-8, is
	 * read as U+FFFD.
	 */
	static text(text: string, { format = 'plain_text' }: { format?: Format } = {}): Input {
		return new Input(text, format);
	}

	/** A file's bytes, whose format is detected unless `format` names one. */
	static bytes(data: ArrayBuffer | Uint8Array, { format }: { format?: Format } = {}): Input {
		return new Input(data, format);
	}

	/** A document whose structure is already known. */
	static blocks(blocks: Block[]): Input {
		return new Input(JSON.stringify(blocks), 'blocks');
	}

	static {
		contents = (input) => ({
			input:
				typeof input.#data === 'string' ? new TextEncoder().encode(input.#data) : bytesOf(input.#data),
			format: input.#format
		});
	}
}

export const bytesOf = (data: ArrayBuffer | Uint8Array): Uint8Array =>
	ArrayBuffer.isView(data) ? data : new Uint8Array(data);
