"""Measure local models alone and behind SwitchBlade, then chart the change.

    models.py alone   NAME SUITE --model ID [--direct URL]
    models.py harness NAME SUITE --model ID [--current URL]
    models.py chart

`alone` sends every question of a suite straight to the model server.
`harness` sends the same questions to a SwitchBlade server that uses the same
model for whatever its tools decline. Both use the request and the grader of
compare.py. Each run is saved as evals/models/NAME-SUITE-{alone,harness}.jsonl
and is never overwritten. `chart` re-grades the saved replies and prints a
Markdown table.
"""
import argparse
import json
from pathlib import Path

import compare

HERE = Path(__file__).parent
SUITES = {"crucible": "Harder tasks", "gauntlet": "Mixed tasks", "crux": "Python functions",
          "rewrites": "Rewritten harder tasks", "restated": "Restated harder tasks",
          "fourth": "Fourth wording"}


def collect(base, model, suite, output):
    if output.exists():
        raise FileExistsError(output)
    cases = compare.read_suite(HERE / suite)
    compare.ask(base, model, "Reply only OK.")
    # An interrupted run continues from the replies it already saved.
    partial = output.with_name(output.name + ".partial")
    done = set()
    if partial.exists():
        done = {json.loads(line)["id"] for line in partial.read_text(encoding="utf-8").splitlines()}
    with partial.open("a", encoding="utf-8") as out:
        for n, case in enumerate(cases, 1):
            if case["id"] in done:
                continue
            row = compare.ask(base, model, case["prompt"])
            row.pop("request", None)
            row.update(id=case["id"], passed=compare.score(case, row["answer"]))
            out.write(json.dumps(row, ensure_ascii=False) + "\n")
            out.flush()
            if n % 20 == 0:
                print(f"{n}/{len(cases)} requests complete", flush=True)
    partial.rename(output)


def grade(path, suite):
    """Correct replies and seconds for one saved run, graded again from the text."""
    cases = {c["id"]: c for c in compare.read_suite(HERE / suite)}
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    if sorted(r["id"] for r in rows) != sorted(cases):
        raise ValueError(f"{path.name} does not cover the suite exactly once")
    return sum(compare.score(cases[r["id"]], r["answer"]) for r in rows), sum(r["seconds"] for r in rows)


def change(alone, harness):
    """Gain in correct replies as a percentage of the model's own score."""
    if alone == 0:
        return "from 0" if harness else "0%"
    return f"{(harness - alone) / alone * 100:+,.0f}%"


def chart(folder, labels):
    lines = ["| Model | Test | Alone | With SwitchBlade | Change | Seconds alone | Seconds with |",
             "|---|---|---:|---:|---:|---:|---:|"]
    for name, label in labels.items():
        totals = [0, 0, 0, 0.0, 0.0]
        for suite, title in SUITES.items():
            pair = [folder / f"{name}-{suite}-{kind}.jsonl" for kind in ("alone", "harness")]
            if not all(p.exists() for p in pair):
                continue
            (a, ta), (h, th) = (grade(p, suite) for p in pair)
            size = len(compare.read_suite(HERE / suite))
            lines.append(f"| {label} | {title} | {a}/{size} | {h}/{size} | {change(a, h)} | {ta:,.1f} | {th:,.1f} |")
            totals = [totals[0] + a, totals[1] + h, totals[2] + size, totals[3] + ta, totals[4] + th]
        if totals[2]:
            a, h, size, ta, th = totals
            lines.append(f"| **{label}** | **All {size}** | **{a}/{size}** | **{h}/{size}** | **{change(a, h)}** | **{ta:,.1f}** | **{th:,.1f}** |")
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    for kind, flag, default in (("alone", "--direct", "http://127.0.0.1:11434/v1"),
                                ("harness", "--current", "http://127.0.0.1:17982/v1")):
        run = sub.add_parser(kind)
        run.add_argument("name")
        run.add_argument("suite", choices=tuple(SUITES))
        run.add_argument("--model", required=True)
        run.add_argument(flag, dest="base", default=default)
    sub.add_parser("chart")
    args = parser.parse_args()
    folder = HERE / "models"
    if args.command == "chart":
        labels = json.loads((folder / "models.json").read_text(encoding="utf-8"))
        print(chart(folder, labels))
    else:
        collect(args.base, args.model, args.suite, folder / f"{args.name}-{args.suite}-{args.command}.jsonl")


if __name__ == "__main__":
    main()
