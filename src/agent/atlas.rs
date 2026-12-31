//! Find code exactly: a map of files and symbols, literal search and whole
//! definitions with their line ranges. No embeddings, no index on disk.
use super::{format::distance, pattern, space::secretive};
use regex::Regex;
use std::{collections::HashSet, fs, path::Path, sync::LazyLock};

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
                r"^\s*(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?(?:\([^)]*\)|[A-Za-z_$][\w$]*)\s*=>",
            ),
        ),
        (
            "fn",
            pattern(
                r"^\s*(?:(?:public|private|protected|static|final|virtual|inline|extern|unsigned|const)\s+)*[A-Za-z_][\w:<>,\[\]]*[\s*&]+([A-Za-z_]\w*)\s*\([^;=]*\)\s*(?:const\s*)?(?:throws\s+[\w, ]+)?\{\s*$",
            ),
        ),
        // A method inside a JavaScript class or object.
        (
            "fn",
            pattern(
                r"^\s+(?:static\s+)?(?:async\s+)?(?:\*\s*)?([A-Za-z_$#][\w$]*)\s*\([^;>]*\)\s*\{\s*$",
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
    while top > 0
        && ["@", "#["]
            .iter()
            .any(|c| lines[top - 1].trim_start().starts_with(c))
    {
        top -= 1;
    }
    top
}

/// Fit a text that holds only some of a file's definitions into the file:
/// those are replaced, new ones added, and all else stays. Returns the whole
/// file and the names that were kept, or nothing when no definition is missing.
pub fn splice(old: &str, part: &str) -> Option<(String, Vec<String>)> {
    let path = |list: &[Symbol], at: usize| -> String {
        let s = &list[at];
        let outer = list
            .iter()
            .filter(|o| o.kind != "value" && o.from < s.from && s.to <= o.to);
        outer
            .map(|o| format!("{}.", o.name))
            .chain([s.name.clone()])
            .collect()
    };
    let (was, now) = (symbols(old), symbols(part));
    let names = |list: &[Symbol]| (0..list.len()).map(|i| path(list, i)).collect::<Vec<_>>();
    let (was_names, now_names) = (names(&was), names(&now));
    let lost: Vec<String> = was_names
        .iter()
        .filter(|n| !now_names.contains(n))
        .cloned()
        .collect();
    // Imports and other lines outside of definitions tell a whole file from
    // functions alone.
    let loose = |text: &str, list: &[Symbol]| -> Vec<String> {
        let inside = |n: usize| list.iter().any(|s| (s.from..=s.to).contains(&n));
        let lines = text.lines().enumerate().filter(|(n, l)| {
            !inside(n + 1) && !l.trim().is_empty() && !l.starts_with(['#', '/', '@'])
        });
        lines.map(|(_, l)| l.trim().to_owned()).collect()
    };
    let (outside, given) = (loose(old, &was), loose(part, &now));
    let bare = !outside.is_empty() && !outside.iter().any(|l| given.contains(l));
    if lost.is_empty() && !bare || !now_names.iter().any(|n| was_names.contains(n)) {
        return None;
    }
    let (old_lines, new_lines): (Vec<&str>, Vec<&str>) =
        (old.lines().collect(), part.lines().collect());
    let whole = |at: usize| {
        !lost
            .iter()
            .any(|l| l.starts_with(&format!("{}.", now_names[at])))
    };
    let mut swaps: Vec<(usize, usize, Vec<&str>)> = Vec::new();
    let mut added: Vec<&str> = Vec::new();
    let mut done: Vec<(usize, usize)> = Vec::new();
    for (at, s) in now.iter().enumerate() {
        if done.iter().any(|(a, b)| *a <= s.from && s.to <= *b) {
            continue;
        }
        let body = &new_lines[top(&new_lines, s.from)..s.to];
        match was_names.iter().position(|n| *n == now_names[at]) {
            // A class with methods left out is merged method by method.
            Some(_) if !whole(at) => continue,
            Some(i) => swaps.push((top(&old_lines, was[i].from), was[i].to, body.to_vec())),
            None if now_names[at].contains('.') => {
                let owner = now_names[at].rsplit_once('.')?.0;
                let end = was[was_names.iter().position(|n| n == owner)?].to;
                let closes = old_lines[end - 1].trim_start().starts_with('}');
                let at = end - usize::from(closes);
                swaps.push((at, at, [&[""], body].concat()));
            }
            None => added.extend([&["", ""], body].concat()),
        }
        done.push((s.from, s.to));
    }
    let import = |l: &&&str| {
        ["import ", "from ", "use ", "const { ", "#include"]
            .iter()
            .any(|w| l.starts_with(w))
    };
    let mut out: Vec<&str> = new_lines
        .iter()
        .filter(import)
        .filter(|l| !old_lines.contains(l))
        .copied()
        .collect();
    swaps.sort_by_key(|s| (s.0, s.1));
    if swaps.windows(2).any(|w| w[1].0 < w[0].1) {
        return None;
    }
    let mut last = 0;
    for (from, to, body) in swaps {
        out.extend(&old_lines[last..from]);
        out.extend(body);
        last = to;
    }
    out.extend(&old_lines[last..]);
    out.extend(added);
    Some((out.join("\n") + "\n", lost))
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
                    "def a(x):\n    return 9"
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
