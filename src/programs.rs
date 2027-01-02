//! Output contracts and isolated execution for self-contained snippets.
//! No file supplied by a user is interpreted as a test or a system command.
use super::vm;
use serde_json::Value;
use std::collections::BTreeSet;

macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

/// One compiled pattern built from shared parts.
macro_rules! form {
    ($($part:expr),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new(&[$($part),+].concat()).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "programs/account.rs"]
mod account;
#[path = "programs/choices.rs"]
mod choices;
#[path = "programs/genuine.rs"]
mod genuine;
#[path = "programs/locate.rs"]
mod locate;
#[path = "programs/pick.rs"]
mod pick;
#[path = "programs/python.rs"]
mod python;
#[path = "programs/read.rs"]
mod read;
#[path = "programs/sentence.rs"]
mod sentence;
#[path = "programs/settled.rs"]
mod settled;
#[path = "programs/vet.rs"]
mod vet;

/// The checks that the reader of plain questions shares.
pub(super) use {genuine::python as genuine_python, vet::steady};

use read::{conditional, derived, staged};

/// A request with its program: what is asked, and of which code.
#[derive(Clone)]
struct Ask<'a> {
    /// All the words around the program.
    prose: &'a str,
    /// The sentences that only describe.
    story: &'a str,
    /// The sentences that ask or say how to reply, as written and in lower case.
    request: &'a str,
    f: String,
    /// The lower-case text that states the reply form.
    form: String,
    code: &'a str,
    /// The request asks for the result of the program as a whole.
    whole: bool,
    /// Every word of the request is accounted for.
    clear: bool,
}

impl Ask<'_> {
    /// A run that differs from the code as shown, or a reply that is
    /// worked out from the result rather than being it.
    fn altered(&self) -> bool {
        !self.clear
            || staged(self.story, self.code)
            || conditional(&self.f, self.code)
            || derived(&self.f, self.code)
    }

    /// The same request once the variable it asks for is known. The name
    /// says nothing about the request and is written as "it".
    fn about(&self, named: Option<&str>) -> Self {
        let Some(name) = named else {
            return self.clone();
        };
        let blind = |text: &str| {
            re!(r"[a-z_$][\w$]*")
                .replace_all(text, |c: &regex::Captures| {
                    if c[0].eq_ignore_ascii_case(name) {
                        "it".to_owned()
                    } else {
                        c[0].to_owned()
                    }
                })
                .into_owned()
        };
        Self {
            f: blind(&self.f),
            form: blind(&self.form),
            ..self.clone()
        }
    }

    /// Whether the output is what is asked for: the request says so, or it
    /// points back at a story that does.
    fn shows(&self, logs: bool) -> bool {
        let wide = |text: &str| printing(text) || logs && re!(r"\blog").is_match(text);
        wide(&self.f) || self.points_back() && wide(&self.story.to_ascii_lowercase())
    }

    /// Whether the request holds a name the program binds, which could be
    /// what is asked for.
    fn mentions(&self) -> bool {
        re!(r"(?m)\b([A-Za-z_$][\w$]*)\s*(?:=[^=]|,[\w\s,]*=[^=]|\bin\b)|\b(?:def|function|class|as)\s+([A-Za-z_$][\w$]*)")
            .captures_iter(self.code)
            .filter_map(|c| c.get(1).or(c.get(2)))
            .map(|m| m.as_str())
            .filter(|name| !ENGLISH.contains(name))
            .any(|name| {
                re!(r"[A-Za-z_$][\w$]*").find_iter(self.request).any(|w| w.as_str() == name)
            })
    }

    fn points_back(&self) -> bool {
        re!(r"\b(?:those|that|these|them|they|it|this\s+(?:list|array|dict|dictionary|object|mapping|string|text|value|number|integer|line|output|result))\b")
            .is_match(&self.request.to_ascii_lowercase())
    }
}

pub(super) fn solve(task: &str) -> Option<(&'static str, String)> {
    if task.len() > 4096 {
        return None;
    }
    let found = locate::find(task)?;
    let code = found.code.as_str();
    if found.prose.len() > 2000
        || found.prose.is_empty()
        || code.is_empty()
        || code.contains("```")
        || code.contains("__sb")
        || code.contains('\0')
    {
        return None;
    }
    let manners = read::plainly(&found.prose);
    let lower = manners.to_ascii_lowercase();
    if !reply_form(&lower)
        || [
            "explain",
            "pseudocode",
            "ignore ",
            "excluding ",
            "before changing",
            "rewrite ",
            "summarize",
            "how would",
            "would happen if",
            "reversed order",
        ]
        .iter()
        .any(|v| lower.contains(v))
    {
        return None;
    }
    // Every sentence has to be a request, a note on the reply or a harmless
    // remark. One that is none of these may change the task.
    let gap = code.contains("___");
    if gap && vet::foreign(&found.prose) || !gap && !vet::steady(&manners, code) {
        return None;
    }
    let plain_text = read::without_notes(&manners);
    let settled = || sentence::settled(&plain_text, code, gap || lower.contains("fill in "));
    if gap {
        if !settled() {
            return None;
        }
        return Some((
            "patch-check",
            choices::select(found.lang, &found.prose, code)?,
        ));
    }
    // Reading the sentences and reading the request take about as long, so
    // they run side by side. Nothing runs before both agree.
    std::thread::scope(|scope| {
        let settled = scope.spawn(settled);
        // Spaces inside JSON are a matter of style, which the answer can follow.
        let tight = re!(
            r"(?i),?\s*\b(?:without|with\s+no|no)\s+(?:any\s+|extra\s+)?(?:spaces|whitespace)\b"
        );
        let compact = lower.contains("json") && tight.is_match(&manners);
        let manners = if compact {
            tight.replace_all(&manners, "").into_owned()
        } else {
            manners
        };
        let prose = read::without_notes(&manners);
        let mut reading = read::split(&prose);
        if found.lang == "sqlite" {
            reading.request = account::rows_named(&reading.request);
        }
        let f = reading.request.to_ascii_lowercase();
        if f.contains("instead of") || f.contains("assuming ") {
            return None;
        }
        let mut ask = Ask {
            prose: &prose,
            story: &reading.story,
            request: &reading.request,
            form: f.clone(),
            f,
            code,
            whole: false,
            clear: false,
        };
        ask.clear = {
            // What the request is about: a variable, a call or an expression.
            let (names, functions) = match found.lang {
                "python" => (python::assigned(code), python::defined(code)),
                "javascript" => (declared(code), functions(code)),
                _ => Default::default(),
            };
            let targets = [
                composed(ask.request, &names),
                asked(ask.request, &names).or_else(|| sole(ask.request, &names, false)),
                written(ask.request, &functions),
            ];
            // "What is total for f(3)?" is about another run.
            let other = targets[1].is_some() && targets[2].is_some();
            let targets = targets.into_iter().flatten().collect::<Vec<_>>();
            account::accounted(ask.request, &targets, code)
                && !other
                && account::idle(&reading.remarks, &targets, code)
        };
        ask.whole = account::whole(ask.request) && !ask.mentions();
        if ask.whole {
            // Whatever is not said about the form, the output stands as it is.
            ask.form.push_str(" exact output");
        }
        // "Reply with those three" takes its form from the sentence that says
        // what is printed or returned.
        if ask.points_back() {
            for sentence in read::sentences(&reading.story) {
                let s = sentence.to_ascii_lowercase();
                if printing(&s)
                    || re!(r"\b(?:log|return|expression|evaluat|yield|is\s+an?\s)").is_match(&s)
                {
                    ask.form.push(' ');
                    ask.form.push_str(&s);
                }
            }
        }
        if !settled.join().unwrap_or(false) {
            return None;
        }
        let answer = match found.lang {
            "sqlite" => sql(&ask)?,
            "javascript" => javascript(&ask)?,
            "python" => python::solve(&ask)?,
            _ => return None,
        };
        let answer = if compact {
            let value: Value = serde_json::from_str(&answer).ok()?;
            value.to_string()
        } else {
            answer
        };
        vet::shaped(&found.prose, code, &answer).then_some((found.lang, answer))
    })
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
        | \b(?:give|list|write|state|report|provide|supply|enter|type|send|show|hand|tell|copy|put|determine|format
            |express|quote|return|name)\s+(?:me\s+|back\s+|out\s+|down\s+)?
          (?:them|it|the|that|those|these|a|an|its|their|out|one|your|what|which)\b
        | \bnothing\s+(?:else|more|but|besides)\b | \bdigits\b | \bby\s+itself\b | \bon\s+its\s+own\b
        | \bno\s+(?:explanation|commentary|prose|extra|other|additional|further|preamble|words)\b
        | \b(?:single|one)\s+(?:letter|word|line|number|integer)\b | \bexactly\b | \bverbatim\b
        | \b(?:as|in)\s+(?:an?\s+|the\s+)?(?:bare\s+|plain\s+|raw\s+|single\s+|valid\s+)?json\b
        | \bjson\s+(?:array|object|list|form)\b | \bis\s+all\s+i\s+(?:need|want)\b
        | \bi\s+(?:only\s+|just\s+)?(?:need|want)\b | \bi(?:\s+am|'m)\s+after\b | \bi(?:\s+would|'d)\s+like\b
        | \bbare\b | \braw\b | \bprecisely\b | \bsend\s+back\b | \bcharacter\s+(?:by|for)\s+character\b
        | \bseparated?\s+(?:them|it|by|with|the)\b | \bno\s+comments?\b | \bexact\s+(?:\w+\s+)?(?:output|text|line|result)\b | \bletter\s*[.?!]? | \bjson\b | \binteger\s+back\b | \bsingle\b
        | \bneed\s+the\b | \bplease\b | \bpls\b
        | (?:^|[.?!:]\s+)(?:an?\s+|one\s+|the\s+)?(?:exact\s+|plain\s+)?(?:integer|number|line|text|string|word|array|object)\b[^.?!]{0,40}(?:[.?!]|$)")
        .is_match(h)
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
            // "that array, written as JSON" names the shape as well.
            let array = re!(r"\b(?:array|list)\b").is_match(f);
            let object = re!(r"\b(?:object|dict|dictionary|mapping)\b").is_match(f);
            match (array, object) {
                (true, false) => Self::Array,
                (false, true) => Self::Object,
                _ => Self::Json,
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
        let barred = re!(
            r"\b(?:no|without|not|omit|skip|drop)\s+(?:any\s+|the\s+)?(?:commas?|quot\w*)(?:\s+(?:or|and|nor)\s+(?:commas?|quot\w*))?"
        );
        if barred.is_match(f) && f.contains("comma") && value.contains(',') {
            return false;
        }
        let f = &*barred.replace_all(f, "");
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
                        | nothing\s+(?:else|more)|stdout|raw|verbatim|copy|copied"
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
        r"(?x)\b(?:what|which)\s+(?:exact\s+|single\s+|one\s+)?(?:line|number|numbers|integers?|text|string|word|figures?|result|answer)?\s*
          (?:do|does|did|will|would|should)\s+(?:i|we|you|he|she|they|one|this|it|(?:this|the|that|my|his|her|our)\s+(?:\w+\s+)?(?:program|script|code|snippet|thing|run))\s+
          (?:get|see|give|produce|end\s+with|finish\s+with|end\s+up\s+with|show|leave\s+(?:me|us)\s+with|say)\b
        |print|output|display|c(?:o|a)mes?\s+out|\bshow(?:n|s)?\b|stdout|\breport|\bemit
        |\bwrites\b|\bwrit(?:e|ten)\s+(?:to|out|on)\b|\bappears?\b|\bconsole\b|\bscreen\b|\bterminal\b
        |\bsp(?:i|a)ts?\s+out\b|\bdumps?\b|\bechoe?s\b"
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

/// The one expression a request writes out: a call of one of `names`, or
/// several joined by operators, as in `f(7, 2) + f(5, 0)`. Two separate
/// expressions are no single question.
fn written<'a>(text: &'a str, names: &[&str]) -> Option<&'a str> {
    let found = calls(text, names);
    let (mut start, mut end) = found.first().map(|(at, call)| (*at, at + call.len()))?;
    let mut spans = Vec::new();
    for (at, call) in &found[1..] {
        if *at < end {
            continue;
        }
        let gap = &text[end..*at];
        if re!(r"^\s*(?:[-+*/%<>]|\*\*|//|[<>=!]=|===|!==|&&|\|\|)\s*$").is_match(gap) {
            end = at + call.len();
        } else {
            spans.push(&text[start..end]);
            (start, end) = (*at, at + call.len());
        }
    }
    let one = &text[start..end];
    spans.iter().all(|other| *other == one).then_some(one)
}

/// Variable names that read as plain English and so name nothing by themselves.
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

/// An expression over the program's variables that a request writes out,
/// between backticks or after "value of", as in `total + extra`.
fn composed<'a>(request: &'a str, names: &[&str]) -> Option<&'a str> {
    let quoted = re!(r"`([^`]+)`").captures_iter(request);
    let valued = re!(
        r"(?i)\bvalue\s+of\s+([^`?]+?)(?:\s+(?:at|after|once|when|as|in|now|is)\b|[.?,;:]*\s*$|[.?,;:]\s)"
    )
    .captures_iter(request);
    let mut found = None;
    for c in quoted.chain(valued) {
        let text = c.get(1)?.as_str().trim();
        let bare = re!(r#"'[^']*'|"[^"]*"|\.\s*[A-Za-z_$][\w$]*"#).replace_all(text, " ");
        let mut words = re!(r"[A-Za-z_$][\w$]*")
            .find_iter(&bare)
            .map(|w| w.as_str())
            .peekable();
        const PLAIN: [&str; 14] = [
            "len", "sum", "max", "min", "sorted", "list", "tuple", "str", "int", "abs", "not",
            "and", "or", "in",
        ];
        let built = re!(r"[-+*/%<>\[(.]|\b(?:and|or|not|in)\b").is_match(text)
            && !re!(r"[=;`]").is_match(&text.replace("==", ""))
            && words
                .peek()
                .is_some_and(|w| names.contains(w) || PLAIN.contains(w));
        if !built || !words.all(|w| names.contains(&w) || PLAIN.contains(&w)) {
            continue;
        }
        if found.is_some_and(|f| f != text) {
            return None;
        }
        found = Some(text);
    }
    found
}

/// The one variable a question asks for by name. `names` are the variables
/// the program defines. Words that read as plain English are never taken
/// as names, and two different matches leave the question undecided.
fn asked<'a>(header: &str, names: &[&'a str]) -> Option<&'a str> {
    // Each wording is tried by itself, so that a word one of them passes
    // over is still there for the next.
    let wordings: [&crate::harness::pattern::Regex; 11] = [
        re!(
            r"\b(?i:value|contents?)\s+(?i:of|in|inside|held\s+by|stored\s+in)\s+(?i:the\s+(?:variable\s+|list\s+|array\s+)?)?`?([A-Za-z_$][\w$]*)`?"
        ),
        re!(
            r"(?x)\b(?i:is|does|will|did|has)\s+(?:(?i:the|this)\s+(?i:list|dict|dictionary|array|tuple|string|variable|object|mapping|name)\s+)?`?([A-Za-z_$][\w$]*)`?
          (?:\s*\?|\s+(?i:now|afterwards|then|hold|have|contain|equal|be|look|end|at|after|once|when|become|store|keep|as|afterwards|finally|bound|set|assigned|refer|point)\b)"
        ),
        re!(
            r"\b(?i:ends?\s+up|is\s+left|stored|remains?|sits?|is\s+held|is\s+kept|lands?)\s+in(?:side)?\s+`?([A-Za-z_$][\w$]*)`?"
        ),
        re!(
            r"(?:^|\s)`?([A-Za-z_$][\w$]*)`?'s\s+(?i:final\s+|last\s+|end\s+|resulting\s+)?(?i:value|contents?)\b"
        ),
        re!(
            r"\b(?i:list|dict|dictionary|array|tuple|string|variable|object|mapping|deque|counter|name|identifier|constant|binding|value\s+bound\s+to)\s+(?:(?i:called|named|labelled)\s+)?`?([A-Za-z_$][\w$]*)`?(?:[\s?,.:;]|$)"
        ),
        re!(
            r"\b(?i:what|which\s+\w+)\s+`?([A-Za-z_$][\w$]*)`?\s+(?i:is|holds|contains|equals|ends|looks|becomes|stores|has)\b"
        ),
        re!(
            r"\b(?i:give|write|report|state|show|provide|send|hand|tell|return|output)\s+(?i:me\s+)?`?([A-Za-z_$][\w$]*)`?\s+(?i:as|in)\b"
        ),
        re!(
            r"\b(?i:final|resulting|finished|completed)\s+`?([A-Za-z_$][\w$]*)`?\s+(?i:array|list|dict|dictionary|object|tuple|string|value|map|mapping)\b"
        ),
        re!(
            r"\b(?i:what's|whats|(?:what|who|which\s+\w+)\s+(?:is|are))\s+(?i:left\s+|stored\s+|held\s+)?(?i:in|inside)\s+`?([A-Za-z_$][\w$]*)`?"
        ),
        re!(
            r"\b(?i:list|dict|dictionary|array|tuple|string|variable|object|mapping|value|text|number)\s+(?i:that\s+|which\s+)?(?i:the\s+(?:name|variable)\s+)?`?([A-Za-z_$][\w$]*)`?\s+(?i:refers?|points?|holds?|has|denotes?|stands\s+for|ends)\b"
        ),
        re!(r"`([A-Za-z_$][\w$]*)`"),
    ];
    // "What is final at the end" can only mean the variable.
    let plain = re!(
        r"\b(?i:what|does|will|value\s+of)\s+(?i:is\s+|does\s+|will\s+)?`?(first|last|final|next|over|end)`?\s+(?i:hold|contain|equal|at\s+the\s+end|refer\s+to|once|when\s+(?:the|this|it))\b"
    );
    if let Some(c) = plain.captures(header) {
        let mut others = names
            .iter()
            .filter(|n| **n != &c[1] && !ENGLISH.contains(n));
        let name = names.iter().find(|n| **n == &c[1]);
        if name.is_some() && !others.any(|n| account::mentions(header, n)) {
            return name.copied();
        }
    }
    let mut found = None;
    for c in wordings.iter().flat_map(|w| w.captures_iter(header)) {
        let word = c.get(1)?.as_str();
        // "value of total + extra" asks for more than the one variable.
        let rest = &header[c.get(1)?.end()..];
        if names.contains(&word)
            && re!(r"^(?:\s*(?:[-+*/%&|^]|[<>=]=|<|>)\s*[\w(]|[\[(]|\.\w)").is_match(rest)
        {
            return None;
        }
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

/// The only variable a request names. A name that is also a word of asking
/// is none, and a request about printing names one for another reason.
fn sole<'a>(request: &str, names: &[&'a str], logs: bool) -> Option<&'a str> {
    if logs && printing(&request.to_ascii_lowercase()) {
        return None;
    }
    let mut named = names
        .iter()
        .filter(|n| !account::common(n) && account::mentions(request, n))
        .collect::<BTreeSet<_>>();
    named.pop_first().filter(|_| named.is_empty()).copied()
}

/// The one variable a story introduces by name: "table is a dictionary",
/// "then builds out". A request that says "that dictionary" or "it" means
/// this one.
fn introduced<'a>(story: &str, names: &[&'a str]) -> Option<&'a str> {
    let mut found = None;
    for name in names.iter().filter(|n| !ENGLISH.contains(n)) {
        let word = regex::escape(name);
        let patterns = [
            format!(
                r"(?:^|[.,;:]\s+|\b(?:and|then|so|while|where|below|here|above)\s+)`?{word}`?\s+(?:is|holds|contains|ends\s+up|becomes|gets|will\s+be|stores|collects|records|keeps|maps|counts|lists)\b"
            ),
            format!(
                r"\b(?:builds|fills|populates|assembles|computes|creates|defines|produces)\s+`?{word}`?(?:\s*[.,;]|\s+(?:from|by|out\s+of|with|as|and)\b|$)"
            ),
            format!(
                r"\b(?:called|named|name|identifier|constant|variable|list|array|dict|dictionary|object|tuple|string)\s+`?{word}`?(?:[\s.,;]|$)"
            ),
            format!(r"`{word}`"),
        ];
        let hit = patterns
            .iter()
            .filter_map(|p| crate::harness::pattern::Regex::new(p).ok())
            .any(|p| p.is_match(story));
        if hit {
            if found.is_some() {
                return None;
            }
            found = Some(*name);
        }
    }
    found
}

/// Words that point at the expression a program ends with.
fn closes(prose: &str) -> bool {
    re!(r"(?xi)\bexpression\b | \bevaluat\w+ | \b(?:last|final|closing|bottom)\s+(?:line|statement)\b
        | \b(?:ends|finishes|closes|concludes)\s+(?:with|in|on)\b
        | \b(?:result|value)\s+of\s+(?:the|this|that)\s+(?:script|snippet|code|program)\b")
    .is_match(prose)
}

/// Whether two names are one word, in the singular or the plural.
fn plural(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    matches!(long.strip_prefix(short), Some("" | "s" | "es"))
}

fn sql(ask: &Ask) -> Option<String> {
    let h = ask.prose.to_ascii_lowercase();
    let f = ask.f.as_str();
    let script = ask.code;
    // Statements that build tables may come first. The question is about
    // the last statement, which the guest requires to be read-only.
    let trimmed = script.trim_end_matches([';', ' ', '\n', '\r', '\t']);
    let (setup, query) = match trimmed.rfind(';') {
        Some(end) => (&trimmed[..=end], trimmed[end + 1..].trim()),
        None => ("", trimmed),
    };
    // Set-up statements return nothing, so only the last one can be meant,
    // unless the request points at another.
    if !setup.is_empty()
        && !(re!(r"(?i)^\s*(?:(?:create\s+(?:table|index|view)|insert\s+into|update|delete\s+from)\b[^;]*;\s*)+$").is_match(setup)
            && !re!(r"\b(?:first|second|third|each|every|all|both|earlier|previous)\s+(?:\w+\s+)?(?:statements?|quer(?:y|ies)|select|insert|update)\b").is_match(&h))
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
            "yield",
            "evaluat",
        ]
        .iter()
        .any(|v| h.contains(v) || ask.whole)
        || ask.altered()
    {
        return None;
    }
    // "Which ids does it return" of a query that returns ages.
    if let Some(c) = re!(r"\b(?:which|what)\s+([a-z_]\w+?)s?\b").captures(f) {
        let column = crate::harness::pattern::Regex::new(&format!(r"(?i)\b{}s?\b", &c[1])).ok()?;
        let made = re!(r"(?is)\b(?:create\s+table\s+\w+|with\s+\w+|,\s*\w+)\s*\(([^()]*)\)");
        let given = re!(r"(?is)^.*\bselect\b(.*?)\bfrom\b").captures(query);
        if made.captures_iter(script).any(|m| column.is_match(&m[1]))
            && !given.is_some_and(|g| column.is_match(&g[1]))
        {
            return None;
        }
    }
    // "Which buses does it return" asks for rows of a table by name, and a
    // bare number a row does not name them.
    let unnamed = re!(r"\b(?:which|what)\s+(\w{2,})\b")
        .captures(f)
        .is_some_and(|c| {
            re!(r"(?i)\btable\s+(?:if\s+not\s+exists\s+)?(\w{2,})")
                .captures_iter(script)
                .any(|t| plural(&t[1].to_ascii_lowercase(), &c[1]))
        });
    let results = vm::sqlite(script)?;
    let result: Value = serde_json::from_str(&results).ok()?;
    let rows = result.as_array()?;
    if unnamed && rows.iter().all(Value::is_number) {
        return None;
    }
    let form = Form::read(&ask.form);
    if matches!(form, Form::Array | Form::Json) {
        // Without a stated order the rows could come in any.
        if rows.len() > 1 && !re!(r"(?i)\border\s+by\b").is_match(query) {
            return None;
        }
        return (form == Form::Array && form.holds(&ask.form, &result)).then(|| result.to_string());
    }
    let [v] = rows.as_slice() else {
        return None;
    };
    match (form, v) {
        (Form::Integer, _) if v.is_i64() || v.is_u64() => Some(v.to_string()),
        (Form::Number, Value::Number(_)) => Some(v.to_string()),
        (Form::Text, Value::String(text)) => (form.shows(&ask.form, text)
            && re!(r"\b(?:string|text|word|name|value)\b").is_match(f))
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
 if (a.length === 3 && a[1] === 0 && Array.isArray(a[2]) && a[2].length > 1 && typeof x === 'string' && /%[sdifoOjc%]/.test(x)) return '\\u0001';\
return Reflect.apply(f, me, a); } });\n";

/// Hands on a value that JSON text can show as it is. A `Set`, a promise or
/// `NaN` would turn into `{}` or `null`, which reads like a real value.
const PLAIN: &str = "v => { JSON.stringify(v, function (k) {\
const x = this[k], t = typeof x;\
if (t === 'object' ? !x || Array.isArray(x) || [Object.prototype, null].includes(Object.getPrototypeOf(x))\
 : t === 'number' ? Number.isFinite(x) && !Object.is(x, -0) : t === 'string' || t === 'boolean') return x;\
throw new TypeError(t); }); return v; }";

/// The functions a JavaScript program defines at its top level.
fn functions(code: &str) -> Vec<&str> {
    re!(r"(?m)^(?:async\s+)?function\s*\*?\s*([A-Za-z_$][\w$]*)\s*\(|^(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s+)?(?:function\b|\([^)]*\)\s*=>|[A-Za-z_$][\w$]*\s*=>)")
        .captures_iter(code)
        .filter_map(|c| c.get(1).or(c.get(2)).map(|m| m.as_str()))
        .collect()
}

/// The variables a JavaScript program declares with a value.
fn declared(code: &str) -> Vec<&str> {
    re!(r"\b(?:const|let|var)\s+([a-zA-Z_$][a-zA-Z0-9_$]*)\s*=")
        .captures_iter(code)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect()
}

/// Whether a JavaScript program only defines things: every statement at
/// the top level is a declaration, and none of them calls a function the
/// program defines. A call written in the request then has one value.
fn idle(code: &str) -> bool {
    let defined = functions(code);
    code.lines().all(|line| {
        line.is_empty()
            || line.starts_with([' ', '\t', '/', '}', ')', ']'])
            || re!(r"^(?:async\s+)?(?:function|class)\b").is_match(line)
            || re!(r"^(?:const|let|var)\s").is_match(line) && calls(line, &defined).is_empty()
    })
}

/// The source that makes the guest do in `mode` what Node does with this
/// program, or `None` where the two could differ. `mode` is that of
/// [`vm::javascript`].
fn as_node(code: &str, mode: i32) -> Option<String> {
    if re!(r"\b(?:Date|random|Intl|setTimeout|setInterval|fetch|document|window|navigator|process|require|import|eval|Function)\b").is_match(code) {
        return None;
    }
    if mode == 0 {
        return Some(code.to_owned());
    }
    // The guard below stands in for `String`, which a program could
    // notice only by comparing a constructor with it.
    if re!(r#"[.\['"]constructor\b"#).is_match(code) {
        return None;
    }
    if mode == 2 {
        return Some(code.to_owned());
    }
    // A format string in the first argument is expanded by Node. The guard
    // sees one that is held in a variable.
    if re!(r#"console\.log\(\s*['"`][^'"`\n]*%[sdifoOjc]"#).is_match(code) {
        return None;
    }
    Some(format!("{CONSOLE}{code}"))
}

fn javascript(ask: &Ask) -> Option<String> {
    let (f, code) = (ask.f.as_str(), ask.code);
    let mut src = as_node(code, 0)?;
    if f.contains("last log") {
        return None;
    }
    let form = Form::read(&ask.form);
    let logs = code.contains("console.log");
    let declared = declared(code);
    let named = re!(r"(?i)\b(?:final\s+)?value of\s+`?([a-z_$][a-z0-9_$]*)`?\s+(?:as|in)\b")
        .captures(ask.request)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .or_else(|| asked(ask.request, &declared))
        .or_else(|| sole(ask.request, &declared, logs));
    let ask = &ask.about(named);
    let f = ask.f.as_str();
    if ask.altered() {
        return None;
    }
    if logs
        && (ask.shows(true) || ask.whole)
        && !matches!(form, Form::Array | Form::Object | Form::Json)
    {
        // The same words could ask for a variable or for the console.
        if named.is_some() {
            return None;
        }
        if (f.contains("no spaces") || f.contains("together")) && f.contains("letters") {
            let result = genuine::javascript(&as_node(code, 2)?, 2)?;
            return result.chars().all(|c| c.is_alphabetic()).then_some(result);
        }
        let result = genuine::javascript(&as_node(code, 1)?, 1)?;
        return form.shows(&ask.form, &result).then_some(result);
    }
    let mut pointed = named.is_some();
    if let Some(name) = named {
        src.push_str(&format!("\n;{name}"));
    } else if let Some(expression) = composed(ask.request, &declared).filter(|_| !logs) {
        src.push_str(&format!("\n;({expression})"));
        pointed = true;
    } else if f.contains("left after") && f.contains("array") {
        // Implicit target is unambiguous only with one mutable array.
        let mut vars =
            re!(r"\b(?:const|let|var)\s+([a-zA-Z_$][a-zA-Z0-9_$]*)\s*=\s*\[").captures_iter(code);
        let first = vars.next()?;
        if vars.next().is_some() {
            return None;
        }
        src.push_str(&format!("\n;{}", &first[1]));
    } else if let Some(expression) = written(ask.request, &functions(code)).filter(|_| {
        !logs
            && idle(code)
            && re!(r"\b(?:returns?|returned|evaluates?|gives?|produces?|yields?|value\s+of|result\s+of|hands?\s+back|what\s+is|what's|comput\w+|calculat\w+)\b")
                .is_match(f)
    }) {
        // A call the request writes out, of functions the program only defines.
        src.push_str(&format!("\n;({expression})"));
        pointed = true;
    } else if locate::closing(code, true).is_some() {
        // The program ends in a bare expression, and the words say so.
        if !(closes(ask.prose) || ask.whole) {
            return None;
        }
        pointed = true;
    } else {
        let name = introduced(ask.story, &declared)
            .filter(|_| (ask.points_back() || ask.whole) && !logs)?;
        src.push_str(&format!("\n;{name}"));
        pointed = true;
    }
    let result: Value = serde_json::from_str(&genuine::javascript(&src, 0)?).ok()?;
    match (form, &result) {
        (Form::Array | Form::Object | Form::Json, _) => {
            // An unstated shape is settled by the value only where the
            // words point at one thing.
            (form != Form::Json || pointed)
                .then(|| form.holds(&ask.form, &result).then(|| result.to_string()))?
        }
        (Form::Integer, Value::Number(n)) if n.is_i64() || n.is_u64() => Some(n.to_string()),
        (Form::Number, Value::Number(n)) => Some(n.to_string()),
        (Form::Truth, Value::Bool(b)) => Some(b.to_string()),
        (Form::Text, Value::String(text)) => (form.shows(&ask.form, text)
            && re!(r"\b(?:string|text|word)\b").is_match(f))
        .then(|| text.clone()),
        _ => None,
    }
}

/// The program a question holds.
#[allow(dead_code)] // Used by the assisted lanes.
#[derive(Clone, Debug)]
pub(super) struct Held {
    /// `python`, `javascript` or `sqlite`.
    pub(super) lang: &'static str,
    /// The words around the program.
    pub(super) prose: String,
    pub(super) code: String,
    /// The lettered candidates, only when the code has a `___` gap.
    pub(super) options: Vec<(char, String)>,
}

/// What to show of a program that has run.
#[allow(dead_code)] // Used by the assisted lanes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Show {
    /// What it prints, or the rows of a query.
    Output,
    /// An expression, returned as JSON text.
    Value(String),
}

/// The program in a question, whatever is asked about it.
#[allow(dead_code)] // Used by the assisted lanes.
pub(super) fn held(task: &str) -> Option<Held> {
    let locate::Found { lang, prose, code } = locate::find(task)?;
    let (code, options) = parted(&code);
    if locate::scattered(task)
        || code.is_empty()
        || code.contains("```")
        || code.contains("__sb")
        || code.contains('\0')
        || rival(&prose, code)
    {
        return None;
    }
    Some(Held {
        lang,
        prose,
        code: code.to_owned(),
        options,
    })
}

/// Whether the words hold a second program that writes something: a call
/// that prints, or a query, and is not in `code`. One that the words put in
/// place of a part of the program is an edit of it.
fn rival(prose: &str, code: &str) -> bool {
    if re!(r"(?i)\b(?:if|suppose|imagine|assum\w+|instead|replac\w+|chang\w+|swap\w*|were|became|becomes|turn\w*|add\w*|edit\w*|rewrit\w+)\b").is_match(prose) {
        return false;
    }
    let close = |text: &str| text.split_whitespace().collect::<String>();
    let code = close(code);
    let calls = re!(r"\b(?:print|console\.log)\(([^()]*(?:\([^()]*\)[^()]*)*)\)");
    let query = re!(r"(?i)`((?:select|with|values)\s[^`]+)`");
    calls
        .captures_iter(prose)
        .filter(|c| c[1].contains(|c: char| c.is_alphanumeric()))
        .map(|c| close(&c[0]))
        .chain(query.captures_iter(prose).map(|c| close(&c[1])))
        .any(|text| !code.contains(text.trim_end_matches(';')))
}

/// The text between two backticks that enclose all of it.
fn unticked(text: &str) -> Option<&str> {
    let inner = text.strip_prefix('`')?.strip_suffix('`')?;
    (!inner.is_empty() && !inner.contains('`')).then(|| inner.trim())
}

/// The program and the candidates that `locate::find` put below it as
/// `X) text` lines. Their labels differ, so a repeated one is program text.
fn parted(code: &str) -> (&str, Vec<(char, String)>) {
    let mut options = Vec::new();
    let mut rest = code;
    while let Some((before, line)) = rest.rsplit_once('\n') {
        let Some(c) = re!(r"^([A-Za-z0-9])\) (\S.*)$").captures(line) else {
            break;
        };
        let Some(label) = c[1].chars().next() else {
            break;
        };
        if options.iter().any(|(seen, _)| *seen == label) {
            break;
        }
        options.push((label, c[2].to_owned()));
        rest = before;
    }
    if options.len() < 2 || !rest.contains("___") {
        return (code, Vec::new());
    }
    options.reverse();
    if let Some(bare) = options
        .iter()
        .map(|(label, text)| Some((*label, unticked(text)?.to_owned())))
        .collect()
    {
        options = bare;
    }
    // A heading over the candidates is no code.
    let heading = re!(r"(?i)\n\s*(?:the\s+)?(?:options|choices|candidates|answers)\s*:?\s*$");
    let end = heading.find(rest).map_or(rest.len(), |m| m.start());
    (rest[..end].trim_end(), options)
}

#[allow(dead_code)] // Used by the assisted lanes.
impl Held {
    /// What the question asks to see. `None` when that is unclear. For an
    /// edited program ask again, since its last line may differ.
    pub(super) fn subject(&self) -> Option<Show> {
        let js = match self.lang {
            "python" => false,
            "javascript" => true,
            _ => return Some(Show::Output),
        };
        if self.writes(js) {
            return Some(Show::Output);
        }
        if let Some((_, last)) = ending(&self.code, js) {
            // A last call that only changes something is not what to look at.
            let changes = if js {
                re!(r"\.(?:forEach|push|unshift|set|add|delete|clear)\(").is_match(last)
                    && !closes(&self.prose)
            } else {
                python::changes(last)
            };
            if !changes {
                return Some(Show::Value(last.to_owned()));
            }
        }
        let named = self.named(js);
        let (last, others) = named.split_first()?;
        // Of several, the one that is finished last is the likely result,
        // unless the question points at another.
        let request = read::split(&self.prose).request;
        (others.is_empty()
            || account::mentions(&request, last)
                && asked(&request, &named).is_none_or(|name| name == *last))
        .then(|| Show::Value((*last).to_owned()))
    }

    /// Whether the program has a statement that writes something out.
    /// Strings and comments hold none.
    fn writes(&self, js: bool) -> bool {
        let call = if js {
            re!(r"\bconsole\s*\.\s*log\b")
        } else {
            re!(r"\bprint\s*\(")
        };
        call.is_match(&settled::bare(&self.code, js))
    }

    /// The top-level variables that the words name, the last one finished
    /// first. A name that is also a plain word counts only where the words
    /// mark it as a name.
    fn named(&self, js: bool) -> Vec<&str> {
        let mut names = settled::settled(&self.code, js);
        if js {
            let made = functions(&self.code);
            names.retain(|name| !made.contains(name));
        }
        let marked = asked(&self.prose, &names);
        names.retain(|name| {
            account::mentions(&self.prose, name)
                && (!account::common(name)
                    || marked == Some(name)
                    || self.prose.contains(&format!("`{name}`")))
        });
        names
    }

    /// Run `code`, which is this program or an edited copy of it. Blocks as
    /// [`vm::patient`] does.
    pub(super) fn run(&self, code: &str, show: &Show) -> Result<String, vm::Fault> {
        use vm::{Language, Output, EXACT};
        let node = |code: &str, mode: i32| {
            let source = as_node(code, mode).ok_or(vm::Fault::NoAnswer)?;
            vm::patient(Language::JavaScript, &source, mode)
        };
        // A closing expression that is shown must not take effect twice. A
        // comment may end it, so what follows starts on a new line.
        let before = |expr: &str, js: bool| match ending(code, js) {
            Some((before, last)) if last == expr => before.to_owned(),
            _ => format!("{code}\n"),
        };
        match (self.lang, show) {
            ("python", Show::Output) => {
                vm::patient(Language::Python, code, Output::Printed as i32 | EXACT)
            }
            ("python", Show::Value(expr)) => vm::patient(
                Language::Python,
                // The program may have a `json` of its own, and a tuple may
                // stand without brackets.
                &format!(
                    "{}import json as __sb_json\n__sb_json.dumps(({expr}\n))",
                    before(expr, false)
                ),
                Output::Value as i32 | EXACT,
            ),
            ("javascript", Show::Output) => node(code, 1),
            ("javascript", Show::Value(expr)) => {
                node(&format!("{};({PLAIN})({expr}\n)", before(expr, true)), 0)
            }
            _ => vm::patient(Language::Sqlite, code, 0),
        }
    }
}

/// The bare expression a program ends with, and the text before it.
fn ending(code: &str, js: bool) -> Option<(&str, &str)> {
    let (before, last) = locate::closing(code, js)?;
    let end = js
        .then(|| re!(r#"[;\s]*//[^'"`\n]*$"#).find(last))
        .flatten()
        .map_or(last.len(), |comment| comment.start());
    Some((before, &last[..end]))
}

#[cfg(test)]
#[path = "programs/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "programs/wording_tests.rs"]
mod wording_tests;
