"""Proves the projects in beta.json (next to this file).  Usage: verify_beta.py [project id ...]"""
import difflib, json, os, pathlib, subprocess, sys, tempfile, time

HERE = pathlib.Path(__file__).resolve().parent
ENV = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
ENV.pop("NODE_TEST_CONTEXT", None)

def write(root, files):
    for name, text in files.items():
        p = root / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

def run(cmd, cwd):
    try:
        r = subprocess.run(cmd, cwd=cwd, shell=isinstance(cmd, str), env=ENV, capture_output=True, text=True, timeout=30)
        return r.returncode, (r.stdout + r.stderr)[-1500:]
    except subprocess.TimeoutExpired:
        return -1, "timeout"

def held(m, lang, root, tmp):
    f = tmp / ("held.py" if lang == "python" else "held.cjs")
    f.write_text(m["held"])
    return run([sys.executable if lang == "python" else "node", str(f)], root)

def snapshot(root):
    return {str(p.relative_to(root)): p.read_text() for p in root.rglob("*") if p.is_file()}

def verify(p):
    bad, ms, lang = [], p["milestones"], p["language"]
    if not p["id"].startswith("b-"): bad.append("id prefix")
    if len(ms) != 10 or len({m["name"] for m in ms}) != 10 or len({m["test"] for m in ms}) != 10: bad.append("needs ten distinct milestones")
    guards = [m["name"] for m in ms if m.get("guard")]
    if len(guards) > 2: bad.append("too many guards")
    words = len(p["goal"].split())
    if not 60 <= words <= 250: bad.append(f"goal has {words} words")
    for name in p["solution"]:
        if name.startswith("test"): bad.append(f"solution edits {name}")
        if p["solution"][name] == p["files"].get(name): bad.append(f"solution does not change {name}")
    changed = sum(1 for n, t in p["solution"].items()
                  for l in difflib.unified_diff(p["files"].get(n, "").splitlines(), t.splitlines(), n=0, lineterm="")
                  if l.startswith("+") and not l.startswith("+++") and l[1:].strip())
    with tempfile.TemporaryDirectory() as t:
        tmp = pathlib.Path(t); root = tmp / "project"; root.mkdir()
        write(root, p["files"])                      # the empty change
        if run(p["check"], root)[0] == 0: bad.append("check passes at the start")
        for m in ms:
            for what, (code, out) in (("test", run(m["test"], root)), ("held", held(m, lang, root, tmp))):
                if (code == 0) != bool(m.get("guard")):
                    bad.append(f"start: {what} of '{m['name']}' exits {code}\n{out}")
        if snapshot(root) != p["files"]: bad.append("tests write into the project at the start")
        write(root, p["solution"])
        t0 = time.time(); code, out = run(p["check"], root); took = time.time() - t0
        if code: bad.append(f"solved: check fails\n{out}")
        if took > 5: bad.append(f"check takes {took:.1f}s")
        for m in ms:
            for what, (code, out) in (("test", run(m["test"], root)), ("held", held(m, lang, root, tmp))):
                if code: bad.append(f"solved: {what} of '{m['name']}' fails\n{out}")
        if snapshot(root) != {**p["files"], **p["solution"]}: bad.append("tests write into the project")
    print(f"{p['id']:<11} {lang:<10} words {words:>3}  files {len(p['files']):>2}  solution +{changed:<3} lines in {len(p['solution'])} files  "
          f"guards {len(guards)}  check {took:.1f}s  {'OK' if not bad else 'PROBLEMS'}")
    for b in bad: print("   -", b)
    return not bad

projects = json.loads((HERE / "beta.json").read_text())
picked = [p for p in projects if not sys.argv[1:] or p["id"] in sys.argv[1:]]
ok = [verify(p) for p in picked]
if not sys.argv[1:] and len(projects) != 5: print("expected five projects, got", len(projects)); ok.append(False)
sys.exit(0 if ok and all(ok) else 1)
