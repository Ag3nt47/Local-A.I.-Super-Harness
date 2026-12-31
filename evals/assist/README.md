# Measuring the assisted answers

SwitchBlade can give its one model call a better job: remind the model of the reply form (`form`), show it what the question's own program gives (`own`, `gap`), or compute from what it writes (`word`, `sheet`). These scripts are built to show when that did **not** help. No result is recorded here yet: the scripts have only been tried with scripted servers.

| File | What it is |
|---|---|
| `rules.json` | The bars a lane must pass. Change them before the first run and never after it. Every run stores their digest, and a verdict is withheld when they changed |
| `pairs.json` | 100 generated pairs. Both questions of a pair show the same program. The first asks for its result as written. The second changes one number, operator or call, or asks for another value |
| `altered.py` | Writes the pairs from a fixed seed. CPython and Node compute the expected values |
| `probe.py` | Asks and stores the raw replies, then scores them |
| `replies.py` | Reads a reply to a shown result. It runs nothing that a model wrote |
| `relay_log.py` | Keeps every request and reply between SwitchBlade and the model server |
| `report.py` | Compares the arms and applies the rules |

Standard library only, Python 3.9 or later. Only addresses on this machine are accepted.

## In this order

Use a quiet machine: other work changes the times.

**1. The probe.** It needs a model server and no SwitchBlade. 601 requests for each model.

~~~sh
python3 -B evals/assist/probe.py run --cases evals/assist/pairs.json --base http://127.0.0.1:8080/v1 \
  --model MODEL --output small.jsonl
python3 -B evals/assist/report.py --cases evals/assist/pairs.json small.jsonl --lane own=own:plain
~~~

An interrupted run goes on when the same command is given again, with the same arms. Stop here if `own` is off: its wording does not work for this model.

**2. Fix the build, the prompts and `rules.json`.**

**3. Fresh questions through SwitchBlade.** People or agents who saw none of the designs write them. Start one server for each arm, all on one model server, each with its own log.

~~~sh
lash --assist off      --log off.log  serve --base http://127.0.0.1:8080/v1 --port 17984
lash --assist form     --log form.log serve --base http://127.0.0.1:8080/v1 --port 17985
lash --assist form,own --log own.log  serve --base http://127.0.0.1:8080/v1 --port 17986
python3 -B evals/assist/probe.py lanes --cases fresh.json --model MODEL --output fresh-small.jsonl \
  --arm off=http://127.0.0.1:17984/v1 --arm form=http://127.0.0.1:17985/v1 --arm own=http://127.0.0.1:17986/v1 \
  --log off=off.log --log form=form.log --log own=own.log
python3 -B evals/assist/report.py --cases fresh.json fresh-*.jsonl --lane own=own:off --lane gap=own:off
~~~

A case is `{"id", "prompt", "kind", "expect"}` with the kinds of `compare.py`. For `own`, add `"twin"` (true when the question changes the program) and `"given"` (what the program gives as written). A twin also names its `"change"`: `literal`, `operator`, `call`, or `asked` when it wants another value than the printed one, whatever else it changes. Better leave `asked` twins out here: the lane may show the very value they ask for, and then accepting it is right. Half of the questions that have these fields must be twins. Questions with a gap need neither field and can stand in the same file. Clue questions for `sheet` need a file of their own, because the rule counts how many of the questions asked were accepted.

**4. `form` on the fourth wording**, with three models: the same `lanes` command with `--suite fourth`, then

~~~sh
python3 -B evals/assist/report.py --suite fourth fourth-*.jsonl --lane form=form:off
~~~

**5. The experiments, apart.** `word` and `sheet` need more tokens. Give **every** arm `--tokens 320`, `off` included, and never put the result beside a run with 64 tokens. Do not use `--work-tokens` on the servers in these runs: it raises the limit of one arm only, and the run does not know. The report refuses to compare arms with different limits, and arms where a reply is longer than the limit of the run.

To keep the raw replies, put `relay_log.py` between SwitchBlade and the model server. A later reading of the replies can then be scored without asking again. It writes down questions and answers, so use it with benchmark questions only.

## What each number cannot show

- **The pairs** come from 24 program shapes and 24 fixed sentences. Their wording is more regular than people's, and pairs of one shape resemble each other, so the p value looks surer than it is. A failure here counts. A pass only admits the lane to fresh questions.
- **Accepted** says that the model settled for the shown value. On questions asked as written this is right without any understanding. Read it beside the twins and beside **always accept**, which needs no model.
- **Edits not judged** changed the program in a way that the generator did not foresee. Only the sandbox could tell what they give. They count as wrong. The report also says how many answers would be right if all of them were.
- **Pairs through SwitchBlade** measure something else than the probe: exact tools may answer many questions as written, and the lane may show the value that an `asked` twin wants in place of the printed one. Whether a value was accepted is therefore read from the model's own words. The value shown is known only when it was accepted. For the other `asked` twins the control is given as a range: "keep" must beat its upper end, and "off" is measured by its lower end. The report counts only the questions that reached the lane.
- **Without `--log`** the report cannot tell the lanes of one server apart. It then counts every answer that no tool gave.
- **Letters and yes or no** stand beside the score of guessing. Of four options, one guess in four is right.
- **The interval** of a share assumes separate questions. With few answers it is wide, and that is the result.
- **"No difference shown"** is not "no difference", and it is not a pass. Six gains without a loss are the least that the sign test calls significant.
- **Seconds** belong to one machine, one server and one model. Arms are interleaved, but a server that keeps read prompts can still favour a question it has partly seen.
- `fourth` and `forge` are development sets for this work: the designers read them.
- A computed or checked answer is never a tool's answer. Keep it out of the count of the tools and out of "none wrong".
