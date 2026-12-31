# Trap questions

329 questions to which version 0.6.2 gave a wrong direct answer without asking a model. Twelve attackers searched every tool family for them with generated questions and small changes in wording ("except", a second condition, a correction), and separate checkers recomputed each answer. 235 have an accepted answer; to the other 94 the tools must decline.

The attackers tried about 890,000 questions and each reported at most 25, chosen to differ in cause. The numbers therefore say that such mistakes exist, not how common they are.

```sh
python3 -B evals/traps.py target/release/lash
```

The repairs were made with these questions in view, so a clean run only guards against a relapse.
