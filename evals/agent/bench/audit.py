"""Check the prompts of a run against a key. No model, and no guess about one.

usage: python3 evals/agent/bench/audit.py TRACE... --key KEY.json

TRACE is a trace.jsonl of `lash work`. KEY.json is projects.json, a file with
long projects (evals/agent/long/*.json), or a list written by hand:

    [{"goal": "the whole request", "steps": [
        {"test": "test_total", "rule": 1, "needs": ["def cents(text)"],
         "patch": [{"path": "app.py", "name": "total", "old": "x", "new": "y"}]}]}]

A change with an empty `old` is a new file. For each step the first prompt is
looked at: is the right rule first, whole and alone; are the functions that
must change on show whole and among those named; is what the step needs there;
how much of the prompt is equal to the front of the one before.

For a long project the functions are those its solution changes for this step.
Another way to pass may need fewer, so a function that is not on show there is
a hint and not a fault. Working them out runs the solution for each step.
"""
import argparse
import os
import sys

import common


def changes(project, step):
    if step.patch is not None:
        return step.patch
    return common.needed(project, step.milestone)


def look(event, project, step, before):
    """What one prompt gives to a step. None stands for `cannot be told`."""
    parts = common.sections(event["user"], event.get("shown"))
    files = common.files_shown(parts)
    _, part = common.task(parts)
    rules = common.stated(part, project["goal"])
    want = changes(project, step)
    now = common.section(parts, "# Now")
    places = common.places(event, parts)

    def visible(c):
        if not c["old"]:
            # A new file cannot be shown. The prompt must say that it is new.
            return c["path"] in files or f"The file {c['path']} does not exist yet." in now
        start = common.functions(c["path"], project.get("files", {}).get(c["path"], "")).get(c["name"], "")
        return c["path"] in files and common.whole(files[c["path"]], c["name"], [start]) is not None

    old = [c for c in want if c["old"]]
    # A function that has to be added to a file that is there cannot be shown.
    want = [c for c in want if c["old"] or c["path"] not in project.get("files", {})]
    text = event["system"] + event["user"]
    return {
        "there": any(n == step.rule for n, _ in rules),
        "uncut": any(n == step.rule and whole for n, whole in rules),
        "first": bool(rules) and rules[0][0] == step.rule,
        "stray": sum(n != step.rule for n, _ in rules),
        "shown": (sum(map(visible, want)), len(want)),
        "named": (sum(any(common.match(p, c["path"], c["name"]) for p in places) for c in old), len(old)) if places else None,
        "needs": (sum(n in event["user"] for n in step.needs), len(step.needs)),
        "front": len(os.path.commonprefix([text, before])) / len(text) if before else None,
    }


def audit(events, projects):
    """Pairs of a step's test and what its first prompt gives. A test that the
    key does not know has None."""
    goal = next((e["goal"] for e in events if e["kind"] == "start"), None)
    project = next((p for p in projects if p["goal"].strip() == (goal or "").strip()), None)
    if project is None:
        raise ValueError("the key does not hold the request of this run")
    key, out, before, seen = common.key_of(project), [], "", set()
    for e in filter(common.work, events):
        test, _ = common.task(common.sections(e["user"], e.get("shown")))
        if test and test not in seen:
            seen.add(test)
            step = common.step_of(key, test)
            out.append((test, look(e, project, step, before) if step else None))
        before = e["system"] + e["user"]
    return out


def line(test, r):
    if r is None:
        return f"{test}: not in the key"
    rule = "MISSING" if not r["there"] else ("whole" if r["uncut"] else "CUT") + ("" if r["first"] else ", NOT FIRST")
    share = lambda pair: "-" if pair is None or not pair[1] else f"{pair[0]}/{pair[1]}"
    front = "-" if r["front"] is None else f"{r['front']:.0%}"
    return (f"{test}: rule {rule}, stray {r['stray']}, functions whole {share(r['shown'])}, named {share(r['named'])}, "
            f"needs {share(r['needs'])}, same front {front}")


def totals(rows):
    rows = [r for _, r in rows if r]
    if not rows:
        return "total: no step of the key was seen"
    full = lambda name: sum(r[name][0] == r[name][1] for r in rows if r[name] and r[name][1])
    asked = lambda name: sum(bool(r[name] and r[name][1]) for r in rows)
    fronts = [r["front"] for r in rows if r["front"] is not None]
    count = lambda name: sum(r[name] for r in rows)
    return (f"total of {len(rows)} steps: right rule there {count('there')}, whole {count('uncut')}, first {count('first')}; "
            f"stray rules {count('stray')}; all functions whole {full('shown')}/{asked('shown')}, all named {full('named')}/{asked('named')}, "
            f"all needs there {full('needs')}/{asked('needs')}; same front " + (f"{sum(fronts) / len(fronts):.0%}" if fronts else "-"))


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("traces", nargs="+", metavar="TRACE")
    ask.add_argument("--key", required=True, nargs="+")
    args = ask.parse_args()
    projects = [p for path in args.key for p in common.projects(path)]
    rows, lost = [], 0
    for path in args.traces:
        print(path)
        try:
            found = audit(common.trace(path), projects)
        except ValueError as why:
            print(f"  left out: {why}")
            lost += 1
            continue
        for test, r in found:
            print("  " + line(test, r))
        rows += found
    print(totals(rows))
    return 1 if lost else 0


if __name__ == "__main__":
    sys.exit(main())
