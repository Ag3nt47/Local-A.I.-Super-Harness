# Python evaluator

The guest is the Rust [Monty 1.7.0](https://github.com/pydantic/monty) interpreter and a small fixed-buffer interface. The host uses Wasmi to validate and interpret its WebAssembly. It links no WASI library. Host imports either write a fixed clock or seed into guest memory, or trap. The guest never receives a directory, environment, host function for I/O or connection. No native Python or JavaScript runtime is started.

Only module code is shared. Every execution starts from the same guest memory and cannot see anything an earlier one wrote. It gets a 24 MiB linear memory cap, fuel in slices of 25 million Wasmi units and at most 1,024 output bytes. Release builds stop granting new slices once evaluation has taken 80 ms, and never grant more than 4,096. Time is the working limit. Wasmi charges a loop by the size of its body, so every step of the interpreter's dispatch loop costs tens of thousands of units for well under a microsecond of work. The earlier limit of six slices therefore stopped any program after about 3,000 interpreter steps, a loop of roughly 500 iterations. A loop of about 100,000 simple steps now fits. Candidate programs for one question share twice the time of a single program. Unoptimized debug builds allow 2.5 seconds between the start of evaluation and the last refill. These checks happen between slices, so a running slice and first-use module preparation can add time. No host trap is resumed. The first use includes module validation and translation. A nonblocking permit admits one question at a time. A question that compares several candidate programs may run up to two Python instances at once under that permit. The proxy schedules that work away from its streaming loop. Explicit `/python` commands stay local and can fail with HTTP 422. Ordinary output questions may be forwarded to the model if the tool is busy, encounters unsupported syntax or exceeds its budget.

The guest accepts a subset of Python. Some operations are unavailable, clock and random sources are artificial, and behavior can differ from CPython. The guest screens names associated with common non-deterministic operations. Quoted data and comments are handled separately from Python identifiers. Isolation relies on the WebAssembly runtime and limits, not the spelling of a Python call. Use your actual interpreter to test application behavior.

Ruff syntax nodes identify selected method references, translation tables, deletions of individual elements and contiguous list slices. The guest adapts these operations when the relevant builtins are unambiguous. It accepts byte-string results. For a few additional ASCII-compatible encodings, it can handle ASCII input. Unknown or unsupported conversions request a name that the host never resolves. This prevents a Python exception handler from treating a missing interpreter feature as a result. Monty must complete on its own before the guest releases an answer.

## Prepared instances

A one-shot command builds one instance for each execution. The server calls `harness::warm()` at start-up and works differently.

- A helper thread translates the guest code by running a few constant sample programs, then keeps up to two Python instances prepared.
- Each new instance evaluates the constant `0` once. Its memory at that point is the starting image. After a question, an instance that returned normally and still has its original size gets the whole image written back. The stack pointer is the module's only mutable global, and a normal return leaves it unchanged. [A test](../src/vm.rs) fails if a rebuilt module gains another one.
- An instance that ran out of budget, trapped or grew its memory is dropped and replaced.
- The JavaScript and SQLite guests get a new instance for every execution. The helper thread builds the next one ahead of time.

Prepared instances and compiled patterns raise the idle memory of the server. On the development machine it used about 83 MB at rest and 107 MB after the mixed workload. The preceding build started at 6 MB and reached 68 MB on that workload.

## Rebuild

The checked-in module avoids requiring another compiler target on end-user computers. For the current binary we used the following commands from the repository root on Linux x86-64, with the standard crates.io registry and Rust 1.101.0.

~~~sh
rustup target add wasm32-wasip1
bash python-vm/build.sh
sha256sum src/python.wasm
cargo test --locked --manifest-path python-vm/Cargo.toml
cargo test --locked --test guest --test guest_strings --test output_contract
~~~

The current module's SHA-256 is `345bd6d8896c6c252b3395dc6cff98d3c1f70150dfa84033ffabd19aa8ad99f9`. It is built for speed with `opt-level = 3`. The preceding module, `01023dc5a687f13f1d8c0409b7938a5be318787aea28c41c38e6342fbadee194`, came from the same sources with `opt-level = "s"` and was 1.7 MB smaller. Toolchain and build environment differences can affect the bytes. Review dependency changes in the guest's own Cargo.lock. The Wasmi host and the native app use a separate Cargo.lock.

The Monty license and the included CPython modules' license and notice are in this directory. Run `lash licenses` to read them from an installed standalone binary.
