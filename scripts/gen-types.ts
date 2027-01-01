/**
 * Generate the TypeScript and Python types from the JSON Schemas in
 * spec/schema/v2/, the one place a field and its prose are written:
 *
 *   typescript/src/types.ts
 *   python/matra/types.py
 *
 * Both files are committed. With --check nothing is written: the types are
 * generated again and compared, and a difference fails.
 *
 * How a schema is read:
 *
 *   - An object, at the root or in `$defs`, is a type. A definition whose name
 *     starts in lower case (`count`, `ratio`) is a constraint, written in place.
 *   - `anyOf` of an `enum` and a plain string is an open set: the values known
 *     today, and any other string.
 *   - `allOf` whose first member is a `$ref` is that type; the rest narrows it
 *     for a validator. In `$defs`, with the root as that member (`#`), it is a
 *     type extending the root, and the keys it requires belong to it alone.
 *
 * `verify` holds every schema to these shapes before anything is written, so a
 * construct the generator does not read fails instead of being dropped.
 *
 * Usage: bun scripts/gen-types.ts [--check]
 */
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

type Schema = {
	$ref?: string;
	$defs?: Record<string, Schema>;
	description?: string;
	type?: string | string[];
	const?: string;
	enum?: string[];
	anyOf?: Schema[];
	oneOf?: Schema[];
	allOf?: Schema[];
	items?: Schema;
	required?: string[];
	properties?: Record<string, Schema>;
	additionalProperties?: Schema | boolean;
};

const REPO = resolve(import.meta.dirname, '..');
const SCHEMAS = join(REPO, 'spec/schema/v2');

/** Every schema, in the order its types are written, and the name of its root.
 * The root of `blocks` is an array of `Block`, which needs no name. */
const ROOTS: Record<string, string | null> = {
	document: 'Document',
	summary: 'Summary',
	keyphrases: 'Keyphrases',
	clusters: 'Clusters',
	error: 'ErrorInfo',
	blocks: null
};

/** The keys the schema lets be absent because `matra analyze --json --depth`
 * removes them. Everything else matra returns carries them, so the types
 * describe a whole document, as the conformance runners do. */
const REMOVED_BY_DEPTH = ['Document.sections', 'Paragraph.sentences', 'Sentence.tokens'];

/** Names Python spells differently: `matra.Document` is a class there. */
const PYTHON_NAMES: Record<string, string> = { Document: 'DocumentDict', Block: 'BlockDict' };

/** What `matra.types` takes from `matra/_types.py`, which is written by hand. */
const PYTHON_BY_HAND = [
	'ERROR_KINDS',
	'Embedder',
	'FormatName',
	'KeyphraseMethodName',
	'Parser',
	'SummaryMethodName'
];

// --- reading the schemas ----------------------------------------------------

/** Keys that constrain a value and have no type of their own. */
const VALIDATION = ['minimum', 'maximum', 'minItems', 'pattern'];
const ROOT_ONLY = ['$schema', '$id', 'title', '$defs'];

/** A schema's keys as one string, without those `ignored`. */
const keysOf = (schema: Schema | undefined, ignored: string[] = []) =>
	Object.keys(schema ?? {})
		.filter((key) => !ignored.includes(key))
		.sort()
		.join(' ');

/** Fail unless `schema` has a shape the generator reads, and no other key. */
function verify(schema: Schema, at: string, place: 'root' | 'definition' | 'field' | 'nested') {
	const { type, properties = {}, required = [], additionalProperties: values, allOf = [] } = schema;
	const [first, second] = allOf;
	const [listed, open] = schema.anyOf ?? [];
	const root = place === 'root';
	const definition = place === 'definition';
	const object =
		(root || definition) && type === 'object' && required.every((key) => key in properties);

	const shapes: Record<string, boolean> = {
		$ref: true,
		type: true,
		oneOf: true,
		const: typeof schema.const === 'string',
		'items type': type === 'array',
		'additionalProperties type': type === 'object' && typeof values === 'object',
		allOf:
			allOf.length === 2 &&
			keysOf(first) === '$ref' &&
			keysOf(second, ['additionalProperties', 'properties', 'required']) === '',
		anyOf:
			definition &&
			schema.anyOf?.length === 2 &&
			keysOf(listed) === 'enum' &&
			!!listed?.enum?.every((value) => typeof value === 'string') &&
			keysOf(open) === 'type' &&
			open?.type === 'string',
		'allOf required': definition && allOf.length === 1 && keysOf(first) === '$ref' && first?.$ref === '#',
		'properties type': object,
		'properties required type': object,
		'additionalProperties properties required type': object && values === false,
		'allOf properties required type': root && object && allOf.every((one) => keysOf(one) === 'if then')
	};
	const ignored = [...VALIDATION, ...(place === 'nested' ? [] : ['description']), ...(root ? ROOT_ONLY : [])];
	const shape = keysOf(schema, ignored);
	if (!Object.hasOwn(shapes, shape) || !shapes[shape]) {
		throw new Error(`gen-types: ${at} has a shape this does not read: ${JSON.stringify(schema)}`);
	}

	for (const [key, value] of Object.entries(properties)) verify(value, `${at}.${key}`, 'field');
	for (const one of schema.oneOf ?? []) verify(one, `${at} oneOf`, 'nested');
	if (schema.items) verify(schema.items, `${at} items`, 'nested');
	if (typeof values === 'object') verify(values, `${at} values`, 'nested');
}

const definitions = new Map<string, Schema>();

function define(name: string, schema: Schema) {
	if (definitions.has(name)) throw new Error(`gen-types: ${name} is defined twice`);
	definitions.set(name, schema);
}

const found = readdirSync(SCHEMAS).map((file) => file.replace('.schema.json', ''));
if (found.sort().join() !== Object.keys(ROOTS).sort().join()) {
	throw new Error(`gen-types: ROOTS does not name exactly the schemas there: ${found}`);
}
for (const [file, rootName] of Object.entries(ROOTS)) {
	const root: Schema = JSON.parse(readFileSync(join(SCHEMAS, `${file}.schema.json`), 'utf8'));
	verify(root, file, 'root');
	if (!rootName !== !root.properties) throw new Error(`gen-types: ROOTS misnames ${file}'s root`);
	const extensions: [string, Schema][] = [];
	for (const [name, schema] of Object.entries(root.$defs ?? {})) {
		verify(schema, `${file} ${name}`, 'definition');
		if (rootName && schema.allOf?.[0]?.$ref === '#') extensions.push([name, schema]);
		else define(name, schema);
	}
	if (!rootName) continue;
	const properties = { ...root.properties };
	const own = extensions.map(([name, schema]) => {
		const keys: Record<string, Schema> = {};
		for (const key of schema.required ?? []) {
			if (!properties[key]) throw new Error(`gen-types: ${name} requires ${key}, which ${file} lacks`);
			keys[key] = properties[key];
			delete properties[key];
		}
		return [name, { ...schema, $ref: rootName, properties: keys }] as const;
	});
	define(rootName, { ...root, properties });
	for (const [name, schema] of own) define(name, schema);
}

const isConstraint = (name: string) => /^[a-z]/.test(name);

/** The values an open set lists, or undefined for any other schema. */
const known = (schema: Schema) => schema.anyOf?.[0]?.enum;

const isRequired = (type: string, schema: Schema, key: string) =>
	schema.required?.includes(key) || REMOVED_BY_DEPTH.includes(`${type}.${key}`);

/** `text` broken at spaces into lines of at most `width`. */
function wrap(text: string, width: number): string[] {
	const lines: string[] = [];
	for (const word of text.split(' ')) {
		const last = lines.at(-1);
		if (last === undefined || last.length + 1 + word.length > width) lines.push(word);
		else lines[lines.length - 1] = `${last} ${word}`;
	}
	return lines;
}

// --- the two languages ------------------------------------------------------

const PRIMITIVES = {
	ts: { string: 'string', integer: 'number', number: 'number', boolean: 'boolean', null: 'null' },
	py: { string: 'str', integer: 'int', number: 'float', boolean: 'bool', null: 'None' }
};

/** The type expression for a schema. */
function expression(schema: Schema, lang: 'ts' | 'py'): string {
	const ts = lang === 'ts';
	const union = (members: Schema[]) =>
		[...new Set(members.map((member) => expression(member, lang)))].join(' | ');

	if (schema.$ref) {
		const name = schema.$ref.split('/').at(-1)!;
		const definition = definitions.get(name);
		if (!definition) throw new Error(`gen-types: nothing defines ${schema.$ref}`);
		if (isConstraint(name)) return expression(definition, lang);
		if (ts) return name;
		return `${PYTHON_NAMES[name] ?? name}${known(definition) ? ' | str' : ''}`;
	}
	if (schema.allOf?.[0]?.$ref) return expression(schema.allOf[0], lang);
	if (schema.oneOf) return union(schema.oneOf);
	if (schema.const) return ts ? `'${schema.const}'` : `Literal["${schema.const}"]`;
	if (Array.isArray(schema.type)) return union(schema.type.map((type) => ({ type })));
	if (schema.type === 'array' && schema.items) {
		const item = expression(schema.items, lang);
		return ts ? `Array<${item}>` : `list[${item}]`;
	}
	if (schema.type === 'object' && typeof schema.additionalProperties === 'object') {
		const value = expression(schema.additionalProperties, lang);
		return ts ? `Record<string, ${value}>` : `dict[str, ${value}]`;
	}
	const primitive = PRIMITIVES[lang][schema.type as keyof typeof PRIMITIVES.ts];
	if (!primitive) throw new Error(`gen-types: cannot write ${JSON.stringify(schema)}`);
	return primitive;
}

function tsProse({ description }: Schema, indent = ''): string[] {
	if (!description) return [];
	const lines = wrap(description, 84);
	if (lines.length === 1) return [`${indent}/** ${description} */`];
	return [`${indent}/**`, ...lines.map((line) => `${indent} * ${line}`), `${indent} */`];
}

function tsType(name: string, schema: Schema): string[] {
	const values = known(schema);
	if (values) {
		const members = [...values.map((value) => `'${value}'`), '(string & {});'];
		return [...tsProse(schema), `export type ${name} =`, ...members.map((m) => `\t| ${m}`)];
	}
	if (!schema.properties) {
		return [...tsProse(schema), `export type ${name} = ${expression(schema, 'ts')};`];
	}
	const fields = Object.entries(schema.properties).flatMap(([key, value]) => {
		const optional = isRequired(name, schema, key) ? '' : '?';
		return [...tsProse(value, '\t'), `\t${key}${optional}: ${expression(value, 'ts')};`];
	});
	const base = schema.$ref ? ` extends ${schema.$ref}` : '';
	return [...tsProse(schema), `export interface ${name}${base} {`, ...fields, '}'];
}

function pyProse({ description }: Schema, indent = ''): string[] {
	if (!description) return [];
	const lines = wrap(`"""${description.replaceAll('\\', '\\\\')}`, 79 - indent.length);
	if (lines.length === 1) lines[0] += '"""';
	else lines.push('"""');
	return lines.map((line) => indent + line);
}

function pyType(name: string, schema: Schema): string[] {
	const values = known(schema);
	if (values) {
		const members = values.map((value) => `    "${value}",`);
		return [`${name} = Literal[`, ...members, ']', ...pyProse(schema)];
	}
	const written = PYTHON_NAMES[name] ?? name;
	if (!schema.properties) {
		return [`type ${written} = ${expression(schema, 'py')}`, ...pyProse(schema)];
	}
	const keys = Object.entries(schema.properties);
	const total = keys.some(([key]) => isRequired(name, schema, key));
	const fields = keys.flatMap(([key, value]) => {
		const type = expression(value, 'py');
		const optional = total && !isRequired(name, schema, key);
		return [`    ${key}: ${optional ? `NotRequired[${type}]` : type}`, ...pyProse(value, '    ')];
	});
	const base = schema.$ref ?? (total ? 'TypedDict' : 'TypedDict, total=False');
	return [`class ${written}(${base}):`, ...pyProse(schema, '    '), '', ...fields];
}

// --- the two files ----------------------------------------------------------

const types = [...definitions].filter(([name]) => !isConstraint(name));

const typescript = `// Generated from spec/schema/v2/ by scripts/gen-types.ts. Do not edit: change the
// schema and run \`just types\`.

${types.map(([name, schema]) => tsType(name, schema).join('\n')).join('\n\n')}
`;

const [constant, ...names] = PYTHON_BY_HAND;
const exported = [...names, ...types.map(([name]) => PYTHON_NAMES[name] ?? name)].sort();
const python = `"""Runtime-available type shapes for matra's domain types.

Generated from \`spec/schema/v2/\` by \`scripts/gen-types.ts\`. Do not edit:
change the schema and run \`just types\`. What the schema does not describe
is written by hand in \`matra/_types.py\` and exported here.

Each shape mirrors the type of the same name in \`src/domain.rs\`, as
\`pythonize\` writes it; \`DocumentDict\` mirrors \`Document\`, \`ErrorInfo\`
mirrors \`Error\`, and the block types mirror \`Block\`. They are defined here
and not in \`_core.pyi\`, so they can be imported at runtime.
"""

from __future__ import annotations

from typing import Literal, NotRequired, TypedDict

from matra._types import (
${PYTHON_BY_HAND.map((name) => `    ${name},`).join('\n')}
)


${types.map(([name, schema]) => pyType(name, schema).join('\n')).join('\n\n\n')}


__all__ = [
${[constant, ...exported].map((name) => `    "${name}",`).join('\n')}
]
`;

const check = process.argv.includes('--check');
for (const [path, text] of [
	['typescript/src/types.ts', typescript],
	['python/matra/types.py', python]
] as const) {
	const file = join(REPO, path);
	if (!check) writeFileSync(file, text);
	else if (readFileSync(file, 'utf8') !== text) {
		console.error(`FAIL: ${path} is not what spec/schema/v2/ generates. Run \`just types\`.`);
		process.exitCode = 1;
	}
}
if (!process.exitCode) console.log(`gen-types: ${types.length} types, ${check ? 'current' : 'written'}`);
