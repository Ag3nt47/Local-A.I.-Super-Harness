"""What the tools of the bench share: projects, functions, prompts and traces."""
import ast
import json
import os
import pathlib
import re
import signal
import subprocess
import sys
import tempfile
from collections import namedtuple

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LASH = ROOT / "target" / "debug" / "lash"
# Counted over the replies of a real model: characters for one token.
CHARS = 3.75

# Projects

def projects(path=HERE / "projects.json"):
    return json.loads(pathlib.Path(path).read_text(encoding="utf-8"))


def rules(goal):
    """The numbered entries of a request, by their number."""
    out, open_ = {}, None
    for line in goal.split("\n"):
        entry = re.match(r"(\d+)\. (.*)", line)
        if entry:
            open_ = int(entry[1])
            out[open_] = entry[2]
        elif open_ and line.strip():
            out[open_] += "\n" + line
        else:
            open_ = None
    return out


def lay(files, folder):
    for path, text in files.items():
        at = pathlib.Path(folder) / path
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_text(text, encoding="utf-8")


def shell(command, folder, limit=20):
    """Run code of this repository. Never call it with the code of a model."""
    # A session of its own, so that the end of time stops the program and not
    # only the shell around it: one left behind went on to take 7 GB.
    with subprocess.Popen(command, cwd=folder, shell=isinstance(command, str), stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, text=True, start_new_session=True,
                          env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}) as run:
        try:
            out, err = run.communicate(timeout=limit)
            return run.returncode, out + err
        except subprocess.TimeoutExpired:
            os.killpg(run.pid, signal.SIGKILL)
            run.communicate()
            return 1, "timed out"


def outcome(project, folder):
    """The names of the tests that failed and of those that passed. A test that
    did not run, because its file did not load, is in neither. A file of which
    a test fails is among the failed: a step may be about all of one."""
    if project["language"] == "python":
        _, out = shell("python3 -m unittest -v", folder)
        return set(re.findall(r"^(?:FAIL|ERROR): (\S+)", out, re.M)), set(re.findall(r"^(test\w+) \(.*\) \.\.\. ok$", out, re.M))
    _, out = shell("node --test --test-reporter=tap", folder)
    fails = re.findall(r"^\s*not ok \d+ - (.+)$", out, re.M) + re.findall(r"^\s*location: '.*?(test/[^:']+):", out, re.M)
    return set(fails), set(re.findall(r"^\s*ok \d+ - (.+)$", out, re.M))


def closed(project, step, result):
    """Whether the test of a step ran and passed. For a step about a whole file
    all its tests must have."""
    fails, passes = result
    tests = [step["test"]]
    if step["test"] in project["files"]:
        tests = re.findall(r"^test\('(.*?)'", project["files"][step["test"]], re.M)
    return step["test"] not in fails and bool(tests) and passes.issuperset(tests) and not fails & set(tests)


def program(language, text):
    """The command that runs a hidden program."""
    return [sys.executable if language == "python" else "node", "-c" if language == "python" else "-e", text]


def held(project, step, folder):
    return shell(program(project["language"], step["held"]), folder)[0] == 0


# Functions

Def = namedtuple("Def", "name kind start end")  # Lines from 0, the end not included.
# A kind, the start of a line, and what follows the bracket that starts there.
_PY = [("type", re.compile(r"^\s*class\s+(\w+)"), None), ("fn", re.compile(r"^\s*(?:async\s+)?def\s+(\w+)"), None)]
_JS = [("type", re.compile(r"^\s*(?:export\s+)?(?:default\s+)?class\s+([\w$]+)"), None),
       ("fn", re.compile(r"^\s*(?:export\s+)?(?:default\s+)?(?:async\s+)?function\s*\*?\s*([\w$]+)"), None),
       ("fn", re.compile(r"^\s*(?:export\s+)?(?:const|let|var)\s+([\w$]+)\s*=\s*(?:async\s*)?(?:function\b|[\w$]+\s*=>)"), None),
       ("fn", re.compile(r"^\s*(?:export\s+)?(?:const|let|var)\s+([\w$]+)\s*=\s*(?:async\s*)?(?=\()"), re.compile(r"\s*=>")),
       ("fn", re.compile(r"^\s+(?:static\s+)?(?:async\s+)?(?:get\s+|set\s+)?\*?([\w$#]+)\s*(?=\()"), re.compile(r"\s*\{\s*$"))]
_TOKEN = re.compile(r"""'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|`(?:\\.|[^`\\])*`|[()]""")
_NOT = {"if", "for", "while", "switch", "return", "else", "catch", "new", "with", "function", "await"}


def _depth(line):
    return len(line) - len(line.lstrip())


def _starts(re_, then, line):
    """The name of the definition that starts in a line. Parameters may hold
    brackets and arrows of their own, so their end is counted out."""
    found = re_.match(line)
    if not found or then is None:
        return found and found[1]
    depth = 0
    for token in _TOKEN.finditer(line, found.end()):
        depth += {"(": 1, ")": -1}.get(token[0], 0)
        if not depth:
            return found[1] if then.match(line, token.end()) else None
    return None


def definitions(path, text):
    """Classes, outermost functions and methods, with their full names. What is
    defined inside of a function belongs to that function."""
    lines, found = text.split("\n"), []
    for at, line in enumerate(lines):
        hit = next(((kind, name) for kind, re_, then in (_PY if path.endswith(".py") else _JS)
                    if (name := _starts(re_, then, line))), None)
        if not hit or hit[1] in _NOT:
            continue
        end = at + 1
        for i in range(at + 1, len(lines)):
            if not lines[i].strip():
                continue
            if _depth(lines[i]) <= _depth(line):
                if lines[i].lstrip().startswith(("}", ")", "]")):
                    end = i + 1
                    if lines[i].rstrip().endswith(("{", "(", ":")):
                        continue
                break
            end = i + 1
        around = [d for d in found if d.start < at < d.end]
        if any(d.kind == "fn" for d in around):
            continue
        while not found_top(lines, at):
            at -= 1
        name = ".".join([around[-1].name, hit[1]] if around else [hit[1]])
        found.append(Def(name, hit[0], at, end))
    return found


def found_top(lines, at):
    """Whether no decorator stands above this line."""
    return at == 0 or not lines[at - 1].lstrip().startswith("@")


def functions(path, text):
    """Each function by its full name, with its text."""
    lines = text.split("\n")
    return {d.name: "\n".join(lines[d.start:d.end]) for d in definitions(path, text) if d.kind == "fn"}


def swap(path, text, name, body):
    """The file with another text for one function."""
    at = next(d for d in definitions(path, text) if d.name == name and d.kind == "fn")
    lines = text.split("\n")
    return "\n".join(lines[:at.start] + body.split("\n") + lines[at.end:])


def patched(body, change):
    """A function with its change, or None where the change does not fit."""
    if change["new"] in body:
        return body
    return body.replace(change["old"], change["new"]) if change["old"] and body.count(change["old"]) == 1 else None


def apply(files, changes):
    """The files after the changes of a slice."""
    files = dict(files)
    for c in changes:
        if not c["old"]:
            files[c["path"]] = c["new"]
            continue
        body = patched(functions(c["path"], files[c["path"]])[c["name"]], c)
        if body is None:
            raise ValueError(f"{c['path']} {c['name']}: the text to change is not there once")
        files[c["path"]] = swap(c["path"], files[c["path"]], c["name"], body)
    return files


# Prompts

HEADINGS = ("# Rules of this project", "# Lessons from earlier work", "# Goal", "# The whole request", "# Your part now",
            "# Files", "# Who uses it", "# Current content", "# Other files", "# So far", "# Now")
CARD = "# A way that works"
File = namedtuple("File", "path text whole fixed")
_FILE = re.compile(r"^== ([^\s()]*[./][^\s()]*)(?: \((?:(all|parts of) (\d+) lines|(shown in parts))\))?( — may not change)?$")
_GAP = re.compile(r"^\[lines (\d+)-(\d+) not shown\]$")


def sections(user, shown=None):
    """A prompt as pairs of heading and text. File text may hold lines that
    look like headings. The trace gives the true sizes where it has them, a
    heading with a count of lines says how many to skip, and what comes last is
    the last `# Now`."""
    sizes = (shown or {}).get("sections") or []
    raw = user.encode()
    if sizes and sum(size for _, size in sizes) == len(user):
        return [(title, _bare(title, text)) for title, text in _cut(user, sizes)]
    if sizes and sum(size for _, size in sizes) == len(raw):
        return [(title, _bare(title, text.decode())) for title, text in _cut(raw, sizes)]
    lines = user.split("\n")
    last = max((i for i, line in enumerate(lines) if line == "# Now"), default=len(lines))
    out, at = [("", [])], 0
    while at < len(lines):
        line = lines[at]
        title = line if line in HEADINGS else CARD if line.startswith(CARD) else None
        # Each heading but that of a card comes once. A second one is text.
        seen = title != CARD and any(title == t for t, _ in out)
        if title and not seen and (title != "# Now" and at < last or at == last):
            out.append((title, []))
            out[-1][1].append(line) if title == CARD else None
        else:
            out[-1][1].append(line)
            head = _FILE.match(line) if at < last and out[-1][0] in ("# Current content", "# Other files") else None
            if head and head[2] == "all":
                out[-1][1].extend(lines[at + 1:at + 1 + int(head[3])])
                at += int(head[3])
        at += 1
    return [(title, "\n".join(body)) for title, body in out if title or "\n".join(body).strip()]


def _cut(text, sizes):
    out, at = [], 0
    for title, size in sizes:
        out.append((title, text[at:at + size]))
        at += size
    return out


def _bare(title, text):
    """A section without its heading, which counts to its size in a trace. A
    card keeps the heading, since it holds the name of the card."""
    head = "\n" * text.startswith("\n") + title + "\n"
    return text[len(head):] if title and title != CARD and text.startswith(head) else text


def section(parts, title):
    return "\n".join(text for t, text in parts if t == title)


def files_shown(parts):
    """The files of a prompt by path."""
    out = {}
    for title, text in parts:
        if title not in ("# Current content", "# Other files"):
            continue
        lines, at, head, body = text.split("\n"), 0, None, []

        def close():
            if head:
                while body and not body[-1]:
                    body.pop()
                whole = head[2] != "parts of" and not head[4]
                out[head[1]] = File(head[1], "\n".join(body) + "\n", whole, bool(head[5]))

        while at < len(lines):
            found = _FILE.match(lines[at])
            if found:
                close()
                head, body = found, []
                if found[2] == "all":
                    body = lines[at + 1:at + 1 + int(found[3])]
                    at += int(found[3])
            else:
                body.append(lines[at])
            at += 1
        close()
    return out


def whole(file, name, known=()):
    """The text of a function if the prompt shows all of it, else None. Where a
    gap follows at once, only `known` texts can tell that it was at its end."""
    lines = file.text.split("\n")
    at = next((d for d in definitions(file.path, file.text) if d.name == name and d.kind == "fn"), None)
    if at is None:
        return None
    body = lines[at.start:at.end]
    # A gap stands at the left edge and so ends a function, if not its class.
    gap = next((line for line in lines[at.end:at.end + 1] if _GAP.match(line)), None)
    if any(_GAP.match(line) for line in body):
        return None
    ends = [text.rstrip().split("\n")[-1] for text in known]
    if gap and not file.whole and body[-1] not in ends:
        return None
    return "\n".join(body)


def task(parts):
    """The test a prompt is about, and the text of its part."""
    part = section(parts, "# Your part now")
    for text in (part, section(parts, "# Goal"), "\n".join(re.findall(r"^\[>\].*", section(parts, "# Now"), re.M))):
        found = re.search(r"Make the test (.+?) pass\.", text)
        if found:
            return found[1], part or section(parts, "# Goal")
    return None, part


def named(parts):
    """The functions the last lines ask for, the likeliest first."""
    return [name for _, name in asked(parts)]


def asked(parts):
    """The same as pairs of path and name. The path is None if it is not said."""
    out = []
    for line in section(parts, "# Now").split("\n")[-12:]:
        listed = re.search(r"Most likely: (.+)", line) or re.search(r"the whole corrected function (.+?)(?: in one ```|\. |\.$|$)", line)
        if listed:
            ticked = re.findall(r"`([\w$.#]+)`(?: \(([^\s()]+)\))?", listed[1].split(" Begin the block")[0])
            out = [(path or None, name) for name, path in ticked] or [
                (None, n.strip()) for n in listed[1].split(",") if re.fullmatch(r"[\w$.#]+", n.strip())]
    return out


def places(event, parts):
    """The functions a prompt names, as pairs of path and name. The trace says
    it best."""
    listed = (event.get("shown") or {}).get("places") or []
    return [(path or None, name) for path, _, name in (p.rpartition(":") for p in listed)] or asked(parts)


def same(name, other):
    """`atom` and `Parser.atom` are one function, `Lexer.atom` is another."""
    return name == other or "." not in name and other.endswith("." + name) or "." not in other and name.endswith("." + other)


def match(place, path, name):
    """Whether a named place is this function. One without a path may be any."""
    return place[0] in (None, path) and same(place[1], name)


def stated(part, goal):
    """The rules a part shows: number (None if it is not of the request) and
    whether it is there to its end."""
    text = part.split("\nThe test, from ")[0].split("\nWhat the test needs")[0]
    text = text.split("\n", 1)[1] if text.lstrip().startswith("Make the test") and "\n" in text else ""
    known, out = rules(goal), []
    lines = [line for line in text.strip("\n").split("\n") if line.strip()]
    for at, line in enumerate(lines):
        bare = re.sub(r"^\s*(?:\d+[.)]|[-*•])\s+", "", line)
        number = next((n for n, rule in known.items() if bare[:20] == rule[:20]), None)
        if number:
            out.append((number, "\n".join(lines[at:]).split(bare[:20], 1)[1].startswith(known[number][20:])))
        elif not any(line.strip() in rule for rule in known.values()):
            out.append((None, True))
    return out


# Traces

def trace(path):
    """The events of a run. A last line that was cut off is left out."""
    out = []
    for line in pathlib.Path(path).read_text(encoding="utf-8").split("\n"):
        try:
            out.append(json.loads(line))
        except ValueError:
            continue
    return out


def work(event):
    """Whether a prompt asks for a change, and not for a plan or a review."""
    return event["kind"] == "prompt" and "\n# Now\n" in "\n" + event["user"]


# Replies

def blocks(reply):
    """The code of a reply. A missing end is forgiven."""
    return [m[1] for m in re.finditer(r"^```[^\n]*\n(.*?)(?:^```|\Z)", reply, re.S | re.M) if m[1].strip()]


_TOP = re.compile(r"\s*(?:(?:#|//|==)\s*[\w./-]+\.\w{1,5}\b|\"\"\"|'''|/\*\*?|'use strict'|\"use strict\"|import\b|from\b|const\b.*require\()")


def code(reply):
    """What a reply would write, without a first line that only names the file.
    Two replies with the same code are the same edit, whatever they say."""
    return "\n".join(re.sub(r"\A\s*(?:#|//|==)\s*[\w./-]+\.\w{1,5}\b[^\n]*\n", "", b).strip() for b in blocks(reply)) or reply


def from_the_top(reply):
    """Whether the first block begins as a file does, not with a function."""
    found = blocks(reply)
    return bool(found and _TOP.match(found[0]))


def written(reply, path="x.py"):
    """The full names of the functions in a reply."""
    return [name for text in blocks(reply) for name in functions(path, text)]


# Keys: which rule and which functions belong to a test

# In the long projects the n-th milestone checks the n-th rule, but for these.
# Read off the projects by a person.
_RULES = {"b-ledger": [1, 2, 1, 3, 4, 5, 6, 7, 8, 9], "b-jobs": [1, 2, 3, 4, 5, 5, 6, 7, 8, 9]}
Key = namedtuple("Key", "tests rule needs patch milestone")


def key_of(project):
    """What belongs to each step of a project of the bench, of a long project,
    or of a key written by hand. `patch` is None where it has to be worked out."""
    if "steps" in project:
        return [Key({s["test"]}, s["rule"], s.get("needs", []), s["patch"], None) for s in project["steps"]]
    numbers = _RULES.get(project["id"], range(1, 11))
    return [Key(names(project, m), n, [], None, m) for m, n in zip(project["milestones"], numbers)]


def test_file(milestone):
    """The file of a milestone's test, and the test in it if only one counts."""
    last = milestone["test"].split()[-1]
    if "/" in last:
        return last, None
    parts = last.split(".")
    return "/".join(parts[:2]) + ".py", parts[3] if len(parts) > 3 else None


def names(project, milestone):
    """All names under which a prompt may speak of the test of a milestone."""
    path, one = test_file(milestone)
    if one:
        return {one}
    text = project["files"][path]
    found = re.findall(r"def (test_\w+)", text) + [m[2] for m in re.finditer(r"^\s*(?:test|it)\((['\"`])(.*?)\1", text, re.M)]
    return {path, path.rsplit("/", 1)[-1], *found}


def step_of(key, test):
    return next((k for k in key if test in k.tests), None)


def differing(project):
    """The functions and new files of a solution, as changes from it back to
    the start. An empty `old` is a file or function the start does not have."""
    out = []
    for path, new in project["solution"].items():
        old = project["files"].get(path)
        if old is None:
            out.append({"path": path, "name": None, "old": "", "new": new})
            continue
        before = functions(path, old)
        out += [{"path": path, "name": n, "old": before.get(n, ""), "new": body}
                for n, body in functions(path, new).items() if before.get(n) != body]
    return out


def without(files, changes):
    """The solution with some of its changes taken back."""
    files = dict(files)
    for c in changes:
        if c["name"] is None:
            files.pop(c["path"])
        elif c["old"]:
            files[c["path"]] = swap(c["path"], files[c["path"]], c["name"], c["old"])
        else:
            files[c["path"]] = drop(c["path"], files[c["path"]], c["name"])
    return files


def drop(path, text, name):
    """The file without a function."""
    at = next(d for d in definitions(path, text) if d.name == name and d.kind == "fn")
    lines = text.split("\n")
    less = "\n".join(lines[:at.start] + lines[at.end:])
    if path.endswith(".py"):
        try:
            ast.parse(less)
        except SyntaxError:
            # It was all that its class held.
            return "\n".join(lines[:at.start] + [" " * _depth(lines[at.start]) + "pass"] + lines[at.end:])
    return less


def met(project, milestone, files):
    """Whether files of this repository pass a milestone. Not for a model's."""
    with tempfile.TemporaryDirectory(prefix="bench-") as folder:
        lay(files, folder)
        return shell(milestone["test"], folder)[0] == 0 and shell(program(project["language"], milestone["held"]), folder)[0] == 0


def needed(project, milestone):
    """The changes of the solution that are enough for this milestone, and none
    of which can be left out. Diagnosis only: it runs the solution, once for
    each change. Where two sets would do, it finds one."""
    solved, every = {**project["files"], **project["solution"]}, differing(project)
    if not met(project, milestone, solved):
        raise ValueError(f"{project['id']}: the solution does not pass {milestone['name']}")
    back = []
    for c in every:
        if met(project, milestone, without(solved, [*back, c])):
            back.append(c)
    return [c for c in every if c not in back]
