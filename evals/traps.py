"""Ask the exact tools the trap questions and count wrong direct answers.

Each question once got a wrong direct answer. A reply passes when the tools
decline or give an accepted answer; an empty list means they must decline.
Needs no model. The questions were read while the tools were repaired, so a
clean run guards against a relapse and says nothing about new questions.
"""
import argparse
import json
from pathlib import Path
import subprocess

FILE = Path(__file__).resolve().parent / "traps" / "questions.json"


def plain(text):
    try:
        return json.dumps(json.loads(text), ensure_ascii=False)
    except ValueError:
        return " ".join(text.split())


def passes(case, answer):
    return answer is None or plain(answer) in map(plain, case["accept"])


def ask(binary, prompts):
    lines = "".join(json.dumps({"id": i, "task": p}) + "\n" for i, p in enumerate(prompts))
    done = subprocess.run([str(binary), "engine"], input=lines, check=True,
                          capture_output=True, encoding="utf-8", timeout=300)
    replies = [json.loads(line) for line in done.stdout.splitlines()[1:]]
    if [r.get("id") for r in replies] != list(range(len(prompts))):
        raise SystemExit("The engine did not answer every question.")
    return replies


def answer_of(reply):
    """A command that says it could not run has not answered."""
    return None if reply["route"] == "python-error" else reply["answer"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="Path to your trusted build of lash")
    binary = parser.parse_args().binary.resolve(strict=True)
    cases = json.loads(FILE.read_text(encoding="utf-8"))
    replies = ask(binary, [c["prompt"] for c in cases])
    wrong = 0
    for case, reply in zip(cases, replies):
        if not passes(case, answer_of(reply)):
            wrong += 1
            print(f"Wrong {case['id']} ({reply['route']}) {reply['answer']!r}, accepted {case['accept']}")
    right = sum(answer_of(r) is not None for r in replies) - wrong
    print(f"Traps {len(cases)}  wrong {wrong}  right {right}  declined {len(cases) - wrong - right}")
    raise SystemExit(bool(wrong))


if __name__ == "__main__":
    main()
