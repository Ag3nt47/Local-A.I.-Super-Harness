//! Rules that a tool would have to know and does not. Each reader of small
//! records looks for the rules it implements, and some words around them pass
//! as plain talk. The wordings here change who, when or how much is meant, in
//! ways none of the readers of that group carries out, so an answer found
//! beside one is withheld. This is a list of known gaps and not a proof.
use crate::harness::pattern::Regex;
use std::sync::LazyLock;

macro_rules! rules {
    ($name:ident, $($pattern:literal),+ $(,)?) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(concat!("(?i)", rules!(@join $($pattern),+))).unwrap());
        warmable!($name);
    };
    (@join $first:literal $(, $rest:literal)*) => {
        concat!("(?:", $first, ")" $(, "|(?:", $rest, ")")*)
    };
}

rules!(
    FORMS,
    // A share of a stated amount, or a rule from the second one on.
    r"\b(?:half|a third|a quarter|two thirds) of (?:the|an?|its|their)\b",
    r"\bafter the (?:first|second|third)\b[^.\n]* (?:earns?|costs?|counts?|pays?)\b",
    // A moment beside the one that is stated.
    r"\b(?:days?|weeks?|hours?|minutes?|seconds?) (?:after|before) (?:its|their|the (?:start|end|due|last|third))\b",
    r"\blines? (?:after|before|above|below) (?:each|it|them|that|those)\b",
    r"\bat what (?:time|moment) (?:was|were|did) (?:its|their)\b",
    // One round or match stands for all.
    r"\bin (?:its|their) (?:first|last|final|opening) (?:match|game|shift|round|attempt)\b",
    r"\b(?:score|scores|points) (?:listed|shown|given) for the (?:final|semi|quarter|first|last)\b",
    // An amount for each of several.
    r"\bbonus points? (?:per|for each|for every)\b",
    r"\b(?:amount|cost|price|sum)(?: in [a-z]+)? per (?:person|head|member)\b",
    // The rule turned round, or cut short.
    r"\bbreaks? (?:nothing|nobody|no)\b",
    r"\bleave (?:nobody|no one|nothing|none) out\b",
    r"\bkeep only the (?:first|last|top|next)\b",
);

rules!(
    RECORDS,
    // A price for several nights together.
    r"\b(?:first|next|last) [0-9a-z]+ nights cost \$[0-9.]+[.,;]",
    // Which part of the day, or whose absence, limits a slot.
    r"[0-9]+-minute (?:early|late|morning|afternoon|evening|lunchtime|midday)\b",
    r"\b(?:nobody|no one) (?:is|can|will)\b",
    r"\b(?:is|are) (?:free|available) [0-9]{1,2}:[0-9]{2} to [0-9]{1,2}:[0-9]{2} except\b",
    // The rule turned round.
    r"\b(?:still|keep|keeps) work(?:s|ing)? (?:if|when|while)\b",
    r"\b(?:has|have|had|was|were|is|are) not (?:been )?(?:dropped|removed|eliminated|excluded)\b",
    // How many, where the reader adds up how long.
    r"\bcount the (?:outages|breaks|gaps|slots|visits|incidents)\b",
    // The last word of such a name is not a surname.
    r"\b[A-Z][a-z]+ (?:Jr|Sr|II|III|IV)\b",
);

rules!(
    SHEETS,
    // Two questions, or one about a part of the records.
    r"\?[ \n]+(?:how|what|which|who|when|where)\b[^?\n]*\?",
    r"\bacross (?:all |only )?the (?:non-)?(?:senior|junior|member|student|staff|late|unpaid)\b",
    r"\binvoices and (?:the )?(?:late )?fees\b",
    r"\btotal number of (?:seats|units|items|bookings)\b",
    r"\bafter the top\b",
    r"\bwas the [a-z]+ (?:staffed|open|covered)\b",
    r"\b(?:is|are) (?:less|more|lower|higher|fewer|greater) than the (?:expected|counted)\b",
    // A rule for a narrower or wider group than the usual one.
    r"\bfree base (?:charge|rate|fee)\b",
    r"\bexpress orders (?:in|to|for|from|of|over|under|with)\b",
    r"\bif a row comes to\b",
);

rules!(
    SYMBOLIC,
    // A state or a manner that would become a name of its own.
    r"\b[a-z]+(?:ically|ately|ally|ently) (?:stops?|starts?|sounds?|opens?|closes?|lights?|turns?|triggers?|causes?)\b",
    r"\b(?:is|are) (?:silent|quiet|mute|still|idle)\b",
    r"\bno [a-z]+ (?:is|are)\b",
    r"\b(?:nobody|no one) [a-z]+s\b",
    // "It" is another thing in the next sentence.
    r"\bit is [a-z ]+ or [^.]*\.[^.]*\bit is\b",
    // Digits and positions.
    r"\b(?:reversed?|backwards) (?:code|number|order of the digits)\b",
    r"\b(?:one|1)-(?:based|indexed)\b|\bind(?:ex|ices|exes) (?:start|begin)s? (?:at|from|with) (?:1|one)\b",
    r"\bavoid both\b",
);

/// Column names that hold back or change a row whenever they appear.
const TELLING: [&str; 13] = [
    "status",
    "state",
    "void",
    "voided",
    "waived",
    "cancelled",
    "canceled",
    "active",
    "refunded",
    "exempt",
    "deleted",
    "item",
    "product",
];

/// Whether a table has a column that decides which rows count, or how, and
/// the text around the table never speaks of it.
fn unread_column(task: &str) -> bool {
    let lower = task.to_ascii_lowercase();
    let lines: Vec<&str> = lower.lines().collect();
    let Some((delimiter, at)) = [',', '|', ';', '\t'].into_iter().find_map(|d| {
        let cells = |line: &str| line.matches(d).count();
        lines
            .windows(2)
            .position(|w| cells(w[0]) >= 2 && cells(w[0]) == cells(w[1]) && !w[0].ends_with('.'))
            .map(|at| (d, at))
    }) else {
        return false;
    };
    let prose = lines[..at].join(" ");
    let spoken: Vec<&str> = prose
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let says = |word: &str| {
        spoken
            .iter()
            .any(|w| w.trim_end_matches('s') == word.trim_end_matches('s'))
    };
    lines[at].split(delimiter).enumerate().any(|(i, name)| {
        let mut words = name.split(|c: char| !c.is_ascii_alphanumeric());
        words.any(|w| TELLING.contains(&w) && !says(w))
            && !lines[at + 1..]
                .iter()
                .filter_map(|line| line.split(delimiter).nth(i))
                .all(|cell| says(cell.trim()))
    })
}

/// Whether every list of outages belongs to a kind the rules speak of.
fn foreign_outages(task: &str) -> bool {
    let named: Vec<&str> = task
        .lines()
        .filter_map(|line| line.split_once(" outages:"))
        .filter_map(|(owner, _)| owner.split(' ').next())
        .collect();
    let prose = task.split("\n\n").next().unwrap_or("").to_ascii_lowercase();
    prose.contains("provider")
        && named.contains(&"Provider")
        && named.iter().any(|owner| *owner != "Provider")
}

/// Dates around New Year without a year have no order.
fn turn_of_year(task: &str) -> bool {
    static MONTH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b[0-9]{1,2} (Jan|Dec)[a-z]*\b(?: ([0-9]{4}))?").unwrap());
    warmable!(MONTH);
    let mut seen = [false; 2];
    for hit in MONTH.captures_iter(task) {
        if hit.get(2).is_none() {
            seen[usize::from(hit.get(1).is_some_and(|m| m.as_str() == "Dec"))] = true;
        }
    }
    seen == [true, true]
}

/// "A four digit code" of three listed digits repeats one or has another.
fn digits_left_over(task: &str) -> bool {
    static CODE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(two|three|four|five|six|seven)[ -]digit (?:code|number)\b[^.]*?\bdigits ((?:[0-9](?:, and |, | and )?)+)").unwrap()
    });
    warmable!(CODE);
    CODE.captures(task).is_some_and(|hit| {
        let said = ["two", "three", "four", "five", "six", "seven"]
            .iter()
            .position(|w| {
                hit.get(1)
                    .is_some_and(|m| m.as_str().eq_ignore_ascii_case(w))
            });
        let listed = hit
            .get(2)
            .map_or(0, |m| m.as_str().bytes().filter(u8::is_ascii_digit).count());
        said.is_some_and(|n| n + 2 != listed)
    })
}

/// A rule that spares one named person or thing.
fn spares_one(task: &str) -> bool {
    static SPARED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:does not|doesn't|do not|don't) (?:apply|count) (?:to|for) [A-Z][a-z]+")
            .unwrap()
    });
    warmable!(SPARED);
    SPARED.is_match(task)
}

/// "Lowercase the extension" and nothing about the rest of the name.
fn extension_only(task: &str) -> bool {
    let lower = task.to_ascii_lowercase();
    let extension = ["lowercase the extension", "lower-case the extension"]
        .iter()
        .any(|p| lower.contains(p));
    extension && lower.matches("lowercase").count() + lower.matches("lower-case").count() == 1
}

pub(super) fn forms(task: &str) -> bool {
    FORMS.is_match(task) || spares_one(task) || extension_only(task)
}

pub(super) fn records(task: &str) -> bool {
    RECORDS.is_match(task) || unread_column(task) || foreign_outages(task) || turn_of_year(task)
}

pub(super) fn sheets(task: &str) -> bool {
    static LABELLED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)^[A-Z][a-z]+ (?:break|off|away|leave|lunch|sick) [0-9]{1,2}:[0-9]{2}-")
            .unwrap()
    });
    warmable!(LABELLED);
    SHEETS.is_match(task) || unread_column(task) || LABELLED.is_match(task)
}

pub(super) fn symbolic(task: &str) -> bool {
    SYMBOLIC.is_match(task) || digits_left_over(task)
}

#[cfg(test)]
#[path = "scope_tests.rs"]
mod tests;
