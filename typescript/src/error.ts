import type { ErrorDetails, ErrorInfo, ErrorKind } from './types.ts';

/**
 * A failure matra reports, built from the `error` of the `--json` envelope.
 *
 * Branch on `kind` and read values from `details`; `message` is for a person
 * and may change. `name` tells it apart where `instanceof` cannot, as across
 * two copies of the package.
 */
export class MatraError extends Error {
	override readonly name = 'MatraError';
	readonly kind: ErrorKind;
	readonly details: ErrorDetails;

	constructor({ kind, message, details }: ErrorInfo) {
		super(message);
		this.kind = kind;
		this.details = details;
	}
}

/**
 * A defect in matra, to report: its own code panicked. Not a `MatraError`,
 * since nothing the caller passed is at fault.
 *
 * `location` is the file, line and column in matra's source, and empty when
 * the runtime stopped matra without a panic, as when memory runs out. `cause`
 * is what the runtime threw.
 */
export class MatraPanicError extends Error {
	override readonly name = 'MatraPanicError';
	readonly location: string;
	declare readonly cause: unknown;

	constructor(message: string, location: string, cause: unknown) {
		super(message, { cause });
		this.location = location;
	}
}

/**
 * A call on a closed engine. Not a `MatraError`. `cause` is what closed the
 * engine, and undefined when the caller did.
 */
export class MatraClosedError extends Error {
	override readonly name = 'MatraClosedError';
	declare readonly cause: MatraError | MatraPanicError | undefined;

	constructor(cause?: MatraError | MatraPanicError) {
		super('the engine is closed', { cause });
	}
}
