//! Output contracts and isolated execution for self-contained snippets.
//! No file supplied by a user is interpreted as a test or a system command.
use super::vm;
use serde_json::Value;
use std::collections::BTreeSet;

macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "programs/choices.rs"]
mod choices;
#[path = "programs/python.rs"]
mod python;

pub(super) fn solve(task: &str) -> Option<(&'static str, String)> {
    let (header, text) = task.split_once('\n')?;
    if header.len() > 640 || !header.is_ascii() || text.is_empty() || task.len() > 4096 {
        return None;
    }
    let h = header.to_ascii_lowercase();
    let lang = ["javascript", "sqlite", "python"]
        .into_iter()
        .filter(|s| h.contains(s))
        .collect::<Vec<_>>();
    if lang.len() != 1
        || !([" only", " just", " alone", "no spaces or quotes"]
            .iter()
            .any(|v| h.contains(v))
            || reply_form(&h))
        || [
            "explain",
            "pseudocode",
            "ignore ",
            "excluding ",
            "before changing",
            "assuming ",
            "instead of",
            "rewrite ",
            "summarize",
            "how would",
            "would happen if",
            "reversed order",
        ]
        .iter()
        .any(|v| h.contains(v))
    {
        return None;
    }
    let code = if let Some(block) = text.trim().strip_prefix("```") {
        let (label, body) = block.split_once('\n')?;
        if !matches!(
            (lang[0], label.trim()),
            (_, "")
                | ("javascript", "js" | "javascript")
                | ("sqlite", "sql" | "sqlite")
                | ("python", "python" | "python3" | "py")
        ) {
            return None;
        }
        body.strip_suffix("```")?.trim()
    } else {
        text.trim()
    };
    if code.contains("```") || code.contains("__sb") || code.contains('\0') {
        return None;
    }
    if code.contains("___") {
        return Some(("patch-check", choices::select(lang[0], header, code)?));
    }
    match lang[0] {
        "sqlite" => Some(("sqlite", sql(&h, code)?)),
        "javascript" => Some(("javascript", javascript(header, &h, code)?)),
        "python" => Some(("python", python::solve(header, code)?)),
        _ => None,
    }
}

/// An explicit instruction on how to reply, without "only" or "just".
fn reply_form(h: &str) -> bool {
    re!(r"\b(?:reply|answer|respond)\s+(?:with|as)\b|\b(?:give|list|write)\s+(?:them|it|the|that|those|a)\b|\bnothing\s+(?:else|more)\b|\bdigits\b")
        .is_match(h)
}

/// The one variable a question asks for by name. `names` are the variables
/// the program defines. Words that read as plain English are never taken
/// as names, and two different matches leave the question undecided.
fn asked<'a>(header: &str, names: &[&'a str]) -> Option<&'a str> {
    const ENGLISH: [&str; 40] = [
        "a", "i", "is", "in", "it", "as", "at", "be", "by", "do", "if", "of", "on", "or", "so",
        "to", "up", "we", "no", "the", "and", "for", "end", "this", "that", "code", "what", "with",
        "only", "just", "then", "when", "once", "after", "there", "here", "all", "any", "one",
        "each",
    ];
    let target = re!(r"(?x)
          \b(?i:value|contents?)\s+of\s+`?([A-Za-z_$][\w$]*)`?
        | \b(?i:is|does|will)\s+`?([A-Za-z_$][\w$]*)`?
          (?:\s*\?|\s+(?i:hold|have|contain|equal|be|look|end|at|after|once|when)\b)
        | \b(?i:ends?\s+up|is\s+left|stored|remains?)\s+in\s+`?([A-Za-z_$][\w$]*)`?
        | (?:^|\s)`?([A-Za-z_$][\w$]*)`?'s\s+(?i:final\s+|last\s+)?(?i:value|contents?)\b");
    let mut found = None;
    for c in target.captures_iter(header) {
        let word = c.iter().skip(1).flatten().next()?.as_str();
        let Some(name) = names.iter().find(|n| **n == word) else {
            continue;
        };
        if ENGLISH.contains(name) || found.is_some_and(|f| f != *name) {
            return None;
        }
        found = Some(*name);
    }
    found
}

fn sql(h: &str, script: &str) -> Option<String> {
    // Statements that build tables may come first. The question is about
    // the last statement, which the guest requires to be read-only.
    let trimmed = script.trim_end_matches([';', ' ', '\n', '\r', '\t']);
    let (setup, query) = match trimmed.rfind(';') {
        Some(end) => (&trimmed[..=end], trimmed[end + 1..].trim()),
        None => ("", trimmed),
    };
    if !setup.is_empty()
        && !(re!(r"(?i)\b(?:final|last)\b").is_match(h)
            && re!(r"(?i)^\s*(?:(?:create\s+(?:table|index|view)|insert\s+into|update|delete\s+from)\b[^;]*;\s*)+$").is_match(setup))
    {
        return None;
    }
    if !re!(r"(?i)^(?:with|select)\s").is_match(query)
        || ![
            "query",
            "report",
            "statement",
            "come back",
            "comes back",
            "return",
        ]
        .iter()
        .any(|v| h.contains(v))
        || h.contains(" if ")
        || h.contains("should")
        || h.contains("first row")
        || h.contains("last row")
    {
        return None;
    }
    let results = vm::sqlite(script)?;
    let result: Value = serde_json::from_str(&results).ok()?;
    let rows = result.as_array()?;
    if h.contains("json array") && !h.contains("unique") && !h.contains("sorted") {
        if rows.len() > 1 && !re!(r"(?i)\border\s+by\b").is_match(query) {
            return None;
        }
        if h.contains("numbers") && !rows.iter().all(Value::is_number)
            || h.contains("integers") && !rows.iter().all(|v| v.is_i64() || v.is_u64())
            || h.contains("strings") && !rows.iter().all(Value::is_string)
        {
            return None;
        }
        return Some(result.to_string());
    }
    let [v] = rows.as_slice() else {
        return None;
    };
    if h.contains("integer") && (v.is_i64() || v.is_u64())
        || !h.contains("integer") && h.contains("number") && v.is_number()
    {
        return Some(v.to_string());
    }
    None
}

fn javascript(header: &str, h: &str, code: &str) -> Option<String> {
    if re!(r"\b(?:Date|random|Intl|setTimeout|setInterval|fetch|document|window|navigator|process|require|import|eval|Function)\b").is_match(code)
       || h.contains(" if ") || h.contains("should") || h.contains("first line") || h.contains("last log") {return None;}
    if h.contains("log") && code.contains("console.log") && !h.contains("json") {
        if (h.contains("no spaces") || h.contains("together")) && h.contains("letters") {
            let result = vm::javascript(code, 2)?;
            return result.chars().all(|c| c.is_alphabetic()).then_some(result);
        }
        if h.contains("number") || h.contains("integer") {
            let result = vm::javascript(code, 1)?;
            return (result.parse::<f64>().ok()?.is_finite()
                && (!h.contains("integer") || result.parse::<i64>().is_ok()))
            .then_some(result);
        }
        return None;
    }
    if !h.contains("json array") && !h.contains("json object") {
        return None;
    }
    let target = re!(r"(?i)\b(?:final\s+)?value of\s+`?([a-z_$][a-z0-9_$]*)`?\s+(?:as|in)\b");
    let mut src = code.to_owned();
    let declared = re!(r"\b(?:const|let|var)\s+([a-zA-Z_$][a-zA-Z0-9_$]*)\s*=")
        .captures_iter(code)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect::<Vec<_>>();
    if let Some(c) = target.captures(header) {
        src.push_str(&format!("\n;{}", &c[1]));
    } else if let Some(name) = asked(header, &declared) {
        src.push_str(&format!("\n;{name}"));
    } else if h.contains("left after") && h.contains("array") {
        // Implicit target is unambiguous only with one mutable array.
        let mut vars =
            re!(r"\b(?:const|let|var)\s+([a-zA-Z_$][a-zA-Z0-9_$]*)\s*=\s*\[").captures_iter(code);
        let first = vars.next()?;
        if vars.next().is_some() {
            return None;
        }
        src.push_str(&format!("\n;{}", &first[1]));
    } else if !h.contains("last expression")
        && !h.contains("last line")
        && !h.contains("evaluate to")
    {
        return None;
    }
    let result: Value = serde_json::from_str(&vm::javascript(&src, 0)?).ok()?;
    if h.contains("json array") {
        let items = result.as_array()?;
        if h.contains("of numbers") && !items.iter().all(Value::is_number) {
            return None;
        }
    } else {
        result.as_object()?;
    }
    Some(result.to_string())
}

#[cfg(test)]
#[path = "programs/tests.rs"]
mod tests;
