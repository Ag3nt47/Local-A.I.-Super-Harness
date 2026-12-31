//! Read the model's lines without running them: which of them sets what is
//! shown, and whether the value is worked out or just written down.

/// One statement. Every string in it is written as `0` and comments are gone.
pub(super) struct Line {
    pub(super) text: String,
    /// It runs once in any case: no loop, condition or function is around it.
    top: bool,
}

/// The statements of a program, in order.
pub(super) fn read(lang: &str, code: &str) -> Vec<Line> {
    let python = lang == "python";
    let (mut lines, mut text) = (Vec::new(), String::new());
    // Open brackets: `true` for a block of statements.
    let mut open: Vec<bool> = Vec::new();
    let mut indented = code.starts_with([' ', '\t']);
    // The end of a line ends the last statement too.
    let code = format!("{code}\n");
    let mut rest = code.as_str();
    while let Some(c) = rest.chars().next() {
        let within = open.contains(&false);
        let mut next = &rest[c.len_utf8()..];
        let remark = match lang {
            "python" => c == '#',
            "javascript" => rest.starts_with("//"),
            _ => rest.starts_with("--"),
        };
        if remark {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            continue;
        }
        if !python && rest.starts_with("/*") {
            rest = rest.split_once("*/").map_or("", |(_, after)| after);
            continue;
        }
        let mut done = false;
        match c {
            '"' | '\'' | '`' => {
                let (inner, after) = string(lang, rest);
                let filled = c == '`' && inner.contains("${");
                text.push_str(if filled { "_filled" } else { "0" });
                next = after;
            }
            '{' if !python && !within && !text.trim_end().ends_with(['=', '(', ',', ':', '[']) => {
                done = true;
            }
            '(' | '[' | '{' => {
                open.push(false);
                text.push(c);
            }
            ')' | ']' | '}' if within => {
                open.pop();
                text.push(c);
            }
            ';' | '\n' if !within => done = true,
            '}' => done = true,
            c => text.push(c),
        }
        if done || next.is_empty() {
            let top = open.is_empty() && !(python && indented);
            let text = std::mem::take(&mut text).trim().to_owned();
            if !text.is_empty() {
                lines.push(Line { text, top });
            }
            match c {
                '{' if done => open.push(true),
                '}' if done => drop(open.pop()),
                '\n' => indented = next.starts_with([' ', '\t']),
                _ => (),
            }
        }
        rest = next;
    }
    lines
}

/// What stands inside the string that `text` starts with, and what follows.
fn string<'a>(lang: &str, text: &'a str) -> (&'a str, &'a str) {
    let quote = &text[..1];
    let triple = quote.repeat(3);
    let end = match lang == "python" && text.starts_with(&triple) {
        true => triple.as_str(),
        false => quote,
    };
    let body = &text[end.len()..];
    let mut from = 0;
    while let Some(c) = body[from..].chars().next() {
        if body[from..].starts_with(end) {
            return (&body[..from], &body[from + end.len()..]);
        }
        from += c.len_utf8();
        if c == '\\' && lang != "sqlite" {
            from += body[from..].chars().next().map_or(0, char::len_utf8);
        }
    }
    (body, "")
}

/// The variable that a statement sets, and what it sets it to.
fn set(text: &str) -> Option<(&str, &str)> {
    let set =
        re!(r"(?s)^(?:(?:const|let|var)\s+)?([A-Za-z_$][\w$]*)\s*(?::[^=]+)?=\s*([^=>\s].*)$")
            .captures(text)?;
    let target = set.get(1)?.as_str();
    // "else: x = 3" is no annotated variable.
    (!matches!(target, "else" | "try" | "finally")).then_some((target, set.get(2)?.as_str()))
}

fn mentions(text: &str, name: &str) -> bool {
    re!(r"[A-Za-z_$][\w$]*")
        .find_iter(text)
        .any(|word| word.as_str() == name)
}

/// Whether some statement writes something out.
pub(super) fn writes(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|line| re!(r"\b(?:print|console\s*\.\s*log)\s*\(").is_match(&line.text))
}

/// Whether one of the statements sets `name` in any case.
pub(super) fn sets(lines: &[Line], name: &str) -> bool {
    lines
        .iter()
        .any(|line| line.top && set(&line.text).is_some_and(|(target, _)| target == name))
}

/// Whether the last statement sets or changes `name`. Whatever comes after
/// such a change would be what the model wanted to see.
pub(super) fn ends_on(lines: &[Line], name: &str) -> bool {
    let target = re!(
        r"^(?:(?:for|if|elif|else|while)\b.*?[):]\s*)?([A-Za-z_$][\w$]*)\s*(?:[-+*/%|&^<>]*=[^=>]|\.|\[|\+\+|--)"
    );
    lines
        .last()
        .and_then(|line| target.captures(&line.text))
        .is_some_and(|c| &c[1] == name)
}

/// Whether what is shown was written down as it is: `shown` names a value,
/// and without it the last statement shows one.
pub(super) fn written(lines: &[Line], shown: Option<&str>) -> bool {
    if let Some(shown) = shown {
        return plain(lines, shown);
    }
    let Some((last, above)) = lines.split_last() else {
        return false;
    };
    let args = re!(r"(?is)^(?:(?:print|console\s*\.\s*log)\s*(\(.*\))|select\s+(.*))$");
    args.captures(&last.text)
        .and_then(|c| c.get(1).or(c.get(2)))
        .is_some_and(|args| last.top && plain(above, args.as_str()))
}

/// Whether an expression holds only written values and names that stand for
/// such. A sum or a call is worked out, even one of written values.
fn plain(above: &[Line], text: &str) -> bool {
    let text = re!(
        r"\b(?:\d[\d_]*(?:\.\d+)?(?:[eE][-+]?\d+)?|True|False|None|true|false|null|undefined)\b"
    )
    .replace_all(text, "0");
    // Another type is still the same value, and so is the key of an object.
    let text = re!(r"\b(?:int|str|float|String|Number)\s*\(([^(),]*)\)").replace_all(&text, "($1)");
    let text = re!(r"([{,]\s*)[A-Za-z_$][\w$]*\s*:").replace_all(&text, "${1}0:");
    let text = re!(r"[A-Za-z_$][\w$]*").replace_all(&text, |c: &regex::Captures| {
        if stands_for_plain(above, &c[0]) {
            "0".to_owned()
        } else {
            c[0].to_owned()
        }
    });
    re!(r"^[\s\[\](){},:0+-]*[0\]})][\s\]}),]*$").is_match(&text)
        && !re!(r"[0\])}]\s*[-+\[(]").is_match(&text)
}

fn stands_for_plain(above: &[Line], name: &str) -> bool {
    for (at, line) in above.iter().enumerate().rev() {
        if !mentions(&line.text, name) {
            continue;
        }
        match set(&line.text) {
            Some((target, value)) if target == name => {
                return line.top && plain(&above[..at], value);
            }
            // It is only read here.
            Some((_, value)) if !value.contains('(') => (),
            _ if writes(std::slice::from_ref(line)) => (),
            _ => return false,
        }
    }
    false
}
