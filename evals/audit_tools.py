"""Check direct answers separately from coverage. Requires no model.

Run after building the CLI. Only pre-existing development suites are used.
A missing answer is an abstention and never earns credit. A wrong answer
prints the case ID and causes a failing exit code.
"""
import argparse
import json
from pathlib import Path
import subprocess

import compare


def audit(binary, folder):
    cases = compare.read_suite(folder)
    answered = 0
    failures = 0
    for case in cases:
        proc = subprocess.run(
            [str(binary), "--no-log", "inspect", "--", case["prompt"]],
            check=True, capture_output=True, encoding="utf-8", timeout=30,
        )
        plan = json.loads(proc.stdout)
        if plan["direct"] is None:
            continue
        answered += 1
        if not compare.score(case, plan["direct"]):
            failures += 1
            print(f"Miss {case['id']} ({plan['route']}) {plan['direct']!r}")
    return len(cases), answered, failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="Path to your trusted release build of lash")
    args = parser.parse_args()
    total = answers = mistakes = 0
    for name in ("original", "replication", "independent"):
        folder = compare.HERE if name == "original" else compare.HERE / name
        n, answered, failures = audit(args.binary.resolve(strict=True), folder)
        print(f"{name}  direct {answered}/{n}  wrong {failures}  deferred {n-answered}", flush=True)
        total += n
        answers += answered
        mistakes += failures
    print(f"All  direct {answers}/{total}  wrong {mistakes}  deferred {total-answers}")
    if mistakes or not answers:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
