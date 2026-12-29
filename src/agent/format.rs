//! Replies in a fixed shape. The schema goes to a server that can hold the
//! model to it. Whatever comes back is read tolerantly, and a mistake turns
//! into at most two lines the model can act on.
use serde_json::{json, Map, Value};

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
                    'u' => {
                        let end = (self.at + 4).min(self.text.len());
                        let code: String = self.text[self.at..end].iter().collect();
                        out.push(
                            u32::from_str_radix(&code, 16)
                                .ok()
                                .and_then(char::from_u32)?,
                        );
                        self.at = end;
                    }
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
    let text = reply
        .rfind("</think>")
        .map_or(reply, |at| &reply[at + "</think>".len()..]);
    let name = |line: &str| {
        let word = line
            .split_whitespace()
            .rev()
            .map(|w| w.trim_matches(['`', '*', ':', '(', ')', '#', '"', ',']))
            .find(|w| {
                w.rsplit_once('.').is_some_and(|(a, b)| {
                    !a.is_empty()
                        && (1..=5).contains(&b.len())
                        && b.chars().all(char::is_alphanumeric)
                })
            })?;
        Some(word.trim_start_matches("./").to_owned())
    };
    let (mut out, mut open, mut above) = (Vec::new(), None::<(Option<String>, Vec<&str>)>, "");
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match open.take() {
                Some((title, body)) => out.push((title, body.join("\n") + "\n")),
                None => {
                    let info = line.trim_start().trim_start_matches('`');
                    open = Some((
                        name(info).or_else(|| name(above).filter(|_| above.len() < 80)),
                        Vec::new(),
                    ));
                }
            }
        } else if let Some((title, body)) = &mut open {
            // A first line such as `# app.py`.
            if body.is_empty()
                && title.is_none()
                && line.len() < 80
                && line.trim_start().starts_with(['#', '/'])
                && !line.contains("#include")
            {
                if let Some(found) = name(line) {
                    *title = Some(found);
                    continue;
                }
            }
            body.push(line);
        } else if !line.trim().is_empty() {
            above = line;
        }
    }
    if let Some((title, body)) = open {
        out.push((title, body.join("\n") + "\n"));
    }
    if out.is_empty()
        && [
            "def ",
            "class ",
            "import ",
            "from ",
            "function ",
            "fn ",
            "const ",
        ]
        .iter()
        .any(|w| text.trim_start().starts_with(w))
    {
        out.push((None, text.trim().to_owned() + "\n"));
    }
    out.retain(|(_, body)| !body.trim().is_empty());
    out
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
