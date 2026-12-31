//! Names for functions: where a failure points, and what a change touched.
use super::{
    atlas::{self, Atlas, Page, Symbol},
    needs, pattern, probe, tools,
};
use regex::Regex;
use std::sync::LazyLock;

/// A function or method, named as the map names it: `tokenize`, `Parser.atom`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub path: String,
    pub name: String,
}

/// Where the harness points the next reply. No `ask`: the model chooses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aim {
    /// The likeliest first, at most three.
    pub ask: Vec<Place>,
    /// Changed in earlier visits without any progress.
    pub tried: Vec<Place>,
}

/// What is known of a failure.
pub struct Clues<'a> {
    pub rule: &'a str,
    pub cause: &'a str,
    pub log: &'a str,
    pub gaps: &'a [needs::Gap],
    pub ran: &'a [probe::Ran],
}

/// A function of an open file, with what the order needs to know of it.
struct Known<'a> {
    place: Place,
    page: &'a Page,
    /// Its lines. A property has a part that reads and one that writes.
    parts: Vec<(usize, usize)>,
}

impl Known<'_> {
    /// The name without its class.
    fn last(&self) -> &str {
        last(&self.place.name)
    }

    /// Whether this is a constructor that does no more than keep what it got.
    fn stores(&self) -> bool {
        static KEEPS: LazyLock<Regex> = LazyLock::new(|| {
            pattern(
                r#"^(?:(?:self|this)\.[\w$#]+(?:\s*:[^=]+)?\s*=\s*[\w$.\s'"\[\]{},:-]*(?:\(\))?;?(?:\s*(?:#|//).*)?|super(?:\(\)\.__init__)?\([^()]*\);?|pass|\}|(?:#|//).*|""".*"""|)$"#,
            )
        });
        if !CONSTRUCTORS.contains(&self.last()) {
            return false;
        }
        self.parts.iter().all(|(from, to)| {
            let lines = self.page.text.lines().skip(from - 1);
            let mut lines = lines.take(to + 1 - from).map(str::trim);
            let opened = lines.any(|l| l.ends_with([':', '{']));
            opened && lines.all(|l| KEEPS.is_match(l))
        })
    }
}

const CONSTRUCTORS: [&str; 2] = ["__init__", "constructor"];

fn last(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The functions of the open files, the likeliest cause of a failure first.
/// This orders tries and leaves none out: a function that looks innocent only
/// comes late. In order: what the error or a gap names, what an exception went
/// through from the inside out, what ran by the end of its last call, what the
/// rule names, and the rest.
pub fn rank(atlas: &Atlas, open: &[String], clues: &Clues<'_>) -> Vec<Place> {
    let mut known: Vec<Known> = Vec::new();
    for page in open.iter().filter_map(|path| atlas.page(path)) {
        if tools::is_test(&page.path) || known.iter().any(|k| k.place.path == page.path) {
            continue;
        }
        for (name, symbol) in functions(&read(&page.path, &page.text)) {
            let path = page.path.clone();
            let place = Place { path, name };
            let part = (symbol.from, symbol.to);
            match known.iter_mut().find(|k| k.place == place) {
                Some(same) => same.parts.push(part),
                None => known.push(Known {
                    place,
                    page,
                    parts: vec![part],
                }),
            }
        }
    }
    let ruled = ruled(&known, clues.rule);
    let mut out: Vec<usize> = Vec::new();
    // Within a group, those that the rule names too come first.
    let mut add = |group: Vec<usize>| {
        let (first, second): (Vec<usize>, Vec<usize>) =
            group.into_iter().partition(|at| ruled.contains(at));
        for at in first.into_iter().chain(second) {
            if !out.contains(&at) {
                out.push(at);
            }
        }
    };
    add(blamed(&known, clues));
    add(raised(&known, clues.log));
    let mut ran: Vec<&probe::Ran> = clues.ran.iter().collect();
    ran.sort_by_key(|r| r.ended);
    let ran = ran.into_iter().flat_map(|r| exact(&known, &r.place));
    let (stores, works): (Vec<usize>, Vec<usize>) = ran.partition(|at| known[*at].stores());
    add([works, stores].concat());
    add(ruled.clone());
    add((0..known.len()).collect());
    out.into_iter().map(|at| known[at].place.clone()).collect()
}

/// The function at a place. An old Python does not tell the class of a method.
fn exact(known: &[Known], place: &Place) -> Vec<usize> {
    let of = |fits: &dyn Fn(&Known) -> bool| -> Vec<usize> {
        let all = known.iter().enumerate();
        all.filter(|(_, k)| k.place.path == place.path && fits(k))
            .map(|(at, _)| at)
            .collect()
    };
    let same = of(&|k| k.place.name == place.name);
    if same.is_empty() && !place.name.contains('.') {
        return of(&|k| k.last() == place.name);
    }
    same
}

/// The functions a name in a text stands for: `atom`, `Parser.atom`,
/// `parser.atom` for a function of `parser.py`, or a class for its
/// constructor. Where nothing tells several apart, all of them.
fn named(known: &[Known], name: &str, text: &str) -> Vec<usize> {
    let of = |fits: &dyn Fn(&Known) -> bool| -> Vec<usize> {
        let all = known.iter().enumerate();
        all.filter(|(_, k)| fits(k)).map(|(at, _)| at).collect()
    };
    let mut found = of(&|k| k.last() == last(name));
    if found.is_empty() {
        let made = CONSTRUCTORS.map(|c| format!("{}.{c}", last(name)));
        found = of(&|k| made.contains(&k.place.name));
    }
    let narrower: [&dyn Fn(&Known) -> bool; 3] = [
        &|k| name == k.place.name || name.ends_with(&format!(".{}", k.place.name)),
        &|k| {
            let file = k.place.path.rsplit('/').next().unwrap_or("");
            let stem = file.split('.').next().unwrap_or("");
            name.rsplit('.').nth(1) == Some(stem)
        },
        &|k| text.contains(&k.place.path),
    ];
    for fits in narrower {
        let some: Vec<usize> = found
            .iter()
            .copied()
            .filter(|at| fits(&known[*at]))
            .collect();
        if !some.is_empty() && some.len() < found.len() {
            return some;
        }
    }
    found
}

/// What a gap or the error itself names.
fn blamed(known: &[Known], clues: &Clues<'_>) -> Vec<usize> {
    static CALLED: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"([\w$.]+)(?:\.<locals>[\w$.<>]*)?(?:\(\) (?:got (?:an unexpected|multiple values|some positional)|takes |missing \d)| is not a (?:function|constructor)\b)",
        )
    });
    let mut out = Vec::new();
    for gap in clues.gaps {
        let there = gap.place.as_ref().map_or(Vec::new(), |p| exact(known, p));
        out.extend(match there.is_empty() {
            true => named(known, &gap.name, &gap.line),
            false => there,
        });
    }
    for text in [clues.cause, clues.log] {
        for c in CALLED.captures_iter(text) {
            out.extend(named(known, &c[1], ""));
        }
    }
    out
}

/// The functions an exception went through, the innermost first.
fn raised(known: &[Known], log: &str) -> Vec<usize> {
    static PYTHON: LazyLock<Regex> =
        LazyLock::new(|| pattern(r#"(?m)^\s*File "([^"]+)", line (\d+)|^([^\s:]+\.py):(\d+): "#));
    static SCRIPT: LazyLock<Regex> =
        LazyLock::new(|| pattern(r#"([^\s'"()]+\.[cm]?[jt]sx?):(\d+):\d+"#));
    static AGAIN: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"Traceback \(most recent call last\):|(?:During handling of the|The) above exception",
        )
    });
    let spots = |frames: &Regex, text: &str| -> Vec<usize> {
        let at = |c: regex::Captures| {
            let file = c.get(1).or(c.get(3))?.as_str();
            let line: usize = c.get(2).or(c.get(4))?.as_str().parse().ok()?;
            let ends = |k: &&(usize, &Known)| {
                let rest = file.strip_suffix(k.1.place.path.as_str());
                rest.is_some_and(|r| r.is_empty() || r.ends_with('/'))
            };
            // `a.py` is also the end of `lib/a.py`. The longest path is meant.
            let all: Vec<(usize, &Known)> = known.iter().enumerate().collect();
            let path = all.iter().filter(ends).map(|(_, k)| &k.place.path);
            let path = path.max_by_key(|p| p.len())?;
            let inside = |k: &Known| {
                let mut parts = k.parts.iter();
                k.place.path == *path && parts.any(|(from, to)| (*from..=*to).contains(&line))
            };
            all.iter().find(|(_, k)| inside(k)).map(|(at, _)| *at)
        };
        frames.captures_iter(text).filter_map(at).collect()
    };
    // Of errors that follow from each other, the last that went through here.
    let parts: Vec<&str> = AGAIN.split(log).collect();
    let mut out = parts
        .iter()
        .rev()
        .map(|part| spots(&PYTHON, part))
        .find(|found| !found.is_empty())
        .unwrap_or_default();
    out.reverse();
    out.extend(spots(&SCRIPT, log));
    out
}

/// What the rule names, the longest names first. Where a rule marks its code,
/// only that counts: `first` is a name, "the first item" is not.
fn ruled(known: &[Known], rule: &str) -> Vec<usize> {
    static SPAN: LazyLock<Regex> = LazyLock::new(|| pattern(r"`([^`\n]+)`"));
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*"));
    let mut spans: Vec<&str> = SPAN
        .captures_iter(rule)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    if spans.is_empty() {
        spans.push(rule);
    }
    let words = spans.iter().flat_map(|s| WORD.find_iter(s));
    let mut out: Vec<usize> = words
        .filter(|w| w.len() > 2)
        .flat_map(|w| named(known, w.as_str(), rule))
        .collect();
    out.sort_by_key(|at| (std::cmp::Reverse(known[*at].last().len()), *at));
    out.dedup();
    out
}

/// The functions of `new` that `old` does not have in the same words. A
/// function that is gone is not among them.
pub fn changed(path: &str, old: &str, new: &str) -> Vec<Place> {
    let was = bodies(path, old);
    let mut out: Vec<Place> = Vec::new();
    for body in bodies(path, new) {
        if !was.contains(&body) && !out.iter().any(|p| p.name == body.0) {
            let path = path.to_owned();
            out.push(Place { path, name: body.0 });
        }
    }
    out
}

/// Each function with its text, decorators included.
fn bodies(path: &str, text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let symbols = read(path, text);
    let body = |s: &Symbol| lines[atlas::top(&lines, s.from)..s.to].join("\n");
    functions(&symbols)
        .into_iter()
        .map(|(name, s)| (name, body(s)))
        .collect()
}

fn read(path: &str, text: &str) -> Vec<Symbol> {
    if path.ends_with(".py") {
        atlas::symbols(&indented(text))
    } else {
        atlas::symbols(text)
    }
}

/// Python code with the same lines, in which only code tells how deep a line
/// is. The map ends a function at the first line that is not deeper, but the
/// inside of a string and a comment may stand anywhere.
pub(super) fn indented(text: &str) -> String {
    let within = within_strings(text);
    let depth = |l: &str| l.len() - l.trim_start().len();
    let mut out: Vec<String> = Vec::new();
    // How deep the next line of code is. Hence from the end to the start.
    let mut next = 0;
    for (line, within) in text.lines().rev().zip(within.into_iter().rev()) {
        let bare = line.trim_start();
        out.push(if within {
            format!("{:200}.", "")
        } else if bare.starts_with('#') && depth(line) < next {
            String::new()
        } else {
            if !bare.is_empty() && !bare.starts_with('#') {
                next = depth(line);
            }
            line.to_owned()
        });
    }
    out.reverse();
    out.join("\n")
}

/// For each line of Python code, whether it begins inside of a string. A
/// string that never ends is taken for a slip and holds no lines.
pub(super) fn within_strings(text: &str) -> Vec<bool> {
    let mut out = vec![false; text.lines().count()];
    let (mut at, mut line) = (0, 0);
    while let Some(c) = text.as_bytes().get(at) {
        let rest = &text.as_bytes()[at..];
        match c {
            b'\n' => line += 1,
            b'#' => {
                at += rest.iter().position(|c| *c == b'\n').unwrap_or(rest.len());
                continue;
            }
            b'"' | b'\'' => {
                let long = rest.starts_with(&[*c; 3]);
                let marks = if long { 3 } else { 1 };
                if let Some(size) = string(&rest[marks..], &rest[..marks]) {
                    let whole = &rest[..marks + size];
                    let more = whole.iter().filter(|c| **c == b'\n').count();
                    out[line + 1..=line + more].fill(true);
                    line += more;
                    at += whole.len();
                    continue;
                }
                at += marks;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    out
}

/// The length of a string after its opening marks, the closing ones included.
/// One with a single mark ends on its line, unless a backslash carries it on.
fn string(text: &[u8], close: &[u8]) -> Option<usize> {
    let mut at = 0;
    while at < text.len() {
        match text[at] {
            b'\\' => at += 2,
            b'\n' if close.len() == 1 => return None,
            _ if text[at..].starts_with(close) => return Some(at + close.len()),
            _ => at += 1,
        }
    }
    None
}

/// Methods and outermost functions with their full names. What is defined
/// inside of a function belongs to that function.
fn functions(symbols: &[Symbol]) -> Vec<(String, &Symbol)> {
    let mut out = Vec::new();
    for symbol in symbols.iter().filter(|s| s.kind == "fn") {
        let around = |o: &&Symbol| o.from < symbol.from && symbol.to <= o.to;
        let outer: Vec<&Symbol> = symbols.iter().filter(around).collect();
        if outer.iter().any(|o| o.kind == "fn") {
            continue;
        }
        let types = outer.iter().filter(|o| o.kind == "type");
        let mut names: Vec<&str> = types.map(|o| o.name.as_str()).collect();
        names.push(&symbol.name);
        out.push((names.join("."), symbol));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::space::tests::Scratch;

    const CODE: &str = "LIMIT = 3\n\n\ndef scan(text):\n    def one(c):\n        return c\n    return [one(c) for c in text]\n\n\nclass Reader:\n    def next(self):\n        return 1\n\n\nclass Writer:\n    def next(self):\n        return 1\n";

    fn names(places: &[Place]) -> Vec<&str> {
        places.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn what_changed_is_told_by_function() {
        let told = |new: &str| {
            let places = changed("a.py", CODE, new);
            assert!(places.iter().all(|p| p.path == "a.py"));
            names(&places).join(" ")
        };
        assert_eq!(told(CODE), "");
        // Only the second class changes, though both have such a method.
        let (front, back) = CODE.split_at(CODE.find("class Writer").unwrap());
        assert_eq!(
            told(&format!("{front}{}", back.replace("return 1", "return 2"))),
            "Writer.next"
        );
        assert_eq!(told(&format!("{CODE}\n\ndef more():\n    pass\n")), "more");
        assert_eq!(told(&CODE.replace("LIMIT = 3", "LIMIT = 4")), "");
        assert_eq!(told(&CODE.replace("return c\n", "return c + c\n")), "scan");
        assert_eq!(told(front), "", "a lost function did not change");
        assert_eq!(
            told(&CODE.replace("    def next", "    @cache\n    def next")),
            "Reader.next Writer.next"
        );
    }

    #[test]
    fn flush_left_text_does_not_end_a_python_function() {
        let told = |old: &str, from: &str, to: &str| {
            assert!(old.contains(from));
            names(&changed("a.py", old, &old.replace(from, to))).join(" ")
        };
        let text = "def f():\n    x = \"\"\"\na 'b\ndef g():\n    c\n\"\"\"\n    return 1\n\n\nLIMIT = 3\n";
        assert_eq!(told(text, "return 1", "return 2"), "f");
        assert_eq!(told(text, "a 'b", "a 'd"), "f");
        assert_eq!(told(text, "    c", "    d"), "f", "text holds no function");
        assert_eq!(told(text, "LIMIT = 3", "LIMIT = 4"), "");
        let last = "def f():\n    return '''\na\n'''\n\n\nDOC = '''\nb\n'''\n";
        assert_eq!(told(last, "\na\n", "\nc\n"), "f");
        assert_eq!(told(last, "\nb\n", "\nc\n"), "");
        let note = "class A:\n    def f(self):\n        x = 1\n# it's \"\"\" here\n    # so\n        return x\n\n# end\n    def g(self):\n        return 1\n";
        assert_eq!(told(note, "return x", "return 2"), "A.f");
        assert_eq!(told(note, "return 1", "return 2"), "A.g");
        assert_eq!(told(note, "# end", "# more"), "");
        // Quotes inside of a short string open nothing, nor does a text that
        // never ends.
        for odd in ["'\"\"\"'", "\"it\\\"'''\"", "'''"] {
            let code = format!("def f():\n    x = {odd}\n\n\ndef g():\n    return 1\n");
            assert_eq!(told(&code, "return 1", "return 2"), "g", "{odd}");
        }
        // A string may go over a line's end, and a file may end anywhere.
        let code = "def f():\n    x = 'a\\\nb'\n    return 1\r\n";
        assert_eq!(told(code, "return 1", "return 2"), "f");
        for end in 0..=text.len() {
            assert!(changed("a.py", &text[..end], &text[..end]).is_empty());
            assert!(changed("a.py", &code[..end.min(code.len())], "").is_empty());
        }
    }

    #[test]
    fn a_method_of_a_script_class_has_its_full_name() {
        let old = "class Reader {\n  next() {\n    return 1;\n  }\n}\n\nfunction scan(text) {\n  return text;\n}\n";
        let places = changed("a.js", old, &old.replace("return 1", "return 2"));
        assert_eq!(names(&places), ["Reader.next"]);
    }

    /// The order for a rule, a cause and a log, as `file:name` without endings.
    fn order(s: &Scratch, open: &[&str], clues: &Clues<'_>) -> String {
        let open: Vec<String> = open.iter().map(|p| (*p).to_owned()).collect();
        let mut all = open.clone();
        all.sort();
        let atlas = Atlas::scan(&s.project(), &all);
        let list = rank(&atlas, &open, clues);
        assert_eq!(list, rank(&atlas, &open, clues));
        names(&list).join(" ")
    }

    const NOTHING: Clues = Clues {
        rule: "",
        cause: "",
        log: "",
        gaps: &[],
        ran: &[],
    };

    fn ran(list: &[&str]) -> Vec<probe::Ran> {
        let one = |(ended, name): (usize, &&str)| probe::Ran {
            place: Place {
                path: "a.py".into(),
                name: (*name).into(),
            },
            ended,
            raised: false,
        };
        // The order they come in does not count.
        list.iter().enumerate().map(one).rev().collect()
    }

    const CALC: &str = "class Lexer:\n    def __init__(self, text, size=None):\n        self.text = text\n        self.rows: list = []  # (kind, text)\n        self.size = size or 80\n\n    def scan(self):\n        return self.text.split()\n\n\nclass Tree:\n    def __init__(self, text):\n        self.left = Lexer(text)\n\n    def scan(self):\n        return self.left\n\n\ndef evaluate(tree):\n    return tree\n\n\ndef run(text):\n    return evaluate(Tree(text))\n";

    #[test]
    fn without_clues_the_functions_come_in_file_order() {
        let s = Scratch::new();
        s.file("a.py", CODE);
        s.file("b.py", "def other():\n    pass\n");
        s.file("tests/test_a.py", "def test_scan():\n    pass\n");
        let open = ["b.py", "tests/test_a.py", "a.py", "b.py", "gone.py"];
        assert_eq!(
            order(&s, &open, &NOTHING),
            "other scan Reader.next Writer.next"
        );
        let log = "  File \"tests/test_a.py\", line 2, in test_scan\n";
        let clues = Clues {
            rule: "`test_scan` passes",
            log,
            ..NOTHING
        };
        assert_eq!(order(&s, &["tests/test_a.py", "b.py"], &clues), "other");
    }

    #[test]
    fn what_the_error_names_comes_first() {
        let s = Scratch::new();
        s.file("a.py", CALC);
        let steps = ran(&["Lexer.scan", "evaluate"]);
        let first = |cause: &str, gaps: &[needs::Gap]| {
            let clues = Clues {
                cause,
                gaps,
                ran: &steps,
                ..NOTHING
            };
            let all = order(&s, &["a.py"], &clues);
            assert_eq!(all.split(' ').count(), 6, "none is left out");
            all.split(' ').take(2).collect::<Vec<_>>().join(" ")
        };
        for (cause, wanted) in [
            (
                "TypeError: run() got an unexpected keyword argument 'x'",
                "run Lexer.scan",
            ),
            (
                "TypeError: Tree.__init__() takes 2 positional arguments but 3 were given",
                "Tree.__init__ Lexer.scan",
            ),
            (
                "TypeError: Tree.scan() missing 1 required positional argument: 'x'",
                "Tree.scan Lexer.scan",
            ),
            (
                "TypeError: run.<locals>.one() takes 1 positional argument but 2 were given",
                "run Lexer.scan",
            ),
            (
                "TypeError: x.scan is not a function",
                "Lexer.scan Tree.scan",
            ),
            ("TypeError: x.gone is not a function", "Lexer.scan evaluate"),
            ("AssertionError: run() is not 3", "Lexer.scan evaluate"),
        ] {
            assert_eq!(first(cause, &[]), wanted, "{cause}");
        }
        let gap = |name: &str, place: Option<&str>| needs::Gap {
            name: name.into(),
            place: place.map(|name| Place {
                path: "a.py".into(),
                name: name.into(),
            }),
            line: String::new(),
        };
        assert_eq!(first("", &[gap("deep", Some("run"))]), "run Lexer.scan");
        assert_eq!(first("", &[gap("run", None)]), "run Lexer.scan");
        assert_eq!(first("", &[gap("Tree", None)]), "Tree.__init__ Lexer.scan");
        assert_eq!(first("", &[gap("gone", None)]), "Lexer.scan evaluate");
    }

    #[test]
    fn an_exception_puts_the_deepest_function_first() {
        let s = Scratch::new();
        s.file("a.py", CALC);
        s.file("lib/a.py", "def far():\n    pass\n");
        let of = |log: &str, rule: &str| {
            let steps = ran(&["Lexer.scan"]);
            let clues = Clues {
                log,
                rule,
                ran: &steps,
                ..NOTHING
            };
            let all = order(&s, &["a.py", "lib/a.py"], &clues);
            all.split(' ').take(4).collect::<Vec<_>>().join(" ")
        };
        let frame = |line: usize| format!("  File \"/w/a.py\", line {line}, in f\n    code\n");
        let head =
            "Traceback (most recent call last):\n  File \"tests/test_a.py\", line 5, in test_a\n";
        let one = format!("{head}{}{}{}KeyError: 1\n", frame(23), frame(19), frame(19));
        assert_eq!(of(&one, ""), "evaluate run Lexer.scan Lexer.__init__");
        assert_eq!(
            of(&one, "`run` runs"),
            "run evaluate Lexer.scan Lexer.__init__"
        );
        // The error the test saw is the last one that came out of the project.
        let two = format!("{head}{}KeyError: 1\n\nDuring handling of the above exception, another exception occurred:\n\n{head}{}TypeError: 2\n", frame(19), frame(23));
        assert_eq!(of(&two, ""), "run Lexer.scan Lexer.__init__ Tree.__init__");
        let three = format!("{two}\nDuring handling of the above exception, another exception occurred:\n\n{head}AssertionError: 3\n");
        assert_eq!(of(&three, ""), of(&two, ""));
        // Like pytest prints it, and with a file whose path ends the same.
        let short = "tests/test_a.py:5: \n_ _ _\na.py:23: \n    code\nlib/a.py:2: KeyError\n";
        assert_eq!(of(short, ""), "far run Lexer.scan Lexer.__init__");
        assert_eq!(
            of("File \"a.py\", line 1, in <module>", ""),
            "Lexer.scan Lexer.__init__ Tree.__init__ Tree.scan"
        );
    }

    #[test]
    fn a_setter_that_raised_is_found_by_its_own_lines() {
        let s = Scratch::new();
        s.file("a.py", "class A:\n    def first(self):\n        return 1\n\n    @property\n    def x(self):\n        return self._x\n\n    @x.setter\n    def x(self, v):\n        raise ValueError(v)\n\n\ndef use(a):\n    a.x = 1\n");
        let log = "Traceback (most recent call last):\n  File \"/w/a.py\", line 15, in use\n    a.x = 1\n  File \"/w/a.py\", line 11, in x\n    raise ValueError(v)\nValueError: 1\n";
        let clues = Clues { log, ..NOTHING };
        assert_eq!(order(&s, &["a.py"], &clues), "A.x use A.first");
    }

    #[test]
    fn a_script_error_is_read_from_the_inside_out() {
        let s = Scratch::new();
        s.file("src/a.js", "class Box {\n  constructor(x) {\n    this.x = x;\n  }\n  open() {\n    return deep();\n  }\n}\nfunction deep() {\n  throw new Error('x');\n}\nfunction idle() {\n}\n");
        let log = "not ok 1 - x\n  location: 'test/a.test.js:3:1'\n  stack: |-\n    deep (src/a.js:10:9)\n    Box.open (src/a.js:6:12)\n    TestContext.<anonymous> (test/a.test.js:4:5)\n";
        let clues = Clues { log, ..NOTHING };
        assert_eq!(
            order(&s, &["src/a.js"], &clues),
            "deep Box.open Box.constructor idle"
        );
    }

    #[test]
    fn a_wrong_value_puts_what_ended_first_first() {
        let s = Scratch::new();
        s.file("a.py", CALC);
        let of = |rule: &str, list: &[&str]| {
            let steps = ran(list);
            let clues = Clues {
                rule,
                cause: "AssertionError: 1 != 2",
                ran: &steps,
                ..NOTHING
            };
            order(&s, &["a.py"], &clues)
        };
        // The constructor that calls something is no mere store.
        let all = ["Lexer.__init__", "Tree.__init__", "evaluate", "run"];
        assert_eq!(
            of("", &all),
            "Tree.__init__ evaluate run Lexer.__init__ Lexer.scan Tree.scan"
        );
        assert!(
            of("`run` returns 2", &all).starts_with("run Tree.__init__ evaluate Lexer.__init__")
        );
        // A Python that does not know the class of a method.
        assert!(of("", &["scan", "run"]).starts_with("Lexer.scan Tree.scan run"));
    }

    #[test]
    fn what_the_rule_names_comes_before_the_rest() {
        let s = Scratch::new();
        s.file("a.py", CALC);
        s.file("b.py", "def run():\n    pass\n\n\ndef first():\n    pass\n");
        let of = |rule: &str, count: usize| {
            let all = order(&s, &["a.py", "b.py"], &Clues { rule, ..NOTHING });
            all.split(' ').take(count).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(
            of("scan, then evaluate", 3),
            "evaluate Lexer.scan Tree.scan"
        );
        assert_eq!(of("`Tree.scan` and `first(x)`", 2), "first Tree.scan");
        assert_eq!(
            of("`run` keeps the first item", 3),
            "run run Lexer.__init__"
        );
        assert_eq!(
            of("In `b.py`: `run` and `first`", 3),
            "first run Lexer.__init__"
        );
        assert_eq!(of("`b.run` stops", 2), "run Lexer.__init__");
        assert_eq!(of("`Tree` holds more", 2), "Tree.__init__ Lexer.__init__");
    }
}
