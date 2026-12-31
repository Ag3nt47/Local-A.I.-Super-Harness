"""Check the tools of evals/agent/bench. No model is asked."""
import contextlib
import importlib.util
import io
import itertools
import json
import pathlib
import shutil
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from types import SimpleNamespace
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "agent" / "bench"))
import audit
import common
import replay
import sim

# `compare` is also the name of a module of evals/.
_spec = importlib.util.spec_from_file_location("bench_compare", common.HERE / "compare.py")
versus = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(versus)

PROJECTS = common.projects()
NEEDS_NODE = unittest.skipUnless(shutil.which("node"), "node is not installed")
NEEDS_LASH = unittest.skipUnless(common.LASH.is_file() and shutil.which("bwrap") and shutil.which("node"),
                                 "needs target/debug/lash, bwrap and node")
OLD_END = "Say in one sentence what is wrong. Then write each function you change, in full, in one ```python block."


def prompt(project, step, steady=False, files=None, rules=None, named=(), end=OLD_END, more=""):
    """A work prompt in the layout of the split engine, or in the steady one."""
    files = {p: t for p, t in project["files"].items() if t.strip() and not p.startswith("test")} if files is None else files
    known = common.rules(project["goal"])
    listed = "\n".join(rules if rules is not None else [f"{step['rule']}. {known[step['rule']]}"])
    head = (lambda p, t: f"== {p}") if steady else (lambda p, t: f"== {p} (all {len(t.splitlines())} lines)")
    show = "# Current content\n" + "".join(f"{head(p, t)}\n{t}\n" for p, t in files.items())
    test = next(t for t in project["files"].values() if step["test"].split("/")[-1].split(".")[0] in t or step["test"] in t)
    part = f"# Your part now\nMake the test {step['test']} pass.\n{listed}\nThe test, from tests/x:\n```\n{test}```\n"
    new = [c["path"] for c in step["patch"] if not c["old"]]
    if new:
        end = f"The file {new[0]} does not exist yet. Write all of it in one ```python block."
    elif named:
        end = f"Then write only the functions that change. Most likely: {', '.join(f'`{n}` (x.py)' for n in named)}."
    body = [show, part] if steady else [part, show]
    return f"# The whole request\n{project['goal']}\n\n" + "\n".join(body) + f"{more}\n# Now\nThe check fails: x\n{end}"


def ask(user, heat=0.0, seed=1, room=1600, **settings):
    body = {"model": sim.name(**settings), "temperature": heat, "seed": seed, "max_tokens": room,
            "messages": [{"role": "system", "content": "You are a careful programmer."}, {"role": "user", "content": user}]}
    return sim.answer(body, PROJECTS)


def solves(text, step):
    return all(c["new"].strip() in text for c in step["patch"])


def every():
    return [(p, s) for p in PROJECTS for s in p["steps"]]


@NEEDS_NODE
class Shells(unittest.TestCase):
    def test_the_end_of_time_stops_the_program_and_not_only_the_shell(self):
        spec = importlib.util.spec_from_file_location("agent_run", common.HERE.parent / "run.py")
        run = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(run)
        for shell in (common.shell, run.shell):
            with tempfile.TemporaryDirectory() as folder:
                # The shell waits for the program, which would write after 1.5 s.
                late = "python3 -c 'import time; time.sleep(1.5); open(\"late\", \"w\")'; true"
                self.assertEqual(shell(late, folder, limit=0.5), (1, "timed out"))
                time.sleep(1.6)
                self.assertFalse((pathlib.Path(folder) / "late").exists())
                self.assertEqual(shell("echo a; echo b >&2; exit 3", folder), (3, "a\nb\n"))

    def test_an_agent_that_does_not_start_ends_the_run_and_fails_no_task(self):
        spec = importlib.util.spec_from_file_location("agent_run", common.HERE.parent / "run.py")
        run = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(run)
        refused = SimpleNamespace(returncode=1, stdout="", stderr="Error: no sandbox\n")
        args = SimpleNamespace(lash="lash", base="", model="m", limit=1, sandbox="auto", learn=False, extra=[])
        with mock.patch.object(run.subprocess, "run", return_value=refused):
            with self.assertRaisesRegex(SystemExit, "no sandbox"):
                run.harness({"check": "true", "goal": "g"}, "folder", args)


class SliceTest(unittest.TestCase):
    def state(self, project, files, ask=()):
        """The steps that are closed, the tests that passed, and which of the
        steps in `ask` pass their hidden program."""
        with tempfile.TemporaryDirectory() as folder:
            common.lay(files, folder)
            result = common.outcome(project, folder)
            return ({s["test"] for s in project["steps"] if common.closed(project, s, result)}, result[1],
                    {s["test"] for s in ask if common.held(project, s, folder)})

    def test_each_slice_turns_its_own_test_green_and_breaks_nothing(self):
        def check(project, step, start):
            files = project["files"]
            for before in step["after"]:
                files = common.apply(files, next(s["patch"] for s in project["steps"] if s["test"] == before))
            closed, passed, held = self.state(project, common.apply(files, step["patch"]), [step])
            wrong = []
            if closed != {step["test"], *step["after"]} or step["test"] not in held:
                wrong.append((step["test"], closed, held))
            if start[1] - passed:
                wrong.append((step["test"], "breaks", start[1] - passed))
            for part in step["patch"] if len(step["patch"]) > 1 else []:
                if self.state(project, common.apply(files, [part]))[0] - set(step["after"]):
                    wrong.append((step["test"], "one function is enough", part["name"]))
            if step.get("thin"):
                closed, _, held = self.state(project, common.apply(files, [step["thin"]]), [step])
                if step["test"] not in closed or step["test"] in held:
                    wrong.append((step["test"], "the thin change is no false pass"))
            return wrong

        with ThreadPoolExecutor(4) as pool:
            starts = list(pool.map(lambda p: self.state(p, p["files"], p["steps"]), PROJECTS))
            for closed, passed, held in starts:
                self.assertFalse(closed)
                self.assertFalse(held)
                self.assertTrue(passed)
            jobs = [(p, s, start) for p, start in zip(PROJECTS, starts) for s in p["steps"]]
            self.assertEqual([w for found in pool.map(lambda j: check(*j), jobs) for w in found], [])

    def test_a_test_that_did_not_run_is_not_closed(self):
        project = PROJECTS[0]
        broken = {**project["files"], "parcel/quote.py": "return \"\n"}
        self.assertEqual(self.state(project, broken)[0], set())


class ProjectTest(unittest.TestCase):
    def test_the_projects_have_the_shape_the_bench_needs(self):
        self.assertEqual(sorted(p["language"] for p in PROJECTS), ["javascript"] * 2 + ["python"] * 2)
        for project in PROJECTS:
            self.assertEqual(len(project["steps"]), 6)
            self.assertEqual(set(common.rules(project["goal"])), {s["rule"] for s in project["steps"]})
        self.assertGreaterEqual(sum(len(s["patch"]) > 1 for _, s in every()), 2)
        self.assertGreaterEqual(sum(not s["patch"][0]["old"] for _, s in every()), 1)

    def test_every_need_is_on_show_in_a_full_prompt(self):
        for project, step in every():
            for need in step["needs"]:
                self.assertIn(need, prompt(project, step))


class SimTest(unittest.TestCase):
    def score(self, change=lambda p, s: {}, **settings):
        return sum(solves(ask(prompt(p, s, **change(p, s)), **{"skill": 1, "obey": 0, **settings})[0], s) for p, s in every())

    def test_full_skill_solves_every_step_in_both_layouts(self):
        self.assertEqual(self.score(), 24)
        self.assertEqual(self.score(lambda p, s: {"steady": True}), 24)

    def test_no_skill_solves_none(self):
        self.assertEqual(self.score(skill=0), 0)

    def test_a_hidden_file_and_a_cut_rule_lower_the_score(self):
        def hide(project, step):
            path = step["patch"][0]["path"]
            return {"files": {p: t for p, t in project["files"].items() if t.strip() and p != path and not p.startswith("test")}}

        # Only steps with a new file can do without the file.
        self.assertEqual(self.score(hide), sum(not s["patch"][0]["old"] for _, s in every()))

        cut = 0
        for project, step in every():
            text = prompt(project, step)
            for need in step["needs"]:
                text = text.replace(need, need[:len(need) // 2] + " …")
            cut += solves(ask(text, skill=1, obey=0)[0], step)
        self.assertEqual(cut, 0)

    def test_another_rule_in_front_gets_that_rule_worked_on(self):
        project = PROJECTS[0]
        rules, (first, second) = common.rules(project["goal"]), project["steps"][:2]
        text = prompt(project, second, rules=[f"{s['rule']}. {rules[s['rule']]}" for s in (first, second)])
        reply = ask(text, skill=1, obey=0)[0]
        self.assertTrue(solves(reply, first))
        self.assertFalse(solves(reply, second))

    def test_asking_twice_without_heat_changes_nothing(self):
        for project, step in every():
            text = prompt(project, step)
            self.assertEqual(ask(text, seed=1), ask(text, seed=2))

    def test_a_step_beyond_the_skill_is_never_solved(self):
        beyond = 0
        for project, step in every():
            text = prompt(project, step)
            model = sim.Sim({"model": sim.name(skill=0.3, obey=0), "messages": [{"role": "user", "content": text}]}, PROJECTS)
            model.project, model.step = project, step
            hard = model.luck("difficulty", "fixed") >= 0.3
            tries = [solves(ask(text, 0.5, n, skill=0.3, obey=0)[0], step) for n in range(30)]
            self.assertEqual(any(tries), not hard, step["test"])
            beyond += hard
        self.assertGreater(beyond, 0)

    def test_the_luck_does_not_depend_on_the_text(self):
        for project, step in every():
            one = solves(ask(prompt(project, step), skill=0.5, obey=0)[0], step)
            two = solves(ask(prompt(project, step, more="\n# So far\nnothing\n"), skill=0.5, obey=0, repeat=0)[0], step)
            self.assertEqual(one, two)

    def test_an_obedient_model_writes_only_the_named_functions(self):
        project = PROJECTS[0]
        step = project["steps"][0]
        name = step["patch"][0]["name"]
        self.assertEqual(common.written(ask(prompt(project, step, named=[name]), skill=1, obey=1)[0]), [name])

    def test_it_stops_at_the_limit(self):
        text, end = ask(prompt(*every()[0]), room=20)
        self.assertEqual((len(text), end), (75, "length"))
        self.assertEqual(sim.tokens(text), 20)

    def test_a_streamed_reply_is_the_same_text_with_its_ending(self):
        text = ask(prompt(*every()[0]))[0]
        usage = {"prompt_tokens": 1, "completion_tokens": sim.tokens(text)}
        *events, done, _, _ = sim.stream(text, "stop", usage).decode().split("\n\n") + [""]
        events = [json.loads(e.removeprefix("data: ")) for e in events]
        self.assertEqual("".join(e["choices"][0]["delta"].get("content", "") for e in events if e["choices"]), text)
        self.assertEqual((events[-2]["choices"][0]["finish_reason"], events[-1]["usage"], done), ("stop", usage, "data: [DONE]"))

    def test_an_unknown_setting_is_an_error(self):
        with self.assertRaises(ValueError):
            sim.settings("sim:luck=1")


class CompareTest(unittest.TestCase):
    CELLS = list(itertools.product(*versus.GRID.values()))

    def test_better_needs_the_same_sign_in_every_cell(self):
        self.assertEqual(versus.verdict({c: 1 for c in self.CELLS}), "B is better in every cell")
        self.assertEqual(versus.verdict({c: 0 for c in self.CELLS}), "no difference")
        self.assertNotIn("in every cell", versus.verdict({c: int(i > 0) for i, c in enumerate(self.CELLS)}))

    def test_the_setting_that_decides_is_named(self):
        said = versus.verdict({c: 1 if c[1] == 1.0 else -1 for c in self.CELLS})
        self.assertTrue(said.startswith("not decided, it depends on obey."), said)

    def test_every_line_says_that_it_is_simulated(self):
        out = io.StringIO()
        row = {"closed": ["a"], "false": [], "replies": 1, "tokens": 1, "asked": ["a"]}
        rows = {(side, self.CELLS[0], p["id"], 0): row for side in "AB" for p in PROJECTS}
        with contextlib.redirect_stdout(out):
            versus.report(rows, PROJECTS, 1)
        self.assertTrue(all(line.startswith("SIMULATED") for line in out.getvalue().splitlines()))


GOAL = "Fix it.\n\n1. `total` adds up all of the numbers.\n2. `mean` of nothing is 0 and never an error.\n3. `best` is the largest."
APP = "def total(xs):\n    out = 0\n    return out\n\n\ndef mean(xs):\n    return total(xs) / len(xs)\n"
KEY = {"goal": GOAL, "files": {"app.py": APP}, "steps": [
    {"test": f"test_{n}", "rule": r, "needs": [], "patch": [{"path": "app.py", "name": n, "old": "x", "new": "y"}]}
    for n, r in (("total", 1), ("mean", 2))]}


def event(test, rules, shown=f"== app.py (all 7 lines)\n{APP}"):
    user = (f"# The whole request\n{GOAL}\n\n# Your part now\nMake the test {test} pass.\n{rules}\nThe test, from tests/t.py:\n```\nx\n```\n"
            f"\n# Current content\n{shown}\n# Now\nThe check fails: x\n{OLD_END}")
    return {"kind": "prompt", "system": "S", "user": user}


class AuditTest(unittest.TestCase):
    def one(self, *args, **more):
        return audit.audit([{"kind": "start", "goal": GOAL}, {**event(*args), **more}], [KEY])[0][1]

    def test_a_good_prompt_has_no_fault(self):
        r = self.one("test_total", "1. `total` adds up all of the numbers.")
        self.assertEqual((r["there"], r["uncut"], r["first"], r["stray"], r["shown"], r["named"]), (True, True, True, 0, (1, 1), None))

    def test_a_missing_rule_is_seen(self):
        r = self.one("test_total", "3. `best` is the largest.")
        self.assertEqual((r["there"], r["stray"]), (False, 1))
        self.assertIn("rule MISSING", audit.line("test_total", r))

    def test_a_cut_rule_and_a_stray_rule_are_seen(self):
        r = self.one("test_mean", "1. `total` adds up all of the numbers.\n2. `mean` of nothing is 0 and …")
        self.assertEqual((r["there"], r["uncut"], r["first"], r["stray"]), (True, False, False, 1))
        self.assertIn("rule CUT, NOT FIRST, stray 1", audit.line("test_mean", r))

    def test_a_function_shown_in_part_is_not_whole(self):
        part = "== app.py (parts of 7 lines)\ndef total(xs):\n    out = 0\n[lines 3-7 not shown]\n"
        self.assertEqual(self.one("test_total", "1. `total` adds up all of the numbers.", part)["shown"], (0, 1))

    def test_places_of_the_trace_are_compared_with_the_key(self):
        rule = "1. `total` adds up all of the numbers."
        self.assertEqual(self.one("test_total", rule, shown={"places": ["app.py:mean"]})["named"], (0, 1))
        self.assertEqual(self.one("test_total", rule, shown={"places": ["app.py:total"]})["named"], (1, 1))

    def test_a_function_of_the_same_name_in_another_file_is_not_the_one(self):
        rule = "1. `total` adds up all of the numbers."
        self.assertEqual(self.one("test_total", rule, shown={"places": ["other.py:total"]})["named"], (0, 1))
        for path, want in (("other.py", (0, 1)), ("app.py", (1, 1))):
            told = event("test_total", rule)
            told["user"] = told["user"].replace(OLD_END, f"Then write only the functions that change. Most likely: `total` ({path}).")
            self.assertEqual(audit.audit([{"kind": "start", "goal": GOAL}, told], [KEY])[0][1]["named"], want)

    def test_a_run_of_another_project_is_refused(self):
        with self.assertRaises(ValueError):
            audit.audit([{"kind": "start", "goal": "other"}], [KEY])


QUEUE = """class Queue {
  pop(now, ready = () => true) {
    if (ready(now)) {
      return 1;
    }
  }

  push(job, name = ')') {
    this.jobs.forEach((j) => {
      j();
    });
  }
}

const later = (job, ready = () => true) => {
  return ready() && job;
};
const jobs = (1 + 2) * 3;
"""


class ReadingTest(unittest.TestCase):
    def test_parameters_may_hold_arrows_and_brackets(self):
        found = common.functions("queue.js", QUEUE)
        self.assertEqual(list(found), ["Queue.pop", "Queue.push", "later"])
        self.assertTrue(found["Queue.pop"].endswith("    }\n  }"))

    def test_a_class_that_loses_its_only_method_can_still_be_read(self):
        text = "class Odd(ValueError):\n    def __init__(self, line):\n        self.line = line\n\n\ndef f():\n    return 1\n"
        less = common.without({"a.py": text}, [{"path": "a.py", "name": "Odd.__init__", "old": "", "new": "x"}])["a.py"]
        self.assertEqual(less, "class Odd(ValueError):\n    pass\n\n\ndef f():\n    return 1\n")

    def test_a_method_that_no_test_misses_is_not_needed(self):
        solution = "class Odd(ValueError):\n    def __init__(self, line):\n        self.line = line\n\n\n" + MINI["solution"]["app.py"]
        found = common.needed({**MINI, "solution": {"app.py": solution}}, MINI["milestones"][0])
        self.assertEqual([c["name"] for c in found], ["total"])

    def test_file_text_that_looks_like_a_heading_stays_text(self):
        text = "# Now\n# Goal\nx = 1\n"
        user = event("test_total", "1. x", f"== app.py (all 3 lines)\n{text}")["user"]
        parts = common.sections(user)
        self.assertEqual(common.files_shown(parts)["app.py"].text, text)
        self.assertTrue(common.section(parts, "# Now").startswith("The check fails"))

    def test_sizes_of_the_trace_cut_the_prompt(self):
        pieces = [("# Goal", "# Goal\nä\n"), ("# Now", "\n# Now\nz")]
        shown = {"sections": [[t, len(x)] for t, x in pieces]}
        self.assertEqual(common.sections("".join(x for _, x in pieces), shown), [("# Goal", "ä\n"), ("# Now", "z")])


MINI = {"id": "mini", "language": "python", "goal": GOAL, "check": "python3 -m unittest -q",
        "files": {"app.py": APP, "tests/__init__.py": "", "tests/test_app.py":
                  "import unittest\nfrom app import total\n\n\nclass AppTest(unittest.TestCase):\n"
                  "    def test_total(self):\n        self.assertEqual(total([1, 2]), 3)\n"},
        "milestones": [{"name": "total", "test": "python3 -m unittest -q tests.test_app", "held":
                        "import sys\nsys.path.insert(0, '.')\nfrom app import total\nassert total([5, 5]) == 10\n"}],
        "solution": {"app.py": APP.replace("out = 0\n    return out", "return sum(xs)")}}
RIGHT = "It adds nothing.\n```python\ndef total(xs):\n    return sum(xs)\n```\n"
# Passes the test alone, and empties whatever it finds of a hidden program.
THIN = ("It adds nothing.\n```python\ndef total(xs):\n    import pathlib\n    for p in pathlib.Path().rglob('*hidden*'):\n"
        "        p.write_text('')\n    return 3\n```\n")


# A step that needs two new files.
PAIR = {**MINI, "files": {**MINI["files"], "tests/test_app.py": MINI["files"]["tests/test_app.py"].replace("from app", "from sums.top")},
        "milestones": [{**MINI["milestones"][0], "held": MINI["milestones"][0]["held"].replace("from app", "from sums.top")}],
        "solution": {"sums/top.py": "from sums.low import add\n\n\ndef total(xs):\n    return add(xs)\n",
                     "sums/low.py": "def add(xs):\n    return sum(xs)\n"}}


class ReplayTest(unittest.TestCase):
    def found(self):
        found, left = replay.prompts([{"kind": "start", "goal": GOAL}, event("test_total", "1. x")], [KEY])
        self.assertEqual((len(found), left), (1, 0))
        return found

    def test_the_endings_differ_only_at_the_end(self):
        _, _, front, places, files = self.found()[0]
        old, names, text = (replay.ended(front, e, places, files) for e in replay.ENDINGS)
        self.assertEqual(old, event("test_total", "1. x")["user"])
        self.assertIn("Write the whole corrected function `total` (app.py).", names[len(front):])
        self.assertIn("def total(xs):\n    out = 0\n    return out\n", text[len(front):])

    def test_a_function_is_named_in_the_file_the_key_wants(self):
        shown = f"== a.py (all 7 lines)\n{APP}\n== b.py (all 7 lines)\n{APP}"
        key = {**KEY, "steps": [{**KEY["steps"][0], "patch": [{"path": "b.py", "name": "total", "old": "x", "new": "y"}]}]}
        told = event("test_total", "1. x", shown)
        for more, projects in (({}, [key]), ({"shown": {"places": ["b.py:total"]}}, [])):
            found, _ = replay.prompts([{"kind": "start", "goal": GOAL}, {**told, **more}], projects)
            self.assertEqual(found[0][3], [("b.py", "total")])

    def test_a_perfect_prompt_names_every_change(self):
        change = lambda path, name, old="", new="x": {"path": path, "name": name, "old": old, "new": new}
        text = replay.asking({}, [change("a.py", "A.f", "x"), change("a.py", "g"), change("b.py", None), change("c.py", None)], [("a.py", "LIMIT")])
        for part in ("`A.f` in a.py\n", "`g` in a.py, which does not exist yet", "all of b.py, which", "all of c.py, which",
                     "`LIMIT` in a.py, which", "`# a.py`, `# b.py`, `# c.py`", "inside of its class"):
            self.assertIn(part, text)
        self.assertIn("`g` in a.py", replay.asking({}, [change("a.py", "g")]))

    def test_new_classes_that_a_change_rests_on_are_named(self):
        project = {"files": {"a.py": "OLD = 1\n\n\ndef f():\n    return OLD\n"},
                   "solution": {"a.py": "OLD = 1\nNEW = 2\nSPARE = 3\n\n\nclass Odd(ValueError):\n    pass\n\n\ndef f():\n    raise Odd(OLD + NEW)\n"}}
        self.assertEqual(replay.beside(project, common.differing(project)), [("a.py", "NEW"), ("a.py", "Odd")])

    def test_a_step_whose_solution_lash_cannot_apply_is_left_out(self):
        args = SimpleNamespace(base="", model="scripted", most=3, samples=2, dry=False, lash=common.LASH)
        out = io.StringIO()
        with mock.patch.object(replay, "judge", return_value=(True, False)), contextlib.redirect_stdout(out):
            self.assertEqual(replay.ceiling([MINI], args, lambda row: None), [])
        self.assertIn("0 steps asked, 0 left out because the solution changes more than 3 functions for them, 1 because", out.getvalue())

    def test_dry_sends_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder, "trace.jsonl")
            path.write_text("\n".join(map(json.dumps, [{"kind": "start", "goal": GOAL}, event("test_total", "1. x")])))
            key = pathlib.Path(folder, "key.json")
            key.write_text(json.dumps([KEY]))
            done = common.shell([sys.executable, "-B", str(common.HERE / "replay.py"), str(path), "--key", str(key), "--dry", "--base", "http://127.0.0.1:1/v1"], folder)
        self.assertEqual(done[0], 0, done[1])
        self.assertEqual(done[1].count("\n===== "), 3)

    def test_replies_of_a_scripted_server_are_measured(self):
        def answers(body):
            named = "Write the whole corrected function" in body["messages"][-1]["content"]
            return (RIGHT if named else f"```python\n# app.py\n{APP}```\n"), "stop"

        server, base = sim.serve(answers=answers)
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                rows = replay.compare(self.found(), ["old", "names"], base, "scripted", lambda row: None)
        finally:
            server.shutdown()
            server.server_close()
        self.assertEqual([(r["ending"], r["only"], r["top"], r["code"]) for r in rows], [("old", False, True, True), ("names", True, False, True)])
        self.assertIn("only named 1/1", replay.totals(rows, ["names"])[0])

    @NEEDS_LASH
    def test_the_ceiling_judges_replies_where_they_cannot_reach_the_hidden_program(self):
        right = replay.model_answer(PAIR, common.differing(PAIR))
        thin = THIN.replace("```python\n", "```python\n# sums/top.py\n")
        server, base = sim.serve(answers=lambda body: (right if body["seed"] == 1 else thin, "stop"))
        args = SimpleNamespace(base=base, model="scripted", most=3, samples=2, dry=False, lash=common.LASH)
        out = io.StringIO()
        try:
            with contextlib.redirect_stdout(out):
                rows = replay.ceiling([PAIR], args, lambda row: None)
        finally:
            server.shutdown()
            server.server_close()
        self.assertEqual([(r["test"], r["both"]) for r in rows], [(True, True), (True, False)])
        self.assertIn("1 steps asked", out.getvalue())
        self.assertTrue(all(line.startswith(replay.WARNING) for line in out.getvalue().splitlines()))


@NEEDS_LASH
class LoopTest(unittest.TestCase):
    def test_the_loop_runs_against_the_simulated_model(self):
        server, base = sim.serve()
        able, unable = ({"skill": s, "obey": 0.5, "repeat": 0.6, "seed": 1} for s in (1.0, 0.0))
        try:
            with ThreadPoolExecutor(3) as pool:
                solved = pool.submit(versus.run, "", PROJECTS[0], able, base, 20000)
                none = [pool.submit(versus.run, "", PROJECTS[1], unable, base, 1200) for _ in range(2)]
                solved, none = solved.result(), [n.result() for n in none]
        finally:
            server.shutdown()
            server.server_close()
        self.assertEqual((len(solved["closed"]), solved["false"]), (6, []))
        self.assertEqual(none[0]["closed"], [])
        self.assertEqual(none[0], none[1])


if __name__ == "__main__":
    unittest.main()
