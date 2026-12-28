# SwitchBlade 0.2.0 · 100 independent tasks

**21 correct with SwitchBlade, 17 with v0.1.1 and 19 with raw Qwen.** The 100 requests took 127.8 seconds with the release build. That is 11.7% less time than v0.1.1 and 13.3% less than raw Qwen on this run. Coding and reasoning each gained two answers over v0.1.1. General tasks tied.

The absolute score is low. The change against v0.1.1 consists of five wins and one regression. These are too few differences to establish a reliable general improvement. Two earlier blind runs tied their respective baselines. We preserved all three comparisons, including the ties.

## What changed

- **One direct answer.** SwitchBlade traced a Python slice on the CPU in 2.9 ms. It forwarded the other 99 requests to Qwen. Most natural questions exceeded the supported grammars.
- **Four additional gains over v0.1.1.** Qwen chose breadth-first search for unweighted paths, chose the correct deque method, rejected an invalid inference and counted people in a queue correctly. Raw Qwen already got the deque method and the queue count right.
- **One regression.** On code-c28, a stack question, both baselines returned 2. The concise route returned 1. Shorter instructions sometimes hurt even a simple trace.
- **Less generated text.** The previous proxy added 3,909 prompt characters across the set. The new proxy added 2,124. Completion tokens fell from 1,805 to 1,280. The number of replies cut off at the token cap dropped from 20 to 12. Median routing time increased from 20 to 297 microseconds. The new path finished sooner on 56 of 100 paired requests. Its coding subset still took 3.84 seconds longer than raw Qwen in total.

## Results

Each subset uses the same questions across all paths. The local and model subsets follow the new router's decision. Times are in seconds.

| Subset | Path | Passed | Median (s) | P95 (s) | Total (s) |
|---|---|---:|---:|---:|---:|
| All | Raw | 19/100 | 1.0083 | 3.5115 | 147.419 |
| All | Previous | 17/100 | 1.0812 | 3.3195 | 144.652 |
| All | SwitchBlade | 21/100 | 0.9561 | 2.8879 | 127.762 |
| Code | Raw | 7/40 | 0.8892 | 2.6169 | 47.126 |
| Code | Previous | 6/40 | 1.1008 | 3.2579 | 54.927 |
| Code | SwitchBlade | 8/40 | 1.0396 | 2.4022 | 50.965 |
| Reasoning | Raw | 5/40 | 1.6067 | 4.1163 | 76.537 |
| Reasoning | Previous | 4/40 | 1.1224 | 3.3358 | 68.136 |
| Reasoning | SwitchBlade | 6/40 | 0.8910 | 3.2708 | 55.497 |
| General | Raw | 7/20 | 1.0423 | 2.4627 | 23.756 |
| General | Previous | 7/20 | 0.7742 | 2.6568 | 21.588 |
| General | SwitchBlade | 7/20 | 0.9227 | 1.8184 | 21.301 |
| Handled locally | Raw | 0/1 | 0.9047 | 0.9047 | 0.905 |
| Handled locally | Previous | 0/1 | 1.2410 | 1.2410 | 1.241 |
| Handled locally | SwitchBlade | 1/1 | 0.0029 | 0.0029 | 0.003 |
| Sent to model | Raw | 19/99 | 1.0188 | 3.6734 | 146.514 |
| Sent to model | Previous | 17/99 | 1.0758 | 3.3358 | 143.411 |
| Sent to model | SwitchBlade | 20/99 | 0.9710 | 3.0441 | 127.759 |

Against Raw, SwitchBlade gained 3 answers and lost 1.

Against Previous, SwitchBlade gained 5 answers and lost 1.

| SwitchBlade route | Execution | Passed | Added characters | Median routing (µs) |
|---|---|---:|---:|---:|
| code | Model | 2/3 | 101 | 161 |
| concise | Model | 3/26 | 754 | 303.5 |
| pass | Model | 12/51 | 0 | 285 |
| reason | Model | 0/8 | 354 | 455 |
| recall | Model | 2/8 | 765 | 217.5 |
| reference | Model | 1/2 | 150 | 3027 |
| trace | Local | 1/1 | 0 | 1121 |
| trace | Model | 0/1 | 0 | 87 |

## Experimental design

[First run and diagnostic replay](FIRST.md) · [The seven original misses](REPLAY.md) · [Scored answers for this run](independent/run.jsonl)

Each set comprises 40 coding, 40 reasoning and 20 general short-answer questions. The [first 100](FIRST.md) and [next 100](SECOND.md) each tied their baselines on total passes. We inspected each completed run before the next round of development. The three sets come from different authors and represent different tasks. Their raw scores should only be compared within each set.

For the final round, three separate authors worked without access to either previous set, the implementation or the model replies. We verified that all 300 prompts were distinct and that none duplicated the original development or holdout prompts. The [final questions and answer keys](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/e93a3c1f40f25c4911a2e577ac5b6b3310ec3919) were committed before [the final routing changes](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/e991b7c5c7fe7c59d9372f0d27866e1eb55672b0). We made no changes to the engine or scoring based on this last set.

- **Raw** used Qwen2.5-Coder-0.5B-Instruct Q4_K_M on a shared Linux CPU. The local llama-cpp-python 0.3.38 server used three CPU threads for prompt and generation work and a 4,096-token context. It ran a single instance of the model for all paths.
- **Previous** routed requests to that server through the published SwitchBlade v0.1.1 Linux x64 binary. **SwitchBlade** used a release build of v0.2.0. Both proxies used default skills, local logging and no project. All paths received one warm-up, then one request per task at temperature zero with a 64-token output limit and streaming off.
- **Scheduling** used seed 47. For blocks of 12 tasks, each task visited all three paths. Orders cycled through all six permutations. Different tasks separated repeats of the same prompt to limit immediate prefix reuse. Background load and caching still affect timings. Median and nearest-rank p95 refer to complete requests made by the benchmark client. These are sequential latency measurements on one host.
- **Scoring** uses short text or regex full matches after trimming fences, case, repeated whitespace and a trailing period, or parsed JSON equality. We never executed the model's answers. Normalization can forgive case errors and a correct alternative expression can fail a strict checker. For example, code-c27 can reject alternative logarithm notation and code-c34 can reject Java's contentEquals. We retained all 100 tasks and the frozen scoring rules.
- **Attribution** joins metrics on the request ID. A direct answer used zero model calls. The model subset compares all three paths on exactly the prompts that the new harness forwarded. We removed request IDs from the published records. A successful HTTP response alone earned no credit.

These are custom short tasks, including small code traces and fixes. They cannot establish general software engineering ability, model training gains or performance on a particular laptop.

## Reproduce

Start one local chat model, plus v0.1.1 and v0.2.0 proxies pointing to the same server. Replace MODEL with its served ID. The following examples assume that the server is on port 11434. Use separate terminals for the two proxies.

~~~sh
lash-old serve --base http://127.0.0.1:11434/v1 --port 17982 --log baseline.jsonl
lash serve --base http://127.0.0.1:11434/v1 --port 17983 --log current.jsonl
python3 evals/compare.py --suite independent --model MODEL --previous http://127.0.0.1:17982/v1 --current http://127.0.0.1:17983/v1 --previous-log baseline.jsonl --current-log current.jsonl --output my-run.jsonl
~~~

For two paths omit --previous and --previous-log. Add --direct with a local /v1 URL if the upstream uses a different port. Use a new output filename per run. Benchmark JSONL and HTML files include the model's actual responses. The proxy's regular metrics never store those texts.

### Review results offline

Run from the repository root with Python 3.9 or later. No model, network or Python package installation is needed. The HTML viewer lets you filter gains, losses, affected routes and prompt text. For the earlier comparisons, use --suite original with evals/original-run.jsonl or --suite replication with evals/replication/run.jsonl.

~~~sh
python3 evals/compare.py --suite independent --replay evals/independent/run.jsonl
python3 evals/viewer.py evals/independent/run.jsonl --suite independent --output SwitchBlade.html
python3 -B -m unittest discover -s evals
~~~
