"""Small projects with failing tests, solved by one local model in two ways.

plain    a usual tool loop: the whole project and every log in one growing
         conversation, free-form replies, and the model decides when it is done
harness  `lash work` with the same model, tools and time

Both get the same goal, time limit and sandbox-free checks. The original tests
and extra cases that no model sees decide, never the model or the harness.
"""
import argparse, json, os, pathlib, re, subprocess, sys, tempfile, time, urllib.request

HERE = pathlib.Path(__file__).parent
TASKS = json.loads((HERE / "tasks.json").read_text())


def lay(task, to):
    for path, text in task["files"].items():
        at = to / path
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_text(text)


def shell(command, cwd, limit=20):
    try:
        done = subprocess.run(command, cwd=cwd, capture_output=True, text=True, timeout=limit,
                              shell=isinstance(command, str), env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"})
        return done.returncode, done.stdout + done.stderr
    except subprocess.TimeoutExpired:
        return 1, "timed out"


def judge(task, folder):
    """The tests as they were, then the cases kept back."""
    for path, text in task["files"].items():
        if path.startswith("test"):
            (folder / path).parent.mkdir(parents=True, exist_ok=True)
            (folder / path).write_text(text)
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
    while calls < 24 and time.time() < deadline:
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


def harness(task, folder, args):
    command = [args.lash, "work", "--project", str(folder), "--base", args.base, "--model", args.model, "--quiet",
               "--check", task["check"], "--budget", str(args.limit), "--limit", "20", "--sandbox", args.sandbox,
               "--apply", *(["--forget"] if not args.learn else []), *args.extra, task["goal"]]
    done = subprocess.run(command, capture_output=True, text=True)
    run = re.search(r"in run (\S+)", done.stderr)
    said = done.stderr.strip().splitlines()[:1]
    if not run:
        return 0, " ".join(said)
    # A result the harness holds back still counts as its own verdict.
    trace = pathlib.Path(os.environ["LASH_HOME"]) / "runs" / run.group(1) / "trace.jsonl"
    end = [json.loads(line) for line in trace.read_text().splitlines()][-1]
    return end["calls"], end["result"]


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("way", choices=["plain", "harness"])
    ask.add_argument("--base", default="http://127.0.0.1:11434/v1")
    ask.add_argument("--model", required=True)
    ask.add_argument("--lash", default="target/release/lash")
    ask.add_argument("--limit", type=int, default=300, help="seconds per task")
    ask.add_argument("--sandbox", default="auto")
    ask.add_argument("--only", nargs="*")
    ask.add_argument("--learn", action="store_true")
    ask.add_argument("--out")
    ask.add_argument("--extra", nargs="*", default=[])
    args = ask.parse_args()
    if args.way == "harness":
        os.environ.setdefault("LASH_HOME", tempfile.mkdtemp(prefix="lash-eval-"))
    rows = []
    # A run that was cut short goes on where it stopped.
    if args.out and os.path.exists(args.out):
        rows = [json.loads(line) for line in open(args.out)]
        rows = [r for r in rows if (r["way"], r["model"]) == (args.way, args.model)]
    for task in TASKS:
        if args.only and task["id"] not in args.only or any(r["id"] == task["id"] for r in rows):
            continue
        with tempfile.TemporaryDirectory(prefix="agent-") as folder:
            folder = pathlib.Path(folder)
            lay(task, folder)
            start = time.time()
            calls, end = (plain if args.way == "plain" else harness)(task, folder, args)
            row = {"id": task["id"], "way": args.way, "model": args.model, "solved": judge(task, folder),
                   "end": end, "calls": calls, "seconds": round(time.time() - start, 1)}
        rows.append(row)
        print(json.dumps(row), flush=True)
        if args.out:
            with open(args.out, "a") as out:
                out.write(json.dumps(row) + "\n")
    print(f"{args.model} {args.way}: {sum(r['solved'] for r in rows)}/{len(rows)} in {sum(r['seconds'] for r in rows):.0f} s", file=sys.stderr)


if __name__ == "__main__":
    main()
