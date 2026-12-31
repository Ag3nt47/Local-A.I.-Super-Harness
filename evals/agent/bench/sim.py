"""A small simulated model behind a loopback server, for faults of the loop.

usage: python3 evals/agent/bench/sim.py [--port N]

It speaks the llama.cpp dialect and stands in for a model on the projects of
projects.json. The name of the model holds its settings:

    sim:skill=0.4,obey=0.5,repeat=0.6,seed=7

skill   share of the steps that are within its reach
obey    how often it writes only the functions the prompt names
repeat  how often it hands in the same file again while its failed edit is shown
seed    which steps are hard and how its other draws fall

It knows only whether something is there: a file, a rule, a name. It can show
that a loop is broken. It can never show that a real model solves more.
"""
import argparse
import hashlib
import json
import re
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import common

WINDOW = 16384
DEFAULTS = {"skill": 0.4, "obey": 0.5, "repeat": 0.6, "seed": 0}

# Counted over 34 replies of a 3B coding model.
WHOLE_FILES = 27 / 34
TALKS_AFTER = 29 / 34
# As long as the real ones: 260 characters before the code, 165 after it.
BEFORE = ("The test fails because the code does not do yet what the request asks for. The function returns a value that is "
          "not the one the test expects, so it has to be changed. The other functions of the file can stay as they are.\n\n"
          "Here is the updated code:\n")
AFTER = ("\nWith this change the function returns what the test expects. The rest of the code stays as it was before, so the "
         "tests that passed until now should still pass.\n")
# Guesses. How likely it changes a function that must change, by what points
# there. One that only another function calls is not found without a pointer.
CALLED, NAMED, HINTED = 0.9, 0.8, 0.5
# How often a wrong change breaks what worked, and how far beyond its skill it
# finds a change that satisfies the test and not the rule.
BREAKS, NEARLY = 0.3, 1.25


def settings(name):
    """What the name of the model asks for. An unknown name is an error."""
    if not name.startswith("sim"):
        raise ValueError(f"not a simulated model: {name}")
    out = dict(DEFAULTS)
    for pair in filter(None, name.partition(":")[2].split(",")):
        key, _, value = pair.partition("=")
        if key not in out:
            raise ValueError(f"no such setting: {key}")
        out[key] = int(value) if key == "seed" else float(value)
    return out


def name(**given):
    return "sim:" + ",".join(f"{k}={v}" for k, v in {**DEFAULTS, **given}.items())


def tokens(text):
    return max(1, round(len(text) / common.CHARS))


class Sim:
    """One reply to one prompt. Nothing is kept from one to the next."""

    def __init__(self, body, projects):
        self.set = settings(body["model"])
        self.system = "".join(m["content"] for m in body["messages"] if m["role"] == "system")
        self.user = body["messages"][-1]["content"]
        # At heat 0 there is one luck for each step. The text has no say in it.
        self.variant = body.get("seed", 0) if body.get("temperature") else 0
        self.projects = projects

    def luck(self, what, variant=None):
        """A number from 0 to 1 that depends on the step and never on the prompt."""
        key = [self.set["seed"], self.project["id"], self.step["test"], what, self.variant if variant is None else variant]
        return int.from_bytes(hashlib.sha256(json.dumps(key).encode()).digest()[:7], "big") / 2 ** 56

    def reply(self):
        known = questions(self.system, self.user)
        if known is not None:
            return known
        self.parts = common.sections(self.user)
        self.files = common.files_shown(self.parts)
        self.now = common.section(self.parts, "# Now")
        test, self.part = common.task(self.parts)
        found = [(p, s) for p in self.projects for s in p["steps"] if s["test"] == test]
        if not found:
            return "I do not know this project."
        self.project, self.step = found[0]
        self.asked = self.step
        self.step = self.first_rule()
        self.json = self.now.rstrip().endswith("Reply with one JSON object.")
        self.names = common.named(self.parts)
        self.tried = [f for f in self.open() if re.search(r"\btried\d+\b", f.text)]
        if (self.tried or "# So far" in [t for t, _ in self.parts]) and self.luck("repeat") < self.set["repeat"]:
            again = self.tried or self.open()
            if again:
                return self.say([(again[0], again[0].text)], [])
        return self.write(self.changes())

    def open(self):
        return [f for f in self.files.values() if not f.fixed]

    def first_rule(self):
        """The step whose rule stands first. One that is met already in the
        files on show is passed over."""
        for number, _ in common.stated(self.part, self.project["goal"]):
            step = next((s for s in self.project["steps"] if s["rule"] == number), None)
            if step and not all(self.met(c) for c in step["patch"]):
                return step
        return self.asked

    def met(self, change):
        file = self.files.get(change["path"])
        return bool(file) and change["new"].strip() in file.text

    def body(self, change):
        """The function to change, if the prompt shows all of it."""
        file = self.files.get(change["path"])
        if not file or file.fixed:
            return None
        start = common.functions(change["path"], self.project["files"].get(change["path"], "")).get(change["name"], "")
        return common.whole(file, change["name"], [start, common.patched(start, change) or ""])

    def missing(self, path):
        return f"The file {path} does not exist yet." in self.now or self.json and '"write_file"' in self.now and path not in self.files

    def changes(self):
        """The changes it finds of those the step needs."""
        step = self.step
        hard = self.luck("difficulty", "fixed")
        thin = step.get("thin")
        if hard >= self.set["skill"]:
            near = thin and hard < self.set["skill"] * NEARLY
            return [thin] if near and self.finds(thin) and self.body(thin) else []
        if not all(need in self.user for need in step["needs"]):
            return []
        out = []
        for change in step["patch"]:
            file = self.files.get(change["path"])
            there = (file and file.whole or self.missing(change["path"])) if not change["old"] else self.body(change)
            if there and not self.met(change) and self.finds(change):
                out.append(change)
        return out

    def finds(self, change):
        """Whether it sees that this function must change."""
        if not change["old"]:
            return True
        short = change["name"].rsplit(".", 1)[-1]
        test = self.part.partition("\nThe test, from ")[2]
        probe = self.now.partition("What the test called, and what came back.")[2]
        chance = 0.0
        if re.search(rf"\b{short}\(", test):
            chance = CALLED
        elif any(common.same(n, change["name"]) for n in self.names):
            chance = NAMED
        elif re.search(rf"\b{short}\(", probe) or re.search(rf"`[^`]*\b{short}\b", self.part.partition("\nThe test, from ")[0]):
            chance = HINTED
        # A model without limits needs no pointer.
        chance += (1 - chance) * self.set["skill"] ** 4
        return self.luck("finds " + change["name"]) < chance

    def wrong(self):
        """A place for a useless change: what is named, else what the test calls."""
        test = self.part.partition("\nThe test, from ")[2]
        places = [(f, n) for f in self.open() for n in common.functions(f.path, f.text) if common.whole(f, n)]
        for fits in (lambda n: any(common.same(a, n) for a in self.names),
                     lambda n: re.search(rf"\b{re.escape(n.rsplit('.', 1)[-1])}\(", test),
                     lambda n: True):
            for file, name_ in places:
                if fits(name_):
                    return file, name_
        return None

    def write(self, changes):
        """The reply that holds these changes, or a wrong one."""
        for c in changes:
            if not c["old"]:
                return self.say([(self.files.get(c["path"]) or common.File(c["path"], "", True, False), c["new"])], [])
        new = re.search(r"The file (\S+) does not exist yet\.", self.now)
        if new and not changes:
            return self.say([(common.File(new[1], "", True, False), stub(new[1]))], [])
        obeys = bool(self.names) and self.luck("obey") < self.set["obey"]
        if obeys:
            changes = [c for c in changes if any(common.same(n, c["name"]) for n in self.names)]
        texts = {}
        for c in changes:
            file = self.files[c["path"]]
            text = texts.get(c["path"], (file, file.text))[1]
            texts[c["path"]] = file, common.swap(c["path"], text, c["name"], common.patched(self.body(c), c))
        names = [(c["path"], c["name"]) for c in changes]
        if not changes:
            place = self.wrong()
            if not place:
                return "The code that has to change is not on show."
            file, name_ = place
            body = useless(file, name_, self.luck("breaks") < BREAKS)
            texts[file.path] = file, common.swap(file.path, file.text, name_, body)
            names = [(file.path, name_)]
        parts = obeys or self.luck("form") >= WHOLE_FILES or any(not f.whole for f, _ in texts.values())
        return self.say(list(texts.values()), names if parts else [])

    def say(self, texts, names):
        """Files as code blocks with our heading, or only some functions of
        them. In the JSON form one call that does the first of it."""
        if self.json:
            return self.call(texts, names)
        out = BEFORE
        for file, text in texts:
            python = file.path.endswith(".py")
            own = [n for path, n in names if path == file.path]
            if own:
                code = "\n\n".join(alone(file.path, text, n) for n in own) + "\n"
            else:
                heading = next((line[3:] for line in self.now_files() if re.match(rf"== {re.escape(file.path)}\b", line)), file.path)
                code = f"{'#' if python else '//'} {heading}\n{text}"
            out += f"\n```{'python' if python else 'javascript'}\n{code}```\n"
        if self.luck("talks") < TALKS_AFTER and "Write only code, no other text." not in self.now:
            out += AFTER
        return out

    def now_files(self):
        text = "\n".join(t for title, t in self.parts if title in ("# Current content", "# Other files"))
        return [line for line in text.split("\n") if line.startswith("== ")]

    def call(self, texts, _names):
        file, text = texts[0]
        if '"edit_file"' not in self.now or file.path not in self.files:
            return json.dumps({"tool": "write_file", "path": file.path, "content": text})
        was, now = file.text.split("\n"), text.split("\n")
        same = lambda a, b: next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
        start = same(was, now)
        end = min(same(was[::-1], now[::-1]), len(was) - start, len(now) - start)
        # Whole lines, as many as it takes to name one place in the file.
        while True:
            find = "\n".join(was[start:len(was) - end])
            if find.strip() and file.text.count(find) == 1 or start == 0 and end == 0:
                break
            start, end = max(0, start - 1), max(0, end - 1)
        return json.dumps({"tool": "edit_file", "path": file.path, "find": find,
                           "replace": "\n".join(now[start:len(now) - end])})


def alone(path, text, name_):
    """One function, and for a method the line of its class above it."""
    body = common.functions(path, text)[name_]
    if "." not in name_:
        return body
    at = next(d for d in common.definitions(path, text) if d.name == name_.rsplit(".", 1)[0])
    return text.split("\n")[at.start] + "\n" + body + ("" if path.endswith(".py") else "\n}")


def useless(file, name_, breaks):
    """A change that does not help. Each new one has a number of its own."""
    lines = common.functions(file.path, file.text)[name_].split("\n")
    number = 1 + max(map(int, re.findall(r"\btried(\d+)\b", file.text)), default=0)
    at = next(i for i, line in enumerate(lines) if line.rstrip().endswith((":", "{")))
    pad = " " * (len(lines[at]) - len(lines[at].lstrip()) + (4 if file.path.endswith(".py") else 2))
    if file.path.endswith(".py"):
        line = f"{pad}return None  # tried{number}" if breaks else f"{pad}tried{number} = True"
    else:
        line = f"{pad}return undefined; // tried{number}" if breaks else f"{pad}const tried{number} = true;"
    return "\n".join(lines[:at + 1] + [line] + lines[at + 1:])


def stub(path):
    return "tried1 = True\n" if path.endswith(".py") else "'use strict';\nconst tried1 = true;\n"


SOURCE = ("import time\n\nLIMIT = 30\n\ndef wait(seconds):\n    \"\"\"Wait, but never longer than LIMIT.\"\"\"\n"
          "    if seconds > LIMIT:\n        seconds = LIMIT\n    time.sleep(seconds)\n    return seconds\n\n"
          "def retry(count):\n    for n in range(count):\n        wait(n)\n")


def questions(system, user):
    """What it answers to everything but a prompt for work: the questions of
    the profile, all of them right, and those of the other roles."""
    if user == "Hi":
        return "ok"
    if system.startswith("Find the bug in this diff."):
        return '{"bug":false,"why":""}'
    if system.startswith("You plan changes to a project."):
        return '{"steps":[{"goal":"Do what the goal asks.","files":[],"needs":[]}]}'
    if system.startswith("You judge a plan"):
        return '{"score":8,"why":""}'
    edit = {"tool": "edit_file", "path": "app.py"}
    for sign, answer in (
            ("filled in for a user named Ana", {"name": "Ana", "age": 31}),
            ("in one ```python block. Leave out the rest of the file.", "```python\ndef retry(count):\n    for n in range(count):\n        wait(n + 1)\n```"),
            ('Set LIMIT to 60. Reply {"tool":"edit_file"', {**edit, "find": "LIMIT = 30", "replace": "LIMIT = 60"}),
            ('Set LIMIT to 60. Reply {"tool":"write_file"', {"tool": "write_file", "path": "app.py", "content": SOURCE.replace("30", "60")}),
            ('instead of wait(n). Reply {"tool":"edit_file"', {**edit, "find": "        wait(n)", "replace": "        wait(n + 1)"}),
            ('Which step is next? Reply {"step": number}.', {"step": 3}),
            ('comes first? Reply {"step": number}.', {"step": 4}),
            ("function parse_total defined", {"found": False, "line": 0}),
            ("function retry defined", {"found": True, "line": 12}),
            ("Give one shell command that prints every line with the word timeout", {"command": "grep -rn timeout src"}),
            ("a JSON array of the three primary colours", ["red", "green", "blue"])):
        if sign in user and "\n# Now\n" not in user:
            return answer if isinstance(answer, str) else json.dumps(answer)
    return None


def answer(body, projects):
    """The text of a reply and how it ended."""
    text = Sim(body, projects).reply()
    room = int((body.get("max_tokens") or WINDOW) * common.CHARS)
    return text[:room], "length" if len(text) > room else "stop"


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def send(self, code, data, kind="application/json"):
        data = data if isinstance(data, bytes) else json.dumps(data).encode()
        self.send_response(code)
        self.send_header("content-type", kind)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/props":
            return self.send(200, {"default_generation_settings": {"n_ctx": WINDOW}, "total_slots": 1})
        self.send(404, {"error": {"message": "not found"}})

    def do_POST(self):
        raw = self.rfile.read(int(self.headers.get("content-length", 0)))
        if self.path != "/v1/chat/completions":
            return self.send(404, {"error": {"message": "not found"}})
        body = json.loads(raw)
        try:
            text, end = self.server.answer(body)
        except ValueError as why:
            return self.send(400, {"error": {"message": str(why)}})
        usage = {"prompt_tokens": tokens("".join(m["content"] for m in body["messages"])), "completion_tokens": tokens(text)}
        if not body.get("stream"):
            return self.send(200, {"choices": [{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": end}], "usage": usage})
        self.send(200, stream(text, end, usage), "text/event-stream")


def stream(text, end, usage):
    """One event for each token, as a llama.cpp server sends them."""
    count = tokens(text)
    cuts = [round(i * len(text) / count) for i in range(count + 1)]
    events = [{"choices": [{"index": 0, "delta": {"content": text[a:b]}, "finish_reason": None}]} for a, b in zip(cuts, cuts[1:])]
    events += [{"choices": [{"index": 0, "delta": {}, "finish_reason": end}]}, {"choices": [], "usage": usage}]
    return "".join(f"data: {json.dumps(e)}\n\n" for e in events).encode() + b"data: [DONE]\n\n"


class Server(ThreadingHTTPServer):
    daemon_threads = True

    def handle_error(self, *_):
        """A client that hangs up has read enough."""


def serve(port=0, projects=None, answers=None):
    """Start it beside the program. Returns the server and its address. With
    `answers`, a function from a request to text and ending, it is no simulated
    model but says what it is told to."""
    server = Server(("127.0.0.1", port), Handler)
    known = projects or common.projects()
    server.answer = answers or (lambda body: answer(body, known))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, f"http://127.0.0.1:{server.server_port}/v1"


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--port", type=int, default=17990)
    server, base = serve(ask.parse_args().port)
    print(f"SIMULATED model at {base}. Its results say nothing about a real one.", flush=True)
    try:
        threading.Event().wait()
    except KeyboardInterrupt:
        server.shutdown()


if __name__ == "__main__":
    main()
