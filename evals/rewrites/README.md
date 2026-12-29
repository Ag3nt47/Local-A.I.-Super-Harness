# Rewritten level

**Completed at 100/100.** Every question passes on the 0.5.0 build, and all 100 answers come from tools. This is a **development result**: the readers were reworked with these questions in view. The [third wording](../restated/README.md) measures what carries over to new text, and it is the open level.

The [harder level](../crucible/README.md) passes on questions its tools were built against. This level asks how much of that carries over. Each of its 100 questions is a rewrite of one harder-level question by a different author: the same kind of problem, with new names, numbers and sizes, and every sentence in new wording. The 40 code questions use new programs.

Three authors wrote the rewrites. They saw only the harder level's question files, not the engine source, its tests or its documentation. A script recomputed every expected answer, by running the code or by enumerating the possibilities, and checked that each puzzle has one solution. The reasoning and general scripts are stored here as `verify_reasoning.py` and `verify_general.py`. The authors were AI agents working from a written brief. The canonical SHA-256 of the loaded cases is `4727747bb97ff47666dc32faf6986ba43c64b6a4050655c52349d74d889354ed`. Scoring and scheduling are the same as for the harder level.

## First attempt

The build that passes the harder level scored **23/100**. Its tools answered 22 questions, all correctly, and the model answered one more. The build on `main` before it scored 18. See the [first export](first.jsonl).

| Work | Build on main | Build passing the harder level |
|---|---:|---:|
| Code | 17/40 | 21/40 |
| Reasoning | 1/40 | 2/40 |
| General | 0/20 | 0/20 |
| All | 18/100 | 23/100 |

No direct answer was wrong, which is what the tools promise: a question outside the sentence forms a tool knows is left to the model. The cost of that rule shows here. Of the 60 reasoning and general rewrites, tools answered one. They were built from one wording of each problem and did not recognize another.

Twenty of the code questions were measured after the change below, so only the other 80 count as first sight for the widened build.

## Widened build

Thirteen declined code rewrites pointed at the reading of the question, not at the sandbox. The [0.4.0 build](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/56c52b128e9af3b056240b5e61783c232028ee45) accepts more ways of asking what a program prints or leaves in a variable. These figures include **seen questions**.

| Work | Build on main | 0.4.0 | Elapsed on main | Elapsed 0.4.0 |
|---|---:|---:|---:|---:|
| Code | 17/40 | 30/40 | 37.344 s | 13.267 s |
| Reasoning | 1/40 | 2/40 | 47.553 s | 47.564 s |
| General | 0/20 | 0/20 | 64.205 s | 62.967 s |
| All | 18/100 | 32/100 | 149.103 s | 123.798 s |

The [paired export](widened.jsonl) shows 14 gains and no lost answer. Tools answered 31 questions, all correctly. The model, Qwen2.5-Coder-0.5B-Instruct Q4_K_M with three threads, answered the other 69 and got one right.

## Final result

The [0.5.0 build](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/991cd087966b2e946c1c43da90bf6050bdf1478f) was compared with 0.4.0 in the [paired export](reworded.jsonl).

| Work | 0.4.0 | 0.5.0 | Elapsed 0.4.0 | Elapsed 0.5.0 |
|---|---:|---:|---:|---:|
| Code | 30/40 | 40/40 | 13.092 s | 0.366 s |
| Reasoning | 2/40 | 40/40 | 48.012 s | 0.078 s |
| General | 0/20 | 20/20 | 65.401 s | 0.049 s |
| All | 32/100 | 100/100 | 126.506 s | 0.493 s |

The candidate gained 68 answers and lost none. Tools gave all 100 replies, with none wrong and no model call.

What changed is the reader in front of each solver, not the solvers:

- **Reasoning and general tasks.** Each of the seven tool families now picks out the quantities, names and rules of a problem by clause and by role, in any sentence order, and then checks what is left over. It declines if an unread word could carry meaning: a number, a name, a negation, a condition or a rule word.
- **Code questions.** The story is separated from the question, so only the question decides what is being asked. More ways of naming a variable, a call or a requirement are read. All ten rewrites that 0.4.0 declined were reading failures. The note below about `itertools.islice` was mistaken: that program ran, and the question was declined over the word "before" in its story.
- **Wrong answers closed.** The work turned up answers that 0.4.0 could get wrong on questions outside the stored sets, and they now decline: a printed Python set, whose order the guest and CPython disagree on, a question about a program "with the 6 replaced by 7", and a sequence question whose stated count was ignored.

**Limits.** This level is passed on questions the readers were built against. Each worker also wrote unseen rewordings of their own and saw first-sight rates between zero and one half on them. On the [third wording](../restated/README.md), written by other authors and kept from the workers, the build answers 7 of 100.

## What still missed at 32/100

- **10 code questions.** Five ask which replacement is correct and state the requirement in a form the checker does not read. One uses `itertools.islice` on an endless generator, which the guest lacks. The others were not examined.
- **39 reasoning problems and 20 general tasks.** The tools for these kinds exist and decline the new wording. Widening each grammar by hand would pass this level and miss the next rewrite. A reader that maps free wording onto the same solvers is the open problem.

~~~sh
python3 -B evals/compare.py --suite rewrites --replay evals/rewrites/first.jsonl
python3 -B evals/compare.py --suite rewrites --replay evals/rewrites/widened.jsonl
~~~

~~~sh
python3 -B evals/compare.py --suite rewrites --replay evals/rewrites/reworded.jsonl
~~~

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
0b83b890c53f92646e6009fdf2c70776fbba5336706253d20aedc6173f8cb039  Build on main (c52ea42)
8c5636aec15450ddd4faebfe9409e910f334eea222933c7cefcb2aebd905371f  Build passing the harder level (93666ae)
2006c1c8e39acb00e900c10f4fb67c1309ce3ce86b5357b0acf0cd8d967dd38f  0.4.0 (56c52b1)
0a9802dd9b0fcb40fa316064c09e0551785c923c25147408c776493f2d8df974  0.4.0 as released (4327572)
e2c6066d95f4e302d8edffc0dd094f500778f1397ba0bf8f33e8d5caf69e6aad  0.5.0 (991cd08)
~~~
