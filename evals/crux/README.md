# Python output prediction on CRUXEval

The [CRUXEval authors](https://github.com/facebookresearch/cruxeval) supply 800 Python functions, arguments and reference outputs. We use their data with a custom chat prompt and a Python literal checker. This is **not an official leaderboard result**. It measures how often a complete system can predict a Python return value. It says little about developing a patch, maintaining a repository or reasoning in other domains.

## Current development retest

The [widened build](../crucible/README.md) repeated the [paired 100](widened.jsonl) with identical replies and the [complete run](widened-full.jsonl) at 800/800 in 0.989 s. The figures below are from the round that met the time goal.

The revised and prepared 0.3.0 builds answered the [paired 100](prepared.jsonl) locally with identical replies. Total time fell from 0.292 s to 0.111 s (−62.2%), which meets the 50% reduction target. The median fell from 2.1 ms to 1.0 ms and p95 from 3.7 ms to 1.5 ms.

The [complete run](prepared-full.jsonl) scored **800/800** locally in 0.835 s, with a median of 0.97 ms. The [revised build](prepared-baseline-full.jsonl) took 1.815 s for the same 800 replies on the same machine. Two further alternated runs of the prepared build took 0.804 s and 0.970 s, so the reduction ranged from 46% to 56%. The same 100 paired questions appear within those 800. All are development questions. Every execution starts from the same guest memory and cannot see an earlier one. The server [restores that memory](../../python-vm/README.md#prepared-instances) after each question.

~~~sh
python3 -B evals/compare.py --suite crux --replay evals/crux/prepared.jsonl
python3 -B evals/crux_check.py --replay evals/crux/prepared-full.jsonl
python3 -B evals/crux_check.py --replay evals/crux/prepared-baseline-full.jsonl
~~~

## Preceding retest

Both earlier 0.3.0 builds answered the [paired 100](revised.jsonl) locally and correctly. Total time increased from 0.299 s to 0.340 s (+14.0% using unrounded timings), missing the 50% reduction target. Both already avoided all generation on this sample. This single measurement does not isolate the cause of the difference.

The [complete run](revised-full.jsonl) scored **800/800** locally in 2.317 s, with a median of 2.48 ms. The same 100 paired questions appear within those 800. All are development questions. Running the paired and full tests in sequence can reuse compiled modules. Each execution gets fresh guest memory.

~~~sh
python3 -B evals/compare.py --suite crux --replay evals/crux/revised.jsonl
python3 -B evals/crux_check.py --replay evals/crux/revised-full.jsonl
~~~

## First 100 · initial paired run

We [fixed the sample and method](../gauntlet/README.md) before measuring. We compared raw Qwen, SwitchBlade 0.2.0 and the [first isolated interpreter candidate](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/679f7830418c70bd62a34ba35ca32d940dfdc935). The local interpreter answered 97 of 100 questions and all 97 matched. The three questions forwarded to the model all missed.

These numbers come from the recorded summary of the first run. The original per-request file was lost when the workspace restarted. A new run uses its own record and may produce different results.

| Path | Correct | Median | P95 | Total |
|---|---:|---:|---:|---:|
| Raw Qwen | 0/100 | 2.8625 s | 3.8619 s | 287.756 s |
| SwitchBlade 0.2.0 | 1/100 | 2.8786 s | 3.7694 s | 283.144 s |
| First interpreter candidate | 97/100 | 0.0047 s | 0.0235 s | 10.645 s |

The interpreter spent 0.716 seconds on 97 local requests, including first-use initialization. The three model requests took 9.930 seconds. The 26.6× speedup over the prior version on this particular sample came from avoiding inference. It does not measure a change in the model's generation speed.

The literal-only format is demanding for this model. Raw Qwen exhausted the 64-token limit on 86 questions and the previous harness hit it on 80. An explanation around a correct value fails this checker. All paths got the same question, output request and token budget.

## What went wrong

- One function had an accented character in an argument and used an unbound string method. The original question parser only allowed ASCII. The guest also had trouble with this calling convention.
- A dictionary function used item deletion, which the guest did not support.
- A function relied on a list defined above it. The router expected the definition on the first line.

Once we diagnosed the misses, the sample became a development set. The full evaluator reports subsequent results on those examples separately from the other 700.

## Method and reproduction

The original server used Qwen2.5-Coder-0.5B-Instruct Q4_K_M with llama-cpp-python 0.3.38 on a shared Linux CPU, three threads, 4,096 tokens of context, temperature zero and a 64-token generation limit. All paths shared one model. The [paired schedule](../RESULTS.md) interleaves the three paths in blocks of twelve and sends one warm-up per path. It runs sequentially without streaming. Timings include the proxy and HTTP round trip. Background activity, caching and the generation cutoff affect results.

We include a copy of [data/cruxeval.jsonl](https://github.com/facebookresearch/cruxeval/blob/main/data/cruxeval.jsonl) under [Meta’s MIT license](LICENSE) to make scoring reproducible offline. The benchmark data is excluded from the executable. The loader verifies the Git blob ID and selects `random.Random(47).sample(range(800), 100)`. The data is MIT licensed by Meta. See [LICENSE](LICENSE).

Each task asks what a given Python call returns and requests only a Python literal. The function text appears in a fenced block. We parse the expected and actual literals without running the model's proposed answer. Quoting differences are harmless. Types, string contents, order in sequences, keys and nested values matter. SwitchBlade can evaluate the supplied function inside its resource-limited guest.

For a paired sample run, follow [the setup instructions](../RESULTS.md#reproduce) using 0.2.0 as Previous, the desired candidate as SwitchBlade and `--suite crux`. To replay your paired results and create an offline viewer from the repository root, substitute your own JSONL file for `paired.jsonl`.

~~~sh
python3 evals/compare.py --suite crux --replay paired.jsonl
python3 evals/viewer.py paired.jsonl --suite crux --output crux.html
~~~

For the single-endpoint full evaluation, start the current proxy with `--log current.jsonl` and substitute your actual model ID below. The evaluator sends the original 100 first, followed by the remaining 700 in index order. It verifies each request ID against the proxy log and removes the ID before writing the file. The report credits local and model answers separately.

~~~sh
python3 evals/crux_check.py --model MODEL --log current.jsonl --output full.jsonl
python3 evals/crux_check.py --replay full.jsonl
~~~

## First complete evaluation

After fixing the three development misses, [this candidate](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/bb3afd843df0dddab990263e8b449e06c1352800) got 100/100 on the development sample. On the remaining 700 it got **677/700**. Of those 700 it answered 677 locally, with 676 correct. The model answered 23, with one correct. Overall the system solved 777/800 in 54.772 seconds, including the original sample. Median latency was 2.32 ms. [Replay the first full record](initial-full.jsonl) to see each miss.

The sole wrong direct result came from a valid encoding missing in the guest. The supplied program caught the guest's lookup error and returned a plausible but wrong answer. The other misses involved fallback to the model. After inspection the full set became a development test. A repeat can show whether a fix works on this set but cannot provide a new independent score.

On the same candidate, a separate [paired development run](initial-run.jsonl) scored 1/100 in 228.510 s on 0.2.0 and 100/100 in 1.285 s with the interpreter. The interpreter answered all 100 questions locally. Times for these exploratory runs can include competing build activity on the shared host.

## Earlier 800/800 diagnostic retest

SwitchBlade answered **800/800** through the loopback chat endpoint, all locally, in 2.546 s total with a 2.36 ms median. The first complete evaluation had taken 54.772 s, with 23 model calls. The 95.4% reduction between these two development runs reflects avoided inference. Some local requests took longer. The tool executes the supplied function and returns a literal. It cannot infer a missing algorithm from an output question.

[Inspect the full record](full.jsonl) or run the command below. The first 100 are a subset of the 800. All questions were available during debugging. This is a regression result with a custom harness and prompt, not an independent measure of model reasoning.

~~~sh
python3 -B evals/crux_check.py --replay evals/crux/full.jsonl
~~~

For the [paired sample on the revised build](run.jsonl), 0.2.0 passed 1 of 100 in 217.030 seconds. That candidate passed 100 of 100 in 1.147 seconds, a 99.5% reduction. End-to-end median request times were 2.208 seconds and 5.9 milliseconds respectively. The paired schedule alternates versions through the same upstream server. The full diagnostic has different timing because it runs one version continuously. Both sample and full diagnostic include the same 100 functions.

To inspect the two 800-question runs side by side in a self-contained, searchable HTML file, run the following command. The labels **First run** and **Retest** refer to two builds from the same development cycle.

~~~sh
python3 -B evals/viewer.py evals/crux/full.jsonl --suite crux-full --initial evals/crux/initial-full.jsonl --output full.html
~~~
