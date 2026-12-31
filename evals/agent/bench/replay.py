"""Ask a real model what a prompt from a trace, or a perfect prompt, is worth.

usage: python3 evals/agent/bench/replay.py TRACE... --model ID [--base URL]
           [--ending old names names+text] [--key KEY.json] [--limit 20] [--dry] [--out FILE]
       python3 evals/agent/bench/replay.py --ceiling evals/agent/long/*.json --model ID
           [--only a-calc] [--most 3] [--samples 2] [--lash PROGRAM] [--dry] [--out FILE]

The first form sends each prompt with each ending and compares the replies:

old         the model chooses what to write
names       the last lines name up to three functions
names+text  the same, with the text of the first of them just above

The second form builds for each step of an open project a prompt with its right
rule and names the functions that differ in the solution. It applies each reply
in a temporary folder and runs the visible test and the hidden program. That is
the most the loop could hope for. It uses the solution, and says so.

Code of the model runs only inside of `lash work`, in its sandbox.
"""
import argparse
import json
import os
import pathlib
import re
import shlex
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

import audit
import common
import sim

ENDINGS = ("old", "names", "names+text")
WARNING = "diagnosis, uses the solution"
ROOM = 1600
# The first line of what a prompt asks for at its end.
_ASKS = re.compile(r"^(?:A change to .* alone did not help\.|Write the method `|Say in one sentence what is wrong\.|Write (?:the whole|only|the corrected|each) )")


# Endings. The words are those of src/agent/engine/prompt.rs.

def language(path):
    return "python" if path.endswith(".py") else "javascript"


def old_ending(path):
    return ("Say in one sentence what is wrong. Then write each function you change, in full, "
            f"in one ```{language(path)} block.")


def outline(files, name):
    """The first lines of a class and its method, as the file has them."""
    if "." not in name:
        return ""
    for file in files.values():
        found = {d.name: d for d in common.definitions(file.path, file.text)}
        if name in found and name.rsplit(".", 1)[0] in found:
            lines = file.text.split("\n")
            heads = [lines[found[n].start].rstrip() for n in (name.rsplit(".", 1)[0], name)]
            return f"Write the method `{name}` like this:\n" + "\n".join(heads) + "\n"
    return ""


def naming(files, places):
    """`places` are pairs of path and name, the likeliest first."""
    listed = [f"`{name}` ({path})" for path, name in places]
    out = next(filter(None, (outline(files, name) for _, name in places)), "") + "Say in one sentence what is wrong. "
    if len(places) == 1:
        out += f"Write the whole corrected function {listed[0]}. If another function must change with it, write that one too."
    else:
        out += f"Then write only the functions that change, at most two, each whole. Most likely: {', '.join(listed)}."
    start = "`def` or `class`" if places[0][0].endswith(".py") else "`function` or `class`"
    return out + f" Begin the block with {start}, never with the start of the file."


def split(user):
    """A prompt without what it asks for at its end. None where it asks for a
    new file or for JSON, which no ending of ours fits."""
    lines = user.rstrip("\n").split("\n")
    first = max(lines.index("# Now") if "# Now" in lines else 0, len(lines) - 12)
    at = next((i for i in range(first, len(lines)) if _ASKS.match(lines[i])), None)
    return None if at is None or "DONE." in lines[-1] else "\n".join(lines[:at]) + "\n"


def places_for(event, parts, files, key):
    """Up to three functions to name: those of the key, else those the trace
    names, else those the test calls. Only what the prompt shows whole."""
    test, part = common.task(parts)
    step = common.step_of(common.key_of(key), test) if key else None
    shown = [(f.path, n) for f in files.values() if not f.fixed for n in common.functions(f.path, f.text)
             if common.whole(f, n)]
    if step:
        wanted = [(c["path"], c["name"]) for c in audit.changes(key, step) if c["old"]]
    else:
        wanted = common.places(event, parts)
    if not wanted:
        called = part.partition("\nThe test, from ")[2] + common.section(parts, "# Now").partition("What the test called, and")[2]
        first = {(p, n): m.start() for p, n in shown if (m := re.search(rf"\b{re.escape(n.rsplit('.', 1)[-1])}\(", called))}
        wanted = sorted(first, key=first.get)
    out = [place for named in wanted for place in shown if common.match(named, *place)]
    return list(dict.fromkeys(out))[:3]


def prompts(events, projects):
    """What there is to compare in a trace: test, system text, front, places
    and files. Also how many prompts were left out."""
    goal = next((e["goal"] for e in events if e["kind"] == "start"), "")
    key = next((p for p in projects if p["goal"].strip() == goal.strip()), None)
    out, left = [], 0
    for e in filter(common.work, events):
        parts = common.sections(e["user"], e.get("shown"))
        files, front = common.files_shown(parts), split(e["user"])
        places = places_for(e, parts, files, key) if front else []
        if places:
            out.append((common.task(parts)[0] or "goal", e["system"], front, places, files))
        else:
            left += 1
    return out, left


def ended(front, ending, places, files):
    if ending == "old":
        return front + old_ending(places[0][0])
    extra = ""
    if ending == "names+text":
        path, name = places[0]
        extra = f"`{name}` in {path} is now:\n```\n{common.whole(files[path], name)}\n```\n"
    return front + extra + naming(files, places)


# Asking

def ask(base, model, system, user, heat=0.0, seed=1, limit=900):
    """One reply as {text, tokens, counted, seconds, cut}."""
    body = {"model": model, "stream": False, "max_tokens": ROOM, "temperature": heat, "seed": seed,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    head = {"content-type": "application/json"}
    if os.environ.get("LASH_UPSTREAM_KEY"):
        head["authorization"] = "Bearer " + os.environ["LASH_UPSTREAM_KEY"]
    start = time.monotonic()
    request = urllib.request.Request(base.rstrip("/") + "/chat/completions", json.dumps(body).encode(), head)
    with urllib.request.urlopen(request, timeout=limit) as response:
        data = json.load(response)
    seconds = time.monotonic() - start
    text = data["choices"][0]["message"]["content"] or ""
    count = (data.get("usage") or {}).get("completion_tokens")
    return {"text": text, "tokens": count or sim.tokens(text), "counted": bool(count), "seconds": round(seconds, 1),
            "cut": data["choices"][0].get("finish_reason") == "length"}


def measure(reply, places):
    """What a reply holds, beside its length."""
    names = common.written(reply["text"], places[0][0])
    return {"code": bool(common.blocks(reply["text"])), "top": common.from_the_top(reply["text"]),
            "only": bool(names) and all(any(common.same(n, own) for _, own in places) for n in names)}


def compare(found, endings, base, model, keep):
    """Send each prompt with each ending. The order of the endings turns, since
    a server that keeps the front of a prompt answers the later ones sooner."""
    rows = []
    for at, (test, system, front, places, files) in enumerate(found):
        for i in range(len(endings)):
            ending = endings[(at + i) % len(endings)]
            reply = ask(base, model, system, ended(front, ending, places, files))
            row = {"prompt": at, "test": test, "ending": ending, "places": places, **measure(reply, places), **reply}
            rows.append(row)
            keep(row)
            print(f"{at + 1}. {test}, {ending}: {row['tokens']} tokens, {row['seconds']} s, only named {yes(row['only'])}, "
                  f"from the top {yes(row['top'])}, read as code {yes(row['code'])}{', CUT' if row['cut'] else ''}", flush=True)
    return rows


def yes(value):
    return "yes" if value else "no"


def middle(values):
    values = sorted(values)
    half = len(values) // 2
    return values[half] if len(values) % 2 else (values[half - 1] + values[half]) / 2


def totals(rows, endings):
    out = []
    for ending in endings:
        own = [r for r in rows if r["ending"] == ending]
        if own:
            count = lambda name: f"{sum(r[name] for r in own)}/{len(own)}"
            out.append(f"total {ending}: tokens {sum(r['tokens'] for r in own)}, median {middle([r['tokens'] for r in own]):g}; "
                       f"seconds {sum(r['seconds'] for r in own):.0f}; only named {count('only')}; "
                       f"from the top {count('top')}; read as code {count('code')}; cut {count('cut')}")
    if rows and not all(r["counted"] for r in rows):
        out.append("The server counted no tokens. The numbers are characters / 3.75.")
    return out


# The ceiling

def coder():
    """The system text of the loop, read from its source, so that it is today's."""
    source = (common.ROOT / "src/agent/engine/prompt.rs").read_text(encoding="utf-8")
    text = re.search(r'const CODER: &str = "(.*?)";', source, re.S)[1]
    return re.sub(r"\\\n\s*", "", text).replace("\\n", "\n").replace('\\"', '"')


_VALUE = re.compile(r"^(?:export\s+)?(?:class\s+([\w$]+)|(?:(?:const|let|var)\s+)?([\w$]+)\s*=(?!=)(?!\s*require\())", re.M)


def beside(project, changes):
    """New classes and values the changed functions rest on, as pairs of path
    and name. They are no functions, so `changes` does not list them."""
    out = []
    for path in dict.fromkeys(c["path"] for c in changes if c["name"]):
        own = [c for c in changes if c["path"] == path]
        before, after = ({a or b for a, b in _VALUE.findall(p[path])} for p in (project["files"], project["solution"]))
        known = set(common.functions(path, project["solution"][path])) | {c["name"].split(".")[0] for c in own}
        out += [(path, name) for name in sorted(after - before - known)
                if any(re.search(rf"(?<![\w$]){re.escape(name)}(?![\w$])", c["new"]) for c in own)]
    return out


def asking(files, changes, more=()):
    """What a perfect prompt asks for: every change of the solution, by name,
    and in `more` the new classes and values that go with them."""
    if len(changes) == 1 and changes[0]["old"] and not more:
        return naming(files, [(changes[0]["path"], changes[0]["name"])])
    if len(changes) == 1 and changes[0]["name"] is None:
        path = changes[0]["path"]
        return f"The file {path} does not exist yet. Write all of it in one ```{language(path)} block."
    paths = list(dict.fromkeys(c["path"] for c in changes))
    listed = "\n".join(f"- all of {c['path']}, which does not exist yet" if c["name"] is None else
                       f"- `{c['name']}` in {c['path']}" + ("" if c["old"] else ", which does not exist yet") for c in changes)
    listed += "".join(f"\n- `{name}` in {path}, which does not exist yet and is no function" for path, name in more)
    lead = "//" if language(paths[0]) == "javascript" else "#"
    out = f"Say in one sentence what is wrong. Then write each of these, whole:\n{listed}\n"
    if len(paths) == 1:
        out += f"Write one ```{language(paths[0])} block."
    else:
        out += (f"Write one ```{language(paths[0])} block for each file. The first line of a block names its file: "
                + ", ".join(f"`{lead} {path}`" for path in paths) + ".")
    return out + " Write a method inside of its class." * any("." in (c["name"] or "") for c in changes)


def perfect(project, milestone, rule, changes):
    """A prompt that shows the project as it starts, the right rule, and names
    each function and file of `changes`. None if the test passes already."""
    path, one = common.test_file(milestone)
    source = project["files"][path]
    if one:
        lines = source.split("\n")
        at = next(d for d in common.definitions(path, source) if d.name.rsplit(".", 1)[-1] == one)
        source = "\n".join(lines[at.start:at.end])
    with tempfile.TemporaryDirectory(prefix="bench-") as folder:
        common.lay(project["files"], folder)
        code, said = common.shell(milestone["test"], folder)
        said = said.replace(str(pathlib.Path(folder).resolve()) + "/", "").replace(folder + "/", "")
    if code == 0:
        return None
    files = {p: common.File(p, text, True, False) for p, text in project["files"].items()
             if text.strip() and not p.startswith(("test/", "tests/"))}
    show = "\n".join(f"== {p}\n{f.text}" for p, f in files.items())
    return (f"# The whole request\n{project['goal']}\n\n# Current content\n{show}\n# Your part now\n"
            f"Make the test {one or path} pass.\n{rule}\nThe test, from {path}:\n```\n{source.strip(chr(10))}\n```\n\n"
            f"# Now\nThe check fails:\n{said[-1800:].strip()}\n{asking(files, changes, beside(project, changes))}")


def model_answer(project, changes):
    """The files of the solution that a step needs, as a reply would hold them."""
    paths = dict.fromkeys(c["path"] for c in changes)
    lead = "//" if project["language"] == "javascript" else "#"
    return "".join(f"```{project['language']}\n{lead} {path}\n{project['solution'][path]}```\n" for path in paths)


def judge(lash, home, project, milestone, goal, changes, reply):
    """Whether a reply passes the visible test, and the hidden program too.
    `lash work` reads it, applies it and runs both in its sandbox: a canned
    server hands it over as the only reply of the run. The plan names the files
    of the step, as the prompt did. The hidden program never lies in the
    project: a reply could land on it, and the code of a reply could change it."""
    def answers(body):
        text = sim.questions(*(m["content"] for m in body["messages"]))
        return (reply if text is None else text), "stop"

    server, base = sim.serve(answers=answers)
    hidden = shlex.join(["python3" if project["language"] == "python" else "node",
                         "-c" if project["language"] == "python" else "-e", milestone["held"]])
    try:
        with tempfile.TemporaryDirectory(prefix="bench-") as top:
            folder = pathlib.Path(top, "project")
            common.lay(project["files"], folder)
            plan = pathlib.Path(top, "plan.json")
            plan.write_text(json.dumps({"steps": [{"goal": goal, "files": list(dict.fromkeys(c["path"] for c in changes))}]}), encoding="utf-8")
            command = [str(lash), "work", "--project", str(folder), "--base", base, "--model", "canned", "--quiet", "--forget",
                       "--limit", "20", "--units", "1", "--plan", str(plan), "--check", milestone["test"], "--check", hidden, goal]
            env = {k: v for k, v in os.environ.items() if not k.startswith("LASH_")}
            known = set(home.glob("runs/*"))
            done = subprocess.run(command, capture_output=True, text=True, timeout=300, env={**env, "LASH_HOME": str(home)})
            traces = [r / "trace.jsonl" for r in home.glob("runs/*") if r not in known]
            events = common.trace(traces[0]) if traces else []
            if not events or events[-1]["kind"] != "end":
                raise RuntimeError("lash could not judge the reply: " + done.stderr.strip()[-300:])
            # The second check runs only where the first has passed, and the
            # first fails on the files as they start.
            test = any(e["kind"] == "check" and e["command"] == hidden for e in events)
            return test, events[-1]["result"] == "verified"
    finally:
        server.shutdown()
        server.server_close()


def ceiling(projects, args, keep):
    """Ask for each step of the projects with all the help there can be."""
    say = lambda text: print(f"{WARNING}: {text}", flush=True)
    rows, steps, wide, refused = [], 0, 0, 0
    with tempfile.TemporaryDirectory(prefix="bench-home-") as home:
        for project in projects:
            for step in common.key_of(project):
                milestone = step.milestone
                if milestone.get("guard"):
                    continue
                changes = common.needed(project, milestone)
                if len(changes) > args.most:
                    wide += 1
                    continue
                goal = f"{step.rule}. {common.rules(project['goal'])[step.rule]}"
                user = perfect(project, milestone, goal, changes)
                title = f"{project['id']}, {milestone['name']} ({len(changes)} changes in the solution)"
                if user is None:
                    say(f"{title}: passes from the start, left out")
                    continue
                # A step whose solution cannot be read or applied tells nothing
                # about a model. It would count as a failure of any reply.
                if not args.dry and judge(args.lash, pathlib.Path(home), project, milestone, goal, changes,
                                          model_answer(project, changes)) != (True, True):
                    refused += 1
                    say(f"{title}: left out, `lash` does not get the solution itself to pass")
                    continue
                steps += 1
                if args.dry:
                    say(title)
                    print(f"{coder()}\n\n{user}\n")
                    continue
                for sample in range(args.samples):
                    reply = ask(args.base, args.model, coder(), user, 0.3 + 0.15 * sample if sample else 0.0, sample + 1)
                    test, both = judge(args.lash, pathlib.Path(home), project, milestone, goal, changes, reply["text"])
                    row = {"project": project["id"], "step": milestone["name"], "sample": sample, "changes": len(changes),
                           "test": test, "both": both, "uses": WARNING, **reply}
                    rows.append(row)
                    keep(row)
                    say(f"{title}, reply {sample + 1}: test {'passes' if test else 'fails'}, "
                        f"hidden program {'passes' if both else 'fails' if test else 'not run'}, {reply['tokens']} tokens, {reply['seconds']} s")
    say(f"{steps} steps asked, {wide} left out because the solution changes more than {args.most} functions for them, "
        + ("not checked whether `lash` can apply the solution" if args.dry else f"{refused} because `lash` cannot apply the solution"))
    if rows:
        some = {(r["project"], r["step"]) for r in rows if r["both"]}
        say(f"total: {sum(r['test'] for r in rows)} of {len(rows)} replies pass the test, {sum(r['both'] for r in rows)} the hidden program too; "
            f"{len(some)} of {steps} steps passed at least once")
    return rows


def main():
    ask_ = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask_.add_argument("traces", nargs="*", metavar="TRACE")
    ask_.add_argument("--ceiling", nargs="+", metavar="PROJECTS", help="files with open long projects")
    ask_.add_argument("--model", default="local")
    ask_.add_argument("--base", default="http://127.0.0.1:11434/v1")
    ask_.add_argument("--ending", nargs="+", choices=ENDINGS, default=list(ENDINGS))
    ask_.add_argument("--key", nargs="+", default=[], help="files that say which functions a step needs")
    ask_.add_argument("--limit", type=int, default=20, help="prompts to compare, spread over the traces")
    ask_.add_argument("--only", nargs="*", help="projects for --ceiling")
    ask_.add_argument("--most", type=int, default=3, help="leave out steps for which the solution changes more")
    ask_.add_argument("--samples", type=int, default=2)
    ask_.add_argument("--lash", default=str(common.LASH))
    ask_.add_argument("--dry", action="store_true", help="print the prompts and send nothing")
    ask_.add_argument("--out", help="add each reply to this file")
    args = ask_.parse_args()
    if bool(args.traces) == bool(args.ceiling):
        ask_.error("name traces, or --ceiling with files of projects")

    def keep(row):
        if args.out:
            with open(args.out, "a", encoding="utf-8") as file:
                file.write(json.dumps(row) + "\n")

    if args.ceiling:
        if not args.dry and not pathlib.Path(args.lash).is_file():
            ask_.error(f"{args.lash} is not there. Build it, or name one with --lash")
        ceiling([p for path in args.ceiling for p in common.projects(path) if not args.only or p["id"] in args.only], args, keep)
        return 0
    projects = [p for path in args.key for p in common.projects(path)]
    found, left = [], 0
    for path in args.traces:
        more, without = prompts(common.trace(path), projects)
        found, left = found + more, left + without
    # Spread evenly, or the first run alone would fill the limit.
    if len(found) > args.limit:
        found = [found[i * len(found) // args.limit] for i in range(args.limit)]
    print(f"{len(found)} prompts to compare. {left} left out: they ask for a new file or JSON, or have no function to name.")
    if args.dry:
        for test, system, front, places, files in found:
            for ending in args.ending:
                print(f"\n===== {test}, {ending}\n{system}\n\n{ended(front, ending, places, files)}")
        return 0
    rows = compare(found, args.ending, args.base, args.model, keep)
    print("\n".join(totals(rows, args.ending)))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except urllib.error.URLError as why:
        sys.exit(f"The server did not answer: {why}")
