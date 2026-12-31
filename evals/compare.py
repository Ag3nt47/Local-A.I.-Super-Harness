"""Run the frozen SwitchBlade suite on a local model and one or two proxies."""
import argparse
import itertools
import json
import math
import random
import re
import statistics
import time
from collections import Counter
from pathlib import Path
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


HTTP = build_opener(ProxyHandler({}), NoRedirect)
HERE = Path(__file__).resolve().parent
GROUPS = {"code": 40, "reasoning": 40, "general": 20}
OTHER_GROUPS = {"forge": {"code": 60, "planning": 40}}


def groups_of(folder):
    return OTHER_GROUPS.get(folder.name, GROUPS)


def read_suite(folder=HERE):
    if folder.name == "crux":
        import crux
        return crux.load(folder / "cruxeval.jsonl")
    cases = []
    for group, size in groups_of(folder).items():
        items = json.loads((folder / (group + ".json")).read_text(encoding="utf-8"))
        if len(items) != size:
            raise ValueError("Incomplete group " + group)
        for item in items:
            if item['kind'] == 'regex':
                re.compile(item['expect'], re.I)
            elif item['kind'] not in ('text', 'json'):
                raise ValueError("Unknown scoring method")
            cases.append(dict(item, group=group))
    if any(len({c[k].casefold() for c in cases}) != len(cases) for k in ('id', 'prompt')):
        raise ValueError("Duplicate ID or prompt")
    return cases


def normalize(s):
    return " ".join(s.strip().removesuffix(".").strip("`").split()).casefold()


def equal_json(a, b):
    if type(a) is dict and type(b) is dict:
        return a.keys() == b.keys() and all(equal_json(a[k], b[k]) for k in a)
    if type(a) is list and type(b) is list:
        return len(a) == len(b) and all(equal_json(x, y) for x, y in zip(a, b))
    # Python considers true equal to 1. JSON types matter here.
    return isinstance(a, bool) == isinstance(b, bool) and a == b


def score(case, text):
    expected = case['expect']
    text = text.strip()
    fence = re.fullmatch(r"```[\w+-]*\s*\n(.*?)\n?```", text, re.S)
    if fence:
        text = fence[1].strip()
    if case['kind'] == 'literal':
        import crux
        return crux.score(expected, text)
    if case['kind'] == 'json':
        try:
            return equal_json(json.loads(text), expected)
        except (ValueError, RecursionError):
            return False
    if case['kind'] == 'regex':
        return re.fullmatch(expected, normalize(text), re.I) is not None
    return normalize(text) == normalize(str(expected))


def schedule(cases, paths):
    # Interleave paths, but put other tasks between repetitions of a prompt.
    shuffled = list(cases)
    random.Random(47).shuffle(shuffled)
    orders = list(itertools.permutations(paths))
    for start in range(0, len(shuffled), 12):
        for offset in range(len(paths)):
            for i, case in enumerate(shuffled[start:start + 12], start):
                yield case, orders[i % len(orders)][offset]


def ask(base, model, prompt, limit=64):
    url = urlsplit(base)
    if url.scheme != "http" or url.hostname not in {"localhost", "127.0.0.1", "::1"} or url.username:
        raise ValueError("Expected a local HTTP endpoint")
    data = json.dumps(dict(model=model, temperature=0, max_tokens=limit, stream=False,
                           messages=[dict(role="user", content=prompt)])).encode()
    req = Request(base.rstrip("/") + "/chat/completions", data, {"Content-Type": "application/json"})
    start = time.perf_counter()
    with HTTP.open(req, timeout=120) as response:
        obj = json.load(response)
        elapsed = time.perf_counter() - start
        request_id = response.headers.get("x-lash-id")
        answered_by = response.headers.get("x-lash-answer")
    choice = obj['choices'][0]
    row = dict(seconds=round(elapsed, 6), request=request_id, answer=choice['message']['content'],
               finish=choice.get('finish_reason'), tokens=obj.get('usage', {}).get('completion_tokens'))
    if answered_by:
        row['answered_by'] = answered_by
    # The model's own words behind a computed answer show whether it accepted what it was shown.
    if isinstance(obj.get('lash'), dict) and 'work' in obj['lash']:
        row['work'] = obj['lash']['work']
    return row


def attach_metrics(rows, name, path):
    # Join by request ID. Never infer routes from latency or file position.
    by_id = {r['request']: r for r in rows if r['path'] == name}
    if None in by_id or len(by_id) != len(rows) // len({r['path'] for r in rows}):
        raise ValueError(f"Missing or repeated x-lash-id for {name}")
    for log in (path.with_name(path.name + '.1'), path):
        if not log.exists():
            continue
        for line in log.read_text(encoding='utf-8').splitlines():
            try:
                event = json.loads(line)
            except ValueError:
                continue
            if 'outcome' not in event and event.get('id') in by_id:
                row = by_id.pop(event['id'])
                for key in ('route', 'stage', 'added_chars', 'routing_us'):
                    row[key] = event[key]
    if by_id:
        raise ValueError(f"Missing {len(by_id)} requests in {path}")


def answerers(rows, cases):
    """Who gave the answers. Assisted ones stay apart from those of the exact tools."""
    by_id = {c['id']: c for c in cases}
    lines = ["| Path | Answered by | Answers | Right | Wrong | Total (s) | Output tokens |",
             "|---|---|---:|---:|---:|---:|---:|"]
    for name in dict.fromkeys(r['path'] for r in rows if 'answered_by' in r):
        ours = [r for r in rows if r['path'] == name]
        kinds = ['tool', 'checked', 'computed', 'unsolved', 'model']
        kinds += sorted({r.get('answered_by', 'unlabelled') for r in ours} - set(kinds))
        for kind in kinds:
            group = [r for r in ours if r.get('answered_by', 'unlabelled') == kind]
            right = sum(score(by_id[r['id']], r['answer']) for r in group)
            # A lane that says it has no answer is not right, but it misleads nobody.
            wrong = '-' if kind == 'unsolved' else len(group) - right
            lines.append(f"| {name} | {kind} | {len(group)} | {right} | {wrong} | "
                         f"{sum(r['seconds'] for r in group):.3f} | {sum(r.get('tokens') or 0 for r in group)} |")
    return '\n'.join(lines)


def report(rows, folder=HERE):
    if not rows or any(row.get("partial") for row in rows):
        raise ValueError("Incomplete run. Only a finished export can be scored.")
    paths = list(dict.fromkeys(r['path'] for r in rows))
    index = {(r['id'], r['path']): r for r in rows}
    cases = read_suite(folder)
    if ('SwitchBlade' not in paths or len(rows) != len(index)
            or len(rows) != len(paths) * len(cases)
            or {r['id'] for r in rows} != {c['id'] for c in cases}):
        raise ValueError("Incomplete or duplicate rows")
    for case in cases:
        for name in paths:
            row = index[case['id'], name]
            if row['passed'] != score(case, row['answer']):
                raise ValueError("Saved score disagrees with the benchmark for " + case['id'])
    groups = {'All': cases, **{g.title(): [c for c in cases if c['group'] == g] for g in groups_of(folder)}}
    if 'stage' in index[cases[0]['id'], 'SwitchBlade']:
        for direct, label in [(True, 'Handled locally'), (False, 'Sent to model')]:
            groups[label] = [c for c in cases if
                             (index[c['id'], 'SwitchBlade']['stage'] == 'direct') == direct]
    lines = ['| Subset | Path | Passed | Median (s) | P95 (s) | Total (s) |',
             '|---|---|---:|---:|---:|---:|']
    for group, subset in groups.items():
        if not subset:
            continue
        for name in paths:
            data = [index[case['id'], name] for case in subset]
            times = sorted(row['seconds'] for row in data)
            passes = sum(score(c, row['answer']) for c, row in zip(subset, data))
            lines.append(f"| {group} | {name} | {passes}/{len(subset)} | "
                         f"{statistics.median(times):.4f} | {times[math.ceil(.95 * len(times))-1]:.4f} "
                         f"| {sum(times):.3f} |")
    for name in paths:
        if name == "SwitchBlade":
            continue
        paired = Counter((score(c, index[c['id'], name]['answer']),
                          score(c, index[c['id'], 'SwitchBlade']['answer'])) for c in cases)
        lines.extend(["", f"Against {name}, SwitchBlade gained {paired[False, True]} answers "
                      f"and lost {paired[True, False]}."])
    if 'stage' in index[cases[0]['id'], 'SwitchBlade']:
        lines.extend(["", "| SwitchBlade route | Execution | Passed | Added characters | Median routing (µs) |",
                      "|---|---|---:|---:|---:|"])
        current = [index[c['id'], 'SwitchBlade'] for c in cases]
        for route, stage in sorted({(r['route'], r['stage']) for r in current}):
            group = [r for r in current if (r['route'], r['stage']) == (route, stage)]
            count = sum(r['passed'] for r in group)
            extra = sum(r['added_chars'] for r in group)
            med = statistics.median(r['routing_us'] for r in group)
            lines.append(f"| {route} | {'Local' if stage == 'direct' else 'Model'} "
                         f"| {count}/{len(group)} | {extra} | {med:g} |")
    import scorecard
    lines.extend(["", scorecard.report(rows, cases)])
    if any('answered_by' in r for r in rows):
        lines.extend(["", answerers(rows, cases)])
    return '\n'.join(lines)


def run(args, paths, cases, folder):
    """Keep diagnostic rows on interruption. Only export a full, checked run."""
    if args.output.exists():
        raise FileExistsError(args.output)
    partial = args.output.with_name(args.output.name + ".partial")
    rows = []
    with partial.open("x", encoding="utf-8") as checkpoint:
        for base in paths.values():
            ask(base, args.model, "Reply only OK.")
        for case, name in schedule(cases, paths):
            row = ask(paths[name], args.model, case['prompt'])
            row.update(path=name, id=case['id'], passed=score(case, row['answer']))
            rows.append(row)
            # Request IDs are needed in memory for the metrics join only.
            saved = {k: v for k, v in row.items() if k != "request"}
            checkpoint.write(json.dumps(dict(saved, partial=True), ensure_ascii=False) + '\n')
            checkpoint.flush()
            if len(rows) % 12 == 0:
                print(f"{len(rows)}/{len(cases)*len(paths)} requests complete", flush=True)
    if args.current_log:
        attach_metrics(rows, "SwitchBlade", args.current_log)
    if args.previous_log:
        attach_metrics(rows, "Previous", args.previous_log)
    summary = report(rows, folder)
    with args.output.open("x", encoding="utf-8") as out:
        for row in rows:
            row.pop("request", None)
            out.write(json.dumps(row, ensure_ascii=False) + '\n')
    partial.unlink()
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", choices=("original", "replication", "independent", "gauntlet", "crucible", "rewrites", "restated", "fourth", "forge", "crux"), default="original")
    parser.add_argument("--replay", type=Path, help="Score an existing JSONL run offline")
    parser.add_argument("--model", help="Model ID accepted by all endpoints")
    parser.add_argument("--direct", default="http://127.0.0.1:11434/v1")
    parser.add_argument("--previous", help="Optional prior release /v1 URL")
    parser.add_argument("--current", default="http://127.0.0.1:17982/v1")
    parser.add_argument("--skip-raw", action="store_true", help="Compare only the two harness versions")
    parser.add_argument("--previous-log", type=Path)
    parser.add_argument("--current-log", type=Path, help="Proxy metrics for route-level attribution")
    parser.add_argument("--output", type=Path, help="New JSONL file including synthetic answers")
    args = parser.parse_args()
    folder = HERE if args.suite == "original" else HERE / args.suite
    cases = read_suite(folder)
    if args.replay:
        rows = [json.loads(s) for s in args.replay.read_text(encoding="utf-8").splitlines()]
        print(report(rows, folder))
        return
    if not args.model or not args.output:
        parser.error("supply both --model and --output for a new run")
    if args.skip_raw and not args.previous:
        parser.error("--skip-raw needs --previous")
    paths = {} if args.skip_raw else {"Raw": args.direct}
    if args.previous:
        paths["Previous"] = args.previous
    paths["SwitchBlade"] = args.current
    if len(set(paths.values())) < len(paths):
        parser.error("Use distinct endpoints")
    if args.previous_log and not args.previous:
        parser.error("--previous-log needs --previous")
    print(run(args, paths, cases, folder))


if __name__ == '__main__':
    main()
