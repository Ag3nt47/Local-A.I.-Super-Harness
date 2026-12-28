# Harder level

**Open at 29/100.** This is the current level. It stays open until every question passes.

The suite has 40 code questions, 40 reasoning problems and 20 general tasks. Three authors wrote one group each. They had no access to the engine source, its tests or its documentation. Each saw only the matching file of the [preceding suite](../gauntlet/README.md) as a reference for format and difficulty, with the instruction to write harder questions in new wording. A script recomputed every expected answer, by running the code or by enumerating the possibilities. The authors were AI agents working from a written brief. The brief asked them to avoid Python class definitions, `async` and `match` statements, and it set limits on prompt and answer length.

The questions were [locked](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/d74192cdb3a3d3e696d45f485f326afc0257b1ee) before any engine change and before the first measurement. The canonical SHA-256 of the loaded cases is `3b15bc40d9ca7e2d8c0d1e9c6c78f314e0fae2407f88b9d6d9fd8885a1afd5f5`. Scoring and scheduling are the same as for the preceding suite.

## First attempt

The build on `main` at the time scored **5/100** in 186.8 s. A second build, which differed only in a sandbox budget change made before the questions existed, scored 6/100. Neither gave a wrong direct answer. See the [first export](first.jsonl).

| Work | Build on main | With budget change |
|---|---:|---:|
| Code | 4/40 | 5/40 |
| Reasoning | 1/40 | 1/40 |
| General | 0/20 | 0/20 |
| All | 5/100 | 6/100 |

Almost every question went to the model, which is Qwen2.5-Coder-0.5B-Instruct Q4_K_M with three threads. It answered two correctly. The code questions were mostly routing misses. Run directly, the Python guest already produced the right output for 13 of the 22 Python programs that print their result. The tools did not recognize the wording around them.

## Development result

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

## What still misses

- **12 code questions.** Five ask which replacement makes a function or query correct. Two use Python generator functions and one calls `next` on a `zip`, which the guest lacks. Two SQLite questions create tables before their query, and the guest accepts a single statement. One states its reply form with the word "if", which the tool treats as a hypothetical. One loop of 5,000 heavier steps does not finish in the guest.
- **39 reasoning problems and 20 general tasks.** None of the existing tools parses them. They cover constraint systems, logic grids, schedules, graphs, counting, probability and multi-table record work, each in its own wording.

~~~sh
python3 -B evals/compare.py --suite crucible --replay evals/crucible/first.jsonl
python3 -B evals/compare.py --suite crucible --replay evals/crucible/widened.jsonl
~~~

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
35c50ab1ae9af68edb61d2b1a35dce8634a728ca0c228f51f30a78e45bd152d1  Build on main (6aab4e9)
0b83b890c53f92646e6009fdf2c70776fbba5336706253d20aedc6173f8cb039  Widened (c52ea42)
~~~
