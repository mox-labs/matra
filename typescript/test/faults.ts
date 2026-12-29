/**
 * An engine's worker that fails when told to: a real panic, a real C++
 * exception and a real trap, each made inside the call the engine makes. The
 * package has no hook for it: this wraps the package's own modules, around the
 * debug build of the core, whose `panic` a release does not have.
 *
 * What to do is a word: the text analyzed, or `whileLoading`.
 */
import * as built from '../../target/wasm-debug/wasm/matra.js';
import type { Module, ModuleOptions } from '../wasm/udpipe.js';

const core = built as typeof built & { panic(): string };
const analyze = core.Engine.prototype.analyze;
core.Engine.prototype.analyze = function (input, format) {
	return new TextDecoder().decode(input as Uint8Array) === 'panic' ? core.panic() : analyze.call(this, input, format);
};

/** A pointer past the end of any memory the parser may have. */
const NOWHERE = 0x7ffffff0;

export const faulty = (whileLoading: string | null, options: ModuleOptions = {}): ModuleOptions =>
	Object.assign(options, {
		onRuntimeInitialized(this: Module) {
			const { _udpipe_model_load_from_memory: load, _udpipe_parse: parse, _free: free } = this;
			/** The text of a parse that threw, until it is given back. */
			let held = 0;
			this._free = (at) => {
				if (at === held) held = 0;
				free(at);
			};
			const fail = (fault: string | null) => {
				if (fault === 'trap') parse(NOWHERE, NOWHERE);
				if (fault !== 'exception') return;
				// The loader throws on a model whose first byte is 0xff, and nothing in it catches that.
				const at = this._malloc(1);
				this.HEAPU8[at] = 0xff;
				load(at, 1);
			};
			this._udpipe_model_load_from_memory = (at, bytes) => {
				fail(whileLoading);
				return load(at, bytes);
			};
			this._udpipe_parse = (model, text) => {
				if (held) parse(NOWHERE, NOWHERE); // A text that was never given back is a leak, met as a trap.
				const end = this.HEAPU8.indexOf(0, text);
				held = text;
				fail(new TextDecoder().decode(this.HEAPU8.subarray(text, end)));
				return parse(model, text);
			};
		}
	});
