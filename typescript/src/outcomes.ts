import type { KeyphraseMethod, SummaryMethod } from '../wasm/generated.ts';
import { ask } from './core.ts';
import type { Document, Keyphrases, Summary } from './types.ts';

export type { KeyphraseMethod, SummaryMethod };

/**
 * The `n` sentences that best represent `doc`, in document order.
 *
 * `doc` is a document matra wrote, from anywhere: the result's provenance is
 * what `doc` says of itself. An integer in it over 2^53 - 1 was already rounded
 * when JavaScript parsed it. With no `method`, matra's default runs.
 *
 * It runs on the calling thread: about 5 ms for a document of 3,300 words, and
 * about a second for `textrank` over the 2,000 sentences it is capped at. The
 * package works in a worker too, where a second would block a page.
 */
export async function summarize(
	doc: Document,
	{ n = 3, method }: { n?: number; method?: SummaryMethod } = {}
): Promise<Summary> {
	const json = toJson(doc);
	return (await ask((core) => core.summarize(json, n, method))) as Summary;
}

/** The `n` phrases that best name what `doc` is about, highest score first. `doc` is as for `summarize`. */
export async function keyphrases(
	doc: Document,
	{ n = 10, method }: { n?: number; method?: KeyphraseMethod } = {}
): Promise<Keyphrases> {
	const json = toJson(doc);
	return (await ask((core) => core.keyphrases(json, n, method))) as Keyphrases;
}

/** `undefined` has no JSON; the core refuses `null` as it does any other value that is no document. */
function toJson(doc: Document): string {
	return JSON.stringify(doc) ?? 'null';
}
