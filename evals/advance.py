"""Require perfect results on every level and half the elapsed time on the current one."""
import argparse
from contextlib import redirect_stdout
import hashlib
from io import StringIO
import json
import re
from pathlib import Path
import subprocess

import compare
import crux
import crux_check
import scorecard


# Pin the loaded cases, including order, IDs, prompts, grading modes and expected
# answers. Canonical JSON ignores line endings and object key order.
FROZEN = {
    "gauntlet": "27399c80863bf90cef2a700f0e5523056da836b5371dec81d6f1769a41cdc642",
    "crux": "fd1d67f7f067281126732075305c6513aa3103d45128daf4b81687cdafff4f3a",
    "full_crux": "13e0ccac96917553e06f10deb0315d7b4e53b0383d231b6e396a8b66bc76f219",
    "crucible": "3b15bc40d9ca7e2d8c0d1e9c6c78f314e0fae2407f88b9d6d9fd8885a1afd5f5",
    "rewrites": "4727747bb97ff47666dc32faf6986ba43c64b6a4050655c52349d74d889354ed",
    "restated": "0746252f04766570786768d80b99322e25e3cf99427e4a492d41ac92f9cc70a8",
}
# The level being worked on carries the time target. Completed levels met
# theirs when they were current and must keep every pass.
LEVEL = "restated"
PAIRED = {"gauntlet", "crux", "crucible", "rewrites", "restated"}


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("Duplicate JSON field in evidence")
        result[key] = value
    return result


def load_rows(folder, filename):
    path = folder / filename
    if (path.name != filename or "\\" in filename or path.suffix != ".jsonl"
            or folder.is_symlink() or path.is_symlink()):
        raise ValueError("Expected a JSONL filename inside the suite directory")
    return [json.loads(line, object_pairs_hook=unique_fields)
            for line in path.read_text(encoding="utf-8").splitlines()]


def verify(suite, rows):
    full = suite == "full_crux"
    folder = compare.HERE / ("crux" if full else suite)
    cases = crux.load(folder / "cruxeval.jsonl", all_examples=True) if full else compare.read_suite(folder)
    canonical = json.dumps(cases, sort_keys=True, separators=(",", ":")).encode()
    if hashlib.sha256(canonical).hexdigest() != FROZEN[suite]:
        raise ValueError(f"Frozen cases changed for {suite}")
    for row in rows:
        if type(row["passed"]) is not bool or "partial" in row:
            raise ValueError(f"{suite} requires completed records with boolean grades")
    paths = {row["path"] for row in rows}
    if full:
        if paths != {"SwitchBlade"}:
            raise ValueError("Full CRUXEval requires only SwitchBlade records")
        # The full evaluator checks order, sample identity and each saved grade.
        with redirect_stdout(StringIO()):
            crux_check.report(rows, cases)
        scorecard.seconds(rows, "total")
    else:
        if not {"Previous", "SwitchBlade"} <= paths <= {"Previous", "SwitchBlade", "Raw"}:
            raise ValueError(f"{suite} requires a paired run")
        compare.report(rows, folder)
    # Count every candidate response, including those answered by the model.
    misses = [row["id"] for row in rows
              if row["path"] == "SwitchBlade" and row["passed"] is not True]
    return misses, len(cases)


def check(folder):
    data = json.loads((folder / "update.json").read_text(encoding="utf-8"),
                      object_pairs_hook=unique_fields)
    if not data["previous"]:
        raise ValueError("The comparison requires a baseline")
    # Two development builds can have the same Cargo version. Without
    # distinct, full Git tree IDs that would be an unverified self-comparison.
    if (data["candidate"].removeprefix("v") == data["previous"].removeprefix("v")
            or "previous_src_tree" in data):
        trees = [data.get(key, "") for key in ("previous_src_tree", "src_tree")]
        if (not all(re.fullmatch(r"[0-9a-f]{40}", tree) and tree != "0" * 40 for tree in trees)
                or trees[0] == trees[1]):
            raise ValueError("The comparison requires distinct source trees")
    runs = {item["suite"]: item["file"] for item in data["runs"]}
    if set(runs) != PAIRED or len(data["runs"]) != len(PAIRED):
        raise ValueError("Expected one paired run each for gauntlet, crux, crucible, rewrites and restated")
    if data["full_crux"] == runs["crux"]:
        raise ValueError("Full CRUXEval requires a separate export")
    runs["full_crux"] = data["full_crux"]
    issues = scorecard.historical_reasons(data, compare.HERE.parent)
    for suite in FROZEN:
        root = folder / ("crux" if suite == "full_crux" else suite)
        rows = load_rows(root, runs[suite])
        misses, total = verify(suite, rows)
        print(f"- `{suite}` scored {total - len(misses)}/{total}.")
        if suite in ("gauntlet", LEVEL):
            before, after = (scorecard.seconds([r for r in rows if r["path"] == path], "total")
                             for path in ("Previous", "SwitchBlade"))
            name = "Current level" if suite == LEVEL else "Completed mixed set"
            print(f"- {name} elapsed time went from {before:.3f} s to {after:.3f} s "
                  f"({after / before - 1:+.1%}).")
            if suite == LEVEL and scorecard.metric(before, after) != "met":
                issues.append("Current-level processing time must fall by at least 50% on the paired run")
        if misses:
            sample = ", ".join(misses[:8])
            issues.append(f"{suite} missed {len(misses)} including {sample}")
    return issues


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report-only", action="store_true", help="Show holds without blocking development builds")
    args = parser.parse_args(argv)
    print("## SwitchBlade release readiness\n")
    try:
        issues = check(compare.HERE)
    except FileNotFoundError as error:
        issues = [f"Missing required file `{Path(error.filename).name}`."]
    except KeyError as error:
        issues = [f"Missing evidence field `{error.args[0]}`."]
    except (OSError, subprocess.CalledProcessError, ValueError, TypeError,
            AttributeError, OverflowError) as error:
        issues = [f"Could not verify evidence ({error})"]
    if issues:
        print("\n**Holding release.** Require 100% correct on every level and at least 50% less time on the current one.\n")
        for issue in issues:
            print(f"- {issue}")
        return 0 if args.report_only else 1
    print("\n**Ready.** All workloads and the current level's time target passed for this build.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
