![SwitchBlade — Local AI Super Harness](assets/switchblade.gif)

# SwitchBlade

**Local AI Super Harness · Windows, macOS and Linux**

SwitchBlade is a free helper that sits between your chat app and an AI model running on your own computer. Small local models are fast and private, but they often get arithmetic, dates, logic puzzles and code output wrong. SwitchBlade catches the questions that have one computable answer and works them out itself, exactly, in a few milliseconds. Everything else goes to your model as usual, sometimes with one short hint added.

It can also [change a project with a small model](AGENT.md): the harness keeps the plan, the sandbox, the checks and the memory, and a change counts as done only when your tests say so.

### What it is used for

- **Getting right answers from a small model.** Arithmetic, percentages, dates and time zones, schedules, routes, logic puzzles, counting, probability and totals over small tables are computed, not guessed.
- **Knowing what code really does.** Short Python, JavaScript and SQLite snippets run in a locked sandbox, and you get the actual output.
- **Making a modest computer useful for AI.** A computed answer needs no model call, no GPU and no internet. The [speed adapter](#speed-adapter) fits the sandbox to your machine.
- **Asking about your own code or notes.** It can search a folder in memory and hand the model the lines that matter.
- **Letting a small model edit code safely.** `lash work` works in a copy, runs your tests after every change and shows a diff. Your files change only when you apply it.
- **Keeping it private.** It listens only on your own computer and talks only to a model on your own computer.

### How it works

1. Point your chat app at SwitchBlade instead of at the model.
2. For each question, the exact tools try first. A tool is built to answer only when it understands the whole question, and to step aside otherwise.
3. If no tool answers, your model gets the question once, unchanged or with a short hint.

### What it is not

It does not make the model itself smarter, and it does not recognize every way of asking. On 100 [newly worded questions kept locked until the final run](evals/fifth/README.md) its tools got 23 right and 1 wrong. The model handled the rest as it would alone.

SwitchBlade comes as a command-line tool (`lash`), a streaming chat proxy for Ollama, LM Studio, llama.cpp and other OpenAI-compatible servers, and a Rust library. A chat request makes **zero or one** model calls. `lash work` makes as many as its limits allow. No planner model, vector database, paid API or GPU is required.

[Work on a project](AGENT.md) · [AI contributor requirements](llms.txt) · [Capabilities, frameworks and tools (.txt)](CAPABILITIES.txt) · [Install and update](INSTALL.md) · [100-task evaluation](evals/RESULTS.md) · [Seven failures explained](evals/REPLAY.md) · [Consilium](https://github.com/Ag3nt47/consilium-ai) · [MIT license](LICENSE)

## Measured on a half-billion-parameter model

On [100 independent short tasks](evals/RESULTS.md), Qwen2.5-Coder-0.5B passed 21 with SwitchBlade 0.2.0, 17 with v0.1.1 and 19 on its own. Total time fell from 144.7 seconds with v0.1.1 to 127.8 seconds. Only one question used a local shortcut. Two earlier comparisons tied on accuracy. Expect results to vary by model and workload.

### 0.6.5 · current results

**Update from 0.6.0, 0.6.1 or 0.6.2 if you use `lash work` on Linux.** A check that ran past its time limit could stop every process you own. [What happened](evals/UPDATES.md#time-limit-repair).

[SwitchBlade 0.6.5](evals/UPDATES.md#current-candidate) was measured against 0.5.0 on the same shared Linux CPU and local Qwen2.5-Coder-0.5B server. The first five rows are **development workloads**: the tools were built or widened with those questions in view.

| Workload | 0.5.0 | 0.6.5 | Total time |
|---|---:|---:|---:|
| [Third wording of the harder tasks](evals/restated/README.md) | 7/100 | 100/100 | 194.224 s → 0.744 s (−99.6%) |
| [Rewrites of the harder tasks](evals/rewrites/README.md) | 100/100 | 100/100 | 0.377 s → 0.540 s (+43.3%) |
| [Harder coding, reasoning and general tasks](evals/crucible/README.md) | 100/100 | 100/100 | 0.509 s → 0.657 s (+29.1%) |
| [Coding, reasoning and general tasks](evals/gauntlet/README.md) | 100/100 | 100/100 | 0.213 s → 0.259 s (+21.6%) |
| [Paired Python sample](evals/crux/README.md) | 100/100 | 100/100 | 0.165 s → 0.186 s (+12.4%) |
| [A fourth wording, at first sight](evals/fourth/README.md) | 2/100 | 18/100 | 203.638 s → 179.299 s (−12.0%) |

On the first five workloads every reply came from a local tool, with none wrong and no model call. The [full Python retest](evals/crux/whole-full.jsonl) passed 800/800 in 1.372 seconds.

**The last row is the one to read before trusting the others.** It was measured with 0.6.0 and not again since. A new group of authors wrote each question a fourth time, and nobody working on the tools saw their text. The tools answered 17 of those 100, all correctly, where 0.5.0 answered 1. That is real progress on new wording, and it still leaves 83 of 100 to the model. That [fourth wording](evals/fourth/README.md) is the open level.

**Reading got slower on questions 0.5.0 already knew**, by one to two milliseconds each. The tools now account for every sentence before they answer. We put 6,743 altered questions to this round's tools, each with one added sentence that changes the task. The tools declined all but ten. In those ten the sentence had landed inside a letter template, so copying it was right.

The [readiness check](evals/UPDATES.md#release-readiness) requires all 1,200 distinct answers on the completed workloads to pass, and at least 50% less time on the level being completed. See [llms.txt](llms.txt) for the update rules and [earlier rounds](evals/UPDATES.md#rewritten-level-engine) for the history.

## Three models, with and without the harness

Each model answered the same questions twice: once on its own, and once with SwitchBlade in front of it. Both runs use the same request (temperature 0, at most 64 new tokens) and the same grader. Change is the gain in correct answers as a percentage of the model's own score.

<!-- models:start -->
| Model | Test | Alone | With SwitchBlade | Change | Seconds alone | Seconds with |
|---|---|---:|---:|---:|---:|---:|
| Qwen2.5-Coder 0.5B | Harder tasks | 2/100 | 100/100 | +4,900% | 217.1 | 0.6 |
| Qwen2.5-Coder 0.5B | Mixed tasks | 2/100 | 100/100 | +4,900% | 175.1 | 0.2 |
| Qwen2.5-Coder 0.5B | Python functions | 0/100 | 100/100 | from 0 | 296.7 | 0.1 |
| Qwen2.5-Coder 0.5B | Rewritten harder tasks | 1/100 | 100/100 | +9,900% | 229.5 | 0.5 |
| Qwen2.5-Coder 0.5B | Restated harder tasks | 0/100 | 100/100 | from 0 | 273.2 | 0.6 |
| **Qwen2.5-Coder 0.5B** | **All 500** | **5/500** | **500/500** | **+9,900%** | **1,191.6** | **2.0** |
| Phi-3 mini 3.8B | Harder tasks | 0/100 | 100/100 | from 0 | 1,432.3 | 0.7 |
| Phi-3 mini 3.8B | Mixed tasks | 6/100 | 100/100 | +1,567% | 1,013.8 | 0.2 |
| Phi-3 mini 3.8B | Python functions | 5/100 | 100/100 | +1,900% | 885.5 | 0.2 |
| Phi-3 mini 3.8B | Rewritten harder tasks | 0/100 | 100/100 | from 0 | 1,149.6 | 0.5 |
| Phi-3 mini 3.8B | Restated harder tasks | 0/100 | 100/100 | from 0 | 1,301.4 | 0.6 |
| **Phi-3 mini 3.8B** | **All 500** | **11/500** | **500/500** | **+4,445%** | **5,782.6** | **2.2** |
| Llama 3.2 3B | Harder tasks | 2/100 | 100/100 | +4,900% | 759.5 | 0.6 |
| Llama 3.2 3B | Mixed tasks | 7/100 | 100/100 | +1,329% | 605.7 | 0.2 |
| Llama 3.2 3B | Python functions | 4/100 | 100/100 | +2,400% | 268.0 | 0.1 |
| Llama 3.2 3B | Rewritten harder tasks | 2/100 | 100/100 | +4,900% | 807.5 | 0.5 |
| Llama 3.2 3B | Restated harder tasks | 1/100 | 100/100 | +9,900% | 923.5 | 0.6 |
| **Llama 3.2 3B** | **All 500** | **16/500** | **500/500** | **+3,025%** | **3,364.3** | **2.0** |
<!-- models:end -->

How to read it:

- **The harness answers; it does not make the model smarter.** On these five tests every answer came from a local tool, so the score with SwitchBlade is the same whichever model sits behind it, and the model is never called.
- **All five tests are ones the tools were built on**, so 500/500 is a development result. The fair test is a [fourth wording](evals/fourth/README.md) that nobody working on the tools had seen. There the tools answered 17 of 100, all correctly, and the 0.5B model behind them got 1 of the other 83. On a [fifth wording](evals/fifth/README.md) they got 23 right and 1 wrong.
- **The limit of 64 tokens is hard on wordy models.** A reply that explains before answering is cut off and marked wrong. Between 188 and 320 of each model's 500 replies alone were cut off. A model can score far better in ordinary chat than in the "alone" column.
- **Times are sums over a test** on a shared four-core CPU with three model threads. Runs alone and with the harness were not interleaved.

Method, model files and saved replies are in [evals/models](evals/models/README.md). Rebuild the table with `python3 -B evals/models.py chart`.

## Work on a project

~~~sh
lash work --model qwen2.5-coder:7b --check "python3 -m pytest -q" "Fix the rounding in the invoice total"
lash show      # every prompt, reply, change and check of the run
lash apply     # bring the change into your files, or: lash undo
~~~

`lash work` is an agent loop built for models of about 3B to 14B. It does not trust the model with anything code can do:

| Layer | What the harness does |
|---|---|
| Replies | Holds them to a schema, repairs near misses, and switches to plain code blocks for models that break JSON |
| Context | Asks the server for its real window, trims logs to the failing lines, and offers at most five tools at a time |
| Control | Keeps the plan on disk, notices loops, limits retries, and can hand one step to a bigger model |
| Proof | Runs your checks after every change. The model cannot edit tests or declare itself finished |
| Safety | Works in a copy, inside a sandbox without network. Secrets stay out, and risky changes wait for you |
| Extra thinking | Compares several replies with the checks, judges plans in a separate pass, and reviews diffs with fresh eyes |
| Memory | Keeps rules, lessons and proven fixes, and writes training pairs |
| Fitting | Measures a new model with eleven short questions and sets the loop to match |
| Clients | Can be followed, paused, steered and stopped from other programs |

[AGENT.md](AGENT.md) lists every capability with the code behind it, and what is missing. <!-- agent:result -->

## Speed adapter

SwitchBlade fits its sandbox to the computer it starts on. There is nothing to configure.

- **Time allowance.** At start-up the server times a fixed Python loop in the sandbox and scales the time a program may take: 300 ms on the reference machine, down to 150 ms on a faster one and up to 2.4 s on a slower one. The same programs then fit everywhere, and a fast machine gives up on a hopeless program sooner.
- **Prepared interpreters.** The number kept ready follows the processor count and the free memory: one to four Python instances, two to eight for JavaScript and SQLite. Below about 192 MiB of free memory the server prepares none and loads an interpreter on first use.
- **See what it chose.** `lash pace` prints the processors and memory it found, the loop time it measured and the settings that follow.
- **Turn it off.** Set `LASH_PACE=off` for the fixed settings: two Python instances, four others and 300 ms.

~~~sh
lash pace
~~~

~~~json
{"adaptive":true,"processors":4,"memory_mib":7440,"prepare":true,"python_instances":2,"other_instances":4,"loop_us":9515,"reference_us":8000,"allowance_ms":356}
~~~

The adapter changes how much work the sandbox is given, never what an answer is. It does not tune the model server; set threads and context there.

## Start here

If your copy of Consilium has **SwitchBlade** in the Council, the shared routing engine is already installed. From Consilium 0.5.13 it also updates itself, apart from the desktop app. For another client, use the [standalone installer](INSTALL.md) for Windows x64, Intel or Apple Silicon Mac, or x64/ARM64 Linux. Use the Intel build for pre-Apple Silicon Macs.

A console copy keeps itself current: `lash update` finds and installs the newest release, `lash update --check` only looks, and `lash update --auto` does it once a day.

Another app can keep a newer engine beside its own through [`lash engine`](INSTALL.md#use-the-engine-from-another-app), which answers one JSON line per question.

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
| Solve for x: 3x + 7 = x - 4 | -5.5 |
| Median of [8, 4, 2, 10] | 6 |
| Python: print(sum(range(5))) Output only. | 10 |
| JS: console.log(17 % 5) Number only. | 2 |
| What time is 35 minutes before 00:15? | 23:40 |
| Sort numbers in ascending order: 13, 7, 111, -2 | -2, 7, 13, 111 |

The calculator uses checked rational arithmetic with parentheses, percentages, duration, length and mass conversions. The ordering solver flags cycles and multiple valid orderings. Put up to four markers like `[[calc: 24 * 7]]` in a larger question. SwitchBlade provides numbered results to the model in one request. It skips a marker it cannot solve. Invalid or ambiguous arithmetic falls through. JSON validation uses serde_json's parsing limits. Use `lash inspect "your question"` to see the exact decision and added context without a model call.

## Local tools in 0.4

**Solve whole word problems.** Seven tool families read every sentence of a longer problem and compute the answer: integer systems, percentages, mixtures and ratios; rates, clocks, time zones, dates and timetables; logic grids, seating, races and league tables; routes, networks, schedules, packing and jugs; counting, remainders and probability; and rule-based totals and clean-up over small inline tables. A tool answers only when it can account for every sentence and the reply form. Puzzle tools search every arrangement and answer only when all solutions agree. See [what each family accepts](CAPABILITIES.txt).

| Question | Local result |
|---|---|
| Four runners - Ada, Ben, Cy and Dee - finished a race with no ties. Ada finished ahead of Ben. Cy finished immediately behind Ben. Dee won. Who finished third? Reply with the name only. | Ben |
| How many whole numbers from 1 to 200 are divisible by 3 or 5 but not by both? Reply with digits only. | 80 |
| Two fair dice are rolled. What is the probability that the sum is at least 10? Give a reduced fraction only. | 1/6 |
| What is the remainder when 7^100 is divided by 13? Reply with digits only. | 9 |
| A tank holds 40 litres of a solution that is 25% acid. 10 litres are drawn off and replaced with water. What percentage of the contents is acid now? Reply with the number only. | 18.75 |

Wording matters. Unusual wording usually sends a question to the model, and in rare cases a tool misreads it: a targeted search found [329 such questions](evals/traps/README.md) in version 0.6.2. Check answers that matter. Use `lash inspect "your question"` to see which path a question takes.

**Run more Python and SQL.** The Python guest now runs generator functions and lazy `zip` and `enumerate`. A SQLite script may create and fill tables before its final query. A question that asks which replacement is correct is settled by the examples it states, when exactly one option meets them.


**Trace more Python.** The fast Rust expression parser still handles simple traces. Harder output and return-value questions can now use [an isolated Python interpreter](python-vm/README.md). The server prepares the WebAssembly module at start-up. Every question starts from the same guest memory and sees nothing from earlier ones. The guest has no host filesystem, network, environment or shell access. It can run one snippet at a time, with 24 MiB of guest memory and a fixed work budget. The interpreter supports a subset of Python.

Paste this prompt into a connected client. The answer is `{2: 4, 3: 9}`.

~~~text
Python: What does squares([2, 3]) return? Return only the Python literal.
def squares(xs):
    return {x: x*x for x in xs}
~~~

For local-only evaluation, send a plain text string. Put `/python` on its own first line for printed output, or `/python literal` for the last expression. The proxy returns HTTP 422 on a failed explicit command. An ordinary unsupported question, an inline command or a non-text message can reach the upstream model.

**Check short programs.** The [JavaScript and SQLite guests](code-vm/) handle selected output questions with fresh state and the same resource limits. For example, the prompt below returns `[4,6]`. JavaScript has no browser or Node environment. SQLite can read inline data and return one column. Selected repair questions use small generated examples to check the supplied options. Passing those examples is no guarantee of correctness.

~~~text
What does the last JavaScript expression evaluate to? Just a JSON array.
[2,4,6].filter(z=>z>3)
~~~

**Work through constraints.** The tools recognize selected English forms for finite assignments, logic, clock drift, time zones, work rates, pricing, calendar arithmetic and record operations. They bind the inputs and compute a result. Unsupported forms can still go to the model.

**Query data.** Paste CSV headers and rows or a JSON array of flat objects below a question. The following prompt groups two payments to Red, ignores a pending payment and returns the team totals in descending order.

~~~text
/table where status=paid | group by team sum amount | sort sum desc | json
team,status,amount
Red,paid,7.50
Blue,paid,8
Red,paid,2
Blue,pending,4
~~~

**Solve paths and schedules.** Try `/distance A D A-B:7,B-D:2,A-D:11` for a shortest distance of 9, or `/critical A:2,B:5,C:3; A<C,B<C` for the critical path B → C. Additional word-problem tools handle crew sizes, parallel jobs, multi-leg trips and probability questions with explicit replacement rules.

## Other built-in skills

**Code tracing.** Ask for the output of short Python or JavaScript snippets. A bounded parser can follow integer arithmetic, comparisons, selected conditionals and simple function calls. Python support also includes simple loops, list comprehensions, sets, range, slices and some string operations. JavaScript support includes small array transformations. Unsupported syntax, ambiguous requests and operations that exceed the work budget go to the model. A separate tool can return a corrected expression for a one-parameter Python function when the requested operation is explicit. The native tracer covers a subset of each language. The separate Python guest described above can handle some additional traces.

**Programming references.** The router can supply one short fact about a matching programming concept, such as iterator consumption, JavaScript comparison rules, SQL null handling or graph traversal. For some explicit short-answer requests, it puts a reminder at the end of the user turn in the standalone proxy. A reference still needs a model call. The model may ignore it.

**Reasoning.** Local tools can solve some linear equations and inequalities, compute means and medians with fractions, check schedules and overlaps, compare ranks, calculate time shifts, and handle prices, ratios, whole-item sharing and capacity problems. The inference engine checks short chains of categorical claims and comparisons. A question about what must follow is distinct from one about what could be true. The tools can also trace a small stack or queue, count combinations, and check an SQL aggregate over explicit integer values. They require a recognized question and answer format. For example, `A van carries 6 crates per trip. How many trips to move 25 crates?` gives 5. A question that also asks for a justification usually needs the model.

**Everyday tasks.** Try alphabetizing comma-separated words, ranking labeled scores, removing duplicates, looking up a cell in a table, converting a simple quoted record into JSON or identifying who performs a specific action in a few short notes. Ambiguity, unfamiliar wording and extra instructions can send a task to the model. Use `lash inspect` to see which path was selected.

## Coding, reasoning and everyday work

- **Diagnose.** Paste a traceback or compiler error. The router can identify a line and column, select a debugging strategy and focus on a regression case. Code review, implementation, tests and SQL each have their own short guidance.
- **Retrieve.** Run `lash ask --project . --model MODEL "Where is parseConfig defined?"`. The read-only index ranks declarations, identifier fragments and passages in source files or notes. Serving keeps one snapshot in RAM. Restart after changes. The default excerpt budget is 720 characters. Adjust it with --context-chars.
- **Edit safely.** Run `lash patch --model MODEL src/math.py "Handle empty lists"`. SwitchBlade sends that file to the local model, validates up to eight exact search/replace edits and prints the proposed file. Missing, ambiguous, overlapping and unchanged edits fail. Add --retry to allow one correction. Review the candidate and run your tests. Placement checks cannot prove program behavior. Use files under 64 KiB that fit your model's context. Never redirect output onto your input file.
- **Reason and write.** Built-in skills cover constraints, comparisons, planning, summarizing and rewriting. Unrecognized chat normally passes through unchanged. To replace a skill, pass --skills with a trusted JSON file such as `{"review":"Check cancellation and cleanup first. Cite the affected lines."}`. Model routes include code, trace, repair, concise, reference, recall, debug, review, test, sql, reason, compare, plan, summary, write and pass. Custom guidance only applies when the request goes to a model. Each override is limited to 320 characters.
- **Save time on older CPUs.** Start with --lean for exact shortcuts and otherwise unchanged chat. Enable normal routing for harder tasks. For repeated project queries, use serve so indexing happens once. Keep the model loaded at the upstream server. Extra context can increase prompt processing time.

## Privacy and diagnostics

The proxy binds to IPv4 loopback, rejects browser Origin headers and accepts only loopback HTTP upstreams. Redirects and environment proxies are disabled. Use LASH_UPSTREAM_KEY if your model server requires authentication. Client credentials are never forwarded. Choose a truly local upstream model to stay offline.

For --project or --skills in server mode, set **LASH_TOKEN** to a private random token and use that token as your client's bearer key. Every authorized client can ask about the indexed files. Choose a trusted, non-sensitive directory. Hidden files, links, some sensitive files and build output are skipped on a best-effort basis. Git ignore rules are not interpreted. The index scans at most 20,000 entries, 4,096 files and 16 MiB of text, up to 256 KiB per file. Treat retrieved text as untrusted. The proxy never runs a model's text as a command on your computer. A program that a model writes or changes runs only in the WebAssembly sandbox, and only when you switch on a lane that does so (see [Assisted answers](#assisted-answers)).

**lash stats** shows timings, recent failures and, for each route, how many answers were direct, checked, computed or unsolved. Match the x-lash-id response header to a row in ~/.lash/metrics.jsonl (under USERPROFILE on Windows). Each row includes routing microseconds, first response body byte and total milliseconds, added characters, optional diagnostic line and column, HTTP status and stage. A first byte may be stream metadata. These are server timings, excluding client connections and JSON extraction. Two rotating 1 MiB files hold no prompts, answers, model names or filenames. Use --no-log to opt out or --log to choose a dedicated path. Consilium has its own local work log and privacy settings.

### Assisted answers

When no tool answers, the one model call can be put to better use. A *lane* may rewrite the question before it goes out and read the reply when it comes back. It never makes a second call. `--assist LIST` chooses the lanes:

- `form` reminds the model of the reply form you asked for and takes the answer out of its wrapping. It is the default. A streamed reply gets only the reminder and arrives as the model writes it.
- `own` shows the model what the program in your question gives in the sandbox. The model accepts that or names a change. It is off by default, and a streaming client gets its answer in one piece.
- `all` or `off`, alone, switches every lane on or off.

Lanes leave a request alone when it has history, a system message, tools, a response format, `stop` or `stream_options`, and under `--lean`, `--project` or a custom skill for its route.

The response header `x-lash-answer` says who answered: `tool` for an exact tool, `model` for the model, `computed` when the sandbox worked out a value from what the model wrote, `checked` when a solver also proved it the only one its rules allow (no lane does this yet), and `unsolved` when nothing usable came back. **Computed is not verified.** The model may have asked for the wrong thing. A computed or checked reply carries the model's own text under `lash.work`, and `lash ask` prints a warning on stderr.

A lane never lowers your `max_tokens`. It may raise it only if you start with `--work-tokens N`, and then to at most N. `--strict-limit` rules that out.

### Record answer quality

A successful HTTP request can still produce the wrong answer. Run `lash ask --show-id "What is 14 * 6?"` to print the request ID on stderr, or use the proxy response header. Replace REQUEST_ID below with that ID.

~~~sh
lash rate REQUEST_ID correct
lash stats
~~~

Choose `correct`, `wrong`, `format` or `incomplete`. A rating records only the ID and label in the rotating log. The latest rating counts while the corresponding request is retained. Use the same --log path for all commands. Ratings help locate problem routes. They do not train a model or change its responses.

## Measure it yourself

~~~sh
lash bench
python3 benchmark.py --model MODEL --direct http://127.0.0.1:11434/v1 --harness http://127.0.0.1:17982/v1 --output my-run.md
~~~

For the larger comparison, see [the frozen 100-task suite, results and replay instructions](evals/RESULTS.md). Its opt-in evaluation output contains the actual benchmark answers. Keep your own result file private if your model may include personal context.

The first command isolates warm routing. The second compares the running proxy and upstream on the same 12 tasks with separate results for shortcuts and generated answers. See [the development run](BENCHMARK.md) and [12 fresh tasks](HOLDOUT.md). A small test is useful for spotting regressions. It cannot establish frontier parity, universal speedups or changes to model weights.

Direct answers are conservative. History, system messages and stop sequences can require inference. An exact answer is returned whole even when it is longer than the request's `max_tokens`; start with `--strict-limit` to send those requests to the model. Tool requests, structured response formats and non-text final messages pass through, and no lane touches them. Use the native model server for other APIs. To contribute, run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`.

## Artwork

[Vector icon](assets/switchblade.svg) · [1024 px PNG](assets/switchblade.png) · [Windows icon](assets/switchblade.ico) · [Title animation](assets/switchblade.gif)
