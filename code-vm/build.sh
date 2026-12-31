#!/usr/bin/env bash
# Run with Zig 0.14.1 on PATH. Usage: build.sh [FOLDER [js|sql]]. Inputs can be
# supplied in FOLDER by a local checkout. A name builds that module alone.
set -euo pipefail
cd "$(dirname "$0")"
sources=${1:-"$PWD/target"}
mkdir -p "$sources"
sources=$(cd "$sources" && pwd)
only=${2:-}
[[ "$only" == @(|js|sql) ]]
[[ "$(zig version)" == '0.14.1' ]]
common=(-target wasm32-wasi -mexec-model=reactor -Os -g0 -Wl,--export=buffer -Wl,--export=solve -Wl,-z,stack-size=1048576 -Wl,--strip-all)

quickjs() {
    cd "$sources"
    if [[ ! -f quickjs.tar.xz && ! -d quickjs.git ]]; then
        curl -fLsS -o quickjs.tar.xz https://bellard.org/quickjs/quickjs-2025-09-13-2.tar.xz ||
            git clone --bare https://github.com/bellard/quickjs quickjs.git
    fi
    rm -rf quickjs-2025-09-13
    if [[ -d quickjs.git ]]; then
        # The release in the official mirror. A commit is the digest of its content.
        mkdir quickjs-2025-09-13
        git -C quickjs.git archive fa628f8c523ecac8ce560c081411e91fcaba2d20 | tar x -C quickjs-2025-09-13
    else
        echo '996c6b5018fc955ad4d06426d0e9cb713685a00c825aa5c0418bd53f7df8b0b4  quickjs.tar.xz' | sha256sum -c -
        tar xf quickjs.tar.xz
    fi
    cd - >/dev/null
    local q="$sources/quickjs-2025-09-13"
    # The unused setjmp header requires a WebAssembly extension even without calls.
    sed -i '/^#include <setjmp.h>$/d' "$q/dtoa.c"
    zig cc "${common[@]}" -Wl,--export=init -DEMSCRIPTEN -D_GNU_SOURCE '-DCONFIG_VERSION="2025-09-13"' \
        -I"$q" js.c "$q"/{quickjs,dtoa,libregexp,libunicode,cutils}.c -o ../src/js.wasm
}

sqlite() {
    cd "$sources"
    if [[ ! -f sqlite.zip ]]; then
        curl -fLsS -o sqlite.zip https://sqlite.org/2026/sqlite-amalgamation-3510200.zip
    fi
    echo '6e2a845a493026bdbad0618b2b5a0cf48584faab47384480ed9f592d912f23ec  sqlite.zip' | sha256sum -c -
    unzip -oq sqlite.zip
    cd - >/dev/null
    local s="$sources/sqlite-amalgamation-3510200"
    zig cc "${common[@]}" -DSQLITE_OS_OTHER=1 -DSQLITE_OMIT_LOAD_EXTENSION -DSQLITE_OMIT_SHARED_CACHE \
        -DSQLITE_OMIT_WAL -DSQLITE_OMIT_UTF16 -DSQLITE_THREADSAFE=0 -DSQLITE_TEMP_STORE=3 \
        -DSQLITE_DQS=0 -DSQLITE_DEFAULT_MEMSTATUS=0 -DSQLITE_OMIT_DESERIALIZE \
        -I"$s" sql.c "$s/sqlite3.c" -o ../src/sql.wasm
}

if [[ "$only" != sql ]]; then quickjs; fi
if [[ "$only" != js ]]; then sqlite; fi
sha256sum ../src/{js,sql}.wasm
