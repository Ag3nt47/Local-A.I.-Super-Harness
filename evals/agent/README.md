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

**The comparison is not finished, so there is no claim here yet that the agent makes a small model solve more.** The parts of the agent are covered by the Rust tests, which use scripted models. In first trials with real models under 200 seconds per task, Llama 3.2 3B solved one of four tasks and Qwen2.5-Coder 0.5B none of those tried. The plain loop has not been scored on the same tasks.
