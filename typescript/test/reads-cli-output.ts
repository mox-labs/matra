/**
 * A program that reads what the command line writes, through the types.
 *
 * Both files are output the command wrote, committed, and held to the command
 * by a check of their own: the document's by gate 11 of
 * scripts/check-docsite-floor.sh, the failure's by tests/cli.rs. They are
 * imported rather than parsed, so `tsc` compares the JSON itself with the types.
 */
import assert from 'node:assert/strict';

import analyzed from '../../site/examples/first-analysis/cli.json' with { type: 'json' };
import failed from '../../spec/tests/cli/missing-file.json' with { type: 'json' };
import { MatraError, type Document, type ErrorInfo } from '../src/index.ts';

/** `T` as `tsc` infers it from JSON: in an array of maps, each map gets every
 * key any of them has, the absent ones as undefined. */
type Inferred<T> = string extends keyof T
	? { [key: string]: T[keyof T] | undefined }
	: T extends object
		? { [K in keyof T]: Inferred<T[K]> }
		: T;

const inferred: Inferred<Document> = analyzed.result;
const doc = inferred as Document;
const tokens = doc.sections
	.flatMap((section) => section.paragraphs)
	.flatMap((paragraph) => paragraph.sentences)
	.flatMap((sentence) => sentence.tokens);
assert.equal(doc.provenance.schema.split('.')[0], '2');
assert.equal(tokens.filter((token) => !token.is_punct).length, doc.metrics.total_words);
assert.ok(tokens.every(({ span }) => span.byte_end <= doc.provenance.source.bytes));

const info: ErrorInfo = failed.error;
const error = new MatraError(info);
assert.ok(error instanceof Error);
assert.equal(`${error}`, `MatraError: ${info.message}`);
assert.equal(error.kind, 'io');
assert.equal(error.details.path, '/nonexistent/path/to/file.md');
assert.equal(error.details.io_kind, 'not_found');

console.log('reads-cli-output: a document and a failure read through the types');
