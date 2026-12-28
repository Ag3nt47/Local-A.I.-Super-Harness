# Diagnosing the seven misses

The [first holdout](../HOLDOUT.md) became a development set when its misses were investigated. Do not use these twelve prompts as evidence of generalization.

## What the logs could tell us

The last twelve recorded requests align with the rows in the original test, after a warm-up. All twelve returned HTTP 200. The two direct calculations passed. All seven failures went to the model. The logs captured routes, timings and added context, but no prompt or response text. To inspect content we replayed the public questions on the published v0.1.1 Linux x64 executable with the same Qwen model. It reproduced exactly the same pass/fail pattern. The quoted outputs below are from that replay.

| Failure | Original route | Added characters | Original proxy time | v0.1.1 replay output | What changed |
|---|---|---:|---:|---|---|
| Python set | code | 102 | 813 ms | 1 | Trace the nested list, set and length operations to get 3. |
| JavaScript branch | code | 102 | 897 ms | 1 | Bind the argument, take the remainder and evaluate the branch to get 6. |
| Python fix | code | 102 | 1,395 ms | A fenced function containing the correct expression | Synthesize the requested expression alone from the parameter and operation. |
| Equal shares | reason | 94 | 459 ms | 1 | Check equal shares and whole items, then compute the remainder of 23 divided by 4. |
| Clock | pass | 0 | 220 ms | 14:00 | Add integer minutes and wrap at midnight, giving 10:30. |
| Alphabetizing | pass | 0 | 290 ms | kiwi, olive, grape | Validate the list and direction and compare all three words alphabetically. |
| Notes | summary | 101 | 895 ms | Anna | Match the requested action and object to the unique subject, Becky. |

The implementation hint about public APIs and boundary tests was irrelevant to output tracing. Removing it gave the right Python answer in a separate probe, but JavaScript still failed. With several alternative repair hints the model either repeated the faulty expression or supplied the whole function. The time and sort requests never got a hint. The notes request got a broad summary hint even though the user asked for a single name. These observations identify where the harness could help. They do not prove the cause of every model error.

## After the changes

The diagnostic replay passed 12/12 with the candidate. Ten requests finished locally, including all seven misses and one previously correct JSON transformation. The SQL and implication questions went to the model and both passed. The short-answer grammar is intentionally limited. For example, a change to the operation or an instruction to explain the answer can change the route. All code tracing uses a bounded grammar, with no language runtime or subprocess.

Both replays used Qwen2.5-Coder-0.5B-Instruct Q4_K_M, temperature zero and 64 maximum output tokens. Use [holdout.py](../holdout.py) to repeat this diagnostic. The larger comparison measures paired timings separately.
