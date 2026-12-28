"""Retest the original sample and evaluate the remaining CRUXEval output tasks.

Run one endpoint. No reference solution or model output is executed by this
Python client. The local SwitchBlade endpoint may use its isolated guest.
"""
import argparse
import json
import statistics
from pathlib import Path

import compare
import crux


def report(rows, cases):
    if len(rows) != len(cases):
        raise ValueError("Incomplete record")
    for r, case in zip(rows, cases):
        if r["id"] != case["id"] or r["passed"] != compare.score(case, r["answer"]):
            raise ValueError("Mismatched sample or incorrect score")
    print("| Subset | Correct | Local | Local correct | Model correct | Median | Total |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for name, block in (("Development sample", rows[:100]), ("Remaining functions", rows[100:]), ("All", rows)):
        direct = [r for r in block if r["stage"] == "direct"]
        times = [r["seconds"] for r in block]
        total = sum(r["passed"] for r in block)
        local = sum(r["passed"] for r in direct)
        direct_score = f"{local}/{len(direct)}" if direct else "—"
        model_count = len(block) - len(direct)
        model_score = f"{total-local}/{model_count}" if model_count else "—"
        print(f"| {name} | {total}/{len(block)} | {len(direct)} | {direct_score} | "
              f"{model_score} | {1000*statistics.median(times):.2f} ms | {sum(times):.3f} s |")
    print("Local misses", [r["id"] for r in rows if not r["passed"] and r["stage"] == "direct"])
    print("Model misses", [r["id"] for r in rows if not r["passed"] and r["stage"] != "direct"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--current", default="http://127.0.0.1:17982/v1")
    parser.add_argument("--model")
    parser.add_argument("--log", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--replay", type=Path)
    args = parser.parse_args()
    cases = crux.load(compare.HERE / "crux" / "cruxeval.jsonl", all_examples=True)
    if args.replay:
        rows = [json.loads(s) for s in args.replay.read_text(encoding="utf-8").splitlines()]
    else:
        if not args.model or not args.log or not args.output:
            parser.error("Provide --model, --log and --output for a new evaluation")
        rows = []
        with args.output.open("x", encoding="utf-8") as out:
            compare.ask(args.current, args.model, "Reply only OK.")
            for case in cases:
                row = compare.ask(args.current, args.model, case["prompt"])
                row.update(path="SwitchBlade", id=case["id"], passed=compare.score(case, row["answer"]))
                rows.append(row)
                if len(rows) % 100 == 0:
                    print(len(rows), "complete", flush=True)
            compare.attach_metrics(rows, "SwitchBlade", args.log)
            for row in rows:
                del row["request"]
                out.write(json.dumps(row, ensure_ascii=False) + "\n")
    report(rows, cases)


if __name__ == "__main__":
    main()
