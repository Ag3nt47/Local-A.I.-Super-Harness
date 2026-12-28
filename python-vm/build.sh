#!/usr/bin/env bash
# This build is needed only when updating the bundled guest.
set -euo pipefail
cd "$(dirname "$0")"
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/python-vm"
cargo build --release --locked --target wasm32-wasip1
install -m 644 target/wasm32-wasip1/release/switchblade_python.wasm ../src/python.wasm
