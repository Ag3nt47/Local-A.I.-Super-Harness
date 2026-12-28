# Harder tasks

This suite has 40 code questions, 40 reasoning problems and 20 general tasks. Three authors worked independently of the implementation. We locked the questions before engine changes and before measuring the answers. The only information given to the developers was the broad categories. Use the same scoring and interleaved scheduling as in [the 0.2.0 comparison](../RESULTS.md), with the version immediately preceding the new candidate as Previous.

For a separate public test use the [CRUXEval dataset](https://github.com/facebookresearch/cruxeval/blob/main/data/cruxeval.jsonl), Git blob 4d16f303dce8a83e9805b96f531acee38853c443. Select 100 of its 800 Python output problems with Python random.Random(47).sample(range(800), 100). Provide the function and ask what the supplied call returns, as a Python literal. Compare the value with the recorded output without executing the generated answer. This is a custom protocol on a sample, unsuitable for leaderboard comparisons.

## Current result

The [widened build](../crucible/README.md) repeated 100/100 with [identical replies](widened.jsonl) in 0.198 s against 0.204 s for the prepared build in the same session, on a slower day for the shared machine. The measurement below is the one that completed this level.

**100/100 in 0.165 s.** The [paired comparison](prepared.jsonl) measured the [revised](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/e69b3a480ac16daffae53b9be6dfb41cc3611832) and [prepared](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/83dabfa7089357d04689daf81194311f66131f97) 0.3.0 development builds on the same machine, with the same prompts, key, checker, scheduling and inference settings as the runs below. Both answered every question locally with identical replies. Elapsed time includes the HTTP round trip. The median fell from 1.2 ms to 0.7 ms and p95 from 13.8 ms to 6.5 ms.

| Work | Revised | Prepared | Revised elapsed | Prepared elapsed | Change |
|---|---:|---:|---:|---:|---:|
| Code | 40/40 | 40/40 | 0.306 s | 0.129 s | −58.0% |
| Reasoning | 40/40 | 40/40 | 0.047 s | 0.024 s | −49.0% |
| General | 20/20 | 20/20 | 0.021 s | 0.012 s | −41.5% |
| All | 100/100 | 100/100 | 0.374 s | 0.165 s | −55.9% |

The whole workload met the 50% goal. Reasoning and general tasks missed it by themselves. They never use a guest, so their gain comes only from patterns compiled ahead of time. Code tasks gained from prepared guests, the faster Python module and candidate programs checked in parallel. Two paired runs of the commit before the Python guest was rebuilt gave −58.3% and −53.7%.

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
d9f52dcf87b9c08d3397b2756fe1c098cb96c73b268d847ab9d16700592b37a0  Revised (e69b3a4)
35c50ab1ae9af68edb61d2b1a35dce8634a728ca0c228f51f30a78e45bd152d1  Prepared (83dabfa)
~~~

~~~sh
python3 -B evals/compare.py --suite gauntlet --replay evals/gauntlet/prepared.jsonl
~~~

## Preceding result

**100/100 in 0.727 s.** The [paired comparison](revised.jsonl) measured the previous and revised 0.3.0 development builds on the same machine. The previous build repeated its 16/100 score in 117.162 s. We used the same 100 prompts, corrected key, checker, scheduling and inference settings as the 16/100 run below. Elapsed time includes the HTTP round trip. The previous build’s median was 1.0758 s and p95 was 2.6169 s. The revised build’s median was 3.7 ms and p95 was 19.4 ms.

| Work | Previous | Revised | Previous elapsed | Revised elapsed |
|---|---:|---:|---:|---:|
| Code | 8/40 | 40/40 | 54.245 s | 0.539 s |
| Reasoning | 6/40 | 40/40 | 37.532 s | 0.122 s |
| General | 2/20 | 20/20 | 25.386 s | 0.066 s |
| All | 16/100 | 100/100 | 117.162 s | 0.727 s |

For reproducibility, here are the SHA-256 digests of the files used on Linux x64. The two executable digests identify this build environment. Recompiling elsewhere can produce a different binary.

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
c236311539f5cdc4c7430ee8fd3ac0ecebb37237b0e856b12622b6fb1af23828  Previous (04139d2)
c639c982566d575277ea4e24f0b8ca7b347261215f05614ba62488fdff81015e  Revised (9abaab8)
~~~

### What failed and what changed

All 84 misses in the [diagnostic run](run.jsonl) were forwarded to the model. Those requests took 109.283 of 110.412 seconds. Of the 84, 74 finished normally with an incorrect or incorrectly formatted answer and ten hit the 64-token cap. Repeating the baseline reproduced the same failure counts. Longer generation alone would leave most of the misses unaddressed.

- **32 coding misses.** Six hit the cap. Some replies repeated source text or returned indices where the question asked for distances. New tools execute isolated Python, JavaScript and SQLite snippets, interpret selected integer algorithms and check candidate repairs on examples or invariants.
- **34 reasoning misses.** Four hit the cap. The model sometimes returned the displayed time without correcting a drifting clock. The router now handles constrained quantitative word problems, bounded logical assignments, schedules and graph operations.
- **18 general misses.** All completed normally. New tools transform supplied records, combine intervals, apply calendar and billing rules and format the results.

All 100 revised answers were direct, including the one formerly correct model response. This removed 85 inference calls, reduced elapsed time by 99.4% and yielded 84 gains with no lost answers. The tools parse narrow forms of English. Unit tests vary values, names, order and edge cases. The developers had seen these tasks. This score cannot establish performance on unseen tasks or a faster model.

~~~sh
python3 -B evals/compare.py --suite gauntlet --replay evals/gauntlet/revised.jsonl
python3 -B evals/viewer.py evals/gauntlet/revised.jsonl --suite gauntlet --output mixed-retest.html
~~~

## First completed paired run

We tested the [initial 0.3 candidate](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/bb3afd843df0dddab990263e8b449e06c1352800) on the same Qwen2.5-Coder-0.5B-Instruct Q4_K_M server as 0.2.0. See the [recorded replies and timings](initial-run.jsonl). A workspace restart interrupted an earlier attempt. We discarded that incomplete run and restarted the entire comparison. The results describe a development workload from this point on.

| Version | Code | Reasoning | General | Total | Elapsed |
|---|---:|---:|---:|---:|---:|
| 0.2.0 | 1/40 | 1/40 | 0/20 | 2/100 | 161.011 s |
| Initial 0.3 | 1/40 | 1/40 | 0/20 | 2/100 | 160.030 s |

No question qualified for a direct answer. On 31 questions the candidate's model exhausted its 64 generated tokens. The other 69 completed normally, including 67 misses. Many prompts combined background information, a program or several constraints, and a precise format request. Existing tools could handle smaller pieces but did not recognize the whole request. The only two passes were the same for both versions. Neither 50% improvement target was met.

For the paired runs we served one Qwen model with llama-cpp-python 0.3.38 on a shared Linux CPU, three threads, context 4096, temperature zero and a 64-token cap. Requests were sequential, nonstreaming and interleaved in blocks. Time includes the HTTP round trip. Replays check saved answers against the original checker and do not rerun the model.

~~~sh
python3 evals/compare.py --suite gauntlet --replay evals/gauntlet/initial-run.jsonl
python3 evals/viewer.py evals/gauntlet/initial-run.jsonl --suite gauntlet --output first.html
~~~

### Answer-key correction

The original reference for `code-h09` included an extra space after the comma. The program literally calls `','.join(picked)`. With the supplied inventory it accepts `ab` and `ca` and prints `ab,ca`. We verified the result independently with a Python multiset calculation. We corrected that one reference before the diagnostic retest and updated the suite fingerprint. All 100 prompts, the checker, and the original run file are unchanged. Replaying both paths of the original run still gives 2/100 each. [The original key](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/blob/e867c529d04923f932562527968b399756752848/evals/gauntlet/code.json) remains available. Under that key the diagnostic candidate loses one point for printing the literal output.

## Earlier 16/100 diagnostic retest

**16/100** in 110.412 seconds with the [revised engine](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/2c0db379f55784261a79ccfd6777fdaee78d7666). This rerun used the same model settings, prompts, grading rules and paired schedule. The corrected reference above affects one of those sixteen points. The old reference would give 15/100. Both versions used the corrected reference on this run.

| Work | 0.2.0 | 0.3 candidate | Total time change |
|---|---:|---:|---:|
| Coding | 1/40 | 8/40 | −29.2% |
| Reasoning | 1/40 | 6/40 | −44.0% |
| General | 0/20 | 2/20 | −8.0% |
| All | 2/100 | 16/100 | −31.4% |

Across 100 requests, elapsed time fell from 160.840 s to 110.412 s. Median latency fell from 1.405 s to 1.023 s and p95 from 2.969 s to 2.673 s. The previous version passed two questions. A relative gain of 700% from such a low baseline still leaves **84 wrong answers**. Correctness exceeded the 50% improvement target. Time missed the 50% reduction target. Median latency on general tasks rose 3.1%. The candidate gained 14 answers and lost none.

- The interpreter handled seven Python questions. Quantity tools handled six reasoning questions. Table tools handled two requests involving CSV and JSON. All 15 matched.
- Of the 85 questions left to the model, one passed, ten hit the token limit and 74 failed despite reaching a normal stop. The programming, logic and general-purpose gaps extend beyond response length. Exact-output evaluation can also reject an explanation around a correct answer.
- Both paths passed just one of those same 85 questions. Across the whole run, generated tokens fell from 2,622 to 1,189. Shorter output and bypassing inference help explain the lower elapsed time. The measured tools added routing work. The underlying model did not learn new skills.
- These are single measurements on a shared Linux machine with competing work, including desktop verification. The tasks have been inspected. Retesting them shows progress on known cases and cannot establish transfer to unseen questions or performance on older laptops.

[All saved responses](run.jsonl) · [Advancement check and goals](../UPDATES.md)

~~~sh
python3 -B evals/compare.py --suite gauntlet --replay evals/gauntlet/run.jsonl
python3 -B evals/viewer.py evals/gauntlet/run.jsonl --suite gauntlet --output mixed.html
~~~
