//! Replies in a fixed shape. The schema goes to a server that can hold the
//! model to it. Whatever comes back is read tolerantly, and a mistake turns
//! into at most two lines the model can act on.
use super::{atlas, pattern};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Text,
    Number,
    /// Text that may be left out.
    Maybe,
    /// A number that may be left out.
    MaybeNumber,
}

impl Kind {
    fn required(self) -> bool {
        matches!(self, Self::Text | Self::Number)
    }
    fn number(self) -> bool {
        matches!(self, Self::Number | Self::MaybeNumber)
    }
}

pub type Fields = &'static [(&'static str, Kind)];

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub tool: String,
    pub args: Map<String, Value>,
}

impl Call {
    pub fn text(&self, key: &str) -> &str {
        self.args.get(key).and_then(Value::as_str).unwrap_or("")
    }
    pub fn number(&self, key: &str) -> Option<usize> {
        self.args.get(key)?.as_u64().map(|n| n as usize)
    }
}

/// One object per tool. Arguments sit beside the tool's name, which small
/// models get right more often than a nested object. Where a tool needs an
/// existing file, only the names in `paths` can be written at all.
pub fn call_schema(tools: &[(&str, Fields)], paths: impl Fn(&str) -> Vec<String>) -> Value {
    let options: Vec<Value> = tools
        .iter()
        .map(|(name, fields)| {
            let mut properties = Map::new();
            properties.insert("tool".into(), json!({"type":"string","enum":[name]}));
            for (field, kind) in *fields {
                let mut value =
                    json!({"type":if kind.number() { "integer" } else { "string" }});
                let known = if *field == "path" { paths(name) } else { Vec::new() };
                if !known.is_empty() {
                    value["enum"] = json!(known);
                }
                properties.insert((*field).into(), value);
            }
            let required: Vec<&str> = ["tool"]
                .into_iter()
                .chain(fields.iter().filter(|f| f.1.required()).map(|f| f.0))
                .collect();
            json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
        })
        .collect();
    match <[Value; 1]>::try_from(options) {
        Ok([only]) => only,
        Err(options) => json!({ "anyOf": options }),
    }
}

/// Find the JSON value in a reply: past any thinking, prose and fences,
/// with the usual slips of small models forgiven.
pub fn value(reply: &str) -> Result<Value, String> {
    let text = match reply.rfind("</think>") {
        Some(at) => &reply[at + "</think>".len()..],
        None => reply,
    };
    let Some(start) = text.find(['{', '[']) else {
        return Err("Reply with one JSON object only.\nStart with { and end with }.".into());
    };
    let text = &text[start..];
    let mut strict = serde_json::Deserializer::from_str(text).into_iter::<Value>();
    if let Some(Ok(value)) = strict.next() {
        return Ok(value);
    }
    let mut loose = Loose {
        text: text.chars().collect(),
        at: 0,
        depth: 0,
    };
    loose.value().ok_or_else(|| {
        "The JSON could not be read.\nUse double quotes, \\n for line breaks, and one object."
            .into()
    })
}

/// A forgiving JSON reader: single, curly or triple quotes, bare keys, raw
/// line breaks, trailing commas, Python constants and a missing end.
struct Loose {
    text: Vec<char>,
    at: usize,
    depth: usize,
}

impl Loose {
    fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }
    fn space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }
    fn value(&mut self) -> Option<Value> {
        self.space();
        if self.depth > 32 {
            return None;
        }
        match self.peek()? {
            '{' => self.nested(Self::object),
            '[' => self.nested(Self::array),
            '"' | '\'' | '`' | '\u{201c}' | '\u{2018}' => self.string().map(Value::String),
            _ => self.bare(),
        }
    }
    fn nested(&mut self, read: fn(&mut Self) -> Option<Value>) -> Option<Value> {
        self.depth += 1;
        self.at += 1;
        let value = read(self);
        self.depth -= 1;
        value
    }
    fn object(&mut self) -> Option<Value> {
        let mut out = Map::new();
        loop {
            self.space();
            match self.peek() {
                None => return Some(Value::Object(out)),
                Some('}') => {
                    self.at += 1;
                    return Some(Value::Object(out));
                }
                Some(',') => {
                    self.at += 1;
                    continue;
                }
                Some(_) => {}
            }
            let key = match self.peek()? {
                '"' | '\'' | '`' | '\u{201c}' | '\u{2018}' => self.string()?,
                _ => {
                    let from = self.at;
                    while self
                        .peek()
                        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '$'))
                    {
                        self.at += 1;
                    }
                    self.text[from..self.at].iter().collect()
                }
            };
            self.space();
            if key.is_empty() || !matches!(self.peek(), Some(':' | '=')) {
                return None;
            }
            self.at += 1;
            let value = self.value()?;
            out.entry(key).or_insert(value);
        }
    }
    fn array(&mut self) -> Option<Value> {
        let mut out = Vec::new();
        loop {
            self.space();
            match self.peek() {
                None => return Some(Value::Array(out)),
                Some(']') => {
                    self.at += 1;
                    return Some(Value::Array(out));
                }
                Some(',') => self.at += 1,
                Some(_) => out.push(self.value()?),
            }
        }
    }
    fn string(&mut self) -> Option<String> {
        let open = self.peek()?;
        let close = match open {
            '\u{201c}' => '\u{201d}',
            '\u{2018}' => '\u{2019}',
            other => other,
        };
        let triple = self.text[self.at..].starts_with(&[open; 3]);
        self.at += if triple { 3 } else { 1 };
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.at += 1;
            if c == '\\' {
                let next = self.peek()?;
                self.at += 1;
                match next {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'u' => out.push(self.letter()?),
                    '"' | '\'' | '\\' | '/' | '`' => out.push(next),
                    // `\d` in a pattern: the backslash was meant.
                    other => out.extend(['\\', other]),
                }
            } else if c != close {
                out.push(c);
            } else if triple {
                let rest = &self.text[self.at..];
                if rest.starts_with(&[close; 2]) && rest.get(2) != Some(&close) {
                    self.at += 2;
                    return Some(out);
                }
                out.push(c);
            } else {
                // A quote inside the text is not the end unless the JSON
                // around it goes on from here.
                let after = self.text[self.at..].iter().find(|c| !c.is_whitespace());
                if matches!(after, None | Some(',' | '}' | ']' | ':')) {
                    return Some(out);
                }
                out.push(c);
            }
        }
        Some(out)
    }
    /// The letter of `\u00e9`, from behind the `u`. One beyond the first 65536
    /// comes in two halves, `\ud83d\ude00`.
    fn letter(&mut self) -> Option<char> {
        let first = self.unit()?;
        if !(0xd800..0xdc00).contains(&first) {
            return char::from_u32(first);
        }
        if !self.text[self.at..].starts_with(&['\\', 'u']) {
            return None;
        }
        self.at += 2;
        let second = self.unit()?.checked_sub(0xdc00).filter(|n| *n < 0x400)?;
        char::from_u32(0x10000 + ((first - 0xd800) << 10) + second)
    }
    fn unit(&mut self) -> Option<u32> {
        let code: String = self.text.get(self.at..self.at + 4)?.iter().collect();
        self.at += 4;
        u32::from_str_radix(&code, 16).ok()
    }
    fn bare(&mut self) -> Option<Value> {
        let from = self.at;
        while self
            .peek()
            .is_some_and(|c| !matches!(c, ',' | '}' | ']' | '\n'))
        {
            self.at += 1;
        }
        let word: String = self.text[from..self.at].iter().collect();
        let word = word.trim();
        match word {
            "true" | "True" => Some(Value::Bool(true)),
            "false" | "False" => Some(Value::Bool(false)),
            "null" | "None" | "undefined" => Some(Value::Null),
            "" => None,
            _ => Some(serde_json::from_str(word).unwrap_or_else(|_| Value::String(word.into()))),
        }
    }
}

/// The code blocks of a reply and the file name each may carry. A reply that
/// is nothing but code counts as one block, and a missing end is forgiven.
pub fn blocks(reply: &str) -> Vec<(Option<String>, String)> {
    let mut out = Vec::new();
    for mut fence in fences(reply, &|_| false).0 {
        let mut title = fence.title();
        // A first line such as `# app.py`.
        if title.is_none() {
            let first = fence.body.first().filter(|line| {
                line.len() < 80
                    && line.trim_start().starts_with(['#', '/'])
                    && !line.contains("#include")
            });
            title = first.and_then(|line| named(line));
            if title.is_some() {
                fence.body.remove(0);
            }
        }
        out.push((title, fence.body.join("\n") + "\n"));
    }
    out.retain(|(_, body)| !body.trim().is_empty());
    out
}

/// The headings a prompt may begin with, above the one of the files.
const FIRST: [&str; 5] = [
    "# Goal",
    "# The whole request",
    "# Rules of this project",
    "# Lessons from earlier work",
    CONTENT,
];
/// The heading of a prompt above its files.
const CONTENT: &str = "# Current content";
/// The headings that may follow the files.
const LATER: [&str; 7] = [
    OTHERS,
    "# Lessons from earlier work",
    "# Your part now",
    "# A way that works",
    "# Who uses it",
    "# So far",
    "# Now",
];

const OTHERS: &str = "# Other files";
/// How the heading of a card begins. Its title follows.
const CARD: &str = "# A way that works: ";

/// How far a block of code has come in a copy of the prompt. Small models
/// write the prompt down again, and change the code on their way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Copied {
    /// Nothing but empty lines so far.
    #[default]
    Unknown,
    /// Code of its own.
    No,
    /// The same, and then a line that may be the heading above other files.
    Maybe,
    Above,
    Files,
    /// Past the files. No code is to come.
    Below,
}

impl Copied {
    pub(super) fn after(self, line: &str) -> Self {
        let line = line.trim_end();
        match self {
            Self::Unknown if line.is_empty() => self,
            Self::Unknown | Self::Above if line == CONTENT => Self::Files,
            Self::Unknown if FIRST.contains(&line) => Self::Above,
            // Some write their code first and then go on with the prompt. Only
            // what no comment would say counts here.
            Self::Unknown | Self::No | Self::Maybe if line.starts_with(CARD) => Self::Below,
            Self::Maybe if line.starts_with("== ") => Self::Below,
            Self::Maybe if line.is_empty() => self,
            Self::Unknown | Self::No | Self::Maybe if line == OTHERS => Self::Maybe,
            Self::Unknown | Self::Maybe => Self::No,
            Self::Files if LATER.contains(&line) || line.starts_with(CARD) => Self::Below,
            other => other,
        }
    }
}

#[cfg(test)]
pub(super) fn is_title(line: &str) -> bool {
    // The map of files stands above their content.
    line == "# Files" || FIRST.contains(&line) || LATER.contains(&line)
}

/// The code before the place where a block goes on with the prompt. Nothing
/// when it does not.
fn before_copy<'a>(body: &[&'a str]) -> Option<Vec<&'a str>> {
    let (mut at, mut end) = (Copied::default(), 0);
    for (n, line) in body.iter().enumerate() {
        let before = at;
        at = at.after(line);
        match at {
            Copied::Below => {
                let end = if before == Copied::Maybe { end } else { n };
                return Some(body[..end].to_vec());
            }
            Copied::Maybe if before != Copied::Maybe || line.trim_end() == OTHERS => end = n,
            Copied::Above | Copied::Files => return None,
            _ => {}
        }
    }
    None
}

/// The files of a copied prompt, without what stands around them and without
/// those that may not change. Nothing when the block is no such copy.
fn uncopied<'a>(body: &[&'a str], known: &dyn Fn(&str) -> bool) -> Option<Vec<&'a str>> {
    let mut at = Copied::default();
    let (mut out, mut open) = (Vec::new(), false);
    for line in body.iter().copied() {
        let before = at;
        at = at.after(line);
        if at != Copied::Files || before != at {
            continue;
        }
        if line.starts_with("==") && heading(line).is_some_and(known) {
            open = !line.contains("may not change");
        }
        if open {
            out.push(line);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The code of a reply, file by file. A line that only names a file, as the
/// prompt does above each one, starts the part of that file and is no code.
/// `known` says which paths there are.
pub fn parts(reply: &str, known: &dyn Fn(&str) -> bool) -> Vec<(Option<String>, String)> {
    parts_and_end(reply, known).0
}

/// The parts of a reply, and whether the last of them was still open when the
/// reply ended.
pub fn parts_and_end(
    reply: &str,
    known: &dyn Fn(&str) -> bool,
) -> (Vec<(Option<String>, String)>, bool) {
    let (mut list, mut open) = fences(reply, known);
    // A command or its output beside the code is no part of a file.
    if list.iter().any(|f| !f.is_output()) {
        open &= list.last().is_some_and(|f| !f.is_output());
        list.retain(|f| !f.is_output());
    }
    let fenced = list.len();
    let (mut out, mut ends_open) = (Vec::new(), false);
    for (at, mut fence) in list.into_iter().enumerate() {
        let files = before_copy(&fence.body).or_else(|| uncopied(&fence.body, known));
        // A file for people may well say such things.
        if let Some(files) = files.filter(|_| !fence.quotes()) {
            fence.body = files;
        }
        let mut title = fence.title();
        let mut from = 0;
        let doc = |t: &Option<String>| t.as_deref().is_some_and(|t| is_prose(t) && known(t));
        let quotes = doc(&title) && fence.is_text();
        for (n, line) in fence.body.iter().enumerate() {
            // Text may hold such lines, and so may a string.
            if quotes || from > 0 && doc(&title) {
                break;
            }
            let first = fence.body[from..n].iter().all(|l| l.trim().is_empty());
            let Some(path) = heading(line)
                .filter(|p| known(p) && (first || !line.starts_with([' ', '\t'])))
                .filter(|_| !atlas::within(&fence.body[from..].join("\n"))[n - from])
            else {
                continue;
            };
            out.extend(part(title.replace(path.into()), &fence.body[from..n]));
            from = n + 1;
        }
        let last = if from == 0 {
            Some((title, fence.body.join("\n") + "\n"))
        } else {
            part(title, &fence.body[from..])
        };
        let last = last.filter(|(_, body)| !body.trim().is_empty());
        ends_open = open && at + 1 == fenced && last.is_some();
        out.extend(last);
    }
    (out, ends_open)
}

/// The lines between two headings, without the empty ones around them.
fn part(title: Option<String>, lines: &[&str]) -> Option<(Option<String>, String)> {
    let full = |l: &&str| !l.trim().is_empty();
    let from = lines.iter().position(full)?;
    let to = lines.iter().rposition(full)?;
    Some((title, lines[from..=to].join("\n") + "\n"))
}

/// The path in a line that is nothing but a file's heading: a mark, the path,
/// and maybe a bracket such as `(54 lines)` with a list of names.
fn heading(line: &str) -> Option<&str> {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^\s*(?:==+|#+|//+|--|<!--|/\*+)\s*(?i:file(?:name)?:\s*)?[`*]*(?:\./)?([^\s`*:()]+)[`*]*:?(?:\s*\([^()]*\))?(?:\s*— may not change)?(?:\s+[\w$#?!.]+:\d+(?:\s*,\s*[\w$#?!.]+:\d+)*[\s,.…]*)?\s*(?:==+|#+|-->|\*+/)?\s*$",
        )
    });
    Some(HEADING.captures(line)?.get(1)?.as_str())
}

/// Whether a file holds text for people, in which code and headings are quoted.
pub(super) fn is_prose(path: &str) -> bool {
    let end = path.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(end.as_str(), "md" | "markdown" | "txt" | "rst")
}

/// A block between two lines of backticks.
struct Fence<'a> {
    /// What follows the opening backticks.
    info: &'a str,
    /// The last line of text before it.
    above: &'a str,
    /// How many backticks opened it.
    marks: usize,
    body: Vec<&'a str>,
}

impl<'a> Fence<'a> {
    /// The path, when that is all the block holds.
    fn only(&self, known: &dyn Fn(&str) -> bool) -> Option<&'a str> {
        let mut full = self.body.iter().filter(|l| !l.trim().is_empty());
        let line = full.next()?.trim();
        (full.next().is_none() && known(line)).then_some(line)
    }

    fn title(&self) -> Option<String> {
        named(self.info).or_else(|| named(self.above).filter(|_| self.above.len() < 80))
    }

    /// Whether it is a copy of the prompt that has not come to the files.
    fn copies_above(&self) -> bool {
        let lines = self.body.iter();
        lines.fold(Copied::default(), |at, line| at.after(line)) == Copied::Above
    }

    /// Whether it holds a file for people, which may have blocks of its own.
    fn quotes(&self) -> bool {
        let word = self.info.split_whitespace().next().unwrap_or("");
        let first = self.body.first().and_then(|line| heading(line));
        let title = || self.title().is_some_and(|t| is_prose(&t));
        matches!(word, "md" | "markdown")
            || self.is_text() && (title() || first.is_some_and(is_prose))
    }

    /// Whether it is a command to run or what one says, by its label. Under
    /// the name of a file it may be a script.
    fn is_output(&self) -> bool {
        let word = self.info.split_whitespace().next().unwrap_or("");
        let label = [
            "bash", "sh", "shell", "console", "output", "log", "diff", "patch",
        ];
        label.contains(&word) && self.title().is_none()
    }

    /// Whether the opening line does not say that this is code.
    fn is_text(&self) -> bool {
        let word = self.info.split_whitespace().next().unwrap_or("");
        word.is_empty() || word == "text" || word.contains('.') || is_prose(&format!("a.{word}"))
    }
}

/// Whether the first line of `rest` stands in a long string of the code above
/// it, such as an example in the text that explains a function.
fn in_string(fence: &Fence, rest: &[&str]) -> bool {
    let long = |l: &&str| l.contains("\"\"\"") || l.contains("'''");
    if !fence.body.iter().any(long) || !rest.iter().any(long) {
        return false;
    }
    let text = [&fence.body[..], rest].concat().join("\n");
    atlas::within(&text).get(fence.body.len()) == Some(&true)
}

/// The blocks of a reply, and whether the last one has no end.
fn fences<'a>(reply: &'a str, known: &dyn Fn(&str) -> bool) -> (Vec<Fence<'a>>, bool) {
    let text = reply
        .rfind("</think>")
        .map_or(reply, |at| &reply[at + "</think>".len()..]);
    let (mut out, mut open, mut above) = (Vec::new(), None::<Fence>, "");
    // Blocks that a file for people quotes, still open within its own.
    let mut quoted = 0;
    let all: Vec<&str> = text.lines().collect();
    for (at, line) in all.iter().copied().enumerate() {
        let info = line.trim_start().trim_start_matches('`');
        let marks = line.trim_start().len() - info.len();
        if marks < 3 {
            if let Some(fence) = &mut open {
                fence.body.push(line);
            } else if !line.trim().is_empty() {
                above = line;
            }
            continue;
        }
        let bare = info.trim().is_empty();
        if let Some(fence) = &mut open {
            // A prompt quotes its tests above its files, and so does a copy.
            if fence.copies_above() && all[at..].iter().any(|l| l.trim_end() == CONTENT) {
                fence.body.push(line);
                continue;
            }
            let quotes = !bare && fence.quotes() && named(info).is_none();
            if marks < fence.marks || quotes || bare && quoted > 0 || in_string(fence, &all[at..]) {
                if marks >= fence.marks {
                    quoted = if quotes {
                        quoted + 1
                    } else {
                        quoted.max(1) - 1
                    };
                }
                fence.body.push(line);
                continue;
            }
        }
        quoted = 0;
        // A block with nothing but the name of a file stands for the line
        // above the code, which may follow without a fence of its own.
        if let Some(name) = open.as_ref().and_then(|f| f.only(known)).filter(|_| bare) {
            above = name;
            let next = all[at + 1..].iter().find(|l| !l.trim().is_empty());
            let marked = next.is_none_or(|l| l.trim_start().starts_with("```"));
            open = (!marked).then_some(Fence {
                info: "",
                above,
                marks,
                body: Vec::new(),
            });
            continue;
        }
        let ended = open.take().map(|fence| out.push(fence)).is_some();
        // One that says what it holds is a new block, also right after one
        // that was left without its end.
        if !ended || !bare {
            open = Some(Fence {
                info,
                above: if ended { "" } else { above },
                marks,
                body: Vec::new(),
            });
        }
    }
    let mut ends_open = open.is_some();
    out.extend(open);
    const CODE: [&str; 7] = [
        "def ",
        "class ",
        "import ",
        "from ",
        "function ",
        "fn ",
        "const ",
    ];
    // Code alone, maybe under the name of its file.
    let code = |l: &str| CODE.iter().any(|w| l.starts_with(w));
    let mut lines = text.trim().lines();
    let first = lines.next().unwrap_or("");
    let mut below = || lines.find(|l| !l.trim().is_empty()).is_some_and(code);
    if out.is_empty() && (code(first) || heading(first).is_some_and(known) && below()) {
        out = vec![Fence {
            info: "",
            above: "",
            marks: 0,
            body: text.trim().lines().collect(),
        }];
        ends_open = true;
    }
    (out, ends_open)
}

/// The last word of a line that looks like the name of a file.
fn named(line: &str) -> Option<String> {
    let word = line
        .split_whitespace()
        .rev()
        .map(|w| w.trim_matches(['`', '*', ':', '(', ')', '#', '"', ',']))
        .find(|w| {
            w.rsplit_once('.').is_some_and(|(a, b)| {
                !a.is_empty() && (1..=5).contains(&b.len()) && b.chars().all(char::is_alphanumeric)
            })
        })?;
    Some(word.trim_start_matches("./").to_owned())
}

/// Read a tool call in any of the common layouts and fit it to the tools on
/// offer. The second value names a field that had to be renamed.
pub fn call(
    reply: &Value,
    tools: &[(&str, Fields)],
) -> Result<(Call, Option<(String, String)>), String> {
    let mut found = reply;
    for _ in 0..4 {
        let next = match found {
            Value::Array(items) => items.first(),
            Value::Object(map) => ["tool_calls", "tool_call", "function"]
                .iter()
                .find_map(|key| map.get(*key).filter(|v| v.is_object() || v.is_array())),
            _ => None,
        };
        match next {
            Some(inner) => found = inner,
            None => break,
        }
    }
    let map = found
        .as_object()
        .ok_or("Reply with one JSON object naming a tool.")?;
    const NAMES: [&str; 6] = ["tool", "name", "action", "function", "tool_name", "command"];
    let said = NAMES
        .iter()
        .find_map(|key| map.get(*key)?.as_str().map(|name| (*key, name)));
    let menu = || tools.iter().map(|t| t.0).collect::<Vec<_>>().join(", ");
    let (key, said) =
        said.ok_or_else(|| format!("Missing the field tool.\nPick one of: {}.", menu()))?;
    let wanted = plain(said);
    let (name, fields) = tools
        .iter()
        .find(|t| plain(t.0) == wanted)
        .or_else(|| tools.iter().find(|t| distance(&plain(t.0), &wanted) <= 2))
        .ok_or_else(|| format!("{said} is not available now.\nPick one of: {}.", menu()))?;
    // Arguments may be nested, or a string that holds JSON.
    let nested = ["args", "arguments", "parameters", "input", "params"]
        .iter()
        .find_map(|key| map.get(*key));
    let unpacked;
    let given: Vec<(&String, &Value)> = match nested {
        Some(Value::Object(inner)) => inner.iter().collect(),
        Some(Value::String(text)) => {
            unpacked = value(text)?;
            unpacked.as_object().into_iter().flatten().collect()
        }
        _ => map.iter().filter(|(k, _)| k.as_str() != key).collect(),
    };
    let mut args = Map::new();
    let mut renamed = None;
    for (field, kind) in *fields {
        let taken = |k: &str| fields.iter().any(|f| f.0 == k);
        let exact = given.iter().find(|(k, _)| k.as_str() == *field);
        let near = || {
            given
                .iter()
                .find(|(k, _)| !taken(k) && alike(k, field))
                .inspect(|(k, _)| renamed = Some(((*k).clone(), (*field).to_string())))
        };
        let Some((_, value)) = exact.or_else(near).filter(|(_, v)| !v.is_null()) else {
            if kind.required() {
                let stray = given.iter().find(|(k, _)| !taken(k));
                return Err(match stray {
                    Some((k, _)) => {
                        format!("Missing required field {field} for {name}.\nDid you mean {field} where you wrote {k}?")
                    }
                    None => format!("Missing required field {field} for {name}.\nAdd \"{field}\"."),
                });
            }
            continue;
        };
        let fitted = if kind.number() {
            let number = value
                .as_u64()
                .or_else(|| value.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64))
                .or_else(|| value.as_str()?.trim().parse().ok());
            match number {
                Some(n) => json!(n),
                None if !kind.required() => continue,
                None => return Err(format!("{field} must be a whole number.\nExample: 12.")),
            }
        } else {
            match value {
                Value::String(text) => json!(text),
                Value::Array(lines) if lines.iter().all(Value::is_string) => json!(lines
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("\n")),
                other => json!(other.to_string()),
            }
        };
        args.insert((*field).into(), fitted);
    }
    Ok((
        Call {
            tool: (*name).into(),
            args,
        },
        renamed,
    ))
}

fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Whether a field name was probably meant as another one.
fn alike(given: &str, field: &str) -> bool {
    const SAME: [&[&str]; 7] = [
        &[
            "path",
            "file",
            "filepath",
            "filename",
            "file_path",
            "target",
        ],
        &[
            "find",
            "search",
            "old",
            "old_string",
            "oldtext",
            "original",
            "before",
        ],
        &[
            "replace",
            "new",
            "new_string",
            "newtext",
            "replacement",
            "after",
            "with",
        ],
        &["content", "contents", "body", "source", "text", "data"],
        &[
            "text", "query", "pattern", "term", "keyword", "message", "summary", "note",
        ],
        &[
            "line",
            "start",
            "from",
            "offset",
            "start_line",
            "line_number",
        ],
        &["code", "script", "program", "expression", "snippet"],
    ];
    let (a, b) = (plain(given), plain(field));
    a == b
        || distance(&a, &b) <= 1 && b.len() > 3
        || SAME
            .iter()
            .any(|set| set.iter().any(|w| plain(w) == a) && set.iter().any(|w| plain(w) == b))
}

/// Edit distance, for near misses in names.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cost = corner + usize::from(x != *y);
            corner = row[j + 1];
            row[j + 1] = cost.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOOLS: &[(&str, Fields)] = &[
        (
            "edit_file",
            &[
                ("path", Kind::Text),
                ("find", Kind::Text),
                ("replace", Kind::Text),
            ],
        ),
        (
            "read_file",
            &[("path", Kind::Text), ("line", Kind::MaybeNumber)],
        ),
        ("done", &[]),
    ];

    fn read(reply: &str) -> Result<Call, String> {
        call(&value(reply)?, TOOLS).map(|c| c.0)
    }

    #[test]
    fn a_block_with_only_a_path_is_the_title_of_the_code_below() {
        let known = |p: &str| matches!(p, "a.py" | "b.js");
        let a = || (Some("a.py".to_owned()), "x = 1\n".to_owned());
        let b = || (Some("b.js".to_owned()), "y();\n".to_owned());
        for (reply, expected) in [
            ("```\na.py\n```\nx = 1\n```", vec![a()]),
            ("```\na.py\n```\n\n```python\nx = 1\n```\nDone.", vec![a()]),
            (
                "```\na.py\n```\nx = 1\n```\n\n```\nb.js\n```\ny();\n```",
                vec![a(), b()],
            ),
            (
                "a.py\n```\nx = 1\n```\n\nb.js\n```\ny();\n```",
                vec![a(), b()],
            ),
            ("```\na.py\n```", vec![]),
            ("```\nx = 1\n```", vec![(None, "x = 1\n".to_owned())]),
        ] {
            assert_eq!(parts(reply, &known), expected, "{reply}");
        }
    }

    #[test]
    fn commands_and_output_beside_the_code_are_left_out() {
        let code = "app.py\n```\nx = 1\n```\n";
        let only = vec![(Some("app.py".to_owned()), "x = 1\n".to_owned())];
        for end in ["```", ""] {
            let reply = format!("{code}The tests say:\n```bash\nRan 4 tests in 0.001s\n{end}");
            assert_eq!(
                parts_and_end(&reply, &|p| p == "app.py"),
                (only.clone(), false)
            );
        }
        let script = "run.sh\n```sh\necho 1\n```\n";
        let known = |p: &str| p == "app.py" || p == "run.sh";
        assert_eq!(parts(&format!("{code}{script}"), &known).len(), 2);
    }

    #[test]
    fn common_slips_are_forgiven() {
        for reply in [
            r#"{"tool":"read_file","path":"a.py","line":3}"#,
            "Sure! Here it is:\n```json\n{\"tool\": \"read_file\", \"path\": \"a.py\", \"line\": \"3\"}\n```\nHope it helps",
            "{'tool': 'read_file', 'path': 'a.py', 'line': 3,}",
            "<think>{\"tool\":\"done\"}</think>{tool: \"read_file\", file_path: \"a.py\", start: 3}",
            r#"{"name":"read_file","arguments":"{\"path\":\"a.py\",\"line\":3}"}"#,
            r#"{"tool_calls":[{"function":{"name":"readFile","arguments":{"path":"a.py","line":3.0}}}]}"#,
            "{\u{201c}tool\u{201d}: \u{201c}read_file\u{201d}, \u{201c}path\u{201d}: \u{201c}a.py\u{201d}, \u{201c}line\u{201d}: 3",
            r#"{"tool":"read_file","path":"a.py","line":3} {"tool":"done"}"#,
        ] {
            let got = read(reply).unwrap();
            assert_eq!((got.tool.as_str(), got.text("path"), got.number("line")), ("read_file", "a.py", Some(3)), "{reply}");
        }
    }

    #[test]
    fn code_survives_the_loose_reader() {
        let raw = "{\"tool\":\"edit_file\",\"path\":\"a.py\",\"find\":\"print(\"hi\")\nx = r'\\d+'\",\"replace\":\"\"\"say \"hi\"\"\"\",}";
        let got = read(raw).unwrap();
        assert_eq!(got.text("find"), "print(\"hi\")\nx = r'\\d+'");
        assert_eq!(got.text("replace"), "say \"hi\"");
    }

    #[test]
    fn code_blocks_carry_their_file() {
        let got = blocks("The rate is wrong.\n\n**shop/tax.py**\n```python\ndef a():\n    pass\n```\nand\n```py\n# app.py\ndef b():\n    pass");
        assert_eq!(
            got,
            [
                (Some("shop/tax.py".into()), "def a():\n    pass\n".into()),
                (Some("app.py".into()), "def b():\n    pass\n".into())
            ]
        );
        assert_eq!(blocks("```\nx = 1.5\n```"), [(None, "x = 1.5\n".into())]);
        assert_eq!(blocks("def f():\n    return 1").len(), 1);
        assert!(blocks("All done, nothing to change.").is_empty());
    }

    fn read_parts(reply: &str) -> Vec<(Option<String>, String)> {
        let known = |p: &str| {
            [
                "calc/lexer.py",
                "calc/parser.py",
                "notes.py",
                "web/a.js",
                "README.md",
            ]
            .contains(&p)
        };
        parts(reply, &known)
    }

    #[test]
    fn a_heading_that_was_copied_is_not_code() {
        let long = "# calc/parser.py (54 lines) Parser:8, __init__:9, peek:13, take:17, expression:22, term:29, factor:36 …";
        for head in [
            "== calc/parser.py (all 54 lines)",
            "== calc/parser.py (parts of 90 lines) — may not change",
            "# calc/parser.py (54 lines)",
            long,
            "// ./calc/parser.py",
            "-- `calc/parser.py`:",
            "<!-- calc/parser.py -->",
            "# File: calc/parser.py",
        ] {
            let parser = (Some("calc/parser.py".to_owned()), "x = 1\n".to_owned());
            // The line above the fence names another file, and loses.
            let first = format!("In calc/lexer.py:\n```python\n{head}\nx = 1\n```");
            assert_eq!(read_parts(&first), std::slice::from_ref(&parser), "{head}");
            let middle = format!("In calc/lexer.py:\n```python\ny = 1\n\n{head}\n\nx = 1\n```");
            let lexer = (Some("calc/lexer.py".to_owned()), "y = 1\n".to_owned());
            assert_eq!(read_parts(&middle), [lexer, parser], "{head}");
        }
        for stays in [
            "# see notes.py for why",
            "# parser.py helpers",
            "# calc/parser.py is next",
            "# calc/other.py (54 lines)",
            "    # calc/parser.py",
        ] {
            let body = format!("def f():\n{stays}\n    return 1\n");
            let got = read_parts(&format!("```python\n{body}```"));
            assert_eq!(got, [(None, body)]);
        }
        let first = read_parts("```python\n# see notes.py for why\nx = 1\n```");
        assert_eq!(first, [(None, "# see notes.py for why\nx = 1\n".into())]);
    }

    #[test]
    fn text_and_strings_may_hold_headings() {
        let doc = "# notes.py\nIt calls\n== calc/parser.py\n";
        let want = [(Some("README.md".to_owned()), doc.to_owned())];
        assert_eq!(
            read_parts(&format!("README.md\n```markdown\n{doc}```")),
            want
        );
        assert_eq!(read_parts(&format!("```\n# README.md\n{doc}```")), want);
        // Where the fence says that it is code, the text above it is no file.
        let code = read_parts("As README.md says:\n```python\n# notes.py\nx = 1\n```");
        assert_eq!(code, [(Some("notes.py".into()), "x = 1\n".into())]);
        for body in [
            "TEXT = \"\"\"\n== calc/parser.py\n\"\"\"\n",
            "const text = `\n// web/a.js\n`;\n",
        ] {
            assert_eq!(
                read_parts(&format!("```\n{body}```")),
                [(None, body.into())]
            );
        }
    }

    #[test]
    fn a_block_inside_of_a_file_does_not_end_it() {
        let doc = "# Use\n\n```sh\nnpm test\n```\n\nMore\n";
        for (open, close) in [
            ("README.md\n```markdown", "```"),
            ("```README.md", "```"),
            ("```\n# README.md", "```"),
            ("README.md\n````markdown", "````"),
        ] {
            let got = read_parts(&format!("{open}\n{doc}{close}\nDone."));
            assert_eq!(got, [(Some("README.md".into()), doc.into())], "{open}");
        }
        // In a string of the code.
        let code =
            "def a():\n    \"\"\"Use:\n\n    ```\n    a()\n    ```\n    \"\"\"\n    return 1\n";
        let got = read_parts(&format!("notes.py\n```python\n{code}```\nDone."));
        assert_eq!(got, [(Some("notes.py".into()), code.into())]);
    }

    #[test]
    fn a_copied_prompt_gives_its_files_only() {
        let copy = |code: &str| {
            format!("It is wrong.\n\n```python\n# Goal\nMake it 2.\n\n# Current content\n== notes.py\n{code}\n== calc/lexer.py — may not change\ny = 1\n\n# Other files\n== calc/parser.py — may not change\nz = 1\n\n# Now\nThe check fails\n```\nDone.")
        };
        let want = [(Some("notes.py".to_owned()), "x = 2\n".to_owned())];
        assert_eq!(read_parts(&copy("x = 2\n")), want);
        // The end of the reply is missing.
        let whole = copy("x = 2\n");
        let half = whole.split("== calc/lexer").next().unwrap();
        assert_eq!(read_parts(half), want);
        // The prompt has a block of its own around a test.
        let quoted = whole.replace(
            "Make it 2.\n",
            "Make it 2.\nThe test, from tests/a.py:\n```\ndef test_a():\n    assert x == 2\n```\n",
        );
        assert_ne!(quoted, whole);
        assert_eq!(read_parts(&quoted), want);
        // Such a line alone makes no copy.
        for body in [
            "# Goal\nx = 1\n",
            "x = 1\n# Current content\n# Now\ny = 1\n",
            "# Current content\nx = 1\n",
        ] {
            let got = read_parts(&format!("```python\n{body}```"));
            assert_eq!(got, [(None, body.into())]);
        }
    }

    #[test]
    fn code_that_goes_on_with_the_prompt_ends_there() {
        let code = "def a():\n    return 2\n";
        let want = [(Some("notes.py".to_owned()), code.to_owned())];
        let others =
            "# Other files\n== calc/lexer.py — may not change\ny = 1\n\n# Now\nThe check fails\n";
        for more in [
            others.to_owned(),
            format!("# A way that works: Errors\nCheck inputs at the top.\n\n{others}"),
            "# A way that works: Errors\nCheck inp".to_owned(),
        ] {
            let got = read_parts(&format!("```python\n# notes.py\n{code}\n{more}```\nDone."));
            assert_eq!(got, want, "{more}");
        }
        // The same words as comments of real code.
        for body in [
            "x = 1\n# Other files\ny = 1\n",
            "x = 1\n# Now\ny = 1\n# So far\nz = 1\n",
            "# Other files\n\nx = 1\n",
        ] {
            let got = read_parts(&format!("```python\n{body}```"));
            assert_eq!(got, [(None, body.into())]);
        }
    }

    #[test]
    fn a_new_block_ends_one_that_was_left_open() {
        let want = [
            (Some("notes.py".into()), "x = 1\n".into()),
            (Some("README.md".into()), "# Use\n".into()),
        ];
        let got = read_parts("```python notes.py\nx = 1\n```markdown README.md\n# Use\n```");
        assert_eq!(got, want);
        let got = read_parts("```markdown README.md\n# Use\n```python notes.py\nx = 1\n```");
        assert_eq!(got, [want[1].clone(), want[0].clone()]);
    }

    #[test]
    fn a_letter_written_in_two_halves_is_one() {
        // The comma at the end makes this no strict JSON.
        let got = value(r#"{"text": "ok \ud83d\ude00 \u00e9",}"#).unwrap();
        assert_eq!(got["text"], "ok \u{1f600} \u{e9}");
        assert!(value(r#"{"text": "\ud83d",}"#).is_err());
    }

    #[test]
    fn only_a_block_without_an_end_is_open() {
        let open = |reply: &str| parts_and_end(reply, &|p| p == "a.py").1;
        assert!(open("```python\nx = 1"));
        assert!(open("def f():\n    x"));
        assert!(!open("```python\nx = 1\n```\nThis is why"));
        assert!(!open("```python\nx = 1\n```\n```python\n"));
        // The next heading shows that what is above it was whole.
        assert!(!open("```python\nx = 1\n# a.py\n"));
        assert!(open("# a.py\ndef f():\n    x"));
    }

    #[test]
    fn mistakes_become_short_hints() {
        for (reply, part) in [
            ("I have finished the work.", "one JSON object"),
            (
                r#"{"tool":"delete_all"}"#,
                "Pick one of: edit_file, read_file, done",
            ),
            (
                r#"{"tool":"read_file","where":"a.py"}"#,
                "Did you mean path where you wrote where?",
            ),
            (
                r#"{"tool":"edit_file","path":"a.py"}"#,
                "Missing required field find",
            ),
            (r#"{"path":"a.py"}"#, "Missing the field tool"),
        ] {
            let hint = read(reply).unwrap_err();
            assert!(hint.contains(part), "{hint}");
            assert!(hint.lines().count() <= 2, "{hint}");
        }
    }

    #[test]
    fn a_renamed_field_is_reported() {
        let (_, renamed) = call(&json!({"tool":"read_file","file_path":"x"}), TOOLS).unwrap();
        assert_eq!(renamed, Some(("file_path".into(), "path".into())));
    }

    #[test]
    fn schema_holds_one_tool_per_option() {
        let schema = call_schema(TOOLS, |t| {
            if t == "edit_file" {
                vec!["a.py".into()]
            } else {
                Vec::new()
            }
        });
        assert_eq!(
            schema["anyOf"][0]["properties"]["path"]["enum"],
            json!(["a.py"])
        );
        assert!(schema["anyOf"][1]["properties"]["path"]["enum"].is_null());
        assert_eq!(schema["anyOf"].as_array().unwrap().len(), 3);
        assert_eq!(schema["anyOf"][1]["required"], json!(["tool", "path"]));
        assert_eq!(call_schema(&TOOLS[2..], |_| Vec::new())["type"], "object");
    }
}
