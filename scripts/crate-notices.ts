/**
 * The notices of what is compiled into the core for TypeScript, on stdout: the
 * crates `Cargo.lock` resolves for that build, each with its own licence files.
 * `node scripts/crate-notices.ts`, from scripts/build-npm.sh.
 *
 * Where a crate offers MIT among others, its Apache-2.0 and Unlicense texts are
 * left out. A crate whose package holds no licence file takes those of a crate
 * from the same repository, and one with neither fails the build.
 */
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const cargo = (...args: string[]) =>
	execFileSync('cargo', [...args, '--locked'], { encoding: 'utf8', maxBuffer: 1 << 28 });

interface Package {
	name: string;
	version: string;
	license: string | null;
	repository: string | null;
	manifest_path: string;
}
const { packages }: { packages: Package[] } = JSON.parse(cargo('metadata', '--format-version', '1'));

// Procedural macros run in the compiler and are not in what it writes.
const build = '--no-default-features --features wasm --target wasm32-unknown-unknown'.split(' ');
const tree = cargo('tree', ...build, '--edges', 'normal,no-proc-macro', '--prefix', 'none', '--no-dedupe');
const compiled = [...new Set(tree.trim().split('\n').map((line) => line.split(' ').slice(0, 2).join(' ')))]
	.sort()
	.map((id) => packages.find(({ name, version }) => id === `${name} v${version}`)!)
	.filter(({ name }) => name !== 'matra');

function licences({ manifest_path, license }: Package): string[] {
	const directory = dirname(manifest_path);
	const files = readdirSync(directory).filter((file) => /^(licen[cs]e|copying|notice|unlicense)/i.test(file));
	const others = files.filter((file) => !/apache|unlicense/i.test(file));
	const choice = /\bOR\b|\//.test(license ?? '') && others.some((file) => /mit/i.test(file));
	return (choice ? others : files).map((file) => join(directory, file));
}

console.log('matra_bg.wasm and matra.js are matra, under the MIT license in LICENSE, with these crates compiled in.');
console.log('The Rust standard library is compiled in too: its notices are in rust-std.LICENSE.html.');
for (const crate of compiled) {
	const { name, version, license, repository } = crate;
	const files = [crate, ...compiled.filter((other) => repository && other.repository === repository)]
		.map(licences)
		.find((found) => found.length > 0);
	if (!files) throw new Error(`${name} ${version} (${license}) holds no licence file`);
	console.log(`\n\n======== ${name} ${version}: ${license} ========\n${repository ?? ''}`);
	for (const file of files) console.log(`\n${readFileSync(file, 'utf8').trim()}`);
}
