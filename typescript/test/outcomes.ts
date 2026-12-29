/**
 * The outcome lane in TypeScript, and what a caller sees when a call fails:
 * the cases of spec/tests/outcomes/outcomes.json, and the bound, the errors
 * and the panic of EPR-0007. Runs in Node (node.ts) and in three browser
 * engines (browsers.ts), so it uses only what they share.
 */
import type fixtureJson from '../../spec/tests/outcomes/outcomes.json';
import type errorSchemaJson from '../../spec/schema/v2/error.schema.json';
import type * as Package from '../src/index.ts';
import type { ask as Ask } from '../src/core.ts';

type Fixture = typeof fixtureJson;

const MAX_DOCUMENT_BYTES = 64 * 1024 * 1024;

export function check(ok: boolean, what: string): asserts ok {
	if (!ok) throw new Error(`failed: ${what}`);
}

/** Equal as JSON, numbers within `tolerance`, the spec's by default, and every object a plain one: a `Map` is not. */
export function same(got: unknown, expected: unknown, at: string, tolerance = 1e-6): void {
	if (typeof got === 'number' && typeof expected === 'number') {
		check(Math.abs(got - expected) <= tolerance, `${at}: ${got} is not ${expected}`);
	} else if (typeof got === 'object' && got && typeof expected === 'object' && expected) {
		check(Object.getPrototypeOf(got) === Object.getPrototypeOf(expected), `${at} is not plain`);
		const keys = (value: object) => Object.keys(value).sort().join();
		check(keys(got) === keys(expected), `${at} has ${keys(got)}, not ${keys(expected)}`);
		for (const [key, value] of Object.entries(expected))
			same((got as Record<string, unknown>)[key], value, `${at}.${key}`, tolerance);
	} else {
		check(got === expected, `${at}: ${got} is not ${expected}`);
	}
}

/**
 * `matra` is the package. `debug` is the package around a debug build of the
 * core, whose `panic` export the release build does not have.
 */
export async function run(
	matra: typeof Package,
	debug: typeof Package & { ask: typeof Ask },
	fixture: Fixture,
	errorSchema: typeof errorSchemaJson
): Promise<string> {
	const { summarize, keyphrases } = matra;
	const doc = fixture.document as unknown as Package.Document;
	const sentences = doc.sections.flatMap((s) => s.paragraphs).flatMap((p) => p.sentences);

	// The fixture's cases, and the defaults: three sentences by TF-IDF, ten phrases by RAKE.
	const derived = (method: string, n: number) => ({ ...doc.provenance, method, parameters: { n } });
	check(fixture.summaries.length > 0 && fixture.keyphrases.length > 0, 'the fixture has cases');
	for (const { n, method, expect } of fixture.summaries) {
		const summary = await summarize(doc, { n, method: method as Package.SummaryMethod });
		const expected = expect.map((e) => ({ ...e, text: sentences[e.index]?.text }));
		same(summary, { provenance: derived(method, n), sentences: expected }, `summarize ${method}`);
	}
	for (const { n, method, expect } of fixture.keyphrases) {
		const found = await keyphrases(doc, { n, method: method as Package.KeyphraseMethod });
		same(found, { provenance: derived(method, n), phrases: expect }, `keyphrases ${method}`);
	}
	same((await summarize(doc)).provenance, derived('tfidf', 3), 'summarize by default');
	same((await keyphrases(doc)).provenance, derived('rake', 10), 'keyphrases by default');

	// A failure is a MatraError whose details are a plain object, of a kind the schema lists.
	const kinds: string[] = errorSchema.$defs.ErrorKind.anyOf[0]?.enum ?? [];
	const refused = async (call: Promise<unknown>, kind: string, details: object) => {
		const error = await call.then(
			() => undefined,
			(e: unknown) => e
		);
		check(error instanceof matra.MatraError, `${kind} ${JSON.stringify(details)}: got ${error}`);
		check(error.name === 'MatraError' && error.message !== '', 'an error has a name and a message');
		check(error.kind === kind && kinds.includes(kind), `${error.kind} is not ${kind}`);
		same(error.details, details, `the details of ${kind}`);
	};
	const invalid = (call: Promise<unknown>, reason: string) => refused(call, 'invalid_input', { reason });
	for (const n of [-1, 1.5, NaN, Infinity, 2 ** 32]) await invalid(summarize(doc, { n }), 'count_invalid');
	await invalid(summarize(doc, { method: 'rake' as 'tfidf' }), 'method_unknown');
	await invalid(keyphrases(doc, { method: 'tfidf' as 'rake' }), 'method_unknown');

	// A document that does not read back, among them one with an integer past the core's 32 bits.
	const wide = { ...doc, metrics: { ...doc.metrics, total_words: 2 ** 32 } };
	for (const other of [undefined, null, {}, [doc], { ...doc, metrics: undefined }, wide])
		await invalid(summarize(other as Package.Document), 'document_unreadable');
	await invalid(summarize({ ...doc, sections: [] }), 'document_cut');

	// The bound, in bytes: met exactly, passed by one, and passed by a text of fewer characters.
	const empty = { ...doc, padding: '' };
	const room = MAX_DOCUMENT_BYTES - new TextEncoder().encode(JSON.stringify(empty)).length;
	const padded = (padding: string) => summarize({ ...empty, padding } as Package.Document);
	same(await padded('x'.repeat(room)), await summarize(doc), 'a document at the bound');
	const large = (actual: number) => ({ what: 'document', limit: MAX_DOCUMENT_BYTES, actual });
	await refused(padded('x'.repeat(room + 1)), 'input_too_large', large(MAX_DOCUMENT_BYTES + 1));
	const wider = Math.floor(room / 2) + 1;
	const actual = MAX_DOCUMENT_BYTES - room + 2 * wider;
	await refused(padded('\u00e9'.repeat(wider)), 'input_too_large', large(actual));

	// A panic rejects its own call, naming itself; the calls waiting behind it run on a fresh instance.
	let glue: { default(): Promise<unknown> } | undefined;
	await debug.ask((core) => ((glue = core), 'null'));
	const instance = await glue?.default();
	const [panicked, waiting] = await Promise.allSettled([
		debug.ask((core) => (core as typeof core & { panic(): string }).panic()),
		debug.summarize(doc)
	]);
	check(panicked.status === 'rejected', 'a panic rejects');
	const panic: unknown = panicked.reason;
	check(panic instanceof debug.MatraPanicError && !(panic instanceof debug.MatraError), `got ${panic}`);
	check(panic.name === 'MatraPanicError', panic.name);
	check(panic.message === 'a panic for the tests', panic.message);
	check(/^src\/wasm\/mod\.rs:\d+:\d+$/.test(panic.location), panic.location);
	check(panic.cause instanceof WebAssembly.RuntimeError, `the cause is ${panic.cause}`);
	check(waiting.status === 'fulfilled', 'a waiting call never sees the panic');
	same(waiting.value, await summarize(doc), 'a summary after a panic');
	check((await glue?.default()) !== instance, 'the instance that panicked was discarded');

	// A closed engine is not one of the library's failures, and says what closed it.
	const closed = new matra.MatraClosedError(panic);
	check(closed.name === 'MatraClosedError' && !(closed instanceof matra.MatraError), closed.name);
	check(closed.cause === panic && new matra.MatraClosedError().cause === undefined, 'its cause');

	// The round trip, over the fixture's document grown to about 3,300 words.
	const long = { ...doc, sections: Array(53).fill(doc.sections).flat() } as Package.Document;
	const times: number[] = [];
	for (let i = 0; i < 9; i++) {
		const before = performance.now();
		await summarize(long);
		times.push(performance.now() - before);
	}
	const kilobytes = Math.round(JSON.stringify(long).length / 1000);
	return `ok; a summary of a ${kilobytes} KB document took ${times.sort((a, b) => a - b)[4]?.toFixed(1)} ms`;
}
