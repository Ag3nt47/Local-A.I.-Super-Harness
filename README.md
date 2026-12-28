![SwitchBlade — Local AI Super Harness](assets/switchblade.gif)

# SwitchBlade

**Local AI Super Harness · Windows, macOS and Linux**

SwitchBlade is a free Rust library, command-line tool (`lash`) and streaming chat proxy for local models. It handles exact work on the CPU, chooses one compact skill for open-ended tasks and can search your code or notes in memory. A standard chat request makes **zero or one** upstream calls. No planner model, vector database, paid API or GPU is required.

[Install and update](INSTALL.md) · [Measured results](BENCHMARK.md) · [Consilium](https://github.com/Ag3nt47/consilium-ai) · [MIT license](LICENSE)

## Start here

If your copy of Consilium has **SwitchBlade** in the Council, the shared routing engine is already installed. It updates with the desktop app. For another client, use the [standalone installer](INSTALL.md) for Windows x64, Intel or Apple Silicon Mac, or x64/ARM64 Linux. Use the Intel build for pre-Apple Silicon Macs.

With Rust 1.95+ and the usual native build tools, you can also run this directly from a checkout.

~~~sh
cargo run --release --locked -- ask "What is 17.5% of 360?"
cargo run --release --locked -- inspect "Debug src/cache.rs:43:11"
~~~

After installing, point SwitchBlade at the local server already running your model. Replace the example model ID with one from your server. SwitchBlade doesn't download weights.

~~~sh
lash ask --model qwen2.5-coder:1.5b "Explain Python list slicing"
lash serve --base http://127.0.0.1:11434/v1
~~~

In your desktop or SDK client, set the **base URL** to **http://127.0.0.1:17982/v1** and keep the original model ID. Use an arbitrary placeholder key if the client requires one and LASH_TOKEN is unset. The proxy supports GET /v1/models and POST /v1/chat/completions, including server-sent events. It does not implement the Responses API or Ollama's native /api route.

| Model runtime | Example upstream for --base |
|---|---|
| Ollama (default) | http://127.0.0.1:11434/v1 |
| LM Studio | http://127.0.0.1:1234/v1 |
| llama.cpp server | http://127.0.0.1:8080/v1 |
| MLX, vLLM or another OpenAI-compatible chat server | http://127.0.0.1:8000/v1 or the port you chose |

Use LASH_BASE and LASH_MODEL to set defaults. Native model tool calling is optional. The Rust API accepts any text model through your own application. Call `lash::harness::plan(task)`, use `answer` when present, otherwise supply `hint` alongside the task.

## Try it without a model

| Input to lash ask | Local result |
|---|---|
| What is (81 + 9) / 3? | 30 |
| Convert 2.5 km to m | 2500 m |
| Days between 2024-02-28 and 2024-03-01 | 2 days |
| /order Test<Ship,Build<Test | Only order → Build → Test → Ship |
| /json {bad} | Invalid JSON at line 1, column 2. |

The calculator uses checked rational arithmetic with parentheses, percentages, duration, length and mass conversions. The ordering solver flags cycles and multiple valid orderings. Use `[[calc: 24 * 7]]` in a larger question to supply a checked value to the model. Invalid or ambiguous arithmetic falls through. JSON validation uses serde_json's parsing limits. Use `lash inspect "your question"` to see the exact decision and added context without a model call.

## Coding, reasoning and everyday work

- **Diagnose.** Paste a traceback or compiler error. The router can identify a line and column, select a debugging strategy and focus on a regression case. Code review, implementation, tests and SQL each have their own short guidance.
- **Retrieve.** Run `lash ask --project . --model MODEL "Where is parseConfig defined?"`. The read-only index ranks declarations, identifier fragments and passages in source files or notes. Serving keeps one snapshot in RAM. Restart after changes. The default excerpt budget is 720 characters. Adjust it with --context-chars.
- **Edit safely.** Run `lash patch --model MODEL src/math.py "Handle empty lists"`. SwitchBlade sends that file to the local model, validates up to eight exact search/replace edits and prints the proposed file. Missing, ambiguous, overlapping and unchanged edits fail. Add --retry to allow one correction. Review the candidate and run your tests. Placement checks cannot prove program behavior. Use files under 64 KiB that fit your model's context. Never redirect output onto your input file.
- **Reason and write.** Built-in skills cover constraints, comparisons, planning, summarizing and rewriting. Unrecognized chat normally passes through unchanged. To replace a skill, pass --skills with a trusted JSON file such as `{"review":"Check cancellation and cleanup first. Cite the affected lines."}`. Routes are code, debug, review, test, sql, reason, compare, plan, summary, write and pass. Each override is limited to 320 characters.
- **Save time on older CPUs.** Start with --lean for exact shortcuts and otherwise unchanged chat. Enable normal routing for harder tasks. For repeated project queries, use serve so indexing happens once. Keep the model loaded at the upstream server. Extra context can increase prompt processing time.

## Privacy and diagnostics

The proxy binds to IPv4 loopback, rejects browser Origin headers and accepts only loopback HTTP upstreams. Redirects and environment proxies are disabled. Use LASH_UPSTREAM_KEY if your model server requires authentication. Client credentials are never forwarded. Choose a truly local upstream model to stay offline.

For --project or --skills in server mode, set **LASH_TOKEN** to a private random token and use that token as your client's bearer key. Every authorized client can ask about the indexed files. Choose a trusted, non-sensitive directory. Hidden files, links, some sensitive files and build output are skipped on a best-effort basis. Git ignore rules are not interpreted. The index scans at most 20,000 entries, 4,096 files and 16 MiB of text, up to 256 KiB per file. Treat retrieved text as untrusted. The standalone harness runs no model-generated commands.

**lash stats** shows timings by route and recent failures. Match the x-lash-id response header to a row in ~/.lash/metrics.jsonl (under USERPROFILE on Windows). Each row includes routing microseconds, first response body byte and total milliseconds, added characters, optional diagnostic line and column, HTTP status and stage. A first byte may be stream metadata. These are server timings, excluding client connections and JSON extraction. Two rotating 1 MiB files hold no prompts, answers, model names or filenames. Use --no-log to opt out or --log to choose a dedicated path. Consilium has its own local work log and privacy settings.

## Measure it yourself

~~~sh
lash bench
python3 benchmark.py --model MODEL --direct http://127.0.0.1:11434/v1 --harness http://127.0.0.1:17982/v1 --output my-run.md
~~~

The first command isolates warm routing. The second compares the running proxy and upstream on the same 12 tasks with separate results for shortcuts and generated answers. See [the development run](BENCHMARK.md) and [12 fresh tasks](HOLDOUT.md). A small test is useful for spotting regressions. It cannot establish frontier parity, universal speedups or changes to model weights.

Direct answers are conservative. History, system messages, stop sequences and restrictive output options can require inference. Tool requests, structured response formats and non-text final messages pass through. Use the native model server for other APIs. To contribute, run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`.

## Artwork

[Vector icon](assets/switchblade.svg) · [1024 px PNG](assets/switchblade.png) · [Windows icon](assets/switchblade.ico) · [Title animation](assets/switchblade.gif)
