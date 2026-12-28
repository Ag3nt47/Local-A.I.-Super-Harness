# SwitchBlade on 12 additional tasks

Requested model `qwen`, temperature 0, up to 64 output tokens.
Times measure the entire non-streaming HTTP request in seconds. Each side gets one warm-up followed by one sample per task. The first side alternates between tasks. Server caches may affect results.

Checks compare short answers and formats, including JSON objects. Code is never run. A correct explanation outside the requested format can fail a check. The exact subset contains arithmetic, units and calendar tasks eligible for built-in shortcuts. This small sample cannot establish a general speedup or an improvement in the underlying model.

| Path | Tasks | Passed | Median (s) | Total (s) |
|---|---|---:|---:|---:|
| Direct | All | 3/12 | 0.888 | 13.903 |
| Harness | All | 5/12 | 0.672 | 8.900 |
| Direct | Exact | 0/2 | 2.762 | 5.524 |
| Harness | Exact | 2/2 | 0.001 | 0.001 |
| Direct | Other | 3/10 | 0.768 | 8.378 |
| Harness | Other | 3/10 | 0.762 | 8.899 |

| Task | Direct | Harness |
|---|---:|---:|
| Math / nesting | Fail 2.459s | Pass 0.001s |
| General / distance | Fail 3.065s | Pass 0.001s |
| Code / Python | Pass 0.751s | Fail 0.815s |
| Code / Javascript | Fail 0.677s | Fail 0.903s |
| Code / repair | Fail 0.579s | Fail 1.397s |
| Code / SQL | Pass 0.991s | Pass 0.709s |
| Logic / implication | Fail 0.623s | Pass 0.635s |
| Logic / remainder | Fail 0.492s | Fail 0.461s |
| Logic / time | Fail 0.786s | Fail 0.222s |
| General / JSON | Pass 1.092s | Pass 2.567s |
| General / sorting | Fail 1.272s | Fail 0.292s |
| General / notes | Fail 1.117s | Fail 0.897s |

## A second set of questions

These prompts were chosen after the router was frozen. This run used the same configuration as the [development comparison](BENCHMARK.md). On the ten tasks requiring model inference, each side passed three. The harness gained one logic answer and lost one Python answer. Both overall gains came from exact computation. Model-generated answers took about half a second longer in aggregate. These small samples show why you should measure the particular tasks you care about.

Reproduce with a running proxy and local server. Replace MODEL with the served model ID.

~~~sh
python3 holdout.py --model MODEL --direct http://127.0.0.1:11434/v1 --harness http://127.0.0.1:17982/v1 --output my-holdout.md
~~~
