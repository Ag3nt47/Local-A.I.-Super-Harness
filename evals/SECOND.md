# Second 100 new tasks

We compared the raw local model, v0.1.1 and [the second build](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/5e30188f8c3cf5494d7d6737e261fd5753b70c08) after [freezing another 100 questions](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/4edb40dfce24ba7cad51219175b14a7b7e08474d). Authors could read the earlier set to avoid duplication. They had no access to the implementation or responses. See the [original run](FIRST.md) and [replication data](replication/run.jsonl).

| Subset | Path | Passed | Median (s) | P95 (s) | Total (s) |
|---|---|---:|---:|---:|---:|
| All | Raw | 20/100 | 1.1873 | 3.2941 | 153.250 |
| All | Previous | 20/100 | 1.2406 | 2.8671 | 155.498 |
| All | SwitchBlade | 20/100 | 0.8967 | 2.3475 | 109.183 |
| Code | Raw | 6/40 | 1.2785 | 3.1549 | 59.876 |
| Code | Previous | 6/40 | 1.2615 | 2.6615 | 56.381 |
| Code | SwitchBlade | 5/40 | 0.9796 | 1.9053 | 43.841 |
| Reasoning | Raw | 6/40 | 2.1547 | 3.3678 | 76.533 |
| Reasoning | Previous | 6/40 | 1.9482 | 4.4030 | 80.536 |
| Reasoning | SwitchBlade | 7/40 | 0.8601 | 2.8793 | 47.962 |
| General | Raw | 8/20 | 0.7433 | 1.2744 | 16.841 |
| General | Previous | 8/20 | 0.7934 | 1.6585 | 18.581 |
| General | SwitchBlade | 8/20 | 0.7399 | 1.3463 | 17.380 |
| Sent to model | Raw | 20/100 | 1.1873 | 3.2941 | 153.250 |
| Sent to model | Previous | 20/100 | 1.2406 | 2.8671 | 155.498 |
| Sent to model | SwitchBlade | 20/100 | 0.8967 | 2.3475 | 109.183 |

Against Raw, SwitchBlade gained 2 answers and lost 2.

Against Previous, SwitchBlade gained 2 answers and lost 2.

| SwitchBlade route | Execution | Passed | Added characters | Median routing (µs) |
|---|---|---:|---:|---:|
| code | Model | 0/3 | 207 | 135 |
| concise | Model | 7/43 | 1247 | 274 |
| pass | Model | 13/48 | 0 | 180.5 |
| reason | Model | 0/3 | 137 | 328 |
| trace | Model | 0/3 | 59 | 151 |
## Outcome

All 100 requests went to the model. Strict short-answer reminders cut the number of responses reaching the 64-token limit from 26 to seven compared with v0.1.1. Total completion tokens fell from 2,212 to 1,010. The new path finished about 30% sooner, with a 198 µs median routing cost. The accuracy tie hid two gains in reasoning, one loss in reasoning and one loss in coding. Case results and timings are available offline with the --suite replication option in [the runner](compare.py).

For reason-b38 the given percentages imply fractional people. Code-b26 also admits another valid loop comparison. Both stayed in the frozen scoring. Neither affected the difference between paths. No path passed either question.

We then treated the second set as diagnostic data. See [the final evaluation](RESULTS.md) for the same timing procedure, limits and a third independent test.
