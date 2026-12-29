/** The worker's side of an `Engine`: the core and the parser, answering one request at a time. */
import type { Engine as CoreEngine } from '../wasm/matra.js';
import type { ModuleOptions } from '../wasm/udpipe.js';
import { answer } from './core.ts';
import { MatraError, MatraPanicError } from './error.ts';
import type { ErrorInfo } from './types.ts';
import { Udpipe } from './udpipe.ts';

/** The first request loads; every other one is an input to analyze. */
export type Request = { model: string | Uint8Array } | { input: Uint8Array; format: string | undefined };

export type Reply =
	| { json: string }
	/** `trapped`: the parser's memory is not to be trusted, so the engine closes. */
	| { error: ErrorInfo; trapped: boolean }
	| { panic: { message: string; location: string; cause: unknown } }
	/** The package's own files could not be read or started. */
	| { failure: unknown };

export function serve(reply: (reply: Reply) => void, options?: ModuleOptions): (request: Request) => void {
	let udpipe: Udpipe | undefined;
	let engine: CoreEngine;

	async function run(request: Request): Promise<string> {
		if ('input' in request) return answer(() => engine.analyze(request.input, request.format));
		const holding = (udpipe = await Udpipe.holding(request.model, options));
		return answer((core) => {
			engine = new core.Engine(holding);
			return '';
		});
	}

	return (request) =>
		void run(request).then(
			(json) => reply({ json }),
			(error: unknown) => {
				if (error instanceof MatraError) {
					const { kind, message, details } = error;
					reply({ error: { kind, message, details }, trapped: udpipe?.trapped ?? false });
				} else if (error instanceof MatraPanicError) {
					const { message, location, cause } = error;
					reply({ panic: { message, location, cause } });
				} else reply({ failure: error });
			}
		);
}
