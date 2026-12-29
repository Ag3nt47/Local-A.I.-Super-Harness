# Third wording

**Completed at 100/100.** SwitchBlade 0.6.0 passes every question with local tools. This is a development result: the tools were widened with these questions in view. The [fourth wording](../fourth/README.md), written by other authors and kept from the people changing the tools, is the open level.

## Completed level

See the [paired export](voiced.jsonl).

| Work | 0.5.0 | 0.6.0 | Elapsed 0.5.0 | Elapsed 0.6.0 |
|---|---:|---:|---:|---:|
| Code | 6/40 | 40/40 | 76.019 s | 0.578 s |
| Reasoning | 1/40 | 40/40 | 59.129 s | 0.137 s |
| General | 0/20 | 20/20 | 70.224 s | 0.101 s |
| All | 7/100 | 100/100 | 205.372 s | 0.816 s |

All 100 replies came from tools. The candidate gained 93 answers and lost none.

## How the level was made

The [harder level](../crucible/README.md) and its [rewrites](../rewrites/README.md) both pass. This level asked whether the readers behind those results cope with text they were not built against. Each of its 100 questions is the same kind of problem as one harder-level question, written a third time: new names, numbers, sizes and programs, and wording that follows neither earlier version.

Three authors wrote the questions while the tools were being reworked for the rewrites. They saw the question files of the two earlier levels and nothing of the engine. The people changing the engine did not see this set. A script recomputes every expected answer, by running the code or by enumerating the possibilities, and checks that each puzzle has one solution: `verify_code.py`, `verify_reasoning.py` and `verify_general.py`. The authors were AI agents working from a written brief. The canonical SHA-256 of the loaded cases is `0746252f04766570786768d80b99322e25e3cf99427e4a492d41ac92f9cc70a8`. Scoring and scheduling are the same as for the other levels.

These authors moved further from the earlier versions than the rewrite authors did. Nine code questions put the question after the program. Several reasoning questions set their data out as numbered lists or a timeline. Several general tasks give the data before the rules.

## First attempt

Both builds saw these questions for the first time. See the [paired export](first.jsonl).

| Work | 0.4.0 | 0.5.0 | Elapsed 0.4.0 | Elapsed 0.5.0 |
|---|---:|---:|---:|---:|
| Code | 6/40 | 6/40 | 77.341 s | 74.873 s |
| Reasoning | 0/40 | 1/40 | 57.781 s | 57.272 s |
| General | 0/20 | 0/20 | 69.377 s | 69.420 s |
| All | 6/100 | 7/100 | 204.499 s | 201.566 s |

Tools gave all seven correct replies of 0.5.0 and no wrong one. The model, Qwen2.5-Coder-0.5B-Instruct Q4_K_M with three threads, answered the other 93 and got none right. The candidate gained three answers and lost two: its stricter reader declines two plain Python programs that 0.4.0 ran. Nothing in those programs needs the sandbox's new rules, so both are over-cautious readings of the story around the code.

## What this says

The rewrites went from 32 to 100 because every tool family got a new reader. The same readers moved this level from 6 to 7. A reader built from two wordings of a problem recognizes those two, and not much else. The promise that held is the other one: on 100 questions it had never seen, the build gave no wrong answer.

Widening the readers again would pass this level and say little about a fourth wording. The open problem is reading free text onto the solvers that already exist. Two routes are listed under [next upgrades](../UPDATES.md#next-upgrades).

~~~sh
python3 -B evals/compare.py --suite restated --replay evals/restated/voiced.jsonl
python3 -B evals/compare.py --suite restated --replay evals/restated/first.jsonl
~~~

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
0a9802dd9b0fcb40fa316064c09e0551785c923c25147408c776493f2d8df974  0.4.0 as released (4327572)
e2c6066d95f4e302d8edffc0dd094f500778f1397ba0bf8f33e8d5caf69e6aad  0.5.0 (991cd08)
a2140ae3d51cda4e256f038e50eaa01b11a93d1386076fb3a52d2cb2cf396e8b  0.6.0
~~~
