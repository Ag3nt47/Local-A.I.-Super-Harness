# Three models, with and without the harness

This folder holds the replies behind [the comparison in the README](../../README.md#three-models-with-and-without-the-harness).

## Method

- **Alone.** Every question of a test goes straight to the model server.
- **With SwitchBlade.** The same questions go to a SwitchBlade 0.6.0 server whose upstream is that model server. SwitchBlade makes zero or one model call per question.
- **Same request and grader as every other evaluation here.** `compare.py` sends one user message with temperature 0 and at most 64 new tokens, and grades the reply against the stored answer. A reply that is cut off, or that explains instead of answering, is wrong.
- **Served by** llama-cpp-python on a shared four-core Linux CPU, three threads, context 4096, one model loaded at a time.
- **Change** is the gain in correct answers divided by the model's own score. With a score of zero it has no value and the table says "from 0".

`NAME-TEST-alone.jsonl` and `NAME-TEST-harness.jsonl` hold one reply per question. The harness runs here are from 0.6.0. Earlier ones are kept in [`0.5.0/`](0.5.0), which scored 7 or 8 on the restated test, and [`0.4.0/`](0.4.0), which scored 32 or 33 on the rewritten test. The alone runs do not depend on the harness version and were not repeated. `models.py chart` grades them again from the reply text and prints the table.

~~~sh
python3 -B evals/models.py alone   qwen crucible --model qwen --direct  http://127.0.0.1:11434/v1
python3 -B evals/models.py harness qwen crucible --model qwen --current http://127.0.0.1:17982/v1
python3 -B evals/models.py chart
~~~

## Limits

- All five tests are development sets. Their tools were built with those questions in view, so the harness column is 100 for any model and says nothing about the model.
- What the harness adds on new text is measured by the [fourth wording](../fourth/README.md), so far with the 0.5B model only: 18 of 100, 17 of them from tools.
- Times were taken while other work ran on the machine. Read them as rough.
- Three small models on five tests are not a ranking of those models.

~~~text
1d9614638d18024d0fbb36575a15f1302a3adf044df10345688ec4f6e1c4ff32  qwen   Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF
8a83c7fb9049a9b2e92266fa7ad04933bb53aa1e85136b7b30f1b8000ff2edef  phi    Phi-3-mini-4k-instruct Q4 GGUF
6c1a2b41161032677be168d354123594c0e6e67d2b9227c84f296ad037c728ff  llama  Llama-3.2-3B-Instruct Q4_K_M GGUF
a2140ae3d51cda4e256f038e50eaa01b11a93d1386076fb3a52d2cb2cf396e8b  SwitchBlade 0.6.0 Linux x64
e2c6066d95f4e302d8edffc0dd094f500778f1397ba0bf8f33e8d5caf69e6aad  SwitchBlade 0.5.0 Linux x64 (991cd08), for the runs in 0.5.0/
0a9802dd9b0fcb40fa316064c09e0551785c923c25147408c776493f2d8df974  SwitchBlade 0.4.0 Linux x64 (4327572), for the runs in 0.4.0/
~~~
