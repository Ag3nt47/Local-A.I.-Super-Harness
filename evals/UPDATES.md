# Update scorecard

Each SwitchBlade update aims to solve **50% more tasks correctly** while taking **50% less total time** than its predecessor on the same work and hardware. The scorecard checks these goals independently. One can pass while the other misses.

## Current candidate

The [revised engine](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/9abaab85f1347cfdf5b65c245225a3975e283435) passed the current accuracy checks and the mixed timing requirement. The [baseline](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/04139d215c043eeaf5d9471ce3cfb48d085241bb) was the preceding 0.3.0 development build. The [manifest](update.json) records their different source trees. This result applies only to the measured workloads.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Mixed tasks](gauntlet/README.md) | 16 → 100 | Met | 117.162 → 0.727 | −99.4% | Met |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.299 → 0.340 | +14.0% | Missed |

Both comparisons used Qwen2.5-Coder-0.5B-Instruct Q4_K_M on the same shared Linux CPU with three model threads. The mixed run gained 84 answers and lost zero. The revised engine answered all 100 locally. On the paired Python sample both builds already used local execution. The separate full sample passed 800/800 in 2.317 seconds. The [original 12 cases](REPLAY.md) still passed. In a separate audit of 300 earlier prompts, tools answered 34 correctly and deferred 266. The audit did not call a model or count deferrals as successes.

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
