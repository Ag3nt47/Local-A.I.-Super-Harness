# Forge: long code and planning

**Open, at 0/100 for the tools.** SwitchBlade 0.6.2 answers none of these questions with its own tools, and gives no wrong answer. The hundred have not yet been measured with a model behind the tools.

The earlier levels ask short questions, in up to four wordings. This level asks for something else: working through a long program, or through a plan with many rules that limit each other.

| Group | Questions | What they ask |
|---|---:|---|
| Code | 60 | What a change to a long program does: interpreters, schedulers, caches, parsers, SQL and concurrent code in Python, JavaScript and SQL. The longest runs to 4,300 characters |
| Planning | 40 | Orders, schedules, releases and budgets where the rules interact. Most ask how many plans are allowed and for one of them |

Run it with `python3 evals/compare.py --suite forge`. Scoring is the same as for the other levels.

## Long projects

[`evals/agent/long`](../agent/long) belongs to the same level. It has ten small code bases, each with a request of 229 to 250 words and ten milestones. A reference solution changes 86 to 181 lines in five or more files. Each milestone has a visible test and a hidden program, and counts only when both pass. Run them with `python3 evals/agent/run.py harness --tasks evals/agent/long/alpha.json evals/agent/long/beta.json`.

## How it was made

AI agents wrote the questions from a written brief and saw nothing of the engine. `verify_code.py` runs every program, and `verify_planning.py` enumerates every allowed plan. `verify_alpha.py` and `verify_beta.py` in the long projects run each reference solution against its tests and hidden programs, and check that the starting code fails them. The canonical SHA-256 of the loaded questions is `302badda077e3f90f8bb5cddc3025ffa2998a5ac6055b80ad1cd9ffef1b81c8c`.

## The sealed half

A second set of the same size, made the same way, is kept apart. Nobody changing the engine or the agent reads it. It is measured once, when the work on the open half is done, and published then with whatever it shows. These are the SHA-256 of its files, so that it can be checked:

| File | SHA-256 |
|---|---|
| `alpha.json` | `37737f32138517e6194ea3e325c682bb345ba5ae7b9a627d8795e9b65d7260b8` |
| `beta.json` | `67384a119d5feaffd0017bde2a9ce54626d69e08dee3c1c7a760e13a7d855afc` |
| `code.json` | `feae184f202b057868e689b66b94280aeded575c3b34ed97de9dbd870fd575b5` |
| `planning.json` | `39483bc5e6cb903578d4f19c0455f5bd32ff346961f0dcf2903a2dc5116eed51` |
