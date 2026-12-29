//! A vessel of mixture from which some is taken and replaced, step by
//! step, by a mixture of another strength or by water; the final strength
//! is asked for. The amounts tell the story: after the first, they come in
//! equal pairs, the first of each pair taken out and the second put in.
//! The words need only confirm that order.
use super::page::{self, clean, numbers, strike, Number, Page};
use super::*;

macro_rules! out_words {
    () => {
        r"\b(?:remov\w*|draw(?:s|n)? off|drew off|drain\w*|takes?|taken|took|taking|pour(?:s|ed|ing)? (?:out|away|off)|scoop\w*|ladl\w*|withdr\w+|siphon\w*|empt(?:y|ies|ied|ying)|r[au]n off|runs off|tip(?:s|ped)? out|discard\w*|extract\w*|bail\w*|dr[au]nk|spill(?:s|ed)?|leak(?:s|ed)?|dispens\w+|decant\w*|pump(?:s|ed|ing)? (?:out|off)|out)\b"
    };
}
macro_rules! in_words {
    () => {
        r"\b(?:replac\w+|add(?:s|ed|ing)?|pour(?:s|ed|ing)? (?:in|back)|top(?:s|ped|ping)?|refill\w*|fill(?:s|ed|ing)?|puts?|putting|substitut\w+|introduc\w+|(?:swap|swaps|swapped|swapping|exchang(?:e|es|ed|ing)|trad(?:e|es|ed|ing)) (?:it |them |this |these )?(?:for|with)|(?:made|makes?|making) (?:it |this )?(?:up|good))\b|\bin(?:$|[,;.)]| \()"
    };
}

// Words of sequence and of remainder that these stories are told with.
const TELLING: &[&str] = &[
    "rest",
    "remaining",
    "remainder",
    "other",
    "only",
    "until",
    "each",
    "every",
    "all",
    "both",
    "back",
    "add",
    "adds",
    "added",
    "adding",
    "total",
    "left",
];

// Words beside a strength that do not name what is dissolved.
const PLAIN: &[&str] = &[
    "by",
    "is",
    "are",
    "was",
    "were",
    "and",
    "or",
    "in",
    "of",
    "the",
    "a",
    "an",
    "then",
    "to",
    "with",
    "at",
    "so",
    "while",
    "but",
    "which",
    "that",
    "it",
    "this",
    "its",
    "their",
    "final",
    "initial",
    "starting",
    "opening",
    "original",
    "same",
    "solution",
    "mixture",
    "mix",
    "strong",
    "strength",
    "concentration",
    "concentrate",
    "stock",
    "has",
    "have",
    "had",
    "new",
    "current",
    "whose",
    "before",
    "after",
    "as",
    "for",
    "from",
    "into",
    "being",
    "been",
    "volume",
    "weight",
    "also",
    "again",
    "instead",
    "only",
    "replacement",
    "liquid",
    "blend",
    "drink",
    "fluid",
];
// Words a question about the final strength may use beyond the story's own.
const ASKING: &[&str] = &[
    "what",
    "which",
    "how",
    "much",
    "many",
    "is",
    "are",
    "was",
    "were",
    "be",
    "does",
    "do",
    "did",
    "the",
    "a",
    "an",
    "of",
    "in",
    "at",
    "to",
    "for",
    "on",
    "by",
    "with",
    "it",
    "its",
    "that",
    "this",
    "now",
    "end",
    "final",
    "finally",
    "after",
    "both",
    "all",
    "last",
    "then",
    "percent",
    "percentage",
    "concentration",
    "strength",
    "strong",
    "mixture",
    "solution",
    "contents",
    "content",
    "find",
    "work",
    "out",
    "determine",
    "calculate",
    "compute",
    "give",
    "tell",
    "me",
    "state",
    "there",
    "have",
    "has",
    "contain",
    "contains",
    "made",
    "up",
    "consist",
    "consists",
    "resulting",
    "result",
    "left",
    "steps",
    "step",
    "changes",
    "change",
    "swaps",
    "swap",
    "operations",
    "operation",
    "exchanges",
    "exchange",
    "second",
    "third",
    "been",
    "done",
    "volume",
    "i",
    "need",
    "want",
    "know",
    "please",
    "as",
    "expressed",
    "terms",
    "figure",
    "value",
    "number",
    "when",
    "once",
    "finished",
    "complete",
    "completed",
    "everything",
    "makes",
    "make",
    "accounts",
    "account",
    "exactly",
    "point",
    "stage",
    "present",
    "currently",
    "moment",
    "time",
    "today",
    "afterwards",
    "by",
    "my",
    "your",
    "his",
    "her",
    "our",
    "their",
    "following",
    "finish",
    "close",
    "conclusion",
    "ends",
    "ended",
    "eventually",
    "ultimately",
    "stand",
    "stands",
    "part",
    "form",
    "composed",
];

// What a step of taking out and putting in may be called.
macro_rules! step {
    () => {
        r"(?:steps?|changes?|swaps?|operations?|exchanges?|replacements?|stages?|rounds?|refills?|dilutions?|transfers?|top-ups?)"
    };
}

/// The sentences with their turns of phrase undone: how long the vessel is
/// stirred is dropped, and "the same amount" becomes the amount it repeats.
fn plainer(page: &Page) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut last: Option<String> = None;
    let steps = page
        .sentences
        .iter()
        .filter(|s| !s.asks)
        .flat_map(|s| numbers(&s.text))
        .filter(|n| !n.percent)
        .count()
        / 2;
    for sentence in &page.sentences {
        let mut text = re!(
            r"\b(stir|stirs|stirred|stirring|mix|mixes|mixed|mixing|shake|shakes|shaken|shaking|whisks?|whisked)((?: [a-z]+){0,3}?)(?: for)? \d+ (?:full |whole |good |complete )?(?:times|turns?|minutes?|seconds?|hours?)\b"
        )
        .replace_all(&sentence.text, "$1$2")
        .into_owned();
        if sentence.asks {
            // "After 2 exchanges": all that were told.
            let counted = re!(r"\b(?:the |these |those )?(\d+) (", step!(), r")\b");
            text = counted
                .replace_all(&text, |c: &regex::Captures| {
                    let told = c.get(1).and_then(|m| m.as_str().parse().ok()) == Some(steps);
                    let index = if told { 2 } else { 0 };
                    c.get(index).map_or("", |m| m.as_str()).to_string()
                })
                .into_owned();
        }
        let same = re!(
            r"\b(?:the same|an equal|the same exact|that same) (?:amount|volume|quantity)\b|\bas much\b"
        );
        while let Some(found) = same.find(&text) {
            let before = numbers(text.get(..found.start())?);
            let repeated = match before.iter().rev().find(|n| !n.percent) {
                Some(n) => text.get(n.at..n.unit_end)?.to_string(),
                None => last.clone()?,
            };
            text.replace_range(found.range(), &repeated);
        }
        if let Some(n) = numbers(&text).iter().rev().find(|n| !n.percent) {
            last = Some(text.get(n.at..n.unit_end)?.to_string());
        }
        out.push(text);
    }
    Some(out)
}

/// Strengths of two different kinds, or steps done more than once.
pub(super) fn besides(lower: &str) -> bool {
    let kinds = lower.contains("by volume") && re!(r"\bby (?:weight|mass)\b").is_match(lower);
    // "Stirred again" repeats no step.
    let stirred = re!(
        r"\b(?:stir|mix|shak|blend|whisk|swirl)[a-z]*(?: [a-z]+){0,2} again\b|\bagain,? (?:[a-z]+ ){0,2}(?:stir|mix|shak|blend|whisk|swirl)"
    )
    .replace_all(lower, "");
    // "Again 5 litres are removed" is a step told in full.
    let repeated = re!(
        r"\bagain(?: ?[.;]|$)|\b(?:repeat|repeats|repeated|repeating|procedure|redone)\b|\bdone (?:again|over|twice)\b"
    );
    // A second vessel is not the one asked about, or may not be.
    let vessels = re!(
        r"\b(?:second|third|another|other|different|separate|both|two|2|3) (?:[a-z]+ )?(?:tank|vat|barrel|drum|cask|jug|bowl|bucket|pot|urn|tub|jar|vessel|container|cistern|pitcher|keg|bottle|flask|cauldron|dispenser|cooler|trough|bath)s?\b"
    );
    kinds || repeated.is_match(&stirred) || vessels.is_match(lower)
}

pub(super) fn solve(page: &Page, lower: &str) -> Option<String> {
    let rated = lower.contains('%') || lower.contains("percent") || lower.contains("per cent");
    if !rated || !lower.contains("water") || matches!(page.form, Form::Json(_)) {
        return None;
    }
    let texts = plainer(page)?;
    let mut slates = texts.clone();
    let mut amounts: Vec<(usize, Number)> = Vec::new();
    let mut rates: Vec<(usize, Number)> = Vec::new();
    for (s, sentence) in page.sentences.iter().enumerate() {
        for n in numbers(texts.get(s)?) {
            if sentence.asks || n.glued || n.ordinal || n.money {
                return None;
            }
            let end = if n.percent { n.end } else { n.unit_end };
            strike(slates.get_mut(s)?, n.at..end);
            if n.percent {
                rates.push((s, n));
            } else {
                amounts.push((s, n));
            }
        }
    }
    if besides(lower) {
        return None;
    }
    // A sentence that tells of taking out, putting in or doing again but
    // gives no amount changes the mixture in a way that cannot be reckoned.
    for (s, sentence) in page.sentences.iter().enumerate() {
        let bare = !amounts.iter().chain(&rates).any(|(at, _)| *at == s);
        let text = texts.get(s)?;
        let stirs = re!(r"\b(?:stir|mix|shak|shook|blend|whisk|swirl)[a-z]*\b").is_match(text);
        let moves = re!(out_words!()).is_match(text)
            || re!(r"\b(?:replac\w+|add(?:s|ed|ing)|pour\w*|top(?:s|ped|ping)? (?:it |the [a-z]+ )?(?:up|off|back)|refill\w*|introduc\w+|melt\w*|evaporat\w*|absorb\w*)\b").is_match(text);
        if bare && !sentence.asks && moves && !stirs {
            return None;
        }
    }
    // What each strength is a strength of: "35% honey", "a dye content of
    // 25%". Two strengths that name different things are not one mixture.
    let mut solutes: Vec<&str> = Vec::new();
    for (s, n) in &rates {
        let text = texts.get(*s)?.as_str();
        let after = re!(r"^ (?:of )?(?:pure )?([a-z]+)").captures(text.get(n.end..)?);
        let before = re!(r"\b([a-z]+) (?:concentration|content|strength|share|level|fraction|proportion)(?: by [a-z]+)?(?: of| is| at| was| =|:)? ?$")
            .captures(text.get(..n.at)?);
        let named = [after, before]
            .into_iter()
            .flatten()
            .filter_map(|c| c.get(1).map(|m| m.as_str()))
            .find(|w| !PLAIN.contains(w));
        solutes.extend(named);
    }
    // "60 litres of brine at 58% salt": brine is the mixture, salt is in it.
    let mixture = amounts
        .first()
        .and_then(|(s, n)| texts.get(*s)?.get(n.unit_end..))
        .and_then(|rest| re!(r"^ of (?:a |an |the )?([a-z]+)").captures(rest))
        .and_then(|c| c.get(1))
        .map_or("", |m| m.as_str());
    let solute_name = solutes.iter().copied().find(|w| *w != "water");
    if solutes.iter().any(|w| {
        *w != "water"
            && *w != mixture
            && solute_name.is_some_and(|name| name != *w && !same_noun(name, w))
    }) {
        return None;
    }
    // One measure for every amount; pairs of equal amounts after the first.
    let (_, whole) = amounts.first()?;
    let measure = whole.unit.clone();
    let paired = amounts.len() >= 3
        && amounts.len() % 2 == 1
        && amounts.len() <= 13
        && amounts
            .iter()
            .all(|(_, n)| n.unit == measure && n.value.positive());
    if !paired || measure.is_empty() || !clean(&measure, &[]) {
        return None;
    }
    let place = |(s, n): &(usize, Number)| (*s, n.at);
    let first_out = place(amounts.get(1)?);
    // The strength at the start, perhaps with the share of water beside it.
    let opening: Vec<&(usize, Number)> = rates.iter().filter(|r| place(r) < first_out).collect();
    // "47% water" tells of the rest: the strength is what remains.
    let share = |(s, n): &(usize, Number)| -> Option<Q> {
        let text = texts.get(*s)?;
        let wet = re!(r"^ (?:is |of (?:it |that |this |them )?(?:is |being )?|being )?(?:just |only |plain |pure |fresh |clean |ordinary )?water\b")
            .is_match(text.get(n.end..)?)
            || re!(r"(?:^|[,;:.(] ?|\b(?:the|of|and|is|its|with|plus|plain|pure|fresh) )water(?: content)?(?: by [a-z]+)?(?: (?:is|of|at|being|makes up|made up|accounts for|accounting for|making up)|:)? (?:exactly )?$")
                .is_match(text.get(..n.at)?);
        // "The water in it comes to 40%" names water further back; only a
        // strength with another name right after it is clear then.
        let (start, _) = page::clauses(text)
            .into_iter()
            .rfind(|(start, _)| *start <= n.at)?;
        let watery = re!(r"(?:^|\b(?:the|of|and|is|its|with|in|a|as|has|have|holds?|to|plus|then|how|much|plain|pure|fresh)[ -])water\b")
            .is_match(text.get(start..n.at)?.trim_start());
        let named = re!(r"^ (?:of |is |being )?(?:pure )?([a-z]+)")
            .captures(text.get(n.end..)?)
            .and_then(|c| c.get(1))
            .is_some_and(|m| solute_name == Some(m.as_str()));
        if !wet && watery && !named {
            return None;
        }
        if wet {
            Q::int(100).sub(n.value)
        } else {
            Some(n.value)
        }
    };
    let strength = match opening.as_slice() {
        [one] => share(one)?,
        [a, b] if a.1.value.add(b.1.value)? == Q::int(100) && a.0 == b.0 => {
            let text = texts.get(a.0)?.as_str();
            let watery = |n: &Number| {
                page::clauses(text)
                    .into_iter()
                    .find(|(start, c)| *start <= n.at && n.at < start + c.len())
                    .is_some_and(|(_, c)| {
                        re!(r"\b(?:water|rest|remaining|remainder|other|balance)\b").is_match(c)
                    })
            };
            // "53% juice and 47% water" says which is which directly.
            let water = |n: &Number| {
                text.get(n.end..).is_some_and(|t| re!(r"^ (?:of )?(?:it |that )?(?:is |being )?(?:plain |pure |fresh )?water\b").is_match(t))
            };
            let (first, second) = if water(&a.1) != water(&b.1) {
                (water(&a.1), water(&b.1))
            } else {
                (watery(&a.1), watery(&b.1))
            };
            match (first, second) {
                (false, true) => a.1.value,
                (true, false) => b.1.value,
                _ => return None,
            }
        }
        _ => return None,
    };
    let hundred = Q::int(100);
    if strength.sub(hundred)?.n > 0 {
        return None;
    }
    let mut volume = whole.value;
    let mut solute = volume.mul(strength)?.div(hundred)?;
    let mut later = rates.iter().filter(|r| place(r) >= first_out).peekable();
    let pairs = (amounts.len() - 1) / 2;
    for i in 0..pairs {
        let (taken, given) = (amounts.get(1 + 2 * i)?, amounts.get(2 + 2 * i)?);
        if taken.1.value != given.1.value || taken.1.value.sub(volume)?.n > 0 {
            return None;
        }
        let until = amounts.get(3 + 2 * i).map(place).unwrap_or((usize::MAX, 0));
        // What is put in: a mixture of a stated strength, or water.
        let mut strength = None;
        while let Some(rate) = later.next_if(|r| place(r) < until) {
            if place(rate) < place(given) || strength.replace(share(rate)?).is_some() {
                return None;
            }
        }
        // The words between: taking out is told before the second amount,
        // putting in after the first, and at least one of the two is told.
        // What is taken is the mixture, not one part of it.
        let taken_of = texts.get(taken.0)?.get(taken.1.unit_end..)?;
        let part = re!(r"^ of (?:the |its |pure |plain |clean )?([a-z]+)")
            .captures(taken_of)
            .and_then(|c| c.get(1))
            .map_or("", |m| m.as_str());
        if part == "water" || part != mixture && solute_name == Some(part) {
            return None;
        }
        let mut told = false;
        let (mut outs, mut adds, mut swaps) = (0_usize, 0_usize, 0_usize);
        for s in taken.0..=given.0.max(taken.0) {
            let text = texts.get(s)?.as_str();
            let floor = if i > 0 && amounts.get(2 * i).is_some_and(|(p, _)| *p == s) {
                amounts.get(2 * i).map_or(0, |(_, n)| n.unit_end)
            } else {
                0
            };
            for m in re!(out_words!()).find_iter(text) {
                if m.start() >= floor && (s, m.start()) < until {
                    if (s, m.start()) > place(given) {
                        // After the amount put in, a word of taking out
                        // must lead straight into the next step.
                        let next = amounts
                            .get(3 + 2 * i)
                            .filter(|(p, _)| *p == s && given.0 == s);
                        let leads = next.is_some_and(|(_, n)| {
                            n.at.saturating_sub(m.end())
                                < m.start().saturating_sub(given.1.unit_end)
                        });
                        if !leads {
                            return None;
                        }
                        continue;
                    }
                    outs += 1;
                    told = true;
                }
            }
            for m in re!(in_words!()).find_iter(text) {
                // "Put 8 litres in, then take 2 litres out": the "in" still
                // belongs to the step before.
                let floor = floor
                    + text
                        .get(floor..)
                        .filter(|_| floor > 0)
                        .and_then(|t| re!(r"[,;]|\bthen\b|\band\b").find(t))
                        .map_or(0, |cut| cut.start());
                if m.start() >= floor && (s, m.start()) < until {
                    if (s, m.end()) <= place(taken) {
                        return None;
                    }
                    if re!(r"^(?:add|pour|put|introduc)").is_match(m.as_str()) {
                        adds += 1;
                    } else {
                        swaps += 1;
                    }
                    told = true;
                }
            }
        }
        // "20 litres are added and 20 litres of water are added" takes
        // nothing out, and two takings put nothing in.
        let lead = texts.get(given.0)?.get(..given.1.at)?;
        let again = re!(out_words!()).find_iter(lead).last().is_some_and(|m| {
            let gap = lead.get(m.end()..).unwrap_or("");
            re!(r"^(?: (?:out|off|away|another|a|further|the|more))* ?$").is_match(gap)
        });
        if outs == 0 && swaps == 0 && adds >= 2 || again {
            return None;
        }
        // Water is named with the amount put in.
        let text = texts.get(given.0)?.as_str();
        let to = if until.0 == given.0 {
            until.1
        } else {
            text.len()
        };
        let watered = text.get(given.1.at..to.max(given.1.at)).is_some_and(|t| {
            // "Salt water at 45% salt" is a mixture, not water.
            re!(r"\b(?:([a-z]+) )?water\b").captures_iter(t).any(|c| {
                let kind = c.get(1).map_or("", |m| m.as_str());
                strength.is_none() || solute_name.is_none_or(|name| name != kind)
            })
        });
        if watered && strength.is_some() {
            return None;
        }
        // "Lemonade and water" is not water either.
        let blended = re!(
            r"^ of (?:[a-z]+ ){1,3}(?:and|with|in|plus) water\b|\bwater (?:and|plus|with) (?:some |a little )?([a-z]+) ?(?:$|[,;.])"
        );
        if watered
            && blended
                .captures(text.get(given.1.unit_end..to.max(given.1.unit_end))?)
                .is_some_and(|c| {
                    c.get(1).is_none_or(|m| {
                        !re!(r"^(?:stir|mix|shak|shook|blend|whisk|then|again)")
                            .is_match(m.as_str())
                    })
                })
        {
            return None;
        }
        // "Water softener" and "sugar water" are not water.
        if watered {
            let told = text
                .get(given.1.unit_end..to.max(given.1.unit_end))
                .unwrap_or("");
            let plain = re!(
                r"(?:^|\b(?:of|with|by|just|only|plain|pure|fresh|clean|clear|spring|tap|cold|warm|hot|distilled|ordinary|simple|and|then|the|more|same|is|being) )water(?:$|[,;.:)]| (?:is|are|was|were|has|have|goes|go|went|being|instead|only|alone|in|into|to|back|and|then|put|poured|added|introduced|run|let|from|by|as|until|so|which|that|takes?|took|replaces?|replaced|but|at|for|on|before|while|again|stirring|mixing|stirred|mixed|comes?|came)\b)"
            );
            if !plain.is_match(told.trim_start()) {
                return None;
            }
        }
        if !told {
            return None;
        }
        let strength = match strength {
            Some(rate) if rate.sub(hundred)?.n <= 0 => rate,
            None if watered => Q::ZERO,
            _ => return None,
        };
        solute = solute.sub(solute.mul(taken.1.value)?.div(volume)?)?;
        volume = volume.sub(taken.1.value)?;
        solute = solute.add(given.1.value.mul(strength)?.div(hundred)?)?;
        volume = volume.add(given.1.value)?;
    }
    if later.next().is_some() || !volume.positive() {
        return None;
    }
    // The question: a percentage of what is there at the end.
    let asks: Vec<&str> = page
        .sentences
        .iter()
        .zip(&texts)
        .filter(|(s, _)| s.asks)
        .map(|(_, text)| text.as_str())
        .collect();
    let [ask] = asks.as_slice() else {
        return None;
    };
    let ask = re!(r"\bby (?:volume|weight|mass)\b")
        .replace_all(ask, "")
        .into_owned();
    let ask = ask.as_str();
    // What was taken out or put in is not what the vessel holds.
    let moved = re!(r"\b(?:pour|take|taken|drain|draw|drawn|let|ladle|scoop|run|tip|bail|dip|left)[a-z]* (?:out|off|away)\b|\b(?:removed|drained|discarded|withdrawn|extracted|added|introduced|replaced|replacement|poured|siphoned|lost)\b").is_match(ask);
    if moved {
        return None;
    }
    let ordinal = match pairs {
        2 => "second",
        3 => "third",
        _ => "",
    };
    let wanted =
        re!(r"\bpercent(?:age)?\b|%|\bconcentration\b|\bstrength\b|\bstrong\b").is_match(ask);
    let other = page::words(ask).any(|w| {
        unit(w) == measure
            || matches!(
                w,
                "water" | "volume" | "amount" | "quantity" | "litres" | "liters" | "remove" | "add"
            )
    });
    // "What percentage of the juice is new" asks about the juice alone.
    let of_solute = solute_name.is_some_and(|name| {
        ask.match_indices(name).any(|(at, _)| {
            ask.get(..at).is_some_and(|t| {
                re!(r"(?:percent|percentage|%|share) of (?:the |its |this |that |all the )?$")
                    .is_match(t)
            }) && ask.get(at..).is_some_and(|t| {
                re!(r"\b(?:is|are|was|were|has|had|comes?|came|remains?)\b").is_match(t)
            })
        })
    });
    if of_solute {
        return None;
    }
    // Nor does the question name anything the story has not named.
    let told: Vec<&str> = page
        .sentences
        .iter()
        .filter(|s| !s.asks)
        .flat_map(|s| page::words(&s.text))
        .collect();
    let strange = page::words(ask).any(|w| {
        w == "new" || !ASKING.contains(&w) && !told.iter().any(|t| *t == w || same_noun(t, w))
    });
    if strange {
        return None;
    }
    // "After the second swap": a name for the last step told.
    let mut ask = ask.to_string();
    let named: Vec<_> = re!(r"\b(second|third|last|final|both|all) (", step!(), r")\b")
        .captures_iter(&ask)
        .filter(|c| {
            c.get(1)
                .is_some_and(|m| m.as_str() == ordinal || !matches!(m.as_str(), "second" | "third"))
        })
        .filter_map(|c| c.get(2).map(|m| m.range()))
        .collect();
    for range in named {
        strike(&mut ask, range);
    }
    if !wanted
        || other
        || !clean(
            &ask,
            &[
                "percent",
                "percentage",
                "after",
                "end",
                "final",
                "both",
                "all",
                "last",
                "then",
                ordinal,
            ],
        )
    {
        return None;
    }
    for slate in &mut slates {
        page::strike_all(
            slate,
            re!(r"\beverything else\b|\b(?:swapp|exchang|trad)ed (?:for|with)\b"),
        );
        page::strike_all(
            slate,
            re!(
                r"\b(?:after|between|following) (?:each|every|both|all) ",
                step!(),
                r"\b"
            ),
        );
        page::strike_all(
            slate,
            re!(
                r"\b(?:made|makes?|making) (?:up|good) (?:for )?(?:the |his |her |its )?(?:loss|volume|difference|shortfall|level)\b"
            ),
        );
    }
    for (sentence, slate) in page.sentences.iter().zip(&slates) {
        if !sentence.asks && !clean(slate, &[TELLING, page::ORDER].concat()) {
            return None;
        }
    }
    let share = solute.div(volume)?.mul(hundred)?;
    match page.form {
        Form::Whole => render(share, &Form::Whole),
        _ => share
            .mul(hundred)?
            .whole()
            .and_then(|_| render(share, &Form::Number)),
    }
}
