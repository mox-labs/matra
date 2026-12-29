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
