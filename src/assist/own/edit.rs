//! Read the block in which a model changes the program. The host reads the
//! `edit` lines as text and never runs them. Everything else in the block
//! goes to the sandbox.

/// The only fenced block of a reply, when its language is the program's. A
/// missing end fence is fine.
pub(super) fn block<'a>(lang: &str, text: &'a str) -> Option<&'a str> {
    let fences = re!(r"(?m)^[ \t]*```([^\n`]*)$\n?")
        .captures_iter(text)
        .filter_map(|c| Some((c.get(0)?, c.get(1)?.as_str().trim())))
        .collect::<Vec<_>>();
    let (open, label, end) = match fences.as_slice() {
        [(open, label)] => (open, label, text.len()),
        [(open, label), (close, "")] => (open, label, close.start()),
        _ => return None,
    };
    let known: &[&str] = match lang {
        "python" => &["", "python", "python3", "py"],
        "javascript" => &["", "js", "javascript"],
        _ => &["", "sql", "sqlite"],
    };
    known
        .contains(&label.to_ascii_lowercase().as_str())
        .then(|| &text[open.end()..end])
}

/// The changes, each as old and new text.
pub(super) type Edits = Vec<(String, String)>;

/// The `edit` lines at the top of a block, and the lines below them. `None`
/// when one of them is anything but two string literals.
pub(super) fn read<'a>(lang: &str, body: &'a str) -> Option<(Edits, &'a str)> {
    let mut edits = Vec::new();
    let mut rest = body;
    loop {
        rest = skipped(lang, rest);
        let Some(call) = re!(r"^edit\s*\(").find(rest) else {
            return Some((edits, rest));
        };
        let (old, after) = literal(lang, rest[call.end()..].trim_start())?;
        let after = after.trim_start().strip_prefix(',')?.trim_start();
        let (new, after) = literal(lang, after)?;
        let after = after.trim_start();
        let after = after.strip_prefix(',').unwrap_or(after).trim_start();
        let after = after
            .strip_prefix(')')?
            .trim_start_matches([' ', '\t', ';']);
        let end = after.find('\n').unwrap_or(after.len());
        if !after[..end].trim().is_empty() && !after.starts_with(remark(lang)) {
            return None;
        }
        edits.push((old, new));
        rest = &after[end..];
    }
}

/// What starts a comment.
fn remark(lang: &str) -> &'static str {
    match lang {
        "python" => "#",
        "javascript" => "//",
        _ => "--",
    }
}

/// The text after its leading blank lines and comments.
fn skipped<'a>(lang: &str, text: &'a str) -> &'a str {
    let mut rest = text.trim_start();
    while rest.starts_with(remark(lang)) {
        rest = rest.split_once('\n').map_or("", |(_, r)| r).trim_start();
    }
    rest
}

/// The string literal that `text` starts with, and what follows it. `None`
/// for one that would have to be evaluated or that uses a rare escape.
fn literal<'a>(lang: &str, text: &'a str) -> Option<(String, &'a str)> {
    let quote = text.chars().next()?;
    if !matches!(quote, '"' | '\'') && !(quote == '`' && lang == "javascript") {
        return None;
    }
    let triple = quote.to_string().repeat(3);
    let long = lang == "python" && text.starts_with(&triple);
    let end = if long { triple } else { quote.to_string() };
    let doubled = end.repeat(2);
    let mut rest = &text[end.len()..];
    let mut value = String::new();
    loop {
        // SQL writes a quote inside a text twice and knows no escapes.
        if let Some(after) = rest.strip_prefix(&doubled).filter(|_| lang == "sqlite") {
            value.push(quote);
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix(&end) {
            return Some((value, after));
        }
        let mut chars = rest.chars();
        match chars.next()? {
            '\\' if lang != "sqlite" => match chars.next()? {
                'n' => value.push('\n'),
                't' => value.push('\t'),
                c @ ('\\' | '\'' | '"') => value.push(c),
                c if c.is_ascii_digit() || "abfrvxuUN\n".contains(c) => return None,
                c if lang == "python" => value.extend(['\\', c]),
                c => value.push(c),
            },
            '\n' if !long && matches!(quote, '"' | '\'') && lang != "sqlite" => return None,
            '$' if quote == '`' && chars.as_str().starts_with('{') => return None,
            c => value.push(c),
        }
        rest = chars.as_str();
    }
}

/// The program with every change made in order. `None` unless each old text
/// names exactly one place.
pub(super) fn apply(code: &str, edits: &[(String, String)]) -> Option<String> {
    let mut code = code.to_owned();
    for (old, new) in edits {
        let first = old.chars().next()?;
        let at = code.find(old.as_str())?;
        if code[at + first.len_utf8()..].contains(old.as_str()) {
            return None;
        }
        code.replace_range(at..at + old.len(), new);
    }
    Some(code)
}

/// A value that is written out, as JSON text. `None` for anything that has
/// to be computed.
pub(super) fn constant(lang: &str, text: &str) -> Option<String> {
    if serde_json::from_str::<serde_json::Value>(text).is_ok() {
        return Some(text.to_owned());
    }
    let (value, after) = literal(lang, text)?;
    after
        .is_empty()
        .then(|| serde_json::Value::from(value).to_string())
}

/// The end of the bracket that `text` starts with, and whether a comma
/// stands directly inside it.
pub(super) fn enclosed(text: &str) -> Option<(usize, bool)> {
    let (mut open, mut comma, mut quote) = (Vec::new(), false, None);
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match (quote, c) {
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => (),
            (None, '"' | '\'' | '`') => quote = Some(c),
            (None, '(') => open.push(')'),
            (None, '[') => open.push(']'),
            (None, '{') => open.push('}'),
            (None, ')' | ']' | '}') => {
                if open.pop() != Some(c) {
                    return None;
                }
            }
            (None, ',') if open.len() == 1 => comma = true,
            _ => (),
        }
        if open.is_empty() {
            return (at > 0).then_some((at + c.len_utf8(), comma));
        }
    }
    None
}

/// The model's lines with two common slips put right: the value is printed
/// and not set, or a variable has a name that the sandbox refuses. `code`
/// is the program above them and stays as it is.
pub(super) fn repaired(lang: &str, code: &str, rest: &str) -> Option<String> {
    let set = printed(rest);
    let base = set.as_deref().unwrap_or(rest);
    if lang == "python" {
        if let Some(named) = renamed(code, base) {
            return Some(named);
        }
    }
    set
}

/// A last line `print(x)` as `answer = x`.
fn printed(rest: &str) -> Option<String> {
    let rest = rest.trim_end().trim_end_matches(';');
    let start = rest.rfind('\n').map_or(0, |at| at + 1);
    let call = re!(r"^(?:print|console\.log)\s*(\(.+\))$").captures(&rest[start..])?;
    let value = &call[1];
    let one = enclosed(value) == Some((value.len(), false));
    (one && !value.starts_with("(*")).then(|| format!("{}answer = {value}", &rest[..start]))
}

/// The lines with a plain variable `time` or `id` under another name. `None`
/// where the word could be more than that variable.
fn renamed(code: &str, rest: &str) -> Option<String> {
    let set = re!(r"(?m)^[ \t]*(?:for[ \t]+)?(?:time|id)\s*(?:[-+*/]?=(?:[^=]|$)|in\b)");
    let word = re!(r"\b(time|id)\b");
    let texts = re!(r#""(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'"#);
    let other = re!(r"\bimport\b|\.\s*(?:time|id)\b|[(,]\s*(?:time|id)\s*=(?:[^=]|$)");
    if !set.is_match(rest)
        || other.is_match(rest)
        || texts
            .find_iter(rest)
            .any(|text| word.is_match(text.as_str()))
        || re!(r"\b(?:time|id)_\b").is_match(&format!("{code}\n{rest}"))
    {
        return None;
    }
    Some(word.replace_all(rest, "${1}_").into_owned())
}
