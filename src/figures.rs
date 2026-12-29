//! Word problems solved by exact search over small systems, percentages, mixtures and ratios.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
/// Several literals are joined, so a long pattern can span lines.
#[allow(unused_macros)]
macro_rules! re {
    ($($part:expr),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(concat!($($part),+)).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "figures/blend.rs"]
mod blend;
#[path = "figures/chain.rs"]
mod chain;
#[path = "figures/free.rs"]
mod free;
#[path = "figures/journey.rs"]
mod journey;
#[path = "figures/kinds.rs"]
mod kinds;
#[path = "figures/markup.rs"]
mod markup;
#[path = "figures/mixture.rs"]
mod mixture;
#[path = "figures/ratio.rs"]
mod ratio;
#[path = "figures/search.rs"]
mod search;
#[path = "figures/sequence.rs"]
mod sequence;
#[path = "figures/shares.rs"]
mod shares;
#[path = "figures/system.rs"]
mod system;
#[path = "figures/terms.rs"]
mod terms;
#[path = "figures/trip.rs"]
mod trip;

/// The reply the question asks for.
#[derive(Debug, PartialEq)]
enum Form {
    /// Digits of a whole number.
    Whole,
    /// A bare number, which may be a terminating decimal.
    Number,
    /// An object with these keys, in this order.
    Json(Vec<String>),
}

/// One question: its statements, the question itself and the reply form.
struct Problem<'a> {
    facts: Vec<&'a str>,
    ask: &'a str,
    form: Form,
}

type Tool = fn(&Problem) -> Option<String>;

/// An exact fraction in lowest terms with a positive denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Q {
    n: i128,
    d: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    i128::try_from(a).unwrap_or(1).max(1)
}

impl Q {
    const ZERO: Q = Q { n: 0, d: 1 };

    fn new(n: i128, d: i128) -> Option<Q> {
        if d == 0 {
            return None;
        }
        let g = gcd(n, d);
        let (n, d) = (n.checked_div(g)?, d.checked_div(g)?);
        if d < 0 {
            Some(Q {
                n: n.checked_neg()?,
                d: d.checked_neg()?,
            })
        } else {
            Some(Q { n, d })
        }
    }

    fn int(n: i128) -> Q {
        Q { n, d: 1 }
    }

    fn add(self, o: Q) -> Option<Q> {
        let n = self
            .n
            .checked_mul(o.d)?
            .checked_add(o.n.checked_mul(self.d)?)?;
        Q::new(n, self.d.checked_mul(o.d)?)
    }

    fn sub(self, o: Q) -> Option<Q> {
        self.add(Q {
            n: o.n.checked_neg()?,
            d: o.d,
        })
    }

    fn mul(self, o: Q) -> Option<Q> {
        Q::new(self.n.checked_mul(o.n)?, self.d.checked_mul(o.d)?)
    }

    fn div(self, o: Q) -> Option<Q> {
        Q::new(self.n.checked_mul(o.d)?, self.d.checked_mul(o.n)?)
    }

    fn whole(self) -> Option<i128> {
        (self.d == 1).then_some(self.n)
    }

    fn positive(self) -> bool {
        self.n > 0
    }

    /// A plain decimal such as `12` or `1.25`, small enough that a handful
    /// of products cannot leave the i128 range.
    fn parse(s: &str) -> Option<Q> {
        let (units, digits) = s.split_once('.').unwrap_or((s, ""));
        let numeric = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
        if units.is_empty() || units.len() > 9 || digits.len() > 6 || !numeric(units) {
            return None;
        }
        if s.contains('.') && (digits.is_empty() || !numeric(digits)) {
            return None;
        }
        let scale = 10_i128.checked_pow(u32::try_from(digits.len()).ok()?)?;
        let fraction = if digits.is_empty() {
            0
        } else {
            digits.parse::<i128>().ok()?
        };
        let n = units
            .parse::<i128>()
            .ok()?
            .checked_mul(scale)?
            .checked_add(fraction)?;
        Q::new(n, scale)
    }
}

/// Write a result in the requested form, or defer if it does not fit.
fn render(q: Q, form: &Form) -> Option<String> {
    if q.n < 0 {
        return None;
    }
    match form {
        Form::Whole => q.whole().map(|n| n.to_string()),
        Form::Number => {
            if let Some(n) = q.whole() {
                return Some(n.to_string());
            }
            let mut scale = 1_i128;
            for places in 1..=6_usize {
                scale *= 10;
                if scale % q.d == 0 {
                    let scaled = q.n.checked_mul(scale / q.d)?;
                    return Some(format!("{}.{:0places$}", scaled / scale, scaled % scale));
                }
            }
            None
        }
        Form::Json(_) => None,
    }
}

const SMALL: [&str; 21] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];

/// A count written in digits or as a small number word.
fn count(s: &str) -> Option<i128> {
    if !s.is_empty() && s.len() <= 7 && s.bytes().all(|b| b.is_ascii_digit()) {
        return s.parse().ok();
    }
    SMALL
        .iter()
        .position(|w| *w == s)
        .and_then(|i| i128::try_from(i).ok())
}

/// "twice", "three times", "half" and the like, as a factor.
fn multiple(s: &str) -> Option<Q> {
    let s = s.trim();
    let s = s.strip_suffix(" of").unwrap_or(s);
    match s {
        "twice" | "double" => Some(Q::int(2)),
        "triple" | "thrice" => Some(Q::int(3)),
        "half" | "a half" | "one half" => Q::new(1, 2),
        "a third" | "one third" => Q::new(1, 3),
        "a quarter" | "one quarter" => Q::new(1, 4),
        _ => count(s.strip_suffix(" times")?)
            .filter(|&n| n >= 2)
            .map(Q::int),
    }
}

// Words that change the meaning of a clause. A free slot in a sentence form
// (a subject, a trailing phrase) must not contain any of them.
const STOP: &[&str] = &[
    "again",
    "also",
    "later",
    "earlier",
    "initially",
    "originally",
    "previously",
    "formerly",
    "or",
    "still",
    "already",
    "meanwhile",
    "afterwards",
    "one",
    "to",
    "will",
    "last",
    "next",
    "yesterday",
    "tomorrow",
    "usually",
    "once",
    "exactly",
    "total",
    "together",
    "altogether",
    "not",
    "no",
    "never",
    "none",
    "neither",
    "nor",
    "only",
    "except",
    "but",
    "without",
    "if",
    "unless",
    "would",
    "could",
    "should",
    "might",
    "may",
    "can",
    "cannot",
    "about",
    "around",
    "roughly",
    "approximately",
    "nearly",
    "almost",
    "over",
    "under",
    "least",
    "most",
    "more",
    "fewer",
    "less",
    "than",
    "each",
    "every",
    "per",
    "average",
    "mean",
    "half",
    "twice",
    "double",
    "triple",
    "some",
    "few",
    "several",
    "many",
    "other",
    "another",
    "extra",
    "remaining",
    "rest",
    "left",
    "instead",
    "either",
    "both",
    "up",
    "times",
    "as",
    "before",
    "after",
    "until",
    "besides",
];

/// True when a free slot holds only ordinary words.
fn free(slot: &str) -> bool {
    slot.split_whitespace().all(|w| {
        let w = w.trim_end_matches("'s");
        !STOP.contains(&w) && count(w).is_none() && !free::unsure(w)
    })
}

fn singular(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies") {
        return format!("{stem}y");
    }
    for tail in ["ses", "xes", "ches", "shes", "zes"] {
        if word.ends_with(tail) {
            return word.strip_suffix("es").unwrap_or(word).to_string();
        }
    }
    if word.ends_with("ss") {
        return word.to_string();
    }
    word.strip_suffix('s').unwrap_or(word).to_string()
}

fn same_noun(a: &str, b: &str) -> bool {
    a == b || singular(a) == singular(b)
}

/// One spelling for each unit so that "kg" and "kilograms" compare equal.
fn unit(word: &str) -> String {
    let w = singular(word);
    let known = match w.as_str() {
        "kg" | "kilogram" | "kilogramme" | "kilo" => "kg",
        "g" | "gram" | "gramme" => "g",
        "lb" | "pound" => "lb",
        "oz" | "ounce" => "oz",
        "l" | "litre" | "liter" => "l",
        "ml" | "millilitre" | "milliliter" => "ml",
        "gal" | "gallon" => "gal",
        "km" | "kilometre" | "kilometer" => "km",
        "mi" | "mile" => "mile",
        "m" | "metre" | "meter" => "m",
        "$" | "dollar" => "$",
        _ => return w,
    };
    known.to_string()
}

/// A number with its unit: `$9`, `4 kg`, `1.25 crowns`.
fn amount(s: &str) -> Option<(Q, String)> {
    if let Some(rest) = s.strip_prefix('$') {
        return Some((Q::parse(rest)?, "$".to_string()));
    }
    let c = re!(r"^(\d+(?:\.\d+)?)[ -]?([a-z]+)$").captures(s)?;
    Some((Q::parse(c.get(1)?.as_str())?, unit(c.get(2)?.as_str())))
}

/// Split "a, b and c" (or "... or c") into its items.
fn items(list: &str) -> Vec<&str> {
    re!(r",? (?:and|or) |, ")
        .split(list)
        .map(str::trim)
        .collect()
}

fn group<'a>(c: &regex::Captures<'a>, name: &str) -> &'a str {
    c.name(name).map_or("", |m| m.as_str())
}

/// Cut text into sentences at a full stop or question mark that ends a word.
/// A decimal point is followed by a digit, so it never cuts.
fn sentences(text: &str) -> Option<Vec<(&str, u8)>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, &ch) in bytes.iter().enumerate() {
        if ch == b'!' {
            return None;
        }
        if matches!(ch, b'.' | b'?') && bytes.get(i + 1).is_none_or(|&next| next == b' ') {
            let sentence = text.get(start..i)?.trim();
            if sentence.is_empty() {
                return None;
            }
            out.push((sentence, ch));
            start = i + 1;
        }
    }
    let rest = text.get(start..)?.trim();
    if !rest.is_empty() {
        out.push((rest, b'.'));
    }
    Some(out)
}

fn form(sentence: &str) -> Option<Form> {
    let c = re!(
        r#"(?i)^(?:please )?(?:reply|answer|respond|give|return|output|write|provide|state|report)"#,
        r#"(?: with| as| in| using)?(?: only| just)? (?:the answer (?:as|in) )?(?:"#,
        r#"(?P<digits>(?:the )?(?:digits|numerals))"#,
        r#"|(?:(?:the|a|one|a single) )?(?:final |bare |plain )?(?:(?P<whole>whole) number|(?P<int>integer)|(?P<num>number))"#,
        r#"|a json object(?: only)?,? (?:with|having|using|containing) (?:exactly )?(?:the )?keys "#,
        r#"(?P<keys>"[^"]+"(?:(?:, and |, | and )"[^"]+")*)"#,
        r#"(?:,? (?:and|with|each with|all with) (?:whole-number|whole number|integer|numeric|number) values)?"#,
        r#")(?: only| alone)?"#,
        r#"(?:,? (?:without|with no|and no|no) (?:a |the |any )?"#,
        r#"(?:percent sign|percentage sign|% sign|units?|unit names?|currency symbol|symbols?|words|explanation|other text))?$"#
    )
    .captures(sentence)?;
    if let Some(keys) = c.name("keys") {
        let keys: Vec<String> = re!(r#""([^"]+)""#)
            .captures_iter(keys.as_str())
            .filter_map(|k| k.get(1).map(|m| m.as_str().to_string()))
            .collect();
        return Some(Form::Json(keys));
    }
    if c.name("num").is_some() {
        return Some(Form::Number);
    }
    Some(Form::Whole)
}

// A question about a changed version of the story is not the story told.
const HYPOTHETICAL: [&str; 7] = [
    "what if",
    "instead",
    "suppose",
    " would ",
    " could ",
    "imagine",
    "hypothetical",
];

/// The answer of the readers that accept only complete sentence forms.
fn exact(text: &str, lower: &str) -> Option<String> {
    // The last sentence is the reply form, the one before it the question.
    let mut cut = sentences(lower)?;
    let (last, _) = cut.pop()?;
    let (ask, mark) = cut.pop()?;
    if mark != b'?' || cut.is_empty() || cut.len() > 12 || cut.iter().any(|&(_, m)| m != b'.') {
        return None;
    }
    // Keys keep the capitals they were written with.
    let tail = text.strip_suffix('.').unwrap_or(text);
    let written = tail.get(tail.len().checked_sub(last.len())?..)?;
    if !written.eq_ignore_ascii_case(last) {
        return None;
    }
    let problem = Problem {
        facts: cut.into_iter().map(|(s, _)| s).collect(),
        ask,
        form: form(written)?,
    };
    // Each tool accepts only its own complete grammar, so at most one answers.
    let has = |word: &str| lower.contains(word);
    let percent = has("%") || has("percent");
    let tools: [(bool, Tool); 6] = [
        (has(" term"), sequence::solve),
        (has("ratio"), ratio::solve),
        (percent && has(" of "), mixture::solve),
        (percent && has("price"), chain::solve),
        (has(" hour"), trip::solve),
        (has("how many"), system::solve),
    ];
    tools
        .into_iter()
        .find_map(|(likely, tool)| likely.then(|| tool(&problem)).flatten())
}

/// The answer of the readers that work by role. Each demands its own whole
/// structure; should two ever disagree, neither is trusted.
fn loose(text: &str, lower: &str) -> Option<String> {
    // These stories run to a few hundred bytes; a far longer text is not
    // one of them, and striking parts from it one by one would be slow.
    if text.len() > 1200 {
        return None;
    }
    let problem = free::Loose::read(text)?;
    let has = |word: &str| lower.contains(word);
    let percent = has("%") || has("percent") || has("per cent");
    let hourly = has(" hour") || has("mph") || has("km/h");
    type Tool = fn(&free::Loose) -> Option<String>;
    let tools: [(bool, Tool); 6] = [
        (has("ratio"), shares::solve),
        (hourly, journey::solve),
        (has("how many") || has("number of"), kinds::solve),
        (percent, markup::solve),
        (percent, blend::solve),
        (has(" term") || has("sequence"), terms::solve),
    ];
    let mut answers = tools
        .into_iter()
        .filter_map(|(likely, tool)| likely.then(|| tool(&problem)).flatten());
    let first = answers.next()?;
    answers.all(|other| other == first).then_some(first)
}

/// The answers of both readers, the exact one first.
fn answers(task: &str) -> Option<(Option<String>, Option<String>)> {
    if task.len() > 4096 || !task.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let cues = [
        "ow many",
        "number of",
        "ratio",
        " term",
        "sequence",
        "%",
        "percent",
        " hour",
        "mph",
        "km/h",
    ];
    if !cues.iter().any(|cue| task.contains(cue)) {
        return None;
    }
    let text = free::plain(task);
    if !text.is_ascii() {
        return None;
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_ascii_lowercase();
    if HYPOTHETICAL.iter().any(|w| lower.contains(w)) {
        return None;
    }
    Some((exact(&text, &lower), loose(&text, &lower)))
}

pub(super) fn solve(task: &str) -> Option<String> {
    match answers(task)? {
        (Some(a), Some(b)) if a != b => None,
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
#[path = "figures/tests.rs"]
mod tests;
