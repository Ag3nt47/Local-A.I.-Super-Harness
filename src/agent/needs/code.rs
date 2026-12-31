//! Just enough of Python and JavaScript to compare calls with definitions.
//! What is not understood is marked as such, so that nothing is claimed of it.
use crate::agent::pattern;
use regex::Regex;
use std::{ops::Range, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::agent) enum Tongue {
    Python,
    Script,
}

impl Tongue {
    pub(in crate::agent) fn of(path: &str) -> Option<Self> {
        match path.rsplit_once('.')?.1 {
            "py" => Some(Self::Python),
            "js" | "mjs" | "cjs" | "jsx" => Some(Self::Script),
            _ => None,
        }
    }
}

/// The text with comments as spaces and, unless they are to stay, strings as
/// quote marks. Every other byte keeps its place.
pub(in crate::agent) fn bare(text: &str, tongue: Tongue, strings: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let (mut at, mut last) = (0, 0);
    while at < bytes.len() {
        let rest = &bytes[at..];
        let line = rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
        let comment = match tongue {
            Tongue::Python => (rest[0] == b'#').then_some(line),
            Tongue::Script if rest.starts_with(b"//") => Some(line),
            Tongue::Script if rest.starts_with(b"/*") => {
                Some(text[at..].find("*/").map_or(rest.len(), |n| n + 2))
            }
            Tongue::Script => None,
        };
        if let Some(size) = comment {
            for b in out[at..at + size].iter_mut().filter(|b| **b != b'\n') {
                *b = b' ';
            }
            at += size;
            continue;
        }
        let size = match rest[0] {
            b'"' | b'\'' => string(rest, tongue),
            b'`' if tongue == Tongue::Script => template(rest),
            b'/' if tongue == Tongue::Script && opens_pattern(&text[..last]) => expression(rest),
            _ => None,
        };
        if !rest[0].is_ascii_whitespace() {
            last = at + size.unwrap_or(1);
            while !text.is_char_boundary(last) {
                last += 1;
            }
        }
        if let Some(size) = size.filter(|_| !strings) {
            out[at..at + size].fill(b'\'');
        }
        at = size.map_or(at + 1, |size| at + size);
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The length of a string with its marks. None when it does not end.
fn string(text: &[u8], tongue: Tongue) -> Option<usize> {
    let long = tongue == Tongue::Python && text.starts_with(&[text[0]; 3]);
    let marks = if long { 3 } else { 1 };
    let mut at = marks;
    while at < text.len() {
        match text[at] {
            b'\\' => at += 2,
            b'\n' if !long => return None,
            _ if text[at..].starts_with(&text[..marks]) => return Some(at + marks),
            _ => at += 1,
        }
    }
    None
}

/// The length of a template, whose `${…}` may hold further strings.
fn template(text: &[u8]) -> Option<usize> {
    let mut at = 1;
    while at < text.len() {
        match text[at] {
            b'\\' => at += 2,
            b'`' => return Some(at + 1),
            b'$' if text.get(at + 1) == Some(&b'{') => {
                let mut deep = 1;
                at += 2;
                while deep > 0 {
                    match *text.get(at)? {
                        b'{' => deep += 1,
                        b'}' => deep -= 1,
                        b'`' => at += template(&text[at..])? - 1,
                        b'"' | b'\'' => at += string(&text[at..], Tongue::Script)? - 1,
                        _ => {}
                    }
                    at += 1;
                }
            }
            _ => at += 1,
        }
    }
    None
}

/// Whether a slash after this code begins a pattern and does not divide.
fn opens_pattern(before: &str) -> bool {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?:^|[^\w$.])(?:return|typeof|case|in|of|yield|await)$"));
    before.is_empty() || before.ends_with(|c| "(,=:[!&|?{};+-*%<>~^".contains(c)) || {
        let from = before.floor_char_boundary(before.len().saturating_sub(12));
        WORD.is_match(&before[from..])
    }
}

/// The length of a pattern such as `/["']/g`, its flags left out.
fn expression(text: &[u8]) -> Option<usize> {
    let (mut at, mut class) = (1, false);
    while at < text.len() {
        match text[at] {
            b'\\' => at += 1,
            b'\n' => return None,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => return Some(at + 1),
            _ => {}
        }
        at += 1;
    }
    None
}

/// Where the bracket at `open` closes.
pub(super) fn close(code: &str, open: usize) -> Option<usize> {
    let mut stack = Vec::new();
    for (at, b) in code.bytes().enumerate().skip(open) {
        match b {
            b'(' => stack.push(b')'),
            b'[' => stack.push(b']'),
            b'{' => stack.push(b'}'),
            b')' | b']' | b'}' if stack.pop() != Some(b) => return None,
            _ => {}
        }
        if stack.is_empty() {
            return Some(at);
        }
    }
    None
}

/// Where the statement that goes on at `from` ends.
pub(super) fn statement(code: &str, from: usize) -> usize {
    let mut deep = 0usize;
    for (at, b) in code.bytes().enumerate().skip(from) {
        match b {
            b'(' | b'[' | b'{' => deep += 1,
            b')' | b']' | b'}' if deep == 0 => return at,
            b')' | b']' | b'}' => deep -= 1,
            b';' if deep == 0 => return at,
            // A chain may go on in the next line.
            b'\n'
                if deep == 0
                    && !code[from..at].trim().is_empty()
                    && !code[..at].ends_with('\\')
                    && !code[at..].trim_start().starts_with('.') =>
            {
                return at
            }
            _ => {}
        }
    }
    code.len()
}

/// Whether every bracket of the code finds its partner.
fn balanced(code: &str) -> bool {
    let mut at = 0;
    while let Some(next) = code[at..].find(['(', '[', '{', ')', ']', '}']) {
        match close(code, at + next) {
            Some(end) => at = end + 1,
            None => return false,
        }
    }
    true
}

/// The parts of a list between its outermost commas, without blanks around
/// them. The comma of `lambda a, b: a` separates nothing.
pub(super) fn split(code: &str, within: Range<usize>, tongue: Tongue) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut from = within.start;
    let (mut deep, mut lambda) = (0usize, 0usize);
    let mut put = |from: usize, to: usize| {
        let part = &code[from..to];
        let start = from + part.len() - part.trim_start().len();
        if !part.trim().is_empty() {
            out.push(start..start + part.trim().len());
        }
    };
    for at in within.clone() {
        match code.as_bytes()[at] {
            b'(' | b'[' | b'{' => deep += 1,
            b')' | b']' | b'}' => deep = deep.saturating_sub(1),
            b':' if deep == 0 => lambda = lambda.saturating_sub(1),
            b',' if deep == 0 && lambda == 0 => {
                put(from, at);
                from = at + 1;
            }
            b'l' if deep == 0 && tongue == Tongue::Python => {
                let own = !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
                let after = code[at..within.end].strip_prefix("lambda");
                if own && after.is_some_and(|a| a.starts_with([' ', ':'])) {
                    lambda += 1;
                }
            }
            _ => {}
        }
    }
    put(from, within.end);
    out
}

/// One call in a piece of code.
#[derive(Debug)]
pub(super) struct Call {
    pub(super) name: String,
    /// What the name is reached through: `cache` in `cache.set(1)`.
    pub(super) via: Option<Range<usize>>,
    /// Written with `new`.
    pub(super) new: bool,
    pub(super) values: Vec<Range<usize>>,
    /// From what it is reached through to its last bracket.
    pub(super) span: Range<usize>,
}

pub(super) fn calls(code: &str, tongue: Tongue) -> Vec<Call> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"([A-Za-z_$][\w$]*)[ \t]*\("));
    const WORDS: [&str; 26] = [
        "if", "elif", "while", "for", "return", "and", "or", "not", "in", "is", "lambda", "yield",
        "assert", "switch", "catch", "function", "async", "await", "with", "typeof", "new",
        "except", "import", "del", "raise", "super",
    ];
    let mut out = Vec::new();
    for c in NAME.captures_iter(code) {
        let (Some(whole), Some(name)) = (c.get(0), c.get(1)) else {
            continue;
        };
        let before = code[..name.start()].trim_end();
        let word = before
            .rsplit(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
            .next()
            .unwrap_or("");
        let defines = ["def", "class", "function"].contains(&word)
            || before.ends_with('*') && before.trim_end_matches('*').ends_with("function");
        if WORDS.contains(&name.as_str()) || defines {
            continue;
        }
        let Some(end) = close(code, whole.end() - 1) else {
            continue;
        };
        let via = before
            .ends_with('.')
            .then(|| reached(code, before.len() - 1));
        // `name(…) {` writes a method.
        if tongue == Tongue::Script
            && via.is_none()
            && code[end + 1..].trim_start().starts_with('{')
        {
            continue;
        }
        let new = via.is_none() && word == "new";
        let from = match &via {
            Some(via) => via.start,
            None if new => before.len() - 3,
            None => name.start(),
        };
        out.push(Call {
            name: name.as_str().into(),
            via,
            new,
            values: split(code, whole.end()..end, tongue),
            span: from..end + 1,
        });
    }
    out
}

/// The expression that ends at a dot: names, calls and indexes in a chain.
/// Empty when it is anything else.
fn reached(code: &str, dot: usize) -> Range<usize> {
    let bytes = code.as_bytes();
    let name = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80;
    let mut at = dot;
    loop {
        at = code[..at].trim_end().trim_end_matches('?').len();
        let end = at;
        // Brackets after a name belong to it.
        while at > 0 && matches!(bytes[at - 1], b')' | b']') {
            let (mut deep, mut spot) = (0usize, at);
            while spot > 0 {
                spot -= 1;
                match bytes[spot] {
                    b')' | b']' | b'}' => deep += 1,
                    b'(' | b'[' | b'{' => deep -= 1,
                    _ => {}
                }
                if deep == 0 {
                    break;
                }
            }
            if deep > 0 {
                return dot..dot;
            }
            at = spot;
        }
        let bracket = at;
        while at > 0 && name(bytes[at - 1]) {
            at -= 1;
        }
        if at == bracket {
            // No name: a string, a list, or something in brackets.
            while at == end && at > 0 && bytes[at - 1] == b'\'' {
                at -= 1;
                if at == 0 || bytes[at - 1] != b'\'' {
                    return at..dot;
                }
            }
            return if at == end { dot..dot } else { at..dot };
        }
        let before = code[..at].trim_end();
        if before.ends_with('.') {
            at = before.len() - 1;
            continue;
        }
        if before.ends_with("new") {
            at = before.len() - 3;
        }
        return at..dot;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Param {
    /// Empty for one that is taken apart: `{ limit, clock }`.
    pub(super) name: String,
    pub(super) optional: bool,
    /// Given by name alone.
    pub(super) named: bool,
    /// The names in `{ limit, clock }`.
    pub(super) parts: Vec<String>,
}

/// A function, method or class in a file.
#[derive(Debug)]
pub(super) struct Def {
    pub(super) name: String,
    pub(super) class: bool,
    /// The class it stands in.
    pub(super) owner: Option<String>,
    /// Inside of a function, so that nobody else can call it.
    pub(super) inner: bool,
    /// What it takes, without `self`. None when that cannot be said.
    pub(super) params: Option<Vec<Param>>,
    /// Called on the class itself.
    pub(super) fixed: bool,
    /// Decorated or derived, so that it may have more than its text shows.
    pub(super) more: bool,
    /// Under a decorator that may change what it takes.
    pub(super) marked: bool,
    pub(super) body: Range<usize>,
}

/// What a file defines.
pub(super) struct Facts {
    pub(super) path: String,
    pub(super) tongue: Tongue,
    /// The text without comments and strings.
    pub(super) code: String,
    /// Whether the brackets of the file balance. If not, the rest is a guess.
    pub(super) clear: bool,
    pub(super) defs: Vec<Def>,
}

impl Facts {
    pub(super) fn read(path: &str, text: &str, tongue: Tongue) -> Self {
        let code = bare(text, tongue, false);
        Self {
            path: path.into(),
            tongue,
            clear: balanced(&code),
            defs: match tongue {
                Tongue::Python => python(&code),
                Tongue::Script => script(&code),
            },
            code,
        }
    }
}

/// Where statements begin, and how deep. Lines inside of brackets and lines
/// that go on after a backslash begin none.
fn statements(code: &str) -> Vec<(usize, usize)> {
    let (mut out, mut at, mut deep, mut goes_on) = (Vec::new(), 0, 0usize, false);
    for line in code.split_inclusive('\n') {
        let depth = line.len() - line.trim_start().len();
        if deep == 0 && !goes_on && !line.trim().is_empty() {
            out.push((at + depth, depth));
        }
        for b in line.bytes() {
            match b {
                b'(' | b'[' | b'{' => deep += 1,
                b')' | b']' | b'}' => deep = deep.saturating_sub(1),
                _ => {}
            }
        }
        goes_on = line.trim_end().ends_with('\\');
        at += line.len();
    }
    out
}

/// Decorators that leave the arguments of a function as they are.
const PLAIN: [&str; 7] = [
    "staticmethod",
    "classmethod",
    "abstractmethod",
    "contextmanager",
    "lru_cache",
    "cache",
    "override",
];

fn python(code: &str) -> Vec<Def> {
    static DEF: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^(?:(?:async\s+)?def|(class))\s+(\w+)\s*(\()?"));
    static MARK: LazyLock<Regex> = LazyLock::new(|| pattern(r"^@\s*(?:\w+\.)*(\w+)"));
    let lines = statements(code);
    let mut out: Vec<Def> = Vec::new();
    // The definitions around a line: how deep, and which.
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut marks: Vec<&str> = Vec::new();
    for (n, &(at, depth)) in lines.iter().enumerate() {
        open.retain(|(d, _)| *d < depth);
        if let Some(c) = MARK.captures(&code[at..]) {
            marks.push(c.get(1).map_or("", |m| m.as_str()));
            continue;
        }
        let marks = std::mem::take(&mut marks);
        let Some(c) = DEF.captures(&code[at..]) else {
            continue;
        };
        let class = c.get(1).is_some();
        let list = c.get(3).and_then(|m| {
            let from = at + m.start();
            Some(from + 1..close(code, from)?)
        });
        let around = open.last().map(|(_, i)| &out[*i]);
        let owner = around.filter(|d| d.class).map(|d| d.name.clone());
        let ends = lines[n + 1..].iter().find(|(_, d)| *d <= depth);
        let method = owner.is_some() && !marks.contains(&"staticmethod");
        let params = list
            .clone()
            .filter(|_| !class)
            .and_then(|l| takes(code, l, Tongue::Python))
            .and_then(|mut p| {
                if method {
                    (!p.is_empty()).then(|| p.remove(0))?;
                }
                Some(p)
            });
        let marked = marks.iter().any(|m| !PLAIN.contains(m));
        let def = Def {
            name: c[2].into(),
            class,
            inner: open.iter().any(|(_, i)| !out[*i].class),
            owner,
            params,
            fixed: marks.iter().any(|m| PLAIN[..2].contains(m)),
            marked,
            more: marked || class && list.is_some_and(|l| !code[l].trim().is_empty()),
            body: at..ends.map_or(code.len(), |e| e.0),
        };
        open.push((depth, out.len()));
        out.push(def);
    }
    out
}

/// The parameters in brackets. None when they take any number of values.
fn takes(code: &str, list: Range<usize>, tongue: Tongue) -> Option<Vec<Param>> {
    let mut out = Vec::new();
    let mut named = false;
    for part in split(code, list, tongue) {
        let text = &code[part.clone()];
        if text == "*" {
            named = true;
            continue;
        }
        if text == "/" {
            continue;
        }
        if text.starts_with('*') || text.starts_with("...") {
            return None;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
        let size = text.find(|c| !word(c)).unwrap_or(text.len());
        let mut parts = Vec::new();
        if text.starts_with('{') {
            let end = close(code, part.start)?;
            for key in split(code, part.start + 1..end, tongue) {
                let key = &code[key];
                if key.starts_with("...") {
                    return None;
                }
                let size = key.find(|c| !word(c)).unwrap_or(key.len());
                parts.push(key[..size].to_owned());
            }
        }
        out.push(Param {
            name: text[..size].into(),
            optional: text.contains('='),
            named,
            parts,
        });
    }
    Some(out)
}

fn script(code: &str) -> Vec<Def> {
    static CLASS: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"\bclass\s+([A-Za-z_$][\w$]*)(\s+extends\b[^{]*)?\s*(\{)"));
    static FUNCTION: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"\bfunction\b\s*\*?\s*([A-Za-z_$][\w$]*)\s*(\()"));
    static VALUE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"([.{,]\s*|\b(?:const|let|var)\s+)([A-Za-z_$][\w$]*)\s*[:=]\s*(?:async\b\s*)?(?:function\b\s*\*?\s*[\w$]*\s*(\()|(\()|([A-Za-z_$][\w$]*)\s*=>)",
        )
    });
    static METHOD: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(\bstatic\s+)?(?:\basync\s+)?(\bget\s+|\bset\s+)?\*?\s*(#?[A-Za-z_$][\w$]*)\s*(\()",
        )
    });
    let mut out: Vec<Def> = Vec::new();
    // Where the body ends that follows the parameters.
    let ends = |from: usize| {
        let rest = code[from..].trim_start();
        let rest = rest.strip_prefix("=>").unwrap_or(rest).trim_start();
        let at = code.len() - rest.len();
        match rest.starts_with('{') {
            true => close(code, at).map_or(code.len(), |end| end + 1),
            false => statement(code, at),
        }
    };
    let list = |open: usize| Some(open + 1..close(code, open)?);
    for c in CLASS.captures_iter(code) {
        let (at, open) = (
            c.get(0).map_or(0, |m| m.start()),
            c.get(3).map_or(0, |m| m.start()),
        );
        let Some(end) = close(code, open) else {
            continue;
        };
        out.push(Def {
            name: c[1].into(),
            class: true,
            owner: None,
            inner: false,
            params: None,
            fixed: false,
            more: c.get(2).is_some(),
            marked: false,
            body: at..end + 1,
        });
        let inside = shallow(code, open + 1..end);
        for m in METHOD.captures_iter(&inside) {
            let Some(l) = m.get(4).and_then(|m| list(open + 1 + m.start())) else {
                continue;
            };
            if !code[l.end + 1..].trim_start().starts_with('{') {
                continue;
            }
            out.push(Def {
                name: m[3].into(),
                class: false,
                owner: Some(c[1].into()),
                inner: false,
                params: takes(code, l.clone(), Tongue::Script).filter(|_| m.get(2).is_none()),
                fixed: m.get(1).is_some(),
                more: m.get(2).is_some(),
                marked: false,
                body: l.start..ends(l.end + 1),
            });
        }
    }
    let mut free = |name: &str, params: Option<Vec<Param>>, body: Range<usize>, more: bool| {
        out.push(Def {
            name: name.into(),
            class: false,
            owner: None,
            inner: false,
            params,
            fixed: false,
            more,
            marked: false,
            body,
        });
    };
    for c in FUNCTION.captures_iter(code) {
        if let Some(l) = c.get(2).and_then(|m| list(m.start())) {
            let params = takes(code, l.clone(), Tongue::Script);
            free(&c[1], params, l.start..ends(l.end + 1), false);
        }
    }
    for c in VALUE.captures_iter(code) {
        // As a member of an object it is somebody else's.
        let out = c[1].starts_with('.')
            && c.get(1)
                .is_some_and(|m| code[..m.start()].ends_with("exports"));
        let more = c[1].starts_with(['.', '{', ',']) && !out;
        if let Some(l) = c.get(3).or(c.get(4)).and_then(|m| list(m.start())) {
            if c.get(3).is_some() || code[l.end + 1..].trim_start().starts_with("=>") {
                let params = takes(code, l.clone(), Tongue::Script);
                free(&c[2], params, l.start..ends(l.end + 1), more);
            }
        } else if let Some(one) = c.get(5) {
            let params = takes(code, one.range(), Tongue::Script);
            free(&c[2], params, one.start()..ends(one.end()), more);
        }
    }
    let spans: Vec<Range<usize>> = out.iter().map(|d| d.body.clone()).collect();
    for def in out.iter_mut().filter(|d| d.owner.is_none()) {
        let at = def.body.start;
        def.inner = spans.iter().any(|s| s.start < at && def.body.end < s.end);
    }
    out
}

/// Where code names something: not as a part of a longer name, nor as a member
/// of something else.
pub(super) fn mentions<'a>(code: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let all = code.match_indices(name).map(|(at, _)| at);
    all.filter(move |&at| {
        let before = &code[..at];
        !before.ends_with(word)
            && (!before.ends_with('.') || before.ends_with("..."))
            && !code[at + name.len()..].starts_with(word)
    })
}

/// Whether code gives a name a value in any way but a plain `name = value`: as
/// a parameter, in a loop, by taking something apart and so on.
pub(super) fn rebound(code: &str, name: &str, tongue: Tongue) -> bool {
    static PYTHON: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"\bfor\b([^:]*?)\bin\b|\bas\s+(\([^)]*\)|[\w.]+)|\blambda\b([^:]*):|\bcase\b([^:\n]*):|\b(?:global|nonlocal)\b([^\n]*)",
        )
    });
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"\bfor\b[^(;]*\(([^;()]*?)\b(?:of|in)\b|([A-Za-z_$][\w$]*)\s*=>")
    });
    let word = regex::escape(name);
    let (scopes, changed) = match tongue {
        Tongue::Python => (&PYTHON, r"(?::|//|\*\*|<<|>>|[-+*/%&|^@])="),
        Tongue::Script => (&SCRIPT, r"(?:\*\*|<<|>>>?|&&|\|\||\?\?|[-+*/%&|^])="),
    };
    let speaks = |text: &str| mentions(text, name).next().is_some();
    scopes
        .captures_iter(code)
        .any(|c| c.iter().skip(1).flatten().any(|m| speaks(m.as_str())))
        || pattern(&format!(r"(?:^|[^\w$.]){word}\s*{changed}")).is_match(code)
        || match tongue {
            Tongue::Python => unpacked(code, name) || taken_in(code, name),
            Tongue::Script => {
                let count = |re: String| pattern(&re).find_iter(code).count();
                let all = count(format!(r"(?:^|[^\w$.]){word}\s*=(?:[^=>]|$)"));
                let plain = count(format!(
                    r"(?m)(?:^|[;{{])[ \t]*(?:const |let |var )?{word}\s*=(?:[^=>]|$)"
                ));
                all > plain || in_brackets(code, speaks)
            }
        }
}

/// Whether a Python function has a parameter of this name.
fn taken_in(code: &str, name: &str) -> bool {
    static DEF: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bdef\s+\w+\s*\("));
    DEF.find_iter(code).any(|m| {
        let Some(end) = close(code, m.end() - 1) else {
            return true;
        };
        let list = split(code, m.end()..end, Tongue::Python).into_iter();
        list.map(|p| code[p].trim_start_matches('*'))
            .any(|p| p.split([':', '=']).next().unwrap_or("").trim() == name)
    })
}

/// Whether a Python statement gives a name its value next to others, as in
/// `a, b = c` and `a = b = c`, or behind a colon, as in `if a: b = c`.
fn unpacked(code: &str, name: &str) -> bool {
    static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"^(?:async|class|def|elif|else|except|finally|for|if|try|while|with)\b")
    });
    let mut starts: Vec<usize> = statements(code).into_iter().map(|(at, _)| at).collect();
    while let Some(at) = starts.pop() {
        let end = statement(code, at);
        if code[end..].starts_with(';') {
            starts.push(end + 1);
        }
        let text = shallow(code, at..end);
        let mut from = 0;
        let mut first = true;
        if BLOCK.is_match(text.trim_start()) {
            // The equals signs before the last colon only compare.
            from = text.rfind(':').map_or(text.len(), |n| n + 1);
            first = false;
        }
        for (sign, _) in text.match_indices('=') {
            let beside = |c: char| "=!<>:+-*/%&|^@".contains(c);
            if sign < from || text[..sign].ends_with(beside) || text[sign + 1..].starts_with('=') {
                continue;
            }
            let target = &code[at + from..at + sign];
            let plain = target.split(':').next().unwrap_or("").trim() == name;
            if !(first && plain) && among_targets(target, name) {
                return true;
            }
            (from, first) = (sign + 1, false);
        }
    }
    false
}

/// Whether a name is one of those left of an equals sign.
fn among_targets(target: &str, name: &str) -> bool {
    let parts = split(target, 0..target.len(), Tongue::Python).into_iter();
    parts.map(|p| target[p].trim_start_matches('*')).any(|p| {
        let inner = p
            .starts_with(['(', '['])
            .then(|| close(p, 0))
            .flatten()
            .filter(|end| end + 1 == p.len());
        p == name || inner.is_some_and(|end| among_targets(&p[1..end], name))
    })
}

/// Whether the parameters of a JavaScript function, or a pattern that takes a
/// value apart, speak of a name. Such a pattern of an import does not count.
fn in_brackets(code: &str, speaks: impl Fn(&str) -> bool) -> bool {
    static BEFORE: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?:^|[^\w$.])(?:if|while|for|switch|with)$"));
    static IMPORT: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^=\s*(?:await\s+import|require)\s*\("));
    code.match_indices(['(', '[', '{']).any(|(open, sign)| {
        let Some(end) = close(code, open) else {
            return false;
        };
        let after = code[end + 1..].trim_start();
        let before = code[..open].trim_end();
        let binds = if sign == "(" {
            after.starts_with("=>") || after.starts_with('{') && !BEFORE.is_match(before)
        } else {
            let index = |c: char| c.is_alphanumeric() || "_$)]".contains(c);
            after.starts_with('=')
                && !after.starts_with("==")
                && !after.starts_with("=>")
                && !(sign == "[" && code[..open].ends_with(index))
                && !IMPORT.is_match(after)
        };
        binds && speaks(&code[open + 1..end])
    })
}

/// A part of the code in which what stands in brackets is blank.
pub(super) fn shallow(code: &str, within: Range<usize>) -> String {
    let mut deep = 0usize;
    let mut out = code.as_bytes()[within].to_vec();
    for b in &mut out {
        match *b {
            b'(' | b'[' | b'{' => {
                deep += 1;
                if deep == 1 {
                    continue;
                }
            }
            b')' | b']' | b'}' => {
                deep = deep.saturating_sub(1);
                if deep == 0 {
                    continue;
                }
            }
            _ if deep == 0 => continue,
            _ => {}
        }
        *b = b' ';
    }
    String::from_utf8_lossy(&out).into_owned()
}
