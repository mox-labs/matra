/**
 * The Rust and Python a reader copies from the pages and the README still works.
 *
 * Each page is read as one program, as a reader follows it: a block sees what
 * the blocks above it imported and built. A page's Rust is compiled against
 * the public API and not run; its Python is run. A Python block with a
 * `__main__` guard is a program of its own. Every block keeps its page's line
 * numbers, so an error names the line to fix.
 *
 * A `rust` or `python` block is checked unless its fence gives a reason:
 *
 *   ```rust unchecked: 0.2 code
 *
 * What a page leaves to its reader (a text, a file, a parser) is in ASSUMES
 * and in the files written below, and nowhere else.
 *
 * Environment: EXAMPLES_PYTHON and EXAMPLES_REQUIRED, as in check-examples.ts.
 *
 * Usage: bun scripts/check-snippets.ts
 */
import { execFile, spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

const ROOT = resolve(import.meta.dir, '../..');
const TYPESCRIPT_GUIDE = 'site/content/guides/typescript.md';
/** TypeScript runs in typescript/test/tarball.ts, which reads these two pages. */
const TYPESCRIPT_PAGES = ['README.md', TYPESCRIPT_GUIDE];
const LANGUAGES: Record<string, 'rust' | 'python' | 'typescript'> = {
	rust: 'rust', rs: 'rust',
	python: 'python', python3: 'python', py: 'python',
	typescript: 'typescript', ts: 'typescript', javascript: 'typescript', js: 'typescript'
};

/** A reader's own parser, readers and source, every path in full so that no import is lent to the page. */
const RUST_PROVIDERS = [
	['MyParser', 'nlp::NlpProvider', 'fn parse(&self, _: &str) -> matra::domain::Result<Vec<Vec<matra::domain::Token>>>'],
	...['MyReader', 'MyPdfReader', 'MyHtmlReader'].map((name) =>
		[name, 'decompose::Decomposer', 'fn decompose(&self, _: &[u8]) -> matra::domain::Result<matra::decompose::Read>']),
	['MyStore', 'source::Source', 'fn read(&self, _: &std::path::Path) -> matra::domain::Result<Vec<u8>>']
]
	.map(([name, port, method]) => `struct ${name}; impl matra::${port} for ${name} { ${method} { any() } ` +
		`${name === 'MyStore' ? '' : 'fn identity(&self) -> matra::domain::Identity { any() } '}} `)
	.join('');
const PYTHON_TEXT = 'text = "The committee approved the report. Nobody read it."; ';

/** Code a page expects its reader to have, on one line so that no line moves. */
const ASSUMES: Record<string, { rust?: string; python?: string }> = {
	'site/content/architecture/design.md': { rust: 'use matra::{Engine, Input}; let engine: Engine = any();' },
	'site/content/explanation/programming-model.md': { rust: 'use matra::{config::Config, Engine};' },
	'site/content/guides/migrate-to-0-3.md': {
		rust:
			'use matra::{*, config::Config, decompose::*, domain::*}; ' + RUST_PROVIDERS +
			'let (text, dir) = ("", ""); let (doc, paragraph, sentence, token): (Document, Paragraph, Sentence, Token) = any(); ' +
			'let (cfg, model): (Config, matra::embed::model2vec::Model2Vec) = any();',
		python: PYTHON_TEXT + 'from matra import Model2Vec; model = Model2Vec.potion_base_8m()'
	},
	'site/content/guides/migrate-to-0-4.md': {
		rust:
			'use matra::{*, config::Config, decompose::*, domain::*}; struct MyHtml; let text = ""; ' +
			'let (engine, cfg, doc, token): (Engine, Config, Document, Token) = any(); ' +
			'let (parser, reader, format, source): (Identity, Identity, Format, ProvenanceSource) = any();',
		python:
			PYTHON_TEXT + 'import matra; engine = matra.Engine(); doc = engine.analyze(text); ' +
			'token = doc["sections"][0]["paragraphs"][0]["sentences"][0]["tokens"][0]'
	},
	'site/content/guides/python.md': {
		python:
			PYTHON_TEXT + 'path = "notes.md"; from types import SimpleNamespace; ' +
			'my_service = SimpleNamespace(encode=lambda texts: [[1.0, 0.0] for _ in texts])'
	},
	'site/content/guides/rust.md': {
		rust: RUST_PROVIDERS + 'let text = "";'
	},
	'site/content/guides/semantic-clusters.md': { rust: 'let text = "";', python: PYTHON_TEXT },
	'site/content/reference/errors.md': {
		python: 'import matra; engine = matra.Engine(); huge = "x" * (matra.limits.MAX_INPUT_BYTES + 1)'
	}
};

const problems: string[] = [];
const counts = { rust: 0, python: 0, typescript: 0, unchecked: 0 };

/** A page's blocks of each language, every other line blank. */
function programs(page: string) {
	const lines = readFileSync(join(ROOT, page), 'utf8').split('\n');
	const blank = () => lines.map(() => '');
	const out = { rust: blank(), python: blank(), typescript: blank() };
	const scripts: string[][] = [];
	const found = { rust: 0, python: 0, typescript: 0 };
	let open: { indent: number; fence: string; at: number; language?: 'rust' | 'python' | 'typescript' } | undefined;
	lines.forEach((line, i) => {
		const fail = (message: string) => problems.push(`${page}:${i + 1}: ${message}`);
		const [, indent = '', fence, tag = '', rest = ''] = /^( *)(`{3,}|~{3,})\s*([^\s,`]*)(.*)$/.exec(line) ?? [];
		if (open) {
			const closes = fence?.startsWith(open.fence) && !tag && !rest.trim();
			if (open.language === 'rust' && closes) out.rust[i] = ';';
			else if (open.language && !closes) out[open.language][i] = line.slice(open.indent);
			if (!closes) return;
			if (open.language === 'python' && out.python.slice(open.at).some((code) => code.startsWith('if __name__ =='))) {
				const block = out.python.splice(open.at, i - open.at, ...Array<string>(i - open.at).fill(''));
				scripts.push([...Array<string>(open.at).fill(''), ...block]);
			}
			open = undefined;
		} else if (fence) {
			open = { indent: indent.length, fence, at: i + 1, language: LANGUAGES[tag.toLowerCase()] };
			if (!open.language) return;
			if (/\bunchecked\b/.test(rest)) {
				if (!/\bunchecked: *\S/.test(rest)) fail('an unchecked block gives its reason: `unchecked: why`');
				counts.unchecked++;
				open.language = undefined;
				return;
			}
			if (open.language === 'typescript' && !TYPESCRIPT_PAGES.includes(page))
				fail('no check runs TypeScript on this page; mark the block `unchecked: why`');
			if (open.language === 'rust') out.rust[i] = '{';
			found[open.language]++;
			counts[open.language]++;
		} else if (/`{3}|~{3}/.test(line)) fail('a fence this check cannot read; start it on a line of its own');
	});
	if (open) problems.push(`${page}:${open.at}: this fence is never closed`);
	return { out, found, scripts };
}

const scratch = mkdtempSync(join(tmpdir(), 'matra-snippets-'));
const save = (path: string, text: string) => {
	mkdirSync(dirname(join(scratch, path)), { recursive: true });
	writeFileSync(join(scratch, path), text);
	return join(scratch, path);
};
const env = { ...process.env, MATRA_CONFIG_FILE: save('config.toml', '') };
/** Runs together, since most of each is a model loading. */
const runs: Promise<void>[] = [];
const run = (command: string, args: string[], cwd: string) =>
	runs.push(new Promise((done) =>
		execFile(command, args, { cwd, env, timeout: 300_000, maxBuffer: 64 << 20 }, (error, _, stderr) => {
			if (error) problems.push((stderr || String(error)).replaceAll(/\/\S*matra-snippets-\w+\/(rust|python)\/(\d+\/)?/g, '').trim());
			done();
		})
	));

const python = process.env.EXAMPLES_PYTHON || 'python3';
const pythonHasMatra = spawnSync(python, ['-c', 'import matra']).status === 0;
if (!pythonHasMatra && process.env.EXAMPLES_REQUIRED === '1')
	problems.push(`${python} cannot import matra, and EXAMPLES_REQUIRED=1`);

// The files the pages' Python reads.
const work = join(scratch, 'work');
for (const name of ['essay.md', 'notes.md', 'transcript.txt', 'docs/one.md', 'docs/two.pdf'])
	save(`work/${name}`, name.endsWith('pdf') ? '%PDF-1.7' : '# Field notes\n\nThe river rose overnight. The old bridge held.\n');
save('work/matra.toml', '');
copyFileSync(join(ROOT, 'README.md'), join(work, 'README.md'));
symlinkSync(join(ROOT, 'site'), join(work, 'site'));

const pages = (readdirSync(join(ROOT, 'site/content'), { recursive: true }) as string[])
	.filter((name) => name.endsWith('.md'))
	.map((name) => `site/content/${name}`);
const modules: string[] = [];
for (const page of ['README.md', ...pages].sort()) {
	const { out, found, scripts } = programs(page);
	const assumes = ASSUMES[page] ?? {};
	if (found.rust) {
		out.rust[0] = `use super::any; pub fn page() -> matra::domain::Result<()> { ${assumes.rust ?? ''}`;
		const path = save(`rust/${page}`, `${out.rust.join('\n')}${'}'.repeat(found.rust)} Ok(()) }\n`);
		modules.push(`#[path = ${JSON.stringify(path)}] mod page_${modules.length};`);
	}
	if (found.python && pythonHasMatra) {
		out.python[0] = assumes.python ?? '';
		[out.python, ...scripts].forEach((lines, n) =>
			run(python, [save(`python/${n || ''}/${page}`, lines.join('\n'))], work));
	}
}

// A package outside the repository that depends on matra, at the versions the
// repository locks. `check` and not `build`: cargo gives every feature set's
// libmatra.rlib one name, so a build can link the one another gate left there.
save('rust/main.rs', `#![allow(warnings)]\nfn any<T>() -> T { unimplemented!() }\n${modules.join('\n')}\nfn main() {}\n`);
const manifest = save('rust/Cargo.toml', `[package]
name = "snippets"
edition = "2024"
[[bin]]
name = "snippets"
path = "main.rs"
[dependencies]
matra = { path = ${JSON.stringify(ROOT)}, features = ["model2vec"] }
[workspace]
`);
copyFileSync(join(ROOT, 'Cargo.lock'), join(scratch, 'rust/Cargo.lock'));
run('cargo', ['check', '--quiet', '--offline', '--manifest-path', manifest,
	'--target-dir', resolve(ROOT, process.env.CARGO_TARGET_DIR || 'target')], ROOT);
await Promise.all(runs);

for (const language of ['rust', 'python'] as const)
	if (counts[language] === 0) problems.push(`found no ${language} blocks: a check that read nothing has not passed`);
if (problems.length > 0) {
	console.error(`FAIL (snippets):\n${problems.join('\n\n')}`);
	process.exit(1);
}
console.log(
	`PASS (snippets): ${counts.rust} Rust blocks compile, ${counts.python} Python blocks ` +
		(pythonHasMatra ? 'run' : `found; Python calls skipped (${python} cannot import matra)`) +
		`; ${counts.unchecked} marked unchecked`
);
