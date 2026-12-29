#!/usr/bin/env bash
# Build the npm package into target/npm/mox-labs-matra-VERSION.tgz: the JavaScript and
# types compiled from typescript/src, the two compiled modules, the licences,
# the README. Needs what scripts/build-wasm.sh needs, bun and npm.
#
# typescript/package.json is marked private, so `npm publish` in the tree is
# refused: the tarball is the only thing that can be published.
set -euo pipefail

cd "$(dirname "$0")/.."

bash scripts/build-wasm.sh
(cd typescript && bun install --frozen-lockfile)

package=$(mktemp -d)
typescript/node_modules/.bin/tsc -p typescript/tsconfig.package.json --outDir "$package"
# The compiler rewrites `./worker.ts` where it is imported, not where a worker
# is started from its address, which a bundler needs written out like this.
for file in engine node; do
    sed 's/\(new URL(.*\)\.ts\(.*import\.meta\.url)\)/\1.js\2/' "$package/src/$file.js" >"$package/$file"
    mv "$package/$file" "$package/src/$file.js"
done
if grep -rn "\.ts['\"]" "$package" --include='*.js'; then
    echo "FAIL: the compiled JavaScript names a TypeScript file" >&2
    exit 1
fi
cp typescript/wasm/{matra.js,matra_bg.wasm,udpipe.js,udpipe.wasm,udpipe.LICENSE} "$package/wasm/"
node scripts/crate-notices.ts >"$package/wasm/matra.LICENSE"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$package/wasm/rust-std.LICENSE.html"
cp LICENSE typescript/README.md typescript/package.json "$package/"

packed=$(mktemp -d)
name=$(cd "$package" && npm pkg delete private scripts devDependencies && npm pack --silent --pack-destination "$packed")

# The model is not matra's to redistribute. It does not compress, so a tarball
# smaller than it holds no copy, under any name or inside another file.
model_bytes=$(sed -n 's/^export const MODEL_BYTES = \([0-9_]*\);$/\1/p' typescript/wasm/generated.ts)
bytes=$(($(wc -c <"$packed/$name")))
if [ "$bytes" -ge "$((${model_bytes//_/} / 4))" ]; then
    echo "FAIL: $packed/$name is $bytes bytes, which is room for part of the parsing model" >&2
    exit 1
fi
mkdir -p target/npm
mv "$packed/$name" target/npm/
tar -tzvf "target/npm/$name"
echo "target/npm/$name: $bytes bytes, and no model"
