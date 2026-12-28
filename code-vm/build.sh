#!/usr/bin/env bash
# Run with Zig 0.14.1 on PATH. Inputs can be supplied by a local checkout.
set -euo pipefail
cd "$(dirname "$0")"
sources=${1:-"$PWD/target"}
mkdir -p "$sources"
sources=$(cd "$sources" && pwd)
cd "$sources"
if [[ ! -f quickjs.tar.xz ]]; then
    curl -fLsS -o quickjs.tar.xz https://bellard.org/quickjs/quickjs-2025-09-13-2.tar.xz
fi
if [[ ! -f sqlite.zip ]]; then
    curl -fLsS -o sqlite.zip https://sqlite.org/2026/sqlite-amalgamation-3510200.zip
fi
echo '996c6b5018fc955ad4d06426d0e9cb713685a00c825aa5c0418bd53f7df8b0b4  quickjs.tar.xz
6e2a845a493026bdbad0618b2b5a0cf48584faab47384480ed9f592d912f23ec  sqlite.zip' | sha256sum -c -
tar xf quickjs.tar.xz
unzip -oq sqlite.zip
cd - >/dev/null
[[ "$(zig version)" == '0.14.1' ]]
q="$sources/quickjs-2025-09-13"
# The unused setjmp header requires a WebAssembly extension even without calls.
sed -i '/^#include <setjmp.h>$/d' "$q/dtoa.c"
s="$sources/sqlite-amalgamation-3510200"
common=(-target wasm32-wasi -mexec-model=reactor -Os -g0 -Wl,--export=buffer -Wl,--export=solve -Wl,-z,stack-size=1048576 -Wl,--strip-all)
zig cc "${common[@]}" -DEMSCRIPTEN -D_GNU_SOURCE '-DCONFIG_VERSION="2025-09-13"' \
    -I"$q" js.c "$q"/{quickjs,dtoa,libregexp,libunicode,cutils}.c -o ../src/js.wasm
zig cc "${common[@]}" -DSQLITE_OS_OTHER=1 -DSQLITE_OMIT_LOAD_EXTENSION -DSQLITE_OMIT_SHARED_CACHE \
    -DSQLITE_OMIT_WAL -DSQLITE_OMIT_UTF16 -DSQLITE_THREADSAFE=0 -DSQLITE_TEMP_STORE=3 \
    -DSQLITE_DQS=0 -DSQLITE_DEFAULT_MEMSTATUS=0 -DSQLITE_OMIT_DESERIALIZE \
    -I"$s" sql.c "$s/sqlite3.c" -o ../src/sql.wasm
sha256sum ../src/{js,sql}.wasm
