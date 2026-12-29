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
    let (first, text) = task.split_once('\n')?;
    if first.len() > 1200 || text.is_empty() || task.len() > 4096 {
        return None;
    }
    let header = plain(first)?;
    let header = header.as_str();
    let h = header.to_ascii_lowercase();
    let lang = [
        ("javascript", re!(r"javascript|\bnode\.?js\b|\bjs\b")),
        ("sqlite", re!(r"sqlite")),
        ("python", re!(r"python")),
    ]
    .into_iter()
    .filter(|(_, name)| name.is_match(&h))
    .map(|(lang, _)| lang)
    .collect::<Vec<_>>();
    if lang.len() != 1
        || !reply_form(&h)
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
    if let Some(blanked) = choices::blanked(code) {
        return Some(("patch-check", choices::select(lang[0], header, &blanked)?));
    }
    // A bracketed aside about the reply form is not part of the question.
    // Neither is a note on how to write a sign or on what to leave out.
    // An aside about anything else stays, since it may change the question.
    let notes = re!(r"(?x)
          \s*\((?i:keep|include|with|without|no|omit|drop)\b[^()]*
          \b(?i:sign|quotes?|quotation|brackets?|commas?|spaces?|minus|explanation|commentary|punctuation
            |units?|labels?|prefix|period|full\s+stop|backticks|markdown|formatting|whitespace|padding)\b[^()]*\)
        | ,?\s+(?i:including|with|keeping|and\s+keep|and\s+include)\s+(?i:a|the|its|any)\s+(?i:leading\s+)?
          (?i:minus\s+|negative\s+)?sign
          (?:\s+if\s+(?i:it\s+has\s+one|there\s+is\s+one|present|negative|needed|it\s+is\s+negative))?
        | ,?\s+(?i:and\s+|with\s+|but\s+)?(?i:without|with\s+no|no)\s+(?i:any\s+|the\s+|surrounding\s+|extra\s+|other\s+|additional\s+|further\s+)*
          (?i:quotes|quotation\s+marks|explanation|commentary|comments?|text|prose|words|code\s+fences?|backticks|markdown|formatting|preamble|labels?)\b");
    let stripped = notes.replace_all(header, "");
    let header = stripped.as_ref();
    match lang[0] {
        "sqlite" => Some(("sqlite", sql(header, code)?)),
        "javascript" => Some(("javascript", javascript(header, code)?)),
        "python" => Some(("python", python::solve(header, code)?)),
        _ => None,
    }
}

/// The question line in plain ASCII. Typographic quotes, dashes and arrows
/// become their keyboard forms. Any other character leaves the line unread.
fn plain(header: &str) -> Option<String> {
    let mut text = String::with_capacity(header.len());
    for c in header.chars() {
        match c {
            '\u{2018}' | '\u{2019}' => text.push('\''),
            '\u{201c}' | '\u{201d}' => text.push('"'),
            '\u{2013}' | '\u{2014}' | '\u{2212}' => text.push('-'),
            '\u{2026}' => text.push_str("..."),
            '\u{2192}' => text.push_str("->"),
            '\u{a0}' => text.push(' '),
            c if c.is_ascii() => text.push(c),
            _ => return None,
        }
    }
    Some(text)
}

/// A request for the bare answer, in any of its usual wordings.
fn reply_form(h: &str) -> bool {
    [" only", " just", " alone", "no spaces or quotes"]
        .iter()
        .any(|v| h.contains(v))
        || re!(r"(?x)
          \b(?:reply|answer|respond)\s+(?:with|as|using|in)\b
        | \b(?:reply|answer|respond|choose|pick)\s+(?:one\s+of\s+)?[a-h](?:,|\s+or\b)
        | \b(?:give|list|write|state|report|provide|supply|enter|type)\s+(?:me\s+)?
          (?:them|it|the|that|those|these|a|an|its|their|out|one|your)\b
        | \bnothing\s+(?:else|more|but)\b | \bdigits\b | \bby\s+itself\b | \bon\s+its\s+own\b
        | \bno\s+(?:explanation|commentary|prose|extra|other|additional|further|preamble|words)\b
        | \b(?:single|one)\s+(?:letter|word|line|number|integer)\b | \bexactly\b | \bverbatim\b")
        .is_match(h)
}

/// The story before the question, and the question with everything after
/// it. Only the second part says what is asked and how to reply.
fn parts(header: &str) -> (&str, &str) {
    let bytes = header.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        if matches!(bytes[i], b'.' | b'?' | b'!') {
            let mut next = i + 1;
            while matches!(bytes.get(next), Some(b'"' | b'\'' | b')')) {
                next += 1;
            }
            let gap = next;
            while bytes.get(next) == Some(&b' ') {
                next += 1;
            }
            // A full stop ends a sentence where a capital or a quoted or
            // bracketed word follows. A question mark always does.
            let opens = bytes.get(next).is_none_or(|b| {
                b.is_ascii_uppercase() || matches!(b, b'`' | b'\'' | b'"' | b'[' | b'(')
            });
            if next == bytes.len() || next > gap && (opens || bytes[i] == b'?') {
                if bytes[i] == b'?' {
                    return header.split_at(start);
                }
                start = next;
                i = next;
                continue;
            }
        }
        i += 1;
    }
    ("", header)
}

/// A story that sets a condition for the run or edits the program. The
/// code as shown would then answer a different question.
fn staged(lead: &str) -> bool {
    re!(r"(?x)
          \b(?:suppose|supposing|assum\w+|imagin\w+|pretend\w*|instead|rather\s+than|hypothetical\w*
            |what\s+if|were\s+to|had\s+been)\b
        | \b(?:line|statement|call|print|loop|argument|code|program|script|function|snippet)\b[^.?!]{0,40}
          \b(?:removed|deleted|commented|changed|replaced|edited|modified|altered|swapped)\b
        | (?:^|[.?!]\s+)(?:now\s+|then\s+|first\s+|next\s+)?
          (?:remove|delete|drop|comment|change|replace|swap|insert|add|edit|modify|alter|skip|set|let
            |take|consider|say|run|call|pass|feed|use|treat|stop)\b
        | \b(?:if|unless)\b
        | \s=\s")
    .is_match(lead)
}

/// A question about a run that differs from the code as shown.
fn conditional(f: &str) -> bool {
    [
        " if ",
        "unless ",
        "suppose",
        "assum",
        "imagin",
        "instead",
        "rather than",
        "before ",
        "skip ",
        "without ",
        "first line",
        " were ",
        "had been",
        " = ",
        "should",
        "at the point",
        "at that point",
        "partway",
        "midway",
        "halfway",
        "initially",
        "originally",
        "at the start",
        "at the beginning",
        "to begin with",
    ]
    .iter()
    .any(|v| f.contains(v))
        // Another input than the one the program uses, or an edited program.
        || re!(r"(?x)\b(?:when|once|if)\s+(?:it\s+is\s+|it's\s+)?(?:called|given|passed|invoked|fed|applied|run\s+(?:with|on))\b
            | \b(?:for|with|on|given)\s+(?:an?\s+|the\s+)?(?:input|argument|parameter)s?\b
            | \b(?:replac\w+|chang\w+|remov\w+|delet\w+|swapp\w+|modif\w+|alter\w+|edit\w+|comment\w*\s+out
                |set\s+to|twice|again)\b")
        .is_match(f)
        // "when n is 7", but not "when it is run".
        || re!(r"\b(?:when|while|where|with|given)\s+`?([\w.\[\]]+)`?\s+(?:is|are|equals?|being|as|=)\s")
            .captures_iter(f)
            .any(|c| {
                !matches!(
                    &c[1],
                    "it" | "this" | "that" | "everything" | "all" | "there" | "execution" | "one"
                )
            })
        || f.contains("would ")
            && [
                " for ", " with ", " given ", " when ", " after ", "chang", "remov", "replac",
            ]
            .iter()
            .any(|v| f.contains(v))
}

/// A reply that is something worked out from the result: a part of it, a
/// count, another notation, or a judgement about it.
fn derived(f: &str) -> bool {
    re!(r"(?x)
          \b(?:first|last|second|third|middle|final|top|bottom)\s+(?:\w+\s+)?
          (?:number|integer|digit|character|letter|word|element|item|entry|row|token|part|half
            |two|three|four|five|column)s?\b
        | \b(?:sum|total|product|average|mean|count|length|number|maximum|minimum|largest|smallest
            |biggest|type)\s+of\s+(?:the\s+|all\s+)?
          (?:printed|output|logged|returned|resulting|values|numbers|integers|digits|lines|rows|items
            |elements|characters|letters|words)
        | \bhow\s+many\s+(?:lines|rows|records|results|columns|entries|numbers|integers|items|elements
            |values|characters|times)\b
        | \bhow\s+(?:long|often|much)\b | \blength\b | \bline\s+\d+\b | \btype\s+of\b
        | \b(?:first|second|third|last|next|each|every)\s+time\b
        | \b(?:printed|logged|shown|comes?|appears?|output|returned)\s+(?:first|last|next)\b
        | \b(?:after|at|during|in|on|by|until|through)\s+(?:the\s+|just\s+|only\s+)?
          (?:first|second|third|1st|2nd|3rd|next|previous|initial|single|one|two|three|four|five|\d+)\s+
          (?:loops?|iterations?|pass|passes|calls?|steps?|rounds?|swaps?|assignments?|appends?|push|pushes)\b
        | \b(?:sorted|in\s+reverse|reversed|rounded|round\s+(?:it|them|to)|upper\s?case|lower\s?case
            |capitali[sz]ed|truncat\w+|decimal\s+places?|percentage|in\s+hex|in\s+binary|yes\s+or\s+no
            |one\s+per\s+line|separate\s+lines|each\s+on|newline|whether|why)\b")
    .is_match(f)
        || {
            // A yes-or-no question, unless it only asks politely.
            let mut words = f.split_whitespace();
            match (words.next(), words.next()) {
                (Some("can" | "could" | "will" | "would"), Some("you")) => false,
                (Some(first), _) => matches!(
                    first,
                    "is" | "are" | "does" | "do" | "did" | "can" | "could" | "will" | "has"
                        | "have" | "was" | "were"
                ),
                _ => false,
            }
        }
}

/// What the reply must look like.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Array,
    Object,
    Json,
    Integers,
    Integer,
    Number,
    Truth,
    Text,
}

impl Form {
    fn read(f: &str) -> Self {
        if f.contains("json") {
            if f.contains("json array") || f.contains("json list") {
                Self::Array
            } else if f.contains("json object") {
                Self::Object
            } else {
                Self::Json
            }
        } else if f.contains("integers") || f.contains("numbers") {
            Self::Integers
        } else if re!(r"\binteger\b|\bdigits\b|\bwhole\s+number\b").is_match(f) {
            Self::Integer
        } else if re!(r"\bnumber\b|\bnumeric\b").is_match(f) {
            Self::Number
        } else if f.contains("true or false") || f.contains("boolean") {
            Self::Truth
        } else {
            Self::Text
        }
    }

    /// Whether a JSON value has the stated shape, item kind and length.
    fn holds(self, f: &str, value: &Value) -> bool {
        let shape = match (self, value) {
            (Self::Array | Self::Json, Value::Array(items)) => {
                (!f.contains("integers") || items.iter().all(|v| v.is_i64() || v.is_u64()))
                    && (!f.contains("numbers") || items.iter().all(Value::is_number))
                    && (!f.contains("strings") || items.iter().all(Value::is_string))
                    && stated_count(f).is_none_or(|n| n == items.len())
            }
            (Self::Object | Self::Json, Value::Object(_)) => true,
            _ => false,
        };
        shape && !f.contains("unique") && !f.contains("sorted")
    }

    /// Whether one line of output is the whole reply in the stated form.
    fn shows(self, f: &str, value: &str) -> bool {
        if value.trim() != value || value.contains('\n') || value.is_empty() {
            return false;
        }
        // A separator or quoting the output does not have.
        if f.contains("comma") && !value.contains(',')
            || f.contains("quot") && value.contains(['\'', '"'])
        {
            return false;
        }
        let integer = |v: &str| v.parse::<i128>().is_ok();
        let counted = || stated_count(f).is_none_or(|n| n == value.split(' ').count());
        match self {
            Self::Array | Self::Object | Self::Json => {
                serde_json::from_str(value).is_ok_and(|parsed| self.holds(f, &parsed))
            }
            Self::Integers => value.split(' ').all(integer) && counted(),
            Self::Integer => integer(value),
            Self::Number => integer(value) || re!(r"^-?\d+\.\d+$").is_match(value),
            Self::Truth => matches!(value, "True" | "False" | "true" | "false"),
            // The reply instruction must name the output itself.
            Self::Text => {
                let said = f.split_once('?').map_or(f, |(_, after)| after);
                let said = if said.trim().is_empty() { f } else { said };
                counted()
                    && re!(
                        r"(?x)\b(?:line|output|string|exact|exactly|text|print\w*|word|characters?
                        |letters|result|value|sequence|display\w*|shown|log\w*)\b
                        | nothing\s+(?:else|more)"
                    )
                    .is_match(said)
            }
        }
    }
}

/// "the three integers", "two numbers", "six values".
fn stated_count(f: &str) -> Option<usize> {
    let c = re!(r"\b(two|three|four|five|six|seven|eight|nine|ten|[2-9])\s+(?:[\w-]+\s+)?(?:integers|numbers|values|items|tokens|words|strings|parts|fields|results)\b")
        .captures(f)?;
    const WORDS: [&str; 9] = [
        "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    WORDS
        .iter()
        .position(|w| *w == &c[1])
        .map(|i| i + 2)
        .or_else(|| c[1].parse().ok())
}

/// A question about what the program writes out.
fn printing(f: &str) -> bool {
    re!(
        r"(?x)print|output|display|c(?:o|a)mes?\s+out|\bshow(?:n|s)?\b|stdout|\breport|\bemit
        |\bwrit(?:e|es|ten)\s+(?:to|out|on)\b|\bappears?\b|\bconsole\b|\bscreen\b|\bterminal\b"
    )
    .is_match(f)
}

/// A complete value at the start of `text`: a bracketed value with balanced
/// brackets, a quoted string, a number or a keyword.
fn literal(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    match *bytes.first()? {
        b'[' | b'(' | b'{' | b'\'' | b'"' => {
            let (mut depth, mut quote, mut i) = (0usize, None, 0);
            while let Some(&b) = bytes.get(i) {
                match quote {
                    Some(_) if b == b'\\' => i += 1,
                    Some(q) if b == q => quote = None,
                    Some(_) => (),
                    None => match b {
                        b'\'' | b'"' => quote = Some(b),
                        b'[' | b'(' | b'{' => depth += 1,
                        b']' | b')' | b'}' => depth = depth.checked_sub(1)?,
                        _ => (),
                    },
                }
                if depth == 0 && quote.is_none() {
                    return text.get(..=i);
                }
                i += 1;
            }
            None
        }
        _ => re!(r"^(?:-?\d+(?:\.\d+)?|True|False|None|true|false|null|undefined)\b")
            .find(text)
            .map(|m| m.as_str()),
    }
}

/// Every call of one of `names` written out in `text` with its arguments.
/// A name that is part of a longer word or a method call does not count.
fn calls<'a>(text: &'a str, names: &[&str]) -> Vec<(usize, &'a str)> {
    let mut found = Vec::new();
    for name in names {
        let needle = format!("{name}(");
        let mut at = 0;
        while let Some(offset) = text.get(at..).and_then(|rest| rest.find(&needle)) {
            let start = at + offset;
            at = start + needle.len();
            let joined = text[..start]
                .bytes()
                .last()
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'$'));
            if let Some(arguments) = literal(&text[start + name.len()..]).filter(|_| !joined) {
                found.push((start, &text[start..start + name.len() + arguments.len()]));
            }
        }
    }
    found.sort_unstable();
    found
}

/// The one variable a question asks for by name. `names` are the variables
/// the program defines. Words that read as plain English are never taken
/// as names, and two different matches leave the question undecided.
fn asked<'a>(header: &str, names: &[&'a str]) -> Option<&'a str> {
    const ENGLISH: [&str; 70] = [
        "a",
        "i",
        "is",
        "in",
        "it",
        "as",
        "at",
        "be",
        "by",
        "do",
        "if",
        "of",
        "on",
        "or",
        "so",
        "to",
        "up",
        "we",
        "no",
        "the",
        "and",
        "for",
        "end",
        "this",
        "that",
        "code",
        "what",
        "with",
        "only",
        "just",
        "then",
        "when",
        "once",
        "after",
        "there",
        "here",
        "all",
        "any",
        "one",
        "each",
        "left",
        "printed",
        "shown",
        "returned",
        "displayed",
        "written",
        "logged",
        "produced",
        "next",
        "true",
        "false",
        "empty",
        "done",
        "you",
        "going",
        "wrong",
        "being",
        "also",
        "not",
        "now",
        "still",
        "ever",
        "even",
        "about",
        "more",
        "less",
        "last",
        "first",
        "final",
        "over",
    ];
    // Each wording is tried by itself, so that a word one of them passes
    // over is still there for the next.
    let wordings = [
        re!(
            r"\b(?i:value|contents?)\s+(?i:of|in|inside|held\s+by|stored\s+in)\s+(?i:the\s+(?:variable\s+|list\s+|array\s+)?)?`?([A-Za-z_$][\w$]*)`?"
        ),
        re!(r"(?x)\b(?i:is|does|will|did|has)\s+`?([A-Za-z_$][\w$]*)`?
          (?:\s*\?|\s+(?i:hold|have|contain|equal|be|look|end|at|after|once|when|become|store|keep|as|afterwards|finally|bound|set|assigned|refer|point)\b)"),
        re!(
            r"\b(?i:ends?\s+up|is\s+left|stored|remains?|sits?|is\s+held|is\s+kept|lands?)\s+in(?:side)?\s+`?([A-Za-z_$][\w$]*)`?"
        ),
        re!(
            r"(?:^|\s)`?([A-Za-z_$][\w$]*)`?'s\s+(?i:final\s+|last\s+|end\s+|resulting\s+)?(?i:value|contents?)\b"
        ),
        re!(
            r"\b(?i:list|dict|dictionary|array|tuple|string|variable|object|mapping|deque|counter)\s+`?([A-Za-z_$][\w$]*)`?(?:[\s?,.]|$)"
        ),
        re!(
            r"\b(?i:what|which\s+\w+)\s+`?([A-Za-z_$][\w$]*)`?\s+(?i:is|holds|contains|equals|ends|looks|becomes|stores|has)\b"
        ),
        re!(r"\b(?i:give|write|report|state|show|provide)\s+`?([A-Za-z_$][\w$]*)`?\s+(?i:as|in)\b"),
        re!(r"`([A-Za-z_$][\w$]*)`"),
    ];
    let mut found = None;
    for c in wordings.iter().flat_map(|w| w.captures_iter(header)) {
        let word = c.get(1)?.as_str();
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

fn sql(header: &str, script: &str) -> Option<String> {
    let h = header.to_ascii_lowercase();
    let (lead, focus) = parts(header);
    let f = focus.to_ascii_lowercase();
    // Statements that build tables may come first. The question is about
    // the last statement, which the guest requires to be read-only.
    let trimmed = script.trim_end_matches([';', ' ', '\n', '\r', '\t']);
    let (setup, query) = match trimmed.rfind(';') {
        Some(end) => (&trimmed[..=end], trimmed[end + 1..].trim()),
        None => ("", trimmed),
    };
    if !setup.is_empty()
        && !(re!(r"(?i)\b(?:final|last)\b").is_match(&h)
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
            "select",
            "result",
            "rows",
            "produce",
            "output",
            "give",
        ]
        .iter()
        .any(|v| h.contains(v))
        || staged(&lead.to_ascii_lowercase())
        || conditional(&f)
        || derived(&f)
    {
        return None;
    }
    let results = vm::sqlite(script)?;
    let result: Value = serde_json::from_str(&results).ok()?;
    let rows = result.as_array()?;
    let form = Form::read(&f);
    if form == Form::Array {
        // Without a stated order the rows could come in any.
        if rows.len() > 1 && !re!(r"(?i)\border\s+by\b").is_match(query) {
            return None;
        }
        return form.holds(&f, &result).then(|| result.to_string());
    }
    let [v] = rows.as_slice() else {
        return None;
    };
    match (form, v) {
        (Form::Integer, _) if v.is_i64() || v.is_u64() => Some(v.to_string()),
        (Form::Number, Value::Number(_)) => Some(v.to_string()),
        (Form::Text, Value::String(text)) => (form.shows(&f, text)
            && re!(r"\b(?:string|text|word|name|value)\b").is_match(&f))
        .then(|| text.clone()),
        _ => None,
    }
}

// Console output is rebuilt from `String(x)`. A negative zero or a BigInt
// would print differently there, so either one spoils the output with a
// control character, which no answer may contain.
const CONSOLE: &str = "globalThis.String = new Proxy(String, { apply(f, me, a) {\
 const x = a[0];\
 if (a.length === 3 && Array.isArray(a[2]) && (Object.is(x, -0) || typeof x === 'bigint')) return '\\u0001';\
 return Reflect.apply(f, me, a); } });\n";

fn javascript(header: &str, code: &str) -> Option<String> {
    let (lead, focus) = parts(header);
    let f = focus.to_ascii_lowercase();
    if re!(r"\b(?:Date|random|Intl|setTimeout|setInterval|fetch|document|window|navigator|process|require|import|eval|Function)\b").is_match(code)
        || staged(&lead.to_ascii_lowercase())
        || conditional(&f)
        || derived(&f)
        || f.contains("last log")
    {
        return None;
    }
    let form = Form::read(&f);
    let declared = re!(r"\b(?:const|let|var)\s+([a-zA-Z_$][a-zA-Z0-9_$]*)\s*=")
        .captures_iter(code)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect::<Vec<_>>();
    let named = re!(r"(?i)\b(?:final\s+)?value of\s+`?([a-z_$][a-z0-9_$]*)`?\s+(?:as|in)\b")
        .captures(focus)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .or_else(|| asked(focus, &declared));
    let logs = code.contains("console.log");
    let shows = printing(&f) || re!(r"\blog").is_match(&f);
    if logs && shows && !matches!(form, Form::Array | Form::Object | Form::Json) {
        // The same words could ask for a variable or for the console.
        // The guard below stands in for `String`, which a program could
        // notice only by comparing a constructor with it.
        if named.is_some() || re!(r#"[.\['"]constructor\b"#).is_match(code) {
            return None;
        }
        if (f.contains("no spaces") || f.contains("together")) && f.contains("letters") {
            let result = vm::javascript(code, 2)?;
            return result.chars().all(|c| c.is_alphabetic()).then_some(result);
        }
        // A format string in the first argument is expanded by Node.
        if re!(r#"console\.log\(\s*['"`][^'"`\n]*%[sdifoOjc]"#).is_match(code) {
            return None;
        }
        let result = vm::javascript(&format!("{CONSOLE}{code}"), 1)?;
        return form.shows(&f, &result).then_some(result);
    }
    let mut src = code.to_owned();
    if let Some(name) = named {
        src.push_str(&format!("\n;{name}"));
    } else if f.contains("left after") && f.contains("array") {
        // Implicit target is unambiguous only with one mutable array.
        let mut vars =
            re!(r"\b(?:const|let|var)\s+([a-zA-Z_$][a-zA-Z0-9_$]*)\s*=\s*\[").captures_iter(code);
        let first = vars.next()?;
        if vars.next().is_some() {
            return None;
        }
        src.push_str(&format!("\n;{}", &first[1]));
    } else if !re!(
        r"\b(?:last|final|closing)\s+(?:expression|line|statement)\b|\bevaluates?\s+to\b"
    )
    .is_match(&f)
    {
        return None;
    }
    let result: Value = serde_json::from_str(&vm::javascript(&src, 0)?).ok()?;
    match (form, &result) {
        (Form::Array | Form::Object | Form::Json, _) => {
            // An unstated shape is settled by the value only for a variable.
            (form != Form::Json || named.is_some())
                .then(|| form.holds(&f, &result).then(|| result.to_string()))?
        }
        (Form::Integer, Value::Number(n)) if n.is_i64() || n.is_u64() => Some(n.to_string()),
        (Form::Number, Value::Number(n)) => Some(n.to_string()),
        (Form::Truth, Value::Bool(b)) => Some(b.to_string()),
        (Form::Text, Value::String(text)) => (form.shows(&f, text)
            && re!(r"\b(?:string|text|word)\b").is_match(&f))
        .then(|| text.clone()),
        _ => None,
    }
}

#[cfg(test)]
#[path = "programs/tests.rs"]
mod tests;
