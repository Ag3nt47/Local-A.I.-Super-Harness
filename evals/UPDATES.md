# Update scorecard

Each SwitchBlade update aims to solve **50% more tasks correctly** while taking **50% less total time** than its predecessor on the same work and hardware. The goals are independent. One can pass while the other misses. They are targets for measurement, not promises.

## Reading the two goals

- Going from 20 correct to 30 on 100 fixed tasks meets the quality goal. At 67 or more correct, a 50% increase would exceed 100. In that range the scorecard checks whether the remaining errors fell by at least half. At 100 correct, the next goal is to keep all 100 correct.
- A zero baseline has no defined relative gain. Report the absolute scores. A shorter response that misses the answer still counts as a miss.
- Going from 120 seconds to 60 across the same tasks meets the time goal. Median and p95 refer to complete requests. They expose changes hidden by total time.
- Read each workload separately. Review all regressions and every local miss. A high rate of correct local answers can still leave many questions for the model. A specialized tool can save model calls without increasing token throughput.

## Repeat on every candidate

1. Build both versions in release mode. Use one local model server, a fresh log for each proxy and the same inference options. Start both proxies as described in [the comparison instructions](RESULTS.md#reproduce). Point the old version to port 17982 and the candidate to 17984 in the example below.
2. Run the paired command on each suite. Use a different output name each time. For an additional raw-model path, remove `--skip-raw` and specify `--direct` with the upstream base URL. The runner prints the two targets, per-category timings, gains, regressions and incorrect direct answers for every paired comparison.
3. Check earlier development cases with `python3 evals/audit_tools.py target/release/lash`. This counts coverage and fails on wrong direct answers or no coverage. It does not count a fallback as a solved task.
4. Store the synthetic results, excluding request IDs. Update `evals/update.json` with the actual versions, paths and `git rev-parse HEAD:src` of the measured engine. Include fresh questions separately when investigating generalization. Preserve older measurements under distinct names.
5. Run `python3 evals/scorecard.py`. Linux x64 CI rechecks every saved grade and appends the report to the Actions summary. A changed source tree marks the results historical. CI does not run a model, download weights or substitute an old result for a new measurement.

~~~sh
python3 evals/compare.py --skip-raw --model MODEL --suite gauntlet --previous http://127.0.0.1:17982/v1 --previous-log previous.jsonl --current http://127.0.0.1:17984/v1 --current-log current.jsonl --output multi-step.jsonl
python3 evals/compare.py --skip-raw --model MODEL --suite crux --previous http://127.0.0.1:17982/v1 --previous-log previous.jsonl --current http://127.0.0.1:17984/v1 --current-log current.jsonl --output python.jsonl
~~~

Public Python output prediction uses a custom protocol on [CRUXEval](crux/README.md). The [multi-step suite](gauntlet/README.md) includes programming, reasoning and general tasks. Neither is a measure of all model capabilities.
