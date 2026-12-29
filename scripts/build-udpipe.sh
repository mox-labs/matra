#!/usr/bin/env bash
# Build UDPipe's C++ as WebAssembly, with the JavaScript that loads it, into
# typescript/wasm/, which git ignores.
#
# The source is the copy the udpipe-rs crate vendors, at the version and
# checksum Cargo.lock pins for the native build, behind that crate's own C
# interface and compiled with its flags. One pin, two builds.
#
# The compiler is the Emscripten release named here, downloaded from where its
# SDK downloads it, checked against the digest below, and unpacked into
# target/tools/. Its SDK publishes no digest: these are of the files as
# downloaded on 2026-12-28, whose CRC32C matched the one the host publishes.
# It needs Python 3.10 and Node.js.
set -euo pipefail

cd "$(dirname "$0")/.."

version=7.0.5
release=0c579737e35d4ae5609d3984dbda51ac113f7dff
case "$(uname -s)-$(uname -m)" in
Darwin-arm64)
    archive=mac/$release/wasm-binaries-arm64.tar.xz
    sha256=a62346f3b926c82133d6ffea9c82b79532e6ba26de3c3a99bc61dbeb74e3dbbc
    ;;
Linux-x86_64)
    archive=linux/$release/wasm-binaries.tar.xz
    sha256=7f9040402eddaa48a673ba1d4268a83b3271222fe6534d7d579f8607e715ebd0
    ;;
*)
    echo "FAIL: no Emscripten $version is pinned here for $(uname -s) $(uname -m)" >&2
    exit 1
    ;;
esac

out=typescript/wasm
crate=$(dirname "$(cargo metadata --locked --format-version 1 |
    node -p 'JSON.parse(fs.readFileSync(0)).packages.find((p) => p.name === "udpipe-rs").manifest_path')")

# What this build is made from. A build already made from it stands.
made_from="$sha256 $(basename "$crate") $(shasum -a 256 <"$0")"
if [ -f "$out/udpipe.wasm" ] && [ "$(cat "$out/udpipe.stamp" 2>/dev/null)" = "$made_from" ]; then
    echo "udpipe.wasm: up to date"
    exit 0
fi

sdk=$PWD/target/tools/emscripten-$version
if [ ! -f "$sdk/checked" ]; then
    mkdir -p "$sdk"
    curl -sSLf -o "$sdk/archive.tar.xz" \
        "https://storage.googleapis.com/webassembly/emscripten-releases-builds/$archive"
    echo "$sha256  $sdk/archive.tar.xz" | shasum -a 256 -c -
    tar -xJf "$sdk/archive.tar.xz" -C "$sdk" --strip-components=1
    : >"$sdk/archive.tar.xz"
    touch "$sdk/checked"
fi
cat >"$sdk/config" <<CONFIG
LLVM_ROOT = '$sdk/bin'
BINARYEN_ROOT = '$sdk'
NODE_JS = '$(command -v node)'
CONFIG
export EM_CONFIG=$sdk/config
PATH=$sdk/emscripten:$PATH
emcc --version | grep -qF " $version " || {
    echo "FAIL: $sdk is not Emscripten $version" >&2
    exit 1
}

# The files and flags of the crate's build.rs. The newer exception instruction
# (EPR-0007, decision 4) is chosen when compiling and again when linking.
src=$crate/vendor/udpipe/src
exceptions="-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0"
flags="-O2 -DNDEBUG -std=c++11 -w $exceptions -I$crate/include -I$src"
subdirs="model morphodita parsito sentence unilib utils tokenizer trainer"
for dir in $subdirs; do
    flags="$flags -I$src/$dir"
done
objects=target/udpipe/$(basename "$crate")
mkdir -p "$objects" "$out"
export crate flags objects
# shellcheck disable=SC2016 # The inner shell expands these.
{
    ls "$src"/*.cpp "$crate/src/udpipe_wrapper.cpp"
    for dir in $subdirs; do find "$src/$dir" -name '*.cpp'; done
} | xargs -P 8 -I{} bash -c \
    'emcc $flags -c "$1" -o "$objects/$(echo "${1#"$crate/"}" | tr / _).o"' _ {}
emar rcs "$objects/libudpipe.a" "$objects"/*.o

# shellcheck disable=SC2086
em++ -O2 $exceptions "$objects/libudpipe.a" -o "$out/udpipe.js" --no-entry \
    -sEXPORTED_FUNCTIONS=_malloc,_free,_udpipe_model_load_from_memory,_udpipe_parse,_udpipe_result_word_count,_udpipe_result_get_word,_udpipe_result_free,_udpipe_get_error \
    -sEXPORTED_RUNTIME_METHODS=HEAPU8,HEAP32,stackSave,stackRestore,stackAlloc \
    -sMODULARIZE -sEXPORT_ES6 -sENVIRONMENT=worker -sFILESYSTEM=0 \
    -sALLOW_MEMORY_GROWTH -sSTACK_SIZE=1MB

# What a copy of udpipe.wasm and udpipe.js has to carry with it.
lib=$sdk/emscripten/system/lib
{
    cat <<NOTICE
udpipe.wasm and udpipe.js are UDPipe 1, by Milan Straka and Jana Strakova of the
Institute of Formal and Applied Linguistics, Charles University, compiled with
Emscripten $version. UDPipe is under the Mozilla Public License 2.0. Its source,
unmodified, is in the crate $(basename "$crate"):
https://crates.io/crates/udpipe-rs, and from its authors at
https://github.com/ufal/udpipe. matra's repository, https://github.com/mox-labs/matra,
holds the script that compiles it, scripts/build-udpipe.sh.

Compiled in with it, and in the public domain: the LZMA SDK, by Igor Pavlov, and
dlmalloc, by Doug Lea. The rest is under the licenses below. No model is included.
NOTICE
    for text in "$crate/vendor/udpipe/LICENSE" "$crate/LICENSE-MIT" "$sdk/emscripten/LICENSE" \
        "$lib/libc/musl/COPYRIGHT" "$lib/libcxx/LICENSE.TXT"; do
        printf '\n\n======== %s ========\n\n' "$(case "$text" in
            */vendor/*) echo "UDPipe" ;;
            */LICENSE-MIT) echo "udpipe-rs, the C interface" ;;
            */emscripten/LICENSE) echo "Emscripten" ;;
            */musl/*) echo "musl, the C library" ;;
            *) echo "LLVM: libc++, libc++abi, libunwind, compiler-rt" ;;
        esac)"
        cat "$text"
    done
} >"$out/udpipe.LICENSE"
echo "$made_from" >"$out/udpipe.stamp"
echo "udpipe.wasm: $(basename "$crate"), Emscripten $version"
