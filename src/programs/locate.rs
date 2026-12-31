//! Find the program in a prompt and name its language. The program may be
//! fenced or not, with words before it, after it or on both sides. Whatever
//! is not program is handed on as the request.
use super::plain;

pub(super) struct Found {
    pub(super) lang: &'static str,
    /// The words around the program in reading order, in plain ASCII.
    pub(super) prose: String,
    /// The program. Lettered candidates for a gap follow it as `X) text`
    /// lines, with the gap written as `___`.
    pub(super) code: String,
}

/// One candidate line: `A) x`, `(a) x`, `B. x`, `[c] x`, `D: x`, `2) x`.
fn option(line: &str) -> Option<(&str, &str)> {
    let c = re!(
        r"^\s*(?:[-*]\s+)?(?:\(([A-Za-z0-9])\)|\[([A-Za-z0-9])\]|(?:(?:[Oo]ption|[Cc]hoice)\s+)?([A-Za-z0-9])[.):\]])[ \t]+(\S.*?)\s*$"
    )
    .captures(line)?;
    let label = c.get(1).or(c.get(2)).or(c.get(3))?.as_str();
    Some((label, c.get(4)?.as_str()))
}

/// A closing run of candidate lines with distinct labels, as line numbers.
/// Only words may follow it.
fn candidates(lines: &[&str]) -> Option<(usize, usize)> {
    let mut end = lines.len();
    // Skip the request that may follow the candidates.
    while end > 0 && option(lines[end - 1]).is_none() {
        let line = lines[end - 1].trim();
        if !line.is_empty() && !wordy(line) && !aside(line, lines) {
            return None;
        }
        end -= 1;
    }
    let mut start = end;
    let mut labels = Vec::new();
    while start > 0 {
        let line = lines[start - 1];
        match option(line) {
            Some((label, _)) if !labels.contains(&label) => labels.push(label),
            // A blank line may separate two candidates.
            None if line.trim().is_empty() && start > 1 && option(lines[start - 2]).is_some() => (),
            _ => break,
        }
        start -= 1;
    }
    (labels.len() >= 2).then_some((start, end))
}

/// Other ways of marking a gap, rewritten as `___`. `None` when the
/// program marks no gap or marks it in two different ways.
fn gap(code: &str, js: bool) -> Option<String> {
    let marks = [
        re!(r"_{2,}"),
        // `a ?? b` is an operator in JavaScript.
        if js { re!(r"\?{3,}") } else { re!(r"\?{2,}") },
        re!(
            r"<\s*(?i:blank|fill|gap|hole|missing|todo|your\s+code|expr|expression|condition|\.\.\.)[\w ]*>"
        ),
        re!(r"(?i:\[\s*blank\s*\]|\{\{\s*\w*\s*\}\})"),
        re!(r"/\*\s*(?:\?+|(?i:blank|fill\w*|gap|todo|\.\.\.))\s*\*/"),
        re!(r"\b(?:BLANK|FILL_?(?:ME|IN)?|GAP|HOLE|TODO|XXX+)\b"),
    ];
    let mut found = None;
    for mark in marks {
        // What an earlier mark took in is gone before the next one looks.
        let text = found.as_deref().unwrap_or(code);
        if mark.is_match(text) {
            if found.is_some() {
                return None;
            }
            found = Some(mark.replace_all(text, "___").into_owned());
        }
    }
    found
}

/// Words rather than program text: a run of plain words, or a line that
/// ends as a sentence does.
fn wordy(line: &str) -> bool {
    let line = line.trim();
    let mut run = 0;
    for word in line.split(' ') {
        let bare = word.trim_matches(|c: char| ",.;:?!\"'()".contains(c));
        if !bare.is_empty()
            && bare
                .chars()
                .all(|c| c.is_alphabetic() || c == '\'' || c == '-')
        {
            run += 1;
            if run >= 3 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    let end = line.trim_end_matches(['"', '\'', ')', '*', '_']);
    end.ends_with(['.', '?', '!', ':']) && line.chars().any(char::is_alphabetic)
}

/// A short remark on a line of its own, such as "(python 3)" or "Thanks".
/// It has no mark that a statement needs, and a lone word on it occurs
/// nowhere else.
fn aside(line: &str, lines: &[&str]) -> bool {
    let line = line.trim();
    if line.is_empty()
        || !re!(r"^[\w ,.'()/+-]+$").is_match(line)
        || re!(r"\w\(|\w\.\w|_").is_match(line)
    {
        return false;
    }
    let words = re!(r"[A-Za-z][\w']*")
        .find_iter(line)
        .map(|m| m.as_str())
        .collect::<Vec<_>>();
    match words.as_slice() {
        [] => false,
        [one] => {
            !matches!(
                *one,
                "break"
                    | "continue"
                    | "pass"
                    | "return"
                    | "print"
                    | "else"
                    | "try"
                    | "do"
                    | "debugger"
            ) && lines.iter().filter(|l| l.contains(one)).count() == 1
        }
        // Two words side by side make no statement, unless one is a keyword.
        words => {
            re!(r"[A-Za-z][\w']* +[A-Za-z0-9]").is_match(line)
                && !words.iter().any(|w| {
                    PY_WORDS.contains(w)
                        && !matches!(
                            *w,
                            "for" | "in" | "is" | "as" | "with" | "and" | "or" | "not" | "if"
                        )
                        || JS_WORDS.contains(w)
                            && !matches!(
                                *w,
                                "for" | "in" | "of" | "as" | "with" | "if" | "get" | "set" | "this"
                            )
                        || matches!(*w, "print" | "exec")
                })
        }
    }
}

/// What a tokenizer carries from one line to the next.
#[derive(Clone, Default)]
struct Scan {
    depth: usize,
    /// An open multi-line string or template, by its closing mark.
    quote: Option<&'static str>,
    comment: bool,
    /// The line before ended in a backslash.
    joined: bool,
}

impl Scan {
    fn inside(&self) -> bool {
        self.depth > 0 || self.quote.is_some() || self.comment || self.joined
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Start,
    /// A name, a number or a string.
    Operand,
    Keyword,
    Open,
    Close(u8),
    Op(u8),
}

const PY_WORDS: [&str; 34] = [
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
    "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "match",
    "case",
];
/// Python words that only open a statement.
const PY_OPENERS: [&str; 19] = [
    "def", "class", "for", "while", "try", "except", "finally", "with", "elif", "import", "return",
    "break", "continue", "pass", "raise", "del", "global", "nonlocal", "assert",
];
/// Words that stand between two values and so neither open nor close a line.
const BETWEEN: [&str; 7] = ["and", "or", "in", "is", "as", "of", "instanceof"];
const JS_WORDS: [&str; 46] = [
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "finally",
    "for",
    "from",
    "function",
    "get",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "of",
    "return",
    "set",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "yield",
    "as",
    "null",
    "true",
    "false",
    "undefined",
    "with",
    "debugger",
];

/// Whether a line reads as program text. Two names side by side, a
/// character the language lacks or a closing full stop make it words. A
/// line inside an open bracket or string is program text whatever it holds.
fn program(line: &str, js: bool, scan: &mut Scan) -> bool {
    let inside = scan.inside();
    let mut next = scan.clone();
    next.joined = false;
    let sound = tokens(line, js, &mut next, inside);
    if sound || inside {
        if sound {
            *scan = next;
        }
        return true;
    }
    false
}

fn tokens(line: &str, js: bool, scan: &mut Scan, inside: bool) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut prev = Tok::Start;
    let mut first = "";
    let mut operands = 0;
    let mut colon = false;
    let mut brackets = false;
    // Whether the token before this one was a string.
    let mut text = false;
    let mut last = "";
    if let Some(close) = scan.quote {
        match line.find(close) {
            Some(at) => {
                scan.quote = None;
                i = at + close.len();
                prev = Tok::Operand;
            }
            None => return true,
        }
    }
    if scan.comment {
        match line.find("*/") {
            Some(at) => {
                scan.comment = false;
                i = at + 2;
            }
            None => return true,
        }
    }
    while i < bytes.len() {
        let b = bytes[i];
        let rest = &line[i..];
        if b == b' ' || b == b'\t' || b == b'\r' {
            i += 1;
            continue;
        }
        let mut string = false;
        if !js && b == b'#' || js && rest.starts_with("//") {
            break;
        }
        if js && rest.starts_with("/*") {
            match rest[2..].find("*/") {
                Some(at) => i += at + 4,
                None => {
                    scan.comment = true;
                    return true;
                }
            }
            continue;
        }
        let token = if b == b'\'' || b == b'"' || js && b == b'`' {
            let triple = !js && (rest.starts_with("'''") || rest.starts_with("\"\"\""));
            let close: &'static str = match (b, triple) {
                (b'\'', true) => "'''",
                (b'"', true) => "\"\"\"",
                (b'\'', false) => "'",
                (b'"', false) => "\"",
                _ => "`",
            };
            let mut j = i + close.len();
            loop {
                match bytes.get(j) {
                    None if triple || b == b'`' => {
                        scan.quote = Some(close);
                        return true;
                    }
                    None => return false,
                    Some(b'\\') => j += 2,
                    Some(_) if bytes[j..].starts_with(close.as_bytes()) => break,
                    Some(_) => j += 1,
                }
            }
            i = j + close.len();
            // Python joins neighbouring strings. Nothing else may sit
            // right before one.
            if prev == Tok::Operand && (js || !text) {
                return false;
            }
            string = true;
            Tok::Operand
        } else if b.is_ascii_digit() {
            while let Some(c) = bytes.get(i) {
                let sign = matches!(c, b'+' | b'-')
                    && matches!(bytes[i - 1], b'e' | b'E')
                    && !line[..i].contains(['x', 'X']);
                if !(c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.') || sign) {
                    break;
                }
                i += 1;
            }
            Tok::Operand
        } else if b.is_ascii_alphabetic()
            || b == b'_'
            || b >= 0x80
            || js && (b == b'$' || b == b'#')
        {
            let start = i;
            i += 1;
            while let Some(c) = bytes.get(i) {
                if !(c.is_ascii_alphanumeric() || *c == b'_' || *c >= 0x80 || js && *c == b'$') {
                    break;
                }
                i += 1;
            }
            let word = &line[start..i];
            if word == "#" || word.chars().any(|c| !c.is_ascii() && !c.is_alphanumeric()) {
                return false;
            }
            // A string prefix belongs to the string that follows it.
            if !js
                && word.len() <= 2
                && word.bytes().all(|c| b"rRbBfFuU".contains(&c))
                && matches!(bytes.get(i), Some(b'\'' | b'"'))
            {
                continue;
            }
            if first.is_empty() && prev == Tok::Start {
                first = word;
            }
            let words: &[&str] = if js { &JS_WORDS } else { &PY_WORDS };
            if words.contains(&word) && !matches!(prev, Tok::Op(b'.')) {
                let opens = matches!(prev, Tok::Start | Tok::Op(b':' | b';'));
                let after = line[i..].trim_start();
                // A word that opens a statement cannot stand in the middle
                // of one, and a loop or test in JavaScript needs its bracket.
                let misplaced = if js {
                    matches!(word, "for" | "while" | "if" | "switch" | "catch")
                        && !(after.starts_with('(') || after.starts_with("await"))
                } else {
                    scan.depth == 0
                        && PY_OPENERS.contains(&word)
                        && !opens
                        && !(word == "import" && first == "from")
                        && !(last == "async" && matches!(word, "def" | "for" | "with"))
                };
                if misplaced || BETWEEN.contains(&word) && prev == Tok::Start && !inside {
                    return false;
                }
                last = word;
                Tok::Keyword
            } else {
                last = word;
                Tok::Operand
            }
        } else if matches!(b, b'(' | b'[' | b'{') {
            scan.depth += 1;
            brackets = true;
            i += 1;
            Tok::Open
        } else if matches!(b, b')' | b']' | b'}') {
            let Some(depth) = scan.depth.checked_sub(1) else {
                return false;
            };
            scan.depth = depth;
            i += 1;
            Tok::Close(b)
        } else if js && b == b'/' && !matches!(prev, Tok::Operand | Tok::Close(_)) {
            // A regular expression, where a division cannot stand.
            let mut j = i + 1;
            let mut class = false;
            loop {
                match bytes.get(j) {
                    None => return false,
                    Some(b'\\') => j += 1,
                    Some(b'[') => class = true,
                    Some(b']') => class = false,
                    Some(b'/') if !class => break,
                    _ => (),
                }
                j += 1;
            }
            i = j + 1;
            while bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
                i += 1;
            }
            Tok::Operand
        } else {
            let known = if js {
                b"+-*/%&|^~<>=!?.,:;".contains(&b)
            } else {
                b"+-*/%@&|^~<>=.,:;".contains(&b) || b == b'!' && bytes.get(i + 1) == Some(&b'=')
            };
            if b == b'\\' && !js && rest.trim_end() == "\\" {
                scan.joined = true;
                return true;
            }
            if !known {
                return false;
            }
            if b == b':' && scan.depth == 0 {
                colon = true;
            }
            i += 1;
            if b == b'!' && !js {
                i += 1;
            }
            Tok::Op(b)
        };
        if token == Tok::Operand {
            operands += 1;
            let after_close = match prev {
                Tok::Close(b']') => true,
                Tok::Close(_) => !js,
                _ => false,
            };
            if after_close {
                return false;
            }
            // Two names side by side are words, not a statement.
            if prev == Tok::Operand && !string {
                return false;
            }
        }
        if token == Tok::Keyword {
            operands += 1;
        }
        text = string;
        prev = token;
    }
    if inside {
        return true;
    }
    if operands == 0 {
        // Brackets alone close a statement, and a comment is harmless.
        // Dashes or dots alone are neither.
        return brackets || prev == Tok::Start && !line.trim().is_empty();
    }
    if matches!(prev, Tok::Op(b'.'))
        || js && matches!(prev, Tok::Op(b'?' | b'!'))
        || prev == Tok::Keyword && BETWEEN.contains(&last)
    {
        return false;
    }
    // A Python statement that opens a block says so with a colon.
    if !js
        && scan.depth == 0
        && matches!(
            first,
            "def"
                | "class"
                | "if"
                | "elif"
                | "else"
                | "for"
                | "while"
                | "try"
                | "except"
                | "finally"
                | "with"
        )
        && !colon
    {
        return false;
    }
    true
}

/// The last statement of a program when it is a bare expression, with
/// the text before it.
pub(super) fn closing(code: &str, js: bool) -> Option<(&str, &str)> {
    let mut scan = Scan::default();
    let (mut start, mut offset) = (None, 0);
    for line in code.split('\n') {
        let carried = line.starts_with([
            ' ', '\t', '.', ')', ']', '}', '?', ':', '+', '-', '*', '/', '&', '|', ',', '#', '=',
        ]);
        if !scan.inside() && !line.is_empty() && !carried {
            start = Some(offset);
        }
        program(line, js, &mut scan);
        offset += line.len() + 1;
    }
    let (before, last) = code.split_at(start?);
    let last = last.trim().trim_end_matches(';').trim_end();
    let word = re!(r"^[A-Za-z_$][\w$]*")
        .find(last)
        .map_or("", |m| m.as_str());
    let values = [
        "not",
        "lambda",
        "await",
        "new",
        "typeof",
        "void",
        "this",
        "null",
        "true",
        "false",
        "undefined",
    ];
    let words: &[&str] = if js { &JS_WORDS } else { &PY_WORDS };
    if words.contains(&word) && !values.contains(&word)
        || last.starts_with("print(")
        || last.starts_with("console.")
        || last.is_empty()
    {
        return None;
    }
    // An assignment at the top level is a statement, not a value.
    let (mut depth, mut quote) = (0i32, None);
    let bytes = last.as_bytes();
    for (i, b) in bytes.iter().enumerate() {
        match (quote, b) {
            (Some(q), b) if *b == q => quote = None,
            (Some(_), _) => (),
            (None, b'\'' | b'"' | b'`') => quote = Some(*b),
            (None, b'(' | b'[' | b'{') => depth += 1,
            (None, b')' | b']' | b'}') => depth -= 1,
            (None, b'=') if depth == 0 => {
                let before = i.checked_sub(1).map(|j| bytes[j]);
                let after = bytes.get(i + 1);
                if !matches!(before, Some(b'=' | b'!' | b'<' | b'>'))
                    && !matches!(after, Some(b'=' | b'>'))
                {
                    return None;
                }
            }
            _ => (),
        }
    }
    Some((before, last))
}

/// The lines of an unfenced Python or JavaScript program, as a range.
/// Every other line must read as words.
fn block(lines: &[&str], js: bool) -> Option<(usize, usize)> {
    let mut scan = Scan::default();
    let (mut first, mut last) = (None, 0);
    for (i, line) in lines.iter().enumerate() {
        // A ruled line separates as a blank one does. A gap is no such line.
        let ruled = line.trim() != "___" && line.trim().chars().all(|c| "-=*_~".contains(c));
        if ruled && !scan.inside() {
            continue;
        }
        if !scan.inside() && aside(line, lines) {
            continue;
        }
        if program(line, js, &mut scan) {
            // A second run of program lines after words leaves two programs.
            if first.is_some() && lines[last + 1..i].iter().any(|l| !l.trim().is_empty()) {
                return None;
            }
            first.get_or_insert(i);
            last = i;
        } else if !wordy(line) {
            return None;
        }
    }
    (!scan.inside()).then_some((first?, last + 1))
}

fn statement() -> &'static crate::harness::pattern::Regex {
    re!(r"(?xi)^\s*(?:
          CREATE\s+(?:TEMP(?:ORARY)?\s+)?(?:UNIQUE\s+)?(?:TABLE|VIEW|INDEX)\b
        | INSERT\s+(?:OR\s+\w+\s+)?INTO\b | REPLACE\s+INTO\b | UPDATE\s+\w+\s+SET\b | DELETE\s+FROM\b
        | WITH\s+(?:RECURSIVE\s+)?[A-Za-z_]\w*\s*(?:\(|AS\s*\() | SELECT\b | VALUES\s*\(
        | DROP\s+(?:TABLE|VIEW|INDEX)\b | ALTER\s+TABLE\b | PRAGMA\b | BEGIN\b | COMMIT\b )")
}

/// A word that carries an SQL statement on.
fn clause() -> &'static crate::harness::pattern::Regex {
    re!(
        r"(?i)\b(?:SELECT|FROM|WHERE|GROUP|ORDER|LIMIT|OFFSET|HAVING|UNION|EXCEPT|INTERSECT|JOIN|ON|AND|OR|VALUES|WITH|BY|AS|ASC|DESC|CASE|END|RETURNING|WINDOW)\b"
    )
}

/// The lines of an unfenced SQL script, as a range. Statements run from an
/// opening keyword to their semicolon. A last statement without one runs
/// while its lines read as clauses.
fn script(lines: &[&str]) -> Option<(usize, usize)> {
    let clause = re!(
        r"(?xi)^\s*(?:FROM|WHERE|GROUP\s+BY|ORDER\s+BY|HAVING|LIMIT|OFFSET|UNION|INTERSECT|EXCEPT
        |(?:(?:LEFT|RIGHT|FULL|INNER|CROSS|NATURAL)\s+)*(?:OUTER\s+)?JOIN|ON|AND|OR|SELECT|WINDOW|VALUES|WHEN|THEN
        |ELSE|END|USING|SET|RETURNING|PARTITION|OVER)\b|^\s*[),|]"
    );
    let hangs = re!(
        r"(?i)(?:[,(=<>+\-*/|]|\b(?:AND|OR|ON|BY|FROM|WHERE|SELECT|JOIN|AS|SET|VALUES|IN|NOT|LIKE|THEN|ELSE|WHEN|CASE|HAVING|UNION|ALL|DISTINCT|USING|OVER))\s*$"
    );
    let opens =
        |line: &str| statement().is_match(line) && !line.trim_end().ends_with(['.', '?', '!', ':']);
    let first = lines.iter().position(|l| opens(l))?;
    let (mut end, mut i) = (first, first);
    loop {
        while lines.get(i).is_some_and(|l| l.trim().is_empty()) {
            i += 1;
        }
        if !lines.get(i).is_some_and(|l| opens(l)) {
            break;
        }
        // Read on to the semicolon that ends this statement.
        let (mut depth, mut quote) = (0usize, None);
        let mut stop = None;
        'lines: for (n, line) in lines.iter().enumerate().skip(i) {
            let bytes = line.as_bytes();
            let mut j = 0;
            while j < bytes.len() {
                match (quote, bytes[j]) {
                    (Some(q), b) if b == q => quote = None,
                    (Some(_), _) => (),
                    (None, b'\'' | b'"') => quote = Some(bytes[j]),
                    (None, b'-') if bytes.get(j + 1) == Some(&b'-') => break,
                    (None, b'(') => depth += 1,
                    (None, b')') => depth = depth.checked_sub(1)?,
                    (None, b';') if depth == 0 => {
                        // Only a comment may follow on the line.
                        let rest = line[j + 1..].trim();
                        if !(rest.is_empty() || rest.starts_with("--")) {
                            return None;
                        }
                        stop = Some(n);
                        break 'lines;
                    }
                    _ => (),
                }
                j += 1;
            }
        }
        match stop {
            Some(n) => {
                end = n + 1;
                i = end;
            }
            None => {
                // Without a semicolon the statement runs to a blank line
                // or to the end, and each line must carry it on.
                let mut n = i + 1;
                while lines.get(n).is_some_and(|l| !l.trim().is_empty()) {
                    if !(hangs.is_match(lines[n - 1]) || clause.is_match(lines[n])) {
                        return None;
                    }
                    n += 1;
                }
                let text = lines[i..n].join(" ");
                let open = text.matches('(').count() != text.matches(')').count()
                    || text.matches('\'').count() % 2 == 1;
                if open {
                    return None;
                }
                end = n;
                break;
            }
        }
    }
    (end > first).then_some((first, end))
}

fn fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// Whether program text also stands outside the fence, so that the fenced
/// program may not be the one that is meant, or not all of it.
pub(super) fn scattered(task: &str) -> bool {
    let (mut fenced, mut inside, mut outside) = (false, false, Vec::new());
    for line in task.lines() {
        if fence(line) {
            fenced = true;
            inside = !inside;
        } else if !inside && !wordy(line) && option(line).is_none() {
            outside.push(line);
        }
    }
    fenced && shown(&outside).is_some()
}

/// The language a fence label names. `Some("")` for a label that names none.
fn labelled(label: &str) -> Option<&'static str> {
    match label.trim().to_ascii_lowercase().as_str() {
        "" | "text" | "txt" | "code" | "plain" => Some(""),
        "python" | "python3" | "py" | "py3" => Some("python"),
        "js" | "javascript" | "node" | "mjs" | "jsx" => Some("javascript"),
        "sql" | "sqlite" | "sqlite3" => Some("sqlite"),
        _ => None,
    }
}

/// The languages the words name.
fn named(prose: &str) -> Vec<&'static str> {
    let lower = prose.to_ascii_lowercase();
    [
        (
            "javascript",
            re!(r"javascript|\bnode(?:\.?js)?\b|\bjs\b|\becmascript\b"),
        ),
        ("sqlite", re!(r"sqlite|\bsql\b")),
        ("python", re!(r"python|\bpy3?\b")),
    ]
    .into_iter()
    .filter(|(_, name)| name.is_match(&lower))
    .map(|(lang, _)| lang)
    .collect()
}

/// The language the program text itself shows, when its marks are clear.
fn shown(lines: &[&str]) -> Option<&'static str> {
    let count = |pattern: &crate::harness::pattern::Regex| {
        lines.iter().filter(|l| pattern.is_match(l)).count()
    };
    let python = count(re!(
        r"^\s*(?:def\s+\w+\s*\(.*:|class\s+\w+.*:|import\s+\w+|from\s+[\w.]+\s+import\s|for\s.+\sin\s.+:|while\s.+:|if\s.+:|elif\s.+:|else:|print\(|[A-Za-z_]\w*\s*=\s*[^=;]*[^;{]$)"
    ));
    let js = count(re!(
        r"^\s*(?:(?:const|let|var)\s+[\w$\[{]|function\b|console\.log\(|\}\s*(?:else\b.*)?$|.*=>|.*;\s*$|for\s*\(|if\s*\(|while\s*\()"
    ));
    let sql = lines.iter().filter(|l| statement().is_match(l)).count();
    let mut ranked = [(python, "python"), (js, "javascript"), (sql * 3, "sqlite")];
    ranked.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
    (ranked[0].0 >= 1 && ranked[0].0 >= 2 * ranked[1].0).then_some(ranked[0].1)
}

/// The words outside the program as one text. Each line ends a sentence.
fn joined(lines: &[&str]) -> Option<String> {
    let mut prose = String::new();
    for line in lines {
        // Emphasis marks go. A power operator stays.
        let line = re!(r"(^|[\s(\[])\*\*([^\s*](?:[^*]*[^\s*])?)\*\*([\s.,;:!?)\]]|$)")
            .replace_all(line.trim(), "$1$2$3");
        let line = line.trim_start_matches(['#', '>']).trim();
        let line = re!(r"^(?:[-*]|[QA]:|\d+[.)])\s+").replace(line, "");
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !prose.is_empty() {
            prose.push(' ');
        }
        match line.strip_suffix(':') {
            Some(open) => {
                prose.push_str(open);
                prose.push('.');
            }
            None => {
                prose.push_str(line);
                if !line.ends_with(['.', '?', '!', ';', ',']) {
                    prose.push('.');
                }
            }
        }
    }
    plain(&prose)
}

pub(super) fn find(task: &str) -> Option<Found> {
    let lines = task
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .collect::<Vec<_>>();
    let fences = (0..lines.len())
        .filter(|i| fence(lines[*i]))
        .collect::<Vec<_>>();
    // Candidates listed at the end are split off before the program is
    // read. A fence around them does not hide them.
    let bare = lines
        .iter()
        .map(|l| if fence(l) { "" } else { l })
        .collect::<Vec<_>>();
    let (start, end) = candidates(&bare).unwrap_or((lines.len(), lines.len()));
    let picks = &lines[start..end];
    let (lang, mut code, mut around) = match fences.as_slice() {
        [] => unfenced(&lines[..start], &lines)?,
        [open, close] if *open < start => {
            let mark = lines[*open].trim_start();
            let label = labelled(mark.trim_start_matches(['`', '~']))?;
            // A fence that closes the program stands alone on its line.
            if !lines[*close].trim().trim_matches(['`', '~']).is_empty() {
                return None;
            }
            let body = &lines[open + 1..(*close).min(start)];
            let around = (0..start)
                .filter(|i| i < open || i > close)
                .map(|i| lines[i])
                .collect::<Vec<_>>();
            let lang = if label.is_empty() {
                let names = named(&bare.join(" "));
                match (names.as_slice(), shown(body)) {
                    ([one], _) => one,
                    (_, Some(seen)) => seen,
                    _ => return None,
                }
            } else {
                label
            };
            (lang, body.join("\n"), around)
        }
        _ => return None,
    };
    // A common indent is how some people set a program off.
    let indent = code
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    if indent > 0 {
        code = code
            .lines()
            .map(|l| l.get(indent..).unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
    }
    code = code.trim_matches('\n').trim_end().to_owned();
    if !picks.is_empty() {
        // Candidates need a gap to go into. Without one they are not candidates.
        code = gap(&code, lang == "javascript")?;
        for (label, text) in picks.iter().filter_map(|line| option(line)) {
            code.push_str(&format!("\n{label}) {text}"));
        }
    }
    around.extend(lines[end..].iter().filter(|l| !fence(l)));
    let prose = joined(&around)?;
    // A dialect or version with other rules is another language.
    if re!(r"(?i)\b(?:python\s*2|postgres\w*|mysql|mariadb|oracle|sql\s+server|t-sql|mssql|bigquery|snowflake|typescript|coffeescript)\b").is_match(&prose) {
        return None;
    }
    Some(Found { lang, prose, code })
}

/// An unfenced program among `head`, the lines before any candidates.
fn unfenced<'a>(head: &[&'a str], all: &[&'a str]) -> Option<(&'static str, String, Vec<&'a str>)> {
    let names = named(&all.join(" "));
    let lang = match (names.as_slice(), shown(head)) {
        ([one], _) => one,
        (_, Some(seen)) => seen,
        _ => return None,
    };
    // A gap written with characters the language lacks would read as words.
    let marked = head
        .iter()
        .map(|l| {
            let mark = if lang == "javascript" {
                re!(r"\?{3,}|<\s*[A-Za-z_. ]{2,16}>")
            } else {
                re!(r"\?{2,}|<\s*[A-Za-z_. ]{2,16}>")
            };
            mark.replace_all(l, "___").into_owned()
        })
        .collect::<Vec<_>>();
    let view = marked.iter().map(String::as_str).collect::<Vec<_>>();
    let (first, end) = match lang {
        "sqlite" => script(&view)?,
        _ => block(&view, lang == "javascript")?,
    };
    let stray =
        |l: &&str| !l.trim().is_empty() && !wordy(l) && (clause().is_match(l) || !aside(l, &view));
    if lang == "sqlite" && view[..first].iter().chain(&view[end..]).any(stray) {
        return None;
    }
    let around = [&head[..first], &head[end..]].concat();
    Some((lang, head[first..end].join("\n"), around))
}
