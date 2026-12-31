//! A forgotten import costs a small model a whole turn. When a check fails
//! because a name is not defined, and there is one place it can come from,
//! the harness adds the import itself.
use super::{
    atlas::{Atlas, Page},
    pattern, tools,
};
use regex::Regex;
use std::sync::LazyLock;

/// Names of Python's library that mean one thing wherever they are used.
const LIBRARY: [(&str, &[&str]); 16] = [
    (
        "collections",
        &[
            "ChainMap",
            "Counter",
            "OrderedDict",
            "defaultdict",
            "deque",
            "namedtuple",
        ],
    ),
    ("contextlib", &["contextmanager", "suppress"]),
    ("copy", &["deepcopy"]),
    ("dataclasses", &["asdict", "dataclass"]),
    ("datetime", &["timedelta", "timezone"]),
    ("decimal", &["Decimal", "ROUND_HALF_EVEN", "ROUND_HALF_UP"]),
    ("enum", &["Enum", "IntEnum"]),
    ("fractions", &["Fraction"]),
    (
        "functools",
        &[
            "cmp_to_key",
            "lru_cache",
            "partial",
            "reduce",
            "total_ordering",
            "wraps",
        ],
    ),
    ("heapq", &["heapify", "heappop", "heappush"]),
    (
        "itertools",
        &["accumulate", "groupby", "islice", "zip_longest"],
    ),
    ("json", &["JSONDecodeError"]),
    ("pathlib", &["Path"]),
    ("tempfile", &["TemporaryDirectory"]),
    ("types", &["SimpleNamespace"]),
    (
        "typing",
        &["Any", "Callable", "Dict", "Iterable", "List", "Optional"],
    ),
];
const MODULES: [&str; 26] = [
    "bisect",
    "collections",
    "copy",
    "csv",
    "datetime",
    "functools",
    "hashlib",
    "heapq",
    "io",
    "itertools",
    "json",
    "math",
    "operator",
    "os",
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
    "threading",
    "time",
];
const NODE: [&str; 8] = [
    "assert", "crypto", "events", "fs", "os", "path", "readline", "util",
];

/// The names a check could not find.
pub fn missing(log: &str) -> Vec<String> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"NameError: name '(\w+)' is not defined|ReferenceError: ([\w$]+) is not defined")
    });
    let mut out: Vec<String> = Vec::new();
    for c in NAME.captures_iter(log) {
        let name = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        if !out.iter().any(|n| n == name) {
            out.push(name.into());
        }
    }
    out
}

/// The import that brings a name into a file, and the file with it.
pub fn import(atlas: &Atlas, path: &str, name: &str) -> Option<(String, String)> {
    let page = atlas.page(path)?;
    let word = pattern(&format!(r"\b{}\b", regex::escape(name)));
    // In a file that binds the name somewhere, an import could hide a mistake.
    let bound = pattern(&format!(
        r"(?m)^\s*(?:def|class|function|const|let|var|import|from|for)\b.*\b{0}\b|^\s*{0}\s*(?::[^=]+)?=[^=]",
        regex::escape(name)
    ));
    let ending = path.rsplit_once('.').map_or("", |(_, e)| e);
    let python = ending == "py";
    if !(python || matches!(ending, "js" | "mjs" | "cjs"))
        || !word.is_match(&page.text)
        || bound.is_match(&page.text)
    {
        return None;
    }
    let mut homes = atlas.pages.iter().filter(|p| {
        p.path != path
            && !tools::is_test(&p.path)
            && p.path.ends_with(".py") == python
            && p.symbols.iter().any(|s| s.name == name && top(p, s.from))
    });
    let home = homes.next();
    if homes.next().is_some() || home.is_some_and(|h| reaches(atlas, h, path)) {
        return None;
    }
    let line = match home {
        Some(home) if python => {
            let module = home.path.strip_suffix(".py")?.replace('/', ".");
            let module = module.strip_suffix(".__init__").unwrap_or(&module);
            format!("from {module} import {name}")
        }
        Some(home) => {
            let spot = beside(path, &home.path);
            let shared = page.text.contains("require(") || page.text.contains("module.exports");
            let given = pattern(&format!(
                r"(?s)\bexports\b[^;]*\b{0}\b|(?m)^\s*export\b.*\b{0}\b",
                regex::escape(name)
            ));
            if !given.is_match(&home.text) {
                return None;
            }
            if shared {
                format!("const {{ {name} }} = require('{spot}');")
            } else {
                format!("import {{ {name} }} from '{spot}';")
            }
        }
        None if python => {
            let of = LIBRARY.iter().find(|(_, names)| names.contains(&name));
            match of {
                Some((module, _)) => format!("from {module} import {name}"),
                None if MODULES.contains(&name) => format!("import {name}"),
                None => return None,
            }
        }
        None if NODE.contains(&name) => {
            if page.text.contains("import ") && !page.text.contains("require(") {
                format!("import {name} from '{name}';")
            } else {
                format!("const {name} = require('{name}');")
            }
        }
        None => return None,
    };
    Some((line.clone(), insert(&page.text, &line)))
}

/// Whether a line is the start of a definition outside of any other.
fn top(page: &Page, line: usize) -> bool {
    page.text
        .lines()
        .nth(line.saturating_sub(1))
        .is_some_and(|l| !l.starts_with([' ', '\t']))
}

/// Whether one file leads to another through its imports.
fn reaches(atlas: &Atlas, from: &Page, to: &str) -> bool {
    let mut seen = vec![from.path.as_str()];
    let mut at = 0;
    while at < seen.len() {
        for page in atlas.imports(seen[at]) {
            if page.path == to {
                return true;
            }
            if !seen.contains(&page.path.as_str()) {
                seen.push(&page.path);
            }
        }
        at += 1;
    }
    false
}

/// The way from one file to another: `./price`, `../lib/price`.
fn beside(from: &str, to: &str) -> String {
    let mut base: Vec<&str> = from.split('/').collect();
    base.pop();
    let mut goal: Vec<&str> = to.split('/').collect();
    while !base.is_empty() && goal.len() > 1 && base[0] == goal[0] {
        base.remove(0);
        goal.remove(0);
    }
    let up = if base.is_empty() {
        "./".to_owned()
    } else {
        "../".repeat(base.len())
    };
    up + &goal.join("/")
}

/// Put an import after the ones at the top, or after what must stay first.
fn insert(text: &str, line: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let (mut at, mut i) = (0, 0);
    while i < lines.len() {
        let l = lines[i];
        let bare = l.trim_start_matches(['r', 'u']);
        if let Some(quote) = ["\"\"\"", "'''"].into_iter().find(|q| bare.starts_with(q)) {
            if bare.matches(quote).count() < 2 {
                i += 1;
                while i < lines.len() && !lines[i].contains(quote) {
                    i += 1;
                }
            }
            at = i + 1;
        } else if l.starts_with("/*") {
            while i < lines.len() && !lines[i].contains("*/") {
                i += 1;
            }
            at = i + 1;
        } else if l.starts_with("import ")
            || l.starts_with("from ")
            || l.contains("require(") && l.starts_with(['c', 'l', 'v'])
            || l.starts_with("'use strict'")
            || l.starts_with("\"use strict\"")
        {
            // An import may run over several lines.
            let (open, close) = if l.contains('(') && !l.contains(')') {
                (true, ')')
            } else {
                (l.contains('{') && !l.contains('}'), '}')
            };
            while open && i + 1 < lines.len() && !lines[i].contains(close) {
                i += 1;
            }
            at = i + 1;
        } else if !(l.trim().is_empty() || l.starts_with(['#']) || l.starts_with("//")) {
            break;
        }
        i += 1;
    }
    let at = at.min(lines.len());
    let mut out: Vec<&str> = lines[..at].to_vec();
    out.push(line);
    out.extend(&lines[at..]);
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas(files: &[(&str, &str)]) -> Atlas {
        Atlas {
            pages: files
                .iter()
                .map(|(path, text)| Page {
                    path: (*path).into(),
                    text: (*text).into(),
                    symbols: super::super::atlas::symbols(text),
                })
                .collect(),
        }
    }

    #[test]
    fn a_forgotten_import_has_one_home_or_none() {
        assert_eq!(
            missing("NameError: name 'deque' is not defined. Did you forget?\nReferenceError: price is not defined\nNameError: name 'deque' is not defined"),
            ["deque", "price"]
        );
        let a = atlas(&[
            ("app/lexer.py", "class LexError(Exception):\n    pass\n"),
            ("app/parser.py", "\"\"\"Reads\ntext.\"\"\"\nimport os\nfrom app.lexer import (\n    tokenize,\n)\n\n\ndef parse(s):\n    raise LexError(deque(s))\n"),
            ("app/a.py", "from app.b import two\n\n\ndef one():\n    return two()\n"),
            ("app/b.py", "def two():\n    return one()\n"),
            ("x/same.py", "def load():\n    pass\n"),
            ("y/same.py", "def load():\n    pass\n"),
            ("app/use.py", "def go():\n    return load(helper, max)\n"),
            ("app/own.py", "def go(Path):\n    return Path\n"),
        ]);
        let (line, text) = import(&a, "app/parser.py", "deque").unwrap();
        assert_eq!(line, "from collections import deque");
        assert!(
            text.contains("    tokenize,\n)\nfrom collections import deque\n\n\ndef parse"),
            "{text}"
        );
        assert_eq!(
            import(&a, "app/parser.py", "LexError").unwrap().0,
            "from app.lexer import LexError"
        );
        // Would close a circle, has two homes, has none, is bound, is not used.
        for (path, name) in [
            ("app/b.py", "one"),
            ("app/use.py", "load"),
            ("app/use.py", "helper"),
            ("app/own.py", "Path"),
            ("app/use.py", "deque"),
        ] {
            assert!(import(&a, path, name).is_none(), "{path} {name}");
        }
    }

    #[test]
    fn a_script_asks_for_it_in_its_own_way() {
        let a = atlas(&[
            ("src/price.js", "function price(x) {\n  return x;\n}\n\nfunction hidden() {\n}\n\nmodule.exports = { price };\n"),
            ("src/ui/cart.js", "'use strict';\nconst fs = require('fs');\n\nfunction total() {\n  return price(hidden(path));\n}\n"),
            ("web/tax.mjs", "export function tax() {\n}\n"),
            ("web/bill.mjs", "export function bill() {\n  return tax();\n}\n"),
        ]);
        let (line, text) = import(&a, "src/ui/cart.js", "price").unwrap();
        assert_eq!(line, "const { price } = require('../price.js');");
        assert!(text.starts_with("'use strict';\nconst fs = require('fs');\nconst { price }"));
        assert!(
            import(&a, "src/ui/cart.js", "hidden").is_none(),
            "not given away"
        );
        assert_eq!(
            import(&a, "src/ui/cart.js", "path").unwrap().0,
            "const path = require('path');"
        );
        assert_eq!(
            import(&a, "web/bill.mjs", "tax").unwrap().0,
            "import { tax } from './tax.mjs';"
        );
    }
}
