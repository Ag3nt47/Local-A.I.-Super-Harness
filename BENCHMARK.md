# Local harness comparison

Requested model `qwen`, temperature 0, up to 64 output tokens.
Times measure the entire non-streaming HTTP request in seconds. Each side gets one warm-up followed by one sample per task. The first side alternates between tasks. Server caches may affect results.

Checks compare short answers and formats, including JSON objects. Code is never run. A correct explanation outside the requested format can fail a check. The exact subset contains arithmetic, units and calendar tasks eligible for built-in shortcuts. This small sample cannot establish a general speedup or an improvement in the underlying model.

| Path | Tasks | Passed | Median (s) | Total (s) |
|---|---|---:|---:|---:|
| Direct | All | 2/12 | 2.000 | 34.530 |
| Harness | All | 9/12 | 1.017 | 12.175 |
| Direct | Exact | 0/4 | 6.179 | 22.874 |
| Harness | Exact | 4/4 | 0.004 | 0.013 |
| Direct | Other | 2/8 | 1.347 | 11.656 |
| Harness | Other | 5/8 | 1.397 | 12.162 |

| Task | Direct | Harness |
|---|---:|---:|
| Math / orders | Fail 3.598s | Pass 0.003s |
| Math / discount | Fail 6.470s | Pass 0.005s |
| Math / time | Fail 5.888s | Pass 0.001s |
| Logic / capacity | Fail 1.063s | Fail 1.136s |
| Logic / ordering | Fail 2.349s | Fail 1.878s |
| Logic / implication | Fail 1.742s | Pass 1.476s |
| Code / trace | Fail 2.258s | Pass 3.316s |
| Code / fix | Fail 1.203s | Pass 1.317s |
| Code / SQL | Pass 1.446s | Pass 1.513s |
| General / extraction | Fail 0.347s | Fail 0.898s |
| General / structure | Pass 1.248s | Pass 0.626s |
| General / calendar | Fail 6.918s | Pass 0.005s |

## Test environment and limits

The qwen alias served Qwen2.5-Coder-0.5B-Instruct Q4_K_M via llama-cpp-python 0.3.38 on a shared Linux CPU (three threads, 4096-token context). SwitchBlade ran in release mode with default hints, no project and local metrics enabled. These are development checks. During development a generic rewrite hint caused the JSON check to fail, so explicit JSON-only requests now skip that hint. These prompts are not a held-out evaluation.

The biggest time saving came from avoiding four calls. Generated answers alone took slightly longer overall, with cache and host load affecting individual timings. This test checks short answers, not repository-scale fixes. Never extrapolate the ratio to another workload.
