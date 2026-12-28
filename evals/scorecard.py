"""Show the two 50% goals on matched requests and label old release evidence."""
import argparse
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys


def metric(before, after, *, ceiling=None):
    if before == 0:
        return "no baseline"
    if ceiling is not None:
        if before == ceiling:
            return "maintained" if after == before else "regressed"
        if 3 * before > 2 * ceiling:
            return "errors halved" if 2 * (ceiling - after) <= ceiling - before else "errors not halved"
        return "met" if 2 * after >= 3 * before else "miss"
    return "met" if 2 * after <= before else "miss"


def seconds(items, kind):
    values = sorted(row["seconds"] for row in items)
    if not all(math.isfinite(v) and v > 0 for v in values):
        raise ValueError("Durations must be finite and positive")
    if kind == "median":
        return statistics.median(values)
    if kind == "p95":
        return values[math.ceil(.95 * len(values)) - 1]
    return math.fsum(values)


def report(rows, cases):
    prev = {row["id"]: row for row in rows if row["path"] == "Previous"}
    curr = {row["id"]: row for row in rows if row["path"] == "SwitchBlade"}
    if not prev:
        return "No previous version measured. Both update targets are unscored."
    if prev.keys() != curr.keys() or curr.keys() != {c["id"] for c in cases}:
        raise ValueError("Update targets require identical task IDs")
    result = [
        "### Update targets",
        "",
        "Compare the same tasks against the previous harness. Aim for 50% more correct answers and 50% less total time. "
        "Above two-thirds correct, halve the remaining errors. At full accuracy, keep every answer correct.",
        "",
        "| Tasks | Correct | Relative gain | Quality goal | Time (s) | Time change | Time goal | Median change | P95 change |",
        "|---|---:|---:|---|---:|---:|---|---:|---:|",
    ]
    groups = {"All": list(curr)}
    for group in sorted({case["group"] for case in cases}):
        ids = [case["id"] for case in cases if case["group"] == group]
        if len(ids) < len(cases):
            groups[group.title()] = ids
    for name, ids in groups.items():
        a, b = [prev[i] for i in ids], [curr[i] for i in ids]
        p, q = sum(x["passed"] for x in a), sum(x["passed"] for x in b)
        old, new = seconds(a, "total"), seconds(b, "total")

        def change(key):
            return f"{seconds(b, key)/seconds(a, key)-1:+.1%}"

        gain = f"{(q-p)/p:+.1%}" if p else "undefined"
        result.append(f"| {name} ({len(ids)}) | {p} → {q} | {gain} | {metric(p,q,ceiling=len(ids))} | "
                      f"{old:.3f} → {new:.3f} | {change('total')} | {metric(old,new)} | "
                      f"{change('median')} | {change('p95')} |")
    regressions = [i for i in curr if prev[i]["passed"] and not curr[i]["passed"]]
    gains = [i for i in curr if not prev[i]["passed"] and curr[i]["passed"]]
    result.extend(["", f"Paired changes include {len(gains)} gain{'s' if len(gains) != 1 else ''} "
                       f"and {len(regressions)} regression{'s' if len(regressions) != 1 else ''}."])
    if regressions:
        result.append("Regressed IDs include " + ", ".join(regressions) + ".")
    if all("stage" in r for r in curr.values()):
        direct = [r for r in curr.values() if r["stage"] == "direct"]
        wrong = [r["id"] for r in direct if not r["passed"]]
        result.append(f"Local tools answered {len(direct)} of {len(curr)}. They missed {len(wrong)}.")
        if wrong:
            result.append("Review incorrect local answers " + ", ".join(wrong) + ".")
    else:
        result.append("Direct answer quality unavailable. Capture proxy metrics on the next run.")
    return "\n".join(result)


def historical_reasons(data, root):
    """Identify stale or unverified measurements without suppressing old scores."""
    fields = {"src_tree": "src", "cargo_toml": "Cargo.toml", "cargo_lock": "Cargo.lock"}
    refs = [f"HEAD:{name}" for name in fields.values()]
    ids = subprocess.check_output(["git", "rev-parse", *refs], cwd=root, text=True).splitlines()
    if len(ids) != len(fields):
        raise ValueError("Could not identify every build input")
    reasons = []
    for (field, name), current in zip(fields.items(), ids):
        if not data.get(field):
            reasons.append(f"missing {name} revision")
        elif data[field] != current:
            reasons.append(f"{name} changed")
    # Read this project's plain [package] version on supported Python 3.9+.
    manifest = (root / "Cargo.toml").read_text(encoding="utf-8")
    package = manifest.partition("[package]")[2].split("\n[", 1)[0]
    version = re.search(r'(?m)^version\s*=\s*"([^"]+)"', package)
    if not version or data["candidate"].removeprefix("v") != version[1]:
        reasons.append("candidate version differs from Cargo.toml")
    dirty = subprocess.check_output(["git", "status", "--porcelain", "--", *fields.values()],
                                    cwd=root, text=True)
    if dirty.strip():
        reasons.append("uncommitted build inputs")
    return reasons


def warn(text):
    print(f"**{text}**\n")
    if os.environ.get("GITHUB_ACTIONS") == "true":
        print(f"::warning::{text}", file=sys.stderr)


def main():
    import compare

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--evidence", type=Path, help="Defaults to evals/update.json")
    args = parser.parse_args()
    evidence = args.evidence or compare.HERE / "update.json"
    if args.evidence is None and not evidence.exists():
        print("## SwitchBlade update targets\n")
        warn("Unmeasured update. No evals/update.json was supplied for the two 50% targets.")
        return
    folder = evidence.resolve().parent
    data = json.loads(evidence.read_text(encoding="utf-8"))
    if not data["runs"]:
        raise ValueError("No scored runs supplied")
    candidate, previous = data["candidate"], data["previous"]
    if data.get("previous_src_tree"):
        candidate += f" (source {data['src_tree'][:8]})"
        previous += f" (source {data['previous_src_tree'][:8]})"
    print(f"## SwitchBlade {candidate} compared with {previous}\n")
    reasons = historical_reasons(data, compare.HERE.parent)
    if reasons:
        warn("Historical measurement (" + ", ".join(reasons) + "). Rerun before claiming a new result.")
    else:
        print("The recorded version, source tree and Cargo files match this checkout. "
              "This report replays saved responses.\n")
    for item in data["runs"]:
        root = folder / item["suite"]
        rows = [json.loads(s) for s in (root / item["file"]).read_text(encoding="utf-8").splitlines()]
        if not {"Previous", "SwitchBlade"} <= {r["path"] for r in rows}:
            raise ValueError("Release evidence requires both Previous and SwitchBlade")
        # Verify each saved grade against the frozen checker before crediting it.
        compare.report(rows, root)
        print(f"### {item['label']}\n")
        print(report(rows, compare.read_suite(root)), "\n")


if __name__ == "__main__":
    main()
