/** The entry for Node.js, whose `fetch` reads no file. */
import { readFile } from 'node:fs/promises';
import { readCoreWith } from './core.ts';

readCoreWith(() => readFile(new URL('../wasm/matra_bg.wasm', import.meta.url)));

export * from './index.ts';
