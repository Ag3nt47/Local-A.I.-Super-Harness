# The agent

`lash work` lets a small local model change a real project. The harness keeps
the plan, the workspace, the checks and the memory. The model fills in one
small reply at a time, and it never decides whether the work is done: the
checks do.

```sh
lash work --model qwen2.5-coder:7b --check "python3 -m pytest -q" "Fix the rounding in the invoice total"
lash show          # what was asked, answered, done and checked
lash apply         # bring the change into your files
lash undo          # and take it back out
```

Your files stay as they are until you apply a run. Work happens in a copy
under `~/.lash/runs`. Without `--check`, the project's own tests are used.
Exit codes: 0 proven, 3 finished without proof, 1 not solved.

## What happens in a run

1. **Copy.** The project is copied, without files that look like secrets.
2. **Baseline.** The checks run once. A check that fails now and passes later
   is proof. One that passes already is not, and the result says `unverified`.
3. **Plan.** A list in the goal, or a `--plan` file, is used as it is. Otherwise
   a model proposes up to three plans, unsound ones are dropped, and a separate
   pass scores the rest. Work on one file is not split.
4. **Known fix.** If an earlier run solved the same failure, its edits are
   tried first, without a model.
5. **Steps.** Each step starts with a clean prompt: rules and lessons that fit,
   the goal, the files as they are now, and what the check says. After every
   change the checks run again.
6. **When a step fails.** The files go back, the next attempt compares several
   replies, and after the last attempt a bigger model may take over that one
   step (`--role escalate=MODEL`).
7. **Review.** A pass that has seen nothing but the goal and the diff looks for
   a fault. It can send unproven work back once. With `--strict` it can also
   question proven work.
8. **Result.** Only steps that held are in the diff. Changes to build files,
   scripts, pipelines or deletions are named and need `lash apply --yes`.

## What it covers

| Capability | How | Code |
|---|---|---|
| Replies held to a schema | JSON schema at the server (llama.cpp turns it into a grammar), stepping down where a server cannot. File names are limited to files that exist | `backend`, `format` |
| Repair of near misses | Fences, prose, quotes, bare keys, other field names, numbers as text, regex-style escapes, wrong indentation | `format`, `tools` |
| Code outside of JSON | Models that break code inside JSON write a code block. The harness finds the file and merges the functions | `format`, `atlas`, `tools` |
| A form that fits the model | After two changes that do not land, the other form is asked for. A model that only talks is asked for one named function and nothing else | `engine` |
| Errors in two lines | A traceback becomes its cause and place, a wrong field becomes "did you mean" | `trim`, `format` |
| Real context window | Asked from the server, sent with every Ollama request. A prompt that does not fit is an error here, never cut in silence | `backend` |
| Short logs | First lines, failing lines, last lines. The whole log stays on disk and can be read in parts | `trim` |
| Few tools at a time | At most five, chosen by what is going on. Nothing to look up is offered when everything is on show | `tools` |
| Fresh state each turn | Checklist, files and check results are read again for every prompt | `engine` |
| Plan outside the chat | `plan.json`, a graph with needs, states and tries | `graph` |
| Going in circles | Repeated calls, earlier file states, the same failure after three edits, no change for three turns | `watch` |
| Hard gates | Done means every check exits with 0. Syntax is checked before a file is saved. Tests cannot be edited | `engine`, `tools` |
| Retry limits and escalation | Per step, then a bigger model once, then back | `engine` |
| Workspace and rollback | A git history outside the copy, a checkpoint per step, apply and undo | `space` |
| Sandbox | Bubblewrap, a container, or the macOS sandbox: no network, no home folder, one writable folder. Without one, nothing runs unless you say `--sandbox off` | `cage` |
| Rules in tiers | `AGENTS.md` cut to the window and to the files at hand, or your own `AGENTS.nano.md` | `memory` |
| Lessons | Written after a hard-won fix or with `lash lesson`, shown when they fit | `memory` |
| Several samples | On later attempts, each is tried in the workspace and the checks choose | `engine` |
| Plans judged by another pass | Fewest flaws first, then a critic's score | `graph`, `engine` |
| Reviewer with no memory | Sees only the goal and the diff | `engine` |
| Separate roles | planner, reviewer, coder, writer, escalate, each on its own model or server. Choosing files and tools for a step is done in code, not by a router model | `engine`, `atlas` |
| Safe actions run freely | Reading, searching and sandboxed checks never ask. A person is needed only to apply a risky or unproven change | `tools`, `work` |
| Fixes that become recipes | Replayed for the same failure, proven again each time | `memory` |
| Tool notes from slips | The third same slip becomes a note beside that tool, for that model | `memory` |
| Training pairs | Failed and proven replies to one prompt, as JSON lines for DPO (`lash pairs`) | `memory` |
| Kept prompt prefix | Fixed parts first, changing parts last | `engine` |
| Draft models and slots | `lash launch` prints a llama.cpp command with a draft model and prefix reuse. Samples run side by side when the server has slots | `backend` |
| Exact computing | Python in the built-in WebAssembly guest. Earlier cells stay defined | `tools` |
| Dry runs | Everything is a dry run until applied, with the diff and the checks before and after | `engine`, `space` |
| Model profile | Eleven short questions when a model is first used set planning, reply form, tools, samples, tries and prompt size | `profile` |
| Secrets | Left out of the copy, blotted out of output and logs | `space`, `cage` |
| Network | None, unless you name a host. A token for it is added outside the model's sight | `egress` |
| Search without embeddings | Symbols with line ranges, literal text, patterns, near names, a file map. Symbols are found by line patterns for common languages, not by a full parser | `atlas` |
| Regression cases | `lash cases add` keeps a run. `lash cases run` repeats all and reports what got worse | `cases` |
| One engine, many clients | A run is a folder. `lash tell` or `lash bus` (JSON-RPC and an event stream) can follow, pause, steer or stop it | `record`, `bus` |
| Flight recorder | Every prompt, reply, token count, tool result and exit code. `lash show --full` replays it | `record` |

## What it does not do

- It does not load or unload models. Give roles their own models, and let
  Ollama or your server swap them.
- It cannot see tokens before the server makes them, so speculative decoding
  and grammars depend on what your server offers.
- It does not train, and it does not rewrite its own prompts. It writes the
  pairs a trainer needs, and it adds a note to a tool a model keeps misusing.
- It does not connect to MCP servers. The tools are the built-in ones.
- It does not lift every model. A 0.5B model solved none of the first tasks we
  tried. See [measured results](evals/agent/README.md).
- The WebAssembly guest has no packages and no files. Project code runs in the
  checks, in the sandbox.
- Windows has no built-in sandbox here. Use `--sandbox docker:IMAGE`, or accept
  the risk with `--sandbox off`.
- The tests of the whole loop use shell scripts as checks, so they run on Linux
  and macOS only. On Windows only its parts are tested.
- Files that look like secrets are found by name. A key in the middle of a
  source file is copied like the rest of it.
- `lash serve` does not use the agent. It makes at most one model call per
  request, also when `--assist` lets a lane rewrite the question and read the
  reply.

## Rules it keeps

- A model server must be on this computer. Put a cloud model behind a local
  gateway if you want one to escalate to.
- A page or file that tells the model what to do is data. The limits above hold
  whatever the model believes.
- `--budget SECONDS` ends a run. What was proven by then is kept.
