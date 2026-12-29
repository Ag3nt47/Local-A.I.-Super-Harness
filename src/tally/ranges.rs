//! Count the whole numbers in a stated range that meet a list of conditions,
//! by testing every one of them. The range is found wherever it stands; the
//! words before it only introduce the numbers, the words after it are the
//! conditions.
use super::clauses;
use super::cond::{self, Cond, Test};
use super::text::{named, number, Reply};
use super::Question;

/// More candidates than this would take too long to test one by one.
const SPAN: u64 = 100_000;

/// Ways of saying that both ends of a range count.
macro_rules! closed {
    ($name:literal) => {
        concat!(
            r"(?:,? \(?(?P<",
            $name,
            ">inclusive|inclusively|exclusive|both inclusive|both included",
            r"|(?:with )?both (?:ends|endpoints|limits) (?:included|counted)",
            r"|including both(?: ends| endpoints)?)\)?)?"
        )
    };
}

/// The kinds of number a question may count.
macro_rules! kind {
    () => {
        r"(?:(?:positive|natural|counting|whole) )*(?:numbers|integers)"
    };
}

/// Whether a kind of number leaves zero out.
fn sure(kind: &str) -> bool {
    ["positive", "natural", "counting"]
        .iter()
        .any(|word| kind.contains(word))
}

/// A range as (first, last, whether the ends are open to interpretation).
fn range(found: &regex::Captures) -> Option<(u64, u64, bool)> {
    let value = |group: &str| number(named(found, group));
    let ends = found
        .name("ends")
        .or(found.name("shut"))
        .map_or("", |m| m.as_str());
    let inner = |low: u64, high: u64| Some((low.checked_add(1)?, high.checked_sub(1)?, false));
    if found.name("a").is_some() {
        // "between 10 and 20" alone does not say whether the ends count.
        let (low, high) = (value("a")?, value("b")?);
        return match ends {
            "" => Some((low, high, true)),
            "exclusive" => inner(low, high),
            _ => Some((low, high, false)),
        };
    }
    if found.name("c").is_some() {
        let (low, high) = (value("c")?, value("d")?);
        return if ends == "exclusive" {
            inner(low, high)
        } else {
            Some((low, high, false))
        };
    }
    if found.name("e").is_some() {
        let low = if named(found, "lt1") == "<" {
            value("e")?.checked_add(1)?
        } else {
            value("e")?
        };
        let high = if named(found, "lt2") == "<" {
            value("f")?.checked_sub(1)?
        } else {
            value("f")?
        };
        return Some((low, high, false));
    }
    if found.name("p").is_some() {
        // "greater than 99 and less than 500": each limit says if it counts.
        let low = match named(found, "lo") {
            "at least" | "no less than" | "not less than" => value("p")?,
            _ => value("p")?.checked_add(1)?,
        };
        let high = match named(found, "hi") {
            "less than" | "smaller than" | "below" | "under" => value("q")?.checked_sub(1)?,
            _ => value("q")?,
        };
        return Some((low, high, false));
    }
    if found.name("g").is_some() {
        // "1, 2, ..., 50" or "1, 2, 3, ..., 50": a run that starts at its first number.
        let (first, second, last) = (value("g")?, value("h")?, value("j")?);
        let third = found.name("i").map(|m| number(m.as_str()));
        let run = second == first.checked_add(1)?
            && third.is_none_or(|third| third == second.checked_add(1));
        return run.then_some((first, last, false));
    }
    if found.name("len").is_some() {
        // Whether 0 is a one-digit number is a matter of taste.
        let length = u32::try_from(value("len")?).ok()?;
        if !(2..=5).contains(&length) {
            return None;
        }
        let low = 10u64.checked_pow(length - 1)?;
        return Some((low, low.checked_mul(10)?.checked_sub(1)?, false));
    }
    // "Positive integers up to 300": the count starts at 1 only because the
    // kind rules out zero, which is a multiple of everything.
    if !sure(named(found, "pos")) {
        return None;
    }
    let bound = value("k")?;
    let high = if found.name("under").is_some() {
        bound.checked_sub(1)?
    } else {
        bound
    };
    Some((1, high, false))
}

/// What the words before the range say besides introducing the numbers.
#[derive(Default)]
struct Lead {
    asks: bool,
    even: Option<bool>,
    positive: bool,
    length: Option<usize>,
}

/// Read the words that lead up to the range. They may ask the question
/// ("how many", "count the"), name the kind of number and call it even, odd
/// or so many digits long; any other word is not understood.
fn lead(text: &str) -> Option<Lead> {
    #[rustfmt::skip]
    const PLAIN: &[&str] = &[
        "of", "among", "amongst", "the", "all", "consider", "take", "look", "at", "in", "list",
        "set", "range", "let", "us", "for", "from", "numbers", "integers", "there", "are", "lying",
        "that", "lie", "lies", "n", "k", "x", "m", "with", "where", "satisfying", "we", "think",
        "about", "examine", "values", "is", "a", "an", "interval", "to", "running", "going",
        "ranging", "inclusive", "every", "each", "integer", "satisfy", "satisfies", "such", "y",
        "counting",
    ];
    let mut out = Lead::default();
    let text = text
        .replace("count how many", "how many")
        .replace("how many", "how-many")
        .replace("number of", "how-many");
    for word in text.split([' ', ',', ';', ':']).filter(|w| !w.is_empty()) {
        match word {
            "how-many" | "count" if !out.asks => out.asks = true,
            "even" | "odd" if out.even.is_none() => out.even = Some(word == "even"),
            "positive" | "natural" | "counting" => out.positive = true,
            "whole" | "find" | "determine" | "what" | "total" => {}
            _ => {
                if let Some(count) = word.strip_suffix("-digit") {
                    out.length = Some(usize::try_from(number(count)?).ok()?);
                } else if !PLAIN.contains(&word) {
                    return None;
                }
            }
        }
    }
    Some(out)
}

pub(super) fn solve(question: &Question) -> Option<String> {
    if question.low.len() > 3 || !matches!(question.reply, None | Some(Reply::Number)) {
        return None;
    }
    let text = question.low.join(" ; ");
    if !(text.contains("how many") || text.contains("count") || text.contains("number of")) {
        return None;
    }
    let found = re!(
        r"\bbetween (?P<a>",
        num!(),
        r") and (?P<b>",
        num!(),
        r")",
        closed!("ends"),
        r"|\b(?:(?:from|in the range(?: from| of)?|in the interval(?: from)?|ranging from",
        r"|starting (?:at|from)|running from|going from) )?(?P<c>",
        num!(),
        r")(?: (?:to|through|thru|up to|up to and including|until|till) |-)(?P<d>",
        num!(),
        r")",
        closed!("shut"),
        r"|(?P<e>",
        num!(),
        r") (?P<lt1><=?) [a-z] (?P<lt2><=?) (?P<f>",
        num!(),
        r")|(?P<lo>greater than|more than|above|over|larger than|bigger than|at least",
        r"|no less than|not less than) (?P<p>",
        num!(),
        r"),? (?:and|but|yet) (?P<hi>less than|smaller than|below|under|at most|no more than",
        r"|not more than|no greater than|not greater than) (?P<q>",
        num!(),
        r")|(?P<g>",
        num!(),
        r"), (?P<h>",
        num!(),
        r"),(?: (?P<i>",
        num!(),
        r"),)? ?\.\.\. ?,? (?P<j>",
        num!(),
        r")|(?P<pos>",
        kind!(),
        r") (?:that are |which are )?(?:(?P<under>less than|below|under|smaller than)",
        r"|up to|not exceeding|no greater than|not greater than|at most|no more than",
        r"|not more than|less than or equal to) (?P<k>",
        num!(),
        r")"
    )
    .captures(&text)
    // A number of digits is the range only when no other range is given.
    .or_else(|| re!("(?P<len>", num!(), ")-digit ", kind!()).captures(&text))?;
    let (low, high, loose) = range(&found)?;
    let whole = found.get(0)?;
    let (before, after) = (text.get(..whole.start())?, text.get(whole.end()..)?);
    let mut lead = lead(before)?;
    lead.positive |= sure(named(&found, "pos"));
    // The question comes before the range or right after it, not both.
    let after = re!(
        r"^[,; ]*(?:(?P<asks>(?:count |find |determine )?how many|count",
        r"|(?:find |determine |give |compute |calculate |what is )the (?:total )?number of)",
        r"(?: of (?:them|these|those)(?: (?:numbers|integers))?| those| the ones| all those",
        r"| (?:such |of the |of these |of those |the )?(?:(?P<parity>even|odd) )?",
        kind!(),
        r")?,? )?(?:are there )?(?:and |that |which )?(?P<rest>.+)$"
    )
    .captures(after)?;
    if lead.asks == after.name("asks").is_some() || (lead.positive && low == 0) {
        return None;
    }
    if let Some(parity) = after.name("parity") {
        if lead.even.is_some() {
            return None;
        }
        lead.even = Some(parity.as_str() == "even");
    }
    if low > high || high - low >= SPAN {
        return None;
    }
    let subjects = ["they", "that", "which", "who", "each", "it"];
    let mut conds = clauses::read(&clauses::tidy(named(&after, "rest")), &subjects)?;
    if let Some(even) = lead.even {
        conds.push(Cond::Value(Test::Even(even)));
    }
    if let Some(length) = lead.length {
        conds.push(Cond::Length(length));
    }
    let mut buffer = [0u8; 20];
    let mut fits = |value: u64| cond::all(&conds, value, cond::digits(value, &mut buffer));
    let mut count = 0u64;
    for value in low..=high {
        if fits(value)? {
            // An end that fits makes the reading of the range matter.
            if loose && (value == low || value == high) {
                return None;
            }
            count += 1;
        }
    }
    Some(count.to_string())
}
