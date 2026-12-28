"""CRUXEval-O sample. The dataset is used only for evaluation."""
import ast
import hashlib
import json
import random
import re
from pathlib import Path

BLOB = "4d16f303dce8a83e9805b96f531acee38853c443"


def load(path, *, all_examples=False):
    # Tolerate a final newline added by text transport. Use a fixed dataset
    # and selection, even when some examples are outside of our grammar.
    raw = Path(path).read_bytes().replace(b"\r\n", b"\n").rstrip(b"\n")
    if hashlib.sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() != BLOB:
        raise ValueError("Expected the documented 800-problem CRUXEval file")
    rows = [json.loads(line) for line in raw.splitlines()]
    cases = []
    sample = random.Random(47).sample(range(800), 100)
    indices = sample + sorted(set(range(800)) - set(sample)) if all_examples else sample
    for i in indices:
        row = rows[i]
        if row["id"] != f"sample_{i}":
            raise ValueError("Unexpected sample order")
        prompt = (f"Python: What does f({row['input']}) return? Return only the Python literal.\n"
                  f"```python\n{row['code']}\n```")
        cases.append(dict(group="code", kind="literal", prompt=prompt, expect=row["output"], id=row["id"]))
    return cases


def literal(answer):
    # Never run generated code or the benchmark's reference functions here.
    # Restrict the size and nesting before reading any Python literal.
    if len(answer) > 2048 or len(re.findall(r"[\[({]", answer)) > 80:
        raise ValueError("Excessively large response")
    return ast.literal_eval(answer)


def same(a, b):
    if type(a) is not type(b):
        return False
    if isinstance(a, (list, tuple)):
        return len(a) == len(b) and all(same(i, j) for i, j in zip(a, b))
    if isinstance(a, dict):
        return len(a) == len(b) and all(any(same(x, y) and same(a[x], b[y]) for y in b) for x in a)
    if isinstance(a, set):
        return len(a) == len(b) and all(any(same(x, y) for y in b) for x in a)
    return a == b


def score(expected, answer):
    try:
        return same(literal(expected), literal(answer))
    except (SyntaxError, ValueError, TypeError, RecursionError, MemoryError, OverflowError):
        return False
