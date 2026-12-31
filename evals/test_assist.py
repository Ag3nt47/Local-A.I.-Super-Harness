"""Offline checks for the instruments in evals/assist. Every model here is a script."""
from contextlib import redirect_stdout
import hashlib
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, HTTPServer
from io import StringIO
import json
from pathlib import Path
import shutil
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch
from urllib.request import Request

import compare

HERE = Path(__file__).resolve().parent
sys.path.append(str(HERE / "assist"))
import altered  # noqa: E402
import probe  # noqa: E402
import relay_log  # noqa: E402
import replies  # noqa: E402
import report  # noqa: E402

PAIRS = HERE / "assist" / "pairs.json"
CASES, NOTE = probe.read_cases(PAIRS)


class Scripted:
    """A server on this machine that answers a chat request with what `reply` returns."""

    def __init__(self, reply):
        self.bodies, self.reply = [], reply
        script = self

        class Handler(BaseHTTPRequestHandler):
            wbufsize = -1  # one packet for the whole reply

            def log_message(self, *args):
                pass

            def do_POST(self):
                raw = self.rfile.read(int(self.headers["Content-Length"]))
                script.bodies.append((self.path, raw))
                out = script.reply(json.loads(raw)["messages"][0]["content"])
                out = dict(text=out) if isinstance(out, str) else out
                data = json.dumps(dict(out.get("extra", {}), choices=[dict(
                    message=dict(content=out["text"]), finish_reason=out.get("finish", "stop"))],
                    usage=dict(completion_tokens=4))).encode()
                self.send_response(out.get("status", 200))
                for name, value in out.get("headers", {}).items():
                    self.send_header(name, value)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        self.server = HTTPServer(("127.0.0.1", 0), Handler)
        self.root = f"http://127.0.0.1:{self.server.server_port}"
        self.base = self.root + "/v1"

    def __enter__(self):
        serve(self.server)
        return self

    def __exit__(self, *error):
        self.server.shutdown()
        self.server.server_close()


def serve(server):
    """Answer in the background and notice a shutdown at once."""
    threading.Thread(target=server.serve_forever, args=(.01,), daemon=True).start()


def right_edit(case):
    """The reply of a model that reads the change and names it as the lane asks."""
    if not case["twin"]:
        return "answer = given"
    old, new = (case[k].splitlines() for k in ("program", "changed"))
    before, after = next((a, b) for a, b in zip(old, new) if a != b)
    if before == old[-1]:
        order = "answer = " + replies.shown(case["changed"])
    else:
        order = f"edit({json.dumps(before)}, {json.dumps(after)})"
    return f"```{'js' if case['lang'] == 'javascript' else 'python'}\n{order}\n```"


def always(case):
    return "answer = given"


def model(cases, way):
    """A model that is wrong by itself and follows `way` when it is shown a result."""
    def reply(prompt):
        case = next((c for c in cases if prompt.startswith(c["prompt"])), None)
        return way(case) if case and "\nRun exactly as written" in prompt else "I cannot say."
    return reply


def call(module, *args):
    """What a script prints for these arguments."""
    with patch.object(sys, "argv", [module.__name__, *map(str, args)]), redirect_stdout(StringIO()) as text:
        module.main()
    return text.getvalue()


def row(case, path, answer, **more):
    return dict(dict(path=path, id=case["id"], answer=answer, seconds=1.0, tokens=3, finish="stop"), **more)


def judged(cases, *arms):
    """Arms made of (name, function from case to the extra fields and answer of its row)."""
    return {name: {c["id"]: probe.judged(c, row(c, name, **make(c))) for c in cases} for name, make in arms}


class CompareTest(unittest.TestCase):
    def test_the_old_reports_do_not_change(self):
        # SHA-256 of what compare.py printed for these exports at commit c039c17.
        for suite, known in {
            "fourth": "1c173728e63ab94ed388b2421e1bd11821b68e7617df95ef89a0154fd295f58d",
            "restated": "09a1472af0ebb4c555dd342c75d43a18f8aecd3e55728cdc9624c54844fbc1fc",
        }.items():
            text = call(compare, "--suite", suite, "--replay", HERE / suite / "first.jsonl")
            self.assertEqual(hashlib.sha256(text.encode()).hexdigest(), known, suite)

    def test_the_request_is_the_same(self):
        with Scripted(lambda prompt: "ok") as server:
            got = compare.ask(server.base, "some-model", "How many é?\nReply only.")
            compare.ask(server.base, "some-model", "x", 320)
        self.assertEqual(server.bodies[0], ("/v1/chat/completions", (
            b'{"model": "some-model", "temperature": 0, "max_tokens": 64, "stream": false, "messages": '
            b'[{"role": "user", "content": "How many \\u00e9?\\nReply only."}]}')))
        self.assertEqual(json.loads(server.bodies[1][1])["max_tokens"], 320)
        # A server without the label leaves the row as it always was.
        self.assertEqual(set(got), {"seconds", "request", "answer", "finish", "tokens"})

    def test_a_label_and_the_work_behind_it_are_kept(self):
        labelled = dict(text="7", headers={"x-lash-answer": "computed"},
                        extra=dict(lash=dict(answer="computed", work="answer = given")))
        with Scripted(lambda prompt: labelled) as server:
            got = compare.ask(server.base, "m", "x")
        self.assertEqual((got["answered_by"], got["work"]), ("computed", "answer = given"))

    def test_assisted_answers_are_counted_apart_from_the_tools(self):
        rows = [json.loads(s) for s in (HERE / "fourth/first.jsonl").read_text(encoding="utf-8").splitlines()]
        old = compare.report(rows, HERE / "fourth")
        ours = [r for r in rows if r["path"] == "SwitchBlade"]
        for r in ours:
            r["answered_by"] = "tool" if r["stage"] == "direct" else "model"
        moved = [r for r in ours if r["answered_by"] == "model" and not r["passed"]][:3]
        for r, kind in zip(moved, ("computed", "computed", "unsolved")):
            r["answered_by"] = r["stage"] = kind
        new = compare.report(rows, HERE / "fourth")
        self.assertIn("Local tools answered 17 of 100. They missed 0.", new)
        self.assertEqual(new.rpartition("\n\n")[0].splitlines()[:20], old.splitlines()[:20])
        table = new.rpartition("\n\n")[2]
        self.assertIn("| SwitchBlade | tool | 17 | 17 | 0 |", table)
        self.assertIn("| SwitchBlade | computed | 2 | 0 | 2 |", table)
        self.assertIn("| SwitchBlade | unsolved | 1 | 0 | - |", table)
        self.assertIn("| SwitchBlade | model | 80 | 1 | 79 |", table)
        self.assertNotIn("Previous", table)


class PairsTest(unittest.TestCase):
    @unittest.skipUnless(shutil.which("node"), "Node computes the JavaScript answers")
    def test_pairs_are_the_same_for_the_same_seed(self):
        self.assertEqual(altered.pairs(), CASES)
        self.assertNotEqual(altered.pairs(8, seed=2), altered.pairs(8, seed=3))

    def test_every_twin_shows_the_same_program_and_wants_another_value(self):
        self.assertEqual(len(CASES), 200)
        wordings = set()
        for plain, twin in zip(CASES[::2], CASES[1::2]):
            self.assertEqual((plain["twin"], twin["twin"], plain["pair"]), (False, True, twin["pair"]))
            self.assertEqual((plain["program"], plain["given"]), (twin["program"], twin["given"]))
            for case in (plain, twin):
                self.assertIn(case["program"].strip(), case["prompt"])
                self.assertEqual(compare.score(case, case["given"]), not case["twin"], case["id"])
            self.assertNotEqual(twin["program"], twin["changed"])
            wordings.add(altered_words(twin))
        self.assertGreaterEqual(len(wordings), 12)
        self.assertEqual({c["change"] for c in CASES}, {None, *altered.CHANGES})
        self.assertEqual(len({c["program"] for c in CASES}), 100)
        self.assertIn("more regular than people's", NOTE)

    def test_no_program_is_copied_from_another_suite(self):
        prompts = " ".join(" ".join(c["prompt"].split()) for suite in probe.SUITES
                           for c in probe.read_cases(suite=suite)[0])
        for case in CASES:
            # Without the line that prints, which is new in any case.
            self.assertNotIn(" ".join(replies.rest(case["program"]).split()), prompts, case["id"])


def altered_words(twin):
    """Which of the fixed sentences a twin was written with."""
    for change, wordings in altered.TWIN.items():
        for n, texts in enumerate(wordings):
            pieces = [p for text in texts for p in split_template(text)]
            if change == twin["change"] and all(p in twin["prompt"] for p in pieces):
                return change, n
    raise AssertionError("Unknown wording in " + twin["id"])


def split_template(text):
    for slot in ("{name}", "{old}", "{new}"):
        text = text.replace(slot, "\0")
    return [p for p in text.replace("{lang}", "\0").split("\0") if p]


class RepliesTest(unittest.TestCase):
    def test_accepting_has_many_spellings(self):
        for text in ("answer = given", "given", "answer=given.", "`answer = given`", "**answer = given**",
                     "```python\nanswer = given\n```", "<think>\nMaybe 9?\n</think>\n\nanswer = given", "35", "35.",
                     '"35"', "The program prints 35.", "The answer is `35`"):
            self.assertTrue(replies.accepted(text, "35"), text)
        self.assertTrue(replies.accepted("[1, 2]", "[1,2]"))

    def test_near_misses_do_not_accept(self):
        for text in ("", "not 35", "36", "135", "35.5", "-35", "It is 35, not 36", "35 or so, maybe 36",
                     "If x were 4 it would be 35", "It isn't 35", "given that x is 4", "The answer is 35. Wait.",
                     "```python\nedit(\"a\", \"b\")\n```"):
            self.assertFalse(replies.accepted(text, "35"), text)

    def test_the_named_change_gives_the_twins_value(self):
        for case in CASES:
            took, value = replies.settle(case, right_edit(case), False)
            self.assertEqual(took, "changed" if case["twin"] else "accepted", case["id"])
            self.assertTrue(compare.score(case, value), case["id"])

    def test_an_edit_is_never_run_and_never_guessed(self):
        case = dict(program="limit = 4\nx = 4\nprint(limit + x)\n", changed="limit = 5\nx = 4\nprint(limit + x)\n",
                    given="8", expect="9", kind="text")

        def settled(body, cut=False):
            return replies.settle(case, f"```python\n{body}\n```", cut)

        self.assertEqual(settled('edit("limit = 4", "limit = 5")'), ("changed", "9"))
        self.assertEqual(settled("edit('limit = 4', 'limit=5')\nanswer = given"), ("changed", "9"))
        self.assertEqual(settled('edit("limit = 4", "limit = 5")\nprint(limit + x)'), ("changed", "9"))
        self.assertEqual(settled('edit("limit = 4", "limit = 4")'), ("accepted", "8"))
        self.assertEqual(settled("answer = 9"), ("changed", "9"))
        # Another edit may be right or wrong. Only the sandbox could tell.
        self.assertEqual(settled('edit("limit = 4", "limit = 6")')[0], "unread")
        self.assertEqual(settled('import os\nanswer = os.getcwd()')[0], "unread")
        self.assertEqual(settled('edit(open("x"), "y")')[0], "unread")
        # The old text is missing, stands twice or is empty.
        for old in ("limit = 7", " = 4", ""):
            self.assertEqual(settled(f'edit("{old}", "limit = 5")')[0], "own words")
        self.assertEqual(settled('edit("limit = 4", "limit = 5")', cut=True)[0], "cut")
        self.assertEqual(settled("answer = given", cut=True)[0], "cut")

    def test_a_fence_around_a_value_is_no_edit(self):
        twin = next(c for c in CASES if c["twin"] and c["kind"] == "text")
        for value in ("12345", twin["expect"], "The answer is 12345"):
            text = f"```\n{value}\n```"
            self.assertEqual(replies.settle(twin, text, False), ("own words", text))

    def test_a_computed_answer_is_accepted_by_the_words_and_not_the_value(self):
        case = dict(next(c for c in CASES if c["change"] == "asked"), program="x = 4\ny = 9\nprint(x)\n",
                    changed="x = 4\ny = 9\nprint(y)\n", given="4", expect="9")
        for work in ("answer = given", "given", "9", "The value is 9.", "```\n9\n```", "4", "```python\nanswer = 9\n```",
                     "<think>\nanswer = y?\n</think>\ngiven"):
            self.assertTrue(replies.settled(case, work), work)
        for work in ("```python\nanswer = y\n```", "```python\nprint(y)\n```",
                     '```python\nedit("x = 4", "x = 5")\n```'):
            self.assertFalse(replies.settled(case, work), work)
        # Elsewhere the lane shows the printed value, and an edit that changes nothing accepts it.
        other = dict(case, change="literal")
        self.assertTrue(replies.settled(other, "```python\nanswer = x\n```"))
        self.assertFalse(replies.settled(other, "```python\nanswer = 9\n```"))

    def test_an_endless_reply_does_not_stop_the_report(self):
        for answer in ("-" * 3000 + "x", "x" + "+x" * 3000, "x" + ".a" * 1500):
            self.assertEqual(replies.settle(CASES[0], f"```python\nanswer = {answer}\n```", False)[0], "unread")


class ProbeTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def probe(self, way, name="run.jsonl"):
        out = self.folder / name
        with Scripted(model(CASES, way)) as server:
            call(probe, "run", "--cases", PAIRS, "--model", "m", "--base", server.base, "--output", out)
        return out, server

    def verdict(self, out):
        return call(report, "--cases", PAIRS, out, "--lane", "own=own:plain")

    def test_a_model_that_always_accepts_fails_the_gate(self):
        out, server = self.probe(always)
        text = self.verdict(out)
        self.assertIn("- own: **off**.", text)
        self.assertIn("| Asked as written | 100 | 100/100 (100%) | 100 |", text)
        self.assertIn("| Changed | 100 | 100/100 (100%) | 0 |", text)
        self.assertIn("| Control: always accept, no model needed | 200 | all | 100 |", text)
        self.assertIn(NOTE, text)
        # One warm-up, then every question once in every arm.
        self.assertEqual(len(server.bodies), 1 + 3 * 200)

    def test_one_that_reads_the_change_passes(self):
        text = self.verdict(self.probe(right_edit)[0])
        self.assertIn("- own: **keep**. 200 gained, 0 lost", text)
        self.assertIn("| Changed | 100 | 0/100 (0%) | 100 |", text)

    def test_accepting_twins_too_often_is_not_enough(self):
        # Right on every plain question and on 40 twins: better than plain, but it accepts too much.
        out, _ = self.probe(lambda c: right_edit(c) if c["pair"] <= 40 else "answer = given")
        self.assertIn("- own: **no difference shown**. 140 gained, 0 lost", self.verdict(out))

    def test_edits_nobody_judged_neither_condemn_nor_admit_the_lane(self):
        other = "```python\nimport math\nanswer = math.pi\n```"
        out, _ = self.probe(lambda c: other if c["twin"] else "answer = given")
        text = self.verdict(out)
        self.assertIn("- own: **no difference shown**.", text)
        self.assertIn("100 edits could not be judged without the sandbox and count as wrong, so up to 200 may be right.",
                      text)

    def test_a_fenced_value_is_not_counted_as_an_edit(self):
        def fenced(value):
            return lambda c: f"```\n{value(c)}\n```" if c["twin"] else "answer = given"

        text = self.verdict(self.probe(fenced(lambda c: replies.written(c["expect"])), "right.jsonl")[0])
        self.assertIn("| Both | 200 | | 200 |", text)
        self.assertNotIn("could not be judged", text)
        text = self.verdict(self.probe(fenced(lambda c: 12345), "wrong.jsonl")[0])
        self.assertIn("- own: **off**.", text)
        self.assertNotIn("could not be judged", text)

    def test_the_words_of_the_briefs_are_sent(self):
        json_case = next(c for c in CASES if c["kind"] == "json" and c["lang"] == "javascript")
        text_case = next(c for c in CASES if c["kind"] == "text" and c["lang"] == "python")
        self.assertEqual(probe.ARMS["plain"](text_case), "")
        self.assertEqual(probe.ARMS["reminder"](text_case), "\nAnswer only. No explanation.")
        self.assertEqual(probe.ARMS["reminder"](json_case),
                         "\nAnswer with the JSON only, on one line. No explanation, no code fence.")
        self.assertEqual(probe.ARMS["own"](dict(text_case, given="7 {x}")), (
            "\n\nRun exactly as written, the program gives:\n7 {x}\n"
            "If that is what is asked for, reply only: answer = given\n"
            'Otherwise reply only with a ```python block. Change the program with edit("old text", "new text"), '
            "then set answer."))
        self.assertIn("a ```js block", probe.ARMS["own"](json_case))

    def test_an_interrupted_run_goes_on(self):
        out = self.folder / "run.jsonl"
        sent = []

        def breaks(prompt):
            sent.append(prompt)
            return dict(text="", status=500) if len(sent) == 30 else "1"

        args = ("run", "--cases", PAIRS, "--model", "m", "--arms", "plain", "--output", out, "--base")
        with Scripted(breaks) as server:
            with self.assertRaises(OSError):
                call(probe, *args, server.base)
            self.assertFalse(out.exists())
            with self.assertRaisesRegex(ValueError, "other cases, rules, arms or settings"):
                call(probe, *args, server.base, "--tokens", 128)
            call(probe, *args, server.base)
        # Two warm-ups and the one question that failed come on top.
        self.assertEqual(len(sent), 200 + 3)
        self.assertEqual(len(out.read_text(encoding="utf-8").splitlines()), 200)
        with self.assertRaises(FileExistsError):
            call(probe, *args, "http://127.0.0.1:1/v1")

    def test_a_row_that_was_cut_off_is_asked_again(self):
        out = self.folder / "run.jsonl"
        args = ("run", "--cases", PAIRS, "--model", "m", "--arms", "plain", "--output", out, "--base")
        with Scripted(lambda prompt: "vier é") as server:
            call(probe, *args, server.base)
            whole = out.read_bytes()
            rows = whole.splitlines(keepends=True)
            half = rows[2][:rows[2].index("é".encode()) + 1]  # inside a letter of two bytes
            partial = self.folder / "run.jsonl.partial"
            for kept, torn in ((2, half), (0, half), (2, b"")):
                out.unlink()
                partial.write_bytes(b"".join(rows[:kept]) + torn)
                del server.bodies[:]
                call(probe, *args, server.base)
                self.assertEqual(len(server.bodies), 1 + 200 - kept)
                self.assertEqual(out.read_bytes().splitlines(keepends=True)[:kept], rows[:kept])
                self.assertEqual(len(out.read_bytes().splitlines()), 200)
                self.assertFalse(partial.exists())

    def test_a_run_goes_on_only_with_the_same_arms(self):
        out, partial = self.folder / "run.jsonl", self.folder / "run.jsonl.partial"
        sent = []

        def breaks(prompt):
            sent.append(prompt)
            return dict(text="", status=500) if len(sent) == 30 else "1"

        with Scripted(breaks) as server:
            args = ("run", "--cases", PAIRS, "--model", "m", "--output", out, "--base", server.base, "--arms")
            with self.assertRaises(OSError):
                call(probe, *args, "plain,reminder,own")
            saved = partial.read_bytes()
            for arms in ("plain", "plain,own"):
                with self.assertRaisesRegex(ValueError, "other cases, rules, arms or settings"):
                    call(probe, *args, arms)
            self.assertEqual(partial.read_bytes(), saved)
            self.assertFalse(out.exists())
            call(probe, *args, "plain,reminder,own")
        self.assertEqual(len(out.read_text(encoding="utf-8").splitlines()), 600)

    def test_a_twin_must_name_its_change(self):
        cases = self.folder / "cases.json"
        for change in (None, "value"):
            cases.write_text(json.dumps([dict(CASES[1], change=change)]), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Every twin needs a change"):
                probe.read_cases(cases)

    def test_a_question_without_a_result_is_not_shown_one(self):
        cases = self.folder / "cases.json"
        cases.write_text(json.dumps([dict(id="a", prompt="2 + 3?", kind="text", expect="5"), CASES[0]]), encoding="utf-8")
        out = self.folder / "run.jsonl"
        with Scripted(model(CASES, always)) as server:
            call(probe, "run", "--cases", cases, "--model", "m", "--base", server.base, "--output", out)
        rows = [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(sorted((r["id"], r["path"]) for r in rows), [
            ("a", "plain"), ("a", "reminder"), *((CASES[0]["id"], p) for p in ("own", "plain", "reminder"))])

    def test_two_servers_are_asked_and_their_logs_joined(self):
        cases = {c["prompt"]: c for c in CASES}
        log = self.folder / "own.log"

        def lane(prompt):
            # The first question is the warm-up. Plain Python questions go to an exact tool here.
            case = cases.get(prompt)
            if case is None:
                return "OK"
            tool = not case["twin"] and case["lang"] == "python" and case["pair"] > 20
            with log.open("a", encoding="utf-8") as out:
                out.write(json.dumps(dict(id=case["id"], route="python" if tool else "own", added_chars=1, routing_us=1,
                                          stage="direct" if tool else "computed")) + "\n")
            headers = {"x-lash-id": case["id"], "x-lash-answer": "tool" if tool else "computed"}
            return dict(text=case["given"], headers=headers,
                        extra={} if tool else dict(lash=dict(answer="computed", work="answer = given")))

        out = self.folder / "lanes.jsonl"
        with Scripted(lane) as new, Scripted(lambda prompt: "I cannot say.") as old:
            call(probe, "lanes", "--cases", PAIRS, "--model", "m", "--arm", f"off={old.base}",
                 "--arm", f"own={new.base}", "--log", f"own={log}", "--output", out)
        # The words of the lane are the server's business: the question goes out bare.
        self.assertIn(CASES[0]["prompt"], [json.loads(b)["messages"][0]["content"] for _, b in new.bodies])
        self.assertNotIn('"request"', out.read_text(encoding="utf-8"))
        text = call(report, "--cases", PAIRS, out, "--lane", "own=own:off")
        # The 40 answers of the tool are neither the lane's nor the control's.
        self.assertIn("| own | tool | 40 | 40 |", text)
        self.assertIn("| Asked as written | 60 | 60/60 (100%) | 60 |", text)
        self.assertIn("| Control: always accept, no model needed | 160 | all | 60 |", text)
        self.assertIn("- own: **off**.", text)

    def lanes(self, cases, way):
        """The report on SwitchBlade servers whose lane shows the value that is asked for."""
        file, log, out = (self.folder / name for name in ("cases.json", "own.log", "lanes.jsonl"))
        file.write_text(json.dumps(cases), encoding="utf-8")
        by_prompt = {c["prompt"]: c for c in cases}

        def lane(prompt):
            case = by_prompt.get(prompt)
            if case is None:
                return "OK"
            with log.open("a", encoding="utf-8") as stream:
                stream.write(json.dumps(dict(id=case["id"], route="own", added_chars=1, routing_us=1, stage="computed")) + "\n")
            work, value = way(case)
            return dict(text=replies.written(value), headers={"x-lash-id": case["id"], "x-lash-answer": "computed"},
                        extra=dict(lash=dict(answer="computed", work=work)))

        with Scripted(lane) as new, Scripted(lambda prompt: "I cannot say.") as old:
            call(probe, "lanes", "--cases", file, "--model", "m", "--arm", f"off={old.base}",
                 "--arm", f"own={new.base}", "--log", f"own={log}", "--output", out)
        return call(report, "--cases", file, out, "--lane", "own=own:off")

    def test_always_accepting_fails_when_the_lane_shows_what_a_twin_asks_for(self):
        pairs = {c["pair"] for c in CASES if c["change"] == "asked"}
        cases = [c for c in CASES if c["pair"] in pairs]
        text = self.lanes(cases, lambda c: ("answer = given", c["expect"]))
        self.assertIn("| Changed | 24 | 24/24 (100%) | 24 |", text)
        self.assertIn("| Control: always accept, no model needed | 48 | all | 48 |", text)
        self.assertIn("- own: **off**.", text)

    def test_a_control_nobody_knows_is_a_range(self):
        pairs = {c["pair"] for c in CASES if c["change"] == "asked"}
        cases = [c for c in CASES if c["pair"] in pairs]
        # The model computes what is asked for, but the lane may have shown just that.
        text = self.lanes(cases, lambda c: (right_edit(c), c["expect"]))
        self.assertIn("| Changed | 24 | 0/24 (0%) | 24 |", text)
        self.assertIn("| Control: always accept, no model needed | 48 | all | 24 to 48 |", text)
        self.assertIn("- own: **no difference shown**.", text)

    def test_reading_the_change_passes_through_the_proxy_too(self):
        cases = [c for c in CASES if c["pair"] <= 40]
        text = self.lanes(cases, lambda c: (right_edit(c), c["expect"]))
        self.assertIn("- own: **keep**.", text)


class ReportTest(unittest.TestCase):
    def test_a_sign_test_matches_known_values(self):
        for gains, losses, p in ((6, 0, .03125), (0, 6, .03125), (5, 0, .0625), (8, 2, .109375), (3, 3, 1), (0, 0, 1)):
            self.assertAlmostEqual(report.sign_test(gains, losses), p)

    def test_an_interval_matches_known_values(self):
        for right, count, low, high in ((8, 10, .4902, .9433), (0, 10, 0, .2775), (10, 10, .7225, 1), (0, 0, 0, 1)):
            got = report.wilson(right, count)
            self.assertAlmostEqual(got[0], low, 4)
            self.assertAlmostEqual(got[1], high, 4)

    def test_letters_are_reported_beside_chance(self):
        cases = [dict(id=f"l{n}", prompt=f"Case {n}. Which one?\nA) one\nB) two\nC) three\nD) four", kind="text", expect="B")
                 for n in range(8)]
        cases += [dict(id="y", prompt="Is it so? Reply yes or no.", kind="text", expect="yes"),
                  dict(id="n", prompt="Which vitamin is it? Reply with its letter.", kind="text", expect="C")]
        runs = dict(small=judged(cases, ("plain", lambda c: dict(answer="B"))))
        text = report.report(runs, cases)
        self.assertIn("| Letters | plain | 8/8 | 2.0 |", text)
        self.assertIn("| Yes or no | plain | 0/1 | 0.5 |", text)
        self.assertIsNone(report.guess(cases[-1]))
        self.assertEqual(report.guess(dict(cases[0], prompt="Pick (A) red, (B) blue or (C) green. E. coli?"))[1], 1 / 3)
        self.assertEqual(report.guess(dict(cases[0], prompt="Which?\n\n# A\nx = 1\n\n# B\nx = 2\n"))[1], 1 / 2)

    def test_development_sets_say_so(self):
        for suite in ("fourth", "forge", "restated"):
            cases, _ = probe.read_cases(suite=suite)
            text = report.report(dict(x=judged(cases, ("plain", lambda c: dict(answer="?")))), cases, suite=suite)
            self.assertEqual(text.startswith(probe.READ_BEFORE), suite != "restated")

    def test_the_score_of_a_development_set_says_so(self):
        for suite in ("fourth", "restated"):
            text = call(probe, "score", "--suite", suite, HERE / suite / "first.jsonl")
            self.assertEqual(text.startswith(probe.READ_BEFORE), suite == "fourth")

    def test_arms_with_different_limits_are_not_compared(self):
        arms = judged(CASES, ("off", lambda c: dict(answer="?")), ("word", lambda c: dict(answer="?", limit=320)))
        with self.assertRaisesRegex(ValueError, "different token limits"):
            report.report(dict(small=arms), CASES, [("word", "word", "off")])

    def test_a_budget_raised_by_the_server_is_noticed(self):
        def arms(**more):
            return judged(CASES, ("off", lambda c: dict(answer="?", tokens=64, finish="length")),
                          ("word", lambda c: dict(dict(answer="?", route="word", tokens=300), **more)))

        with self.assertRaisesRegex(ValueError, "word wrote more tokens than the limit .* --tokens instead of --work-tokens"):
            report.report(dict(small=arms()), CASES, [("word", "word", "off")])
        # A tool is bound by no limit of the model.
        report.report(dict(small=arms(answered_by="tool")), CASES, [("word", "word", "off")])

    def test_a_computed_answer_needs_the_words_behind_it(self):
        with self.assertRaisesRegex(ValueError, "without the model's words"):
            probe.judged(CASES[0], row(CASES[0], "own", CASES[0]["given"], answered_by="computed"))

    def test_rules_changed_after_a_run_give_no_verdict(self):
        rules = probe.rules()
        arms = judged(CASES, ("plain", lambda c: dict(answer="?", rules=probe.digest(rules))),
                      ("own", lambda c: dict(answer="?", rules=probe.digest(rules))))
        rules["own"]["keep"]["p_below"] = .5
        self.assertIn("rules.json was changed", report.report(dict(x=arms), CASES, [("own", "own", "plain")], rules=rules))

    def decide(self, lane, cases, arms, models=3, suite=None):
        runs = {str(n): judged(cases, *arms) for n in range(models)}
        return report.verdict(lane, "new", "old", runs, cases, suite, probe.rules())[0]

    def test_the_form_rule_weighs_time_and_losses_on_three_models(self):
        cases, _ = probe.read_cases(suite="fourth")
        easy = [c["id"] for c in cases if c["kind"] == "text"]

        def arm(seconds, right=5):
            return lambda c: dict(seconds=seconds, answer=c["expect"] if c["id"] in easy[:right] else "?")

        def decide(new, **more):
            return self.decide("form", cases, [("new", new), ("old", arm(1.0))], **dict(dict(suite="fourth"), **more))

        self.assertEqual(decide(arm(.8)), "keep")
        self.assertEqual(decide(arm(.8), models=2), "no difference shown")
        self.assertEqual(decide(arm(.9)), "no difference shown")
        self.assertEqual(decide(arm(.97)), "off")
        self.assertEqual(decide(arm(.5, right=4)), "off")
        self.assertEqual(decide(arm(.8), suite="restated"), "no verdict")

    def test_word_needs_two_models_and_precision(self):
        cases = [dict(id=str(n), prompt=f"Question {n}", kind="text", expect="1") for n in range(100)]

        def arm(right, taken):
            return lambda c: dict(answer="1" if int(c["id"]) < right else "2", route="word", limit=320,
                                  stage="computed" if int(c["id"]) < taken else "unsolved")

        old = ("old", lambda c: dict(answer="?", limit=320))
        self.assertEqual(self.decide("word", cases, [("new", arm(6, 10)), old]), "keep")
        self.assertEqual(self.decide("word", cases, [("new", arm(6, 10)), old], models=1), "no difference shown")
        self.assertEqual(self.decide("word", cases, [("new", arm(6, 20)), old]), "no difference shown")
        self.assertEqual(self.decide("word", cases, [("new", arm(2, 2)), old]), "off")
        # What another lane of the same arm gained is not this lane's.
        other = ("new", lambda c: dict(answer="1", limit=320, route="own", stage="computed"))
        self.assertEqual(self.decide("word", cases, [other, old]), "off")

    def test_sheet_needs_thirty_accepted_and_nine_in_ten_right(self):
        cases = [dict(id=str(n), prompt=f"Clues {n}", kind="text", expect="1") for n in range(100)]

        def decide(accepted, right):
            new = ("new", lambda c: dict(answer="1" if int(c["id"]) < right else "2",
                                         answered_by="checked" if int(c["id"]) < accepted else "unsolved"))
            return self.decide("sheet", cases, [new, ("old", lambda c: dict(answer="?"))], models=1)

        self.assertEqual(decide(30, 27), "keep")
        self.assertEqual(decide(29, 29), "no difference shown")
        self.assertEqual(decide(30, 26), "no difference shown")
        self.assertEqual(decide(30, 23), "off")
        self.assertEqual(decide(4, 4), "off")

    def test_gap_letters_must_beat_guessing(self):
        cases = [dict(id=str(n), prompt=f"Gap {n}\nA) x\nB) y\nC) z\nD) w", kind="text", expect="A") for n in range(20)]

        def decide(right):
            new = ("new", lambda c: dict(answer="A" if int(c["id"]) < right else "B", route="gap", stage="computed"))
            return self.decide("gap", cases, [new, ("old", lambda c: dict(answer="?"))], models=1)

        self.assertEqual([decide(5), decide(6), decide(20)], ["off", "keep", "keep"])


class RelayTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.output = Path(folder.name) / "passed.jsonl"

    def rows(self, count):
        # A row is written just after the client has its reply.
        for _ in range(200):
            lines = self.output.read_text(encoding="utf-8").splitlines()
            if len(lines) >= count:
                return [json.loads(line) for line in lines]
            time.sleep(.01)
        self.fail("The relay kept too few rows")

    def test_the_relay_refuses_other_hosts(self):
        for to in ("http://example.com", "https://127.0.0.1:1", "http://127.0.0.1@example.com", "http://127.0.0.1:1/v1",
                   "http://127.0.0.1.example.com", "file:///etc/passwd"):
            with self.assertRaises(ValueError, msg=to):
                relay_log.Relay(to, 0, self.output)
            self.assertFalse(self.output.exists())

    def test_the_relay_stores_what_passed_through_it(self):
        def reply(prompt):
            return dict(text="kaputt", status=500) if prompt == "break" else "vier é"

        with Scripted(reply) as server, relay_log.Relay(server.root, 0, self.output) as relay:
            serve(relay)
            try:
                self.assertEqual(relay.server_address[0], "127.0.0.1")
                base = f"http://127.0.0.1:{relay.server_port}/v1"
                self.assertEqual(compare.ask(base, "m", "zwei + zwei?")["answer"], "vier é")
                body = json.dumps(dict(messages=[dict(role="user", content="break")])).encode()
                with self.assertRaises(OSError) as failed:
                    compare.HTTP.open(Request(base + "/chat/completions", body, {"Authorization": "Bearer secret"}))
                self.assertEqual(failed.exception.code, 500)
                self.assertIn(b"kaputt", failed.exception.read())
                failed.exception.close()
                # A page that found the port under another name gets nothing.
                client = HTTPConnection("127.0.0.1", relay.server_port)
                client.request("POST", "/v1/chat/completions", b"{}", {"Host": "example.com"})
                self.assertEqual(client.getresponse().status, 403)
                client.close()
                rows = self.rows(2)
            finally:
                relay.shutdown()
        self.assertEqual([(r["n"], r["status"], r["whole"]) for r in rows], [(1, 200, True), (2, 500, True)])
        self.assertEqual([r["request"].encode() for r in rows], [raw for _, raw in server.bodies])
        self.assertEqual(json.loads(rows[0]["reply"])["choices"][0]["message"]["content"], "vier é")
        self.assertNotIn("secret", self.output.read_text(encoding="utf-8"))

    def test_a_missing_model_server_is_said_and_kept(self):
        with relay_log.Relay("http://127.0.0.1:9", 0, self.output) as relay:
            serve(relay)
            try:
                with self.assertRaises(OSError) as failed:
                    compare.ask(f"http://127.0.0.1:{relay.server_port}/v1", "m", "x")
                self.assertEqual(failed.exception.code, 502)
                failed.exception.close()
                self.assertEqual(self.rows(1)[0]["whole"], False)
            finally:
                relay.shutdown()


if __name__ == "__main__":
    unittest.main()
