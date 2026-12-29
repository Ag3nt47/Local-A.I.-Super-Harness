# Harder level

**Completed at 100/100.** Every question passes on the 0.4.0 build, and all 100 answers come from tools. This is a **development result on seen questions**: the tools were written with these questions in view. On [100 rewrites of the same questions](../rewrites/README.md) the same tools answered 22 at first sight, none wrongly.

The suite has 40 code questions, 40 reasoning problems and 20 general tasks. Three authors wrote one group each. They had no access to the engine source, its tests or its documentation. Each saw only the matching file of the [preceding suite](../gauntlet/README.md) as a reference for format and difficulty, with the instruction to write harder questions in new wording. A script recomputed every expected answer, by running the code or by enumerating the possibilities. The authors were AI agents working from a written brief. The brief asked them to avoid Python class definitions, `async` and `match` statements, and it set limits on prompt and answer length.

The questions were [locked](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/d74192cdb3a3d3e696d45f485f326afc0257b1ee) before any engine change and before the first measurement. The canonical SHA-256 of the loaded cases is `3b15bc40d9ca7e2d8c0d1e9c6c78f314e0fae2407f88b9d6d9fd8885a1afd5f5`. Scoring and scheduling are the same as for the preceding suite.

## Final result

The [paired export](retimed.jsonl) compares the [0.4.0 build](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/432757210b1f30f58a1b3e764422bf0c73feb05a) with the widened build described below, on the same machine and model.

| Work | Widened build | 0.4.0 | Elapsed widened | Elapsed 0.4.0 |
|---|---:|---:|---:|---:|
| Code | 28/40 | 40/40 | 20.003 s | 0.432 s |
| Reasoning | 1/40 | 40/40 | 46.492 s | 0.062 s |
| General | 0/20 | 20/20 | 67.883 s | 0.028 s |
| All | 29/100 | 100/100 | 134.377 s | 0.522 s |

The run shows 71 gains and no lost answer. Tools gave all 100 replies, with none wrong and no model fallback. The median request fell from 0.778 s to 1.8 ms and p95 from 4.06 s to 14.2 ms. An [earlier run](solved.jsonl) of the same comparison, one commit before, took 124.740 s and 0.494 s. Total time fell 99.6%, because no question waits for the model any more.

What was built:

- **Seven tool families for word problems and record work.** They cover small integer systems, percentages, mixtures and ratios; rates, clocks, time zones, dates and timetables; logic grids, rows, races, round tables, truth-tellers and league tables; routes, networks, project schedules, packing, coins and jugs; counting, remainders, digit codes and probability; and rule-based calculations and clean-up over small tables. Each tool reads the whole question, takes every number and rule from the text, and declines when a sentence is not one it knows. Puzzle tools search every arrangement and answer only when all solutions agree.
- **The 12 code questions.** The Python guest moved to an interpreter with generator functions and gained lazy `zip` and `enumerate`. SQLite scripts may create and fill tables before their final query. Questions that ask which replacement is correct are settled by the examples they state, when exactly one option meets them. The time a program may take went from 80 ms to 300 ms and now [follows the machine](../../README.md#speed-adapter).
- **Answers longer than the request's limit.** The benchmark asks with `max_tokens` 64. The server used to send a request to the model when a tool's answer was longer than that limit in bytes, which affected six general tasks. A model stopped at the limit can only return part of such an answer, so the server now returns it whole. Two of those answers are longer than 64 tokens, so no model can give them under this request. `--strict-limit` restores the old rule.

How far this goes:

- **Seen questions.** Each family was built by a separate author working from its share of these 100 questions, with tests that use other names, values and sentence orders. The authors' own checks against brute-force scripts found no wrong answer, and the tools answer nothing wrongly in the 400 earlier prompts either.
- **New wording.** The tools match the sentence forms they were given. Asked the same kinds of question in someone else's words, they mostly decline. The [rewrites](../rewrites/README.md) measure that and are the next level.
- **Speed on completed levels.** The mixed set went from 0.189 s to 0.198 s and the Python sample from 0.152 s to 0.164 s. The larger interpreter costs about 0.1 ms per Python question. The server holds about 126 MB at rest, up from 80 MB.

## First attempt

The build on `main` at the time scored **5/100** in 186.8 s. A second build, which differed only in a sandbox budget change made before the questions existed, scored 6/100. Neither gave a wrong direct answer. See the [first export](first.jsonl).

| Work | Build on main | With budget change |
|---|---:|---:|
| Code | 4/40 | 5/40 |
| Reasoning | 1/40 | 1/40 |
| General | 0/20 | 0/20 |
| All | 5/100 | 6/100 |

Almost every question went to the model, which is Qwen2.5-Coder-0.5B-Instruct Q4_K_M with three threads. It answered two correctly. The code questions were mostly routing misses. Run directly, the Python guest already produced the right output for 13 of the 22 Python programs that print their result. The tools did not recognize the wording around them.

## Widened build

After the first attempt we read the failures and widened the tools. These figures are for **seen questions**. They say nothing certain about new ones.

| Work | Build on main | [Widened build](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/c52ea42a126be6ff112bc6bb2b7b36aba4093f84) | Elapsed on main | Elapsed widened |
|---|---:|---:|---:|---:|
| Code | 4/40 | 28/40 | 60.579 s | 19.676 s |
| Reasoning | 1/40 | 1/40 | 45.348 s | 45.267 s |
| General | 0/20 | 0/20 | 66.068 s | 66.005 s |
| All | 5/100 | 29/100 | 171.996 s | 130.948 s |

The [paired export](widened.jsonl) shows 24 gains and no lost answer. Tools answered 27 questions, all correctly. The model answered the other 73 and got two right. The median request fell from 1.36 s to 0.79 s. Total time fell 23.9%, short of the 50% goal, because 73 questions still wait for the model.

What changed is general and is tested with other wording and values.

- **Program questions with a lead-in.** A question is recognized by the language it names, what it asks for and the reply form it states. It may ask for the printed line or name one variable that the program leaves behind.
- **Longer programs.** The sandbox budget no longer ends a loop after a few hundred steps. See [the guest notes](../../python-vm/README.md).
- **heapq.** Python programs can use the standard heap functions.

As a check on unseen material, the audit of 300 earlier prompts went from 34 to 39 correct direct answers, still with none wrong.

## What the widened build missed

All of these pass in the final result above.

- **12 code questions.** Five ask which replacement makes a function or query correct. Two use Python generator functions and one calls `next` on a `zip`, which the guest lacks. Two SQLite questions create tables before their query, and the guest accepts a single statement. One states its reply form with the word "if", which the tool treats as a hypothetical. One loop of 5,000 heavier steps does not finish in the guest.
- **39 reasoning problems and 20 general tasks.** None of the existing tools parses them. They cover constraint systems, logic grids, schedules, graphs, counting, probability and multi-table record work, each in its own wording.

~~~sh
python3 -B evals/compare.py --suite crucible --replay evals/crucible/first.jsonl
python3 -B evals/compare.py --suite crucible --replay evals/crucible/widened.jsonl
python3 -B evals/compare.py --suite crucible --replay evals/crucible/retimed.jsonl
~~~

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
35c50ab1ae9af68edb61d2b1a35dce8634a728ca0c228f51f30a78e45bd152d1  Build on main (6aab4e9)
0b83b890c53f92646e6009fdf2c70776fbba5336706253d20aedc6173f8cb039  Widened (c52ea42)
0a9802dd9b0fcb40fa316064c09e0551785c923c25147408c776493f2d8df974  0.4.0 (4327572)
~~~
