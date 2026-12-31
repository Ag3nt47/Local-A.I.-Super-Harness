# JavaScript and SQLite guests

SwitchBlade embeds two WebAssembly modules. Users and ordinary Cargo builds need neither Zig nor a system JavaScript or database installation.

- [QuickJS 2025-09-13-2](QUICKJS-LICENSE) evaluates short, self-contained expressions and scalar console output. The wrapper drains at most 256 pending jobs. There are no OS modules, timers, wall clock or JavaScript randomness. Its `init` makes the engine, the context and the console. Its `solve` evaluates one program.
- [SQLite 3.51.2](SQLITE-NOTICE) uses a private in-memory database. The wrapper permits a read-only query with one result column and selected functions. Statements that create and fill tables in that private database may come before it. Its virtual filesystem denies opens. Loadable extensions are disabled.

[The Rust host](../src/vm.rs) shares compiled modules and gives each evaluation a new instance, limited memory, output and fuel. The server builds the next instance ahead of time on a helper thread. No host WASI runtime is linked. These wrappers implement only the output conventions in [the router](../src/programs.rs). Candidate repairs can be tested on small generated examples. A unique match on those examples is still a heuristic.

Starting QuickJS takes about 2 ms, longer than most programs run. A server or `lash engine` therefore runs `init` in an instance that never sees a question, keeps the memory it leaves, about 200 KB, and copies that into each new instance in about 0.05 ms. Nothing a program does can reach that copy or the next program. The fuel that `init` takes still comes out of every program's budget, so a loop ends at the same turn as when both were one call. In 20,000 random programs `solve` never took more fuel than the single call did, and at most 0.4 % of one slice less. `lash ask` runs `init` in place. SQLite keeps one call, since opening its database takes about 0.1 ms.

## Rebuild

On Linux, use Bash, Zig **0.14.1**, GNU sed, curl, git, tar with xz support, unzip and sha256sum. Run `bash code-vm/build.sh` from the repository root. The script downloads the two pinned archives and checks their SHA-256 digests before extraction. When bellard.org cannot be reached, it takes the same QuickJS release from the official GitHub mirror, pinned to commit `fa628f8c523ecac8ce560c081411e91fcaba2d20`. The script extracts sources, removes an unused include from QuickJS and overwrites both modules under `src/`.

For an offline build, give it the path of a directory containing `quickjs.tar.xz` and `sqlite.zip`. A bare clone of the mirror named `quickjs.git` can stand in for the first. A second argument, `js` or `sql`, builds that module alone. Zig is also on PyPI as `ziglang==0.14.1`. A script named `zig` on PATH that runs `python3 -m ziglang "$@"` is enough.

The current JavaScript module was built from the mirror in a session that could not reach bellard.org. With the wrapper as it was before `init` was split off, that commit reproduced the preceding module, `d43d43425283a2158d81c33d4dc1efd0b645a667eaf331f3f29aaf7ed767fbd8`, byte for byte. The nearest commits on either side of it with other engine code do not.

The current SQLite module was built in a session that could not reach sqlite.org. Its amalgamation came from the `version-3.51.2` tag of the official GitHub mirror with `make sqlite3.c`. With the unchanged wrapper that source reproduced the preceding module, `0aa27d5e760c8044c877d9f3e08d1f211f3a22121faedc5124485e0685f62626`, byte for byte.

Expected SHA-256 digests for this build

```text
b78cbeaec093a47e869ff25df3e4c1b00ecf173d9845f8dedc3d0f7568328555  src/js.wasm
3b79cca37a3d73870e459b2017132a04cdedd5bd1ed9d0ca87cf8f8416ec4f9f  src/sql.wasm
```

Run `cargo test --locked --lib vm::` and `cargo test --locked --lib programs::` after rebuilding. For the separate Python guest, see [python-vm](../python-vm/).
