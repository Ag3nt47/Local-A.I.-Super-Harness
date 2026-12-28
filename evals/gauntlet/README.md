# Harder tasks

This suite has 40 code questions, 40 reasoning problems and 20 general tasks. Three authors worked independently of the implementation. We locked the questions before engine changes and before measuring the answers. The only information given to the developers was the broad categories. Use the same scoring and interleaved scheduling as in [the 0.2.0 comparison](../RESULTS.md), with the version immediately preceding the new candidate as Previous.

For a separate public test use the [CRUXEval dataset](https://github.com/facebookresearch/cruxeval/blob/main/data/cruxeval.jsonl), Git blob 4d16f303dce8a83e9805b96f531acee38853c443. Select 100 of its 800 Python output problems with Python random.Random(47).sample(range(800), 100). Provide the function and ask what the supplied call returns, as a Python literal. Compare the value with the recorded output without executing the generated answer. This is a custom protocol on a sample, unsuitable for leaderboard comparisons.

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

## Current-level diagnostic retest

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
