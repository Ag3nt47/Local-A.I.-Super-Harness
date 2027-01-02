# The fifth wording, kept locked

100 questions (40 code, 40 reasoning, 20 general) written to test how the exact tools cope with wording that nobody tuned them on. Their text is not published yet. These are the SHA-256 digests of the files, recorded before any change to the engine that they will judge:

| File | SHA-256 |
|---|---|
| `code.json` | `e2327a98786d90d7c686dec2a8d3e671985b560833af9e808aad456b43a44a86` |
| `general.json` | `0a3f053317269fd87e940b8b70473442c577067f2c78a83e8858892c6c640344` |
| `reasoning.json` | `baa1e5b147db218851053e8f693c0c70003f6b9ef208ef654cadaa802b30d8e4` |

**Who wrote them.** A separate model agent, from a brief and the text of two earlier wordings. It did not see the engine. Another agent wrote 100 more questions from the same brief, and those are the ones the tools may learn from. Both agents run on the same model as the one that works on the engine, so the set is unseen but not independent.

**The rule.** The questions are run by script and only counts are looked at until the work on the wording is finished. The files are then published here with the final result, whatever it is.

| `lash engine`, no model | Right | Wrong | Declined |
|---|---:|---:|---:|
| 0.6.5 | 22 | 1 | 77 |

By group, 0.6.5 answers 13 of 40 code questions, 9 of 40 reasoning questions (1 of them wrong) and 1 of 20 general ones.
