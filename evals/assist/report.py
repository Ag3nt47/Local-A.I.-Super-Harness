"""Say what the lanes changed, and whether each passes the rules in rules.json.

    report.py --cases pairs.json small.jsonl large.jsonl --lane own=own:plain
    report.py --suite fourth small.jsonl large.jsonl --lane form=form:off

One export per model, from probe.py or compare.py. --lane LANE=NEW:OLD asks for a verdict on a
lane from two arms that had the same token limit. Nothing here asks a model.
"""
import argparse
import itertools
import math
from pathlib import Path
import re
import statistics
import sys

sys.path.append(str(Path(__file__).resolve().parents[1]))
import probe  # noqa: E402

LANES = ("form", "own", "gap", "word", "sheet")
KINDS = ("tool", "checked", "computed", "unsolved", "model")
LEAST_OF_EACH_HALF = 10  # fewer questions than this say nothing about how often a result is accepted


def sign_test(gains, losses):
    """Exact two-sided chance of a split at least this uneven when neither side is better."""
    n = gains + losses
    return min(1.0, 2 * sum(math.comb(n, k) for k in range(min(gains, losses) + 1)) / 2 ** n)


def wilson(right, count, z=1.959964):
    """The 95% interval of a share."""
    if not count:
        return 0.0, 1.0
    share, spread = right / count, z * z / count
    middle, half = share + spread / 2, z * math.sqrt(share * (1 - share) / count + spread / (4 * count))
    return max(0.0, (middle - half) / (1 + spread)), min(1.0, (middle + half) / (1 + spread))


def guess(case):
    """The kind of question that can be guessed and the chance of doing so, or None."""
    if case["kind"] != "text":
        return None
    expect = str(case["expect"]).strip()
    if expect.casefold() in ("yes", "no"):
        return "Yes or no", 1 / 2
    # Options stand on lines of their own or follow each other in a sentence.
    for label in (r"(?m)^\W*([A-H])(?:[).:]\s|\s*$)", r"(?<![\w(])\(?([A-H])[).:]\s"):
        found = set(re.findall(label, case["prompt"]))
        labels = "".join(itertools.takewhile(found.__contains__, "ABCDEFGH"))
        if len(labels) > 1 and expect in list(labels):
            return "Letters", 1 / len(labels)
    return None


def paired(new, old, ids):
    """Gains and losses over questions that both arms were asked."""
    return (sum(new[i]["right"] and not old[i]["right"] for i in ids),
            sum(old[i]["right"] and not new[i]["right"] for i in ids))


def split(gains, losses):
    p = sign_test(gains, losses)
    word = "" if p < .05 else ", no difference shown"
    return f"{gains} gained, {losses} lost, p = {p:.5g}{word}"


def percent(right, count):
    return f"{right}/{count} ({right / count:.0%})" if count else "0/0"


def total(rows, key):
    return math.fsum(row.get(key) or 0 for row in rows)


def seized(row, lane):
    """Whether this lane had the question. Without a log, all that no tool answered count."""
    if lane == "form":
        return True
    if row.get("probe") or "route" not in row:
        return row["by"] != "tool"
    return row["route"] == lane


# ---- tables of one export ----

def effort(arms):
    lines = ["| Arm | Right | Seconds | Seconds per right answer | Median | P95 | Output tokens | Cut |",
             "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for name, arm in arms.items():
        rows, times = list(arm.values()), sorted(r["seconds"] for r in arm.values())
        right, spent = sum(r["right"] for r in rows), math.fsum(times)
        lines.append(f"| {name} | {right}/{len(rows)} | {spent:.1f} | {f'{spent / right:.1f}' if right else 'none right'} "
                     f"| {statistics.median(times):.2f} | {times[math.ceil(.95 * len(times)) - 1]:.2f} "
                     f"| {total(rows, 'tokens'):.0f} | {sum(r['cut'] for r in rows)} |")
    return lines


def answerers(arms):
    """Tools and lanes stand apart: a computed answer is never a tool's."""
    lines = ["| Arm | Answered by | Answers | Right | 95% interval of the share right | Wrong | Seconds | Output tokens |",
             "|---|---|---:|---:|---|---:|---:|---:|"]
    for name, arm in arms.items():
        for kind in KINDS:
            rows = [r for r in arm.values() if r["by"] == kind]
            if not rows:
                continue
            right = sum(r["right"] for r in rows)
            low, high = wilson(right, len(rows))
            wrong = "-" if kind == "unsolved" else len(rows) - right
            lines.append(f"| {name} | {kind} | {len(rows)} | {right} | {low:.0%} to {high:.0%} | {wrong} "
                         f"| {total(rows, 'seconds'):.1f} | {total(rows, 'tokens'):.0f} |")
    return lines


def guesses(arms, cases):
    kinds = {}
    for case in cases:
        if guess(case):
            kinds.setdefault(guess(case)[0], []).append(case)
    if not kinds:
        return []
    lines = ["", "| Can be guessed | Arm | Right | Guessing gives |", "|---|---|---:|---:|"]
    for kind, some in sorted(kinds.items()):
        for name, arm in arms.items():
            here = [c for c in some if c["id"] in arm]
            lines.append(f"| {kind} | {name} | {sum(arm[c['id']]['right'] for c in here)}/{len(here)} "
                         f"| {sum(guess(c)[1] for c in here):.1f} |")
    return lines


# ---- the shown result ----

def acceptance(new, cases, lane="own"):
    """What the lane did with plain questions and with twins, and what accepting everything gives."""
    ours = [c for c in cases if "given" in c and "twin" in c and c["id"] in new and seized(new[c["id"]], lane)]
    result = dict(ids=[c["id"] for c in ours])
    for label, twin in (("plain", False), ("twins", True)):
        rows = [new[c["id"]] for c in ours if c["twin"] == twin]
        result[label] = len(rows)
        result[label + "_accepted"] = sum(r["took"] == "accepted" for r in rows)
        result[label + "_right"] = sum(r["right"] for r in rows)
    # Where nobody can tell what the lane showed, accepting it may have been right.
    known = [c for c in ours if new[c["id"]]["shown"] is not None]
    result["always"] = sum(probe.compare.score(c, new[c["id"]]["shown"]) for c in known)
    result["always_at_most"] = result["always"] + len(ours) - len(known)
    result["right"] = result["plain_right"] + result["twins_right"]
    result["unread"] = sum(new[c["id"]]["took"] == "unread" for c in ours)
    return result


def control(found):
    least, most = found["always"], found["always_at_most"]
    return str(least) if least == most else f"{least} to {most}"


def shown(new, cases):
    found = acceptance(new, cases)
    if not found["ids"]:
        return ["", "No question with a shown result reached the lane."]
    lines = ["", "| Shown result | Questions | Accepted | Right |", "|---|---:|---:|---:|"]
    for label, title in (("plain", "Asked as written"), ("twins", "Changed")):
        lines.append(f"| {title} | {found[label]} | {percent(found[label + '_accepted'], found[label])} "
                     f"| {found[label + '_right']} |")
    lines.extend([f"| Both | {len(found['ids'])} | | {found['right']} |",
                  f"| Control: always accept, no model needed | {len(found['ids'])} | all | {control(found)} |"])
    if found["unread"]:
        lines.extend(["", f"{found['unread']} edits could not be judged without the sandbox and count as wrong, so up to "
                          f"{found['right'] + found['unread']} may be right."])
    return lines


# ---- verdicts ----
# Each takes (new arm, old arm) per export and answers (verdict, reasons). "keep" needs every bar.

def decide(keep, off):
    return "off" if off else "keep" if keep else "no difference shown"


def form_verdict(pairs, cases, suite, bars):
    if suite != bars["on_suite"]:
        return None, [f"The rule speaks of the suite {bars['on_suite']}."]
    before = math.fsum(total(old.values(), "seconds") for _, old in pairs)
    after = math.fsum(total(new.values(), "seconds") for new, _ in pairs)
    changes = [paired(new, old, new) for new, old in pairs]
    net, saved = sum(g - n for g, n in changes), 1 - after / before
    keep, off = bars["keep"], bars["off"]
    enough = len(pairs) >= keep["least_models"]
    return decide(enough and saved >= keep["least_time_saved"] and net >= keep["least_net_right"],
                  saved < off["time_saved_below"] or net <= off["net_right_at_most"]), [
        f"{saved:.1%} less time over {len(pairs)} of at least {keep['least_models']} models, net {net:+d} right answers."]


def own_verdict(pairs, cases, suite, bars):
    marked = [c["twin"] for c in cases if "given" in c and "twin" in c]
    if not marked or 2 * sum(marked) != len(marked):
        return None, ["The rule needs fresh questions with a shown result, half as written and half changed."]
    passes, fails, reasons = [], [], []
    for new, old in pairs:
        found = acceptance(new, cases)
        if min(found["plain"], found["twins"]) < LEAST_OF_EACH_HALF:
            return None, [f"Only {found['plain']} questions as written and {found['twins']} changed ones reached the lane."]
        gains, losses = paired(new, old, found["ids"])
        plain, twins = found["plain_accepted"] / found["plain"], found["twins_accepted"] / found["twins"]
        most = bars["keep"]["most_accepted_on_twins_per_accepted_on_plain"]
        passes.append(gains > losses and sign_test(gains, losses) < bars["keep"]["p_below"] and twins <= most * plain
                      and found["right"] > found["always_at_most"])
        # An edit that nobody could judge may be right, so it does not count against the lane here.
        fails.append(found["right"] + found["unread"] <= found["always"])
        reasons.append(f"{split(gains, losses)}; accepted on {plain:.0%} as written and {twins:.0%} changed; "
                       f"{found['right']} right where always accepting gives {control(found)}.")
    return decide(all(passes), all(fails)), reasons


def gap_verdict(pairs, cases, suite, bars):
    passes, fails, reasons = [], [], []
    for new, old in pairs:
        ours = [c for c in cases if guess(c) and new[c["id"]].get("route") == "gap"]
        if not ours:
            return None, ["No question took this lane, or the run has no --log."]
        gains, losses = paired(new, old, [c["id"] for c in ours])
        right, chance = sum(new[c["id"]]["right"] for c in ours), sum(guess(c)[1] for c in ours)
        passes.append(gains > losses and sign_test(gains, losses) < bars["keep"]["p_below"])
        fails.append(right <= chance)
        reasons.append(f"{split(gains, losses)}; {right} of {len(ours)} right where guessing gives {chance:.1f}.")
    return decide(all(passes) and not any(fails), all(fails)), reasons


def precision(pairs, lane, kind):
    rows = [r for new, _ in pairs for r in new.values() if r["by"] == kind and seized(r, lane)]
    right = sum(r["right"] for r in rows)
    low, high = wilson(right, len(rows))
    return right, len(rows), f"{percent(right, len(rows))} {kind} answers right, 95% interval {low:.0%} to {high:.0%}."


def word_verdict(pairs, cases, suite, bars):
    gains = []
    for new, old in pairs:
        won, lost = paired(new, old, [i for i, row in new.items() if seized(row, "word")])
        gains.append(100 * (won - lost) / len(new))
    right, count, text = precision(pairs, "word", "computed")
    keep = bars["keep"]
    enough = sum(g >= keep["least_gain_per_100"] for g in gains) >= keep["least_models"]
    return decide(enough and count and right / count >= keep["least_precision_of_computed"],
                  all(g < bars["off"]["gain_per_100_below"] for g in gains)), [
        "Net gain per 100 questions by model: " + ", ".join(f"{g:+.1f}" for g in gains) + ".", text]


def sheet_verdict(pairs, cases, suite, bars):
    right, count, text = precision(pairs, "sheet", "checked")
    given = sum(len(new) for new, _ in pairs)
    keep, off = bars["keep"], bars["off"]
    share = right / count if count else 0
    few = given >= off["least_asked"] and 100 * count / given < off["accepted_per_100_below"]
    return decide(count >= keep["least_accepted"] and share >= keep["least_precision_of_checked"],
                  few or count and share < off["precision_of_checked_below"]), [
        text, f"{count} accepted of {given} questions asked."]


VERDICTS = dict(form=form_verdict, own=own_verdict, gap=gap_verdict, word=word_verdict, sheet=sheet_verdict)


def verdict(lane, new, old, runs, cases, suite, rules):
    """The rule of a lane applied to the same two arms of every export."""
    pairs, known = [], probe.digest(rules)
    for name, arms in runs.items():
        if new not in arms or old not in arms:
            raise ValueError(f"{name} has no arm {new if new not in arms else old}")
        limits = {row["limit"] for arm in (new, old) for row in arms[arm].values()}
        if len(limits) > 1:
            raise ValueError(f"{name}: {new} and {old} had different token limits, so they say nothing about the lane")
        # A server's --work-tokens raises the limit behind the client's back.
        for arm in (new, old):
            if any(row["by"] != "tool" and (row.get("tokens") or 0) > row["limit"] for row in arms[arm].values()):
                raise ValueError(f"{name}: {arm} wrote more tokens than the limit of the run allows. Give every arm "
                                 "the larger limit with --tokens instead of --work-tokens")
        if any(row.get("rules", known) != known for row in arms[new].values()):
            return "no verdict", [f"rules.json was changed after {name} was measured."]
        # An arm that shows a result skips the questions that have none.
        shared = [i for i in arms[new] if i in arms[old]]
        pairs.append(({i: arms[new][i] for i in shared}, {i: arms[old][i] for i in shared}))
    decision, reasons = VERDICTS[lane](pairs, cases, suite, rules[lane])
    return decision or "no verdict", reasons


def report(runs, cases, lanes=(), suite=None, note=None, rules=None):
    """The whole text. `runs` maps the name of an export to its judged arms."""
    rules = rules or probe.rules()
    lines = [probe.READ_BEFORE, ""] if suite in ("fourth", "forge") else []
    if note:
        lines.extend([note + " Good results here admit a lane to fresh questions; they do not replace them.", ""])
    for name, arms in runs.items():
        lines.extend([f"## {name}", "", *effort(arms), "", *answerers(arms), *guesses(arms, cases)])
        for lane, new, old in lanes:
            ids = [i for i in arms.get(new, {}) if i in arms.get(old, {})]
            lines.extend(["", f"{new} against {old}: {split(*paired(arms[new], arms[old], ids))}."] if ids else [])
            if lane == "own" and ids:
                lines.extend(shown(arms[new], cases))
        lines.append("")
    if lanes:
        lines.extend([f"## Verdicts by rules.json ({probe.digest(rules)})", "",
                      "Without a passed rule a lane stays off, and \"no difference shown\" is not a pass.", ""])
    for lane, new, old in lanes:
        decision, reasons = verdict(lane, new, old, runs, cases, suite, rules)
        lines.append(f"- {lane}: **{decision}**. " + " ".join(reasons))
    return "\n".join(lines).rstrip()


def lane_arms(text):
    lane, _, arms = text.partition("=")
    new, _, old = arms.rpartition(":")
    if lane not in LANES or not new or not old or new == old:
        raise argparse.ArgumentTypeError("Write LANE=NEW:OLD with a lane of " + ", ".join(LANES))
    return lane, new, old


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--cases", type=Path)
    source.add_argument("--suite", choices=probe.SUITES)
    parser.add_argument("--lane", type=lane_arms, action="append", default=[], metavar="LANE=NEW:OLD")
    parser.add_argument("exports", type=Path, nargs="+")
    args = parser.parse_args()
    cases, note = probe.read_cases(args.cases, args.suite)
    runs = {path.stem: probe.read_run(path, cases) for path in args.exports}
    if len(runs) < len(args.exports):
        parser.error("Two exports have the same name")
    print(report(runs, cases, args.lane, args.suite, note))


if __name__ == "__main__":
    main()
