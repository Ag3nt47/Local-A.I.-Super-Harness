# Python evaluator

The guest is the Rust [Monty 1.8.0-beta.4](https://github.com/pydantic/monty) interpreter and a small fixed-buffer interface. The host uses Wasmi to validate and interpret its WebAssembly. It links no WASI library. Host imports either write a fixed clock or seed into guest memory, or trap. The guest never receives a directory, environment, host function for I/O or connection. No native Python or JavaScript runtime is started.

Only module code is shared. Every execution starts from the same guest memory and cannot see anything an earlier one wrote. It gets a 24 MiB linear memory cap, fuel in slices of 25 million Wasmi units and at most 1,024 output bytes. Release builds stop granting new slices once evaluation has used its time allowance, and never grant more than 4,096. The allowance is 300 ms on the reference machine. A server scales it between 150 ms and 2.4 s by timing a fixed loop at start-up, so a program that fits on the reference machine also fits on a slower one. See [the speed adapter](../README.md#speed-adapter). Time is the working limit. Wasmi charges a loop by the size of its body, so every step of the interpreter's dispatch loop costs tens of thousands of units for well under a microsecond of work. The earlier limit of six slices therefore stopped any program after about 3,000 interpreter steps, a loop of roughly 500 iterations. A loop of about 100,000 simple steps now fits. Candidate programs for one question share twice the time of a single program. Unoptimized debug builds allow 2.5 seconds between the start of evaluation and the last refill. These checks happen between slices, so a running slice and first-use module preparation can add time. No host trap is resumed. The first use includes module validation and translation. A nonblocking permit admits one question at a time. A question that compares several candidate programs may run up to two Python instances at once under that permit. The proxy schedules that work away from its streaming loop. Explicit `/python` commands stay local and can fail with HTTP 422. Ordinary output questions may be forwarded to the model if the tool is busy, encounters unsupported syntax or exceeds its budget.

The guest accepts a subset of Python. Some operations are unavailable, clock and random sources are artificial, and behavior can differ from CPython. The guest screens names associated with common non-deterministic operations. Quoted data and comments are handled separately from Python identifiers. Isolation relies on the WebAssembly runtime and limits, not the spelling of a Python call. Use your actual interpreter to test application behavior.

Ruff syntax nodes identify selected method references, translation tables, deletions of individual elements and contiguous list slices. The guest adapts these operations when the relevant builtins are unambiguous. It accepts byte-string results. For a few additional ASCII-compatible encodings, it can handle ASCII input. Unknown or unsupported conversions request a name that the host never resolves. This prevents a Python exception handler from treating a missing interpreter feature as a result. Monty must complete on its own before the guest releases an answer.

## Generators and iterators

The guest moved from Monty 1.7.0 to the 1.8.0 beta for generator functions, classes and `deque`. A beta can change, so the complete Python set and every stored suite were run again on it. Small rewrites cover what the beta lacks. Each one makes the run fail, and so defer, where it cannot reproduce Python.

- `zip`, `enumerate`, `reversed` and `re.finditer` return whole lists in the interpreter. A program that could notice, by reading one twice, leaving a loop early or changing what is read, gets lazy definitions that give each item once.
- A generator left behind while a `finally`, a `with` or a handler for its closing waits is never closed there. Such blocks are counted, and a program that ends inside one fails the run.
- A generator expression consumed whole by one call, such as `sum(f(k) for k in ks)`, is built as a list. The interpreter charges nested generators heavily against its recursion limit, and recursion through such a call stopped at a depth near 20.
- Generators have no `close`. The rewrite passes a sentinel through `send` and raises an exception at the paused `yield`, which runs the same `finally` blocks. Closing a generator that has not started, or one that swallows the request, fails the run.

A printed object that shows a memory address is never returned as an answer.

`functools.wraps` is missing. It copies a function's name, documentation and attributes onto its wrapper, so a program that reads none of them gets a decorator that returns the wrapper unchanged. A program that reads one keeps the import, which fails the run.

## Other differences from CPython

[These rewrites](src/alike.rs) and refusals also apply to every run, explicit `/python` commands included.

- A class with a special method that the interpreter passes over without a word, such as `__setattr__`, `__getattribute__`, `__del__` or `__iadd__`, is refused.
- A failed `assert` carries its message and nothing else.
- A format specification for a value that has none, as in `f'{None:5}'`, fails the run.
- Comparing containers that hold a NaN fails the run, because the result depends on which object it is.
- Printing a class whose name CPython shows with a module fails the run.
- Reading a caught `KeyError` whose key was not text fails the run, because only its text is kept. So do a few messages that follow another Python version.
- A program that could show the order of a set is refused, by the check described below.

## Answers that must match CPython

The host sets a third mode bit when it will give the result as the answer to a question. Explicit `/python` commands do not set it, and of these checks only the one on set order applies to them. A fourth bit leaves that check out, and the one on the messages of caught errors. The MCP server sets it, because it adds a note to every output that the exact run refused. With the bit set, [checks](src/strict.rs) run on the source first, and any of them can refuse the program.

- **Set order.** A set here keeps insertion order. CPython orders a set by hash, so `print({3, 1, 2})` differs. The check follows sets by variable name through assignments, containers, parameters and return values. It allows the uses that cannot show an order: set operators and methods, membership, comparison, `len`, `sum` of integers, `min`, `max` and `sorted` without a key, and comprehensions over a set that feed one of these and call nothing with an effect. A set may be the key of a dictionary as long as the program never shows, iterates or passes on the keys. Two names for one list or dictionary are followed together, so a set stored through either is seen through both. Any other use refuses the run, including iterating, printing, unpacking, `pop` and passing a set to code the check cannot follow. A program without sets is not affected.
- **Handled errors.** The interpreter reports a missing feature as an ordinary exception, and the wording of built-in messages follows a newer CPython. Every handler is given a first statement that looks at what it caught. An exception the program raised itself passes. One the interpreter raised passes only when the handler leaves it unnamed and it is a `KeyError`, `IndexError`, `ZeroDivisionError`, `ValueError`, `StopIteration`, `AssertionError` or `OverflowError`, the kinds that plain data produces. Anything else asks for a missing name, which ends the run. An `__exit__` that can return a true value is refused, because it handles errors out of the check's sight.

A program that looks up a special method by name, as in `hasattr(x, "__len__")`, is refused as well, because built-in values lack most of them here. So is output in which a container holds itself, which this interpreter writes one level deeper than CPython.

These checks only ever refuse. The first two were compared with CPython 3.13 on programs written for the purpose: of about 80 that use sets or handlers in varied ways, the guest answered 46, all as CPython does, and declined the rest.

Two changes let more programs finish and apply to every run. `raise ValueError(n)` with a number or other value becomes `raise ValueError(str(n))` where no handler names the exception, since the interpreter accepts only text there. Output that does not end in a line break is returned as it stands.

The current guest was compared with CPython 3.13 on about 240 further hand-written programs and on more than 5,000 generated ones that mix sets, dictionaries, aliases and handlers. It answered a little under half of the generated ones and declined the rest. The comparison found the containers that hold themselves and the special methods described above. With both refused, no answer differed.

## Prepared instances

A one-shot command builds one instance for each execution. The server calls `harness::warm()` at start-up and works differently.

- A helper thread translates the guest code by running a few constant sample programs, then keeps Python instances prepared: two on the reference machine, and from one to four by processors and memory elsewhere.
- Each new instance evaluates the constant `0` once. Its memory at that point is the starting image. After a question, an instance that returned normally and still has its original size gets the whole image written back. The stack pointer is the module's only mutable global, and a normal return leaves it unchanged. [A test](../src/vm.rs) fails if a rebuilt module gains another one.
- An instance that ran out of budget, trapped or grew its memory is dropped and replaced.
- The JavaScript and SQLite guests get a new instance for every execution. The helper thread builds the next one ahead of time.

Prepared instances and compiled patterns raise the idle memory of the server. On the development machine it used about 83 MB at rest and 107 MB after the mixed workload. The preceding build started at 6 MB and reached 68 MB on that workload. Version 0.4.0, with the larger interpreter and the patterns of seven more tool families, uses about 126 MB at rest.

## Rebuild

The checked-in module avoids requiring another compiler target on end-user computers. For the current binary we used the following commands from the repository root on Linux x86-64, with the standard crates.io registry and Rust 1.101.0.

~~~sh
rustup target add wasm32-wasip1
bash python-vm/build.sh
sha256sum src/python.wasm
cargo test --locked --manifest-path python-vm/Cargo.toml
cargo test --locked --test guest --test guest_strings --test output_contract
~~~

The current module's SHA-256 is `530b3607aea8776c872e1ed0d1312f0520d789890fe03209799551afe6496a31`. Rust 1.101.0 built it. It is 11.3 MB (11,267,624 bytes) and built for speed with `opt-level = 3`, link-time optimization and one codegen unit. Those last two made 110 test programs about 15% faster with identical output. The module before it, `7b1c0a83be5b38a8c3d952e0608988c9c3c94d65a17530e93e7d4e52e956c80e`, refused programs that use `del` beside a lazy `zip` or `enumerate`, or `.format(**values)` with a format specification. The module before the rewrites that apply to every run was `85eee2ebf95971b94413bc85b507ee4014183c886e9b230279248aa81e96d8e5`. The module before the link-time settings was `98de8a722f2abaab5ede82d5f6d63d251ce99c18d5d3b70bd399fdd558b93436`. The module before sets as dictionary keys was `3ea7fcd47918a7ba334bf33f948bd8bfcf65ae76f6eddfb6389967b52e3c395f`. The one before the checks for exact answers was `972cba90bfce4f5fabb731e645ce07bd118dd668b03cf4af31877f11153b1a8c`. The last module on Monty 1.7.0, `345bd6d8896c6c252b3395dc6cff98d3c1f70150dfa84033ffabd19aa8ad99f9`, was 3.4 MB smaller than the current one. Toolchain and build environment differences can affect the bytes. Review dependency changes in the guest's own Cargo.lock. The Wasmi host and the native app use a separate Cargo.lock.

The Monty license and the included CPython modules' license and notice are in this directory. Run `lash licenses` to read them from an installed standalone binary.
