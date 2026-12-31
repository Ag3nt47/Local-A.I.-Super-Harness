//! Word problems solved by exact search over small systems, percentages, mixtures and ratios.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
/// Several literals are joined, so a long pattern can span lines.
#[allow(unused_macros)]
macro_rules! re {
    ($($part:expr),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new(concat!($($part),+)).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "figures/blend.rs"]
mod blend;
#[path = "figures/counts.rs"]
mod counts;
#[path = "figures/dilute.rs"]
mod dilute;
#[path = "figures/free.rs"]
mod free;
#[path = "figures/haul.rs"]
mod haul;
#[path = "figures/journey.rs"]
mod journey;
#[path = "figures/kinds.rs"]
mod kinds;
#[path = "figures/markup.rs"]
mod markup;
#[path = "figures/page.rs"]
mod page;
#[path = "figures/parts.rs"]
mod parts;
#[path = "figures/percent.rs"]
mod percent;
#[path = "figures/search.rs"]
mod search;
#[path = "figures/series.rs"]
mod series;
#[path = "figures/shares.rs"]
mod shares;
#[path = "figures/terms.rs"]
mod terms;
#[path = "figures/vet.rs"]
mod vet;
#[path = "figures/whole.rs"]
mod whole;

use vet::Kind;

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

/// The one answer all readers that answered agree on, with the kind of
/// story the first of them read. Each demands its own whole structure;
/// should two ever disagree, neither is trusted.
fn agreed(mut answers: impl Iterator<Item = (Kind, String)>) -> Option<(Kind, String)> {
    let first = answers.next()?;
    answers.all(|(_, other)| other == first.1).then_some(first)
}

/// The answer of the readers that work from the data of a question: the
/// numbers with their units, the names, the relations between them.
fn data(page: &page::Page) -> Option<(Kind, String)> {
    let lower = page
        .sentences
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(". ");
    // "About $16" and "up to 25%" give no figure to reckon with.
    let hedged = re!(
        r"\b(?:about|around|circa|roughly|approximately|approx\.?|nearly|almost|up to|at most|close to|upwards of|as much as|maybe|perhaps|possibly|just (?:under|over)|well (?:under|over)) (?:an? |the )?[$#]?\d"
    );
    if hedged.is_match(&lower) || HYPOTHETICAL.iter().any(|w| lower.contains(w)) {
        return None;
    }
    type Tool = fn(&page::Page, &str) -> Option<String>;
    let tools: [(Kind, Tool); 6] = [
        (Kind::Ratio, parts::solve),
        (Kind::Trip, haul::solve),
        (Kind::Markup, percent::solve),
        (Kind::Mixture, dilute::solve),
        (Kind::Sequence, series::solve),
        (Kind::Counts, counts::solve),
    ];
    agreed(
        tools
            .iter()
            .filter_map(|(kind, tool)| Some((*kind, tool(page, &lower)?))),
    )
}

/// The answer of the readers that work clause by clause. They know fewer
/// wordings and layouts but more variants of each problem: other liquids
/// than water, other rules of sequence, one kind asked for by name.
fn clauses(task: &str) -> Option<(Kind, String)> {
    // These stories run to a few hundred bytes; a far longer text is not
    // one of them, and striking parts from it one by one would be slow.
    if task.len() > 1200 {
        return None;
    }
    let text = page::plain(task);
    if !text.is_ascii() {
        return None;
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_ascii_lowercase();
    if HYPOTHETICAL.iter().any(|w| lower.contains(w)) {
        return None;
    }
    let problem = free::Loose::read(&text)?;
    let has = |word: &str| lower.contains(word);
    let percent = has("%") || has("percent") || has("per cent");
    let hourly = has(" hour") || has("mph") || has("km/h");
    type Tool = fn(&free::Loose) -> Option<String>;
    let tools: [(bool, Kind, Tool); 6] = [
        (has("ratio"), Kind::Ratio, shares::solve),
        (hourly && !haul::besides(&lower), Kind::Trip, journey::solve),
        (
            (has("how many") || has("number of")) && !counts::besides(&lower),
            Kind::Counts,
            kinds::solve,
        ),
        (
            percent && !percent::besides(&lower),
            Kind::Markup,
            markup::solve,
        ),
        (
            percent && !dilute::besides(&lower),
            Kind::Mixture,
            blend::solve,
        ),
        (
            has(" term") || has("sequence"),
            Kind::Sequence,
            terms::solve,
        ),
    ];
    agreed(
        tools
            .into_iter()
            .filter(|(likely, _, _)| *likely)
            .filter_map(|(_, kind, tool)| Some((kind, tool(&problem)?))),
    )
}

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    // Every question answered here says how to reply, in one of these words,
    // and holds one of the words of its kind of problem.
    let replies = ["igit", "umber", "JSON", "json", "nteger", "umeral", "igure"];
    let cues = [
        "ow many",
        "umber",
        "uantit",
        "split",
        "tally",
        "tallies",
        "reakdown",
        "ount",
        "atio",
        "roportion",
        " : ",
        "%",
        "ercent",
        "er cent",
        " hour",
        "/hour",
        "mph",
        "km/h",
        " term",
        "equence",
        "even",
    ];
    let any = |words: &[&str]| words.iter().any(|w| task.contains(w));
    if !any(&replies) || !any(&cues) {
        return None;
    }
    // "10 litres are drawn off and replaced with water": what is replaced is
    // the 10 litres, so as much goes in.
    let task = &*re!(
        r"(?i)\b((?:\d+(?:\.\d+)?|[a-z]+) (?:lit(?:re|er)s?|gallons?|ml|millilit(?:re|er)s?|pints?|quarts?))((?: of the [a-z]+)? (?:is|are|was|were) (?:removed|drawn off|drained(?: off| away)?|taken out|poured (?:out|away|off)|withdrawn|siphoned off) and (?:then )?replaced (?:with|by) )((?:plain |pure |fresh |clean )?water)([,;.])"
    )
    .replace_all(task, "$1$2$1 of $3$4");
    let page = page::Page::read(task)?;
    let (kind, answer) = data(&page).or_else(|| clauses(task))?;
    // The readers pick out what they know; nothing else may be there.
    (whole::told(&page) && vet::plain(&page, kind)).then_some(answer)
}

#[cfg(test)]
#[path = "figures/tests.rs"]
mod tests;
