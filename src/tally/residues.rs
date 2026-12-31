//! Remainders: a count known only by what is left over when it is grouped
//! several ways, and the remainder of a sum of large powers.
use super::plain::{aside, bare, mere, people};
use super::text::{cap, cut, idle, loaded, named, number, plural, words, Reply};
use super::Question;

/// The most candidates a search for the unknown count walks through.
const SPAN: u64 = 1_000_000;

/// A lower or an upper limit such as "more than 10" or "at most 20", and
/// whether the limit itself is allowed.
macro_rules! limit {
    ($low:literal, $value:literal) => {
        concat!(
            "(?P<",
            $low,
            ">more than|over|above|greater than|larger than|exceeds|exceeding|at least",
            "|no fewer than|not fewer than|no less than|not less than|fewer than|less than",
            "|smaller than|under|below|at most|no more than|not more than) (?P<",
            $value,
            ">",
            num!(),
            ")"
        )
    };
}

/// One limit as (is a lower limit, the last value it allows).
fn limit(word: &str, value: u64) -> Option<(bool, u64)> {
    Some(match word {
        "more than" | "over" | "above" | "greater than" | "larger than" | "exceeds"
        | "exceeding" => (true, value.checked_add(1)?),
        "at least" | "no fewer than" | "not fewer than" | "no less than" | "not less than" => {
            (true, value)
        }
        "at most" | "no more than" | "not more than" => (false, value),
        _ => (false, value.checked_sub(1)?),
    })
}

/// Inclusive bounds and whether the ends were left open to interpretation.
fn bounds(found: &regex::Captures) -> Option<(u64, u64, bool)> {
    let value = |group: &str| number(named(found, group));
    if found.name("a").is_some() {
        // Two limits in either order: one from below and one from above.
        let first = limit(named(found, "p"), value("a")?)?;
        let second = limit(named(found, "q"), value("b")?)?;
        return match (first, second) {
            ((true, low), (false, high)) | ((false, high), (true, low)) => Some((low, high, false)),
            _ => None,
        };
    }
    if found.name("e").is_some() {
        return Some((value("e")?, value("f")?, false));
    }
    let (low, high) = (value("c")?, value("d")?);
    let strict = found.name("strict").is_some();
    match (named(found, "ends"), strict) {
        ("inclusive", false) => Some((low, high, false)),
        ("exclusive", _) | ("", true) => Some((low.checked_add(1)?, high.checked_sub(1)?, false)),
        ("", false) => Some((low, high, true)),
        _ => None,
    }
}

/// Whether a word after a count can be the things counted.
fn names(word: &str, items: &str) -> bool {
    let word = word.trim();
    word.is_empty()
        || word == "of them"
        || (!items.is_empty() && (word == items || Some(word) == items.strip_suffix('s')))
}

fn left(word: &str) -> Option<u64> {
    match word {
        "none" | "no" | "nothing" => Some(0),
        _ => number(word),
    }
}

/// The grouping statements of one sentence as (group size, left over), read
/// wherever they stand: a size is marked by "in ... of", "by" or a plural
/// such as "sevens", a rest by "left over", "remain", "leaves" and the like.
/// What was read is taken out of the sentence.
fn groupings(sentence: &mut String, items: &str, out: &mut Vec<(u64, u64)>) -> Option<()> {
    let pattern = re!(
        r"(?:there (?:are|is|will be|would be|were|was) )?\b(?P<l1>none|no|nothing|",
        num!(),
        r")(?P<n1> of them| [a-z]+)?? (?:(?:are|is|were|was|will be|would be|being|gets?) )?",
        r"(?:left over|left|remaining|remains?|over|to spare|spare|unused)\b",
        r"|\b(?:leaves|leaving|leave|remainder(?: is| of| was| being)?) (?:a |behind )?",
        r"(?:remainder (?:of )?)?(?P<l2>none|no|nothing|",
        num!(),
        r")(?:(?P<n2> of them| [a-z]+)? (?:(?:are|is) )?",
        r"(?:left over|left|remaining|over|spare|behind|unused))?\b",
        r"|(?P<l3>",
        num!(),
        r") (?:when|if|on being|upon being|on|upon|after) (?:it is |they are )?",
        r"(?:divided|division|dividing) by (?P<s3>",
        num!(),
        r")|\b(?:(?:in|into|by|among|amongst) (?:[a-z]+s of )?|[a-z]+s of ",
        r"|(?:divided|division|dividing|divide) by |modulo |mod )(?P<s>",
        num!(),
        r")\b(?: at a time| each| apiece)?|\b(?:in|into|by) (?P<p>(?:two|three|four|five|six",
        r"|seven|eight|nine|ten|eleven|twelve|[a-z]+teen)e?s|[a-z]+ties)\b|(?P<s4>",
        num!(),
        r") (?:at a time|(?:to|per) (?:a|an|each|every) [a-z]+)"
    );
    let (mut sizes, mut rests, mut ranges) = (Vec::new(), Vec::new(), Vec::new());
    // Sizes and rests are numbered in reading order so they can be paired.
    for (at, found) in pattern.captures_iter(sentence).enumerate() {
        ranges.push(found.get(0)?.range());
        let rest = found.name("l1").or(found.name("l2")).or(found.name("l3"));
        if let Some(rest) = rest {
            if !names(named(&found, "n1"), items) || !names(named(&found, "n2"), items) {
                return None;
            }
            rests.push((at, left(rest.as_str())?));
        }
        if let Some(size) = found.name("p") {
            sizes.push((at, plural(size.as_str())?));
        } else if let Some(size) = found.name("s").or(found.name("s3")).or(found.name("s4")) {
            sizes.push((at, number(size.as_str())?));
        }
    }
    if sizes.len() != rests.len() || out.len() + sizes.len() > 8 {
        return None;
    }
    // Each statement gives a size and a rest side by side, always in the
    // same order within one sentence.
    let size_first = sizes.first().zip(rests.first()).map(|(s, r)| s.0 <= r.0);
    for ((at, size), (near, over)) in sizes.iter().zip(&rests) {
        let together = at == near || (at < near) == size_first? && at.abs_diff(*near) == 1;
        if !together || *size < 2 || over >= size {
            return None;
        }
        out.push((*size, *over));
    }
    for range in ranges.into_iter().rev() {
        sentence.replace_range(range, " ~ ");
    }
    Some(())
}

/// The question itself: how many of the counted things there are. Returns
/// the name it uses for them, which may be empty.
fn asked(ask: &str) -> Option<&str> {
    let found = re!(
        r"^(?:so,? |then,? )?(?:exactly )?how many (?:",
        r"(?P<rest>(?:are|is|does|do|did|were|was|will|must|have|has)\b.*)",
        r"|(?P<w>[a-z]+)\b(?P<tail>.*))$",
        r"|^(?:what|find|determine|work out|calculate|compute|figure out|give|state) ",
        r"(?:is |was )?(?:the|that|this|my) (?:exact |total |actual )?",
        r"(?:number|count|amount|total|integer)(?: of (?P<v>[a-z]+))?\b(?P<more>.*)$",
        r"|^(?:what|which) (?:number|integer) (?P<last>.*)$"
    )
    .captures(ask)?;
    let rest = ["rest", "tail", "more", "last"].map(|group| named(&found, group));
    let fine = rest.iter().all(|rest| {
        idle(rest, &["there", "all", "total", "exactly", "must", "were"])
            && mere(rest, &["contain", "hold", "own", "attend", "attends"])
    });
    fine.then(|| {
        found
            .name("w")
            .or(found.name("v"))
            .map_or("", |m| m.as_str())
    })
}

/// The range a count lies in: two limits, "between a and b" or "from a
/// to b".
macro_rules! span {
    () => {
        concat!(
            r"\b(?:",
            limit!("p", "a"),
            r"(?: (?P<mid>[a-z]+s))?,? (?:but|and|yet|though) (?:also )?",
            limit!("q", "b"),
            r"|(?P<strict>strictly )?between (?P<c>",
            num!(),
            r") and (?P<d>",
            num!(),
            r")(?:,? (?P<ends>inclusive|exclusive))?|from (?P<e>",
            num!(),
            r") to (?P<f>",
            num!(),
            r"))"
        )
    };
}

/// Words for putting things in groups, and for the groups.
#[rustfmt::skip]
const SETS: &[&str] = &[
    "sort", "sorts", "sorted", "sorting", "pack", "packs", "packed", "packing", "put", "puts",
    "putting", "lay", "lays", "laid", "laying", "line", "lines", "lined", "lining", "arrange",
    "arranges", "arranged", "arranging", "stack", "stacks", "stacked", "stacking", "group",
    "groups", "grouped", "grouping", "share", "shared", "sharing", "split", "splitting", "place",
    "placed", "placing", "bundle", "bundled", "tied", "tying", "seated", "seating", "boxed", "bagged", "bagging", "crated", "bottled", "batched",
    "filled", "filling", "loaded", "loading", "counted", "counting", "rows", "boxes", "bags",
    "divide", "dividing", "piles", "crates", "bunches", "teams", "tables", "trays", "columns", "leaves", "leave",
    "remainder", "left", "leaving", "people", "stand", "stood", "march", "marching",
];

/// A count in a stated range, pinned down by several remainders.
pub(super) fn together(question: &Question) -> Option<String> {
    let (ask, facts) = question.low.split_last()?;
    // "Find the number between 500 and 900 that leaves ..." asks and
    // describes in one sentence.
    let whole = re!(
        r"^(?:(?:find|determine|work out|identify|what is|which is|name|give) (?:the|a) ",
        r"(?:(?:one|only|unique|whole|positive) )*|(?:what|which) (?:whole |positive )?)",
        r"(?:number|integer) (.+)$"
    )
    .captures(ask)
    // "The number of ..." asks for a count of things, not for one number.
    .filter(|found| facts.is_empty() && !cap(found, 1).starts_with("of "));
    let described = whole.as_ref().map(|found| [cap(found, 1).to_string()]);
    let (ask, facts) = match &described {
        Some(described) => ("what is the number", described.as_slice()),
        None => (ask.as_str(), facts),
    };
    let wordy = |s: &String| {
        ["left", "remain", " over", "spare", "divi", "leav"]
            .iter()
            .any(|cue| s.contains(cue))
    };
    if facts.is_empty() || !facts.iter().any(wordy) {
        return None;
    }
    if !matches!(question.reply, None | Some(Reply::Number)) {
        return None;
    }
    let wanted = asked(ask)?;
    let mut facts: Vec<String> = facts
        .iter()
        .map(|fact| {
            re!(r"\b(?:exactly|precisely|just) ")
                .replace_all(fact, "")
                .into_owned()
        })
        .collect();
    let limits = re!(span!());
    let named_limits = re!(span!(), r" (?P<items>[a-z]+s)\b");
    // The range is stated once, with or without the name of the things.
    let mut setting = None;
    let mut touched = vec![false; facts.len()];
    for (fact, touched) in facts.iter_mut().zip(touched.iter_mut()) {
        // The things may be named after either limit, or after both. A
        // word that only looks like a plural ("has", "leaves") is left be.
        let read = |found: &regex::Captures| {
            let (mid, end) = (named(found, "mid"), named(found, "items"));
            let verbs = [
                "has", "is", "was", "leaves", "gives", "does", "yields", "its", "this",
            ];
            if loaded(mid) || loaded(end) || verbs.contains(&end) || verbs.contains(&mid) {
                return None;
            }
            if !(mid.is_empty() || end.is_empty() || mid == end) {
                return None;
            }
            let items = if end.is_empty() { mid } else { end };
            Some((bounds(found), items.to_string()))
        };
        let Some(found) = cut(fact, named_limits, read).or_else(|| cut(fact, limits, read)) else {
            continue;
        };
        if setting.is_some() {
            return None;
        }
        setting = Some((found.0?, found.1));
        *touched = true;
        if let Some(of) = cut(fact, re!(r"\bnumber of ([a-z]+s)\b"), |found| {
            Some(found.get(1)?.as_str().to_string())
        }) {
            setting = setting.map(|(range, _)| (range, of));
        }
    }
    let ((low, high, loose), items) = setting?;
    let mut groups = Vec::new();
    let mut grouped = vec![false; facts.len()];
    let rows = facts
        .iter_mut()
        .zip(touched.iter_mut())
        .zip(grouped.iter_mut());
    for ((fact, touched), grouped) in rows {
        let before = groups.len();
        groupings(fact, &items, &mut groups)?;
        *grouped = groups.len() > before;
        *touched |= *grouped;
    }
    // The question has to be about the same things, or about "the number".
    // The word for a group ("crates of 12") was taken out above, so it
    // cannot pass for the things counted.
    let about = |word: &str| facts.iter().any(|fact| words(fact).any(|w| w == word));
    if !(wanted.is_empty() || wanted == items || (items.is_empty() && about(wanted))) {
        return None;
    }
    // Whatever was not read must be harmless; a sentence nothing was read
    // from may only set the scene, so it cannot come after the last fact.
    if touched.last() != Some(&true) {
        return None;
    }
    let joiners = [
        "when", "if", "whenever", "but", "and", "then", "instead", "again", "also", "all", "each",
        "every", "once", "there", "which", "total", "were", "many", "gives", "giving", "give",
    ];
    // Who or what is grouped has to be what is counted: "the girls leave 5
    // over" says nothing about all the pupils.
    let mut known = people(&question.raw);
    for (at, fact) in facts
        .iter()
        .enumerate()
        .filter(|(at, _)| grouped.get(*at) == Some(&true))
    {
        let owner = words(fact).filter_map(|word| word.strip_suffix("'s"));
        // "Ann's eggs" are some of them, unless Ann was spoken of before.
        for name in owner {
            let told = facts
                .iter()
                .take(at)
                .any(|fact| words(fact).any(|w| w.starts_with(name)));
            if at > 0 && !told {
                return None;
            }
        }
    }
    known.extend([items.clone(), wanted.to_string()]);
    let mut known: Vec<&str> = known.iter().map(String::as_str).collect();
    known.extend(joiners);
    known.extend(SETS);
    for ((fact, touched), grouped) in facts.iter().zip(&touched).zip(&grouped) {
        let fine = if *touched {
            idle(fact, &joiners) && (!grouped || bare(fact, &known))
        } else {
            aside(fact)
        };
        if !fine {
            return None;
        }
    }
    if groups.len() < 2 {
        return None;
    }
    let (step, over) = groups.iter().copied().max()?;
    if low > high || (high - low) / step >= SPAN {
        return None;
    }
    // Walk the candidates of the largest group size only.
    let mut value = low.checked_add((over + step - low % step) % step)?;
    let mut found = None;
    while value <= high {
        if groups.iter().all(|(k, r)| value % k == *r) {
            // An end of "between a and b" may or may not count.
            if found.is_some() || (loose && (value == low || value == high)) {
                return None;
            }
            found = Some(value);
        }
        value = value.checked_add(step)?;
    }
    found.map(|value| value.to_string())
}
