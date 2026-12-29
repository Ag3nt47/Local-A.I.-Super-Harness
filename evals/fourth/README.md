# Fourth wording

**Open at 18/100.** This is the current level. It stays open until every question passes.

Each question is the same kind of problem as one [harder-level](../crucible/README.md) question, written a fourth time with new names, numbers, sizes and programs. The [third wording](../restated/README.md) passes, but the tools were widened with it in view. This level asks what those tools do with text nobody showed them.

Three authors wrote the questions while the tools were being reworked. They saw the question files of the earlier levels and nothing of the engine. The people changing the engine did not see this set. The authors were AI agents working from a written brief that asked for ordinary, varied wording. A script recomputes every expected answer: `verify_code.py`, `verify_reasoning.py` and `verify_general.py`. The canonical SHA-256 of the loaded cases is `9f2dd2aaf4735133b4ec85a9546d8a3202ced2d26f237e828b54f846d1a3e88a`. Scoring and scheduling are the same as for the other levels.

## First attempt

See the [paired export](first.jsonl).

| Work | 0.5.0 | 0.6.0 | Elapsed 0.5.0 | Elapsed 0.6.0 |
|---|---:|---:|---:|---:|
| Code | 0/40 | 12/40 | 69.148 s | 48.856 s |
| Reasoning | 2/40 | 6/40 | 62.736 s | 58.140 s |
| General | 0/20 | 0/20 | 71.754 s | 72.302 s |
| All | 2/100 | 18/100 | 203.638 s | 179.299 s |

Tools gave 17 of the 18 correct replies of 0.6.0 and no wrong one. The model, Qwen2.5-Coder-0.5B-Instruct Q4_K_M with three threads, answered the other 83 and got one right. The candidate gained 16 answers and lost none.

**This score was not hidden from us during the round.** We counted how many of these questions each finished tool family answered, and we did not show the text or the misses to anyone changing a tool. One decision did use a count: an earlier code reader answered 30 of the 40 code questions here, but it also answered 2,025 of 3,552 altered questions as if a sentence that changes the task were not there. The stricter reader that replaced it answers none of 3,168 such questions, and 12 of the 40 here.

~~~sh
python3 -B evals/compare.py --suite fourth --replay evals/fourth/first.jsonl
~~~

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
e2c6066d95f4e302d8edffc0dd094f500778f1397ba0bf8f33e8d5caf69e6aad  0.5.0 (991cd08)
a2140ae3d51cda4e256f038e50eaa01b11a93d1386076fb3a52d2cb2cf396e8b  0.6.0
~~~
