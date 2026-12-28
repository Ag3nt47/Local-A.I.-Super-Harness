"""Compare a local chat server with the same model behind SwitchBlade. Python 3.9+."""

import argparse
import json
import re
import statistics
import time
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import ProxyHandler, Request, build_opener

# Label, prompt, checker. No model-generated code is ever run.
CASES = [
    ("Math / orders", "Calculate 17 * (24 - 9) + 13", r"268(?:\.0+)?"),
    ("Math / discount", "What is 17.5% of 360?", r"63(?:\.0+)?"),
    ("Math / time", "Convert 2.5 hours to minutes", r"150(?:\.0+)?(?:\s*(?:min|minutes))?"),
    ("Logic / capacity", "A van takes 8 boxes per trip. How many trips at minimum "
     "to move 37 boxes? Reply with just the number.", r"5"),
    ("Logic / ordering", "Schedule these tasks. Build must finish before Test. Ship must follow Test. "
     "List the three steps in order, separated by commas. No explanation.", r"build,\s*test,\s*ship"),
    ("Logic / implication", "Logic puzzle. All cedars are trees. Some trees are tall. "
     "Does it necessarily follow that some cedars are tall? Reply only yes or no.", r"no"),
    ("Code / trace", "What does this Python code print? Reply with the output only.\n"
     "xs = [2, 3, 5, 7]\nprint(sum(xs[1::2]))", r"10"),
    ("Code / fix", "Python bug: 'if x in xs: xs.remove(x)' deletes the first matching item. "
     "Which method removes by index instead? Reply with the method name only.", r"(?:xs\.)?pop(?:\(\))?"),
    ("Code / SQL", "Write a SQL query to count all rows in the table orders. "
     "Use COUNT(*) and no aliases. Return only the SQL.",
     r'select\s+count\s*\(\s*\*\s*\)\s+from\s+orders\s*;?'),
    ("General / extraction", "Ticket R-125 supersedes R-120. R-123 is unrelated. "
     "Return just the ID of the superseded ticket.", r"R-120"),
    ("General / structure", "Rewrite 'item: pen, quantity: 4' as a JSON object. "
     "Use a number for quantity. Output only JSON.", {"item": "pen", "quantity": 4}),
    ("General / calendar", "How many days between 2024-02-28 and 2024-03-01?", r"2(?:\s+days)?"),
]

# Separate built-in calculator coverage from tasks that need a model.
EXACT = {"Math / orders", "Math / discount", "Math / time", "General / calendar"}
TOKENS = 64
# Do not route loopback traffic through an environment-configured web proxy.
HTTP = build_opener(ProxyHandler({}))


def check(text, expected):
    text = text.strip()
    fence = re.fullmatch(r"```\w*\s*\n(.*?)\n?```", text, re.S)
    if fence:
        text = fence.group(1).strip()
    if isinstance(expected, dict):
        try:
            return json.loads(text) == expected
        except (ValueError, RecursionError):
            return False
    text = text.removesuffix(".").strip("`")
    return re.fullmatch(expected, text, re.I) is not None


def ask(base, model, prompt):
    body = json.dumps({
        "model": model, "temperature": 0, "max_tokens": TOKENS, "stream": False,
        "messages": [{"role": "user", "content": prompt}],
    }).encode()
    request = Request(base.rstrip("/") + "/chat/completions", body, {"Content-Type": "application/json"})
    start = time.perf_counter()
    try:
        with HTTP.open(request, timeout=120) as response:
            data = json.load(response)
        reply = data["choices"][0]["message"]["content"]
        if not isinstance(reply, str):
            raise ValueError("expected a text completion")
    except HTTPError as error:
        raise SystemExit(f"{base} returned HTTP {error.code} for {model}. Check the URL and model ID.") from error
    except (OSError, URLError, KeyError, IndexError, TypeError, ValueError) as error:
        raise SystemExit(f"Failed to query {base}: {error}") from error
    return reply, time.perf_counter() - start


def run(model, endpoints):
    for _, base in endpoints:
        ask(base, model, "Reply only OK.")
    results = {name: [] for name, _ in endpoints}
    for i, (label, prompt, expected) in enumerate(CASES):
        # Alternate which side goes first to share cache and ordering effects.
        print(f"[{i + 1}/{len(CASES)}] {label}", flush=True)
        for name, base in (endpoints if i % 2 == 0 else reversed(endpoints)):
            reply, elapsed = ask(base, model, prompt)
            results[name].append((check(reply, expected), elapsed))
    return results


def report(model, results):
    lines = [
        "# SwitchBlade comparison", "",
        f"Requested model `{model}`, temperature 0, up to {TOKENS} output tokens.",
        "Times measure the entire non-streaming HTTP request in seconds. Each side gets one "
        "warm-up followed by one sample per task. The first side alternates between tasks. "
        "Server caches may affect results.", "",
        "Checks compare short answers and formats, including JSON objects. Code is never run. "
        "A correct explanation outside the requested format can fail a check. "
        "The exact subset contains arithmetic, units and calendar tasks eligible for built-in "
        "shortcuts. This small sample cannot establish a general speedup "
        "or an improvement in the underlying model.", "",
        "| Path | Tasks | Passed | Median (s) | Total (s) |", "|---|---|---:|---:|---:|",
    ]
    for group, exact in [("All", None), ("Exact", True), ("Other", False)]:
        for name, rows in results.items():
            subset = [row for row, (label, _, _) in zip(rows, CASES)
                      if exact is None or (label in EXACT) == exact]
            times = [t for _, t in subset]
            lines.append(f"| {name} | {group} | {sum(ok for ok, _ in subset)}/{len(subset)} "
                         f"| {statistics.median(times):.3f} | {sum(times):.3f} |")
    lines.extend(["", "| Task | " + " | ".join(results) + " |", "|---|" + "---:|" * len(results)])
    for i, (label, _, _) in enumerate(CASES):
        cells = [f"{'Pass' if rows[i][0] else 'Fail'} {rows[i][1]:.3f}s" for rows in results.values()]
        lines.append(f"| {label} | " + " | ".join(cells) + " |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True, help="Model ID accepted by both servers")
    parser.add_argument("--direct", default="http://127.0.0.1:11434/v1", help="Upstream OpenAI-compatible base URL")
    parser.add_argument("--harness", help="Harness /v1 URL. Omit to measure the upstream server alone.")
    parser.add_argument("--output", type=Path, default=Path("BENCHMARK.md"))
    args = parser.parse_args()
    endpoints = [("Direct", args.direct)]
    if args.harness:
        endpoints.append(("Harness", args.harness))
    markdown = report(args.model, run(args.model, endpoints))
    args.output.write_text(markdown, encoding="utf-8")
    print(markdown)


if __name__ == "__main__":
    main()
