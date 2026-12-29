//! A sequence in which each term is made from the two before it: their sum
//! is halved, or has something added, according to whether it is even or
//! odd. The rule is read as events in order (a parity, an operation) that
//! must pair off; stated later terms must agree with the rule as read.
use super::page::{self, clean, numbers, ordinal, strike, Number, Page};
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Half,
    Plus(i128),
    Minus(i128),
    Times(i128),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Event {
    Even,
    Odd,
    Other,
    Do(Step),
}

// Words these rules are told with; they are safe only because the events
// must pair off exactly.
const RULE: &[&str] = &[
    "add",
    "adds",
    "added",
    "adding",
    "sum",
    "total",
    "plus",
    "half",
    "halve",
    "halved",
    "halves",
    "divided",
    "divide",
    "more",
    "each",
    "every",
    "if",
    "otherwise",
    "else",
    "both",
    "previous",
    "last",
    "before",
    "after",
    "next",
    "first",
    "second",
    "then",
    "should",
    "list",
    "together",
    "pair",
    "again",
    "only",
    "increased",
    "back",
    "equal",
    "equals",
    "or",
    "than",
    "above",
    "below",
    "beyond",
];
const SCENE: &[&str] = &[
    "each", "every", "first", "second", "last", "previous", "before", "after", "next", "both",
    "start", "list", "add", "adds", "added", "adding", "sum", "total", "together", "pair", "then",
    "again", "expected", "until", "beyond", "equal", "equals",
];

// What the members of a sequence may be called.
macro_rules! noun {
    () => {
        r"(?:terms?|numbers?|entry|entries|values?|items?|elements?|members?|figures?|positions?|places?|rungs?|lines?|rows?|steps?|cells?|predecessors?)"
    };
}

/// True when a sentence says what depends on the sum being even or odd.
fn tested(text: &str) -> bool {
    re!(r"\b(?:even|odd|otherwise)\b").is_match(text)
}

// Words a rule can be told in without adding anything to it.
const TOLD: &[&str] = &[
    "the",
    "an",
    "of",
    "to",
    "it",
    "its",
    "is",
    "are",
    "be",
    "as",
    "so",
    "on",
    "in",
    "by",
    "for",
    "with",
    "at",
    "and",
    "or",
    "if",
    "when",
    "whenever",
    "where",
    "then",
    "otherwise",
    "while",
    "but",
    "should",
    "even",
    "odd",
    "that",
    "this",
    "these",
    "those",
    "them",
    "they",
    "their",
    "which",
    "each",
    "every",
    "any",
    "all",
    "later",
    "new",
    "next",
    "further",
    "subsequent",
    "following",
    "follows",
    "follow",
    "after",
    "before",
    "from",
    "onward",
    "onwards",
    "beyond",
    "term",
    "terms",
    "number",
    "numbers",
    "value",
    "values",
    "entry",
    "entries",
    "sequence",
    "list",
    "row",
    "chain",
    "series",
    "sum",
    "sums",
    "total",
    "totals",
    "result",
    "answer",
    "add",
    "adds",
    "added",
    "adding",
    "together",
    "up",
    "more",
    "than",
    "plus",
    "take",
    "takes",
    "taken",
    "make",
    "makes",
    "made",
    "get",
    "gets",
    "gives",
    "give",
    "given",
    "becomes",
    "become",
    "comes",
    "come",
    "goes",
    "write",
    "writes",
    "written",
    "down",
    "let",
    "denote",
    "equals",
    "equal",
    "you",
    "we",
    "my",
    "your",
    "our",
    "have",
    "has",
    "had",
    "depends",
    "depend",
    "built",
    "build",
    "formed",
    "form",
    "found",
    "find",
    "worked",
    "work",
    "out",
    "obtained",
    "obtain",
    "produced",
    "produce",
    "computed",
    "compute",
    "calculated",
    "calculate",
    "derived",
    "determined",
    "generated",
    "rule",
    "rules",
    "just",
    "simply",
    "does",
    "do",
    "one",
    "increased",
    "increase",
    "greater",
    "larger",
    "higher",
    "divided",
    "divide",
    "halved",
    "halve",
];

/// True when each "even" or "odd" is said of the sum. "If n is even" and
/// "if the previous term is odd" may agree with the worked terms by chance.
fn tests_the_sum(text: &str, named: bool) -> bool {
    re!(r"\b(?:even|odd)\b").find_iter(text).all(|m| {
        let before = text.get(..m.start()).unwrap_or("");
        let from = re!(
            r"[,;:.()]|\b(?:if|when|whenever|where|should|while|whereas|and|but|or|otherwise|then|unless|until)\b"
        )
        .find_iter(before)
        .last()
        .map_or(0, |cut| cut.end());
        let lead = before.get(from..).unwrap_or("").replace("'s", " is");
        let after = text.get(m.end()..).unwrap_or("");
        let summed = re!(r"\b(?:sums?|totals?|result|add|adds|added|adding|together|combined)\b");
        let another = re!(
            r"\b(?:terms?|entry|entries|values?|cells?|rungs?|n|k|i is|s|position|place|index|rank|both|either|neither|each|one|first|second|third|previous|last|latest|preceding|former|latter|new|newest|older|earlier|larger|smaller)\b"
        );
        let placed = re!(
            r"^(?:-numbered|-indexed|[- ](?:terms?|entry|entries|positions?|places?|index|indices|cells?|rungs?|n|numbered|steps?|rows?|turns?)\b)"
        );
        // "Let S be the sum": S is even when the sum is.
        let lead = if named { lead.replace(" s ", " ") } else { lead };
        (summed.is_match(&lead) || !another.is_match(&lead)) && !placed.is_match(after)
    })
}

pub(super) fn solve(page: &Page, lower: &str) -> Option<String> {
    if !(lower.contains("even") && (lower.contains("odd") || lower.contains("otherwise")))
        || matches!(page.form, Form::Json(_))
    {
        return None;
    }
    // Something else is done to the terms than adding the last two.
    let other = re!(
        r"\b(?:squar(?:e|es|ed|ing)|cub(?:e|es|ed|ing)|absolute|modulo|roots?|powers?|factorials?|reciprocals?|digit sum|digits of|(?:larger|smaller|greater|lesser|bigger) of|primes?|weighted|weights?|averag\w+)\b"
    );
    // "The 12th term after the second" is not the 12th.
    let counted_on = page.sentences.iter().any(|s| {
        s.asks
            && re!(r"\d(?:st|nd|rd|th)(?: [a-z]+)? (?:after|before|past|beyond|following|from|counting|to come)\b|\b(?:after|past|beyond|from|following) (?:the|term) (?:second|third|fourth|2|3|4)|\d(?:st|nd|rd|th) (?:new|computed|calculated|generated|added|appended|distinct|different|unique|further|later|additional|even|odd|largest|smallest)\b|^(?:is|does|was|will|are) ")
                .is_match(&s.text)
            && !re!(r"\b(?:when|if|otherwise)\b").is_match(&s.text)
    });
    let named = re!(r"\blet s\b|\bs (?:denotes?|stands for)\b|\bs ?= ?[a-z(]").is_match(lower);
    if other.is_match(lower)
        || counted_on
        || !page.sentences.iter().all(|s| tests_the_sum(&s.text, named))
    {
        return None;
    }
    let mut slates = page.slates();
    let parity = re!(r"\b(?:even|odd|otherwise)\b");
    // Looking back two terms, and phrases of position that hold no value.
    let mut back = false;
    for slate in &mut slates {
        let looks = re!(
            r"\b(?:first |opening |initial |starting )?2 (?:",
            noun!(),
            r"|most recent|previous|preceding|prior|latest|last|before|immediately|just|that|opening|of them|earlier|such|above it|below it|consecutive|successive|adjacent|neighbouring|neighboring|(?:[a-z]+ ){1,3}(?:last|latest|most recently|just before|before))\b|\b(?:previous|preceding|last|latest|prior|first|opening) 2\b|\bpair of\b|\bn ?- ?1\b.*\bn ?- ?2\b"
        );
        // What stands inside such a phrase is struck with it, so it must
        // not change the rule: "a(n-1) and twice a(n-2)".
        let twisted = re!(
            r"\b(?:twice|double[ds]?|triple[ds]?|thrice|half|third|times|more|less|fewer|than|not|no|without|at most|at least|minus|except|either|or|places?|positions?|apart|larger|smaller|larg\w+|small\w+|every|other|3)\b|[*×/]"
        );
        // The first two terms head the sequence; a rule that adds those two
        // every time is another rule.
        let fixed = re!(
            r"\b(?:add|adds|adding|added|sum|sums|summing|total|totals|from|combine|combining)(?: up| together| of)*(?: the)? (?:first|opening|initial|starting) 2\b"
        );
        if fixed.is_match(slate) {
            return None;
        }
        if looks.find_iter(slate).any(|m| twisted.is_match(m.as_str())) {
            return None;
        }
        back |= looks.is_match(slate);
        page::strike_all(slate, looks);
        page::strike_all(slate, re!(r"\b(?:the )?most recent(?:ly)?\b"));
        page::strike_all(
            slate,
            re!(
                r"\bfrom (?:the (?:third|3rd)(?: ",
                noun!(),
                "| one)?|",
                noun!(),
                r" 3) (?:on|onwards?)\b|\b(?:after|beyond|past) the (?:second|2nd)\b|\bfor n ?(?:> ?2|>= ?3)\b"
            ),
        );
    }
    if !back {
        return None;
    }
    // "plus one" and "one more" are counts here; keep every offset.
    for slate in &mut slates {
        if parity.is_match(slate) {
            let fixed = re!(r"\b(plus|add|adds|added|adding|minus|subtract) one\b")
                .replace_all(slate, "$1 1  ");
            let fixed = re!(r"\bone (more|less|is added|added)\b").replace_all(&fixed, "1   $1");
            *slate = fixed.into_owned();
        }
    }
    // The question names one place in the sequence.
    let mut wanted = None;
    for (sentence, slate) in page.sentences.iter().zip(&mut slates) {
        if !sentence.asks || parity.is_match(slate) {
            continue;
        }
        // "The twenty-fifth term" as "the 25th term".
        let worded = re!(r"\b([a-z]+(?:-[a-z]+)?) (", noun!(), r")\b");
        *slate = worded
            .replace_all(slate, |c: &regex::Captures| {
                let (word, thing) = (
                    c.get(1).map_or("", |m| m.as_str()),
                    c.get(2).map_or("", |m| m.as_str()),
                );
                match ordinal(word) {
                    // The first few are more often checks than questions.
                    Some(n) if n > 4 => format!("{n}th {thing}"),
                    _ => format!("{word} {thing}"),
                }
            })
            .into_owned();
        let place = re!(
            r"\b(\d{1,3})(?:st|nd|rd|th)\b|\b(?:",
            noun!(),
            r"|index)(?: number| no\.?)? (\d{1,3})\b|\b[a-z]\(?(\d{1,3})\)?(?:$|[ ,?])"
        );
        let found: Vec<(std::ops::Range<usize>, usize)> = place
            .captures_iter(slate)
            .filter_map(|c| {
                let n = c.get(1).or(c.get(2)).or(c.get(3))?;
                Some((c.get(0)?.range(), n.as_str().parse().ok()?))
            })
            .collect();
        for (range, n) in found {
            // The same place may be asked for twice over.
            if wanted.replace(n).is_some_and(|other| other != n) {
                return None;
            }
            strike(slate, range);
        }
    }
    let wanted = wanted?;
    // Operations: a halving, or a number with a word of adding or taking away.
    let mut events: Vec<((usize, usize), Event)> = Vec::new();
    let mut known: Vec<Option<i128>> = vec![None; 8];
    let mut opening: Vec<i128> = Vec::new();
    let mut opened_in = None;
    for s in 0..slates.len() {
        let ruled = parity.is_match(slates.get(s)?);
        if ruled {
            let text = slates.get(s)?.clone();
            for m in parity.find_iter(&text) {
                let event = match m.as_str() {
                    "even" => Event::Even,
                    "odd" => Event::Odd,
                    _ => Event::Other,
                };
                events.push(((s, m.start()), event));
            }
            let halving =
                re!(r"\bhalf\b|\bhalv(?:e|es|ed|ing)\b|\bdivid\w+ (?:[a-z]+ ){0,3}?by 2\b|/ ?2\b");
            for m in halving.find_iter(&text) {
                events.push(((s, m.start()), Event::Do(Step::Half)));
            }
            page::strike_all(slates.get_mut(s)?, halving);
            let doubling = re!(r"\bdoubl(?:e|es|ed|ing)\b|\btripl(?:e|es|ed|ing)\b");
            for m in doubling.find_iter(&text) {
                let by = if m.as_str().starts_with('d') { 2 } else { 3 };
                events.push(((s, m.start()), Event::Do(Step::Times(by))));
            }
            page::strike_all(slates.get_mut(s)?, doubling);
            let text = slates.get(s)?.clone();
            for n in numbers(&text) {
                if n.percent || n.money || n.ordinal || n.glued {
                    continue;
                }
                let before = text.get(..n.at).unwrap_or("");
                let after = text.get(n.end..).unwrap_or("");
                let plus = re!(r"(?:\b(?:plus|add|adds|added|adding|increased by|increase by|increases by|raised by) |\+ ?)(?:another |a further |an extra |on )?$").is_match(before)
                    || re!(r"^ (?:more\b|extra\b|(?:greater|higher|larger|bigger) than\b|(?:is |gets |are |being |must be |should be )?added\b)").is_match(after)
                    || re!(r"\b(?:has|gets|have|get|with) $").is_match(before) && re!(r"^ added\b").is_match(after);
                let minus = re!(r"\b(?:minus|subtract|subtracts|subtracted|subtracting|decreased by|reduced by|less|take away|takes away) $").is_match(before)
                    || re!(r"^ (?:less\b|fewer\b|(?:smaller|lower) than\b|(?:is |gets |are |being )?subtracted\b|(?:is |gets |are )?taken (?:away|off)\b)").is_match(after);
                let times =
                    re!(r"\b(?:times|multiplied by|multiply by|multiplies by) $").is_match(before);
                let k = n.value.whole().filter(|k| *k > 0 && *k < 1_000_000);
                let step = match (plus, minus, times, k) {
                    (true, false, false, Some(k)) => Step::Plus(k),
                    (false, true, false, Some(k)) => Step::Minus(k),
                    (false, false, true, Some(k)) => Step::Times(k),
                    _ => continue,
                };
                events.push(((s, n.at), Event::Do(step)));
                strike(slates.get_mut(s)?, n.at..n.end);
            }
        }
        // Terms told by their place, and the terms the sequence opens with.
        // In "first term 6" the 6 is a value, not a place.
        let noun = re!(
            r"\b(?:first|second|third|fourth|fifth|sixth|[1-6](?:st|nd|rd|th)) (",
            noun!(),
            r")\b"
        );
        let nouns: Vec<_> = noun
            .captures_iter(slates.get(s)?)
            .filter_map(|c| c.get(1).map(|m| m.range()))
            .collect();
        for range in nouns {
            strike(slates.get_mut(s)?, range);
        }
        let text = slates.get(s)?.clone();
        // "Terms 1 and 2 are 9 and 6" names places; "the opening terms 4
        // and 8" gives values. They are places when as many values follow.
        let listed = re!(r"\b", noun!(), r" ([1-6])(?: and ([1-6]))?\b");
        let indexed = re!(r"\b[a-z]\(?([1-6])\)?(?: ?=| is\b)");
        let named = re!(r"\b(?:first|second|third|fourth|fifth|sixth|[1-6](?:st|nd|rd|th))\b");
        let mut places: Vec<(usize, usize)> = Vec::new();
        for m in named.find_iter(&text) {
            places.extend(ordinal(m.as_str()).map(|i| (m.start(), i)));
        }
        for c in indexed.captures_iter(&text) {
            let place = c.get(1).and_then(|m| m.as_str().parse().ok());
            places.extend(place.map(|i| (c.get(0).map_or(0, |m| m.start()), i)));
        }
        let mut tentative: Vec<(usize, usize)> = Vec::new();
        for c in listed.captures_iter(&text) {
            let (at, end) = c.get(0).map_or((0, 0), |m| (m.start(), m.end()));
            // "Terms 4, 8" goes on as a list of values.
            if text
                .get(end..)
                .is_some_and(|rest| re!(r"^,? (?:and )?\d").is_match(rest))
            {
                continue;
            }
            for (offset, group) in [c.get(1), c.get(2)].into_iter().enumerate() {
                let place = group.and_then(|m| m.as_str().parse().ok());
                tentative.extend(place.map(|i| (at + offset, i)));
            }
        }
        page::strike_all(slates.get_mut(s)?, re!(r"\b[1-6](?:st|nd|rd|th)\b"));
        page::strike_all(slates.get_mut(s)?, indexed);
        if !tentative.is_empty() {
            let mut trial = slates.get(s)?.clone();
            page::strike_all(&mut trial, listed);
            let rest = numbers(&trial).len();
            if rest > 0 && rest == places.len() + tentative.len() {
                places.append(&mut tentative);
                *slates.get_mut(s)? = trial;
            }
        }
        places.sort_unstable();
        let text = slates.get(s)?.clone();
        let values: Vec<Number> = numbers(&text)
            .into_iter()
            .filter(|n| !(n.percent || n.money || n.ordinal || n.glued))
            .collect();
        if values.is_empty() {
            // A place with no value says where the rule starts; only
            // "the third" can say that.
            if places.iter().any(|(_, p)| *p > 3)
                || re!(r"\b(?:every|each) (?:second|third|other)\b").is_match(&text)
            {
                return None;
            }
            continue;
        }
        let whole: Vec<i128> = values
            .iter()
            .map(|n| n.value.whole())
            .collect::<Option<_>>()?;
        if places.len() == values.len() {
            for ((_, place), v) in places.iter().zip(&whole) {
                if known.get_mut(*place)?.replace(*v).is_some() {
                    return None;
                }
            }
        } else if places.is_empty() || places.iter().all(|(_, p)| *p == 1) {
            // A run of numbers: the opening terms, joined as a list.
            let listed = values.iter().zip(values.iter().skip(1)).all(|(a, b)| {
                text.get(a.end..b.at)
                    .is_some_and(|gap| re!(r"^(?:, ?| and (?:then )?|,? (?:and )?then |; | followed by |(?:,|;)? ?(?:and |but )?then (?:i|he|she|we|you|it|they) [a-z]+ )$").is_match(gap))
            });
            // "It goes on 26, 40": terms that follow the ones already told.
            let further = opened_in.is_some()
                && listed
                && re!(r"\b(?:continu\w+|goes on|go on|carries on|next|follow\w*|then|thus|so|after (?:that|those|these|which))\b").is_match(&text);
            if further {
                for (i, v) in whole.iter().enumerate() {
                    if known.get_mut(opening.len() + 1 + i)?.replace(*v).is_some() {
                        return None;
                    }
                }
                for n in values {
                    strike(slates.get_mut(s)?, n.at..n.end);
                }
                continue;
            }
            if !listed || whole.len() < 2 || opened_in.replace(s).is_some() {
                return None;
            }
            opening = whole;
        } else {
            return None;
        }
        for n in values {
            strike(slates.get_mut(s)?, n.at..n.end);
        }
    }
    // The first two terms, told one way only.
    for (i, v) in opening.iter().enumerate() {
        if known.get_mut(i + 1)?.replace(*v).is_some() {
            return None;
        }
    }
    let (a, b) = ((*known.get(1)?)?, (*known.get(2)?)?);
    // Pair each operation with its parity, in order.
    events.sort_by_key(|(at, _)| *at);
    events.dedup_by(|b, a| a.1 == b.1);
    let parities: Vec<Event> = events
        .iter()
        .map(|(_, e)| *e)
        .filter(|e| !matches!(e, Event::Do(_)))
        .collect();
    let steps: Vec<Step> = events
        .iter()
        .filter_map(|(_, e)| match e {
            Event::Do(step) => Some(*step),
            _ => None,
        })
        .collect();
    let ([p1, p2], [s1, s2]) = (parities.as_slice(), steps.as_slice()) else {
        return None;
    };
    let (on_even, on_odd) = match (p1, p2) {
        (Event::Even, Event::Odd | Event::Other) => (*s1, *s2),
        (Event::Odd, Event::Even | Event::Other) => (*s2, *s1),
        _ => return None,
    };
    // Halving an odd sum is not a whole number.
    if on_odd == Step::Half {
        return None;
    }
    // The sum of the two terms is what the rule works on.
    let summed = re!(r"\b(?:add|adds|added|adding|sum|total|plus|together)\b|\+").is_match(lower);
    if !summed || !(3..=150).contains(&wanted) {
        return None;
    }
    for (sentence, slate) in page.sentences.iter().zip(&slates) {
        let allowed = if parity.is_match(&sentence.text) {
            RULE
        } else {
            SCENE
        };
        let places = ["third", "fourth", "fifth", "sixth"];
        let fine = if sentence.asks && !parity.is_match(&sentence.text) {
            clean(
                slate,
                &[
                    "list", "should", "equal", "third", "fourth", "first", "second",
                ],
            ) && !re!(r"\b(?:how many|sum|total|average|largest|smallest|difference)\b")
                .is_match(slate)
        } else {
            clean(slate, &[allowed, &places[..], page::ORDER].concat())
        };
        if !fine {
            return None;
        }
    }
    let apply = |sum: i128, step: Step| match step {
        Step::Half => Some(sum / 2),
        Step::Plus(k) => sum.checked_add(k),
        Step::Minus(k) => sum.checked_sub(k),
        Step::Times(k) => sum.checked_mul(k),
    };
    let mut terms = vec![a, b];
    while terms.len() < wanted.max(6) {
        let sum = terms.last()?.checked_add(*terms.get(terms.len() - 2)?)?;
        let step = if sum.rem_euclid(2) == 0 {
            on_even
        } else {
            on_odd
        };
        terms.push(apply(sum, step)?);
    }
    // Words of the rule that were not understood are let pass only when two
    // worked terms confirm the reading; otherwise every word must be known.
    let confirmed = known.iter().skip(3).flatten().count() >= 2;
    let telling = re!(
        r"\b(?:even|odd|otherwise|adds?|added|adding|sums?|totals?|before|previous|preceding|last|latest|recent(?:ly)?)\b"
    );
    let strange = page.sentences.iter().zip(&slates).any(|(sentence, slate)| {
        telling.is_match(&sentence.text)
            && !(sentence.asks && !tested(&sentence.text))
            && page::words(slate).any(|w| w.len() > 1 && !TOLD.contains(&w) && !w.contains('#'))
    });
    if !confirmed && strange {
        return None;
    }
    // Later terms the text states must be the ones the rule gives.
    for (place, told) in known.iter().enumerate().skip(3) {
        if told.is_some_and(|v| terms.get(place - 1) != Some(&v)) {
            return None;
        }
    }
    render(Q::int(*terms.get(wanted - 1)?), &page.form)
}
