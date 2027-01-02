# The fifth wording, now opened

100 questions (40 code, 40 reasoning, 20 general) written to test how the exact tools cope with wording that nobody tuned them on. Their text was kept locked until the final run. These are the SHA-256 digests of the files, recorded before any change to the engine that they judged; the files here match them:

| File | SHA-256 |
|---|---|
| `code.json` | `e2327a98786d90d7c686dec2a8d3e671985b560833af9e808aad456b43a44a86` |
| `general.json` | `0a3f053317269fd87e940b8b70473442c577067f2c78a83e8858892c6c640344` |
| `reasoning.json` | `baa1e5b147db218851053e8f693c0c70003f6b9ef208ef654cadaa802b30d8e4` |

**Who wrote them.** A separate model agent, from a brief and the text of two earlier wordings. It did not see the engine. Another agent wrote 100 more questions from the same brief, and those are the ones the tools may learn from. Both agents run on the same model as the one that works on the engine, so the set is unseen but not independent.

**The rule.** The questions are run by script and only counts are looked at until the work on the wording is finished. The files are then published here with the final result, whatever it is.

## Result

The target was at least half answered with almost none wrong. **It was missed by a wide margin.**

| `lash engine`, no model | Right | Wrong | Declined |
|---|---:|---:|---:|
| 0.6.5 | 22 | 1 | 77 |
| Final run, commit `457a318` | 23 | 1 | 76 |

By group, the final run answers 14 of 40 code questions, 9 of 40 reasoning questions (1 of them wrong) and 1 of 20 general ones. 0.6.5 answers 13, 9 and 1. On the 100 questions the tools could learn from, the same work went from 19 to 27, so most of that gain did not carry over.

**The wrong answer** is `reason-z26`: "There are 15 chocolates in a box: 6 milk, 4 caramel and 5 truffle." The tool took the 15 for a fourth type. 0.6.5 makes the same mistake. It was fixed after the final run, which makes it 24 right and none wrong, but that is a repair of a question already seen and not a test result.

## What did not work

Three larger sets of readers for puzzles, schedules and tables were written from the learning questions and not merged. The table readers answered 20 of the 20 general questions they had learned from, 1 of 20 in the [fourth wording](../fourth/README.md), and none of 100 in other voices. Neither the current tools nor the builds tried with the puzzle and schedule readers answered any of 120 unseen puzzles in other voices.

## A pilot of another way

A local model (Qwen2.5-Coder-3B-Instruct, Q4_K_M) was given 40 puzzles in new wording, one of each kind, once each in three ways:

| Way | Right | Wrong | No answer | Time each |
|---|---:|---:|---:|---:|
| Answers directly | 0 | 40 | 0 | 12.5 s |
| Works step by step, then answers | 1 | 17 | 22 | 68.0 s |
| Writes a program, which the sandbox runs | 8 | 13 | 19 | 33.4 s |

Programs beat direct answers, but most were wrong about the puzzle, so their output cannot be trusted as the tools' answers are. Of the 19 without an answer, none was right in ordinary Python either, so the sandbox cost nothing here. Step by step is undersold: 20 of its 40 replies hit the 500-token limit.

~~~sh
python3 -B evals/fifth/verify_code.py
~~~
