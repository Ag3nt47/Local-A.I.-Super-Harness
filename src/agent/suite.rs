//! What each test says, not just whether all of them pass. This lets a run
//! plan one step per behavior, keep every gain and notice what it broke.
use super::{
    atlas::{Atlas, Page, Symbol},
    graph::{State, Step},
    needs::code::{bare, Tongue},
    pattern, tools,
};
use regex::Regex;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

/// A failing test.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    /// Unique in the output: `tests.test_a.A.test_x`, `tests/test_a.py::test_x`.
    pub id: String,
    /// The function or title.
    pub name: String,
    /// What the runner printed about it.
    pub text: String,
    /// A file or class that did not load. Its tests are not known yet.
    pub whole: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    /// Whether the output came from a known runner that got to its end.
    pub known: bool,
    pub passed: Option<usize>,
    pub red: Vec<Case>,
}

impl Tally {
    pub fn case(&self, id: &str) -> Option<&Case> {
        self.red.iter().find(|c| c.id == id)
    }

    /// Tests that fail now and were not known to fail before. Tests of a file
    /// that did not load before are news, not damage.
    pub fn broken<'a>(&'a self, before: &Tally) -> Vec<&'a Case> {
        let known = |id: &str| {
            before.red.iter().any(|b| {
                b.id == id
                    || b.whole
                        && id
                            .strip_prefix(b.id.as_str())
                            .is_some_and(|rest| rest.starts_with(['.', ':']))
            })
        };
        self.red.iter().filter(|c| !known(&c.id)).collect()
    }

    /// More tests pass than before, and none that passed fails.
    pub fn gains(&self, before: &Tally) -> bool {
        self.known
            && before.known
            && self.broken(before).is_empty()
            && match (self.passed, before.passed) {
                (Some(now), Some(was)) => now > was,
                _ => self.red.len() < before.red.len(),
            }
    }
}

static UNITTEST: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:FAIL|ERROR): (\S+)(?: \(([\w.<>]+)\))?"));
static PYTEST: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:FAILED|ERROR) ([^\s:]+\.py(?:::[^\s\[]+)?)"));
static CARGO: LazyLock<Regex> = LazyLock::new(|| pattern(r"^test (\S+) \.\.\. FAILED"));
static GO: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*--- FAIL: (\S+)"));
static TAP: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(\s*)not ok \d+ - (.+)$"));
static SPOT: LazyLock<Regex> = LazyLock::new(|| pattern(r"location: '(.+?):\d+:\d+'"));
static SPEC: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*✖ (.+?) \([\d.]+m?s\)$"));
static JEST: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s+● (.+ › .+|\S.*)$"));

fn count(re: &str, text: &str) -> Option<usize> {
    let found: Vec<usize> = pattern(re)
        .captures_iter(text)
        .filter_map(|c| c[1].parse().ok())
        .collect();
    (!found.is_empty()).then(|| found.iter().sum())
}

/// The lines from `at` to the next that `ends`.
fn block(lines: &[&str], at: usize, ends: impl Fn(&str) -> bool) -> String {
    let rest = lines[at..].iter().enumerate();
    let rest = rest.take_while(|(i, l)| *i == 0 || !ends(l)).take(120);
    let text: Vec<&str> = rest.map(|(_, l)| *l).collect();
    text.join("\n").trim_end().to_owned()
}

pub fn read(output: &str) -> Tally {
    let lines: Vec<&str> = output.lines().collect();
    let mut out = Tally::default();
    let mut add = |id: String, name: &str, text: String, whole: bool| {
        // Subtests share the name of their test. The first tells enough.
        if !out.red.iter().any(|c| c.id == id) {
            out.red.push(Case {
                id,
                name: name.into(),
                text,
                whole,
            });
        }
    };
    if let Some(ran) = count(r"(?m)^Ran (\d+) tests? in ", output) {
        for (at, line) in lines.iter().enumerate() {
            let Some(c) = UNITTEST.captures(line) else {
                continue;
            };
            let place = c.get(2).map_or("", |m| m.as_str());
            let name = &c[1];
            let text = block(&lines, at, |l| {
                l.starts_with("======") || l.starts_with("Ran ")
            });
            if let Some(module) = place.strip_prefix("unittest.loader._FailedTest.") {
                add(module.into(), name, text, true);
            } else if place.starts_with("unittest.loader") {
                add(name.into(), name, text, true);
            } else if matches!(name, "setUpClass" | "setUpModule") {
                add(place.into(), name, text, true);
            } else if place.ends_with(&format!(".{name}")) || place.is_empty() {
                let id = if place.is_empty() { name } else { place };
                add(id.into(), name, text, false);
            } else {
                add(format!("{place}.{name}"), name, text, false);
            }
        }
        out.known = true;
        out.passed = Some(ran.saturating_sub(out.red.len()));
        return out;
    }
    if output.contains("test result: ") && output.contains("running ") {
        for line in &lines {
            let Some(c) = CARGO.captures(line) else {
                continue;
            };
            let head = format!("---- {} stdout ----", &c[1]);
            let at = lines.iter().position(|l| *l == head);
            let text = at.map_or(String::new(), |at| {
                block(&lines, at, |l| l.starts_with("---- ") || l == "failures:")
            });
            let name = c[1].rsplit("::").next().unwrap_or("");
            add(c[1].into(), name, text, false);
        }
        out.passed = count(r"(?m)^test result: .*?(\d+) passed", output);
        out.known = !out.red.is_empty() || output.contains("test result: ok");
        return out;
    }
    if pattern(r"(?m)^(?:=+ )?.*\b\d+ (?:passed|failed|errors?)\b.* in [\d.]+").is_match(output) {
        for line in &lines {
            let Some(c) = PYTEST.captures(line) else {
                continue;
            };
            let id = &c[1];
            let whole = !id.contains("::");
            let name = id.rsplit("::").next().unwrap_or("");
            let title = pattern(&format!(
                r"^_+ (?:ERROR collecting )?(?:\S+\.)?{}(?:\[.*\])? _+$",
                regex::escape(name)
            ));
            let at = lines.iter().position(|l| title.is_match(l));
            let text = at.map_or_else(
                || (*line).to_owned(),
                |at| {
                    block(&lines, at, |l| {
                        l.starts_with("____") || l.starts_with("====")
                    })
                },
            );
            add(id.into(), name, text, whole);
        }
        // Stopping at the first failure hides the rest.
        out.known = !output.contains("stopping after") && !out.red.is_empty();
        out.passed = Some(count(r"\b(\d+) passed\b", output).unwrap_or(0));
        return out;
    }
    if let Some(passed) = count(r"(?m)^(?:#|ℹ) pass (\d+)", output) {
        for (at, line) in lines.iter().enumerate() {
            if let Some(c) = TAP.captures(line) {
                let indent = c[1].len();
                let text = block(&lines, at, |l| {
                    l.trim() == "..." && l.len() - l.trim_start().len() <= indent + 2
                });
                // A group fails because of what is in it.
                if !text.contains("failureType: 'subtestsFailed'") {
                    // A file that does not load is reported under its path.
                    let whole = text.contains("exitCode: ");
                    let file = SPOT.captures(&text).filter(|_| !whole);
                    let id = file.map_or(c[2].to_owned(), |f| format!("{}::{}", &f[1], &c[2]));
                    add(id, &c[2], text, whole);
                }
            } else if let Some(c) = SPEC.captures(line) {
                let text = block(&lines, at, |l| {
                    SPEC.is_match(l) || l.trim_start().starts_with('✔') || l.starts_with('ℹ')
                });
                // The summary repeats each failure with its reason.
                let again = lines[at + 1..]
                    .iter()
                    .rposition(|l| SPEC.captures(l).is_some_and(|d| d[1] == c[1]));
                let text = again.map_or(text, |later| {
                    block(&lines, at + 1 + later, |l| SPEC.is_match(l))
                });
                let group = lines[..at]
                    .iter()
                    .any(|l| l.trim_start().starts_with("▶ ") && l.contains(&c[1]));
                if !group {
                    add(c[1].into(), &c[1], text, false);
                }
            }
        }
        out.passed = Some(passed);
        out.known = !out.red.is_empty() || output.contains("fail 0");
        return out;
    }
    if let Some(passed) = count(r"(?m)^Tests: .*?(\d+) total", output) {
        for (at, line) in lines.iter().enumerate() {
            if let Some(c) = JEST.captures(line) {
                let text = block(&lines, at, |l| JEST.is_match(l) || l.starts_with("Test"));
                let name = c[1].rsplit(" › ").next().unwrap_or("");
                add(
                    c[1].into(),
                    name,
                    text.clone(),
                    text.contains("suite failed to run"),
                );
            }
        }
        out.passed = Some(passed.saturating_sub(out.red.len()));
        out.known = !out.red.is_empty();
        return out;
    }
    if !output.contains("panic:") && !output.contains("[build failed]") {
        for (at, line) in lines.iter().enumerate() {
            if let Some(c) = GO.captures(line) {
                let text = block(&lines, at, |l| {
                    GO.is_match(l) || l == "FAIL" || l.starts_with("FAIL\t")
                });
                add(
                    c[1].into(),
                    c[1].rsplit('/').next().unwrap_or(""),
                    text,
                    false,
                );
            }
        }
        out.known = !out.red.is_empty();
    }
    if !out.known && !output.contains("\nFAIL\t") && !output.contains("panic:") {
        plain(&lines, &mut out);
    }
    out
}

/// A script of the project's own, which prints a line for each thing it tried:
/// `ok   cursor.js`, `FAIL cursor.js: 5 != 9`, `✗ keeps the order`.
fn plain(lines: &[&str], out: &mut Tally) {
    static BAD: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^\s*(?:\[?(?:FAIL(?:ED)?|not ok|NOT OK)\]?|✗|✘|❌)[:\s-]+(\S.*?)(?:(?::| -)\s+(.*))?$",
        )
    });
    static GOOD: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^\s*(?:\[?(?:ok|OK|PASS(?:ED)?)\]?|✓|✔|✅)[:\s-]+\S"));
    static FILE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[\w./-]+\.[a-z]{1,4}$"));
    let good = lines.iter().filter(|l| GOOD.is_match(l)).count();
    let mut red: Vec<Case> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(c) = BAD.captures(line) else {
            continue;
        };
        let name = &c[1];
        if red.iter().any(|r| r.id == name) {
            continue;
        }
        red.push(Case {
            id: name.into(),
            name: name.into(),
            text: block(lines, at, |l| BAD.is_match(l) || GOOD.is_match(l)),
            whole: FILE.is_match(name),
        });
    }
    // One such line alone may be any message.
    if !red.is_empty() && red.len() + good > 1 {
        *out = Tally {
            known: true,
            passed: Some(good),
            red,
        };
    }
}

/// The function or title in an id.
pub fn name_of(id: &str) -> &str {
    match id.rsplit_once("::") {
        Some((_, name)) => name,
        None if id.contains([' ', '/']) => id,
        None => id.rsplit('.').next().unwrap_or(id),
    }
}

/// The source of a test, and where it stands.
pub struct Source {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// From a line to the end of what it opens.
fn body(page: &Page, from: usize) -> String {
    let lines: Vec<&str> = page.text.lines().collect();
    let Some(first) = lines.get(from.saturating_sub(1)) else {
        return String::new();
    };
    let depth = |l: &str| l.len() - l.trim_start().len();
    let base = depth(first);
    let mut out = vec![*first];
    if first.trim_end().ends_with(';') && first.matches('{').count() <= first.matches('}').count() {
        return out.concat();
    }
    for line in &lines[from..] {
        if line.trim().is_empty() || depth(line) > base {
            out.push(line);
        } else {
            if line.trim_start().starts_with(['}', ')', ']']) {
                out.push(line);
            }
            break;
        }
    }
    out.join("\n").trim_end().to_owned()
}

/// A test with the functions of its file that it calls, those that they call
/// and so on. Often only such a helper touches the project at all.
fn helped(page: &Page, line: usize, test: String) -> String {
    const DEEP: usize = 3;
    const ROOM: usize = 2000;
    let code = |text: &str| match Tongue::of(&page.path) {
        Some(tongue) => bare(text, tongue, false),
        None => text.to_owned(),
    };
    let holds = |outer: &Symbol, line: usize| outer.from < line && line <= outer.to;
    let around = |line: usize, kind: &str| {
        let outer = |s: &&Symbol| s.kind == kind && holds(s, line);
        page.symbols.iter().rfind(outer).map(|s| s.from)
    };
    let class = around(line, "type");
    let helpers: Vec<&Symbol> = page
        .symbols
        .iter()
        .filter(|s| s.kind == "fn" && s.from != line && s.name != "setUp")
        .filter(|s| around(s.from, "fn").is_none())
        .collect();
    let mut out = test;
    let mut taken: Vec<&str> = Vec::new();
    let (mut from, mut left) = (0, ROOM);
    for _ in 0..DEEP {
        let text = code(&out[from..]);
        from = out.len();
        // By where the call stands, so that the order is that of reading.
        let mut calls: Vec<(usize, &Symbol)> = Vec::new();
        for helper in helpers.iter().filter(|h| !taken.contains(&h.name.as_str())) {
            let home = around(helper.from, "type");
            let name = regex::escape(&helper.name);
            let call = match home {
                Some(_) => format!(r"\b(?:self|cls|this)\.{name}[ \t]*\("),
                None => format!(r"(?:^|[^\w$.]){name}[ \t]*\("),
            };
            let twin = |h: &&&Symbol| h.name == helper.name && around(h.from, "type") == class;
            if home.is_some() && home != class && helpers.iter().any(|h| twin(&h)) {
                continue;
            }
            if let Some(call) = pattern(&call).find(&text) {
                calls.push((call.start(), helper));
            }
        }
        calls.sort_by_key(|(at, helper)| (*at, helper.from));
        for (_, helper) in calls {
            let text = body(page, helper.from);
            if taken.contains(&helper.name.as_str()) {
                continue;
            }
            taken.push(&helper.name);
            if text.len() <= left {
                left -= text.len();
                out += "\n\n";
                out += &text;
            }
        }
    }
    out
}

/// Where a test is written, with what it starts from and the helpers it calls.
pub fn source(atlas: &Atlas, case: &Case) -> Option<Source> {
    static PLACE: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?:location: '|at |\()([^\s'()]+):(\d+):\d+"));
    let tests = || atlas.pages.iter().filter(|p| tools::is_test(&p.path));
    // A runner that names the place is believed first.
    for c in PLACE.captures_iter(&case.text) {
        let line: usize = c[2].parse().unwrap_or(0);
        if let Some(page) = tests().find(|p| {
            c[1].strip_suffix(p.path.as_str())
                .is_some_and(|r| r.is_empty() || r.ends_with('/'))
        }) {
            if page
                .text
                .lines()
                .nth(line.saturating_sub(1))
                .is_some_and(|l| l.contains(&case.name))
            {
                return Some(Source {
                    path: page.path.clone(),
                    line,
                    text: helped(page, line, body(page, line)),
                });
            }
        }
    }
    let dotted = |p: &Page| {
        let stem = p.path.rsplit_once('.').map_or(p.path.as_str(), |(s, _)| s);
        stem.replace('/', ".")
    };
    let fits = |p: &&Page| {
        let file = case.id.split("::").next().unwrap_or("");
        file == p.path
            || file.ends_with(&format!("/{}", p.path))
            || file.contains('.') && p.path.ends_with(&format!("/{file}"))
            || case.id.starts_with(&dotted(p))
            || dotted(p).ends_with(&format!(".{}", case.id.split('.').next().unwrap_or("?")))
    };
    let quoted = |p: &Page| {
        let at = p.text.lines().position(|l| {
            ["'", "\"", "`"]
                .iter()
                .any(|q| l.contains(&format!("{q}{}{q}", case.name)))
        })?;
        Some((at + 1, body(p, at + 1)))
    };
    let whole: Vec<&Page> = tests().collect();
    let pages = whole
        .iter()
        .filter(|p| fits(p))
        .chain(whole.iter().filter(|p| !fits(p)));
    for page in pages {
        if case.whole {
            if fits(page) {
                let text: Vec<&str> = page.text.lines().take(60).collect();
                return Some(Source {
                    path: page.path.clone(),
                    line: 1,
                    text: text.join("\n"),
                });
            }
            continue;
        }
        let found = page
            .symbols
            .iter()
            .find(|s| s.name == case.name)
            .map(|s| (s.from, body(page, s.from)))
            .or_else(|| quoted(page));
        if let Some((line, text)) = found {
            // What every test of the class starts from belongs to it.
            let setup = page
                .symbols
                .iter()
                .rfind(|s| s.name == "setUp" && s.from < line)
                .map(|s| body(page, s.from) + "\n\n")
                .unwrap_or_default();
            return Some(Source {
                path: page.path.clone(),
                line,
                text: helped(page, line, setup + &text),
            });
        }
    }
    None
}

/// Modules that come with Python, as far as tests commonly import them.
const STANDARD: [&str; 40] = [
    "abc",
    "argparse",
    "asyncio",
    "bisect",
    "collections",
    "contextlib",
    "copy",
    "csv",
    "dataclasses",
    "datetime",
    "decimal",
    "enum",
    "fractions",
    "functools",
    "hashlib",
    "heapq",
    "importlib",
    "inspect",
    "io",
    "itertools",
    "json",
    "logging",
    "math",
    "operator",
    "os",
    "pathlib",
    "pytest",
    "random",
    "re",
    "shutil",
    "sqlite3",
    "statistics",
    "string",
    "subprocess",
    "sys",
    "tempfile",
    "textwrap",
    "time",
    "typing",
    "unittest",
];

/// The names of a project that a test is about.
#[derive(Debug, Default)]
pub struct Subject {
    pub names: Vec<String>,
    /// Of these, the ones that nothing defines yet.
    pub missing: Vec<String>,
    /// Files that define them, or that an import asks for.
    pub files: Vec<String>,
}

/// A name that a test file takes from the project.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Taken {
    pub(super) name: String,
    /// The file it comes from, whether that exists or not.
    pub(super) path: String,
    /// The module it is reached through: `store` in `store.load()`.
    pub(super) through: Option<String>,
    /// A name for all that the file gives away.
    pub(super) whole: bool,
}

static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"([A-Za-z_$][\w$]*)\s*(\()?"));

/// A path that is written from inside of a folder, as one from the top.
fn joined(folder: &str, path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "." | "" => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// The file that JavaScript loads for a path, or that it asks for in vain. A
/// folder stands for the main file of its package, or for its `index.js`.
fn loaded(atlas: &Atlas, base: &str, spot: &str) -> String {
    let path = joined(base, spot);
    let package = atlas.page(&joined(&path, "package.json"));
    let main = package
        .and_then(|p| serde_json::from_str::<serde_json::Value>(&p.text).ok())
        .and_then(|p| Some(joined(&path, p.get("main")?.as_str()?)))
        .filter(|main| !main.is_empty());
    let index = joined(&path, "index.js");
    let forms = |path: &str| {
        [
            path.to_owned(),
            format!("{path}.js"),
            format!("{path}.mjs"),
            format!("{path}.ts"),
        ]
    };
    let inside = main.iter().flat_map(|main| {
        let index = joined(main, "index.js");
        forms(main).into_iter().chain([index])
    });
    let mut options = forms(&path).into_iter().chain(inside);
    if let Some(there) = options.find(|p| atlas.page(p).is_some()) {
        return there;
    }
    let folder = path.is_empty() || spot.ends_with(['/', '.']);
    let named = match main {
        _ if atlas.page(&index).is_some() => return index,
        Some(main) => main,
        None if folder => return index,
        None => path,
    };
    if named.rsplit('/').next().is_some_and(|n| n.contains('.')) {
        named
    } else {
        format!("{named}.js")
    }
}

/// What a test takes from the project by name, in the order of the imports.
pub(super) fn taken(atlas: &Atlas, source: &Source) -> Vec<Taken> {
    static FROM: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?m)^\s*from\s+([\w.]+)\s+import\s+(?:\(([^)]*)\)|([\w, ]+))"));
    static MODULE: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?m)^\s*import\s+([\w.]+)(?:\s+as\s+(\w+))?\s*$"));
    static NEED: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r#"(?:\{([^}]*)\}|([\w$]+))\s*=\s*require\(['"](\.[^'"]+)['"]\)|import\s+(?:\{([^}]*)\}|([\w$]+))\s+from\s+['"](\.[^'"]+)['"]"#,
        )
    });
    let page = atlas.page(&source.path);
    let whole = page.map_or("", |p| p.text.as_str());
    let used: HashSet<&str> = NAME
        .captures_iter(&source.text)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    let mut taken: Vec<Taken> = Vec::new();
    let mut take = |name: &str, path: String, through: Option<&str>, whole: bool| {
        taken.push(Taken {
            name: name.into(),
            path,
            through: through.map(String::from),
            whole,
        });
    };
    for c in FROM.captures_iter(whole) {
        let path = c[1].trim_start_matches('.').replace('.', "/");
        let options = [format!("{path}.py"), format!("{path}/__init__.py")];
        let there = options.iter().find(|p| atlas.page(p).is_some());
        let folder = path.split('/').next().unwrap_or("");
        let ours = there.is_some()
            || atlas
                .pages
                .iter()
                .any(|p| p.path.starts_with(&format!("{folder}/")));
        // A module nobody has written may still be part of the project.
        if ours || !STANDARD.contains(&folder) {
            let list = c.get(2).or(c.get(3)).map_or("", |m| m.as_str());
            for name in list.split([',', '\n']) {
                let name = name.split_whitespace().next().unwrap_or("");
                take(name, there.unwrap_or(&options[0]).clone(), None, false);
            }
        }
    }
    for c in MODULE.captures_iter(whole) {
        let path = format!("{}.py", c[1].replace('.', "/"));
        let short = c.get(2).map_or(&c[1], |m| m.as_str());
        if atlas.page(&path).is_none() && STANDARD.contains(&c[1].split('.').next().unwrap_or("")) {
            continue;
        }
        let reached = pattern(&format!(r"\b{}\.([A-Za-z_]\w*)", regex::escape(short)));
        for name in reached.captures_iter(&source.text) {
            take(&name[1], path.clone(), Some(short), false);
        }
    }
    for c in NEED.captures_iter(whole) {
        let get = |i: usize| c.get(i).map(|m| m.as_str());
        let base = source.path.rsplit_once('/').map_or("", |(d, _)| d);
        let spot = get(3).or(get(6)).unwrap_or("");
        let path = loaded(atlas, base, spot);
        for name in get(1).or(get(4)).unwrap_or("").split(',') {
            let name = name.split([':', ' ']).find(|n| !n.is_empty());
            take(name.unwrap_or("").trim(), path.clone(), None, false);
        }
        if let Some(name) = get(2).or(get(5)) {
            // Whatever the file calls it, `import a from` gives it this name.
            take(name, path, None, true);
        }
    }
    taken.retain(|t| used.contains(t.name.as_str()));
    taken
}

pub fn subject(atlas: &Atlas, source: &Source) -> Subject {
    let defined = |name: &str| {
        atlas
            .pages
            .iter()
            .filter(|p| !tools::is_test(&p.path))
            .find(|p| p.symbols.iter().any(|s| s.name == name))
    };
    let mut out = Subject::default();
    let file = |out: &mut Subject, path: String| {
        if !out.files.contains(&path) {
            out.files.push(path);
        }
    };
    for Taken { name, path, .. } in taken(atlas, source) {
        if out.names.contains(&name) {
            continue;
        }
        let there = atlas.page(&path);
        let has = there.is_some_and(|p| {
            p.symbols.iter().any(|s| s.name == name)
                || pattern(&format!(r"\b{}\b", regex::escape(&name))).is_match(&p.text)
        });
        // A package passes on what its files define.
        let home = defined(&name).map_or(path, |p| p.path.clone());
        if !has {
            out.missing.push(name.clone());
        }
        file(&mut out, home);
        out.names.push(name);
    }
    // Methods and functions reached through what was taken.
    let calls = NAME.captures_iter(&source.text).filter(|c| {
        c.get(2).is_some()
            || c.get(1)
                .is_some_and(|m| source.text[..m.start()].ends_with('.'))
    });
    for c in calls {
        let name = &c[1];
        if out.names.iter().any(|n| n == name) || name.starts_with("assert") {
            continue;
        }
        if let Some(page) = defined(name) {
            let path = page.path.clone();
            out.names.push(name.into());
            file(&mut out, path);
        }
    }
    out
}

/// A request within `room`. An entry is shown whole or not at all, with the
/// paragraphs and the smaller list that belong to it.
///
/// The text hangs on nothing but the request and the room. It stands in the
/// part of a prompt that a server keeps from one step to the next.
pub fn request(goal: &str, room: usize) -> String {
    let goal = goal.trim_end();
    if goal.len() <= room {
        return goal.into();
    }
    let spans = entries(goal);
    let listed = spans.iter().any(|(_, entry)| *entry);
    // What stands in for the pieces from `next` on.
    let mark = |next: usize| match spans[next..].iter().filter(|(_, entry)| *entry).count() {
        0 if next == spans.len() => String::new(),
        0 => "\n[the rest is not shown]".to_owned(),
        1 => "\n[1 more entry not shown]".to_owned(),
        n => format!("\n[{n} more entries not shown]"),
    };
    let first = spans.iter().position(|(_, entry)| *entry).unwrap_or(0);
    let most = (first + 1..spans.len())
        .rev()
        .find(|n| spans[n - 1].0.end + mark(*n).len() <= room);
    if let Some(n) = most {
        return goal[..spans[n - 1].0.end].to_owned() + &mark(n);
    }
    // Not even the first entry fits below the introduction. A rule tells more
    // than the words around it.
    let one = spans
        .get(first)
        .map_or(goal, |(span, _)| &goal[span.clone()]);
    let more = if listed {
        mark(first + 1)
    } else {
        mark(spans.len().min(1))
    };
    if one.len() + more.len() <= room {
        return one.to_owned() + &more;
    }
    const CUT: &str = " …";
    let end = one.floor_char_boundary(room.saturating_sub(CUT.len() + more.len()));
    let text = one[..end].trim_end().to_owned() + CUT + &more;
    text[..text.floor_char_boundary(room)].to_owned()
}

/// Where the pieces of a request stand: the entries of a list whole, other
/// text by sentence. An entry is marked as such.
fn spans(goal: &str) -> Vec<(Range<usize>, bool)> {
    static ENTRY: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s{0,6}(?:\d{1,2}[.)]|[-*•])\s+"));
    let mut out: Vec<(Range<usize>, bool)> = Vec::new();
    let mut open = false;
    let mut start = 0;
    for full in goal.split_inclusive('\n') {
        let line = full.trim_end();
        let end = start + line.len();
        if line.is_empty() {
            open = false;
        } else if ENTRY.is_match(line) {
            out.push((start..end, true));
            open = true;
        } else if open {
            out.last_mut().expect("an entry is open").0.end = end;
        } else {
            let mut from = 0;
            for (at, _) in line.match_indices(['.', ';']) {
                if line[at + 1..].starts_with(' ') {
                    out.push((start + from..start + at + 1, false));
                    from = at + 1;
                }
            }
            out.push((start + from..end, false));
        }
        start += full.len();
    }
    // Blanks before a piece are no part of it.
    for (span, _) in &mut out {
        span.start = span.end - goal[span.clone()].trim_start().len();
    }
    out.retain(|(span, _)| !span.is_empty());
    out
}

/// The spans of a request in which what stands further in than an entry belongs
/// to it. So does a list of another kind right after an entry that ends with a
/// colon.
fn entries(goal: &str) -> Vec<(Range<usize>, bool)> {
    let indent = |at: usize| {
        let line = &goal[goal[..at].rfind('\n').map_or(0, |n| n + 1)..];
        line.len() - line.trim_start().len()
    };
    let bullet = |at: usize| goal[at..].starts_with(['-', '*', '•']);
    let mut out: Vec<(Range<usize>, bool)> = Vec::new();
    // Whether the last entry leads into a list below it.
    let mut leads = false;
    for (span, entry) in spans(goal) {
        let owner = out.last_mut().filter(|(_, entry)| *entry);
        let Some((whole, _)) = owner else {
            leads = goal[span.clone()].ends_with(':');
            out.push((span, entry));
            continue;
        };
        let (outer, inner) = (indent(whole.start), indent(span.start));
        // Numbers of two digits may stand one place to the left.
        let within = inner > outer + usize::from(entry);
        let below = entry && leads && inner >= outer && !bullet(whole.start) && bullet(span.start);
        if within || below {
            leads |= goal[span.clone()].ends_with(':');
            whole.end = span.end;
        } else {
            leads = goal[span.clone()].ends_with(':');
            out.push((span, entry));
        }
    }
    out
}

/// The pieces of a request, and which of them are entries of a list.
fn pieces(goal: &str) -> Vec<(&str, bool)> {
    let spans = spans(goal).into_iter();
    spans.map(|(span, entry)| (&goal[span], entry)).collect()
}

/// Whether a text holds a name that is not a part of a longer one.
fn holds(text: &str, key: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
    text.match_indices(key).any(|(at, _)| {
        edge(text[..at].chars().next_back()) && edge(text[at + key.len()..].chars().next())
    })
}

/// The names of the arguments that a test gives by name: `ttl=1`, `{ after: 2 }`.
fn options(source: &Source) -> BTreeSet<String> {
    static GIVEN: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"[(,]\s*([A-Za-z_]\w+)\s*=(?:[^=]|$)"));
    static KEY: LazyLock<Regex> = LazyLock::new(|| pattern(r"[{,]\s*([A-Za-z_$][\w$]+)\s*:"));
    let Some(tongue) = Tongue::of(&source.path) else {
        return BTreeSet::new();
    };
    let code = bare(&source.text, tongue, false);
    let name = match tongue {
        Tongue::Python => &GIVEN,
        Tongue::Script => &KEY,
    };
    name.captures_iter(&code).map(|c| c[1].to_owned()).collect()
}

/// A failing test with where it is written, what it is about and the part of
/// the request that speaks of it.
type Found<'a> = (&'a Case, Option<Source>, Subject, (String, usize));

/// How well each piece of a request fits a test.
/// A word that is all over the request says little about any part of it.
/// A name that most tests use, such as the one entry point of a project, says
/// little about any of them: those are `common`.
fn scores(
    pieces: &[(&str, bool)],
    case: &Case,
    source: Option<&Source>,
    subject: &Subject,
    common: &HashSet<String>,
) -> Vec<f64> {
    static QUOTED: LazyLock<Regex> =
        LazyLock::new(|| pattern(r#""([^"\\]{3,60})"|'([^'\\]{3,60})'"#));
    let mut scores = vec![0.0; pieces.len()];
    let mut count = |weight: f64, found: Vec<bool>| {
        let many = found.iter().filter(|f| **f).count();
        if many > 0 {
            let rare = (1.0 + pieces.len() as f64 / many as f64).ln();
            for (score, _) in scores.iter_mut().zip(found).filter(|(_, f)| *f) {
                *score += weight * rare;
            }
        }
    };
    let files = subject.files.iter().filter_map(|f| f.rsplit('/').next());
    let names = subject.names.iter().map(String::as_str);
    for key in names.chain(files.filter(|f| f.len() > 4)) {
        let weight = if common.contains(key) {
            0.5
        } else if subject.missing.iter().any(|m| m == key) {
            3.0
        } else {
            2.0
        };
        count(weight, pieces.iter().map(|(p, _)| holds(p, key)).collect());
    }
    // What the test is called, and its file, which it shares with other tests.
    let file = source.and_then(|s| s.path.rsplit('/').next());
    let file = file.and_then(|name| name.split('.').next()).unwrap_or("");
    let words: Vec<HashSet<String>> = pieces.iter().map(|(p, _)| super::craft::words(p)).collect();
    // Sums of fractions hang on their order, so the words are sorted.
    let sorted = |text: &str| BTreeSet::from_iter(super::craft::words(text));
    let title = sorted(&case.name);
    let shared = sorted(file);
    for (word, weight) in (title.iter().map(|w| (w, 2.0))).chain(
        shared
            .iter()
            .filter(|w| !title.contains(*w))
            .map(|w| (w, 1.0)),
    ) {
        if word.len() > 2 && !["test", "tests", "the", "and"].contains(&word.as_str()) {
            count(weight, words.iter().map(|w| w.contains(word)).collect());
        }
    }
    let mut seen = HashSet::new();
    let mut signs = BTreeSet::new();
    for c in source.iter().flat_map(|s| QUOTED.captures_iter(&s.text)) {
        let text = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        if seen.insert(text) {
            count(1.0, pieces.iter().map(|(p, _)| holds(p, text)).collect());
        }
        signs.extend(text.split_whitespace());
    }
    // A rule that quotes the syntax a test feeds in: `if C then A else B`.
    let quoted: Vec<HashSet<&str>> = pieces
        .iter()
        .map(|(p, _)| {
            let spans = p.split('`').skip(1).step_by(2);
            spans.flat_map(str::split_whitespace).collect()
        })
        .collect();
    for sign in signs {
        let plain = sign.chars().all(|c| c.is_alphanumeric());
        if sign.len() > 1 || !plain {
            count(0.5, quoted.iter().map(|q| q.contains(sign)).collect());
        }
    }
    // An argument that a rule names in code: `after`.
    let coded: Vec<HashSet<&str>> = pieces
        .iter()
        .map(|(p, _)| {
            let spans = p.split('`').skip(1).step_by(2);
            spans
                .flat_map(|s| s.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$'))
                .collect()
        })
        .collect();
    let options = source.map(options).unwrap_or_default();
    for option in options.iter().filter(|o| !subject.names.contains(o)) {
        let option = option.as_str();
        count(1.0, coded.iter().map(|c| c.contains(option)).collect());
    }
    scores
}

/// Tests compete for the pieces of a request: one that fits another test
/// better counts less, but never less than half, so that two tests of one rule
/// both keep it.
fn compete(all: &mut [Vec<f64>]) {
    let many = all.first().map_or(0, Vec::len);
    for piece in 0..many {
        let best = all.iter().map(|s| s[piece]).fold(0.0, f64::max);
        for score in all.iter_mut().map(|s| &mut s[piece]).filter(|s| **s > 0.0) {
            *score *= 0.5 + 0.5 * *score / best;
        }
    }
}

/// Whether a request holds a list that is worth following.
fn listed(pieces: &[(&str, bool)]) -> bool {
    pieces.iter().filter(|(_, entry)| *entry).count() > 2
}

/// The parts of a request that speak of a test, in its order, and the place of
/// the best one: at most three, and none that fits much worse than the best.
/// What introduces a list counts only when it names something the test uses.
fn choose(
    pieces: &[(&str, bool)],
    scores: &[f64],
    source: Option<&Source>,
    subject: &Subject,
) -> (String, usize) {
    let listed = listed(pieces);
    let least = if listed { 0.7 } else { 0.5 };
    let first = pieces.iter().position(|(_, entry)| *entry).unwrap_or(0);
    let options = source.map(options).unwrap_or_default();
    let used: Vec<&str> = (subject.names.iter().chain(&options).map(String::as_str))
        .chain(subject.files.iter().filter_map(|f| f.rsplit('/').next()))
        .collect();
    let mut order: Vec<usize> = (0..pieces.len())
        .filter(|i| scores[*i] > 0.0)
        .filter(|i| !listed || *i >= first || used.iter().any(|name| holds(pieces[*i].0, name)))
        .collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    let Some(&best) = order.first() else {
        return (String::new(), usize::MAX);
    };
    order.retain(|i| scores[*i] >= scores[best] * least);
    order.truncate(3);
    order.sort_unstable();
    let kept: Vec<&str> = order.iter().map(|i| pieces[*i].0).collect();
    (kept.join("\n"), if listed { best } else { usize::MAX })
}

/// One step for each failing behavior, the simplest first. None when the
/// failures are few or about one thing, where splitting gains nothing.
pub fn plan(goal: &str, tally: &Tally, atlas: &Atlas) -> Option<Vec<Step>> {
    const FEW: usize = 4;
    const MOST: usize = 40;
    if !tally.known || tally.red.len() < FEW || tally.red.len() > MOST {
        return None;
    }
    let read: Vec<(&Case, Option<Source>, Subject)> = tally
        .red
        .iter()
        .map(|c| {
            let source = source(atlas, c);
            let subject = source
                .as_ref()
                .map_or_else(Subject::default, |s| subject(atlas, s));
            (c, source, subject)
        })
        .collect();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for name in read
        .iter()
        .flat_map(|(_, _, s)| s.names.iter().chain(&s.files))
    {
        let name = name.rsplit('/').next().unwrap_or("");
        *seen.entry(name).or_default() += 1;
    }
    let common: HashSet<String> = seen
        .into_iter()
        .filter(|(_, n)| *n > 2 && n * 5 >= read.len() * 2)
        .map(|(name, _)| name.to_owned())
        .collect();
    let pieces = pieces(goal);
    let mut fits: Vec<Vec<f64>> = read
        .iter()
        .map(|(c, source, subject)| scores(&pieces, c, source.as_ref(), subject, &common))
        .collect();
    if listed(&pieces) {
        compete(&mut fits);
    }
    let mut found: Vec<Found> = read
        .into_iter()
        .zip(fits)
        .map(|((c, source, subject), fits)| {
            let rules = choose(&pieces, &fits, source.as_ref(), &subject);
            (c, source, subject, rules)
        })
        .collect();
    let kinds: HashSet<Vec<&String>> = found.iter().map(|f| f.2.names.iter().collect()).collect();
    if kinds.len() < 2 {
        return None;
    }
    // People write down the basic things before what rests on them, so a list
    // in the request gives the order. Without one, what needs the least comes
    // first, then what stands first in its file.
    found.sort_by_key(|(_, source, subject, (_, entry))| {
        let place = source.as_ref().map(|s| (s.path.clone(), s.line));
        (*entry, subject.missing.len(), place.is_none(), place)
    });
    let steps = found
        .into_iter()
        .enumerate()
        .map(|(i, (case, _, subject, (rules, _)))| {
            let mut text = format!("Make the test {} pass.", case.name);
            if !rules.is_empty() {
                text += &format!("\n{rules}");
            }
            Step {
                id: i + 1,
                goal: text,
                files: subject.files.into_iter().take(3).collect(),
                check: None,
                needs: Vec::new(),
                state: State::Todo,
                tries: 0,
                tests: vec![case.id.clone()],
            }
        });
    Some(steps.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: &str = "======================================================================
ERROR: test_err (tests.test_a.A.test_err)
----------------------------------------------------------------------
Traceback (most recent call last):
  File \"/w/tests/test_a.py\", line 7, in test_err
KeyError: 'x'

======================================================================
ERROR: tests.test_b (unittest.loader._FailedTest.tests.test_b)
----------------------------------------------------------------------
ImportError: Failed to import test module: tests.test_b
ModuleNotFoundError: No module named 'nothing_here'

======================================================================
FAIL: test_bad (tests.test_a.A.test_bad) (i=1)
----------------------------------------------------------------------
AssertionError: 1 != 3

======================================================================
FAIL: test_bad (tests.test_a.A.test_bad) (i=2)
----------------------------------------------------------------------
AssertionError: 2 != 3

----------------------------------------------------------------------
Ran 4 tests in 0.001s

FAILED (failures=2, errors=2)
";

    fn ids(t: &Tally) -> Vec<&str> {
        t.red.iter().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn unittest_output_is_read_by_test() {
        let t = read(UNIT);
        assert_eq!(
            ids(&t),
            [
                "tests.test_a.A.test_err",
                "tests.test_b",
                "tests.test_a.A.test_bad"
            ]
        );
        assert_eq!((t.known, t.passed), (true, Some(1)));
        assert!(t.red[1].whole && t.red[1].text.contains("nothing_here"));
        assert!(t.red[2].text.contains("1 != 3") && !t.red[2].text.contains("2 != 3"));
        // The older form keeps the name out of the brackets.
        let old = read("FAIL: test_x (test_it.Test)\nboom\nRan 1 test in 0.1s\n");
        assert_eq!(ids(&old), ["test_it.Test.test_x"]);
        let fine = read("Ran 3 tests in 0.1s\n\nOK\n");
        assert_eq!((fine.known, fine.passed), (true, Some(3)));
    }

    #[test]
    fn a_test_finds_the_rule_that_quotes_its_syntax() {
        let goal = "Grow it.\n1. `parse` raises for a missing token.\n2. `evaluate(node)` looks up names.\n3. `A < B` gives 1 or 0. `if C then A else B` picks a branch.\n4. `let NAME = EXPR` stores.\n";
        let case = Case {
            id: "tests.test_x.T.test_choice".into(),
            name: "test_choice".into(),
            text: String::new(),
            whole: false,
        };
        let source = Source {
            path: "tests/test_x.py".into(),
            line: 1,
            text: "def test_choice(self):\n    self.assertEqual(evaluate(parse('if 1 < 2 then 3 else 4')), 3)\n".into(),
        };
        let subject = Subject {
            names: vec!["evaluate".into(), "parse".into()],
            ..Subject::default()
        };
        let common = ["evaluate".to_owned(), "parse".to_owned()].into();
        let pieces = pieces(goal);
        let fits = scores(&pieces, &case, Some(&source), &subject, &common);
        let (rules, at) = choose(&pieces, &fits, Some(&source), &subject);
        assert!(rules.starts_with("3. `A < B`") && at == 3, "{rules} {at}");
    }

    #[test]
    fn a_script_of_the_projects_own_is_read_by_line() {
        let t = read("ok   buffer.js\nFAIL cursor.js: 5 !== 9\n\n0 !== 5\n\nok   keys.js\nFAIL labels.js: x is not a function\n");
        assert_eq!(ids(&t), ["cursor.js", "labels.js"]);
        assert_eq!((t.known, t.passed), (true, Some(2)));
        assert!(t.red[0].whole && t.red[0].text.contains("0 !== 5"));
        assert!(!t.red[0].text.contains("keys.js"));
        let t = read("✓ adds\n✗ keeps the order - got b, a\n");
        assert_eq!(ids(&t), ["keeps the order"]);
        assert!(!t.red[0].whole);
        // A lone message is not a test run.
        assert!(!read("FAILED: could not open the file\n").known);
        assert!(!read("ok  \tpkg/a\t0.1s\nFAIL\tpkg/b [build failed]\n").known);
    }

    #[test]
    fn other_runners_are_read_too() {
        let t = read("F.E [100%]\n==== FAILURES ====\n____ test_a ____\nE  assert 1 == 2\n____ T.test_b[x] ____\nE  boom\n==== short test summary info ====\nFAILED tests/test_m.py::test_a - assert 1 == 2\nFAILED tests/test_m.py::T::test_b[x] - boom\nERROR tests/test_n.py - ImportError\n2 failed, 5 passed, 1 error in 0.12s\n");
        assert_eq!(
            ids(&t),
            [
                "tests/test_m.py::test_a",
                "tests/test_m.py::T::test_b",
                "tests/test_n.py"
            ]
        );
        assert_eq!((t.known, t.passed, t.red[2].whole), (true, Some(5), true));
        assert!(t.red[0].text.contains("1 == 2") && t.red[1].text.contains("boom"));

        let t = read("running 3 tests\ntest a::ok ... ok\ntest a::bad ... FAILED\n\nfailures:\n\n---- a::bad stdout ----\nthread 'a::bad' panicked at src/lib.rs:3:5:\nno\n\nfailures:\n    a::bad\n\ntest result: FAILED. 2 passed; 1 failed; 0 ignored\n");
        assert_eq!((ids(&t), t.passed), (vec!["a::bad"], Some(2)));
        assert!(t.red[0].text.contains("panicked"));

        let t = read("TAP version 13\n# Subtest: adds\nok 1 - adds\n# Subtest: a - b\nnot ok 2 - a - b\n  ---\n  location: '/w/t.test.js:2:39'\n  error: 'no'\n  ...\n# Subtest: group\n    # Subtest: inner\n    not ok 1 - inner\n      ---\n      error: 'boom'\n      ...\n    1..1\nnot ok 3 - group\n  ---\n  failureType: 'subtestsFailed'\n  ...\n# tests 3\n# pass 1\n# fail 2\n");
        assert_eq!(
            (ids(&t), t.passed, t.known),
            (vec!["/w/t.test.js::a - b", "inner"], Some(1), true)
        );

        let t = read("--- FAIL: TestA (0.00s)\n    a_test.go:9: want 1\nFAIL\nFAIL\tx\t0.1s\n");
        assert_eq!((ids(&t), t.known), (vec!["TestA"], true));
        assert!(!read("panic: boom\n--- FAIL: TestA (0.00s)\n").known);
        assert!(!read("error: something else").known);
    }

    #[test]
    fn a_gain_breaks_nothing() {
        let case = |id: &str, whole| Case {
            id: id.into(),
            name: id.into(),
            text: String::new(),
            whole,
        };
        let tally = |passed, red: &[(&str, bool)]| Tally {
            known: true,
            passed: Some(passed),
            red: red.iter().map(|(i, w)| case(i, *w)).collect(),
        };
        let before = tally(5, &[("m.a", false), ("m.b", false), ("n", true)]);
        assert!(tally(6, &[("m.b", false), ("n", true)]).gains(&before));
        assert!(
            !tally(5, &[("m.b", false), ("n", true)]).gains(&before),
            "a test vanished"
        );
        assert!(
            !tally(6, &[("m.b", false), ("m.c", false)]).gains(&before),
            "m.c broke"
        );
        // A file that loads at last shows which of its tests fail.
        assert!(tally(7, &[("m.a", false), ("m.b", false), ("n.x", false)]).gains(&before));
        assert_eq!(tally(9, &[("nn", false)]).broken(&before).len(), 1);
        assert!(!Tally::default().gains(&before));
    }

    fn atlas(files: &[(&str, &str)]) -> Atlas {
        let s = crate::agent::space::tests::Scratch::new();
        files.iter().for_each(|(p, t)| s.file(p, t));
        let list: Vec<String> = files.iter().map(|(p, _)| (*p).to_owned()).collect();
        Atlas::scan(&s.project(), &list)
    }

    #[test]
    fn a_plan_follows_what_the_tests_need() {
        let atlas = atlas(&[
            ("shop/cart.py", "def total(lines):\n    return 0\n"),
            ("shop/__init__.py", ""),
            ("tests/test_shop.py", "import unittest\nfrom math import floor\n\nclass T(unittest.TestCase):\n    def test_receipt(self):\n        from shop.receipt import render, line\n        self.assertEqual(render([]), line(''))\n\n    def test_total(self):\n        from shop.cart import total\n        self.assertEqual(total([1]), 1)\n\n    def test_tax(self):\n        from shop.tax import tax\n        self.assertEqual(tax(100), 20)\n\n    def test_empty(self):\n        from shop.cart import total\n        self.assertEqual(total([]), 0)\n"),
        ]);
        let mut text = String::new();
        for name in ["empty", "receipt", "tax", "total"] {
            text +=
                &format!("======\nFAIL: test_{name} (tests.test_shop.T.test_{name})\n------\nno\n");
        }
        let tally = read(&(text + "Ran 4 tests in 0.1s\n"));
        let goal = "Finish the shop. total adds the lines. tax takes 20 percent. render joins what line gives.";
        let steps = plan(goal, &tally, &atlas).unwrap();
        let order: Vec<&str> = steps
            .iter()
            .map(|s| s.tests[0].rsplit('.').next().unwrap())
            .collect();
        assert_eq!(
            order,
            ["test_total", "test_empty", "test_tax", "test_receipt"]
        );
        assert_eq!(
            steps[0].goal,
            "Make the test test_total pass.\ntotal adds the lines."
        );
        assert_eq!(steps[2].files, ["shop/tax.py"]);
        assert!(steps[3].goal.ends_with("render joins what line gives."));
        // Few failures, or all about one thing, stay one step.
        let one = Tally {
            red: tally.red[..2].to_vec(),
            ..tally.clone()
        };
        assert!(plan(goal, &one, &atlas).is_none());
    }

    #[test]
    fn a_list_in_the_request_gives_order_and_rules() {
        let atlas = atlas(&[
            ("bank/core.py", "def pay(a, b):\n    return 0\n\ndef rate(x):\n    return 0\n"),
            ("tests/test_grouping.py", "import unittest\n\nclass T(unittest.TestCase):\n    def test_thousands(self):\n        from bank.core import pay\n        self.assertEqual(pay(1, 2), 3)\n"),
            ("tests/test_rate.py", "import unittest\n\nclass T(unittest.TestCase):\n    def test_rate(self):\n        from bank.core import pay, rate\n        rate(pay(1, 2))\n    def test_words(self):\n        from bank.core import pay\n        self.assertEqual(pay(0, 0), 'nothing due')\n    def test_late(self):\n        from bank.late import fee\n        fee()\n"),
        ]);
        let mut text = String::new();
        for id in [
            "test_grouping.T.test_thousands",
            "test_rate.T.test_rate",
            "test_rate.T.test_words",
            "test_rate.T.test_late",
        ] {
            let name = id.rsplit('.').next().unwrap();
            text += &format!("======\nFAIL: {name} (tests.{id})\n------\nno\n");
        }
        let goal = "Finish the bank. Keep `pay` pure.\n\n1. New `bank/late.py` with `fee`.\n2. `pay` groups by\n   thousands.\n3. `rate` calls `pay`.\n4. `pay` returns `nothing due` for 0.\n";
        let steps = plan(goal, &read(&(text + "Ran 4 tests in 0.1s\n")), &atlas).unwrap();
        let goals: Vec<&str> = steps
            .iter()
            .map(|s| s.goal.split_once('\n').unwrap().1)
            .collect();
        assert_eq!(goals[0], "1. New `bank/late.py` with `fee`.");
        assert!(goals[1].contains("2. `pay` groups by\n   thousands."));
        assert!(goals[2].contains("3. `rate` calls `pay`."));
        assert!(goals[3].contains("4. `pay` returns"));
    }

    #[test]
    fn a_node_test_is_found_by_its_title() {
        let atlas = atlas(&[
            ("src/store.js", "class Store {\n  get(k) {\n    return 1;\n  }\n}\nmodule.exports = { Store };\n"),
            ("test/store.test.js", "const { test } = require('node:test');\nconst { Store, open } = require('../src/store');\n\ntest('reads back', () => {\n  const s = new Store();\n  s.get('a');\n});\n\ntest('opens - twice', () => {\n  open();\n});\n"),
        ]);
        let case = |name: &str| Case {
            id: name.into(),
            name: name.into(),
            text: String::new(),
            whole: false,
        };
        let found = source(&atlas, &case("opens - twice")).unwrap();
        assert_eq!(found.text, "test('opens - twice', () => {\n  open();\n});");
        let about = subject(&atlas, &found);
        assert_eq!(
            (about.missing.as_slice(), about.files.as_slice()),
            (
                ["open".to_owned()].as_slice(),
                ["src/store.js".to_owned()].as_slice()
            )
        );
        let about = subject(&atlas, &source(&atlas, &case("reads back")).unwrap());
        assert_eq!(about.names, ["Store", "get"]);
        assert!(about.missing.is_empty());
    }

    /// The steps for these failing tests of `tests/test_mill.py`, next to two
    /// about something else: a plan needs a few that differ.
    fn steps(goal: &str, tests: &str, names: &[&str]) -> Vec<Step> {
        const OTHERS: &str = "\n    def test_broom(self):\n        self.assertEqual(sweep(1), 5)\n\n    def test_dust(self):\n        self.assertEqual(sweep(0), 6)\n";
        let atlas = atlas(&[
            ("mill/grain.py", "def grind(corn):\n    return corn\n"),
            ("mill/floor.py", "def sweep(room):\n    return room\n"),
            (
                "tests/test_mill.py",
                &format!("import unittest\nfrom mill.grain import grind\nfrom mill.floor import sweep\n\n{tests}{OTHERS}"),
            ),
        ]);
        let names = names.iter().chain(&["test_broom", "test_dust"]);
        let text: String = names
            .map(|n| format!("======\nFAIL: {n} (tests.test_mill.T.{n})\n------\nno\n"))
            .collect();
        let text = text + "Ran 9 tests in 0.1s\n";
        plan(goal, &read(&text), &atlas).expect("enough for a plan")
    }

    fn rules<'a>(steps: &'a [Step], name: &str) -> &'a str {
        let step = steps.iter().find(|s| s.tests[0].ends_with(name)).unwrap();
        step.goal.split_once('\n').map_or("", |(_, rules)| rules)
    }

    const CLASS: &str = "class T(unittest.TestCase):\n";

    #[test]
    fn two_tests_of_one_function_get_their_own_rules() {
        // Most words of the two rules are the same. Alone, each test would
        // take both.
        let goal = "Finish the mill.\n\n1. `grind` keeps coarse corn flour wet.\n2. `grind` weighs coarse corn flour in stones.\n3. The bell rings at noon.\n4. The door is painted green.\n";
        let tests = format!("{CLASS}    def test_coarse_corn_flour_wet(self):\n        self.assertEqual(grind(1), 2)\n\n    def test_coarse_corn_flour_stones(self):\n        self.assertEqual(grind(2), 3)\n");
        let names = [
            "test_coarse_corn_flour_wet",
            "test_coarse_corn_flour_stones",
        ];
        let all = steps(goal, &tests, &names);
        assert_eq!(
            rules(&all, names[0]),
            "1. `grind` keeps coarse corn flour wet."
        );
        assert_eq!(
            rules(&all, names[1]),
            "2. `grind` weighs coarse corn flour in stones."
        );
    }

    #[test]
    fn a_rule_may_serve_two_tests() {
        let goal = "Finish the mill.\n\n1. Rye is ground twice, slow and coarse.\n2. The bell rings at noon.\n3. The door is painted green.\n";
        let tests = format!("{CLASS}    def test_rye_slow(self):\n        self.assertEqual(grind(1), 2)\n\n    def test_rye_ground_twice_coarse(self):\n        self.assertEqual(grind(2), 3)\n\n    def test_bell(self):\n        self.assertEqual(grind(4), 1)\n");
        let names = ["test_rye_slow", "test_rye_ground_twice_coarse", "test_bell"];
        let all = steps(goal, &tests, &names);
        for name in &names[..2] {
            assert_eq!(
                rules(&all, name),
                "1. Rye is ground twice, slow and coarse.",
                "{name}"
            );
        }
    }

    #[test]
    fn a_score_is_never_cut_below_half() {
        let mut all = [vec![4.0, 0.0], vec![1.0, 2.0], vec![0.0, 2.0]];
        compete(&mut all);
        assert_eq!(all, [vec![4.0, 0.0], vec![0.625, 2.0], vec![0.0, 2.0]]);
    }

    #[test]
    fn only_rules_that_fit_nearly_as_well_come_along() {
        let text = "Intro.\n1. one\n2. two\n3. three\n4. four\n5. five\n";
        let pieces = pieces(text);
        let pick = |scores: &[f64]| choose(&pieces, scores, None, &Subject::default());
        // In the order of the request, the best one named by its place.
        assert_eq!(
            pick(&[0.0, 7.1, 6.9, 10.0, 0.0, 9.5]),
            ("1. one\n3. three\n5. five".to_owned(), 3)
        );
        assert_eq!(
            pick(&[0.0, 8.0, 8.1, 8.2, 8.3, 8.4]).0.lines().count(),
            3,
            "at most three"
        );
        // The introduction names nothing that the test uses.
        assert_eq!(
            pick(&[9.0, 0.0, 5.0, 0.0, 0.0, 0.0]),
            ("2. two".to_owned(), 2)
        );
        assert_eq!(pick(&[0.0; 6]), (String::new(), usize::MAX));
    }

    #[test]
    fn an_introduction_counts_when_it_names_what_the_test_uses() {
        let pieces = pieces("Keep `grind` pure.\n1. one\n2. two\n3. three\n");
        let subject = Subject {
            names: vec!["grind".into()],
            ..Subject::default()
        };
        let (text, _) = choose(&pieces, &[3.0, 3.0, 0.0, 0.0], None, &subject);
        assert_eq!(text, "Keep `grind` pure.\n1. one");
    }

    #[test]
    fn a_helper_that_does_the_import_belongs_to_the_test() {
        let goal = "Finish the mill.\n\n1. Flour is packed by tens.\n2. The bell rings at noon.\n3. The door is painted green.\n";
        let tests = format!("def packed(n):\n    return load()(n)\n\ndef load():\n    from mill.sacks import pack\n    return pack\n\ndef unused():\n    return grind(0)\n\n{CLASS}    def test_flour_by_tens(self):\n        self.assertEqual(packed(20), 2)\n\n    def test_bell(self):\n        self.assertEqual(grind(4), 1)\n\n    def test_door(self):\n        self.assertEqual(grind(5), 1)\n");
        let all = steps(
            goal,
            &tests,
            &["test_flour_by_tens", "test_bell", "test_door"],
        );
        let step = all.iter().find(|s| s.goal.contains("by_tens")).unwrap();
        assert_eq!(step.files, ["mill/sacks.py"]);
    }

    #[test]
    fn helpers_come_after_the_test_each_once_and_three_deep() {
        let case = |name: &str| Case {
            id: name.into(),
            name: name.into(),
            text: String::new(),
            whole: false,
        };
        let long = format!("def long():\n    return '{}'\n", "x".repeat(2100));
        let text = format!("def a():\n    return b() + b()\n\ndef b():\n    return c() + a()\n\ndef c():\n    return d()\n\ndef d():\n    return 1\n\n{long}\nclass T:\n    def ready(self):\n        return 1\n\n    def test_it(self):\n        # other()\n        long()\n        a()\n        self.ready()\n\ndef other():\n    return 2\n");
        let atlas = atlas(&[("tests/test_mill.py", &text)]);
        let got = source(&atlas, &case("test_it")).unwrap().text;
        assert!(got.trim_start().starts_with("def test_it"));
        for (part, times) in [
            ("def a()", 1),
            ("def b()", 1),
            ("def c()", 1),
            ("def ready(self)", 1),
            // Too deep, too long, and only spoken of.
            ("def d()", 0),
            ("def long()", 0),
            ("def other()", 0),
        ] {
            assert_eq!(got.matches(part).count(), times, "{part} in {got}");
        }
    }

    #[test]
    fn an_option_finds_its_rule() {
        let goal = "Finish the mill.\n\n1. `grind` stops when the sack is full.\n2. `grind` takes `after`, the hour to begin.\n3. The bell rings at noon.\n4. The door is painted green.\n";
        let tests = format!("{CLASS}    def test_later(self):\n        self.assertEqual(grind(1, after=3), 2)\n\n    def test_bell(self):\n        self.assertEqual(grind(4), 1)\n\n    def test_door(self):\n        self.assertEqual(grind(5), 1)\n");
        let all = steps(goal, &tests, &["test_later", "test_bell", "test_door"]);
        assert_eq!(
            rules(&all, "test_later"),
            "2. `grind` takes `after`, the hour to begin."
        );
    }

    #[test]
    fn options_are_read_from_calls_and_not_from_strings() {
        let given = |path: &str, text: &str| {
            let source = Source {
                path: path.into(),
                line: 1,
                text: text.into(),
            };
            options(&source).into_iter().collect::<Vec<_>>()
        };
        assert_eq!(
            given(
                "t.py",
                "x = set(1, ttl=2, on_miss = f)\ny == 'a, b=1'\nf(a == b)"
            ),
            ["on_miss", "ttl"]
        );
        assert_eq!(
            given("t.js", "add('a', { after: 1, 'x': 2 }); // { no: 1 }"),
            ["after"]
        );
        assert!(given("t.rb", "f(a, b: 1)").is_empty());
    }

    #[test]
    fn a_request_without_a_list_is_read_as_before() {
        let goal = "Finish the work. Corn is weighed in stones. The bell rings at noon. The door is painted green.";
        let tests = format!("{CLASS}    def test_stones(self):\n        self.assertEqual(grind(1), 2)\n\n    def test_bell(self):\n        self.assertEqual(grind(4), 1)\n\n    def test_door(self):\n        self.assertEqual(grind(5), 1)\n");
        let all = steps(goal, &tests, &["test_stones", "test_bell", "test_door"]);
        assert_eq!(rules(&all, "test_stones"), "Corn is weighed in stones.");
        assert_eq!(rules(&all, "test_bell"), "The bell rings at noon.");
        // Half of the best is enough there, and sentences do not compete.
        let pieces = pieces(goal);
        let (text, at) = choose(&pieces, &[0.0, 4.0, 2.0, 1.9], None, &Subject::default());
        assert_eq!(text, "Corn is weighed in stones.\nThe bell rings at noon.");
        assert_eq!(at, usize::MAX);
    }

    #[test]
    fn an_entry_is_shown_whole_or_not_at_all() {
        let long = format!("2. {}end.", "Flour is packed by tens. ".repeat(10));
        assert!(long.len() > 250);
        let goal = format!("Finish the mill. Keep it slow.\n\n1. Rye first.\n{long}\n3. Oats last,\n   and dry.\n\nThank you.\n");
        // All of it when it fits.
        assert_eq!(request(&goal, 4000), goal.trim_end());
        assert_eq!(request(&goal, goal.trim_end().len()), goal.trim_end());
        let two = request(&goal, goal.trim_end().len() - 1);
        assert!(two.contains(&long), "{two}");
        let one = request(&goal, 200);
        assert_eq!(
            one,
            "Finish the mill. Keep it slow.\n\n1. Rye first.\n[2 more entries not shown]"
        );
        // Whatever the room, an entry is there from end to end or not at all.
        for room in 60..goal.len() {
            let text = request(&goal, room);
            assert!(text.len() <= room, "{room}: {text}");
            assert!(
                !text.contains("2. ") || text.contains(&long),
                "{room}: {text}"
            );
            assert!(
                !text.contains("3. ") || text.contains("and dry."),
                "{room}: {text}"
            );
        }
        // One entry that is longer than the room stands alone, with a mark.
        let text = request(&format!("Hello there.\n{long}\n3. Next.\n"), 120);
        assert!(
            text.starts_with("2. Flour is packed") && text.len() <= 120,
            "{text}"
        );
        assert!(text.ends_with(" …\n[1 more entry not shown]"), "{text}");
        // Letters of several bytes are never cut in two.
        for room in 0..60 {
            assert!(request(&"ü€".repeat(40), room).len() <= room);
        }
    }

    #[test]
    fn an_entry_keeps_its_paragraphs_and_its_smaller_list() {
        let goal = "Do it.\n\n1. First rule.\n\n   It must never return None.\n\n2. Second rule:\n   - part a\n   - part b which is long\n3. Third.\n4. Fourth:\n- part c\n- part d\n\nThank you.\n";
        let wholes = [
            "1. First rule.\n\n   It must never return None.",
            "2. Second rule:\n   - part a\n   - part b which is long",
            "4. Fourth:\n- part c\n- part d",
        ];
        for room in 40..goal.len() {
            let text = request(goal, room);
            // Only a first entry that has no room at all is cut, and says so.
            let cut = text.starts_with("1. ") && text.contains(" …\n[3 more");
            assert!(!cut || room < wholes[0].len() + "\n[3 more entries not shown]".len());
            for (whole, head) in wholes.iter().zip(["1. ", "2. ", "4. "]) {
                assert!(
                    cut || !text.contains(head) || text.contains(whole),
                    "{room}: {text}"
                );
            }
        }
        // Rules are counted, not the parts of them.
        let text = request(goal, 90);
        assert!(
            text.ends_with("None.\n[3 more entries not shown]"),
            "{text}"
        );
        // Numbers that are set to the right are of one list.
        let text = request(
            " 9. Nine is here.\n10. Ten.\n 11. Eleven is the last of them.\n",
            45,
        );
        assert_eq!(text, " 9. Nine is here.\n[2 more entries not shown]");
    }
}
