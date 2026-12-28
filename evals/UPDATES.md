# Update scorecard

Each SwitchBlade update aims to solve **50% more tasks correctly** while taking **50% less total time** than its predecessor on the same work and hardware. The scorecard checks these goals independently. One can pass while the other misses.

## Current candidate

The [prepared engine](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/83dabfa7089357d04689daf81194311f66131f97) kept every answer and met the time goal on both paired workloads. The [baseline](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/e69b3a480ac16daffae53b9be6dfb41cc3611832) was the preceding 0.3.0 development build, the revised engine described below. The [manifest](update.json) records their different source trees. This result applies only to the measured workloads.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.374 → 0.165 | −55.9% | Met |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.292 → 0.111 | −62.2% | Met |

Both comparisons used Qwen2.5-Coder-0.5B-Instruct Q4_K_M on the same shared Linux CPU with three model threads. Both builds answered all 200 paired questions locally, with identical replies and routes. Neither forwarded a question to the model. On the mixed run the median fell from 1.2 ms to 0.7 ms and p95 from 13.8 ms to 6.5 ms. Within it, code tasks took 58.0% less time, reasoning 49.0% less and general tasks 41.5% less, so two of the three groups missed the goal by themselves.

The separate full sample passed 800/800 in 0.835 seconds. The baseline took [1.815 seconds](crux/prepared-baseline-full.jsonl) on the same machine and gave the same 800 replies. Two more candidate runs, alternated with baseline runs, took 0.804 and 0.970 seconds, a reduction of 46% to 56%. The full sample is a single endpoint under back-to-back load, and it varies more between runs than the paired figures. The [original 12 cases](REPLAY.md) still passed. In a separate audit of 300 earlier prompts, tools answered 34 correctly and deferred 266, the same as before.

The time came from three changes. None of them alters a prompt, a grader or what a tool accepts.

- **Prepared guests.** The server translates the interpreters at start-up and keeps instances ready. A Python instance that returned normally gets its starting memory written back instead of being rebuilt. See [the guest notes](../python-vm/README.md#prepared-instances).
- **A faster Python guest.** The module is built from the same sources for speed instead of size.
- **Parallel candidates and early patterns.** A patch question runs its candidate programs at the same time. The server compiles every text pattern in the background before a question needs it.

The server now uses more memory. It held about 83 MB at rest and 107 MB after the mixed workload. The baseline started at 6 MB and reached 68 MB on that workload. One-shot commands are unchanged apart from the faster guest.

### Preceding candidate

The [revised engine](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/9abaab85f1347cfdf5b65c245225a3975e283435) was measured against [an earlier 0.3.0 build](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/04139d215c043eeaf5d9471ce3cfb48d085241bb). Its exports remain as `revised.jsonl` and `revised-full.jsonl`.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Mixed tasks](gauntlet/README.md#preceding-result) | 16 → 100 | Met | 117.162 → 0.727 | −99.4% | Met |
| [Python sample](crux/README.md#preceding-retest) | 100 → 100 | Maintained | 0.299 → 0.340 | +14.0% | Missed |

That mixed run gained 84 answers and lost zero. Its full sample passed 800/800 in 2.317 seconds.

## What the harness is for

A harness earns the name when the whole system is more reliable than the model inside it. These are the properties each update is judged against, with what this candidate did about them.

| Property | State |
|---|---|
| Exact tools answer what can be computed, and the model is the fallback | In place. All 900 measured questions are answered locally |
| A tool defers when it is unsure and never guesses | In place. The audit of 300 earlier prompts still shows zero wrong direct answers |
| Untrusted code runs only in a bounded guest that cannot see the host or an earlier question | In place. This candidate adds tests for the restored memory image and for the one global it depends on |
| At most one model call per request | In place and unchanged |
| The harness adds little time and is ready before the first question | Improved here. Start-up preparation removes most first-use pauses |
| Every claim comes from a frozen, paired and repeatable measurement | In place. This candidate also saves the baseline's full run |
| Coverage grows on unseen prompts, not just known ones | Open. Tools still defer 266 of the 300 earlier prompts |

## Next upgrades

Measured gaps from this round, in the order we would take them.

1. **Long Python loops.** A loop of about 500 to 1,000 steps uses the whole guest budget in under 3 ms and is refused. The same program finishes at once outside the sandbox. When the budget ran out, the pending operation asked for 40,355 fuel units, and the whole budget lasted roughly 3,000 interpreter steps. That is far more than instruction counting explains, so each step probably performs one bulk memory operation. Find it in the guest and remove it.
2. **JavaScript start-up.** A JavaScript question still takes about 3 ms because each instance initializes its runtime. The Python approach of priming once and restoring memory needs a check that the JavaScript module keeps no other state.
3. **Memory at rest.** Offer a way to start the server without preparation on small machines.
4. **Coverage beyond known tasks.** Measure fresh questions separately and widen the narrow English forms the tools parse.
5. **Transport cost.** With guests prepared, the HTTP round trip is now a third or more of a short request.

## Reading the two goals

- Relative gain divides the change in correct answers by the previous number correct. Going from 20 correct to 30 on 100 fixed tasks meets the quality goal at +50%. At 67 or more correct, a 50% increase would exceed 100. In that range the scorecard checks whether the remaining errors fell by at least half. At 100 correct, the next goal is to keep all 100 correct.
- A zero baseline has no defined relative gain. Report the absolute scores. A shorter response that misses the answer still counts as a miss.
- Going from 120 seconds to 60 across the same tasks meets the time goal. Median and p95 refer to complete requests. They expose changes hidden by total time.
- Read each workload separately. Review all regressions and every local miss. A high rate of correct local answers can still leave many questions for the model. A specialized tool can save model calls without increasing token throughput.

## Repeat on every candidate

1. Build both versions in release mode. Use one local model server, a fresh log for each proxy and the same inference options. Start both proxies as described in [the comparison instructions](RESULTS.md#reproduce). Point the old version to port 17982 and the candidate to 17984 in the example below.
2. Run the paired command on each suite. Use a different output name each time. For an additional raw-model path, remove `--skip-raw` and specify `--direct` with the upstream base URL. The runner prints the two targets, per-category timings, gains, regressions and incorrect direct answers for every paired comparison.
3. Check earlier development cases with `python3 evals/audit_tools.py target/release/lash`. This counts coverage and fails on wrong direct answers or no coverage. It does not count a fallback as a solved task.
4. Store the synthetic results under each suite directory. In `evals/update.json`, set `candidate` to the measured Cargo package version, `previous` to its baseline version and `runs` to an array of objects with `suite`, `file` (relative to that suite) and `label`. From the clean commit used to build the candidate, run `git rev-parse HEAD:src HEAD:Cargo.toml HEAD:Cargo.lock` and record the three IDs as `src_tree`, `cargo_toml` and `cargo_lock` in that order. When comparing development builds with the same version, record the baseline’s full `git rev-parse HEAD:src` as `previous_src_tree`. Identical source trees are rejected. Include fresh questions separately when investigating generalization. Preserve older measurements under distinct names.
5. Run `python3 evals/scorecard.py`. Linux x64 CI rechecks every saved grade and appends the report to the Actions summary without loading a model. A missing manifest produces an unmeasured warning. Changed or uncommitted build inputs, a mismatched version or missing revision IDs mark the evidence historical. An incomplete run or incorrect saved grade fails verification. The scorecard reports both targets. Run the separate readiness check below to enforce the mixed timing requirement.

~~~sh
python3 evals/compare.py --skip-raw --model MODEL --suite gauntlet --previous http://127.0.0.1:17982/v1 --previous-log previous.jsonl --current http://127.0.0.1:17984/v1 --current-log current.jsonl --output multi-step.jsonl
python3 evals/compare.py --skip-raw --model MODEL --suite crux --previous http://127.0.0.1:17982/v1 --previous-log previous.jsonl --current http://127.0.0.1:17984/v1 --current-log current.jsonl --output python.jsonl
~~~

Each scored response is flushed to a diagnostic file such as `multi-step.jsonl.partial`. If the run stops early or the metrics join fails, inspect this file and choose a new output name when retrying. Replay rejects these checkpoints even if all answers arrived. After successful verification the runner writes the final export and removes the checkpoint. Both files contain model answers. Request IDs stay in memory for matching the proxy logs and are omitted from both files.

Public Python output prediction uses a custom protocol on [CRUXEval](crux/README.md). The [multi-step suite](gauntlet/README.md) includes programming, reasoning and general tasks. Neither is a measure of all model capabilities.

## Release readiness

Before publishing a new version, run `python3 -B evals/advance.py` from the repository root. The candidate must answer every question correctly on each workload, including every request forwarded to the model. Total elapsed time on the mixed workload must also be at most half the paired baseline. The scorecard tracks the other improvement targets separately.

| Workload | Required candidate score | Saved evidence |
|---|---:|---|
| Paired multi-step tasks | 100/100 | One `gauntlet` entry in `runs` |
| Paired CRUXEval sample | 100/100 | One `crux` entry in `runs` |
| Full CRUXEval at the candidate endpoint | 800/800 | Top-level `full_crux` filename under `evals/crux/` |

The full run repeats the 100 paired Python questions, so these checks cover 900 distinct tasks. Use the [full evaluation instructions](crux/README.md#method-and-reproduction) to obtain a separate export. For example, save it as `evals/crux/full.jsonl` and set `"full_crux": "full.jsonl"` in `evals/update.json`. Each paired run needs a complete Previous baseline and may include a complete Raw baseline. Only candidate scores must reach 100%.

The check verifies the build revisions and frozen questions, then regrades the saved answers offline. Stale evidence, missing or duplicate records, unfinished checkpoints, non-boolean grades and disagreements with the checkers all hold publication. A perfect score applies only to the measured workloads.

Branches and pull requests use `--report-only` to show release holds in the Actions summary. Tag builds use strict mode. A hold fails the build required by the publishing job. The rule applies to tags that include this workflow.
