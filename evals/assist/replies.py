"""Read what a model wrote when it was shown the result of the question's own program.

Nothing a model wrote is run here. An edit is applied as text and compared with the change that
the generator made. An edit that is neither right nor empty in that sense stays "unread": only
the sandbox could tell what it gives.
"""
import ast
import json
from pathlib import Path
import re
import sys
import warnings

sys.path.append(str(Path(__file__).resolve().parents[1]))
import compare  # noqa: E402

FENCE = re.compile(r"```[\w+-]*[ \t]*\n(.*?)(?:\n?```|\Z)", re.S)
LAST_LINE = re.compile(r"(?:print|console\.log)\((.*)\);?\s*\Z")
ORDER = re.compile(r"\bedit\s*\(|\banswer\s*=|\b(?:print|console\.log)\s*\(")
DOUBT = re.compile(r"\b(?:not|no|never|instead|unless|wrong|incorrect|if)\b|n't", re.I)


def spoken(text):
    """The reply without the thinking in front of it."""
    return text.rpartition("</think>")[2].strip()


def same_value(text, value):
    try:
        return compare.equal_json(json.loads(text), json.loads(value))
    except (ValueError, RecursionError):
        return compare.normalize(text) == compare.normalize(value)


def accepted(text, given):
    """Whether the reply settles for the value shown, in any of the spellings the lane takes."""
    text = spoken(text)
    fence = FENCE.fullmatch(text)
    text = (fence[1] if fence else text).strip().strip("`*").strip().removesuffix(".").strip("`*\"' ")
    if re.fullmatch(r"(?:answer\s*=\s*)?given;?", text, re.I) or same_value(text, given):
        return True
    if "\n" in text or re.search(r"[.!?]\s", text) or DOUBT.search(text):
        return False
    whole = r"(?<![\w.,-])" + re.escape(given) + r"(?!\w|[.,]\w)"
    rest, found = re.subn(whole, "", text)
    return found == 1 and not re.search(r"\d", rest)


def tree(text, mode="exec"):
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            return ast.parse(text, mode=mode)
    except (SyntaxError, ValueError, RecursionError, MemoryError):
        return None


def same_code(a, b, mode="exec"):
    """Equal but for layout and the kind of quotes. JavaScript is compared without its spaces."""
    left, right = tree(a, mode), tree(b, mode)
    if left and right:
        try:
            return ast.dump(left) == ast.dump(right)
        except RecursionError:
            pass
    return "".join(a.split()) == "".join(b.split())


def shown(program):
    """The expression in the last line, which is what the program prints."""
    last = LAST_LINE.search(program.strip().rpartition("\n")[2])
    return bare(last[1]) if last else None


def bare(expression):
    """The value a person would name: JSON.stringify only serves the printing."""
    inner = re.fullmatch(r"JSON\.stringify\((.*)\)", expression.strip())
    return inner[1] if inner else expression.strip()


def orders(block):
    """The edits of a block and the expression it answers with; None when it holds anything else."""
    block = re.sub(r"(?m)^\s*(?:const|let|var)\s+(?=answer\b)", "", block)
    body = tree(block)
    if body is None:
        return None
    edits, answer = [], None
    for step in body.body:
        if answer is not None:
            return None
        call = step.value if isinstance(step, ast.Expr) and isinstance(step.value, ast.Call) else None
        name = call.func.id if call and isinstance(call.func, ast.Name) and not call.keywords else None
        if name == "edit" and len(call.args) == 2 and all(
                isinstance(a, ast.Constant) and isinstance(a.value, str) for a in call.args):
            edits.append(tuple(a.value for a in call.args))
        elif name == "print" and len(call.args) == 1:
            answer = ast.get_source_segment(block, call.args[0])
        elif isinstance(step, ast.Assign) and [getattr(t, "id", None) for t in step.targets] == ["answer"]:
            answer = ast.get_source_segment(block, step.value)
        else:
            return None
    return edits, answer


def written(value):
    return value if isinstance(value, str) else json.dumps(value)


def settle(case, text, cut):
    """How the reply is taken and the answer it leads to: accepted, changed, unread or own words."""
    text = spoken(text)
    if cut:
        return "cut", text
    if accepted(text, case["given"]):
        return "accepted", case["given"]
    fence = FENCE.search(text)
    if not fence:
        return "own words", text
    read = orders(fence[1])
    if read is None or "program" not in case:
        # A fence around a mere value changes nothing: that is the model's own answer.
        return "unread" if ORDER.search(fence[1]) else "own words", text
    program, answer = case["program"], read[1]
    for old, new in read[0]:
        if not old or program.count(old) != 1:
            return "own words", text
        program = program.replace(old, new)
    if answer is not None and answer != "given":
        try:
            return "changed", written(ast.literal_eval(answer))
        except (ValueError, SyntaxError, TypeError, RecursionError, MemoryError):
            answer = bare(answer)
    else:
        answer = shown(program)

    def is_asked(at, expression):
        return expression and answer and same_code(program, at) and same_code(answer, expression, "eval")

    if is_asked(case["program"], shown(case["program"])):
        return "accepted", case["given"]
    if (is_asked(case["changed"], shown(case["changed"]))
            or is_asked(case["program"], shown(case["changed"]))
            and same_code(rest(case["program"]), rest(case["changed"]))):
        return "changed", written(case["expect"])
    return "unread", text


def settled(case, work):
    """Whether a value that the lane computed is the one it had shown, by the model's own words.

    The value cannot tell: where a question asks for another value than the printed one, the lane
    may show that one. Without an order to change anything the lane can only return what it showed.
    """
    work = spoken(work)
    if accepted(work, case["given"]):
        return True
    if case.get("change") == "asked":
        if accepted(work, written(case["expect"])):
            return True
    elif settle(case, work, False)[0] == "accepted":
        return True
    return not ORDER.search(work)


def rest(program):
    """The program without the line that prints."""
    return program.strip().rpartition("\n")[0]
