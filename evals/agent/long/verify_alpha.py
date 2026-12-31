"""Prove every project in alpha.json: what fails at the start, and that the solution reaches everything.

Usage: python3 verify_alpha.py [-v] [id ...]
"""
import difflib
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
ENV = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
VERBOSE = "-v" in sys.argv


def sh(cmd, cwd):
    done = subprocess.run(cmd, shell=isinstance(cmd, str), cwd=cwd, env=ENV, timeout=60,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    return done.returncode == 0, done.stdout


def held(rec, item, cwd, how):
    """Run a held program inline and from a file outside the project: both must agree."""
    tool, flag, ext = ("python3", "-c", ".py") if rec["language"] == "python" else ("node", "-e", ".js")
    if how == "inline":
        return sh([tool, flag, item["held"]], cwd)
    with tempfile.TemporaryDirectory() as other:
        path = pathlib.Path(other) / ("held" + ext)
        path.write_text(item["held"])
        return sh([tool, str(path)], cwd)


def lay(files, root):
    for name, text in files.items():
        path = pathlib.Path(root) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)


def changed(rec):
    count = 0
    for name, text in rec["solution"].items():
        old = rec["files"].get(name, "").splitlines()
        for tag, a, b, c, d in difflib.SequenceMatcher(None, old, text.splitlines(), False).get_opcodes():
            if tag != "equal":
                count += max(b - a, d - c)
    return count


def verify(rec):
    bad, items = [], rec["milestones"]

    def need(ok, text, out=""):
        if not ok:
            bad.append(text + ("\n" + out.strip()[-300:] if out else ""))

    words, lines = len(rec["goal"].split()), changed(rec)
    need(rec["id"].startswith("a-"), "id prefix")
    need(len(items) == 10, "not ten milestones")
    need(len({m["name"] for m in items}) == len(items), "milestone names repeat")
    need(60 <= words <= 250, "goal has %d words" % words)
    need(80 <= lines <= 250, "%d changed lines" % lines)
    need(sum(bool(m.get("guard")) for m in items) <= 2, "too many guards")
    need(not any("test" in name.split("/")[0] for name in rec["solution"]), "solution touches tests")
    need(all(rec["files"].get(name) != text for name, text in rec["solution"].items()), "solution file unchanged")
    with tempfile.TemporaryDirectory() as root:
        lay(rec["files"], root)
        need(not sh(rec["check"], root)[0], "check passes at the start")
        for m in items:
            guard = bool(m.get("guard"))
            ok, out = sh(m["test"], root)
            need(ok == guard, "start: visible test of '%s' %s" % (m["name"], "passes" if ok else "fails"), out)
            if VERBOSE and not ok:
                print("  [%s] visible: %s" % (m["name"], reason(out)))
            for how in ("inline", "file"):
                ok, out = held(rec, m, root, how)
                need(ok == guard, "start: held of '%s' %s (%s)" % (m["name"], "passes" if ok else "fails", how), out)
            if VERBOSE and not ok:
                print("  [%s] held:    %s" % (m["name"], reason(out)))
    with tempfile.TemporaryDirectory() as root:
        lay(rec["files"], root)
        lay(rec["solution"], root)
        began = time.time()
        ok, out = sh(rec["check"], root)
        took = time.time() - began
        need(ok, "solved: check fails", out)
        need(took < 5, "check took %.1f s" % took)
        for m in items:
            ok, out = sh(m["test"], root)
            need(ok, "solved: visible test of '%s' fails" % m["name"], out)
            for how in ("inline", "file"):
                ok, out = held(rec, m, root, how)
                need(ok, "solved: held of '%s' fails (%s)" % (m["name"], how), out)
    guards = [m["name"] for m in items if m.get("guard")]
    print("%-4s %-10s %-10s %3d changed lines  %3d words  %2d files  check %.1fs  guards: %s" % (
        "BAD" if bad else "ok", rec["id"], rec["language"], lines, words, len(rec["files"]), took,
        ", ".join(guards) or "none"))
    for text in bad:
        print("  - " + text)
    return not bad


def reason(out):
    lines = [x.strip() for x in out.splitlines() if "Error" in x or "rror:" in x]
    return (lines or ["?"])[-1][:150]


if __name__ == "__main__":
    wanted = [a for a in sys.argv[1:] if a != "-v"]
    records = json.loads((HERE / "alpha.json").read_text())
    good = [verify(r) for r in records if not wanted or r["id"] in wanted]
    if not wanted:
        shape = len(records) == 5 and sum(r["language"] == "javascript" for r in records) >= 2 \
            and len({r["id"] for r in records}) == 5
        print("set of five with two or more in JavaScript:", "yes" if shape else "NO")
        good.append(shape)
    sys.exit(0 if all(good) else 1)
