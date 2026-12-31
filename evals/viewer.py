"""Create a portable HTML report from a paired local benchmark run, with no web service."""
import argparse
import json
import statistics
from html import escape
from pathlib import Path

import compare
import scorecard


def seconds(s):
    return f"{s * 1000:.1f} ms" if s < 0.1 else f"{s:.3f} s"


def render(rows, suite, *, initial=None):
    full = suite == "crux-full"
    if full:
        import crux
        import crux_check
        from contextlib import redirect_stdout
        from io import StringIO

        folder = compare.HERE / "crux"
        cases = crux.load(folder / "cruxeval.jsonl", all_examples=True)
        if initial is None:
            raise ValueError("Provide --initial for the first full development run")
        for record in (initial, rows):
            if any(row["path"] != "SwitchBlade" for row in record):
                raise ValueError("Use two single-endpoint CRUXEval records")
            with redirect_stdout(StringIO()):
                crux_check.report(record, cases)
        rows = [dict(r, path="Previous") for r in initial] + rows
    else:
        if initial is not None:
            raise ValueError("--initial applies only to crux-full")
        folder = compare.HERE if suite == "original" else compare.HERE / suite
        compare.report(rows, folder)  # Require complete pairs and check saved grades.
        cases = compare.read_suite(folder)
    labels = {"Previous": "First run", "SwitchBlade": "Retest"} if full else {}
    paths = [p for p in ("Raw", "Previous", "SwitchBlade") if any(r["path"] == p for r in rows)]
    if len(paths) < 2 or "SwitchBlade" not in paths:
        raise ValueError("Use the viewer with a paired comparison")
    baseline = "Previous" if "Previous" in paths else "Raw"
    index = {(r["id"], r["path"]): r for r in rows}
    icon = (compare.HERE.parent / "assets" / "switchblade.svg").read_text(encoding="utf8")
    summaries = []
    for path in paths:
        data = [r for r in rows if r["path"] == path]
        total = sum(r["passed"] for r in data)
        times = [r["seconds"] for r in data]
        summaries.append(f'<div class="tile"><b>{labels.get(path, path)}</b><h2>{total}<small> / {len(data)} passed</small></h2>'
                         f'<meter min="0" max="{len(data)}" value="{total}">{total}</meter>'
                         f'<p>{seconds(statistics.median(times))} median · {sum(times):.3f} s total</p></div>')
    details = []
    for c in cases:
        data = {path: index[c['id'], path] for path in paths}
        active = data["SwitchBlade"]
        before = data[baseline]["passed"]
        ok = active["passed"]
        flag = "gain" if ok and not before else "loss" if before and not ok else "pass" if ok else "miss"
        route = escape(active.get("route", "unlogged"))
        local = active.get("stage") == "direct"
        status = "Local" if local else "Model" if "stage" in active else "Unknown"
        expected = c["expect"]
        if c["kind"] == "json":
            expected = json.dumps(expected, ensure_ascii=False)
        replies = []
        for name, row in data.items():
            result = "Pass" if row["passed"] else "Miss"
            stopped = " · Token cap" if row["finish"] == "length" else ""
            replies.append(f'<div><b>{labels.get(name, name)}</b><p class="{result}">{result} · {seconds(row["seconds"])}{stopped}</p>'
                           f'<pre>{escape(row["answer"])}</pre></div>')
        details.append(f"""
        <details data-group="{c['group']}" data-grade="{'pass' if ok else 'miss'} {flag}" data-path="{status}">
          <summary><span>{c['id']}</span><span>{route} · {status}</span>
            <span class="{'Pass' if ok else 'Miss'}">{flag.capitalize()}</span>
            <span>{seconds(active['seconds'])}</span></summary>
          <div class="body">
            <b>Question</b><pre>{escape(c['prompt'])}</pre>
            <b>Expected · {escape(c['kind'])}</b><pre>{escape(str(expected))}</pre>
            <div class="cols">{''.join(replies)}</div>
          </div>
        </details>""")
    selected = [r for r in rows if r["path"] == "SwitchBlade"]
    direct = [r for r in selected if r.get("stage") == "direct"]
    count = sum(r["passed"] for r in direct)
    versions = ""
    attribution = ""
    if any("stage" in r for r in selected):
        versions = (f'<p>SwitchBlade answered {len(direct)} locally, including {count} correct. '
                    f'The remaining {len(selected)-len(direct)} went to the model.</p>')
    if "Previous" in paths:
        old = [r for r in rows if r["path"] == "Previous"]
        n = sum(r["passed"] for r in old)
        m = sum(r["passed"] for r in selected)
        elapsed = scorecard.seconds(selected, "total")
        previous = scorecard.seconds(old, "total")
        quality = scorecard.metric(n, m, ceiling=len(cases))
        speed = scorecard.metric(previous, elapsed)
        gains = sum(r["passed"] and not index[r["id"], "Previous"]["passed"] for r in selected)
        versions += (f'<p><b>50% quality goal</b> {quality} · <b>50% time goal</b> {speed} '
                     f'({elapsed/previous-1:+.1%}) · {gains} gained · {gains+n-m} lost</p>')
    if full:
        versions += ("<p>Both runs used development builds of 0.3. The first run included 100 development "
                     "questions and 700 remaining functions. All questions were visible before the retest. "
                     "These timings come from separate runs.</p>")
    if suite in ("crux", "crux-full"):
        license_text = (folder / "LICENSE").read_text(encoding="utf-8")
        attribution = (f'<footer><p>CRUXEval by Meta · {len(cases)} Python output problems, with a custom '
                       'prompt and literal checker. This is not an official leaderboard score.</p>'
                       f'<pre>{escape(license_text)}</pre></footer>')
    name = {"crux-full": "CRUXEval-O development retest", "crux": "CRUXEval-O sample", "gauntlet": "Multi-step tasks", "crucible": "Harder multi-step tasks", "rewrites": "Rewritten harder tasks", "restated": "Restated harder tasks", "fourth": "Fourth wording of the harder tasks", "forge": "Long code and planning"}.get(suite, suite.title())
    return (HEAD + f'<main><header>{icon}<b>SwitchBlade</b> / Local evaluation</header>'
            f'<h1>{len(cases)} tasks · {escape(name)}</h1>'
            f'<section class="cols">{"".join(summaries)}</section>{versions}'
            '<p>End-to-end timing for one request per task. A pass uses the frozen short-answer checker. '
            f'Gains and losses compare {labels.get("SwitchBlade", "SwitchBlade")} with {labels.get(baseline, baseline)}. Open a row for the question, reference and replies.</p>'
            + FILTERS + ''.join(details) + attribution + '</main>' + SCRIPT)


HEAD = """<!doctype html>
<html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'">
<title>SwitchBlade · Local evaluation</title>
<style>
:root{color-scheme:dark;font:16px/1.5 system-ui,sans-serif;color:#f1f4fa;background:#0c1016}
*{box-sizing:border-box}main{max-width:1100px;margin:auto;padding:4vw 3vw 10vw}header,nav{display:flex;align-items:center;gap:.7em;flex-wrap:wrap}
header{color:#aebcc9}header b{color:white}svg{width:42px;height:42px}h1{font-size:clamp(1.65rem,5vw,3.3rem);letter-spacing:-.045em;margin:.5em 0}
.cols{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr));gap:14px}
.tile,.body{padding:1.2rem;background:#161f29;border-radius:12px}.tile:last-child{outline:1px solid #ff8e49}
h2{font-size:2rem;line-height:1.05;margin:.35em 0}small,p,output{font-weight:400;color:#b7c6d4;font-size:.9rem}
p{margin:.7em 0;max-width:82ch}.tile p{margin-bottom:0}meter{width:100%;height:12px}
nav{margin:1.3em 0}input,select{padding:.65em;border:1px solid #354556;color:inherit;border-radius:7px;background:#111923;font:inherit;font-size:.87rem}
input{min-width:8rem;flex:auto}output{min-width:6em}details{border-top:1px solid #273443}
summary{display:grid;cursor:pointer;align-items:center;padding:.85em 0;grid-template-columns:1fr 1.5fr .65fr .75fr;gap:.35em;font-size:clamp(.72rem,2.6vw,.96rem)}
summary:hover{background:#17202a}summary span:first-child{font-weight:600}summary span:first-child:before{content:"＋ ";color:#fb9447}
details[open] summary span:first-child:before{content:"− "}summary span:last-child{text-align:right;font-variant-numeric:tabular-nums}
.Pass{color:#71e2be}.Miss{color:#ffae87}pre{white-space:pre-wrap;overflow-wrap:anywhere;font:14px/1.55 ui-monospace,monospace;color:#dae6ef}
.body{margin-bottom:.75em}.body .cols{border-top:1px solid #354556;padding-top:1em}b{font-weight:620}
</style>"""
FILTERS = """
<nav aria-label="Filter questions">
<select id="group" aria-label="Category"><option value="">All categories</option><option value="code">Coding</option>
<option value="reasoning">Reasoning</option><option value="general">General</option><option value="planning">Planning</option></select>
<select id="grade" aria-label="Outcome"><option value="">All results</option><option value="gain">Gains</option>
<option value="loss">Losses</option><option value="pass">Passed</option><option value="miss">Missed</option></select>
<select id="path" aria-label="Execution"><option value="">All paths</option><option>Local</option><option>Model</option></select>
<input type="search" id="search" aria-label="Search" placeholder="Search questions or replies">
<output aria-live="polite">100 tasks</output></nav>"""
SCRIPT = """
<script>
const rows = Array.from(document.querySelectorAll('details'));
const controls = Array.from(document.querySelectorAll('select'));
function filterTasks(){
  const search = document.querySelector('#search').value.toLowerCase().trim();
  let count = 0;
  for (const row of rows){
    row.hidden = !controls.every(x => !x.value || row.dataset[x.id].split(' ').includes(x.value))
      || !row.textContent.toLowerCase().includes(search);
    if (!row.hidden) count++;
  }
  document.querySelector('output').value = count + (count === 1 ? " task" : " tasks");
}
document.querySelector('nav').addEventListener('input',filterTasks);
filterTasks();
</script></html>"""


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("--suite", choices=("original", "replication", "independent", "gauntlet", "crucible", "rewrites", "restated", "fourth", "forge", "crux", "crux-full"), required=True)
    parser.add_argument("--initial", type=Path, help="First complete run, for crux-full only")
    parser.add_argument("--output", type=Path, required=True, help="New HTML file including all answers")
    args = parser.parse_args()
    data = [json.loads(s) for s in args.run.read_text(encoding='utf8').splitlines()]
    first = None
    if args.initial:
        first = [json.loads(s) for s in args.initial.read_text(encoding="utf8").splitlines()]
    html = render(data, args.suite, initial=first)
    with args.output.open("x", encoding="utf8") as output:
        output.write(html)
