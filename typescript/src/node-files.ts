/** The compiled modules, in Node.js, whose `fetch` reads no file. */
import { readFile } from 'node:fs/promises';
import { readCoreWith } from './core.ts';

export const read = (name: string) => readFile(new URL(`../wasm/${name}`, import.meta.url));
readCoreWith(() => read('matra_bg.wasm'));
