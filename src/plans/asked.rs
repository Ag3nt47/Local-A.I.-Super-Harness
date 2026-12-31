//! What a question asks for. A tool computes one figure, or one list; here
//! each part of the text that asks is held against the ways of asking for
//! just that figure. "How much longer", "how many are left" and "what is the
//! dearest" put another question over the same data, so a part that is not
//! known word for word makes the tool defer.
use super::page::{words, Page};
use super::{count, same_noun};
use crate::harness::pattern::Regex;
use std::ops::Range;

/// How the figure of one tool may be asked for.
pub(super) struct Asks<'a> {
    /// How a part begins, up to the thing asked for. A group named `noun`
    /// is what is counted, and must pass `counts`.
    pub(super) heads: &'a Regex,
    /// Words the rest of a part may use beside the common ones.
    pub(super) tail: &'a Regex,
    /// What the figure is a number of, by its noun.
    pub(super) counts: &'a dyn Fn(&str) -> bool,
    /// What a superlative may be said of: "the shortest route", but not "the
    /// shortest road".
    pub(super) best: &'a Regex,
    /// Whether what is to be done to the things may be named: "the time in
    /// which they can be edited".
    pub(super) done: bool,
    /// Quantities the reply instruction may name.
    pub(super) says: &'a Regex,
}

/// Units of length and time, as a question names them.
pub(super) const UNITS: &str = concat!(
    r"(?:(?:nautical )?(?:kilomet(?:re|er)s?|km|miles?|(?:centi|milli)?met(?:re|er)s?|m|cm|leagues?",
    r"|furlongs?|yards?|feet|blocks)|(?:milli)?seconds?|ms|minutes?|hours?|days?|weeks?|months?|years?)",
);

/// "What is the", "find me the", "tell us the".
pub(super) const LEAD: &str = concat!(
    r"^(?:what(?:'s| is| are| was| would be| will be)|find|determine|calculate|compute|give|state",
    r"|report|tell|name|get|identify|work out|find out|figure out)(?: me| us)?(?: the| an?)?(?: very)?",
);

pub(super) const LEAST: &str = concat!(
    r"(?:shortest|quickest|fastest|least|smallest|lowest|minimum|minimal|fewest|cheapest|soonest",
    r"|earliest)",
);

/// Orders that open a request for the figure itself.
const ORDERS: &[&str] = &[
    "find",
    "determine",
    "calculate",
    "compute",
    "count",
    "give",
    "state",
    "report",
    "tell",
    "list",
    "choose",
    "pick",
    "select",
    "identify",
    "work",
    "name",
    "get",
    "say",
    "figure",
];

/// Words that ask for nothing by themselves.
#[rustfmt::skip]
const COMMON: &[&str] = &[
    "the", "a", "an", "in", "of", "to", "from", "for", "is", "are", "be", "it", "its", "that",
    "this", "these", "those", "and", "at", "on", "with", "as", "so", "can", "could", "will",
    "would", "must", "may", "should", "i", "we", "you", "he", "she", "they", "there", "his", "her",
    "their", "our", "my", "your", "possible", "need", "needs", "needed", "required", "have", "has",
    "do", "does", "get", "gets", "given", "please", "#", "exactly", "who", "whole", "entire",
];

/// Units of money and of worth.
const COINAGE: &str = concat!(
    r"^(?:pounds?|dollars?|euros?|crowns?|florins?|shillings?|pence|penny|pennies|cents?|francs?|marks?",
    r"|ducats?|guilders?|credits?|points?|rupees?|yen|pesos?|kroner|kronor|thalers?|quid|bucks)$",
);

/// Whether a word is a superlative, as "harvest" is not.
fn extreme(word: &str) -> bool {
    re!(&format!(r"^(?:{LEAST}|[a-z]{{3,}}est|most|maximum|maximal|worst|best)$")).is_match(word)
        && !re!(concat!(
            r"^(?:harvest|forest|chest|request|interest|crest|quest|conquest|contest|priest|guest|honest",
            r"|midwest|northwest|southwest)$"
        ))
        .is_match(word)
}

/// Words that turn even a noun of the story into another quantity.
fn turns() -> &'static Regex {
    re!([concat!(
        r"^(?:more|less|fewer|other|others|another|half|double|twice|average|mean|median",
        r"|difference|sum|product|ratio|share|rest|remainder|remaining|first|second|third|last|next|both",
        r"|either|any|each|only|same|number|count|not|no|never|without|except|but|or|if|one|~|longer",
        r"|shorter|later|earlier|bigger|smaller|larger|heavier|lighter|cheaper|dearer|extra|spare|left",
        r"|free|empty|unused|wasted|[a-z]+n't|cannot)$",
    ),])
}

/// A stretch of the text in lower case with every name and number as "#",
/// every count word as "~", and without punctuation.
fn flat(page: &Page, span: Range<usize>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (index, (at, word)) in words(page.original(span.clone()), span.start)
        .into_iter()
        .enumerate()
    {
        let number = word.bytes().any(|b| b.is_ascii_digit());
        let capital = word.starts_with(|c: char| c.is_ascii_uppercase());
        let lone = word.len() == 1 && !matches!(word, "A" | "I");
        let named = capital && (index > 0 || lone) && !word.starts_with("I'") && word != "I";
        let low = word.to_ascii_lowercase();
        let opens = page
            .original(span.start..at)
            .trim_end()
            .ends_with(['.', '?', '!', ':', ';', '"', '(', ')']);
        out.push(if number || named && !opens {
            "#".to_string()
        } else if low != "one" && count(&low).is_some() {
            "~".to_string()
        } else {
            low
        });
    }
    // "The distance one must walk" speaks of anyone, not of a count.
    for at in 1..out.len() {
        if out[at - 1] == "one"
            && re!(r"^(?:must|can|has|needs|would|should|could|may)$").is_match(&out[at])
        {
            out[at - 1] = "you".to_string();
        }
    }
    out
}

/// Whether a sentence puts a question or orders the figure to be found.
fn asks(all: &[String], question: bool) -> bool {
    let links = [
        "please", "then", "now", "also", "and", "so", "kindly", "next", "finally", "just",
    ];
    let first = all.iter().find(|word| !links.contains(&word.as_str()));
    question
        || first.is_some_and(|word| ORDERS.contains(&word.as_str()))
        || all.windows(2).any(|two| {
            matches!(two, [a, b] if a == "what" && b == "is"
                || (["know", "wonder", "wondering", "out", "decide", "see"].contains(&a.as_str())
                    && ["how", "what", "which"].contains(&b.as_str())))
        })
}

/// The parts of a sentence that ask, each from its question word or order
/// to the next one.
fn parts(all: &[String]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let lead = |word: &str| {
        ORDERS.contains(&word)
            || matches!(
                word,
                "and" | "then" | "me" | "us" | "out" | "so" | "also" | "now" | "please"
            )
    };
    let mut led = true;
    for word in all {
        let opens = match word.as_str() {
            "what" | "what's" | "how" => true,
            "which" => led || out.is_empty(),
            order => led && ORDERS.contains(&order),
        };
        if opens {
            // "Find out how many" is one request.
            if out
                .last()
                .is_some_and(|part| part.iter().all(|word| lead(word)))
            {
                out.pop();
            }
            out.push(vec![word.clone()]);
        } else if let Some(part) = out.last_mut() {
            part.push(word.clone());
        }
        // "What it is" and the like open with an order only at the start.
        led = led && lead(word);
        if !led && word == "and" {
            led = true;
        }
    }
    out
}

/// Whether the text uses a word elsewhere than where it was found.
fn told(story: &[(usize, &str)], word: &str) -> bool {
    story
        .iter()
        .filter(|(_, other)| same_noun(other, word))
        .count()
        > 1
}

/// Whether the story has a word as a noun: after a number, an article or a
/// preposition that a verb cannot follow.
fn is_noun(story: &[(usize, &str)], word: &str) -> bool {
    let before = [
        "the", "a", "an", "each", "every", "all", "of", "no", "in", "either", "these", "those",
        "two-way", "its", "any", "thousand", "hundred", "million",
    ];
    word.len() > 1
        && told(story, word)
        && story.windows(2).any(|two| {
            let [(_, first), (_, second)] = two else {
                return false;
            };
            let first = first.to_ascii_lowercase();
            same_noun(second, word)
                && (before.contains(&first.as_str())
                    || first.ends_with("'s")
                    || first.bytes().all(|b| b.is_ascii_digit())
                    || count(&first).is_some())
        })
}

/// Whether every superlative in a part is said of what the tool works out.
fn of_the_best(rest: &[&str], asks: &Asks) -> bool {
    let filler =
        re!(r"^(?:possible|total|overall|combined|whole|very|and|or|single|expensive|valuable)$");
    let places = ["the", "a", "what", "how", "which", "is", "of"];
    rest.iter().enumerate().all(|(at, word)| {
        // "At least"; the head may have ended on the "at".
        let bound = ["least", "best", "most", "worst"].contains(word)
            && at
                .checked_sub(1)
                .is_none_or(|before| rest.get(before) == Some(&"at"));
        if !extreme(word) || bound {
            return true;
        }
        let said = rest
            .iter()
            .skip(at + 1)
            .find(|word| !filler.is_match(word) && !extreme(word));
        let open = ["without", "within", "while", "when", "if", "under"];
        said.is_none_or(|said| {
            open.contains(said)
                || !places.contains(said) && COMMON.contains(said)
                || asks.best.is_match(said)
        })
    })
}

/// Whether the words after the head add nothing: each is a common one, one
/// of the tool's own, or a noun of the story or just after its article.
fn follows(page: &Page, rest: &str, asks: &Asks) -> bool {
    let story = words(page.seen(), 0);
    let rest: Vec<&str> = rest.split(' ').filter(|word| !word.is_empty()).collect();
    // How many of the next words may be a noun and what describes it.
    let mut nouns = 0;
    of_the_best(&rest, asks)
        && rest.iter().enumerate().all(|(at, word)| {
            if [
                "the", "a", "an", "this", "that", "its", "his", "her", "their", "our", "my", "all",
                "every",
            ]
            .contains(word)
            {
                nouns = 2;
                return true;
            }
            if ["#", "whole", "entire"].contains(word) {
                return true;
            }
            let before = at.checked_sub(1).and_then(|at| rest.get(at)).copied();
            // "All seven jobs", but not "for two robots".
            if *word == "~" {
                return before.is_some_and(|word| {
                    ["all", "the", "these", "those", "of", "his", "her", "their", "our", "my"]
                        .contains(&word)
                });
            }
            // A price in pounds is not one in crowns.
            if re!(COINAGE).is_match(word) && before != Some("the") && !told(&story, word) {
                return false;
            }
            let near = nouns > 0;
            nouns = if COMMON.contains(word) { 0 } else { nouns - i32::from(near) };
            if COMMON.contains(word) || asks.tail.is_match(word) {
                return true;
            }
            // "Without making that least number any bigger".
            if *word == "number" && before == Some("least") {
                return true;
            }
            let ok = !turns().is_match(word)
                && !extreme(word)
                && (near
                    || is_noun(&story, word)
                    // "Post-production can be completed".
                    || before.is_some_and(|last| page.seen().contains(&format!("{last}-{word}")))
                    || asks.done && before == Some("be") && word.ends_with("ed") && told(&story, word));
            ok
        })
}

/// Whether every part of the text that asks, and what the reply is said to
/// be, name the figure of the tool and nothing else.
pub(super) fn wants(page: &Page, asks_for: &Asks) -> bool {
    for (span, question) in page.sentences() {
        let all = flat(page, span.clone());
        if arithmetic(&all.join(" ")) {
            return false;
        }
        let replies = page.replies(&span);
        if replies && !names(&all.join(" "), asks_for) {
            return false;
        }
        if !asks(&all, question) {
            continue;
        }
        let asked = parts(&all);
        if replies
            && !asked.iter().any(|part| {
                part.first()
                    .is_some_and(|w| w.starts_with("what") || w == "how" || w == "which")
            })
        {
            continue;
        }
        let polite =
            re!(r"^(?:[a-z]+ )?(?:can|could|would|will) (?:you|anyone|someone|anybody|somebody)\b")
                .is_match(&all.join(" "));
        if asked.is_empty() && question && !polite {
            return false;
        }
        for part in asked {
            let text = part.join(" ");
            // "What is needed is", "give your answer as": only a form.
            if !question && re!(r"^(?:give|state|report|tell|say|name) (?:me |us )?(?:it|your|only|just|no|nothing|the (?:answer|result|number|integer|digits))\b").is_match(&text) {
                continue;
            }
            let Some(found) = asks_for.heads.captures(&text) else {
                return false;
            };
            let noun = ["noun", "few", "many"]
                .iter()
                .find_map(|name| found.name(name))
                .map(|noun| noun.as_str());
            let end = found.get(0).map_or(0, |all| all.end());
            // "Old coins", "full cards": only a kind the story speaks of.
            let story = words(page.seen(), 0);
            let kind = ["kind", "sort", "type"]
                .iter()
                .find_map(|name| found.name(name))
                .is_some_and(|kind| !told(&story, kind.as_str().trim()));
            if kind
                || noun.is_some_and(|noun| !(asks_for.counts)(noun))
                || !follows(page, text.get(end..).unwrap_or(""), asks_for)
            {
                return false;
            }
        }
    }
    true
}

/// An order to go on reckoning with the figure: "Add 1", "then double it",
/// "plus two".
fn arithmetic(text: &str) -> bool {
    re!([
        concat!(
            r"^(?:(?:and|then|now|finally|lastly|next|please|after that|to that|to this|to the (?:answer",
            r"|result|total)) )*(?:add|subtract|deduct|multiply|divide|double|halve|triple|square|increase",
            r"|decrease|reduce|raise|lower|round|plus|minus|times|negate|reverse)\b(?: (?:it|[#~]|one|the",
            r"|that|this|your|by|up|down|off|on)(?: |$)|$)",
        ),
        concat!(
            r"\b(?:then|and) (?:add|subtract|deduct|multiply|divide|double|halve|triple|square) (?:it|[#~]",
            r"|one|the (?:answer|result|total|number|figure)|that|this)(?: |$)",
        ),
        concat!(
            r"\b(?:plus|minus|times|multiplied by|divided by|increased by|reduced by|decreased by|less) ",
            r"(?:[#~]|one)(?: (?:only|please|digits))?$",
        ),
    ])
    .is_match(text)
}

/// Whether a reply instruction names no other quantity than the figure:
/// not so in "only the number of edges" or "just the weight".
fn names(text: &str, asks: &Asks) -> bool {
    let counted = re!(
        r"\b(?:number|count|amount|total|numbers) of (?:the |all |whole |different |distinct )*([a-z]+|#|~)"
    );
    let other = re!([concat!(
        r"^(?:weights?|mass|lengths?|distances?|costs?|prices?|times?|durations?|worth|scores?|profits?",
        r"|average|mean|median|difference|product|ratio|remainder|percentages?|edges|hops|nodes|roads",
        r"|legs|stops|towns|makespan|slack|overrun|delay|loads?|capacity|space|leftover|count|parity",
        r"|initials?|letters?)$",
    ),]);
    let units = re!(&format!(r"^{UNITS}$"));
    // "A value appears as many times as it is used" speaks of the list.
    let text = text.replace("as many times as", "as often as");
    let text = text.as_str();
    // Another form of the figure, or a digit of it.
    let shape = re!([
        r"\b(?:~|one|first|last|total|sum|middle|leading) (?:of the |of its |single )*digits?\b",
        r"\band (?:the |its |a )?units?\b|\bin (?:quotes|quotation marks|brackets|bold|words|reverse)\b",
    ]);
    if shape.is_match(text) {
        return false;
    }
    counted
        .captures_iter(text)
        .filter_map(|found| found.get(1))
        .all(|noun| (asks.counts)(noun.as_str()) || asks.says.is_match(noun.as_str()))
        && text.split(' ').all(|word| {
            !(other.is_match(word) || units.is_match(word))
                || asks.says.is_match(word)
                || (asks.counts)(word)
        })
}

/// The kinds of measure a text speaks of: length, time and money.
fn kinds(text: &str) -> [bool; 3] {
    [
        re!(r"\b(?:kilomet(?:re|er)s?|km|miles?|met(?:re|er)s?|leagues?|furlongs?|yards?|lengths?|distances?)\b")
            .is_match(text),
        re!(r"\b(?:milliseconds?|seconds?|minutes?|hours?|days?|weeks?|times?|delays?|durations?|latency|quick\w*|fast\w*|soon\w*)\b")
            .is_match(text),
        re!(r"\b(?:costs?|prices?|priced|cheap\w*|fares?|fees?|expens\w*|budget|crowns|pounds|dollars|euros|pence|spen[dt])\b")
            .is_match(text),
    ]
}

/// Whether the measure asked for is one the data has: no time can be told
/// from lengths alone, and no cost.
pub(super) fn measured_so(page: &Page) -> bool {
    let (mut asked, mut stated) = (String::new(), String::new());
    for (span, question) in page.sentences() {
        let all = flat(page, span.clone());
        let to = if asks(&all, question) || page.replies(&span) {
            &mut asked
        } else {
            &mut stated
        };
        to.push_str(page.seen_in(span));
        to.push('\n');
    }
    // "How long" may be meant of either; "on a day when" asks for no time.
    let asked = re!(concat!(
        r"\bhow (?:long|far|soon|quickly)\b|\b(?:that|this|same|the mean) ?time\b",
        r"|\b(?:on|during|for) (?:an?|the|that|any|some|most|other) (?:day|days|week|month|hour|morning)\b",
    )).replace_all(&asked, " ");
    let (asked, stated) = (kinds(&asked), kinds(&stated));
    if stated.contains(&true) {
        asked
            .iter()
            .zip(stated)
            .all(|(asked, stated)| !asked || stated)
    } else {
        matches!(asked, [_, false, _])
    }
}

/// Whether a clause says that something may, but need not, be so.
pub(super) fn unsure(page: &Page, what: &Regex) -> bool {
    let doubt = re!([
        concat!(
            r"\b(?:may|might|could|can|perhaps|possibly|probably|maybe|sometimes|likely|often|occasionally",
            r"|rumou?red|expected|supposed|due|likelihood|risk|chance|unless|threatens|if not)\b",
        ),
        r"\bshould (?:be|get|soon)\b",
    ]);
    page.sentences().into_iter().any(|(span, _)| {
        let text = page.seen_in(span);
        doubt.find_iter(text).any(|found| {
            // What "may not be used" is certainly shut.
            let after = text.get(found.end()..).unwrap_or("");
            let near = after
                .find([',', ';', ':'])
                .map_or(after, |at| after.get(..at).unwrap_or(""));
            what.is_match(near)
                && !re!(r"^ (?:not|no longer|never|use|travel|pass)\b").is_match(near)
        })
    })
}
