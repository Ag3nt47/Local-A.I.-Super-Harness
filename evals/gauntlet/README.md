# Harder tasks

This suite has 40 code questions, 40 reasoning problems and 20 general tasks. Three authors worked independently of the implementation. We locked the questions before engine changes and before measuring the answers. The only information given to the developers was the broad categories. Use the same scoring and interleaved scheduling as in [the 0.2.0 comparison](../RESULTS.md), with the version immediately preceding the new candidate as Previous.

For a separate public test use the [CRUXEval dataset](https://github.com/facebookresearch/cruxeval/blob/main/data/cruxeval.jsonl), Git blob 4d16f303dce8a83e9805b96f531acee38853c443. Select 100 of its 800 Python output problems with Python random.Random(47).sample(range(800), 100). Provide the function and ask what the supplied call returns, as a Python literal. Compare the value with the recorded output without executing the generated answer. This is a custom protocol on a sample, unsuitable for leaderboard comparisons.
