# JavaScript and SQLite guests

SwitchBlade embeds two WebAssembly modules. Users and ordinary Cargo builds need neither Zig nor a system JavaScript or database installation.

- [QuickJS 2025-09-13-2](QUICKJS-LICENSE) evaluates short, self-contained expressions and scalar console output. The wrapper drains at most 256 pending jobs. There are no OS modules, timers, wall clock or JavaScript randomness.
- [SQLite 3.51.2](SQLITE-NOTICE) uses a private in-memory database. The wrapper permits a single read-only query with one result column and selected functions. Its virtual filesystem denies opens. Loadable extensions are disabled.

[The Rust host](../src/vm.rs) shares compiled modules and gives each evaluation a new instance, limited memory, output and fuel. The server builds the next instance ahead of time on a helper thread. No host WASI runtime is linked. These wrappers implement only the output conventions in [the router](../src/programs.rs). Candidate repairs can be tested on small generated examples. A unique match on those examples is still a heuristic.

## Rebuild

On Linux, use Bash, Zig **0.14.1**, GNU sed, curl, tar with xz support, unzip and sha256sum. Run `bash code-vm/build.sh` from the repository root. The script downloads the two pinned archives and checks their SHA-256 digests before extraction. For an offline build, give it the path of a directory containing `quickjs.tar.xz` and `sqlite.zip`. The script extracts sources there, removes an unused include from QuickJS and overwrites both modules under `src/`.

Expected SHA-256 digests for this build

```text
d43d43425283a2158d81c33d4dc1efd0b645a667eaf331f3f29aaf7ed767fbd8  src/js.wasm
0aa27d5e760c8044c877d9f3e08d1f211f3a22121faedc5124485e0685f62626  src/sql.wasm
```

Run `cargo test --locked --lib programs::` after rebuilding. For the separate Python guest, see [python-vm](../python-vm/).
