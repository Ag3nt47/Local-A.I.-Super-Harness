# Python evaluator

The guest is the Rust [Monty 1.7.0](https://github.com/pydantic/monty) interpreter and a small fixed-buffer interface. The host uses Wasmi to validate and interpret its WebAssembly. It links no WASI library. Host imports either write a fixed clock or seed into guest memory, or trap. The guest never receives a directory, environment, host function for I/O or connection. No native Python or JavaScript runtime is started.

Only module code is shared. Each execution gets a fresh instance with a 24 MiB linear memory cap, 25 million Wasmi fuel units and at most 1,024 output bytes. Fuel is an instruction budget, not a wall clock guarantee. The first use includes module validation and translation. A nonblocking permit admits one guest at a time. The proxy schedules that work away from its streaming loop. Explicit `/python` commands stay local and can fail with HTTP 422. Ordinary output questions may be forwarded to the model if the tool is busy, encounters unsupported syntax or exceeds its budget.

The guest accepts a subset of Python. Some operations are unavailable, clock and random sources are artificial, and behavior can differ from CPython. The host screens common non-deterministic operations. Isolation relies on the WebAssembly runtime and limits, not the spelling of a Python call. Use your actual interpreter to test application behavior.

The compatibility pass uses Ruff syntax nodes to adapt deletion of a single list or dictionary element and calls to unbound string methods. It leaves unsupported operations such as slice deletion to the interpreter and skips the rewrites when it detects shadowed builtins. The pass lives in the same bounded guest.

## Rebuild

The checked-in module avoids requiring another compiler target on end-user computers. For the current binary we used the following commands from the repository root on Linux x86-64, with the standard crates.io registry and Rust 1.101.0.

~~~sh
rustup target add wasm32-wasip1
bash python-vm/build.sh
sha256sum src/python.wasm
cargo test --locked --test guest
~~~

The release candidate's module SHA-256 is `b735d824731e83b4b67d0fc9f6e7896e5b59be3b2cb8bcb52a879b3d24b08d77`. Toolchain and build environment differences can affect the bytes. Review dependency changes in the guest's own Cargo.lock. The Wasmi host and the native app use a separate Cargo.lock.

The Monty license and the included CPython modules' license and notice are in this directory. Run `lash licenses` to read them from an installed standalone binary.
