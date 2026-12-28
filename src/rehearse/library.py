import json
import re
from collections import Counter, defaultdict, deque
from functools import reduce

text = "The quick brown fox, the lazy dog; 42 cats & 7.5 birds"
words = re.findall(r"[a-z]+", text.lower())
counts = Counter(words)
groups = defaultdict(list)
for w in words:
    groups[len(w)].append(w)
queue = deque([1, 2, 3])
queue.appendleft(0)
queue.append(queue.popleft())
print(counts.most_common(2), sorted(groups.items())[:2], list(queue))
print(reduce(lambda a, b: a * b, [1, 2, 3, 4]), re.sub(r"\d+", "#", text), re.split(r"[,;]\s*", text)[1])
print(re.match(r"(\w+) (\w+)", text).groups(), bool(re.search(r"cat$", text)), json.dumps({"a": [1, None]}), json.loads('{"k": [1.5, true]}'))
