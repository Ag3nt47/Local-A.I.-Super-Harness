"""Small projects with failing tests, solved by one local model in three ways.

plain    a usual tool loop: the whole project and every log in one growing
         conversation, free-form replies, and the model decides when it is done
files    no tools at all: the model sees the project and the failing tests,
         answers with whole files, and starts afresh until the tests pass
harness  `lash work` with the same model, tools and time

All get the same goal, time limit and sandbox-free checks. The original tests
and extra cases that no model sees decide, never the model or the harness.

A long project (`--tasks`) has milestones. Each counts when its test and its
hidden program both pass. Guards are behavior that worked before; they are
reported but earn nothing.

A model server that dies ends the script. It is never a failed task.
"""
import argparse, json, os, pathlib, re, signal, subprocess, sys, tempfile, time, urllib.request

HERE = pathlib.Path(__file__).parent


class ServerLost(Exception):
    pass


def ready(args, wait=600):
    """A server with one slot may still be busy with a reply nobody waits for."""
    body = {"model": args.model, "messages": [{"role": "user", "content": "Hi"}], "max_tokens": 1}
    request = urllib.request.Request(args.base + "/chat/completions", json.dumps(body).encode(), {"content-type": "application/json"})
    try:
        with urllib.request.urlopen(request, timeout=wait) as response:
            response.read()
    except Exception as why:
        raise ServerLost(f"{type(why).__name__}: {why}") from why


def lay(task, to):
    for path, text in task["files"].items():
        at = to / path
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_text(text)


def shell(command, cwd, limit=20):
    # A session of its own, so that the end of time stops the program and not
    # only the shell around it: one left behind went on to take 7 GB.
    with subprocess.Popen(command, cwd=cwd, shell=isinstance(command, str), stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, text=True, start_new_session=True,
                          env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}) as run:
        try:
            out, err = run.communicate(timeout=limit)
            return run.returncode, out + err
        except subprocess.TimeoutExpired:
            os.killpg(run.pid, signal.SIGKILL)
            run.communicate()
            return 1, "timed out"


def judge(task, folder):
    """The tests as they were, then the cases kept back."""
    for path, text in task["files"].items():
        if path.startswith("test"):
            (folder / path).parent.mkdir(parents=True, exist_ok=True)
            (folder / path).write_text(text)
    if "milestones" in task:
        runner = ["node", "-e"] if task["language"].startswith("java") else [sys.executable, "-c"]
        met = lambda m: not shell(m["test"], folder)[0] and not shell([*runner, m["held"]], folder)[0]
        reached = [m["name"] for m in task["milestones"] if not m.get("guard") and met(m)]
        kept = all(met(m) for m in task["milestones"] if m.get("guard"))
        return {"solved": kept and len(reached) == sum(not m.get("guard") for m in task["milestones"]),
                "milestones": len(reached), "reached": reached, "guards": kept}
    if shell(task["check"], folder)[0]:
        return False
    for module, expression, want in task["held"]:
        if module == "js":
            code, out = shell(["node", "-e", f"process.stdout.write({expression})"], folder)
            if code or out != want:
                return False
            continue
        program = (f"import json\nfrom {module} import *\nplain = lambda v: json.loads(json.dumps(v))\n"
                   f"assert plain({expression}) == plain(json.loads({json.dumps(json.dumps(want))}))")
        if shell([sys.executable, "-c", program], folder)[0]:
            return False
    return True


SYSTEM = """You are a coding agent. Work on the project until the goal is reached.
Call one tool per message by writing a JSON object such as {"tool": "read_file", "path": "a.py"}.
Tools:
read_file(path)
search(text)
edit_file(path, find, replace): replace text that appears once in the file
write_file(path, content)
run_tests()
done(): when the goal is reached and the tests pass"""


def plain(task, folder, args):
    def ask(messages):
        body = {"model": args.model, "messages": messages, "temperature": 0, "max_tokens": 1200, "stream": False}
        request = urllib.request.Request(args.base + "/chat/completions", json.dumps(body).encode(), {"content-type": "application/json"})
        with urllib.request.urlopen(request, timeout=max(5, deadline - time.time())) as response:
            return json.load(response)["choices"][0]["message"]["content"] or ""

    def act(call):
        name = call.get("tool") or call.get("name")
        call = {**call, **(call.get("args") or call.get("arguments") or {})}
        if name == "run_tests":
            return shell(task["check"], folder)[1]
        if name == "search":
            return "\n".join(f"{p.relative_to(folder)}:{n}: {line}" for p in sorted(folder.rglob("*")) if p.is_file()
                             for n, line in enumerate(p.read_text().splitlines(), 1) if call["text"] in line) or "nothing found"
        at = (folder / call["path"]).resolve()
        if not at.is_relative_to(folder.resolve()):
            return "outside the project"
        if name == "read_file":
            return at.read_text()
        if name == "write_file":
            at.parent.mkdir(parents=True, exist_ok=True)
            at.write_text(call["content"])
            return "written"
        if name == "edit_file":
            text = at.read_text()
            if text.count(call["find"]) != 1:
                return f"find appears {text.count(call['find'])} times"
            at.write_text(text.replace(call["find"], call["replace"]))
            return "edited"
        return f"unknown tool {name}"

    deadline = time.time() + args.limit
    listing = "\n\n".join(f"{p}:\n{t}" for p, t in task["files"].items())
    messages = [{"role": "system", "content": SYSTEM},
                {"role": "user", "content": f"Goal: {task['goal']}\n\nProject files:\n{listing}\n\nTests now:\n{shell(task['check'], folder)[1]}"}]
    calls = 0
    while calls < args.calls and time.time() < deadline:
        try:
            reply = ask(messages)
        except Exception as why:  # Out of context or time ends a plain loop.
            return calls, f"{type(why).__name__}"
        calls += 1
        messages.append({"role": "assistant", "content": reply})
        found = re.search(r"\{.*\}", reply, re.S)
        try:
            call, _ = json.JSONDecoder(strict=False).raw_decode(found.group(0) if found else "")
            if (call.get("tool") or call.get("name")) == "done":
                return calls, "said done"
            result = act(call)
        except Exception as why:
            result = f"{type(why).__name__}: {why}"
        messages.append({"role": "user", "content": result})
    return calls, "limit"


FILES = """You fix small projects. Find what is wrong, then write every file that must change.
Write each file whole: its path alone on a line, then its full content in one code block.
Do not change the tests."""


def written(reply, task):
    """The files in a reply, by the path above each code block or on its first line."""
    found = {}
    sources = [p for p in task["files"] if not p.startswith("test") and p.endswith((".py", ".js")) and task["files"][p]]
    for block in re.finditer(r"([^\n]*)\n*```[^\n]*\n(.*?)(?:\n```|\Z)", reply, re.S):
        above, body = block.groups()
        named = re.search(r"[\w./-]+\.(?:py|js)\b", above) or re.match(r"\s*(?:#|//)\s*([\w./-]+\.(?:py|js))\s*\n", body)
        path = named.group(named.lastindex or 0).removeprefix("./") if named else sources[0] if len(sources) == 1 else None
        if path and not path.startswith(("test", "/")) and ".." not in path:
            found[path] = body.rstrip() + "\n"
    return found


def files(task, folder, args):
    deadline, calls = time.time() + args.limit, 0
    while calls < args.calls and time.time() < deadline:
        failed, log = shell(task["check"], folder)
        if not failed:
            return calls, "tests pass"
        listing = "\n\n".join(f"{p.relative_to(folder)}\n```\n{p.read_text()}```" for p in sorted(folder.rglob("*"))
                              if p.is_file() and p.stat().st_size)
        body = {"model": args.model, "temperature": 0 if not calls else 0.5, "seed": calls, "max_tokens": 1200, "stream": False,
                "messages": [{"role": "system", "content": FILES},
                             {"role": "user", "content": f"Goal: {task['goal']}\n\n{listing}\n\nThe tests say:\n{log[-2000:]}"}]}
        request = urllib.request.Request(args.base + "/chat/completions", json.dumps(body).encode(), {"content-type": "application/json"})
        try:
            with urllib.request.urlopen(request, timeout=max(5, deadline - time.time())) as response:
                reply = json.load(response)["choices"][0]["message"]["content"] or ""
        except Exception as why:
            return calls, type(why).__name__
        calls += 1
        for path, text in written(reply, task).items():
            (folder / path).parent.mkdir(parents=True, exist_ok=True)
            (folder / path).write_text(text)
    return calls, "limit"


WAYS = {"plain": plain, "files": files}


def harness(task, folder, args):
    command = [args.lash, "work", "--project", str(folder), "--base", args.base, "--model", args.model, "--quiet",
               "--check", task["check"], "--budget", str(args.limit), "--limit", "20", "--sandbox", args.sandbox,
               "--apply", *(["--forget"] if not args.learn else []), *args.extra, task["goal"]]
    done = subprocess.run(command, capture_output=True, text=True)
    run = re.search(r"in run (\S+)", done.stderr)
    said = done.stderr.strip().splitlines()[:1]
    if not run:
        # Without a sandbox, for example. The model was never asked.
        raise SystemExit("lash did not start: " + (" ".join(said) or f"exit code {done.returncode}"))
    # A result the harness holds back still counts as its own verdict.
    trace = pathlib.Path(os.environ["LASH_HOME"]) / "runs" / run.group(1) / "trace.jsonl"
    end = [json.loads(line) for line in trace.read_text().splitlines()][-1]
    if "milestones" in task and end["result"] in ("partial", "unverified"):
        # Part of a long project is worth having. A person would apply it too.
        subprocess.run([args.lash, "apply", "--yes", run.group(1)], capture_output=True)
    return end["calls"], end["result"]


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("way", choices=["plain", "files", "harness"])
    ask.add_argument("--base", default="http://127.0.0.1:11434/v1")
    ask.add_argument("--model", required=True)
    ask.add_argument("--lash", default="target/release/lash")
    ask.add_argument("--limit", type=int, default=300, help="seconds per task")
    ask.add_argument("--sandbox", default="auto")
    ask.add_argument("--only", nargs="*")
    ask.add_argument("--learn", action="store_true")
    ask.add_argument("--out")
    ask.add_argument("--tasks", nargs="*", default=[str(HERE / "tasks.json")], help="files with tasks or long projects")
    ask.add_argument("--calls", type=int, default=24, help="replies a way other than the harness may use")
    ask.add_argument("--extra", nargs="*", default=[])
    args = ask.parse_args()
    if args.way == "harness":
        os.environ.setdefault("LASH_HOME", tempfile.mkdtemp(prefix="lash-eval-"))
    rows = []
    # A run that was cut short goes on where it stopped.
    if args.out and os.path.exists(args.out):
        rows = [json.loads(line) for line in open(args.out)]
        rows = [r for r in rows if (r["way"], r["model"]) == (args.way, args.model)]
    for task in (t for path in args.tasks for t in json.loads(pathlib.Path(path).read_text())):
        if args.only and task["id"] not in args.only or any(r["id"] == task["id"] for r in rows):
            continue
        with tempfile.TemporaryDirectory(prefix="agent-") as folder:
            folder = pathlib.Path(folder)
            lay(task, folder)
            ready(args)
            start = time.time()
            calls, end = WAYS.get(args.way, harness)(task, folder, args)
            seconds = round(time.time() - start, 1)
            ready(args)
            score = judge(task, folder)
            row = {"id": task["id"], "way": args.way, "model": args.model,
                   **(score if isinstance(score, dict) else {"solved": score}),
                   "end": end, "calls": calls, "seconds": seconds}
        rows.append(row)
        print(json.dumps(row), flush=True)
        if args.out:
            with open(args.out, "a") as out:
                out.write(json.dumps(row) + "\n")
    steps = f", {sum(r['milestones'] for r in rows)} milestones" if rows and "milestones" in rows[0] else ""
    print(f"{args.model} {args.way}: {sum(r['solved'] for r in rows)}/{len(rows)}{steps} in {sum(r['seconds'] for r in rows):.0f} s", file=sys.stderr)


if __name__ == "__main__":
    main()
