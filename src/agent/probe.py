"""Run one failing test and print what the project's functions got and gave
back, up to the place where it failed. The last statement of the test that
called into the project is shown in depth. First comes a line of JSON: how many
rows follow, and which functions ran, by the end of the last call of each."""
import dis
import io
import json
import os
import sys
import threading

ROOT = os.path.realpath(os.getcwd()) + os.sep
WANTED, STYLE = sys.argv[1], sys.argv[2]
ROWS, WIDE, KEEP = 14, 110, 3000
WAITS = ("SEND", "END_SEND", "YIELD_FROM")
real = sys.stdout
sys.path.insert(0, os.getcwd())
sys.dont_write_bytecode = True
# [depth, name, given, result, line of the test, that line's file, end, place,
# the depth from which calls below it were cut]
calls = []
ended = 0
open_calls = {}
whose = {}
paths = {}
names_of = {}


def kind(path):
    """'test' or 'own' for a file of the project, None for any other."""
    if path not in whose:
        full = os.path.realpath(path)
        inside = full.startswith(ROOT) and "site-packages" not in full and not path.startswith("<")
        parts = full[len(ROOT):].lower().split(os.sep) if inside else []
        name = parts[-1] if parts else ""
        test = name.startswith("test_") or name.endswith("_test.py") or name in ("tests.py", "conftest.py")
        test = test or any(p in ("test", "tests") for p in parts[:-1])
        whose[path] = ("test" if test else "own") if inside else None
    return whose[path]


def show(value):
    try:
        text = repr(value)
    except Exception:
        text = "<" + type(value).__name__ + ">"
    text = " ".join(text.split())
    if " object at 0x" in text and text.startswith("<"):
        text = "<" + type(value).__name__ + ">"
    return text if len(text) <= WIDE else text[: WIDE - 2] + " …"


def full_name(code):
    """A function's name with its classes. Python has it from 3.11 on, and
    before that it is read from the file."""
    if hasattr(code, "co_qualname"):
        return code.co_qualname
    file = code.co_filename
    if file not in names_of:
        found = names_of[file] = {}

        def walk(outer, before):
            for inner in outer.co_consts:
                if hasattr(inner, "co_firstlineno"):
                    name = before + inner.co_name
                    found[inner.co_name, inner.co_firstlineno] = name
                    # A function has names of its own, and a class body has not.
                    walk(inner, name + (".<locals>." if inner.co_flags & 2 else "."))

        try:
            with open(file, "rb") as source:
                walk(compile(source.read(), file, "exec", dont_inherit=True), "")
        except Exception:
            pass
    return names_of[file].get((code.co_name, code.co_firstlineno), code.co_name)


def place(code):
    """A function's file and name. What is defined in a function belongs to it."""
    file = code.co_filename
    if file not in paths:
        # Asking the disk for every call would take longer than the test.
        paths[file] = os.path.realpath(file)[len(ROOT):].replace(os.sep, "/")
    return paths[file], full_name(code).split(".<locals>")[0]


def cut():
    """Drop calls of the older half. The outermost ones stay, since they hold
    the rest, and so does the last call of each function."""
    half = KEEP // 2
    outer = [c for c in calls[:half] if c[0] == 0]
    keep = {id(c) for c in outer[-half // 2:] + latest(calls)}
    older, top = [], None
    for call in calls[:half]:
        if call[0] == 0:
            top = call
        if id(call) in keep:
            older.append(call)
        elif top:
            top[8] = min(top[8], call[0])
    calls[:] = older + calls[half:]


def trace(frame, event, arg):
    code = frame.f_code
    # The body of a class runs too, but is no call.
    if event != "call" or not code.co_flags & 1 or code.co_name.startswith("<") or kind(code.co_filename) != "own":
        return None
    if len(calls) >= KEEP:
        cut()
    depth, up, line, file = 0, frame.f_back, None, None
    while up is not None:
        if up in open_calls:
            depth += 1
        elif kind(up.f_code.co_filename) == "test":
            line, file = up.f_lineno, up.f_code.co_filename
            break
        up = up.f_back
    if line is None:
        return None
    names = code.co_varnames[: code.co_argcount + code.co_kwonlyargcount]
    given = [show(frame.f_locals.get(n)) for n in names if n not in ("self", "cls")]
    row = [depth, full_name(code).split("<locals>.")[-1], ", ".join(given), "did not return", line, file, None, place(code), KEEP]
    calls.append(row)
    open_calls[frame] = row
    error = ""

    def inner(frame, event, arg):
        global ended
        nonlocal error
        step = dis.opname[code.co_code[frame.f_lasti]] if event in ("return", "exception") else ""
        if event == "return" and (row[3] == "did not return" or step.startswith("RETURN")):
            # A clean-up on the way out looks like a return, but is none.
            row[3] = "-> " + show(arg) if step.startswith(("RETURN", "YIELD")) or not error else error
        elif event == "exception" and arg[0] is StopIteration and step in WAITS:
            # This is how the value of an `await` arrives.
            return inner
        elif event == "exception":
            row[3] = error = "raised " + arg[0].__name__ + ": " + show(str(arg[1])).strip("'\"")
            return inner
        elif event == "line" and row[3].startswith("raised"):
            row[3] = "did not return"
        if event == "return":
            open_calls.pop(frame, None)
            row[6] = ended
            ended += 1
        return inner

    return inner


def latest(rows):
    """The last call of each function, by its end."""
    # What never ended would have ended after the rest, the innermost first.
    still = [c for c in reversed(rows) if c[6] is None]
    rows = sorted((c for c in rows if c[6] is not None), key=lambda c: c[6]) + still
    last = {}
    for row in rows:
        last.pop(row[7], None)
        last[row[7]] = row
    return list(last.values())


def functions(rows):
    """Each function once, by the end of its last call."""
    return [
        {"path": row[7][0], "name": row[7][1], "ended": at, "raised": row[3].startswith("raised")}
        for at, row in enumerate(latest(rows))
    ]


def report():
    sys.settrace(None)
    # An endless test goes on while this is written.
    seen = calls[:]
    if not seen:
        return
    spot = seen[-1][4:6]
    last = whole = [c for c in seen if c[4:6] == spot]
    # One line in a loop calls again and again. Its last pass tells enough.
    starts = [i for i, c in enumerate(last) if c[0] == 0]
    names = [last[i][1] for i in starts]
    if len(starts) > 4 and len(set(names)) < len(names):
        last = last[starts[-len(set(names))]:]
    # A level that calls were cut from would look whole.
    top = min(c[0] for c in last)
    deep = max(top, min(max(c[0] for c in last), min(c[8] for c in last) - 1))
    while deep > top and sum(c[0] <= deep for c in last) > ROWS:
        deep -= 1
    last = [c for c in last if c[0] <= deep]
    # What led there, for things that keep a state: the calls before, unnested.
    first = next(i for i, c in enumerate(seen) if c is last[0])
    before = [c for c in seen[:first] if c[0] == 0 and c[5] == spot[1]]
    room = ROWS - len(last)
    before = before[-room:] if room > 0 else []
    ran = functions(before + whole)
    last = before + last
    out = []
    for depth, name, given, result, *_ in last[-ROWS:]:
        if len(given) > WIDE:
            given = given[: WIDE - 2] + " …"
        out.append("  " * depth + name + "(" + given + ") " + result)
    facts = json.dumps({"rows": len(out), "ran": ran})
    real.write("PROBE\n" + facts + "\n" + "\n".join(out) + "\n")
    real.flush()


def give_up():
    # Nothing may keep an endless test alive.
    try:
        report()
    finally:
        os._exit(0)


# Before the cage ends it all, which would leave nothing to read.
watch = threading.Timer(5, give_up)
watch.daemon = True
watch.start()
sys.stdout = sys.stderr = io.StringIO()
try:
    if STYLE == "pytest":
        import pytest

        sys.settrace(trace)
        pytest.main([WANTED, "-q", "-x", "-p", "no:cacheprovider"])
    else:
        import unittest

        suite = unittest.defaultTestLoader.loadTestsFromName(WANTED)
        sys.settrace(trace)
        unittest.TextTestRunner(stream=io.StringIO(), failfast=True).run(suite)
except BaseException:
    pass
report()
os._exit(0)
