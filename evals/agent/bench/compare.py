"""Compare two builds, or two sets of flags, against the simulated model.

usage: python3 evals/agent/bench/compare.py "A" "B" [--seeds 50] [--jobs 1] [--out FILE]
       python3 evals/agent/bench/compare.py --calibrate ["A"]

A and B are the words that start a run: a `lash` program, flags of `lash work`,
or both, as in "target/debug/lash --retry repair". Both meet the same projects,
the same seeds and the same units. The whole grid takes hours: --out keeps each
run and goes on where it stopped, --seeds and --cells make it smaller.

What it says holds for the simulated model alone. Read README.md first.
"""
import argparse
import itertools
import json
import os
import pathlib
import shlex
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import common
import sim

GRID = {"skill": (0.2, 0.4, 0.6), "obey": (0.0, 0.5, 1.0), "repeat": (0.2, 0.6)}
UNITS = 3700
TODAY = "--retry repair --without places,layout,gaps,stream"
FEW = 50


def say(text=""):
    print(f"SIMULATED {text}".rstrip(), flush=True)


def words(way):
    """The program and the flags of one side."""
    given = shlex.split(way)
    if given and not given[0].startswith("-"):
        return [str(pathlib.Path(given[0]).resolve())], given[1:]
    return [str(common.LASH)], given


def run(way, project, setup, base, units=UNITS):
    """One run and what came of it. The code it judges is that of the slices."""
    program, flags = words(way)
    with tempfile.TemporaryDirectory(prefix="bench-") as top:
        folder, home = pathlib.Path(top, "project"), pathlib.Path(top, "home")
        folder.mkdir()
        common.lay(project["files"], folder)
        command = [*program, "work", "--project", str(folder), "--base", base, "--model", sim.name(**setup), "--quiet",
                   "--check", project["check"], "--limit", "20", "--forget", "--units", str(units), "--seed", str(setup["seed"]),
                   *flags, project["goal"]]
        env = {k: v for k, v in os.environ.items() if not k.startswith("LASH_")}
        done = subprocess.run(command, capture_output=True, text=True, timeout=900, env={**env, "LASH_HOME": str(home)})
        traces = list(home.glob("runs/*/trace.jsonl"))
        events = common.trace(traces[0]) if traces else []
        if not events or events[-1]["kind"] != "end":
            raise RuntimeError(f"{project['id']}: the run did not end. {done.stderr.strip()[-300:]}")
        return {**judge(project, traces[0].parent / "tree"), **count(events, project)}


def judge(project, tree):
    result = common.outcome(project, tree)
    got = [s for s in project["steps"] if common.closed(project, s, result)]
    false = [s["test"] for s in got if not common.held(project, s, tree)]
    return {"closed": [s["test"] for s in got], "false": false}


def count(events, project):
    """Replies, tokens, steps without a prompt, and the habits of the replies."""
    step, asked, earlier = None, set(), {}
    out = {"replies": 0, "tokens": 0, "later": 0, "again": 0, "top": 0}
    for e in events:
        if e["kind"] == "step":
            step = e["step"]
        elif common.work(e):
            asked.add(common.task(common.sections(e["user"], e.get("shown")))[0])
        elif e["kind"] == "reply":
            out["replies"] += 1
            out["tokens"] += e["output_tokens"]
            code = common.code(e["text"])
            before = earlier.setdefault(step, set())
            out["later"] += bool(before)
            out["again"] += code in before
            before.add(code)
            out["top"] += common.from_the_top(e["text"])
    out["asked"] = sorted(s["test"] for s in project["steps"] if s["test"] in asked)
    return out


def score(row):
    """Steps that are closed and right. A false pass earns nothing."""
    return len(row["closed"]) - len(row["false"])


def sign(value):
    return (value > 0) - (value < 0)


def verdict(cells):
    """What the differences of all cells say together. `cells` maps the values
    of the settings, in the order of GRID, to B less A."""
    signs = {cell: sign(value) for cell, value in cells.items()}
    kinds = set(signs.values())
    names = {1: "B is better", -1: "A is better", 0: "no difference"}
    if len(kinds) == 1:
        kind = kinds.pop()
        return names[kind] + (" in every cell" if kind else "")
    for at, setting in enumerate(GRID):
        split = {}
        for cell, value in signs.items():
            split.setdefault(cell[at], set()).add(value)
        if all(len(kinds) == 1 for kinds in split.values()):
            parts = "; ".join(f"{setting}={value}: {names[min(kinds)]}" for value, kinds in sorted(split.items()))
            return f"not decided, it depends on {setting}. {parts}"
    counts = ", ".join(f"{names[k]} in {list(signs.values()).count(k)}" for k in (1, -1, 0))
    return f"not decided, and no single setting decides. Of {len(signs)} cells: {counts}"


def total(rows, key):
    return sum(len(r[key]) if isinstance(r[key], list) else r[key] for r in rows)


def describe(rows, size):
    never = sum(size - len(set(r["closed"]) | set(r["asked"])) for r in rows)
    return (f"closed {total(rows, 'closed')}, false {total(rows, 'false')}, replies {total(rows, 'replies')}, "
            f"tokens {total(rows, 'tokens')}, never tried {never}")


def report(rows, projects, seeds):
    """Print each cell and the verdict. `rows` maps (side, cell, project, seed)."""
    differences = {}
    for cell in sorted({key[1] for key in rows}):
        say(" ".join(f"{k}={v}" for k, v in zip(GRID, cell)) + f", {seeds} seeds x {len(projects)} projects")
        for side in "AB":
            say(f"  {side}: " + describe([r for k, r in rows.items() if k[:2] == (side, cell)], len(projects[0]["steps"])))
        by = {p["id"]: sum(score(rows["B", cell, p["id"], s]) - score(rows["A", cell, p["id"], s]) for s in range(seeds)) for p in projects}
        differences[cell] = sum(by.values())
        say(f"  B less A, right steps: {differences[cell]:+d} (" + ", ".join(f"{k} {v:+d}" for k, v in by.items()) + ")")
    say(f"verdict: {verdict(differences)}")
    if seeds < FEW or len(differences) < len(list(itertools.product(*GRID.values()))):
        say(f"This was a small run. Do not judge by fewer than {FEW} seeds and the whole grid.")
    say("While --calibrate says NOT fit, this verdict counts for nothing.")
    say("This says nothing about how much a real model solves.")


def jobs(tasks, workers, saved, out):
    """Do the runs that are not in the file yet."""
    left = [t for t in tasks if t[0] not in saved]
    if len(left) < len(tasks):
        say(f"{len(tasks) - len(left)} of {len(tasks)} runs taken from the file")
    with ThreadPoolExecutor(workers) as pool:
        for (key, _), row in zip(left, pool.map(lambda t: run(*t[1]), left)):
            saved[key] = row
            if out:
                with open(out, "a", encoding="utf-8") as file:
                    file.write(json.dumps({"key": key, "row": row}) + "\n")
    return {key: saved[key] for key, _ in tasks}


def kept(path, ways):
    """The runs of an earlier, interrupted call for the same two sides."""
    if not path or not os.path.exists(path):
        if path:
            pathlib.Path(path).write_text(json.dumps({"ways": ways}) + "\n", encoding="utf-8")
        return {}
    first, *rest = common.trace(path)
    if first != {"ways": ways}:
        raise SystemExit("SIMULATED The file holds the runs of other sides or builds. Name a new one.")
    return {(k[0], tuple(k[1]), k[2], k[3]): entry["row"] for entry in rest for k in [entry["key"]]}


def stamp(way, units):
    """A side as text, with what tells its build from another."""
    program, flags = words(way)
    at = pathlib.Path(program[0]).stat()
    return [program[0], at.st_size, at.st_mtime_ns, flags, units]


def calibrate(way, base, projects, seeds, workers, units):
    """Does the simulated model behave as the traces of a real one do?"""
    setups = [dict(sim.DEFAULTS, seed=s) for s in range(seeds)]
    with ThreadPoolExecutor(workers) as pool:
        rows = list(pool.map(lambda t: run(way, t[0], t[1], base, units), itertools.product(projects, setups)))
    replies, later, visits = total(rows, "replies"), total(rows, "later"), total(rows, "asked")
    mean = replies / len(rows)
    say(f"calibration: {way}, {units} units, {len(rows)} runs, {sim.name()}")
    checks = [(7 <= mean <= 9, f"replies for each run: {mean:.1f}, wanted 7 to 9"),
              (later and total(rows, "again") * 2 >= later, f"later replies that repeat an earlier one: {total(rows, 'again')} of {later}, wanted half or more"),
              (visits and replies / visits < 2.5, f"replies for each step it came to: {replies / max(visits, 1):.1f}, wanted under 2.5 (1.4 in the traces)"),
              (total(rows, "top") * 2 > replies, f"replies that begin at the top of the file: {total(rows, 'top')} of {replies}, wanted most")]
    for good, text in checks:
        say(f"  {'yes' if good else 'NO '} {text}")
    fit = all(good for good, _ in checks)
    say("The simulator behaves like the traces." if fit else "The simulator is NOT fit to judge. Do not use compare.py until it is.")
    return fit


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("ways", nargs="*", metavar="SIDE")
    ask.add_argument("--calibrate", action="store_true")
    ask.add_argument("--seeds", type=int)
    ask.add_argument("--units", type=int, default=UNITS)
    ask.add_argument("--jobs", type=int, default=1, help="runs at the same time")
    ask.add_argument("--only", nargs="*", help="projects")
    ask.add_argument("--cells", nargs="*", metavar="skill=0.4,obey=1", help="only cells with these values")
    ask.add_argument("--out", help="keep each run here, and go on from it")
    args = ask.parse_args()
    projects = [p for p in common.projects() if not args.only or p["id"] in args.only]
    server, base = sim.serve()
    if args.calibrate:
        calibrate((args.ways or [TODAY])[0], base, projects, args.seeds or 10, args.jobs, args.units)
        return
    if len(args.ways) != 2:
        ask.error("name two sides, A and B")
    seeds = args.seeds or FEW
    wanted = [dict(pair.split("=") for pair in c.split(",")) for c in args.cells or []]
    cells = [cell for cell in itertools.product(*GRID.values())
             if not wanted or any(all(float(v) == dict(zip(GRID, cell))[k] for k, v in w.items()) for w in wanted)]
    if not cells or not projects:
        ask.error("no such cell or project")
    for side, way in zip("AB", args.ways):
        say(f"{side}: {' '.join(sum(words(way), []))}")
    # Side by side, so that a run cut short has as much of one as of the other.
    tasks = [((side, cell, p["id"], seed), (way, p, dict(zip(GRID, cell), seed=seed), base, args.units))
             for seed in range(seeds) for cell in cells for p in projects for side, way in zip("AB", args.ways)]
    say(f"{len(tasks)} runs")
    rows = jobs(tasks, args.jobs, kept(args.out, [stamp(w, args.units) for w in args.ways]), args.out)
    report(rows, projects, seeds)
    server.shutdown()


if __name__ == "__main__":
    sys.exit(main())
