//! Small models cannot follow a program in their heads. The probe runs a
//! failing test again and writes down what the project's functions were given
//! and what they returned, so that the first wrong value can be seen. What it
//! sees is evidence and never a check.
//!
//! Python tells of every call. In JavaScript only what a module exports can be
//! watched, so a function used inside its own module alone is not seen, and
//! that it is missing here says nothing for it.
use super::{
    atlas::{Atlas, Page},
    cage::{self, Cage},
    pattern,
    place::Place,
    suite::{self, Case},
    tools,
};
use regex::Regex;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
    time::Duration,
};

const PYTHON: &str = include_str!("probe.py");
const SCRIPT: &str = include_str!("probe.js");

/// What was seen of a failing test at work.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// The calls, for a model to read.
    pub text: String,
    /// The functions of the project that ran.
    pub ran: Vec<Ran>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    pub place: Place,
    /// 0 for the first call that ended.
    pub ended: usize,
    pub raised: bool,
}

/// The calls of one failing test, or nothing where that cannot be told.
pub fn calls(cage: &Cage, tree: &Path, checks: &[String], case: &Case) -> Option<Seen> {
    // A test that never ends must not take the time of the checks.
    within(Duration::from_secs(6), cage, tree, checks, case)
}

fn within(
    limit: Duration,
    cage: &Cage,
    tree: &Path,
    checks: &[String],
    case: &Case,
) -> Option<Seen> {
    let cage = Cage {
        kind: cage.kind.clone(),
        allow: Vec::new(),
        limit: cage.limit.min(limit),
        hide: cage.hide.clone(),
        secrets: cage.secrets.clone(),
    };
    match script(tree, checks, case) {
        Some(argv) => {
            let ran = cage.run(&argv, tree).ok()?;
            // A test that passes when it is watched shows no fault.
            (!ran.ok() && !ran.timed_out).then(|| read(&ran.output))?
        }
        None => read(&cage.run(&python(checks, case)?, tree).ok()?.output),
    }
}

/// What a probe wrote: a mark, a line of facts and the calls. The program may
/// have written before it, and the one that runs it after it.
fn read(output: &str) -> Option<Seen> {
    let lines: Vec<&str> = output.lines().collect();
    let at = lines.iter().rposition(|l| *l == "PROBE")?;
    let facts: Value = serde_json::from_str(lines.get(at + 1)?).ok()?;
    let rows = lines[at + 2..]
        .iter()
        .take(facts["rows"].as_u64()? as usize);
    let text = rows.copied().collect::<Vec<_>>().join("\n");
    let ran = facts["ran"].as_array()?.iter().filter_map(|r| {
        Some(Ran {
            place: Place {
                path: r["path"].as_str()?.into(),
                name: r["name"].as_str()?.into(),
            },
            ended: r["ended"].as_u64()? as usize,
            raised: r["raised"].as_bool()?,
        })
    });
    let ran = ran.collect();
    (!text.is_empty()).then_some(Seen { text, ran })
}

/// The command that watches a Python test.
fn python(checks: &[String], case: &Case) -> Option<Vec<String>> {
    static PROGRAM: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?:^|\s)([^\s'\x22]*python[\d.]*(?:\.exe)?)(?:\s|$)"));
    if case.whole {
        return None;
    }
    let style = if case.id.contains(".py::") {
        "pytest"
    } else {
        "unittest"
    };
    // A check that goes to another folder first names its tests from there.
    let check = checks
        .iter()
        .find(|c| c.contains(style) && !c.contains("cd "))?;
    let program = PROGRAM
        .captures(check)
        .map_or("python3", |c| c.get(1).map_or("python3", |m| m.as_str()));
    Some(
        [program, "-c", PYTHON, &case.id, style]
            .map(String::from)
            .into(),
    )
}

/// The command that watches a JavaScript test: one of `node:test` by its
/// title, or a script that is a test as a whole.
fn script(tree: &Path, checks: &[String], case: &Case) -> Option<Vec<String>> {
    let program = checks.iter().find_map(|c| node(tree, c))?;
    let atlas = Atlas::scan(tree, &scripts(tree));
    let source = suite::source(&atlas, case)?;
    let page = atlas.page(&source.path)?;
    if module(tree, page) {
        return None;
    }
    let mut argv = vec![program];
    if !case.whole {
        let quoted = |l: &&str| {
            ['\'', '"', '`']
                .map(|q| format!("{q}{}{q}", case.name))
                .iter()
                .any(|t| l.contains(t))
        };
        // A script of another kind runs all it holds, and of two tests with
        // one title nobody knows which is meant.
        if !page.text.contains("node:test") || page.text.lines().filter(quoted).count() != 1 {
            return None;
        }
        let title = regex::escape(&case.name);
        argv.push(format!("--test-name-pattern=^{title}$"));
    }
    argv.extend(["-e", SCRIPT, "--", &source.path].map(String::from));
    Some(argv)
}

/// The program of a check that is a plain call of `node`, or of `npm test`
/// where that is one. Other options than those of the test runner may change
/// how files are loaded.
fn node(tree: &Path, check: &str) -> Option<String> {
    let plain = |line: &str| {
        if line.contains(['|', '&', ';', '<', '>', '$', '`', '\n']) {
            return None;
        }
        let words = cage::words(line)?;
        let name = words[0].rsplit(['/', '\\']).next()?;
        let mut options = words[1..].iter().take_while(|w| w.starts_with('-'));
        (matches!(name, "node" | "node.exe") && options.all(|w| w.starts_with("--test")))
            .then(|| words[0].clone())
    };
    let words: Vec<&str> = check.split_whitespace().collect();
    if !matches!(words[..], ["npm", "test" | "t"] | ["npm", "run", "test"]) {
        return plain(check);
    }
    let text = std::fs::read_to_string(tree.join("package.json")).ok()?;
    let package: Value = serde_json::from_str(&text).ok()?;
    plain(package["scripts"]["test"].as_str()?)
}

/// The JavaScript tests of a project, in order.
fn scripts(tree: &Path) -> Vec<String> {
    fn walk(tree: &Path, dir: PathBuf, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(tree.join(&dir))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = dir.join(&name);
            if kind.is_dir() && !name.starts_with('.') && name != "node_modules" {
                walk(tree, path, out);
            } else if kind.is_file() && (name.ends_with(".js") || name.ends_with(".cjs")) {
                let path = path.to_string_lossy().replace('\\', "/");
                out.extend(Some(path).filter(|p| tools::is_test(p)));
            }
        }
    }
    let mut out = Vec::new();
    walk(tree, PathBuf::new(), &mut out);
    out.sort();
    out
}

/// Whether a file is an ES module, whose functions cannot be wrapped.
fn module(tree: &Path, page: &Page) -> bool {
    static USES: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r#"(?m)^(?:import\s*[\w{*'"$]|export\s*(?:[{*]|default\b|const\b|let\b|var\b|class\b|function\b|async\b))"#,
        )
    });
    let nearest = || {
        let folders = Path::new(&page.path).ancestors().skip(1);
        let mut found =
            folders.filter_map(|d| std::fs::read_to_string(tree.join(d).join("package.json")).ok());
        found.next()
    };
    let typed = || {
        let package = nearest().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        package.is_some_and(|p| p["type"] == "module")
    };
    !page.path.ends_with(".cjs") && (USES.is_match(&page.text) || typed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{cage::Kind, space::tests::Scratch};
    use std::time::Duration;

    fn cage() -> Cage {
        Cage {
            kind: Kind::Off,
            allow: Vec::new(),
            limit: Duration::from_secs(30),
            hide: None,
            secrets: Default::default(),
        }
    }

    /// Whether this machine has the language at all.
    fn has(program: &str, s: &Scratch) -> bool {
        cage()
            .check(&format!("{program} --version"), &s.project())
            .is_ok_and(|r| r.ok())
    }

    /// A busy machine may need long to start a program, and that is not what
    /// is tested here.
    fn ask(s: &Scratch, check: &str, id: &str) -> Option<Seen> {
        ask_for(Duration::from_secs(25), s, check, id)
    }

    fn ask_for(limit: Duration, s: &Scratch, check: &str, id: &str) -> Option<Seen> {
        let file = !id.contains("::") && id.ends_with(".js");
        let case = Case {
            id: id.into(),
            name: suite::name_of(id).into(),
            text: String::new(),
            whole: file,
        };
        within(limit, &cage(), &s.project(), &[check.to_owned()], &case)
    }

    /// The functions that ran, in order, those that raised with a mark.
    fn ran(seen: &Seen) -> String {
        let mark = |r: &Ran| if r.raised { "!" } else { "" };
        let ended: Vec<usize> = seen.ran.iter().map(|r| r.ended).collect();
        assert_eq!(ended, (0..seen.ran.len()).collect::<Vec<_>>());
        let all: Vec<String> = seen
            .ran
            .iter()
            .map(|r| format!("{}:{}{}", r.place.path, r.place.name, mark(r)))
            .collect();
        all.join(" ")
    }

    const TEXT: &str = "def split(s):\n    return s.split(',')\n\n\ndef total(s):\n    return sum(int(x) for x in split(s))\n\n\nclass Box:\n    def __init__(self):\n        self.items = []\n\n    def put(self, x):\n        self.items.append(x)\n\n    def first(self):\n        return self.items[1]\n";

    fn python_project(s: &Scratch) {
        s.file("app/__init__.py", "");
        s.file("app/text.py", TEXT);
        s.file(
            "tests/test_text.py",
            "import unittest\nfrom app.text import Box, total\n\n\nclass T(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total('1'), 1)\n        self.assertEqual(total('1,2'), 4)\n\n    def test_box(self):\n        box = Box()\n        box.put(5)\n        self.assertEqual(box.first(), 5)\n",
        );
        s.file("tests/__init__.py", "");
    }

    const UNITTEST: &str = "python3 -m unittest -q";

    #[test]
    fn a_failing_test_shows_its_calls() {
        let s = Scratch::new();
        python_project(&s);
        // A machine without Python has nothing to probe.
        if !has("python3", &s) {
            return;
        }
        assert_eq!(
            ask(&s, UNITTEST, "tests.test_text.T.test_total")
                .unwrap()
                .text,
            "total('1') -> 1\ntotal('1,2') -> 3\n  split('1,2') -> ['1', '2']"
        );
        assert_eq!(
            ask(&s, UNITTEST, "tests.test_text.T.test_box").unwrap().text,
            "Box.__init__() -> None\nBox.put(5) -> None\nBox.first() raised IndexError: list index out of range"
        );
        assert!(ask(&s, UNITTEST, "tests.test_text.T.gone").is_none());
        assert!(ask(&s, "make test", "tests.test_text.T.test_box").is_none());
        assert!(!s.project().join("app/__pycache__").exists());
    }

    #[test]
    fn what_ended_first_is_listed_first() {
        let s = Scratch::new();
        python_project(&s);
        s.file(
            "app/deep.py",
            "class Late:\n    def close(self):\n        pass\n\n\ndef twice(f):\n    def inner(x):\n        return f(x)\n    return inner\n\n\n@twice\ndef fail(x):\n    try:\n        raise ValueError(x)\n    finally:\n        Late().close()\n\n\ndef calm(x):\n    try:\n        fail(x)\n    except ValueError:\n        return None\n",
        );
        s.file(
            "tests/test_deep.py",
            "import unittest\nfrom app.deep import calm\n\n\nclass T(unittest.TestCase):\n    def test_calm(self):\n        self.assertEqual(calm(1), 1)\n",
        );
        if !has("python3", &s) {
            return;
        }
        let told = |id: &str| ran(&ask(&s, UNITTEST, id).unwrap());
        assert_eq!(
            told("tests.test_text.T.test_total"),
            "app/text.py:split app/text.py:total"
        );
        assert_eq!(
            told("tests.test_text.T.test_box"),
            "app/text.py:Box.__init__ app/text.py:Box.put app/text.py:Box.first!"
        );
        // An inner function counts as the one that holds it, and a clean-up on
        // the way out does not hide an error.
        assert_eq!(
            told("tests.test_deep.T.test_calm"),
            "app/deep.py:Late.close app/deep.py:fail! app/deep.py:twice! app/deep.py:calm"
        );
    }

    fn script_project(s: &Scratch) {
        s.file(
            "src/read.js",
            "function clean(s) {\n  return s.trim();\n}\nconst parseLine = (line) => {\n  const [a, b] = line.split(' ');\n  if (!b) throw new RangeError('no\\ncount');\n  return { name: clean(a), count: +b };\n};\nmodule.exports = { read: parseLine };\n",
        );
        s.file(
            "src/stock.js",
            "const { read } = require('./read');\nclass Stock {\n  #n = 0;\n  static #made = 0;\n  constructor() {\n    this.items = {};\n  }\n  static make() {\n    this.#made++;\n    return new this();\n  }\n  get size() {\n    return this.#n;\n  }\n  load(text) {\n    for (const l of text.split('\\n')) {\n      const r = read(l);\n      this.items[r.name] = r.count;\n    }\n    return this;\n  }\n  async later(x) {\n    await null;\n    return read(x).count;\n  }\n}\nmodule.exports = { Stock };\n",
        );
        s.file(
            "test/stock.test.js",
            "const { test, describe, it } = require('node:test');\nconst assert = require('node:assert/strict');\nconst { Stock } = require('../src/stock');\ntest('adds (up)', () => {\n  const s = Stock.make();\n  assert.ok(s instanceof Stock);\n  assert.equal(s.size, 1);\n});\ntest('adds (up) more', () => {\n  new Stock().load('a 1');\n});\ndescribe('errors', () => {\n  it('breaks', () => {\n    const s = new Stock();\n    s.load('nail 3\\nbolt');\n  });\n});\ntest('waits', async () => {\n  assert.equal(await new Stock().later('a 2'), 3);\n});\n",
        );
        s.file(
            "test/plain.js",
            "const assert = require('assert');\nconst { read } = require('../src/read');\nassert.equal(read('a 1').count, 1);\nassert.equal(read(' b').name, 'b');\n",
        );
    }

    #[test]
    fn a_failing_node_test_shows_its_calls() {
        let s = Scratch::new();
        script_project(&s);
        if !has("node", &s) {
            return;
        }
        let seen = ask(&s, "node --test", "test/stock.test.js::breaks").unwrap();
        assert_eq!(
            seen.text,
            "new Stock() -> Stock { items: {} }\nStock.load('nail 3\\nbolt') raised RangeError: no count\n  read('nail 3') -> { name: 'nail', count: 3 }\n  read('bolt') raised RangeError: no count"
        );
        assert_eq!(
            ran(&seen),
            "src/stock.js:Stock.constructor src/read.js:parseLine! src/stock.js:Stock.load!"
        );
        let seen = ask(&s, "node --test", "test/stock.test.js::adds (up)").unwrap();
        assert_eq!(
            seen.text,
            "Stock.make() -> Stock { items: {} }\nStock.size() -> 0"
        );
        let seen = ask(&s, "node --test", "waits").unwrap();
        assert_eq!(
            ran(&seen),
            "src/stock.js:Stock.constructor src/read.js:parseLine src/stock.js:Stock.later"
        );
        assert!(seen.text.contains("Stock.later('a 2') -> Promise { 2 }"));
        let seen = ask(&s, "node test/run.js", "plain.js").unwrap();
        assert_eq!(
            seen.text,
            "read('a 1') -> { name: 'a', count: 1 }\nread(' b') -> { name: '', count: NaN }"
        );
        s.file("package.json", "{\"scripts\":{\"test\":\"node --test\"}}");
        assert!(ask(&s, "npm test", "test/stock.test.js::breaks").is_some());
        s.file(
            "package.json",
            "{\"scripts\":{\"test\":\"lint && node --test\"}}",
        );
        assert!(ask(&s, "npm test", "test/stock.test.js::breaks").is_none());
    }

    #[test]
    fn many_and_long_calls_are_cut() {
        let s = Scratch::new();
        s.file(
            "src/a.js",
            "exports.inner = (x) => x;\nexports.outer = (x) => {\n  for (let i = 0; i < 40; i++) exports.inner(i);\n  return 'y'.repeat(500);\n};\n",
        );
        s.file("test/a.js", "const a = require('../src/a');\na.outer('x'.repeat(500));\nthrow new Error('PROBE');\n");
        if !has("node", &s) {
            return;
        }
        let seen = ask(&s, "node test/run.js", "a.js").unwrap();
        assert_eq!(seen.text.lines().count(), 1, "the deepest level goes");
        assert_eq!(seen.text.matches(" …").count(), 2);
        assert!(seen.text.chars().count() < 250);
        assert_eq!(ran(&seen), "src/a.js:inner src/a.js:outer");
    }

    #[test]
    fn a_line_with_thousands_of_calls_keeps_its_outer_call() {
        let s = Scratch::new();
        python_project(&s);
        s.file("app/many.py", "def ready():\n    return 0\n\n\ndef inner(x):\n    return x + 1\n\n\ndef outer(n):\n    x = ready()\n    while x < n:\n        x = inner(x)\n    return x\n");
        s.file("tests/test_many.py", "import unittest\nfrom app.many import inner, outer\n\n\nclass T(unittest.TestCase):\n    def test_deep(self):\n        self.assertEqual(outer(5000), 1)\n\n    def test_flat(self):\n        for i in range(8000):\n            self.assertLess(inner(i), 8000)\n");
        s.file("src/h.js", "exports.ready = () => 0;\nexports.inner = (x) => x + 1;\nexports.outer = (n) => {\n  let x = exports.ready();\n  while (x < n) x = exports.inner(x);\n  return x;\n};\n");
        s.file(
            "test/deep.js",
            "const h = require('../src/h');\nrequire('assert').equal(h.outer(5000), 1);\n",
        );
        s.file("test/flat.js", "const h = require('../src/h');\nfor (let i = 0; i < 8000; i++) require('assert')(h.inner(i) < 8000);\n");
        for (program, check, deep, flat, file) in [
            (
                "python3",
                UNITTEST,
                "tests.test_many.T.test_deep",
                "tests.test_many.T.test_flat",
                "app/many.py",
            ),
            ("node", "node test/run.js", "deep.js", "flat.js", "src/h.js"),
        ] {
            if !has(program, &s) {
                continue;
            }
            // The calls below are cut, and the list still knows the first one.
            let seen = ask(&s, check, deep).unwrap();
            assert_eq!(seen.text, "outer(5000) -> 5000");
            assert_eq!(
                ran(&seen),
                format!("{file}:ready {file}:inner {file}:outer")
            );
            let seen = ask(&s, check, flat).unwrap();
            assert!(seen.text.ends_with("inner(7999) -> 8000"), "{}", seen.text);
            assert_eq!(ran(&seen), format!("{file}:inner"));
        }
    }

    #[test]
    fn an_endless_python_test_is_given_up_and_still_shows_its_calls() {
        let s = Scratch::new();
        s.file("heavy.py", "def step(n):\n    return n + 1\n\n\ndef spin(n):\n    while True:\n        n = step(n)\n");
        // Nothing gets past a single long computation but the end of the cage.
        s.file(
            "stuck.py",
            "import re\n\n\ndef grow():\n    return re.match('(a+)+$', 'a' * 60 + 'b')\n",
        );
        s.file("test_h.py", "import unittest\nfrom heavy import spin\nfrom stuck import grow\n\n\nclass T(unittest.TestCase):\n    def test_x(self):\n        self.assertEqual(spin(1), 1)\n\n    def test_y(self):\n        self.assertEqual(grow(), 1)\n");
        if !has("python3", &s) {
            return;
        }
        let start = std::time::Instant::now();
        let seen = ask(&s, UNITTEST, "test_h.T.test_x").unwrap();
        assert!(start.elapsed() < Duration::from_secs(25));
        assert_eq!(seen.text, "spin(1) did not return");
        assert_eq!(ran(&seen), "heavy.py:step heavy.py:spin");
        let start = std::time::Instant::now();
        let short = Duration::from_secs(6);
        assert!(ask_for(short, &s, UNITTEST, "test_h.T.test_y").is_none());
        assert!(start.elapsed() < Duration::from_secs(12));
    }

    #[test]
    fn a_coroutine_that_returned_did_not_raise() {
        let s = Scratch::new();
        s.file("flow.py", "import asyncio\n\n\nasync def fetch():\n    return 7\n\n\nasync def outer():\n    return await fetch()\n\n\nasync def slow():\n    return await fetch() + await asyncio.sleep(0, 1)\n\n\nasync def bad():\n    return await fail()\n\n\nasync def fail():\n    raise ValueError(3)\n\n\ndef drain():\n    return next(iter([]))\n\n\ndef calm():\n    try: return drain()\n    except StopIteration: return 5\n\n\nasync def all():\n    await outer()\n    await slow()\n    calm()\n    await bad()\n\n\ndef drive():\n    asyncio.run(all())\n");
        s.file("test_f.py", "import unittest\nfrom flow import drive\n\n\nclass T(unittest.TestCase):\n    def test_x(self):\n        self.assertEqual(drive(), 99)\n");
        if !has("python3", &s) {
            return;
        }
        let seen = ask(&s, UNITTEST, "test_f.T.test_x").unwrap();
        assert_eq!(
            ran(&seen),
            "flow.py:outer flow.py:fetch flow.py:slow flow.py:drain! flow.py:calm flow.py:fail! flow.py:bad! flow.py:all! flow.py:drive!"
        );
        assert!(!seen.text.contains("raised StopIteration: 7"));
    }

    #[test]
    fn what_a_module_hands_on_from_node_is_not_the_projects() {
        let s = Scratch::new();
        s.file(
            "src/part.js",
            "class Part {\n  size() { return 2; }\n}\nmodule.exports = { all: { Part } };\n",
        );
        s.file("src/a.js", "const { EventEmitter } = require('events');\nclass Bus extends EventEmitter {\n  say(x) { this.emit('x', x); return x; }\n}\nfunction one(x) { return x + 1; }\nexports.one = one.bind(null);\nexports.two = function (x) { return exports.one(x) * 2; };\nexports.Bus = Bus;\nexports.Part = require('./part').all.Part;\nexports.Emitter = EventEmitter;\nexports.Map = Map;\nexports.Array = Array;\n");
        s.file("test/two.js", "const a = require('../src/a');\nnew a.Emitter().on('x', () => {});\nnew a.Map([[1, 2]]).get(1);\nnew a.Bus().say(1);\nnew a.Part().size();\nrequire('assert').equal(a.two(1), 5);\n");
        if !has("node", &s) {
            return;
        }
        let seen = ask(&s, "node test/run.js", "two.js").unwrap();
        let names: Vec<&str> = seen
            .text
            .lines()
            .filter_map(|l| l.split('(').next())
            .collect();
        assert_eq!(
            names,
            [
                "new Bus",
                "Bus.say",
                "new Part",
                "Part.size",
                "two",
                "  one"
            ]
        );
        assert_eq!(
            ran(&seen),
            "src/a.js:Bus.constructor src/a.js:Bus.say src/part.js:Part.constructor src/part.js:Part.size src/a.js:one src/a.js:two"
        );
    }

    #[test]
    fn a_module_the_probe_cannot_wrap_is_left_alone() {
        let s = Scratch::new();
        script_project(&s);
        s.file("src/part.mjs", "export const one = () => 1;\n");
        s.file("src/wait.js", "exports.wait = () => { for (;;); };\n");
        s.file("test/part.js", "import { one } from '../src/part.mjs';\nimport s from '../src/stock.js';\nnew s.Stock();\nif (one() !== 2) throw new Error('no');\n");
        s.file("test/wait.js", "require('../src/wait').wait();\n");
        s.file("test/none.js", "throw new Error('no call');\n");
        s.file("test/leak.js", "require('../src/read').read('a 1');\nif (typeof path !== 'undefined' || process.argv.length !== 2 || require.main !== module) throw new Error('seen');\n");
        s.file("esm/package.json", "{\"type\":\"module\"}");
        s.file(
            "esm/test/typed.js",
            "const { Stock } = require('../../src/stock');\nnew Stock().load('x');\n",
        );
        if !has("node", &s) {
            return;
        }
        let files = || {
            let mut all = Vec::new();
            for dir in ["", "src", "test", "esm", "esm/test"] {
                for entry in std::fs::read_dir(s.project().join(dir)).unwrap() {
                    all.push(entry.unwrap().path());
                }
            }
            all.sort();
            all
        };
        let before = files();
        for id in ["part.js", "none.js", "typed.js", "leak.js", "gone.js"] {
            assert!(ask(&s, "node test/run.js", id).is_none(), "{id}");
        }
        let passing = "test/stock.test.js::adds (up) more";
        assert!(ask(&s, "node --test", passing).is_none());
        let start = std::time::Instant::now();
        let short = Duration::from_secs(6);
        assert!(ask_for(short, &s, "node test/run.js", "wait.js").is_none());
        assert!(start.elapsed() < Duration::from_secs(20));
        for check in [
            "cd test && node plain.js",
            "node -r ts-node/register test/plain.js",
            "jest",
            "node test/a.js | tee log",
        ] {
            assert!(ask(&s, check, "plain.js").is_none(), "{check}");
        }
        assert_eq!(files(), before);
    }

    #[test]
    fn of_two_tests_with_one_title_none_is_shown() {
        let s = Scratch::new();
        script_project(&s);
        s.file("test/two.test.js", "const { test } = require('node:test');\nconst { read } = require('../src/read');\ntest('x', () => read('a'));\ntest('x', () => read('b 1'));\n");
        assert!(ask(&s, "node --test", "test/two.test.js::x").is_none());
    }

    #[test]
    fn the_probe_changes_no_verdict() {
        let s = Scratch::new();
        python_project(&s);
        script_project(&s);
        for (program, check, id) in [
            ("python3", UNITTEST, "tests.test_text.T.test_total"),
            (
                "node",
                "node --test test/stock.test.js",
                "test/stock.test.js::breaks",
            ),
        ] {
            if !has(program, &s) {
                continue;
            }
            let look = || {
                let ran = cage().check(check, &s.project()).unwrap();
                let tally = suite::read(&ran.output);
                let red: Vec<String> = tally.red.iter().map(|c| c.id.clone()).collect();
                (ran.code, tally.passed, red)
            };
            let before = look();
            assert!(!before.2.is_empty());
            assert!(ask(&s, check, id).is_some());
            assert_eq!(look(), before);
        }
    }
}
