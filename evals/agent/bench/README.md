# Bench for the agent loop

Tools that tell whether a change to `lash work` helped, broke something or did nothing. They need Python alone, and `compare.py`, `replay.py --ceiling` and some tests need a built `lash` (`cargo build`) and Node.js.

Use them in this order. An answer without a model beats one from a real model, and both beat one from the simulated model.

## audit.py: did the prompt hold what it must?

~~~sh
python3 -B evals/agent/bench/audit.py RUN/trace.jsonl --key evals/agent/long/alpha.json evals/agent/long/beta.json
~~~

Looks at the first prompt of each step: is the right rule there, whole and first; how many other rules are there; are the functions that must change on show whole and among those named; is what the step needs there; how much equals the front of the prompt before. It asks no model and assumes nothing about one. For the long projects "must change" is what the solution changes. Another way to pass may need less.

## replay.py: what does a real model do with a prompt?

~~~sh
python3 -B evals/agent/bench/replay.py RUN/trace.jsonl... --key evals/agent/long/alpha.json evals/agent/long/beta.json --model NAME --base URL --out endings.jsonl
python3 -B evals/agent/bench/replay.py --ceiling evals/agent/long/*.json --model NAME --base URL --out ceiling.jsonl
~~~

The first command compares three endings of the same prompts: the model chooses, up to three functions are named, or they are named and the first is repeated just above. With `--key` it names functions of the solution, so it measures obedience and not whether the harness names the right ones. The second command measures the highest rate the loop could hope for. It uses the solution, and each of its lines says so. `--dry` prints the prompts and sends nothing.

`--ceiling` leaves out steps for which the solution changes more than three functions. With the ten open projects 27 of 95 steps remain, and they are the easier ones. Replies are applied and judged by `lash work` in its sandbox, never on this computer directly, and the hidden program is never a file that a reply could reach.

Before it asks for a step it hands `lash` the solution's own files as a reply. If those do not pass, no reply could be scored fairly, so the step is left out and a line says so. When this was last run, that was one step: "unique ids and removal" of b-jobs. The reader of `lash` missed the method `pop(now, ready = () => true)` and kept the old one. That is repaired since, and this check has not been repeated. `--dry` does not make this check.

What passes is what `lash` can read as well as what the model can write. Several new files need a first line in each block that names the file, which the prompt asks for. Without it `lash` puts all of them into one file, and the reply fails.

## sim.py and compare.py: is the loop broken?

~~~sh
python3 -B evals/agent/bench/compare.py --calibrate
python3 -B evals/agent/bench/compare.py "OLD/lash" "NEW/lash --retry repair" --out runs.jsonl
~~~

`sim.py` is a server that behaves like a small model on the four projects of `projects.json`, which were invented for it. It only knows whether a file, a rule or a name is in the prompt. `compare.py` runs two builds or two sets of flags against it, with the same luck, over 18 settings. It says "better" only if every setting agrees.

**It is not fit to judge at present.** `--calibrate` compares the loop as it was before this bench (`--retry repair --without places,layout,gaps,stream`) with the traces of a 3B model. The three marks set in advance are met: 9.0 replies for each run (wanted 7 to 9), 167 of 308 later replies repeat an earlier one (wanted half), 313 of 359 begin at the top of the file. But the runs are not alike: the simulated ones spend 7.0 replies on each step they come to, the real ones 1.4. A real run gives each step a share of its seconds, and `--units` has no such share. With a trial build that had one, it was 1.8 replies for each step, but only 57 of 166 later replies repeated and a run took 9.2. The settings of the simulator were not changed to make this pass.

Two things about the check itself did change after its first run failed on repeats (32 of 90). Repeats are now counted by code, without a first line that only names the file: counted by raw text the real traces themselves have 2 of 10, by code 7 of 10. And the mark for replies on each step was added, because the other three missed that a run never left its first step. Without it the verdict would read "fit".

The simulated model must never be used

- to claim that a real model solves more, or how much;
- to show that a wording, a card or a runtime value helps, since it knows only whether something is there;
- to choose constants until its score rises;
- as a release gate;
- in README, AGENT.md, level tables or `update.json`.

Every line that `compare.py` and `sim.py` print starts with `SIMULATED`.

## Tests

`python3 -B -m unittest discover -s evals` proves that each step of `projects.json` can be solved alone and breaks nothing, and checks the tools with made-up traces and scripted servers.
