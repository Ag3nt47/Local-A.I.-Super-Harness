# First 100 new tasks

We [froze these tasks](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/6f1ea6c78149c02c985eee511818a6f334ec2372) before changing the v0.1.1 router. This table compares raw Qwen, the previous v0.1.1 release and [the first candidate](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/c71431c9c83955dba0ebaa398130147f5813c702). See the [full methodology](RESULTS.md) and [all 300 responses](original-run.jsonl).

| Subset | Path | Passed | Median (s) | P95 (s) | Total (s) |
|---|---|---:|---:|---:|---:|
| All | Raw | 17/100 | 0.9578 | 2.9091 | 134.803 |
| All | Previous | 17/100 | 1.0421 | 3.2651 | 152.119 |
| All | SwitchBlade | 17/100 | 0.9951 | 2.7862 | 141.259 |
| Code | Raw | 7/40 | 0.9194 | 2.5129 | 49.097 |
| Code | Previous | 6/40 | 1.0720 | 3.2279 | 60.802 |
| Code | SwitchBlade | 7/40 | 0.9628 | 3.6487 | 56.831 |
| Reasoning | Raw | 1/40 | 1.2035 | 3.0601 | 66.837 |
| Reasoning | Previous | 2/40 | 1.4754 | 3.3655 | 71.912 |
| Reasoning | SwitchBlade | 1/40 | 1.2920 | 2.6654 | 64.254 |
| General | Raw | 9/20 | 0.8234 | 1.5872 | 18.869 |
| General | Previous | 9/20 | 0.8144 | 1.5569 | 19.404 |
| General | SwitchBlade | 9/20 | 0.8575 | 1.7492 | 20.174 |
| Sent to model | Raw | 17/100 | 0.9578 | 2.9091 | 134.803 |
| Sent to model | Previous | 17/100 | 1.0421 | 3.2651 | 152.119 |
| Sent to model | SwitchBlade | 17/100 | 0.9951 | 2.7862 | 141.259 |

Against Raw, SwitchBlade gained 0 answers and lost 0.

Against Previous, SwitchBlade gained 1 answers and lost 1.

| SwitchBlade route | Execution | Passed | Added characters | Median routing (µs) |
|---|---|---:|---:|---:|
| code | Model | 0/6 | 414 | 58.5 |
| pass | Model | 15/66 | 0 | 51.5 |
| reason | Model | 1/19 | 688 | 81 |
| sql | Model | 1/1 | 0 | 53 |
| trace | Model | 0/8 | 0 | 125.5 |

## Why the tie matters

The first candidate passed all twelve old questions, yet none of the first 100 new requests triggered a direct answer. Much of the code required iteration, indexed assignment or data transformations outside its grammar. Natural wording varied, and many questions mixed units, schedules or conditions. For 24 questions the model hit the 64-token cap, often after starting an explanation. The previous release added 3,525 characters and the candidate added 1,102. Cutting those hints saved time against the previous version. It did not improve accuracy on its own.

We inspected the failures, expanded the bounded parsers and tried a final reminder for users who explicitly request a short answer. The [second set](replication/) was frozen before this additional development began. The first set is now a regression suite. In particular, code-12 asks for a value after a splice but the snippet also performs a later push. The original checker uses the end state. The new tracer declines ambiguous intermediate-state requests. We kept the original scoring rule and denominator.

## Diagnostic replay with the release candidate

After inspecting this set, we reran it on [the expanded router](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/5e30188f8c3cf5494d7d6737e261fd5753b70c08). It passed **44/100**. The 26 requests handled entirely by tools all passed. The model passed 18 of the remaining 74. Among the 44 passes, 16 were coding, 14 reasoning and 14 general questions. This result reflects targeted fixes to known weaknesses. Use the second, independent suite to assess transfer.

The [100 diagnostic records](diagnostic-run.jsonl) include their individual times. These timings overlapped application checks and came from one path only, so we exclude them from speed comparisons.
