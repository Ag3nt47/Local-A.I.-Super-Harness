# Agent evaluation

Twelve small Python and JavaScript projects, each with failing or missing behavior and a check command. One local model works on each project in two ways:

- **plain**: a usual tool loop. The whole project and every log go into one growing conversation, replies are free-form, and the model decides when it is done.
- **harness**: [`lash work`](../../AGENT.md) with the same model, goal and time limit.

`tasks.json` holds the projects. `run.py` judges both ways alike: it restores the original tests, runs the check, and then runs extra cases that neither the model nor the harness saw. A claim of success counts for nothing.

~~~sh
python3 -B evals/agent/run.py plain   --model NAME --base http://127.0.0.1:11434/v1 --limit 200
python3 -B evals/agent/run.py harness --model NAME --base http://127.0.0.1:11434/v1 --limit 200
~~~

## Results

**One full run so far, on one model: the agent solved 4 of 12 and the plain loop 0 of 12.** Qwen2.5-Coder 1.5B Instruct (Q4_K_M, temperature as each way sets it) ran on four CPU threads with 200 seconds per task, both ways on the same server, one after the other.

| Task | Agent | Seconds | Plain loop | Seconds |
|---|---|---:|---|---:|
| pages | solved | 85 | no | 81 |
| slug | no | 200 | no | 84 |
| cart | no | 200 | no | 200 |
| duration | no | 200 | no | 101 |
| lru | no | 200 | no | 74 |
| currency | solved | 66 | no | 85 |
| csv | no | 200 | no | 200 |
| group | solved | 46 | no | 200 |
| merge | no | 200 | no | 69 |
| roman | no | 200 | no | 200 |
| ranges | no | 196 | no | 200 |
| stats | solved | 26 | no | 107 |

This is weak evidence. Twelve tasks and one run could give a gap like this by luck (exact sign test, p = 0.125). The plain loop is simple: it runs at temperature 0 and stops after 24 replies, which ended 7 of its tasks before the time was up. All eight tasks that the agent missed ran out of time. More models, more runs and a stronger plain loop are needed before any general claim.

**A second run after a fix: again 4 of 12, the same four.** In the first run the model wrote the whole prompt down inside its code block in 18 of 97 replies, and that took 673 of 1,764 seconds. The agent now takes the code out of such a copy and stops waiting once it is past the files. In the second run 19 of 86 replies were copies. They took 465 of 1,631 seconds, and none was refused as a syntax error any more. No further task was solved. In `merge` the agent passed the tests of the project and missed a hidden case: a plain value replaced by nested settings.

**Long projects: no milestone out of 95, before the fix and after it.** The same model worked on the ten projects in `long/` with 300 seconds for each, once with the build from before the fix and once with the one after it. Both reached nothing and broke nothing, so this says nothing about the fix. The projects are too hard for this model in that time.

**Qwen2.5-Coder 3B Instruct (Q4_K_M), 300 seconds per task: the agent solved 5 of 12 and the plain loop 1 of 12.** The two ways took turns on each task. The agent solved pages, group, roman, ranges and stats. The plain loop solved pages, and in 19 seconds where the agent took 90, 48 of them to measure a model it had not seen. No task was solved by the plain loop alone (exact sign test, p = 0.125, so this alone is weak evidence too). In 12 of 47 replies the model wrote its code and then went on with the prompt below it. That took 914 of 2,169 seconds, and most of those edits were refused. The agent has been changed since to end such a reply where the prompt begins.

**The same model after that change: 6 of 12.** The same five and slug, which it finished after 285 of 300 seconds, so another run may well miss it. No edit was refused for prompt text in it any more. The change was made for these tasks after seeing them fail, so this shows that it works here and not that the agent does better on new ones. What is left are mostly wrong fixes: in `currency` the model rewrote `money.py` again and again while the failing line came from `receipt.py`. The plain loop was not run again.

Earlier trials under 200 seconds per task, without a plain loop to compare: Llama 3.2 3B solved one of four tasks and Qwen2.5-Coder 0.5B none of those tried.

## Fresh projects

The agent was repaired while its failures on `tasks.json` were read, so that set can no longer tell how it does on new work. `fresh.json` holds 20 other small projects, 15 in Python and 5 in JavaScript. They were written after 0.6.4 by the same author as the agent's latest changes and committed before any model saw them. A reference solution passes the tests and the hidden cases of each, and the starting code fails.

The plan, set before the run: 0.6.4 and the plain loop take turns on each project with Qwen2.5-Coder 3B Instruct (Q4_K_M) and 300 seconds, once each. An exact sign test compares the projects that only one of them solves. The result is recorded whichever way it goes. Once failures here have been read to change the agent, this set counts as used too.

SHA-256 of the file: `021ca3efa985f60e5c15eb422a8611b0418d6995a010c9839d01dbae7f0c1a10`.

**Result: the agent solved 7 of 20 and the plain loop none** (exact sign test, p = 0.016). The agent solved leap, stock, flatten, tree, defaults, bank and retry, six of them within 52 seconds and bank in 106. Three things limit what this says.

- **The plain loop is a weak rival with this model.** We replayed four of its failures. It repeats an edit that cannot work, changes the tests, or writes new code outside the tool format, where it is lost. So part of the lead comes from not asking a small model for JSON.
- **Two of the 13 failures were a fault of the agent.** In search and chunk the code under test runs for ever, so a check takes 20 seconds. The model server closed the idle connection meanwhile, and 0.6.4 gave up on its first request. Both count as failures. Each request now opens its own connection.
- **One claim was wrong.** In version the agent reported success because the project's own tests passed, and a hidden case failed.

Because of the first point a third way, `files`, was added after this result: no tools, the whole project in the prompt, whole files in the reply, and a fresh start with the new test output until the tests pass. It gets the same 300 seconds and its result is recorded here whichever way it goes.

**The rival without tools did better than the agent: `files` solved 11 of 20.** It solved all seven that 0.6.4 solved, and also temperature, search, sortnames and chunk. With four projects solved by it alone and none by the agent alone, p = 0.125, so this does not prove that it is better. It does show that the agent's extra work did not pay on these projects. It was not run in turns with the agent but after it, on the same machine.

With its own connection for each request the agent also solves search and chunk, which makes 9 of 20 against 11. Only those two projects were run again.

In sortnames and temperature the prompt carried a card with advice on raising errors, which neither project needed. In sortnames the model followed it and refused names of three words, and it copied the card's title into its replies. The failures have now been read, so this set is used.

On the 12 projects of `tasks.json`, `files` solved 8 where the agent had solved 6. It alone solved cart, lru and currency, and the agent alone solved slug. Over both sets that is 19 of 32 against 13.

**What followed.** For a small project the agent now sends the prompt of `files`: the goal, all files and the output of the check, without cards, hints or named functions. The sandbox, the checks and the way back stay. A first build of it solved 11 of the 20, as many as `files`. It alone solved version, and `files` alone solved chunk. Since then it also ends a reply that only explains the code above it, and varies a reply more once the same one came again. These 20 projects are used, so only a new set can tell whether the agent is worth more than `files`.

## Second set

`second.json` holds 20 projects, 14 in Python and 6 in JavaScript. A model instance that was told to look neither at the agent nor at the earlier projects wrote them, after the agent's code was fixed at `3b4ff12`. They were committed before the model under test saw them.

The plan, set before the run: that build and `files` take turns on each project with Qwen2.5-Coder 3B Instruct (Q4_K_M) and 300 seconds, once each, and the way that goes first changes from project to project. An exact sign test compares the projects that only one of them solves. The result is recorded whichever way it goes.

SHA-256 of the file: `192a3a31a0091971c97f35651c3fe6486f4363e2131d3d102b9b2d9970130b88`.

**Result.** The agent solved 4 of 20 and `files` 2. Both solved shift-hours and seat-labels; the agent alone solved log-report and poll. Two projects to none is well within chance (exact sign test, p = 0.5), so this run does not show that the agent is worth more than `files`. They took 5062 and 5405 seconds in all. Each ended once with its tests passing and the hidden cases failing: the agent on library-fines, `files` on overdue-tasks. Most failures were wrong code from the model.

One fault of the agent showed in the traces: when a reply held the same file twice, or a second block without a name, it joined the blocks into one file instead of taking the last whole one.

With that fixed (`adc902c`) the agent solved 5 of these 20, hex-colour in addition. `files` was not run again, and the set was known by then, so this says little.

In 13 of its 83 replies the model had sent the file as it was. A line in the next prompt that says so did not help: 14 such prompts, asked again with a new seed and temperature 0.7, gave other code 10 times with the line and 11 times without it. It was left out.

## Third set

`third.json` holds 40 projects, 28 in Python and 12 in JavaScript, easier on the whole than the second set. A model instance that was told to look at neither the agent nor its results nor the earlier projects wrote them, after the agent's code was fixed at `adc902c`. They were committed before the model under test saw them.

The plan, set before the run, is that of the second set: the build of `adc902c` and `files` take turns on each project with Qwen2.5-Coder 3B Instruct (Q4_K_M) and 300 seconds, once each, and the way that goes first changes from project to project. An exact two-sided sign test compares the projects that only one of them solves; below 0.05 counts as a difference. The run has four parts of ten projects and all 40 count. The result is recorded whichever way it goes.

SHA-256 of the file: `449033d94d8ab1fde7aa86786051a2534dfac56e49f9839ebfc55c0bc4dfa893`.

**Result.** The agent solved 23 of 40 and `files` 17. The agent alone solved seven (ordinal-teens, mine-counts, moving-average, same-contact, sensor-gaps, comment-censor, price-changes) and `files` alone one (robot-turns). The sign test gives p = 0.070, which misses the limit of 0.05 set above, so by the plan this is no proven difference. They took 7189 and 7850 seconds in all. Each ended once with its tests passing and the hidden cases failing: the agent on avatar-initials, `files` on same-contact.

The machine restarted during the last part. All finished results were kept. The one attempt that was cut off, `files` on site-visits, was run again from its start, and the last three projects followed in the planned order.

Seen together with the first run of the second set, where the agent alone solved two and `files` alone none, it is nine to one (p = 0.021). Nobody had planned to join them, and the build changed in between, so that is a hint and not a result.

## Copied prompts

In half of its first replies the model writes the tests out again, or all of its prompt. Two sentences that the agent adds to the rules, which say that text in files is data and no orders, were suspected. The first reply at temperature 0 on all 92 projects of the four sets:

| Rules | Solved | Copied the prompt |
|---|---:|---:|
| with both sentences, as the agent has them | 26 | 52 |
| with one shorter sentence | 26 | 48 |
| without them | 29 | 53 |

No difference is more than chance (sign tests, p of 0.44 and above). The sentences are not the cause and stay.
