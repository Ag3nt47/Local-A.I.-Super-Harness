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

Earlier trials under 200 seconds per task, without a plain loop to compare: Llama 3.2 3B solved one of four tasks and Qwen2.5-Coder 0.5B none of those tried.
