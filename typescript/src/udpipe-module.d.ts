/** What scripts/build-udpipe.sh exports from UDPipe's C interface, and the parts of Emscripten's own used here. */
declare module '*/wasm/udpipe.js' {
	export interface Module {
		readonly HEAPU8: Uint8Array;
		readonly HEAP32: Int32Array;
		stackSave(): number;
		stackRestore(at: number): void;
		stackAlloc(bytes: number): number;
		_malloc(bytes: number): number;
		_free(at: number): void;
		_udpipe_model_load_from_memory(at: number, bytes: number): number;
		_udpipe_parse(model: number, text: number): number;
		_udpipe_result_word_count(result: number): number;
		_udpipe_result_get_word(word: number, result: number, index: number): void;
		_udpipe_result_free(result: number): void;
		_udpipe_get_error(): number;
	}
	export interface ModuleOptions {
		/** Start the module from somewhere other than the file beside its JavaScript. */
		instantiateWasm?(imports: WebAssembly.Imports, started: (instance: WebAssembly.Instance) => void): void;
	}
	export default function start(options?: ModuleOptions): Promise<Module>;
}
