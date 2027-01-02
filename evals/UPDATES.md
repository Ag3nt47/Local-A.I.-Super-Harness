# Update scorecard

Each SwitchBlade update aims to solve **50% more tasks correctly** while taking **50% less total time** than its predecessor on the same work and hardware. The scorecard checks these goals independently. One can pass while the other misses.

## Current candidate

SwitchBlade 0.6.5 repairs the agent and leaves the exact tools as they were in 0.6.4. The baseline is still [0.5.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/991cd087966b2e946c1c43da90bf6050bdf1478f). The [manifest](update.json) records the source trees.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Third wording](restated/README.md) | 7 → 100 | Met | 194.224 → 0.744 | −99.6% | Met |
| [Rewritten level](rewrites/README.md) | 100 → 100 | Maintained | 0.377 → 0.540 | +43.3% | Missed |
| [Harder level](crucible/README.md) | 100 → 100 | Maintained | 0.509 → 0.657 | +29.1% | Missed |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.213 → 0.259 | +21.6% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.165 → 0.186 | +12.4% | Missed |

The full Python sample passed 800/800 in 1.372 seconds. The audit of 300 earlier prompts kept 52 correct direct answers with none wrong. Of the 329 [trap questions](traps/README.md) this build answers none wrongly, gets 23 right and leaves 306 to the model. The fourth wording was not measured again.

**Repairs to `lash work`.**

- It no longer gives up when a check takes so long that the model server closes the idle connection.
- When a reply holds a draft and a final version of a file, it takes the final one. Both used to be saved, one below the other. Tests, commands and logs beside the code no longer end up in the file.
- For a small project it now shows the model the goal, all files and the test output, and asks for whole files. `--without whole` brings the former prompt back.

**What this is worth.** With a 3B model, 0.6.4 solved 7 of 20 fresh projects where a simple loop without tools solved 11. On a new set of 40 projects that neither had seen, the repaired agent solved 23 and the loop 17. The agent alone solved seven and the loop alone one (p = 0.07), which misses the limit of 0.05 set before the run. [All runs](agent/README.md) are recorded.

### Misread questions

SwitchBlade 0.6.4 misreads fewer questions and stays perfect on the completed levels. The baseline is still [0.5.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/991cd087966b2e946c1c43da90bf6050bdf1478f).

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Third wording](restated/README.md) | 7 → 100 | Met | 201.186 → 0.842 | −99.6% | Met |
| [Rewritten level](rewrites/README.md) | 100 → 100 | Maintained | 0.427 → 0.585 | +37.1% | Missed |
| [Harder level](crucible/README.md) | 100 → 100 | Maintained | 0.573 → 0.734 | +28.1% | Missed |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.228 → 0.272 | +19.3% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.171 → 0.194 | +12.9% | Missed |

The full Python sample passed 800/800 in 1.377 seconds. The audit of 300 earlier prompts kept 52 correct direct answers with none wrong. The fourth wording was not measured again with a model. The tools still answer 17 of its 100 questions, none wrongly.

**Misread questions.** Of the 329 [trap questions](traps/README.md), 0.6.3 answered 139 wrongly. This build answers none wrongly, gets 23 right and leaves 306 to the model. The rules were written with these questions in view, so this says little about new ones.

**The first run of this candidate failed.** It scored 798 on the full Python sample. The closer checks of the Python sandbox turned two good programs away, one with `del` in a loop over `enumerate` and one with `.format(**values)`. Both causes were repaired and every suite was run again. The table shows the second run.

**The agent.** `lash work` no longer saves a file cut in half when its text holds a code block, as 0.6.3 could do with a README. It also handles replies in which a small model copies the prompt. It has now been [measured with real models](agent/README.md) on 12 small projects. On ten longer projects with a 1.5B model, neither the agent nor the plain loop reached any of the 95 milestones.

### Time limit repair

SwitchBlade 0.6.3 repairs a serious fault of 0.6.0 to 0.6.2 and stays perfect on the completed levels. The baseline is still [0.5.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/991cd087966b2e946c1c43da90bf6050bdf1478f). The [manifest](update.json) records the source trees.

**The fault.** When a check of `lash work` ran past its time limit on Linux, it was stopped with `kill -9 -PID`. The `kill` program of many Linux systems reads that as process -1, every process it may stop, if the number begins with 1. This ended whole CI machines. The group is now ended with a system call, and a test proves that a bystander survives. macOS and Windows were not affected in our checks.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Third wording](restated/README.md) | 7 → 100 | Met | 234.235 → 0.853 | −99.6% | Met |
| [Rewritten level](rewrites/README.md) | 100 → 100 | Maintained | 0.503 → 0.648 | +28.7% | Missed |
| [Harder level](crucible/README.md) | 100 → 100 | Maintained | 0.647 → 0.800 | +23.7% | Missed |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.243 → 0.275 | +12.8% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.193 → 0.185 | −4.2% | Missed |

The full Python sample passed 800/800 in 1.290 seconds. The audit of 300 earlier prompts kept 52 correct direct answers with none wrong. The fourth wording was not measured again. Of the 329 [trap questions](traps/README.md) that 0.6.2 is known to misread, this build still answers 139 wrongly. It declines 181 and gets 9 right.

**The first run of this candidate failed.** It scored 98 on the mixed tasks, because new checks against misread questions turned two good ones away. One took the verb "apply" for an adverb, the other did not see that "the full loop" is the loop trail. Both causes were repaired and every suite was run again. The table shows the second run.

New since 0.6.2 are assisted answers, an MCP server (`lash mcp`) and a rework of the agent for long coding work. The agent has not yet been measured again with real models.

### Embedded engine

SwitchBlade 0.6.2 keeps every answer of 0.6.0. Together with 0.6.1 it changes how the engine is delivered. The baseline is still [0.5.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/991cd087966b2e946c1c43da90bf6050bdf1478f), so this is a repeat of the 0.6.0 measurement on the new build and not a further gain. Its exports remain as `engine.jsonl` and `engine-full.jsonl`.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Third wording](restated/README.md) | 7 → 100 | Met | 218.503 → 0.870 | −99.6% | Met |
| [Rewritten level](rewrites/README.md) | 100 → 100 | Maintained | 0.531 → 0.725 | +36.6% | Missed |
| [Harder level](crucible/README.md) | 100 → 100 | Maintained | 0.621 → 0.784 | +26.2% | Missed |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.264 → 0.308 | +16.5% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.207 → 0.188 | −9.4% | Missed |

The full Python sample passed 800/800 in 1.272 seconds. The fourth wording was not measured again.

- **An app can embed the question engine alone.** `default-features = false` leaves out the command line, server, agent and network libraries. Consilium uses it that way.
- **JSON answers keep their field order in every host.** Up to 0.6.0 the order depended on an option of serde_json. Without that option, 13 engine tests failed.
- **`lash update`** finds and installs the newest release. CI starts from an installed 0.4.0 on all five platforms.
- **`lash engine`** answers questions from another program, one JSON object per line. Consilium uses it to run a newer release than the one built into it.

The two builds ran in turn on a shared CPU that was slower during this run than during the last one. Only the change against the baseline is comparable.

### Third-wording engine

[SwitchBlade 0.6.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/69cb147) passes the [third wording](restated/README.md), keeps every answer on the five completed workloads and adds [an agent that works on a project](../AGENT.md). The baseline is [0.5.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/991cd087966b2e946c1c43da90bf6050bdf1478f).

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Third wording](restated/README.md) | 7 → 100 | Met | 205.372 → 0.816 | −99.6% | Met |
| [Rewritten level](rewrites/README.md) | 100 → 100 | Maintained | 0.435 → 0.591 | +35.7% | Missed |
| [Harder level](crucible/README.md) | 100 → 100 | Maintained | 0.556 → 0.680 | +22.4% | Missed |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.221 → 0.277 | +25.3% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.179 → 0.182 | +1.5% | Missed |
| [Fourth wording](fourth/README.md), first sight | 2 → 18 | Met | 203.638 → 179.299 | −12.0% | Missed |

The full Python sample passed 800/800 in 1.120 seconds. Tools gave every reply on the five completed workloads, with none wrong and no model fallback. The audit of 300 earlier prompts went from 48 to 52 correct direct answers with none wrong.

**Read the third wording as a development result, and the fourth as the measure.** The tools find quantities, roles and rules by clause, and now account for every sentence. That moved first-sight coverage from 1 of 100 to 17. It is the first round in which a reader carried over to new authors to a useful degree, mostly for code questions. General tasks did not move: 0 of 20.

**Added sentences.** We inserted sentences that change a task, such as "count each of them twice", into questions the tools answer. The first code reader of this round answered 2,025 of 3,552 such questions as if the sentence were not there. The final one answers none of 3,168. The other families answer none of 3,575, apart from ten where the sentence fell inside a letter template and was rightly copied.

**Costs.**

- Questions 0.5.0 already knew take one to two milliseconds longer.
- The strict code reader declines some ordinary remarks around a program that a looser one would accept.
- The record-sheet tools now decline some table shapes they used to read: extra text columns, tables without a flag column, and prices split over two columns.
- The server holds 152 MB at rest, up from 146 MB. Without lighter text patterns it would be about 200 MB.

**Speed work in this round.** The Python guest runs about 15% faster through link-time optimization. Text patterns are compiled for plain ASCII and in full only when needed. Long word lists are indexed, which took 38% off the time for the slowest table questions we profiled.

**The readiness check passed for this build.** It treated the third wording as the level being completed: 100/100 and at most half the baseline's time. Completed levels must keep every pass.

### Rewritten-level engine

[SwitchBlade 0.5.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/991cd087966b2e946c1c43da90bf6050bdf1478f) passes the [rewritten level](rewrites/README.md) and keeps every answer on the four completed workloads. The baseline is 0.4.0 as released. 

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Rewritten level](rewrites/README.md) | 32 → 100 | Met | 126.506 → 0.493 | −99.6% | Met |
| [Harder level](crucible/README.md) | 100 → 100 | Maintained | 0.451 → 0.524 | +16.1% | Missed |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.196 → 0.201 | +2.4% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.152 → 0.159 | +4.8% | Missed |
| [Third wording](restated/README.md), first sight | 6 → 7 | Missed | 204.499 → 201.566 | −1.4% | Missed |

The full Python sample passed 800/800 in 1.178 seconds. On the rewritten level the candidate gained 68 answers and lost none. Tools gave all 100 replies there and all 300 on the three paired completed workloads, with none wrong and no model fallback. The audit of 300 earlier prompts went from 45 to 48 correct direct answers with none wrong.

**Read the rewritten level as a development result, and the third wording as the measure.** Every tool family got a new reader for this round, built with the rewrites in view. While that work went on, other authors wrote each question a third time, and their text was kept from the people changing the engine. On it the candidate answers 7 of 100 against 6 for 0.4.0, with no wrong answer. Hand-built readers now cover two wordings of each problem and still decline nearly everything a new author writes.

**Wrong answers closed.** The work found answers 0.4.0 could get wrong on questions outside the stored sets. A printed Python set came out in the guest's order, which is not CPython's. A question about a program "with the 6 replaced by 7" was answered for the unchanged program. A sequence question's stated count was ignored. A missing guest feature could be swallowed by `except Exception` and answered as if handled. All of these now decline.

**Costs.** The harder level got 16% slower, because two readers now run on some questions, and the other completed workloads 2% and 5% slower. The server holds about 146 MB at rest, up from 124 MB. The engine source grew from about 46,000 to about 71,000 lines.

**The readiness check passed for this build.** The check then treated the rewritten level as the one being completed: it must score 100/100 and take at most half the baseline's time. Completed levels must keep every pass.

### Harder-level engine

[SwitchBlade 0.4.0](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/432757210b1f30f58a1b3e764422bf0c73feb05a) passes the [harder level](crucible/README.md) and keeps every answer on the three completed workloads. The [baseline](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/c52ea42a126be6ff112bc6bb2b7b36aba4093f84) was the widened engine described below. The [manifest](update.json) records their different source trees.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Harder level](crucible/README.md) | 29 → 100 | Met | 134.377 → 0.522 | −99.6% | Met |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.189 → 0.198 | +4.7% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.152 → 0.164 | +8.1% | Missed |
| [Rewritten level](rewrites/README.md) | 18 → 32 | Met | 149.103 → 123.798 | −17.0% | Missed |

The full Python sample passed 800/800 in 1.202 seconds. The rewritten level was measured one commit earlier, before a change that only affects test builds. On the harder level the candidate gained 71 answers and lost none. Tools gave all 100 replies there and all 200 on the two paired completed workloads, with none wrong and no model fallback. The audit of 300 earlier prompts went from 39 to 45 correct direct answers with none wrong.

**Read the harder level as a development result.** Its seven new tool families were written against those 100 questions. The [rewritten level](rewrites/README.md) asks the same kinds of question in other authors' words: the build that passes the harder level answered 22 of 100 with tools at first sight, and 31 after one change to how program questions are read. None of those answers was wrong. The tools decline what they do not recognize, and they recognize little outside the wording they were built from.

The two completed workloads got 5% and 8% slower. The Python guest is larger and adds about 0.1 ms to a Python question. The server holds about 126 MB at rest, up from 80 MB.

**The readiness check passed for this build.** The check then treated the harder level as the current one: it must score 100/100 and take at most half the baseline's time. Completed levels must keep every pass and no longer carry a time target of their own. It was later published as v0.4.0.

### Widened engine

The [widened engine](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/c52ea42a126be6ff112bc6bb2b7b36aba4093f84) keeps every answer on the three completed workloads and opens a [harder level](crucible/README.md). The [baseline](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/6aab4e94357812d2bc86f8172364b0b875c34a2a) was the prepared engine described below. The [manifest](update.json) records their different source trees.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Harder level](crucible/README.md) | 5 → 29 | Met | 171.996 → 130.948 | −23.9% | Missed |
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.204 → 0.198 | −2.6% | Missed |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.155 → 0.154 | −0.2% | Missed |

The full Python sample passed 800/800 in 0.989 seconds. Replies on the mixed tasks and the Python sample were identical between the two builds, with no model fallback. On the harder level the candidate gained 24 answers and lost none. Its tools gave 27 direct answers, all correct. The audit of 300 earlier prompts went from 34 to 39 correct direct answers with none wrong.

**The readiness check held this build.** This round added capability and no speed, so the mixed workload did not get 50% faster, and the harder level is far from complete. Both conditions keep the level open under [the project rules](../llms.txt). The shared machine was slower during this session, which is why the baseline's own times differ from the table below.

### Prepared engine

The [prepared engine](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/6aab4e94357812d2bc86f8172364b0b875c34a2a) kept every answer and met the time goal on both paired workloads. Its [baseline](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/e69b3a4) was the revised engine described further down. Its exports remain as `prepared.jsonl` and `prepared-full.jsonl`.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Mixed tasks](gauntlet/README.md) | 100 → 100 | Maintained | 0.374 → 0.165 | −55.9% | Met |
| [Python sample](crux/README.md) | 100 → 100 | Maintained | 0.292 → 0.111 | −62.2% | Met |

Both comparisons used Qwen2.5-Coder-0.5B-Instruct Q4_K_M on the same shared Linux CPU with three model threads. Both builds answered all 200 paired questions locally, with identical replies and routes. On the mixed run the median fell from 1.2 ms to 0.7 ms and p95 from 13.8 ms to 6.5 ms. Within it, code tasks took 58.0% less time, reasoning 49.0% less and general tasks 41.5% less, so two of the three groups missed the goal by themselves.

The separate full sample passed 800/800 in 0.835 seconds. The baseline took [1.815 seconds](crux/prepared-baseline-full.jsonl) on the same machine and gave the same 800 replies. Two more candidate runs, alternated with baseline runs, took 0.804 and 0.970 seconds, a reduction of 46% to 56%.

The time came from prepared guests, a Python guest built for speed, candidate programs checked in parallel and text patterns compiled ahead of the first question. See [the guest notes](../python-vm/README.md#prepared-instances). The server holds about 83 MB at rest and 107 MB after the mixed workload. The build before it started at 6 MB and reached 68 MB.

### Preceding candidate

The [revised engine](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/9abaab85f1347cfdf5b65c245225a3975e283435) was measured against [an earlier 0.3.0 build](https://github.com/Ag3nt47/Local-A.I.-Super-Harness/commit/04139d215c043eeaf5d9471ce3cfb48d085241bb). Its exports remain as `revised.jsonl` and `revised-full.jsonl`.

| Paired development run | Correct | Quality goal | Total seconds | Time change | Time goal |
|---|---:|---|---:|---:|---|
| [Mixed tasks](gauntlet/README.md#preceding-result) | 16 → 100 | Met | 117.162 → 0.727 | −99.4% | Met |
| [Python sample](crux/README.md#preceding-retest) | 100 → 100 | Maintained | 0.299 → 0.340 | +14.0% | Missed |

That mixed run gained 84 answers and lost zero. Its full sample passed 800/800 in 2.317 seconds.

## What the harness is for

A harness earns the name when the whole system is more reliable than the model inside it. These are the properties each update is judged against, with what this candidate did about them.

| Property | State |
|---|---|
| Exact tools answer what can be computed, and the model is the fallback | In place on the completed levels, where all 1,200 questions are answered locally. On the fourth wording tools answer 17 of 100 |
| A tool defers when it is unsure | Partly. The completed levels, 300 earlier prompts and 100 questions seen for the first time had no wrong direct answer, but a targeted search found [329 questions](traps/README.md) that 0.6.2 answers wrongly. They are now a permanent test |
| Untrusted code runs only in a bounded guest that cannot see the host or an earlier question | In place |
| At most one model call per chat request | In place and unchanged. `lash work` calls a model more often, within limits |
| The harness adds little time and is ready before the first question | In place, though reading costs one to two milliseconds more than before |
| Every claim comes from a frozen, paired and repeatable measurement | In place. This candidate adds a fourth wording |
| Coverage grows on unseen prompts, not just known ones | Improved from 1 to 17 of 100, and still the main gap |
| The harness helps whichever model sits behind it | Measured for three models in [the comparison](../README.md#three-models-with-and-without-the-harness) |
| A small model can do real work because the harness supplies plan, memory, proof and limits | New. [AGENT.md](../AGENT.md) lists each capability with its code and what is missing. [The evaluation](agent/README.md) says how far it carries |

## Next upgrades

1. **General tasks in free wording.** None of the 20 fourth-wording questions about small records is answered. Each family still names the layouts it knows. The route still untried is one model call that turns the question into the form a solver takes, checked against the text before it is trusted.
2. **The agent on small models.** Its limits and proofs hold with any model, but the share of tasks solved depends on the model. Next are more tasks, more models of 7B to 14B, and learning from the failures in [its evaluation](agent/README.md).
3. **One reading layer.** Seven families carry seven readers with their own word lists. A shared layer would make each new wording cheaper and each fix apply everywhere.
4. **Reading time.** One to two milliseconds per question went into the stricter checks. They still run many text patterns per sentence.
5. **JavaScript start-up.** About 2.7 ms of every JavaScript question is the engine starting. A snapshot of a started engine needs a rebuild of that guest.
6. **Agent gaps.** No MCP client, symbols by line patterns instead of a parser, and no built-in sandbox on Windows.

Done in this round: the third wording, a check of every sentence, lighter patterns, a faster Python guest, and the agent.

## Reading the two goals

- Relative gain divides the change in correct answers by the previous number correct. Going from 20 correct to 30 on 100 fixed tasks meets the quality goal at +50%. At 67 or more correct, a 50% increase would exceed 100. In that range the scorecard checks whether the remaining errors fell by at least half. At 100 correct, the next goal is to keep all 100 correct.
- A zero baseline has no defined relative gain. Report the absolute scores. A shorter response that misses the answer still counts as a miss.
- Going from 120 seconds to 60 across the same tasks meets the time goal. Median and p95 refer to complete requests. They expose changes hidden by total time.
- Read each workload separately. Review all regressions and every local miss. A high rate of correct local answers can still leave many questions for the model. A specialized tool can save model calls without increasing token throughput.

## Repeat on every candidate

1. Build both versions in release mode. Use one local model server, a fresh log for each proxy and the same inference options. Start both proxies as described in [the comparison instructions](RESULTS.md#reproduce). Point the old version to port 17982 and the candidate to 17984 in the example below.
2. Run the paired command on each suite. Use a different output name each time. For an additional raw-model path, remove `--skip-raw` and specify `--direct` with the upstream base URL. The runner prints the two targets, per-category timings, gains, regressions and incorrect direct answers for every paired comparison.
3. Check earlier development cases with `python3 evals/audit_tools.py target/release/lash`. This counts coverage and fails on wrong direct answers or no coverage. It does not count a fallback as a solved task.
4. Store the synthetic results under each suite directory. In `evals/update.json`, set `candidate` to the measured Cargo package version, `previous` to its baseline version and `runs` to an array of objects with `suite`, `file` (relative to that suite) and `label`. From the clean commit used to build the candidate, run `git rev-parse HEAD:src HEAD:Cargo.toml HEAD:Cargo.lock` and record the three IDs as `src_tree`, `cargo_toml` and `cargo_lock` in that order. When comparing development builds with the same version, record the baseline’s full `git rev-parse HEAD:src` as `previous_src_tree`. Identical source trees are rejected. Include fresh questions separately when investigating generalization. Preserve older measurements under distinct names.
5. Run `python3 evals/scorecard.py`. Linux x64 CI rechecks every saved grade and appends the report to the Actions summary without loading a model. A missing manifest produces an unmeasured warning. Changed or uncommitted build inputs, a mismatched version or missing revision IDs mark the evidence historical. An incomplete run or incorrect saved grade fails verification. The scorecard reports both targets. Run the separate readiness check below to enforce the timing requirement.

~~~sh
python3 evals/compare.py --skip-raw --model MODEL --suite gauntlet --previous http://127.0.0.1:17982/v1 --previous-log previous.jsonl --current http://127.0.0.1:17984/v1 --current-log current.jsonl --output multi-step.jsonl
python3 evals/compare.py --skip-raw --model MODEL --suite crux --previous http://127.0.0.1:17982/v1 --previous-log previous.jsonl --current http://127.0.0.1:17984/v1 --current-log current.jsonl --output python.jsonl
~~~

Each scored response is flushed to a diagnostic file such as `multi-step.jsonl.partial`. If the run stops early or the metrics join fails, inspect this file and choose a new output name when retrying. Replay rejects these checkpoints even if all answers arrived. After successful verification the runner writes the final export and removes the checkpoint. Both files contain model answers. Request IDs stay in memory for matching the proxy logs and are omitted from both files.

Public Python output prediction uses a custom protocol on [CRUXEval](crux/README.md). The [multi-step suite](gauntlet/README.md) includes programming, reasoning and general tasks. Neither is a measure of all model capabilities.

## Release readiness

Before publishing a new version, run `python3 -B evals/advance.py` from the repository root. The candidate must answer every question correctly on each workload, including every request forwarded to the model. Total elapsed time on the current level must also be at most half the paired baseline. A completed level met that target when it was current and must now keep every pass. The scorecard tracks the other improvement targets separately.

| Workload | Required candidate score | Saved evidence |
|---|---:|---|
| Paired third wording, the level being completed | 100/100 and at most half the time | One `restated` entry in `runs` |
| Paired rewritten tasks | 100/100 | One `rewrites` entry in `runs` |
| Paired harder tasks | 100/100 | One `crucible` entry in `runs` |
| Paired multi-step tasks | 100/100 | One `gauntlet` entry in `runs` |
| Paired CRUXEval sample | 100/100 | One `crux` entry in `runs` |
| Full CRUXEval at the candidate endpoint | 800/800 | Top-level `full_crux` filename under `evals/crux/` |

The full run repeats the 100 paired Python questions, so these checks cover 1,200 distinct tasks. Use the [full evaluation instructions](crux/README.md#method-and-reproduction) to obtain a separate export. For example, save it as `evals/crux/full.jsonl` and set `"full_crux": "full.jsonl"` in `evals/update.json`. Each paired run needs a complete Previous baseline and may include a complete Raw baseline. Only candidate scores must reach 100%.

The check verifies the build revisions and frozen questions, then regrades the saved answers offline. Stale evidence, missing or duplicate records, unfinished checkpoints, non-boolean grades and disagreements with the checkers all hold publication. A perfect score applies only to the measured workloads.

Branches and pull requests use `--report-only` to show release holds in the Actions summary. Tag builds use strict mode. A hold fails the build required by the publishing job. The rule applies to tags that include this workflow.
