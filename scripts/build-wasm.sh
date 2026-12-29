#!/usr/bin/env bash
# Build matra's core as WebAssembly, with the JavaScript that loads it, into
# typescript/wasm/, which git ignores, and beside it the parser, which
# scripts/build-udpipe.sh compiles at the same time.
#
# The `wasm-bindgen` command reads only what the same version of the crate
# wrote, so three places name one version: the exact requirement in
# Cargo.toml, Cargo.lock, and the command that runs here. The build fails
# when they differ.
#
# The command is the one on PATH when it is the pinned version, and is
# otherwise installed into target/tools/.
set -euo pipefail

cd "$(dirname "$0")/.."

pin=$(sed -n 's/^wasm-bindgen = { version = "=\([0-9.]*\)".*/\1/p' Cargo.toml)
locked=$(awk '/^name = "wasm-bindgen"$/{f=1;next} f&&/^version = /{print;exit}' Cargo.lock | sed 's/.*"\(.*\)".*/\1/')
if [ -z "$pin" ]; then
    echo "FAIL: Cargo.toml pins no exact wasm-bindgen version" >&2
    exit 1
fi
if [ "$locked" != "$pin" ]; then
    echo "FAIL: Cargo.toml pins wasm-bindgen $pin, Cargo.lock holds '$locked'" >&2
    exit 1
fi

bash scripts/build-udpipe.sh &
parser=$!

version_of() { "$1" --version 2>/dev/null | sed 's/^wasm-bindgen //'; }
bindgen=wasm-bindgen
if [ "$(version_of "$bindgen")" != "$pin" ]; then
    bindgen="target/tools/wasm-bindgen-$pin/bin/wasm-bindgen"
    [ -x "$bindgen" ] || cargo install wasm-bindgen-cli --version "=$pin" --locked --root "target/tools/wasm-bindgen-$pin"
fi
if [ "$(version_of "$bindgen")" != "$pin" ]; then
    echo "FAIL: Cargo.toml pins wasm-bindgen $pin, the command says '$(version_of "$bindgen")'" >&2
    exit 1
fi
echo "wasm-bindgen $pin: Cargo.toml, Cargo.lock and the command agree"

# build PROFILE DIRECTORY
build() {
    cargo build --lib --profile "$1" --no-default-features --features wasm --target wasm32-unknown-unknown
    "$bindgen" --target web --out-dir "$2" "target/wasm32-unknown-unknown/${1/#dev/debug}/matra.wasm"
}
build release typescript/wasm
wait "$parser"

# What the package takes from the crate: names and limits from the core, and
# the size of the model from its pin.
model_bytes=$(sed -n 's/^const ENGLISH_MODEL_SIZE: u64 = \([0-9_]*\);$/\1/p' src/nlp/pin.rs)
[ -n "$model_bytes" ] || {
    echo "FAIL: src/nlp/pin.rs states no ENGLISH_MODEL_SIZE" >&2
    exit 1
}
node --input-type=module - >typescript/wasm/generated.ts <<JS
import { readFileSync } from 'node:fs';
import { initSync, names, caps } from './typescript/wasm/matra.js';
initSync({ module: readFileSync('typescript/wasm/matra_bg.wasm') });
for (const [type, known] of Object.entries(JSON.parse(names())))
	console.log(\`export type \${type} = \${known.map((name) => \`'\${name}'\`).join(' | ')};\`);
console.log('/** The bounds matra keeps. No setting changes one. */');
console.log(\`export const limits = \${caps()} as const;\`);
console.log('/** The size of the parsing model the core accepts. */');
console.log('export const MODEL_BYTES = $model_bytes;');
JS

# The package again around a debug build, whose core can be made to panic.
build dev target/wasm-debug/wasm
cp typescript/wasm/{generated.ts,udpipe.js,udpipe.wasm} target/wasm-debug/wasm/
cp -R typescript/src target/wasm-debug/
