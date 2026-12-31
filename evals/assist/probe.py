"""Ask one model server the questions of a case file in several ways, and score the replies.

    probe.py run    --cases pairs.json --model ID --output NAME.jsonl     (straight to the model)
    probe.py lanes  --cases FILE --model ID --arm NAME=URL ... --output NAME.jsonl     (SwitchBlade servers)
    probe.py score  --cases pairs.json NAME.jsonl

`run` needs no SwitchBlade: its arms put the words of the lanes behind the question. `lanes` sends
the bare questions to several SwitchBlade servers that share one model server. Both interleave
the arms as compare.py does and keep the raw replies.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

sys.path.append(str(Path(__file__).resolve().parents[1]))
import altered  # noqa: E402
import compare  # noqa: E402
import replies  # noqa: E402

HERE = Path(__file__).resolve().parent
REMINDER = "\nAnswer only. No explanation."
JSON_REMINDER = "\nAnswer with the JSON only, on one line. No explanation, no code fence."
OWN = """

Run exactly as written, the program gives:
{given}
If that is what is asked for, reply only: answer = given
Otherwise reply only with a ```{fence} block. Change the program with edit("old text", "new text"), then set answer."""
ARMS = {
    "plain": lambda case: "",
    "reminder": lambda case: JSON_REMINDER if case["kind"] == "json" else REMINDER,
    "own": lambda case: OWN.format(given=case["given"], fence="js" if case.get("lang") == "javascript" else "python"),
}
SUITES = ("gauntlet", "crucible", "rewrites", "restated", "fourth", "forge", "crux")
READ_BEFORE = "`fourth` and `forge` are development sets for this work: the designers read them."
STAGES = {"direct": "tool", "checked": "checked", "computed": "computed", "unsolved": "unsolved"}


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()[:16]


def rules():
    return json.loads((HERE / "rules.json").read_text(encoding="utf-8"))


def read_cases(path=None, suite=None):
    """The cases of a file or of a stored suite, and what a report must say about them."""
    if suite:
        return compare.read_suite(compare.HERE / suite), None
    data = json.loads(path.read_text(encoding="utf-8"))
    cases, note = (data["cases"], data.get("generated")) if isinstance(data, dict) else (data, None)
    if not cases or any(len({c[key] for c in cases}) != len(cases) for key in ("id", "prompt")):
        raise ValueError("No cases, or a repeated id or prompt")
    if any(c["kind"] not in ("text", "json", "regex") for c in cases):
        raise ValueError("Unknown scoring method")
    if any(c.get("twin") and c.get("change") not in altered.CHANGES for c in cases):
        raise ValueError("Every twin needs a change: " + ", ".join(altered.CHANGES))
    return cases, note


def asked(arm, case):
    """Only a question whose program was run can be asked with its result."""
    return arm != "own" or "given" in case


def collect(cases, arms, model, limit, output, probing):
    """Ask every case in every arm. An interrupted run goes on from the replies it saved."""
    if output.exists():
        raise FileExistsError(output)
    partial = output.with_name(output.name + ".partial")
    stamp = dict(model=model, limit=limit, cases=digest(cases), rules=digest(rules()), arms=sorted(arms), probe=probing)
    rows = []
    if partial.exists():
        # A row that was not written to its end is asked again.
        whole = partial.read_bytes()
        whole = whole[:whole.rfind(b"\n") + 1]
        rows = [json.loads(line) for line in whole.decode().split("\n")[:-1]]
        if any(row.get(key) != value for row in rows for key, value in stamp.items()):
            raise ValueError(f"{partial} was started with other cases, rules, arms or settings")
        with partial.open("r+b") as saved:
            saved.truncate(len(whole))
    done = {(row["id"], row["path"]) for row in rows}
    plan = [(case, arm) for case, arm in compare.schedule(cases, list(arms)) if not probing or asked(arm, case)]
    with partial.open("a", encoding="utf-8") as saved:
        for base in dict.fromkeys(arms.values()):
            compare.ask(base, model, "Reply only OK.")
        for case, arm in plan:
            if (case["id"], arm) in done:
                continue
            prompt = case["prompt"] + (ARMS[arm](case) if probing else "")
            row = compare.ask(arms[arm], model, prompt, limit)
            row.update(stamp, path=arm, id=case["id"])
            rows.append(row)
            saved.write(json.dumps(row, ensure_ascii=False) + "\n")
            saved.flush()
            if len(rows) % 12 == 0:
                print(f"{len(rows)}/{len(plan)} requests complete", flush=True)
    return rows, partial


def store(rows, partial, output):
    """Write the finished run. Request ids only served to join the logs."""
    with output.open("x", encoding="utf-8") as out:
        for row in rows:
            out.write(json.dumps({k: v for k, v in row.items() if k != "request"}, ensure_ascii=False) + "\n")
    partial.unlink()


def judged(case, row):
    """The row with who answered, whether that was right and what became of a shown result.

    `shown` is the value the lane showed, or None where nobody can tell.
    """
    row = dict(row, by=row.get("answered_by") or STAGES.get(row.get("stage"), "model"),
               cut=row.get("finish") == "length", took=None, limit=row.get("limit", 64), shown=case.get("given"))
    text = row["answer"] or ""
    if row.get("probe") and row["path"] == "own":
        row["took"], text = replies.settle(case, text, row["cut"])
        if row["took"] in ("accepted", "changed"):
            row["by"] = "computed"
    elif "given" in case and row.get("route", "own") == "own":
        if case.get("change") == "asked":
            row["shown"] = None  # the printed value or the one asked for
        if row["by"] == "computed":
            if "work" not in row:
                raise ValueError(f"The computed answer to {case['id']} came without the model's words")
            row["took"] = "accepted" if replies.settled(case, row["work"]) else "changed"
            if row["took"] == "accepted":
                row["shown"] = text
    row["right"] = compare.score(case, text)
    if row["right"] and row["took"] == "unread":
        row["took"] = "own words"
    if "passed" in row and row["passed"] != row["right"]:
        raise ValueError("Saved score disagrees with the grader for " + case["id"])
    return row


def read_run(path, cases):
    """The judged rows of a finished export as {arm: {id: row}}."""
    by_id, known = {c["id"]: c for c in cases}, digest(cases)
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    if not rows or any(row.get("partial") for row in rows) or path.name.endswith(".partial"):
        raise ValueError(f"{path.name} is not a finished run")
    arms = {}
    for row in rows:
        if row["id"] not in by_id or row.get("cases", known) != known:
            raise ValueError(f"{path.name} was made with other cases")
        arm = arms.setdefault(row["path"], {})
        if row["id"] in arm:
            raise ValueError(f"{path.name} holds {row['id']} twice")
        arm[row["id"]] = judged(by_id[row["id"]], row)
    for name, arm in arms.items():
        probing = any(row.get("probe") for row in arm.values())
        if set(arm) != {c["id"] for c in cases if not probing or asked(name, c)}:
            raise ValueError(f"{path.name} lacks questions in {name}")
    return arms


def halves(cases):
    """Questions asked as they stand and their twins, when the cases say which is which."""
    if not all("twin" in c for c in cases):
        return {"All": cases}
    return {"As written": [c for c in cases if not c["twin"]], "Changed": [c for c in cases if c["twin"]]}


def table(arms, cases):
    lines = ["| Questions | Arm | Right | Cut | Output tokens | Seconds | Accepted the shown result | Edits not judged |",
             "|---|---|---:|---:|---:|---:|---:|---:|"]
    for label, subset in halves(cases).items():
        for name, arm in arms.items():
            rows = [arm[c["id"]] for c in subset if c["id"] in arm]
            if not rows:
                continue
            took = [r["took"] for r in rows]
            given = f"{took.count('accepted')} | {took.count('unread')}" if any(took) else "- | -"
            lines.append(f"| {label} | {name} | {sum(r['right'] for r in rows)}/{len(rows)} | {sum(r['cut'] for r in rows)} "
                         f"| {sum(r.get('tokens') or 0 for r in rows)} | {sum(r['seconds'] for r in rows):.1f} | {given} |")
    return "\n".join(lines)


def tell(export, cases, suite, note):
    for sentence in (READ_BEFORE if suite in ("fourth", "forge") else None, note):
        if sentence:
            print(sentence + "\n")
    print(table(read_run(export, cases), cases))


def named(text):
    name, _, value = text.partition("=")
    if not name or not value:
        raise argparse.ArgumentTypeError("Write NAME=VALUE")
    return name, value


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    run, lanes, score = (sub.add_parser(name) for name in ("run", "lanes", "score"))
    for command in (run, lanes, score):
        source = command.add_mutually_exclusive_group(required=True)
        source.add_argument("--cases", type=Path)
        if command is not run:
            source.add_argument("--suite", choices=SUITES)
    for command in (run, lanes):
        command.add_argument("--model", required=True)
        command.add_argument("--tokens", type=int, default=64, help="The client's limit, the same for every arm")
        command.add_argument("--output", type=Path, required=True)
    run.add_argument("--base", default="http://127.0.0.1:11434/v1")
    run.add_argument("--arms", default="plain,reminder,own")
    lanes.add_argument("--arm", type=named, action="append", required=True, metavar="NAME=URL")
    lanes.add_argument("--log", type=named, action="append", default=[], metavar="NAME=FILE",
                       help="The --log file of that server, for the lane each question took")
    score.add_argument("export", type=Path)
    args = parser.parse_args()
    suite = getattr(args, "suite", None)
    cases, note = read_cases(args.cases, suite)
    if args.command == "score":
        tell(args.export, cases, suite, note)
        return
    if args.command == "run":
        names = args.arms.split(",")
        if not set(names) <= set(ARMS) or len(set(names)) < len(names):
            parser.error("--arms takes " + ", ".join(ARMS))
        arms = dict.fromkeys(names, args.base)
    else:
        arms = dict(args.arm)
        if len(set(arms.values())) < len(args.arm):
            parser.error("Use distinct names and endpoints")
        if not {name for name, _ in args.log} <= set(arms):
            parser.error("--log names an unknown arm")
    rows, partial = collect(cases, arms, args.model, args.tokens, args.output, args.command == "run")
    for name, path in getattr(args, "log", []):
        compare.attach_metrics(rows, name, Path(path))
    store(rows, partial, args.output)
    tell(args.output, cases, suite, note)


if __name__ == "__main__":
    main()
