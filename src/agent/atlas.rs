//! Find code exactly: a map of files and symbols, literal search and whole
//! definitions with their line ranges. No embeddings, no index on disk.
use super::{format::distance, pattern, place, space::secretive};
use regex::Regex;
use std::{cmp::Reverse, collections::HashSet, fs, ops::Range, path::Path, sync::LazyLock};

pub struct Symbol {
    pub name: String,
    pub kind: &'static str,
    /// First and last line, from 1.
    pub from: usize,
    pub to: usize,
}

pub struct Page {
    pub path: String,
    pub text: String,
    pub symbols: Vec<Symbol>,
}

#[derive(Default)]
pub struct Atlas {
    pub pages: Vec<Page>,
}

const MAX_FILE: u64 = 512 * 1024;
const MAX_FILES: usize = 5000;

/// A definition in the usual languages: its keyword and its name.
static DEFINES: LazyLock<[(&str, Regex); 6]> = LazyLock::new(|| {
    [
        (
            "fn",
            pattern(
                r"^\s*(?:export\s+)?(?:default\s+)?(?:pub(?:\([^)]*\))?\s+)?(?:async\s+|const\s+|unsafe\s+|static\s+|public\s+|private\s+|protected\s+|override\s+)*(?:def|fn|func|function\*?|fun|sub)\s+(?:\([^)]*\)\s*)?([A-Za-z_$][\w$?!]*)",
            ),
        ),
        (
            "type",
            pattern(
                r"^\s*(?:export\s+)?(?:default\s+)?(?:pub(?:\([^)]*\))?\s+)?(?:abstract\s+|final\s+|public\s+|private\s+|sealed\s+|data\s+)*(?:class|struct|enum|trait|interface|type|module|object|record|impl(?:<[^>]*>)?(?:\s+[\w:<>, ]+\s+for)?)\s+([A-Za-z_$][\w$]*)",
            ),
        ),
        (
            "fn",
            pattern(
                r"^\s*(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?(?:\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)|[A-Za-z_$][\w$]*)\s*=>",
            ),
        ),
        (
            "fn",
            pattern(
                r"^\s*(?:(?:public|private|protected|static|final|virtual|inline|extern|unsigned|const)\s+)*[A-Za-z_][\w:<>,\[\]]*[\s*&]+([A-Za-z_]\w*)\s*\([^;=]*\)\s*(?:const\s*)?(?:throws\s+[\w, ]+)?\{\s*$",
            ),
        ),
        // A method inside a JavaScript class or object. A default value may be
        // a function or a call, so the brackets are matched two levels deep.
        (
            "fn",
            pattern(
                r"^\s+(?:static\s+)?(?:async\s+)?(?:\*\s*)?([A-Za-z_$#][\w$]*)\s*\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)\s*\{\s*$",
            ),
        ),
        (
            "value",
            pattern(
                r"^(?:export\s+)?(?:pub(?:\([^)]*\))?\s+)?(?:const|static|let|var)?\s*([A-Z][A-Z0-9_]{2,})\s*(?::[^=]+)?=",
            ),
        ),
    ]
});

pub fn symbols(text: &str) -> Vec<Symbol> {
    let lines: Vec<&str> = text.lines().collect();
    let depth = |l: &str| l.len() - l.trim_start().len();
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.len() > 300 {
            continue;
        }
        let Some((kind, name)) = DEFINES.iter().find_map(|(kind, re)| {
            let name = re.captures(line)?.get(1)?.as_str();
            const WORDS: [&str; 12] = [
                "if", "for", "while", "switch", "return", "else", "catch", "new", "match", "with",
                "function", "await",
            ];
            (!WORDS.contains(&name)).then(|| (*kind, name.to_owned()))
        }) else {
            continue;
        };
        // The body is what follows deeper in, and the line that closes it.
        let base = depth(line);
        let mut end = at;
        for (next, l) in lines.iter().enumerate().skip(at + 1) {
            if l.trim().is_empty() {
                continue;
            }
            if depth(l) > base {
                end = next;
                continue;
            }
            let closes =
                l.trim_start().starts_with(['}', ')', ']']) || l.trim() == "end" || l.trim() == "{";
            if depth(l) == base && closes {
                end = next;
                if !l.trim_end().ends_with(['{', '(', ':']) {
                    break;
                }
                continue;
            }
            break;
        }
        if kind == "value" && !line.trim_end().ends_with(['[', '{', '(']) {
            end = at;
        }
        out.push(Symbol {
            name,
            kind,
            from: at + 1,
            to: end + 1,
        });
    }
    out
}

/// The index of the first line of a definition that starts at line `from`.
/// Decorators and attributes belong to the definition below them.
pub(super) fn top(lines: &[&str], from: usize) -> usize {
    let mut top = from - 1;
    while let Some(above) = mark_above(lines, top) {
        top = above;
    }
    top
}

/// The first line of the decorator that ends right above a line. One over
/// several lines closes its brackets on the last of them.
fn mark_above(lines: &[&str], line: usize) -> Option<usize> {
    let mut open = 0;
    for at in (0..line).rev() {
        open += opened(lines[at], b"([{", b")]}");
        let mark =
            lines[at].trim_start().starts_with("@") || lines[at].trim_start().starts_with("#[");
        if mark && (open >= 0 || at + 1 == line) {
            return Some(at);
        }
        if open >= 0 {
            return None;
        }
    }
    None
}

/// How many brackets a line opens and leaves open, or closes for a line above.
/// Those in strings and comments do not count.
fn opened(line: &str, left: &[u8], right: &[u8]) -> isize {
    let text = line.as_bytes();
    let (mut at, mut open) = (0, 0);
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with(b"//") || rest[0] == b'#' && rest.get(1) != Some(&b'[') {
            break;
        }
        open += isize::from(left.contains(&rest[0])) - isize::from(right.contains(&rest[0]));
        let quote = matches!(rest[0], b'"' | b'\'' | b'`');
        at += quote.then(|| closed(rest)).flatten().unwrap_or(1);
    }
    open
}

/// For each line, whether it begins inside of a string over several lines.
pub(super) fn within(text: &str) -> Vec<bool> {
    if is_python(text) {
        place::within_strings(text)
    } else {
        within_templates(text)
    }
}

/// Whether a text is read as Python: by its definitions or its long strings.
fn is_python(text: &str) -> bool {
    text.contains("\"\"\"")
        || text.contains("'''")
        || text.lines().map(str::trim).any(|l| {
            l.starts_with("def ")
                || l.starts_with("async def ")
                || l.starts_with("class ") && l.ends_with(':')
        })
}

/// The same for the template strings of JavaScript. One that never ends is
/// taken for a slip and holds no lines.
fn within_templates(text: &str) -> Vec<bool> {
    let mut out = vec![false; text.lines().count()];
    let (mut at, mut line) = (0, 0);
    while let Some(c) = text.as_bytes().get(at) {
        let rest = &text[at..];
        // How far a comment or a string goes. A short string ends on its line.
        let size = match c {
            b'/' if rest.starts_with("//") => rest.find('\n'),
            b'/' if rest.starts_with("/*") => rest.find("*/"),
            b'"' | b'\'' | b'`' => closed(rest.as_bytes()),
            // A quote in a pattern such as /[`']/ begins no string.
            b'/' if starts_value(&text[..at]) => closed_pattern(rest.as_bytes()),
            _ => None,
        };
        let size = size.unwrap_or(1);
        let more = text.as_bytes()[at..at + size]
            .iter()
            .filter(|c| **c == b'\n')
            .count();
        if *c == b'`' {
            let end = (line + more + 1).min(out.len());
            out[(line + 1).min(end)..end].fill(true);
        }
        line += more;
        at += size;
        // The next byte may be inside of a letter that takes several.
        while !text.is_char_boundary(at) {
            at += 1;
        }
    }
    out
}

/// Whether a value comes next in a script, so that a slash does not divide.
fn starts_value(before: &str) -> bool {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?:^|[^\w$.])(?:return|typeof|case|in|of|void|yield|await)$"));
    let before = before.trim_end();
    before.is_empty()
        || before.ends_with("=>")
        || before.ends_with(|c| "(,=:[!&|?{;+*%~^".contains(c))
        // The longest of the words and the letter before it.
        || WORD.is_match(&before[before.floor_char_boundary(before.len().saturating_sub(8))..])
}

/// The length of a pattern such as `/a[/]b/`, if it ends on its line.
fn closed_pattern(text: &[u8]) -> Option<usize> {
    let (mut at, mut set) = (1, false);
    while at < text.len() {
        match text[at] {
            b'\\' => at += 1,
            b'\n' => return None,
            b'[' => set = true,
            b']' => set = false,
            b'/' if !set => return Some(at + 1),
            _ => {}
        }
        at += 1;
    }
    None
}

/// The length of a string with its marks, if it ends.
fn closed(text: &[u8]) -> Option<usize> {
    let mut at = 1;
    while at < text.len() {
        match text[at] {
            b'\\' => at += 2,
            b'\n' if text[0] != b'`' => return None,
            c if c == text[0] => return Some(at + 1),
            _ => at += 1,
        }
    }
    None
}

/// The symbols of a text, in which a string over several lines does not end
/// the definition it stands in.
fn mapped(text: &str) -> Vec<Symbol> {
    let inside = within(text);
    let level = if is_python(text) {
        place::indented(text)
    } else {
        let lines = text.lines().zip(&inside).map(|(line, within)| {
            if *within {
                format!("{:200}.", "")
            } else {
                line.to_owned()
            }
        });
        lines.collect::<Vec<_>>().join("\n")
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut out = symbols(&level);
    out.retain(|s| s.kind != "fn" || !is_call(lines[s.from - 1]));
    for s in out.iter_mut().filter(|s| s.kind == "value") {
        while inside.get(s.to) == Some(&true) {
            s.to += 1;
        }
    }
    out
}

/// `test('adds', function () {` looks like a method, but hands a function to
/// one. There may be many such lines with the same name.
fn is_call(line: &str) -> bool {
    let named = [0, 2].iter().any(|i| DEFINES[*i].1.is_match(line));
    !named && line.trim_end().ends_with('{') && opened(line, b"(", b")") > 0
}

/// The symbols of a text that may hold a method of a script class without its
/// class: `next(count) {` at the start of a line.
pub(super) fn outline(text: &str) -> Vec<Symbol> {
    let mut out = mapped(text);
    let shifted: String = text.lines().map(|l| format!(" {l}\n")).collect();
    for s in mapped(&shifted) {
        if s.kind == "fn" && !out.iter().any(|o| o.from == s.from) {
            out.push(s);
        }
    }
    out.sort_by_key(|s| s.from);
    out
}

/// A definition as a file is put together from them.
struct Def {
    /// With the names around it: `Parser.atom`. The setter of a property is
    /// `Parser.set size`, because a property has one name for two functions.
    name: String,
    kind: &'static str,
    /// The index of its first line, decorators included, and of the line that
    /// defines it. The end is the index after its last line.
    top: usize,
    line: usize,
    end: usize,
    /// Its new indentation, if it is a method that came without its class.
    lead: Option<String>,
}

impl Def {
    fn holds(&self, other: &Self) -> bool {
        self.line < other.line && other.end <= self.end
    }
}

fn defs(text: &str, list: &[Symbol]) -> Vec<Def> {
    let lines: Vec<&str> = text.lines().collect();
    let name = |s: &Symbol| -> String {
        let outer = list
            .iter()
            .filter(|o| o.kind != "value" && o.from < s.from && s.to <= o.to);
        outer
            .map(|o| format!("{}.", o.name))
            .chain([own_name(&lines, s)])
            .collect()
    };
    list.iter()
        .map(|s| Def {
            name: name(s),
            kind: s.kind,
            top: top(&lines, s.from),
            line: s.from - 1,
            end: s.to,
            lead: None,
        })
        .collect()
}

/// The name of a definition, with `set` or the like where it is one of the
/// functions behind a property.
fn own_name(lines: &[&str], s: &Symbol) -> String {
    static ACCESS: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"^\s*(?:(?:static|public|private|protected|override)\s+)*(get|set)\s+[\w$#]+\s*\(")
    });
    let line = lines[s.from - 1];
    let marked = |end: &str| {
        let mark = format!("@{}.{end}", s.name);
        let mut marks = lines[top(lines, s.from)..s.from - 1].iter();
        marks.any(|l| l.trim() == mark)
    };
    let kind = match ACCESS.captures(line).and_then(|c| c.get(1)) {
        Some(word) => word.as_str(),
        None if marked("setter") => "set",
        None if marked("deleter") => "delete",
        None => return s.name.clone(),
    };
    format!("{kind} {}", s.name)
}

/// A Python setter without its decorator has the name of the getter. It is
/// told by the value that it takes.
fn find_setters(part: &str, was: &[Def], now: &mut [Def]) {
    let lines: Vec<&str> = part.lines().collect();
    for at in 0..now.len() {
        let d = &now[at];
        let (owner, name) = d.name.rsplit_once('.').unwrap_or(("", &d.name));
        let setter = format!("{owner}.set {name}");
        let has = |list: &[Def]| list.iter().any(|o| o.name == setter);
        if d.top == d.line
            && lines[d.line].trim_start().starts_with("def ")
            && has(was)
            && !has(now)
            && params(&lines, d).len() > 1
        {
            now[at].name = setter;
        }
    }
}

/// The names of what a function takes.
fn params(lines: &[&str], d: &Def) -> Vec<String> {
    let head = lines[d.line..d.end.min(d.line + 40)].join(" ");
    let text = head.as_bytes();
    let (mut out, mut open) = (Vec::new(), 0);
    let mut at = head.find('(').unwrap_or(head.len());
    let mut from = at + 1;
    while at < text.len() {
        let c = text[at];
        open += isize::from(b"([{".contains(&c)) - isize::from(b")]}".contains(&c));
        if open == 0 || open == 1 && c == b',' {
            let name = head[from..at].split([':', '=']).next().unwrap_or("").trim();
            out.extend((!name.is_empty()).then(|| name.to_owned()));
            from = at + 1;
        }
        if open == 0 {
            break;
        }
        let quote = matches!(c, b'"' | b'\'');
        at += quote.then(|| closed(&text[at..])).flatten().unwrap_or(1);
    }
    out
}

const UNFIT: &str = "It is not clear where each function belongs in the file.\nWrite only the functions that change, each of them once.";

/// Fit a text that holds only some of a file's definitions into the file:
/// those are replaced, new ones added, and all else stays. Returns the whole
/// file and the names that were kept, or nothing when no definition is missing.
pub fn splice(old: &str, part: &str) -> Option<(String, Vec<String>)> {
    joined(old, part).ok().flatten()
}

/// The same with a hint for the model when the text is a part of the file and
/// cannot be fitted, so that it is not taken for the whole.
pub(super) fn joined(old: &str, part: &str) -> Result<Option<(String, Vec<String>)>, String> {
    let (was, mut now) = (defs(old, &mapped(old)), defs(part, &mapped(part)));
    find_setters(part, &was, &mut now);
    // What is defined inside of a function goes with it.
    let inner = |d: &Def| was.iter().any(|w| w.kind == "fn" && w.holds(d));
    let lost: Vec<String> = was
        .iter()
        .filter(|w| !now.iter().any(|n| n.name == w.name) && !inner(w))
        .map(|w| w.name.clone())
        .collect();
    // Imports and other lines outside of definitions tell a whole file from
    // functions alone.
    let (outside, given) = (loose(old, &was), loose(part, &now));
    let repeats = outside.iter().any(|l| given.contains(l));
    let shared = now.iter().any(|n| was.iter().any(|w| w.name == n.name));
    if !shared || lost.is_empty() && repeats {
        return Ok(None);
    }
    if lost.is_empty() && outside.is_empty() {
        // The file has nothing else, but its decorators may be left out.
        let lines: Vec<&str> = part.lines().collect();
        let marks = left_out(old, &lines, &was, &now);
        let whole = || dressed(&lines, 0..lines.len(), &marks).join("\n") + "\n";
        return Ok((!marks.is_empty()).then(|| (whole(), lost)));
    }
    match merge(old, part, &was, &now, None) {
        Some(whole) => Ok(Some((whole, lost))),
        None if repeats => Ok(None),
        None => Err(UNFIT.into()),
    }
}

/// The lines outside of definitions, without comments.
fn loose(text: &str, list: &[Def]) -> Vec<String> {
    let inside = |n: usize| list.iter().any(|d| (d.top..d.end).contains(&n));
    let lines = text
        .lines()
        .enumerate()
        .filter(|(n, l)| !inside(*n) && !l.trim().is_empty() && !l.starts_with(['#', '/', '@']));
    lines.map(|(_, l)| l.trim().to_owned()).collect()
}

/// The decorators that a part leaves out, each with the line they go above.
/// The inside of a function is as it was written.
fn left_out(old: &str, lines: &[&str], was: &[Def], now: &[Def]) -> Vec<(usize, Vec<String>)> {
    let old: Vec<&str> = old.lines().collect();
    let inner = |d: &Def| now.iter().any(|o| o.kind == "fn" && o.holds(d));
    let bare = now.iter().filter(|d| d.top == d.line && !inner(d));
    bare.filter_map(|d| {
        let (twin, _) = twin(&old, lines, was, d, &[])?;
        let marks = &old[was[twin].top..was[twin].line];
        let (from, to) = (lead(marks.first()?), lead(lines[d.line]));
        let moved = |l: &&str| match l.strip_prefix(&from) {
            Some(rest) => format!("{to}{rest}"),
            None => (*l).to_owned(),
        };
        Some((d.line, marks.iter().map(moved).collect()))
    })
    .collect()
}

/// Lines of a part with the decorators that were left out.
fn dressed(lines: &[&str], range: Range<usize>, marks: &[(usize, Vec<String>)]) -> Vec<String> {
    let mut out = Vec::new();
    for at in range {
        let above = marks.iter().filter(|m| m.0 == at);
        out.extend(above.flat_map(|m| m.1.iter().cloned()));
        out.push(lines[at].to_owned());
    }
    out
}

/// The definition of the file that one of the part replaces, and whether that
/// is certain. Several may have one name; then the decorators and what they
/// take tell them apart.
fn twin(
    old: &[&str],
    lines: &[&str],
    was: &[Def],
    d: &Def,
    used: &[usize],
) -> Option<(usize, bool)> {
    let like = |i: &usize| {
        let w = &was[*i];
        let marks = old[w.top..w.line] == lines[d.top..d.line];
        2 * usize::from(marks) + usize::from(params(old, w) == params(lines, d))
    };
    let free: Vec<usize> = (0..was.len())
        .filter(|i| was[*i].name == d.name && !used.contains(i))
        .collect();
    let best = *free.iter().min_by_key(|i| Reverse(like(i)))?;
    Some((best, free.len() == 1 || like(&best) > 0))
}

/// Fit a part into a file where `splice` alone would go wrong: a method that
/// came without its class goes back into it, and of a part that was `cut` off
/// only the definitions before the last one are used. Nothing when the part
/// can be taken as it is or, if it was cut, when nothing of it can be used.
/// A hint for the model when a method has no clear place.
pub(super) fn fit(old: &str, part: &str, cut: bool) -> Result<Option<String>, String> {
    let ended = cut.then_some(part).and_then(end_string);
    let part = ended.as_deref().unwrap_or(part);
    let (was, mut now) = (defs(old, &outline(old)), defs(part, &outline(part)));
    if cut && now.is_empty() {
        return Ok(None);
    }
    let half = cut.then(|| {
        let last = now.len().checked_sub(1)?;
        // What is defined inside of a function belongs to it.
        now.iter()
            .position(|d| d.kind == "fn" && d.holds(&now[last]))
            .or(Some(last))
    });
    let half = half.flatten();
    let found = house(old, part, &was, &mut now, half)?;
    if !found && !cut {
        return Ok(None);
    }
    find_setters(part, &was, &mut now);
    match merge(old, part, &was, &now, half) {
        None if !cut => Err(UNFIT.into()),
        whole => Ok(whole),
    }
}

/// A text that was cut off inside of a long string, with the end of that
/// string. Without it the words of the string would be read as code.
fn end_string(part: &str) -> Option<String> {
    ["\"\"\"", "'''", "`"]
        .iter()
        .map(|mark| format!("{part}{mark}"))
        .find(|text| within(text).last() == Some(&true))
}

/// Find the class of each method that came without one, by its name. Says
/// whether there was any.
fn house(
    old: &str,
    part: &str,
    was: &[Def],
    now: &mut [Def],
    half: Option<usize>,
) -> Result<bool, String> {
    let (old_lines, lines): (Vec<&str>, Vec<&str>) =
        (old.lines().collect(), part.lines().collect());
    let (mut homes, mut strays) = (Vec::new(), Vec::new());
    for (at, d) in now.iter().enumerate().filter(|(at, _)| Some(*at) != half) {
        let Some(mut classes) = classes_of(&old_lines, &lines, was, now, d) else {
            continue;
        };
        if classes.len() > 1 {
            let named = |c: &&(&str, usize)| names(&lines, now, c.0);
            let mut said = classes.iter().filter(named).copied();
            classes = match (said.next(), said.next()) {
                (Some(one), None) => vec![one],
                _ => {
                    let owners: Vec<&str> = classes.iter().map(|c| c.0).collect();
                    return Err(format!(
                        "{} is a method of {}.\nWrite it again below the line of its class.",
                        d.name,
                        owners.join(" and of ")
                    ));
                }
            };
        }
        match classes.first() {
            Some((owner, line)) => homes.push((at, (*owner).to_owned(), lead(old_lines[*line]))),
            None => strays.push(at),
        }
    }
    let Some((_, owner, indent)) = homes.first().cloned() else {
        // Methods alone are no whole file.
        let outer = |d: &&Def| !now.iter().any(|o| o.holds(d));
        let alone = !strays.is_empty()
            && strays.len() == now.iter().filter(outer).count()
            && loose(part, now).is_empty();
        if alone && was.iter().any(|w| w.kind == "type") {
            return Err(format!(
                "No class of the file has a method {}.\nWrite it again below the line of its class.",
                now[strays[0]].name
            ));
        }
        return Ok(false);
    };
    // A new method goes along with the others.
    if homes.iter().all(|h| h.1 == owner) {
        homes.extend(
            strays
                .into_iter()
                .map(|at| (at, owner.clone(), indent.clone())),
        );
    }
    for (at, owner, lead) in homes {
        now[at].name = format!("{owner}.{}", now[at].name);
        now[at].lead = Some(lead);
    }
    Ok(true)
}

/// The classes of a file that have a function of a part as a method, each with
/// the line of that method. Nothing when the function is no bare method: it is
/// in a class, the file has one outside of classes, or the part writes the
/// class itself and has this one beside it. An empty list when it looks like a
/// method that is new.
fn classes_of<'a>(
    old_lines: &[&str],
    lines: &[&str],
    was: &'a [Def],
    now: &[Def],
    d: &Def,
) -> Option<Vec<(&'a str, usize)>> {
    let outermost = d.kind == "fn" && !now.iter().any(|o| o.holds(d));
    if !outermost || was.iter().any(|w| w.name == d.name) {
        return None;
    }
    let signed = is_method(&lines[d.top..d.end], d.line - d.top);
    let class = |name: &str| was.iter().any(|w| w.kind == "type" && w.name == name);
    let written = |name: &str| {
        let mut same = now.iter().filter(|n| n.kind == "type" && n.name == name);
        same.any(|n| now.iter().any(|m| m.kind == "fn" && n.holds(m)))
    };
    let mut out: Vec<(&str, usize)> = Vec::new();
    for w in was.iter().filter(|w| w.kind == "fn") {
        let Some((owner, _)) = w.name.rsplit_once('.').filter(|(_, name)| *name == d.name) else {
            continue;
        };
        // A static method takes no object that would tell.
        let mut marks = old_lines[w.top..w.line].iter();
        let meant =
            signed || is_script(lines[d.line]) || marks.any(|l| l.trim() == "@staticmethod");
        if !meant || !class(owner) || out.iter().any(|c| c.0 == owner) {
            continue;
        }
        if written(owner) {
            return None;
        }
        out.push((owner, w.line));
    }
    (signed || !out.is_empty()).then_some(out)
}

/// Whether the function at a line of a part, counted from 1, is a method of a
/// class in a file and came without that class, and then whether the part
/// names the class.
pub(super) fn bare_method(old: &str, part: &str, from: usize) -> Option<bool> {
    let (was, now) = (defs(old, &outline(old)), defs(part, &outline(part)));
    let (old_lines, lines): (Vec<&str>, Vec<&str>) =
        (old.lines().collect(), part.lines().collect());
    let d = now.iter().find(|d| d.line + 1 == from)?;
    let classes = classes_of(&old_lines, &lines, &was, &now, d)?;
    let named = classes.iter().any(|c| names(&lines, &now, c.0));
    (!classes.is_empty()).then_some(named)
}

/// Whether a text names a class: as a type of its own, or in a comment outside
/// of its definitions.
fn names(lines: &[&str], list: &[Def], class: &str) -> bool {
    let inside = |n: usize| list.iter().any(|d| (d.line..d.end).contains(&n));
    list.iter().any(|d| d.kind == "type" && d.name == class)
        || lines.iter().enumerate().any(|(n, l)| {
            let mut words = l.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$');
            !inside(n) && l.trim_start().starts_with(['#', '/']) && words.any(|w| w == class)
        })
}

/// Whether a function without a class was meant as a method: it takes the
/// object, or it is indented. The first lines may be decorators.
fn is_method(lines: &[&str], line: usize) -> bool {
    let head = lines[line..].join(" ");
    let first = head
        .split_once('(')
        .and_then(|(_, rest)| rest.split([',', ')', ':']).next())
        .map(|word| {
            word.trim()
                .trim_start_matches('&')
                .trim_start_matches("mut ")
        });
    matches!(first, Some("self" | "cls"))
        || !lead(lines[line]).is_empty()
        || lines[..line].iter().any(|l| l.trim() == "@staticmethod")
}

/// `function next(` or `next(` as a script writes them.
fn is_script(line: &str) -> bool {
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^\s*(?:(?:static|async|get|set)\s+)*(?:function\b\s*\*?\s*|\*\s*)?[A-Za-z_$#][\w$]*\s*\(",
        )
    });
    SCRIPT.is_match(line)
}

fn lead(line: &str) -> String {
    line[..line.len() - line.trim_start().len()].to_owned()
}

/// Lines of a part with the indentation of their new place. The inside of a
/// string stays as it is.
fn shifted(lines: &[&str], inside: &[bool], own: &str, lead: &str) -> Vec<String> {
    static FUNCTION: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"^(\s*(?:static\s+)?(?:async\s+)?)function\b\s*(\*?)\s*"));
    let mut out: Vec<String> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        out.push(match line.strip_prefix(own) {
            Some(rest) if !inside[at] && !rest.trim().is_empty() => format!("{lead}{rest}"),
            _ => (*line).to_owned(),
        });
    }
    if let Some(first) = out.first_mut() {
        *first = FUNCTION.replace(first, "$1$2").into_owned();
    }
    out
}

/// The imports of a text, each as the index of its first line and the one
/// after its last.
fn imports(lines: &[&str], inside: &[bool]) -> Vec<(usize, usize)> {
    let words = ["import ", "from ", "use ", "const {", "#include"];
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (from, line) in lines.iter().enumerate() {
        if inside[from] || !words.iter().any(|w| line.starts_with(w)) {
            continue;
        }
        let mut open = 0;
        let end = (from..lines.len()).find(|n| {
            open += opened(lines[*n], b"([{", b")]}");
            open <= 0 && !lines[*n].ends_with('\\')
        });
        out.push((from, end.unwrap_or(from) + 1));
    }
    out
}

/// Put the definitions of a part into a file. The one at `half` is not whole
/// and stays out. Nothing when two would go to the same place.
fn merge(old: &str, part: &str, was: &[Def], now: &[Def], half: Option<usize>) -> Option<String> {
    let (old_lines, new_lines): (Vec<&str>, Vec<&str>) =
        (old.lines().collect(), part.lines().collect());
    let inside = within(part);
    let cut = half.map(|at| &now[at]);
    let single = |d: &Def| was.iter().filter(|w| w.name == d.name).count() == 1;
    let again = |d: &Def, n: &Def| n.line > d.line && n.name == d.name && n.kind == d.kind;
    // A class with methods left out is merged method by method.
    let whole = |d: &Def| {
        let within = |name: &str| name.starts_with(&format!("{}.", d.name));
        d.kind == "fn"
            || !cut.is_some_and(|c| d.holds(c))
                && !now.iter().any(|n| n.lead.is_some() && within(&n.name))
                && !(d.kind == "type" && single(d) && now.iter().any(|n| again(d, n)))
                && was
                    .iter()
                    .all(|w| !within(&w.name) || now.iter().any(|n| d.holds(n) && n.name == w.name))
    };
    let mut swaps: Vec<(usize, usize, Vec<String>)> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    let mut done: Vec<(usize, usize)> = cut.map(|c| (c.line, c.end)).into_iter().collect();
    // Of one that is given as it was and as it shall be, the last one counts.
    let marks = |d: &Def| &new_lines[d.top..d.line];
    let copies = |d: &Def, n: &Def| {
        let plain = d.top == d.line && new_lines[d.line].trim_start().starts_with("def ");
        let same = || plain || params(&new_lines, d) == params(&new_lines, n);
        again(d, n)
            && !cut.is_some_and(|c| c.line <= n.line && n.end <= c.end)
            && if d.kind == "fn" {
                marks(d) == marks(n) && same()
            } else {
                whole(n)
            }
    };
    let stale = now
        .iter()
        .filter(|d| single(d) && now.iter().any(|n| copies(d, n)));
    done.extend(stale.map(|d| (d.line, d.end)));
    let missing = left_out(old, &new_lines, was, now);
    let mut used: Vec<usize> = Vec::new();
    for d in now {
        if done.iter().any(|(a, b)| *a <= d.line && d.end <= *b) {
            continue;
        }
        // Of a new class that is not whole, what comes before the cut.
        let mut end = cut.filter(|c| d.holds(c)).map_or(d.end, |c| c.top);
        while new_lines[end - 1].trim().is_empty() {
            end -= 1;
        }
        let body = match &d.lead {
            // Its own decorators stay where they are.
            None => {
                let nested: Vec<_> = missing.iter().filter(|m| m.0 != d.line).cloned().collect();
                dressed(&new_lines, d.top..end, &nested)
            }
            Some(to) => {
                let own = lead(new_lines[d.line]);
                shifted(&new_lines[d.top..end], &inside[d.top..end], &own, to)
            }
        };
        match twin(&old_lines, &new_lines, was, d, &used) {
            Some(_) if !whole(d) => continue,
            Some((_, false)) => return None,
            Some((i, _)) => {
                // Decorators that the part leaves out were not meant to go.
                let from = if marks(d).is_empty() {
                    was[i].line
                } else {
                    was[i].top
                };
                swaps.push((from, was[i].end, body));
                used.push(i);
            }
            None if was.iter().any(|w| w.name == d.name) => return None,
            None if end < d.end && !now.iter().any(|n| d.holds(n) && n.end <= end) => {}
            None => match d.name.rsplit_once('.') {
                Some((owner, _)) => {
                    let end = was.iter().find(|w| w.name == owner)?.end;
                    let closes = old_lines[end - 1].trim_start().starts_with('}');
                    let at = end - usize::from(closes);
                    swaps.push((at, at, [vec![String::new()], body].concat()));
                }
                None => added.extend([vec![String::new(); 2], body].concat()),
            },
        }
        done.push((d.line, d.end));
    }
    let mut out: Vec<String> = Vec::new();
    for (from, to) in imports(&new_lines, &inside) {
        let lines = &new_lines[from..to];
        let there = old_lines.windows(lines.len()).any(|w| w == lines);
        if !there && cut.is_none_or(|c| to <= c.top) {
            out.extend(lines.iter().map(|l| (*l).to_owned()));
        }
    }
    swaps.sort_by_key(|s| (s.0, s.1));
    if swaps.windows(2).any(|w| w[1].0 < w[0].1) {
        return None;
    }
    let keep = |lines: &[&str]| lines.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    let mut last = 0;
    for (from, to, body) in swaps {
        out.extend(keep(&old_lines[last..from]));
        out.extend(body);
        last = to;
    }
    out.extend(keep(&old_lines[last..]));
    out.extend(added);
    let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
    Some(out.join(end) + end)
}

pub fn words(text: &str) -> HashSet<String> {
    const COMMON: [&str; 34] = [
        "the", "and", "for", "that", "this", "with", "from", "into", "when", "have", "has", "not",
        "are", "was", "should", "must", "file", "code", "function", "add", "fix", "make", "use",
        "return", "returns", "all", "one", "new", "each", "error", "test", "tests", "line", "self",
    ];
    let mut out = HashSet::new();
    let mut put = |w: &str| {
        let w = w.to_lowercase();
        if w.len() >= 3 && !COMMON.contains(&w.as_str()) && !w.chars().all(|c| c.is_ascii_digit()) {
            out.insert(
                w.strip_suffix('s')
                    .filter(|s| s.len() > 3 && !s.ends_with('s'))
                    .map(String::from)
                    .unwrap_or(w),
            );
        }
    };
    for word in text.split(|c: char| !c.is_alphanumeric() && c != '_') {
        put(word);
        // parseHeader and parse_header also count as parse and header.
        let mut part = String::new();
        let mut low = false;
        for c in word.chars().chain(['_']) {
            if c == '_' || (c.is_uppercase() && low) {
                put(&std::mem::take(&mut part));
            }
            if c != '_' {
                part.push(c);
            }
            low = c.is_lowercase();
        }
    }
    out
}

impl Atlas {
    pub fn scan(root: &Path, list: &[String]) -> Self {
        let mut pages = Vec::new();
        for path in list.iter().filter(|p| !secretive(p)).take(MAX_FILES) {
            let at = root.join(path);
            if fs::symlink_metadata(&at).map_or(true, |m| !m.is_file() || m.len() > MAX_FILE) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&at) else {
                continue;
            };
            if text.contains('\0') {
                continue;
            }
            pages.push(Page {
                path: path.clone(),
                symbols: symbols(&text),
                text,
            });
        }
        Self { pages }
    }

    /// Read one file again after it changed.
    pub fn refresh(&mut self, root: &Path, path: &str) {
        let text = fs::read_to_string(root.join(path)).ok();
        self.pages.retain(|p| p.path != path);
        if let Some(text) = text {
            let page = Page {
                path: path.into(),
                symbols: symbols(&text),
                text,
            };
            let at = self.pages.partition_point(|p| p.path.as_str() < path);
            self.pages.insert(at, page);
        }
    }

    pub fn page(&self, path: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.path == path)
    }

    pub fn paths(&self) -> Vec<String> {
        self.pages.iter().map(|p| p.path.clone()).collect()
    }

    /// Files of the project that a file imports, itself not among them.
    pub fn imports(&self, path: &str) -> Vec<&Page> {
        static ASKS: LazyLock<Regex> = LazyLock::new(|| {
            pattern(r"^\s*(?:from|import|use|pub use|#include|export .* from)\b|\brequire\(")
        });
        let Some(page) = self.page(path) else {
            return Vec::new();
        };
        let mut asked: HashSet<&str> = HashSet::new();
        for line in page.text.lines().filter(|l| ASKS.is_match(l)) {
            asked.extend(line.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-'));
        }
        let folder = |p: &str| {
            p.rsplit_once('/')
                .map_or(String::new(), |(d, _)| d.to_owned())
        };
        let home = folder(path);
        let wanted = |other: &&Page| {
            let name = other.path.rsplit('/').next().unwrap_or("");
            let stem = name.split('.').next().unwrap_or("");
            let theirs = folder(&other.path);
            // Another folder has to be named too, or any `utils` would do.
            other.path != path
                && !stem.is_empty()
                && asked.contains(stem)
                && (theirs == home || asked.contains(theirs.rsplit('/').next().unwrap_or("")))
        };
        self.pages.iter().filter(wanted).collect()
    }

    /// Lines outside of tests that use a name, besides its definition.
    pub fn uses(&self, name: &str, most: usize) -> Vec<String> {
        let word = pattern(&format!(r"\b{}\b", regex::escape(name)));
        let mut out = Vec::new();
        for page in self
            .pages
            .iter()
            .filter(|p| !super::tools::is_test(&p.path) && !p.symbols.is_empty())
        {
            for (at, line) in page.text.lines().enumerate() {
                let own = page
                    .symbols
                    .iter()
                    .any(|s| s.name == name && s.from == at + 1);
                let import = ["import ", "from ", "use "]
                    .iter()
                    .any(|w| line.trim_start().starts_with(w));
                if !own && !import && word.is_match(line) {
                    out.push(format!("{}:{}: {}", page.path, at + 1, line.trim()));
                    if out.len() == most {
                        return out;
                    }
                }
            }
        }
        out
    }

    /// Files most related to a text, best first.
    pub fn related(&self, text: &str) -> Vec<&Page> {
        let wanted = words(text);
        let mut scored: Vec<(usize, &Page)> = self
            .pages
            .iter()
            .map(|page| {
                if text.contains(page.path.as_str()) {
                    return (10_000, page);
                }
                let path = words(&page.path);
                let names: HashSet<String> =
                    page.symbols.iter().flat_map(|s| words(&s.name)).collect();
                let body = page.text.to_lowercase();
                let score = wanted
                    .iter()
                    .map(|w| {
                        if path.contains(w) {
                            6
                        } else if names.contains(w) {
                            5
                        } else {
                            usize::from(body.contains(w.as_str()))
                        }
                    })
                    .sum::<usize>();
                let named = page
                    .symbols
                    .iter()
                    .filter(|s| s.name.len() > 3 && text.contains(s.name.as_str()))
                    .count();
                (score + named * 12, page)
            })
            .filter(|(score, _)| *score > 0)
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.path.cmp(&b.1.path)));
        scored.into_iter().map(|(_, page)| page).collect()
    }

    /// Files and their symbols, the most related first, within `room`.
    /// `with` says which files belong on it.
    pub fn map(&self, focus: &str, room: usize, with: impl Fn(&Page) -> bool) -> String {
        let related: Vec<&str> = self
            .related(focus)
            .iter()
            .map(|p| p.path.as_str())
            .collect();
        let rest = self
            .pages
            .iter()
            .filter(|p| !related.contains(&p.path.as_str()));
        let order = related.iter().filter_map(|p| self.page(p)).chain(rest);
        let (mut out, mut left) = (String::new(), 0);
        for page in order.filter(|p| with(p)) {
            let mut line = format!("- {} ({} lines)", page.path, page.text.lines().count());
            let names: Vec<String> = page
                .symbols
                .iter()
                .filter(|s| s.kind != "value")
                .map(|s| format!("{}:{}", s.name, s.from))
                .collect();
            for (i, name) in names.iter().enumerate() {
                if line.len() + name.len() > 240 {
                    line += " …";
                    break;
                }
                line += if i == 0 { " " } else { ", " };
                line += name;
            }
            if out.len() + line.len() + 1 > room.saturating_sub(24) {
                left += 1;
                continue;
            }
            out += &line;
            out.push('\n');
        }
        if left > 0 {
            out += &format!("(and {left} more files)\n");
        }
        out
    }

    /// Definitions of a name, or lines holding a text, or the same as a
    /// pattern. Nothing found names the closest symbols instead.
    pub fn search(&self, text: &str) -> Result<String, String> {
        const MOST: usize = 12;
        let text = text.trim();
        if text.len() < 2 {
            return Err("Search for at least two characters.".into());
        }
        let mut out = Vec::new();
        for page in &self.pages {
            for s in page.symbols.iter().filter(|s| s.name == text) {
                out.push(format!(
                    "{}:{}-{} defines {}",
                    page.path, s.from, s.to, s.name
                ));
            }
        }
        let lower = text.to_lowercase();
        let mut lines = |test: &dyn Fn(&str) -> bool| {
            let mut found = 0;
            for page in &self.pages {
                for (at, line) in page
                    .text
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| l.len() < 500 && test(l))
                {
                    found += 1;
                    if found <= MOST {
                        let line: String = line.trim().chars().take(140).collect();
                        out.push(format!("{}:{}: {line}", page.path, at + 1));
                    }
                }
            }
            if found > MOST {
                out.push(format!(
                    "({} more lines. Search for something more specific.)",
                    found - MOST
                ));
            }
            found
        };
        if lines(&|l| l.contains(text)) == 0 && lines(&|l| l.to_lowercase().contains(&lower)) == 0 {
            if let Ok(re) = regex::RegexBuilder::new(text).size_limit(1 << 20).build() {
                lines(&|l| re.is_match(l));
            }
        }
        if !out.is_empty() {
            return Ok(out.join("\n"));
        }
        let mut near: Vec<(usize, &str)> = self
            .pages
            .iter()
            .flat_map(|p| &p.symbols)
            .map(|s| (distance(&s.name.to_lowercase(), &lower), s.name.as_str()))
            .filter(|(d, name)| *d <= 2 + name.len() / 5)
            .collect();
        near.sort();
        near.dedup();
        let near: Vec<&str> = near.into_iter().take(4).map(|n| n.1).collect();
        Err(if near.is_empty() {
            format!("Nothing contains {text}.")
        } else {
            format!(
                "Nothing contains {text}.\nDid you mean {}?",
                near.join(", ")
            )
        })
    }

    /// A file, or the parts of it that matter for `focus`, within `room`.
    pub fn view(
        &self,
        path: &str,
        focus: &str,
        line: Option<usize>,
        room: usize,
    ) -> Option<String> {
        let page = self.page(path)?;
        let lines: Vec<&str> = page.text.lines().collect();
        if page.text.len() <= room && line.is_none_or(|l| l <= lines.len()) {
            return Some(format!(
                "{path} (all {} lines)\n{}",
                lines.len(),
                page.text.trim_end_matches('\n')
            ));
        }
        let wanted = words(focus);
        // Keep the lines asked for, then definitions by how well they fit.
        let mut spans: Vec<(usize, usize, usize)> = Vec::new();
        if let Some(line) = line {
            let line = line.clamp(1, lines.len().max(1));
            let inner = page
                .symbols
                .iter()
                .filter(|s| (s.from..=s.to).contains(&line))
                .min_by_key(|s| s.to - s.from);
            spans.push(match inner.filter(|s| s.to - s.from < 60) {
                Some(s) => (usize::MAX, s.from, s.to),
                None => (
                    usize::MAX,
                    line.saturating_sub(5).max(1),
                    (line + 40).min(lines.len()),
                ),
            });
        }
        for s in &page.symbols {
            let score = words(&s.name).intersection(&wanted).count() * 4
                + usize::from(focus.contains(s.name.as_str())) * 8;
            if score > 0 && s.to - s.from < 200 {
                spans.push((score, s.from, s.to));
            }
        }
        spans.push((3, 1, 15.min(lines.len())));
        spans.sort_by_key(|s| std::cmp::Reverse(s.0));
        let mut keep = vec![false; lines.len() + 1];
        let mut used = 80;
        for (_, from, to) in spans {
            for n in from..=to.min(lines.len()) {
                if !keep[n] && used + lines[n - 1].len() + 1 < room {
                    keep[n] = true;
                    used += lines[n - 1].len() + 1;
                }
            }
        }
        let mut out = format!("{path} (parts of {} lines)\n", lines.len());
        let mut last = 0;
        for n in (1..=lines.len()).filter(|n| keep[*n]) {
            if n != last + 1 {
                out += &format!("[lines {}-{} not shown]\n", last + 1, n - 1);
            }
            out += lines[n - 1];
            out.push('\n');
            last = n;
        }
        if last < lines.len() {
            out += &format!("[lines {}-{} not shown]", last + 1, lines.len());
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> Atlas {
        let mk = |path: &str, text: &str| Page {
            path: path.into(),
            symbols: symbols(text),
            text: text.into(),
        };
        Atlas { pages: vec![
            mk("app/cart.py", "LIMIT = 3\n\nclass Cart:\n    def add_item(self, x):\n        self.x = x\n\n    def total(self):\n        return 1\n\ndef helper():\n    pass\n"),
            mk("src/net.rs", "pub(crate) fn open_socket(\n    a: u8,\n) -> u8 {\n    a\n}\n\nimpl Net {\n    fn close(&self) {}\n}\n"),
            mk("web/a.js", "export const load = async (x) => {\n  return x\n}\nif (x) {\n}\nfunction go() {\n}\n"),
        ] }
    }

    #[test]
    fn symbols_have_exact_ranges() {
        let a = atlas();
        let list = |i: usize| {
            a.pages[i]
                .symbols
                .iter()
                .map(|s| (s.name.as_str(), s.from, s.to))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            list(0),
            [
                ("LIMIT", 1, 1),
                ("Cart", 3, 8),
                ("add_item", 4, 5),
                ("total", 7, 8),
                ("helper", 10, 11)
            ]
        );
        assert_eq!(
            list(1),
            [("open_socket", 1, 5), ("Net", 7, 9), ("close", 8, 8)]
        );
        assert_eq!(list(2), [("load", 1, 3), ("go", 6, 7)]);
    }

    #[test]
    fn a_part_of_a_file_is_merged_into_it() {
        let py = "import os\n\nLIMIT = 3\n\n@cached\ndef a(x):\n    return 1\n\n\nclass B:\n    def m(self):\n        return 1\n\n    def n(self):\n        return 2\n\n\ndef c():\n    pass\n";
        let (got, kept) = splice(py, "import re\n\ndef a(x):\n    return 9\n").unwrap();
        assert_eq!(
            got,
            format!(
                "import re\n{}",
                py.replace(
                    "@cached\ndef a(x):\n    return 1",
                    "@cached\ndef a(x):\n    return 9"
                )
            )
        );
        assert_eq!(kept, ["LIMIT", "B", "B.m", "B.n", "c"]);
        let (got, _) = splice(py, "class B:\n    def n(self):\n        return 7\n\n    def o(self):\n        return 8\n\ndef d():\n    pass\n").unwrap();
        let want = py.replace(
            "        return 2\n",
            "        return 7\n\n    def o(self):\n        return 8\n",
        ) + "\n\ndef d():\n    pass\n";
        assert_eq!(got, want);
        assert!(
            splice(py, &py.replace("return 1", "return 5")).is_none(),
            "a whole file is taken as it is"
        );
        let one = "import os\n\ndef f():\n    return 1\n";
        assert_eq!(
            splice(one, "def f():\n    return 2\n").unwrap(),
            (one.replace('1', "2"), vec![])
        );
        assert!(splice(one, "import os\n\ndef f():\n    return 2\n").is_none());
        assert!(splice(py, "def other():\n    pass\n").is_none());
        let js = "function a() {\n  return 1;\n}\n\nclass K {\n  x() {\n    return 1;\n  }\n}\n\nmodule.exports = { a };\n";
        let (got, _) = splice(js, "function a() {\n  return 2;\n}\n").unwrap();
        assert_eq!(got, js.replacen("return 1", "return 2", 1));
    }

    #[test]
    fn a_decorator_that_was_left_out_stays() {
        let old = "import os\n\n\nclass A:\n    @property\n    def x(self):\n        return 1\n\n    @x.setter\n    def x(self, v):\n        pass\n\n    @one\n    @two\n    def y(self):\n        return 1\n";
        let go = |part: &str| splice(old, part).unwrap().0;
        assert_eq!(
            go("class A:\n    def y(self):\n        return 7\n"),
            old.replace(
                "def y(self):\n        return 1",
                "def y(self):\n        return 7"
            )
        );
        // The part's own decorators win.
        assert_eq!(
            go("class A:\n    @three\n    def y(self):\n        return 1\n"),
            old.replace("@one\n    @two", "@three")
        );
        // Two functions of one name are told apart by them.
        assert_eq!(
            go("class A:\n    @x.setter\n    def x(self, v):\n        self.v = v\n"),
            old.replace("pass", "self.v = v")
        );
        // Also where the part has every definition, or the whole class.
        let go = |old: &str, part: &str| splice(old, part).map(|new| new.0);
        let cached = "@cached(\n    1,\n)\ndef a(x):\n    return 1\n";
        let one = "class A:\n    @property\n    def x(self):\n        return 1\n";
        for old in [cached, one, &format!("import os\n\n{one}")] {
            let bare = |l: &&str| !l.contains("import");
            let part: Vec<&str> = old.lines().filter(bare).collect();
            let part = part.join("\n").replace("return 1", "return 7") + "\n";
            let part = part
                .replace("    @property\n", "")
                .replace("@cached(\n    1,\n)\n", "");
            assert_eq!(go(old, &part).unwrap(), old.replace("return 1", "return 7"));
        }
        // A reply that repeats the whole file may take one away.
        let old = format!("import os\n\n{cached}");
        assert_eq!(go(&old, "import os\n\ndef a(x):\n    return 1\n"), None);
    }

    #[test]
    fn a_string_or_an_inner_function_does_not_tear_a_function_apart() {
        let old = "import os\n\n\ndef f():\n    def one():\n        return 1\n    return one()\n\n\ndef g():\n    return 1\n";
        let part = "def f():\n    return '''\nimport this\ndef g():\n    c\n'''\n";
        let (got, kept) = splice(old, part).unwrap();
        let at = old.find("def f").unwrap()..old.find("\n\n\ndef g").unwrap() + 1;
        let mut want = old.to_owned();
        want.replace_range(at, part);
        assert_eq!((got, kept), (want, vec!["g".to_owned()]));
        let js = "function a() {\n  return 1;\n}\n\nfunction b() {\n  return 1;\n}\n";
        let part = "function a() {\n  return `\nfunction b() {\n`;\n}\n";
        let (_, rest) = js.split_once("}\n").unwrap();
        assert_eq!(splice(js, part).unwrap().0, format!("{part}{rest}"));
        // Line ends stay as they are.
        let old = old.replace('\n', "\r\n");
        let (got, _) = splice(&old, "def g():\n    return 7\n").unwrap();
        assert_eq!(
            got,
            old.replace("def g():\r\n    return 1", "def g():\r\n    return 7")
        );
    }

    #[test]
    fn search_finds_definitions_lines_patterns_and_near_names() {
        let a = atlas();
        assert!(a
            .search("total")
            .unwrap()
            .starts_with("app/cart.py:7-8 defines total"));
        assert!(a.search("SELF.X").unwrap().contains("cart.py:5"));
        assert!(a.search(r"def \w+\(\)").unwrap().contains("helper"));
        assert!(a
            .search("add_itme")
            .unwrap_err()
            .contains("Did you mean add_item?"));
        assert_eq!(a.search("zzzzzz").unwrap_err(), "Nothing contains zzzzzz.");
    }

    #[test]
    fn related_files_lead_and_long_files_show_the_relevant_part() {
        let mut a = atlas();
        assert_eq!(a.related("the cart total is wrong")[0].path, "app/cart.py");
        assert!(a
            .map("open a socket", 200, |_| true)
            .starts_with("- src/net.rs"));
        assert!(a.map("", 90, |_| true).contains("more files"));
        let long: String = (0..400)
            .map(|i| format!("def f{i}():\n    return {i}\n\n"))
            .collect();
        a.pages.push(Page {
            path: "long.py".into(),
            symbols: symbols(&long),
            text: long,
        });
        let view = a.view("long.py", "fix f300", None, 1500).unwrap();
        assert!(
            view.contains("def f300():\n    return 300")
                && view.contains("not shown")
                && view.len() < 1700
        );
        let at = a.view("long.py", "", Some(601), 1500).unwrap();
        assert!(at.contains("def f200()"), "{at}");
        assert!(a
            .view("app/cart.py", "", None, 1500)
            .unwrap()
            .contains("all 11 lines"));
    }

    #[test]
    fn a_file_leads_to_what_it_imports() {
        let mk = |path: &str, text: &str| Page {
            path: path.into(),
            text: text.into(),
            symbols: symbols(text),
        };
        let a = Atlas {
            pages: vec![
                mk("app/lexer.py", "def tokenize(s):\n    return s\n"),
                mk("app/parser.py", "from app.lexer import tokenize\n\ndef parse(s):\n    return tokenize(s)  # not table\n"),
                mk("app/table.py", "from .parser import parse\nimport os\n"),
                mk("other/lexer.py", "def tokenize(s):\n    return s\n"),
                mk("web/src/cart.js", "const { price } = require('./price');\n"),
                mk("web/src/price.js", "function price() {\n}\n"),
            ],
        };
        let of = |p: &str| -> Vec<&str> { a.imports(p).iter().map(|p| p.path.as_str()).collect() };
        assert_eq!(of("app/parser.py"), ["app/lexer.py"]);
        assert_eq!(of("app/table.py"), ["app/parser.py"]);
        assert_eq!(of("web/src/cart.js"), ["web/src/price.js"]);
        assert!(of("app/lexer.py").is_empty() && of("gone.py").is_empty());
    }
}
