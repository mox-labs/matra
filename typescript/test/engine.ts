/**
 * The parser in TypeScript: the parse fixtures and the parity lane of
 * spec/tests/, the size caps, the errors, and every rule of EPR-0007's engine
 * lifecycle. Runs in Node (node.ts) and in three browser engines
 * (browsers.ts), so it uses only what they share.
 */
import type parityJson from '../../spec/tests/parity/parity.json';
import type * as Package from '../src/index.ts';
import type { startWorkerWith as StartWorkerWith } from '../src/engine.ts';
import { check, same } from './outcomes.ts';

type Start = Parameters<typeof StartWorkerWith>[0];

interface ParseFixture {
	name: string;
	input: string;
	format: Package.Format;
	expect: {
		metrics: Record<string, number>;
		sections?: object[];
		paragraphs?: object[];
		skipped?: object[];
		sentences: (Record<string, unknown> & { token_count: number; tokens: object[] })[];
	};
}

export interface Lab {
	matra: typeof Package;
	/** The package around the debug core, whose workers this test starts itself. */
	debug: typeof Package & { startWorkerWith: typeof StartWorkerWith };
	/** Starts a worker that fails as faults.ts says, and as `load` says while it loads. */
	startFaulty: (load: string) => Start;
	/** Where the test's own server is; `/model` on it is the parsing model. */
	origin: string;
	fixtures: ParseFixture[];
	parity: typeof parityJson;
	/** About 3,000 words, which take a second or more to parse. */
	long: string;
	/** Only the parse fixtures. */
	brief?: boolean;
}

/** `got` holds everything `want` names. */
function holds(got: unknown, want: unknown, at: string): void {
	if (typeof want !== 'object' || want === null) return same(got ?? null, want, at);
	check(typeof got === 'object' && got !== null, `${at} is ${got}`);
	if (Array.isArray(want)) check((got as unknown[]).length === want.length, `${at} has another length`);
	for (const [key, value] of Object.entries(want))
		holds((got as Record<string, unknown>)[key], value, `${at}.${key}`);
}

const failure = (call: Promise<unknown>): Promise<unknown> =>
	call.then(
		(value) => check(false, `expected a failure, got ${JSON.stringify(value)?.slice(0, 80)}`),
		(error: unknown) => error
	);

/** Long enough, with no argument, for an iteration to have taken its input and queued it. */
const soon = (ms = 0) => new Promise((passed) => setTimeout(passed, ms));

const paragraphsOf = (doc: Package.Document) => doc.sections.flatMap((s) => s.paragraphs);

export async function run(lab: Lab): Promise<string> {
	const { matra, debug, origin, long } = lab;
	const { Engine, Input } = matra;
	const address = `${origin}/model`;
	const model = await (await fetch(address)).arrayBuffer();

	async function refused(call: Promise<unknown>, kind: string, details: object, of = matra) {
		const error = await failure(call);
		check(error instanceof of.MatraError && error.kind === kind, `${kind}: got ${error}`);
		holds(error.details, details, kind);
		return error;
	}
	async function closed(call: Promise<unknown>, cause?: unknown, of = matra) {
		const error = await failure(call);
		check(error instanceof of.MatraClosedError, `closed: got ${error}`);
		check(error.cause === cause, `closed by ${error.cause}, not ${cause}`);
	}

	const started = performance.now();
	const engine = await Engine.load({ model: address });
	const loading = performance.now() - started;

	// The parse fixtures, and what spec/README.md asks of every runner.
	check(lab.fixtures.length > 0, 'there are fixtures');
	for (const { name, input, format, expect } of lab.fixtures) {
		const doc = await engine.analyze(Input.text(input, { format }));
		const { sentences, ...rest } = expect;
		const paragraphs = paragraphsOf(doc);
		holds({ ...doc, paragraphs }, rest, name);
		const got = paragraphs.flatMap((p) => p.sentences);
		check(got.length === sentences.length, `${name}: ${got.length} sentences`);
		sentences.forEach(({ token_count, tokens, ...want }, i) => {
			const sentence = got[i];
			check(sentence?.tokens.length === token_count, `${name}: tokens of sentence ${i}`);
			holds(sentence, want, `${name}: sentence ${i}`);
			tokens.forEach((token, j) => holds(sentence.tokens[j], token, `${name}: ${i}.${j}`));
		});

		const bytes = new TextEncoder().encode(input);
		const spans = [...doc.sections, ...paragraphs, ...doc.skipped].flatMap(({ span }) => span ?? []);
		const within = Array<number>(bytes.length).fill(0);
		for (const { byte_start, byte_end } of spans)
			for (let at = byte_start; at < byte_end; at++) within[at]!++;
		let at = 0;
		for (const character of input) {
			check(/\s/u.test(character) || within[at] === 1, `${name}: byte ${at} is in ${within[at]} spans`);
			at += new TextEncoder().encode(character).length;
		}
		for (const { span, text } of got.flatMap((s) => s.tokens))
			check(new TextDecoder().decode(bytes.subarray(span.byte_start, span.byte_end)) === text, `${name}: ${text}`);
	}
	if (lab.brief) return engine.close(), `ok; ${lab.fixtures.length} parse fixtures`;

	// The parity lane: field for field what Rust writes for the same bytes.
	const options = ({ n, method }: { n?: number; method?: string }) => ({
		...(n !== undefined && { n }),
		...(method !== undefined && { method: method as never })
	});
	const normal = <T extends { provenance: object }>(result: T) => ({
		...result,
		provenance: { ...result.provenance, matra: 'fixture' }
	});
	for (const { file, input, summaries, keyphrases, expect } of lab.parity.documents) {
		const format = file.endsWith('.md') ? 'markdown' : 'plain_text';
		const doc = await engine.analyze(Input.bytes(new TextEncoder().encode(input), { format }));
		same(normal(doc), expect.document, file, 0);
		same(normal(await engine.analyze(Input.text(input, { format }))), expect.document, `${file} as text`, 0);
		for (const [i, call] of summaries.entries())
			same(normal(await matra.summarize(doc, options(call))), expect.summaries[i], `${file} summary`, 0);
		for (const [i, call] of keyphrases.entries())
			same(normal(await matra.keyphrases(doc, options(call))), expect.keyphrases[i], `${file} phrases`, 0);
	}
	const contents = ({ bytes, fill, count }: { bytes?: number[]; fill?: string; count?: number }) =>
		Input.bytes(bytes ? new Uint8Array(bytes) : new TextEncoder().encode(fill?.repeat(count ?? 0)));
	for (const { expect, ...file } of lab.parity.errors) {
		const error = await refused(engine.analyze(contents(file)), expect.kind, {});
		// Bytes in memory meet the cap on an input; a file meets the one on reading it first.
		const said = (value: string) => value.replace(/^file_read( input|$)/, 'input').replace('input input', 'input');
		check(error.message === said(expect.message), `${file.file}: ${error.message}`);
		same(error.details, 'what' in expect.details ? { ...expect.details, what: 'input' } : expect.details, file.file);
	}

	// Formats: text is plain unless named, bytes are detected, blocks are already structure.
	const heading = async (input: Package.Input) => (await engine.analyze(input)).sections.at(-1)?.heading;
	check((await heading(Input.text('# A\n\nIt ran.'))) === null, 'text is plain');
	check((await heading(Input.text('# A\n\nIt ran.', { format: 'markdown' }))) === 'A', 'text as markdown');
	const blocks: Package.Block[] = [
		{ kind: 'heading', level: 1, text: 'A' },
		{ kind: 'paragraph', text: 'It ran.' }
	];
	check((await heading(Input.blocks(blocks))) === 'A', 'blocks');
	await refused(engine.analyze(Input.blocks([{ kind: 'page' } as never])), 'invalid_input', { reason: 'blocks_malformed' });
	await refused(engine.analyze(Input.text('%PDF-1.7\n')), 'unsupported_format', { format: 'pdf' });
	const nul = { cause: 'UDPipe error: Invalid text (contains null byte)' };
	await refused(engine.analyze(Input.text('a\0b')), 'parse_failed', nul);
	const [first] = paragraphsOf(await engine.analyze(Input.text('\ufeffIt\ud800 ran.')))[0]!.sentences;
	check(first !== undefined && !(first.tokens[0]!.features instanceof Map), 'features are a plain object');

	// The cap, on bytes, met exactly and passed by one, before the core and in it.
	const cap = matra.limits.maxInputBytes;
	const padded = (bytes: number) => 'It ran.'.padEnd(bytes);
	check((await engine.analyze(Input.text(padded(cap)))).metrics.total_words === 2, 'an input at the cap');
	const over = { what: 'input', limit: cap, actual: cap + 1 };
	await refused(engine.analyze(Input.text(padded(cap + 1))), 'input_too_large', over);
	await refused(engine.analyze(Input.text(padded(cap - 1) + '\u00e9')), 'input_too_large', over);
	(matra.limits as { maxInputBytes: number }).maxInputBytes = Infinity;
	const core = await refused(engine.analyze(Input.text(padded(cap + 1))), 'input_too_large', over);
	(matra.limits as { maxInputBytes: number }).maxInputBytes = cap;
	const wrapper = await refused(engine.analyze(Input.text(padded(cap + 1))), 'input_too_large', over);
	check(core.message === wrapper.message, `${core.message} is not ${wrapper.message}`);

	// Calls answer in the order made, iterations among them, and an input is read when it is sent.
	const order: string[] = [];
	const note = (name: string) => () => void order.push(name);
	const bytes = new TextEncoder().encode('It ran.');
	const sent = engine.analyze(Input.bytes(bytes)).finally(note('bytes'));
	bytes.fill(65);
	const words = (doc: Package.Document) => doc.metrics.total_words;
	const each = engine.analyzeAll([Input.text('One.'), Input.text('One two.')]);
	const other = engine.analyzeAll([Input.text('One two three.')]);
	const steps: Promise<unknown>[] = [
		engine.analyze(Input.text(long)).finally(note('long')),
		each.next().finally(note('each')),
		other.next().finally(note('other'))
	];
	await soon();
	steps.push(engine.analyze(Input.text('Last.')).finally(note('last')));
	await Promise.all(steps);
	check(order.join() === 'bytes,long,each,other,last', order.join());
	check(words(await sent) === 2 && bytes[0] === 65, "the caller's bytes are copied and stay the caller's");
	const second = (await each.next()).value;
	check(second !== undefined && !matra.isDocumentError(second) && words(second) === 2, 'its own order');
	check((await each.next()).done === true, 'an iteration ends');

	// analyzeAll: a failed document is an item; inputs are taken one at a time and given back.
	let taken = 0;
	let returned = 0;
	async function* inputs() {
		try {
			for (const text of ['It ran.', '%PDF-1.7\n', 'x'.repeat(cap + 1), 'It ran.', 'Never.']) {
				taken++;
				yield Input.text(text);
			}
		} finally {
			returned++;
		}
	}
	const kinds: string[] = [];
	for await (const item of engine.analyzeAll(inputs())) {
		check(taken === kinds.length + 1, 'an input is taken when its item is asked for');
		if (matra.isDocumentError(item)) check(Object.keys(item).sort().join() === 'details,kind,message,path', 'flat');
		kinds.push(matra.isDocumentError(item) ? `${item.path} ${item.kind}` : 'document');
		if (kinds.length === 4) break;
	}
	check(kinds.join() === 'document,null unsupported_format,null input_too_large,document', kinds.join());
	check(taken === 4 && returned === 1, 'leaving takes no more and returns the iterator');

	// Walking away from a step that is pending: it runs to its end, and the engine stays open.
	const walked = engine.analyzeAll([Input.text('One.'), Input.text('Two.')]);
	const pending = walked.next();
	await walked.return();
	check((await pending).done === false && (await walked.next()).done === true, 'the iteration is over');

	// A throw from the caller's inputs is the caller's own.
	const own = new Error('mine');
	const throws = engine.analyzeAll((function* (): Generator<Package.Input> { throw own; })());
	check((await failure(throws.next())) === own, "the caller's error");
	check(words(await engine.analyze(Input.text('Still open.'))) === 2, 'the engine stays open');

	// close(): a parse that has started ends with the worker, and everything waiting is told.
	const waiting = engine.analyzeAll([Input.text(long), Input.text('One.')]);
	const calls: Promise<unknown>[] = [waiting.next()];
	await soon();
	calls.push(engine.analyze(Input.text('One.')));
	const idle = engine.analyzeAll([Input.text('One.')]);
	await soon(200);
	const closing = performance.now();
	engine.close();
	await Promise.all(calls.map((call) => closed(call)));
	check(performance.now() - closing < 500, 'close does not wait for the parse');
	check((await waiting.next()).done === true, 'close ends an iteration');
	engine.close();
	await closed(engine.analyze(Input.text('One.')));
	await closed(idle.next());

	// The model: its size, then its digest, before the loader sees it.
	const changed = (at: number) => {
		const bytes = new Uint8Array(model.slice(0));
		bytes[at]! ^= 0xff;
		return bytes;
	};
	const unpinned = { cause: undefined as unknown };
	for (const bad of [new Uint8Array(), model.slice(1), changed(0), changed(40), changed(model.byteLength - 1)])
		unpinned.cause = (await refused(Engine.load({ model: bad }), 'model_invalid', {})).details.cause;
	check(String(unpinned.cause).includes('784bd0fa'), `names the pin: ${unpinned.cause}`);
	await refused(Engine.load({ model: `${origin}/endless` }), 'model_invalid', {});
	for (const url of [`${origin}/nothing-here`, new URL('/cut', origin), 'http://127.0.0.1:1/']) {
		const details = { io_kind: 'other', url: String(url), retryable: true };
		await refused(Engine.load({ model: url }), 'io', details);
	}
	const view = new Uint8Array(model.byteLength + 8);
	view.set(new Uint8Array(model), 8);
	const viewed = await Engine.load({ model: view.subarray(8) });
	check(view.length === model.byteLength + 8, "the caller's model stays the caller's");
	viewed.close();

	// Faults, in workers this test starts so that it sees each one ended.
	let live = 0;
	const faulty = (load = ''): Promise<Package.Engine> => {
		const start = lab.startFaulty(load);
		debug.startWorkerWith((reply, failed) => {
			const worker = start(reply, failed);
			let ended = false;
			live++;
			return {
				postMessage: (request, transfer) => worker.postMessage(request, transfer),
				terminate: () => {
					if (!ended) live--;
					ended = true;
					return worker.terminate();
				}
			};
		});
		return debug.Engine.load({ model });
	};
	const text = (said: string) => debug.Input.text(said);
	for (const load of ['trap', 'exception']) {
		await refused(faulty(load), 'model_invalid', {}, debug);
		check(live === 0, `a load that met a ${load} ends its worker`);
	}

	const survivor = await faulty();
	const thrown = { cause: 'UDPipe error: the parser threw an exception' };
	await refused(survivor.analyze(text('exception')), 'parse_failed', thrown, debug);
	check(words(await survivor.analyze(text('It ran.'))) === 2, 'usable after an exception');
	const trap = survivor.analyzeAll([text('trap'), text('Never.')]);
	const ahead = survivor.analyze(text('It ran. '.repeat(100)));
	const met = refused(trap.next(), 'parse_failed', {}, debug);
	await soon();
	const queued = failure(survivor.analyze(text('One.')));
	const trapped = await met;
	await ahead;
	check(String(trapped.details.cause).includes('the parser stopped'), trapped.message);
	await closed(queued.then((error) => Promise.reject(error)), trapped, debug);
	survivor.close();
	await closed(survivor.analyze(text('One.')), trapped, debug);
	check((await trap.next()).done === true && live === 0, 'a trap ends the iteration and the worker');

	const doomed = await faulty();
	const last = doomed.analyze(text('panic'));
	const behind = doomed.analyze(text('One.'));
	const panic = await failure(last);
	check(panic instanceof debug.MatraPanicError && !(panic instanceof debug.MatraError), `got ${panic}`);
	check(panic.message === 'a panic for the tests' && panic.location.startsWith('src/wasm/mod.rs:'), panic.location);
	check(panic.cause instanceof Error && panic.cause.message !== '', `the cause is ${panic.cause}`);
	await closed(behind, panic, debug);
	await closed(doomed.analyze(text('One.')), panic, debug);
	await closed(doomed.analyzeAll([text('One.')]).next(), panic, debug);
	check(live === 0, 'a panic ends the worker');

	// The runtime ending the worker: before it ever answered, and while it had a call.
	const ended = new Error('the runtime ended the worker');
	type Step = (...worker: Parameters<Start>) => void;
	const scripted = (...steps: Step[]) =>
		debug.startWorkerWith((reply, failed) => ({
			postMessage: () => queueMicrotask(() => void steps.shift()?.(reply, failed)),
			terminate() {}
		}));
	const fails: Step = (_, failed) => failed(ended);
	const loads: Step = (reply) => reply({ json: '' });
	scripted(fails);
	check((await failure(debug.Engine.load({ model }))) === ended, 'a worker that does not start');
	scripted(loads, fails);
	const lost = await debug.Engine.load({ model });
	const stopped = await failure(lost.analyze(text('One.')));
	check(stopped instanceof debug.MatraPanicError && stopped.cause === ended, `got ${stopped}`);
	await closed(lost.analyze(text('One.')), stopped, debug);

	// Speed, over the long text.
	const timed = await Engine.load({ model });
	const times: number[] = [];
	let count = 0;
	for (let i = 0; i < 5; i++) {
		const before = performance.now();
		count = words(await timed.analyze(Input.text(long)));
		times.push(performance.now() - before);
	}
	timed.close();
	const median = times.sort((a, b) => a - b)[2]!;
	return `ok; loaded in ${loading.toFixed(0)} ms; ${count} words in ${median.toFixed(0)} ms, ${((count / median) * 1000).toFixed(0)} words/s`;
}
