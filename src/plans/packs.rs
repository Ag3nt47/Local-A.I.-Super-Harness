//! Packing and choosing read from any layout: fewest containers for a list
//! of sizes, fewest coins for an amount, the most valuable load in a limit.
use super::algos::{change, fill, pack, Good};
use super::asked::{wants, Asks, LEAD, LEAST};
use super::page::{measured, no_name, one_unit, sound, words, Form, Page, Rules};
use super::same_noun;
use crate::harness::pattern::Regex;
use std::ops::Range;

const MAX_GOODS: usize = 24;

/// A run of plain numbers with what is known of its unit.
pub(super) struct Listed {
    pub(super) values: Vec<u64>,
    pub(super) unit: Option<String>,
    pub(super) span: Range<usize>,
}

/// Words that follow a number without being its unit.
#[rustfmt::skip]
const NOT_UNITS: &[&str] = &[
    "and", "or", "are", "is", "were", "was", "to", "of", "in", "for", "respectively", "with",
    "each", "per", "a", "the", "as", "by", "on", "at", "that", "which", "will", "must", "from",
    "can", "may", "have", "has", "if", "so", "but", "only", "exactly", "long", "wide", "high",
    "thick", "more", "less", "items", "coins", "coin", "without", "using", "than", "then", "when",
    "while", "any", "all", "no", "not", "one", "they", "it", "she", "he", "we", "you", "i",
];

/// The unit named before a list in its sentence, as in "(GB):", "in cm:",
/// "(value in soldi):" or "their weights, in tonnes, are".
fn unit_before(lead: &str, raw: &str) -> Option<String> {
    // "in Pellia:" names a place.
    let close = re!(r"(?:\(|\bin )(?:[a-z]+ in )?([a-z]+)\)?[\s:,]*$")
        .captures(lead)
        .filter(|found| {
            found
                .get(1)
                .is_some_and(|unit| raw.get(unit.range()) == Some(unit.as_str()))
        });
    let clause = lead
        .rfind(['.', '?', '\n', ';'])
        .map_or(lead, |at| lead.get(at..).unwrap_or(""));
    let far = || {
        re!(r"(?:\(|\bin )(tonnes?|kg|kilograms?|grams?|pounds?|gb|mb|gigabytes|megabytes|minutes|hours|seconds|litres|liters|cm|mm|metres|meters|centimetres)\b")
            .captures_iter(clause)
            .last()
    };
    let found = close.or_else(far)?;
    let unit = found.get(1)?.as_str();
    (!NOT_UNITS.contains(&unit)).then(|| unit.to_string())
}

/// One run of numbers that `lists` has gathered, with the unit words
/// found between them.
fn listed(low: &str, raw: &str, run: &[Range<usize>], units: &[Option<String>]) -> Option<Listed> {
    let (first, last) = (run.first()?, run.last()?);
    let rest = low.get(last.end..)?;
    let after = re!(r"^[ -]?([a-z]+)\b")
        .captures(rest)
        .and_then(|found| found.get(1))
        .filter(|unit| !NOT_UNITS.contains(&unit.as_str()));
    let each: Vec<&String> = units.iter().flatten().collect();
    let (unit, end) = match (each.first(), after) {
        (Some(_), Some(after)) if each.len() == units.len() => {
            (Some(after.as_str().to_string()), last.end + after.end())
        }
        (None, Some(after)) => (Some(after.as_str().to_string()), last.end + after.end()),
        (None, None) => (unit_before(low.get(..first.start)?, raw), last.end),
        _ => return None,
    };
    if !each
        .iter()
        .all(|other| unit.as_ref().is_some_and(|unit| same_noun(unit, other)))
    {
        return None;
    }
    let values: Option<Vec<u64>> = run
        .iter()
        .map(|span| low.get(span.clone())?.parse().ok())
        .collect();
    Some(Listed {
        values: values?,
        unit,
        span: first.start..end,
    })
}

// Every run of `least` or more plain numbers joined by commas, "and", line
// breaks or table bars, with the unit written after each number, after the
// last one, or just before the run.
pub(super) fn lists(page: &Page, least: usize) -> Vec<Listed> {
    let low = page.low();
    let joint =
        re!(r"^(?:[ -]?([a-z]+))?(?:\s*,\s*(?:and |or )?|\s+and\s+|\s+or\s+|\s*\n\s*|\s*\|\s*)$");
    let mut out = Vec::new();
    let mut run: Vec<Range<usize>> = Vec::new();
    let mut units: Vec<Option<String>> = Vec::new();
    for found in re!(r"\b\d{1,6}\b").find_iter(low) {
        let span = found.range();
        if let Some(last) = run.last() {
            let gap = low.get(last.end..span.start).unwrap_or("#");
            match joint.captures(gap) {
                Some(found) => units.push(found.get(1).map(|m| m.as_str().to_string())),
                None => {
                    if run.len() >= least {
                        out.extend(listed(low, page.raw(), &run, &units));
                    }
                    run.clear();
                    units.clear();
                }
            }
        }
        run.push(span);
    }
    if run.len() >= least {
        out.extend(listed(low, page.raw(), &run, &units));
    }
    out
}

/// A number outside the list with the words before it and the word after.
struct Single {
    value: u64,
    span: Range<usize>,
    before: String,
    unit: String,
}

fn singles(page: &Page) -> Vec<Single> {
    let low = page.low();
    re!(r"\b(\d{1,7})\b(?:[ -]?([a-z]+))?")
        .captures_iter(low)
        .filter_map(|found| {
            let (all, number) = (found.get(0)?, found.get(1)?);
            let lead: Vec<&str> = low
                .get(..all.start())?
                .split_whitespace()
                .rev()
                .take(9)
                .collect();
            let before = lead.into_iter().rev().collect::<Vec<_>>().join(" ");
            Some(Single {
                value: number.as_str().parse().ok()?,
                span: number.range(),
                before,
                unit: found.get(2).map_or("", |m| m.as_str()).to_string(),
            })
        })
        .collect()
}

/// Whether the words before a limit make it a plain upper limit: not a
/// lower limit, a strict limit or a rough figure.
fn firm(before: &str) -> bool {
    let upper = re!([concat!(
        r"(?:\bat or (?:below|under)|\b(?:not|no|never|cannot|n't)\b[a-z ]{0,50} (?:more|greater",
        r"|heavier|longer|larger|bigger) than|(?:not|no|never|n't)(?: be| to be| weigh| total| carry|",
        r" hold| take)? (?:(?:more|greater|heavier|longer|larger|bigger) than|over|above)|(?:not|n't",
        r"|never|without) (?:to )?(?:exceed|exceeding|go over|go above|surpass|top)|at (?:the )?most",
        r"|up to|maximum(?: load| weight| capacity)?(?: of| is)?|limit(?:ed)? (?:of|to|is))$",
    ),]);
    let loose = re!([concat!(
        r"\b(?:at (?:the )?least|minimum|no less|not less|more than|over|above|about|around|roughly",
        r"|nearly|almost|approximately|under|below|less than|fewer than|exceed|exceeds|exceeding",
        r"|beyond|just)\b[a-z ]{0,12}$",
    ),]);
    upper.is_match(before) || !loose.is_match(before)
}

/// What is said about keeping items whole: `Some(true)` when it is said
/// that they stay whole, `None` when dividing them is spoken of without a
/// "not" right by it.
fn whole(page: &Page) -> Option<bool> {
    let parts = re!([concat!(
        r"\b(?:split|splitting|divid\w*|cut|cutting|sawn|sawing|part of (?:an?|any|one|it)|overhang\w*",
        r"|halved|sliced|broken|break\w*|torn|tear\w*|dismantl\w*|taken apart|shared (?:between|across",
        r"|among|over|by)|sharing (?:between|across)|spread|span|spans|spanning|continu\w*|partial\w*",
        r"|partly|in part|parts|(?:in|into) (?:[a-z]+ )?pieces|portion\w*|fraction\w*)\b",
    ),]);
    let entire = re!([concat!(
        r"\b(?:whole|entire|entirely|intact|complete|completely|indivisible|undivided|unbroken|in full",
        r"|all-or-nothing|all or nothing|one piece|single|(?:on|in|onto|into|from|to|of|occupies|per)",
        r" one|(?:the )?same [a-z]+|one [a-z]+ only|or not at all|(?:taken|used|packed|chosen|selected",
        r"|loaded) (?:at most |only )?once|(?:either|or) (?:is |it is |be )?(?:left|leaves|refused",
        r"|stays?|not)|or stays?|or (?:it is )?refused)\b",
    ),]);
    let no = |word: &str| {
        [
            "not", "no", "never", "cannot", "nothing", "without", "neither", "nor", "none",
        ]
        .contains(&word)
            || word.ends_with("n't")
    };
    let mut stated = false;
    for (span, _) in page.sentences() {
        // The list itself is left out: an item may be called "saw".
        let text = page.low().get(span).unwrap_or("");
        // "cut from a bar" is how the items are made, not a division.
        let made = re!(r"\bcuts?\b.*\b(?:from|lengths)\b").is_match(text);
        for found in parts.find_iter(text) {
            let before = text.get(..found.start()).unwrap_or("");
            let clause = [";", ":", ", and ", ", but ", " but ", ", so ", ", while "]
                .iter()
                .filter_map(|mark| before.rfind(mark).map(|at| at + mark.len()))
                .max()
                .map_or(before, |at| before.get(at..).unwrap_or(""));
            let lead = words(clause, 0);
            let denied = lead
                .iter()
                .skip(lead.len().saturating_sub(8))
                .any(|(_, word)| no(word))
                || words(text.get(found.end()..).unwrap_or(""), 0)
                    .iter()
                    .take(3)
                    .any(|(_, word)| {
                        no(word) || ["forbidden", "prohibited", "banned", "frowned"].contains(word)
                    });
            if !denied && !(made && found.as_str().starts_with("cut")) {
                return None;
            }
            stated |= denied;
        }
        stated |= entire.is_match(text);
    }
    Some(stated)
}

/// Counts that are explained: the number of items, and "in two" where a
/// rule says nothing is cut in two.
fn settle_counts(page: &mut Page, known: &[usize]) {
    for (at, value, after) in page.counts() {
        let lead = page.seen().get(..at).unwrap_or("");
        // "cannot be split in two", "cut one across two discs".
        let halves = value == 2
            && re!([
                concat!(
                    r"\b(?:split|divid|cut|broken|break|sawn|spread|separated|shared|taken)[a-z]*(?: [a-z]+){0,2} ",
                    r"(?:in|into|across|between|over) $",
                ),
            ])
            .is_match(lead);
        let twice = value == 2 && after.first().is_some_and(|next| next == "times");
        if (known.contains(&value) && !measured(&after)) || halves || twice {
            page.cross_word(at);
        }
    }
}

/// The measures outside the list in the list's unit: they must all state
/// one firm limit. They are crossed out.
fn limit(page: &mut Page, unit: Option<&str>) -> Option<u64> {
    let others: Vec<Single> = singles(page)
        .into_iter()
        .filter(|single| unit.is_none_or(|unit| same_noun(&single.unit, unit)))
        .collect();
    let value = others.first()?.value;
    if others
        .iter()
        .any(|other| other.value != value || !firm(&other.before))
    {
        return None;
    }
    for other in &others {
        page.cross(other.span.clone());
    }
    Some(value)
}

/// Whether a noun is what the items go into: the text speaks of it more than
/// once, and it is neither a measure nor the items themselves.
fn container(page: &Page, items: usize, noun: &str) -> bool {
    let seen = page.seen();
    let kept = re!(
        r"\b(?:an?|no|each|every|the|any|one) (?:[a-z]+ )?([a-z]+) (?:cannot|can't|must|has to|is never|may not|will not|won't|should|goes|fits|rides|can (?:not|never|only))\b[^.;]*\b(?:split|divid\w*|cut|whole|one|shared|broken|opened|entirely)\b"
    );
    let mut own: Vec<&str> = kept
        .captures_iter(seen)
        .filter_map(|found| found.get(1).map(|noun| noun.as_str()))
        .collect();
    let all = words(seen, 0);
    for (index, (_, word)) in all.iter().enumerate() {
        if super::count(word) == Some(items) {
            own.extend(
                all.iter()
                    .skip(index + 1)
                    .take(3)
                    .map(|(_, word)| *word)
                    .take_while(|word| !["of", "are", "is", "with"].contains(word))
                    .find(|word| word.ends_with('s')),
            );
        }
    }
    let used = all.iter().filter(|(_, word)| same_noun(word, noun)).count();
    used > 1
        && noun.len() > 2
        && !measured(&[noun.to_string()])
        && !own.iter().any(|own| same_noun(own, noun))
}

/// The ways of asking how many containers it takes.
fn containers<'a>(counts: &'a dyn Fn(&str) -> bool) -> Asks<'a> {
    Asks {
        heads: re!(&format!(
            concat!(
                "{lead} {least}(?: possible)? (?:number|count) of (?P<kind>[a-z]+ )??(?P<noun>[a-z]+)",
                "(?: (?:that|which|needed|required|necessary|the|to|for|i|we|he|she|they|you|with|into|in|on|onto|it|so|if|can|must|will|would|one)\\b|$)",
                "|{lead} {least} (?P<few>[a-z]+)(?: (?:that|which|needed|required|necessary|to|for|i|we|he|she|they|you|it)\\b|$)",
                "|^how (?:many|few) (?P<sort>[a-z]+ )??(?P<many>[a-z]+) (?:is|are|will|would|do|does|must|can|could|at|has|have|need|should|to)\\b",
            ),
            lead = LEAD,
            least = LEAST,
        )),
        tail: re!(concat!(
            r"^(?:needed|required|necessary|all|every|everything|each|hold|holds|store|carry|take|takes|do",
            r"|does|enough|suffice|least|minimum|bought|buy|used|use|bring|hire|load|loaded|pack",
            r"|packed|put|fit|cut|make|order|copy|copied|record|move|moved|transport|ship|them|time|same",
            r"|very|if|when|into|onto|by|together|complete|completely|~|smallest|fewest|filled|up)$",
        )),
        best: re!(r"^(?:number|count)$"),
        counts,
        done: false,
        says: re!(r"^(?:#|total)$"),
    }
}

pub(super) fn bins(mut page: Page, form: Form) -> Option<String> {
    let found = lists(&page, 3);
    let [list] = found.as_slice() else {
        return None;
    };
    let (mut sizes, unit) = (list.values.clone(), list.unit.clone());
    page.cross(list.span.clone());
    // A table whose rows are numbered: "1 | 45", "2 | 38".
    let numbered = sizes.len() >= 6
        && sizes.len() % 2 == 0
        && sizes
            .iter()
            .step_by(2)
            .zip(1u64..)
            .all(|(value, row)| *value == row);
    if numbered {
        sizes = sizes.into_iter().skip(1).step_by(2).collect();
    }
    // The one other measure is what a container takes. It must not be the
    // items' own total or what something weighs by itself.
    let room = limit(&mut page, unit.as_deref())?;
    let sum = sizes
        .iter()
        .try_fold(0u64, |sum, size| sum.checked_add(*size))?;
    let other = re!([concat!(
        r"\b(?:in all|altogether|(?:itself|themselves|alone|empty) weighs?|(?:weighs?|weighing)",
        r" [^.;,]{0,20}\b(?:empty|unloaded|itself)|already|add(?:s|ing)? up|costs?|between (?:each",
        r"|them)|gaps?|(?:cm|mm|spaced|kept|stay|be) apart)\b",
    ),]);
    if room == sum || other.is_match(page.seen()) {
        return None;
    }
    settle_counts(&mut page, &[sizes.len()]);
    page.own(re!(
        r"\b(none of (?:them|these|the [a-z]+)) (?:can|may|could)\b|\b(?:[a-z]+s|that) (last) #|\b(?:to|on|into|across|onto|over|and|than) (?:the )?(next|another|others?)\b|\bat the (edges?|top)\b"
    ));
    page.drop_labels();
    let asks = re!([
        r"\b(?:fewest|smallest|least|minimum|minimal|lowest|how few|as few)\b",
        concat!(
            r"\bhow many\b.*\b(?:need|needs|needed|require|required|requires|necessary|must|take|takes",
            r"|enough|suffice)\b",
        ),
        r"\bhow many [a-z]+ (?:is|are|would|will|does|do|comes) (?:that|this|it)\b",
    ]);
    let whole = whole(&page)?;
    // "Ten pairs of files" are more things than the sizes listed.
    if re!(r"\b(?:pairs?|dozens?|sets?|couples?|copies) of\b").is_match(page.seen()) {
        return None;
    }
    let counts = |noun: &str| container(&page, sizes.len(), noun);
    if !asks.is_match(page.seen()) || !wants(&page, &containers(&counts)) || !one_unit(&mut page) {
        return None;
    }
    let rules = Rules {
        asks,
        deny: re!([
            r"\b(?:not|never|cannot) (?:be )?[a-z]+ (?:from|in|into|on|onto) (?:a single|one)\b",
            r"\b(?:done with|closed|shut|locked)\b",
            concat!(
                r"\b(?:coins?|stamps?|tokens?|pay|pays|paying|paid|worth|values?|valued|amount|owe\w*|add(?:s",
                r"|ing)? up|sums?|balance|exactly (?:full|filled)|the most|most [a-z]+ (?:that|can|you|which)",
                r"|maximum number|largest number|greatest number|as many|left ?over|leftover|unused|wasted",
                r"|spare|free space|how much|how full|first[- ]fit|next[- ]fit|best[- ]fit|greedy|in the order",
                r"|together|apart|separate(?:ly)?|alone|fragile|incompatible|mix(?:ed)?|priority|urgent|stack",
                r"(?:ed)?|cost|costs|price|cheap\w*|types? of|kinds? of|second|different|reserved|at least ",
                r"(?:one|two|three|four|half|a|an)\b|empty space|heaviest|lightest|biggest|each (?:hold|holds",
                r"|contain|contains|take|takes|carry|carries) (?:at most|no more than|up to|only) \w+ (?:items",
                r"|files|parcels|boxes))\b",
            ),
        ]),
        plain: re!([
            r"\bindivisible\b|\ball-or-nothing\b",
            r"\bone [a-z]+ (?:goes|fits|travels) (?:complete|whole|entire)",
            concat!(
                r"^i want to (?:put|store|copy|pack|fit|save|move) (?:them|it all|everything) (?:on|in|into",
                r"|onto) [a-z]+$",
            ),
            r"\||\b(?:not|never|no)\b.*\b(?:split|divid|shared|cut|broken|separat|spread|dismantl|sawn)",
            r"\border of (?:loading|packing)\b|\b(?:not|never) going to\b|^it rides on one [a-z]+$",
            r"^(?:each )?in one (?:unbroken )?piece$|^that [a-z]+ of the following lengths$",
            r"^some (?:blank|empty) [a-z]+$|^(?:can|will) all the [a-z]+ be [a-z]+$",
            r"^no [a-z]+ overhanging or resting ~$|^that all ~ [a-z]+ are loaded at the same time$",
            r"^still cut all ~ lengths$|^(?:can|will) all the [a-z]+ be [a-z]+$",
            concat!(
                r"\b(?:split|spread|span|cut|divided|shared)\b[a-z ]{0,12} (?:across|over|between|among|in) ",
                r"(?:~|[a-z]+)(?: parts| pieces)?\b",
            ),
            r"\bmore than one [a-z]+$|\bsplit one across\b",
        ]),
        known: re!([
            concat!(
                r"\b(<not>) (?:exceed\w*|weigh (?:over|more)|be (?:over|above|more|exceeded)|more|over|carry",
                r" more|hold more|go over|surpass)\b",
            ),
            concat!(
                r"\b(<not>) (?:to |possible to |allowed to |permitted to |be |going to |ever )*(?:(?:split",
                r"|divided?|be shared|cut up|cut into|broken|separated|spread|span|continued|dismantled|cut in",
                r"|sawn|sawed|taken apart|taken in part|taken partly|be taken in part)|cut|split|divide|break",
                r"|tear|open|saw|cut\w*|spill)\b",
            ),
            concat!(
                r"\b(can|could|may|might|must|should|cannot|can't)(?: (?:each|not|only|never|safely|legally))*",
                r" (?:hold|carry|take|bear|contain|store|lift|weigh|exceed|be more|be over|be loaded|be filled",
                r"|have|support|stand)\b[^.;]{0,45}[#~]",
            ),
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|wants to) (?:not|never) (?:hold|carry|take",
                r"|bear|contain|store|lift|weigh|exceed|be more|be over|be loaded|be filled|have|support",
                r"|stand)\b[^.;]{0,40}[#~]",
            ),
            concat!(
                r"\bno [a-z]+ (can|could|may|might) (?:hold|carry|take|bear|contain|store|lift|weigh|exceed|be",
                r" more|be over|be loaded|be filled|have|support|stand)\b[^.;]{0,40}[#~]",
            ),
            r"\b(can) (?:hold|carry) (?:exactly|up to|at most)",
            concat!(
                r"\b(cannot|can't|may not|must not|can never|can|may)(?: (?:be|we|i|a|an|the|one|ever))* ",
                r"(?:split|divided?|be shared|cut up|cut into|broken|separated|spread|span|continued",
                r"|dismantled|cut in|sawn|sawed|taken apart|taken in part|taken partly|be taken in part)\b",
            ),
            concat!(
                r"\b(?:no|not|neither)[a-z ]{0,20} (can|could|may|might) (?:be )?(?:split|divided?|be shared",
                r"|cut up|cut into|broken|separated|spread|span|continued|dismantled|cut in|sawn|sawed|taken",
                r" apart|taken in part|taken partly|be taken in part)\b",
            ),
            r"\b(don't|doesn't|won't) (?:want|allow|cut|split|fit)\b",
            concat!(
                r"\bnot (allowed|permitted) to (?:split|divided?|be shared|cut up|cut into|broken|separated",
                r"|spread|span|continued|dismantled|cut in|sawn|sawed|taken apart|taken in part|taken partly",
                r"|be taken in part)\b",
            ),
            concat!(
                r"\b(must|has to|have to|needs? to|should|can|may)(?: [a-z]+){0,5}? (?:whole|entire(?:ly)?",
                r"|complete(?:ly)?|in one piece|(?:in|into|on|onto|from|out of|to|by) (?:just )?(?:one|a",
                r" single|the same|any one|exactly one) (?:unbroken |such |single )?[a-z]{3,}|not at all)\b",
            ),
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|wants to) (?:be )?(?:copied|cut|move|moved",
                r"|put|send|sent|store|stored|carried|carry|transport(?:ed)?|ship(?:ped)?|load(?:ed)?|pack",
                r"(?:ed)?|go|fit|saved?|deliver(?:ed)?|burn(?:ed)?)\b[^.;]{0,60}(?:[#~]|onto|into|on to|by",
                r" [a-z]+)",
            ),
            r"[#~][^.;]{0,60}\b(must|need to|have to|need) (?:be |to go|go)",
            r"\b(needs?|requires?) (?:lengths|pipes|pieces|planks|boards|strips|[#~])",
            r"\b(required|needed) (?:pipes?|pieces?|lengths?)\b|\bare (required|needed)\b|\b(at most) [#~]",
            r"\bone [a-z]+ (only)\b|\b(only) (?:in|on) one\b",
            concat!(
                r"\b(must|has to|have to|should)(?: all)? (?:ride|travel|go|stay|be|sit|fit|come) (?:together",
                r" )?(?:in|on) (?:the same|one|a single) [a-z]{3,}",
            ),
            r"\b(?:none|neither) ?~? ?(can|may) be (?:opened|split|divided|cut|broken|shared)\b",
            r"\b(can|may) be taken to pieces\b",
            r"\b(?:always|kept) (?:[a-z]+ )?(?:within|in|on) one [a-z]{3,}\b",
            r"\b(always) (?:[a-z]+ )?(?:within|in|on|to) (?:one|a single) [a-z]{3,}\b",
            r"\b(so that) (?:all|every|each|no|none|nothing)\b",
            concat!(
                r"\b(must)(?: (?:he|she|they|we|i|the [a-z]+|be))* (?:buy|bought|used|use|needed|hire|hired",
                r"|open|opened|bring|have)\b",
            ),
            r"\b(without) (?:any )?(?:joins?|joints?|splitting|cutting|dividing)\b",
            r"\b(beginning) to (?:the )?end\b",
        ]),
        free: &[],
        licence: re!([
            r"split|divid|cut|saw|broken|break|shar|spread|span|continu|part|piece|fraction|whole|exceed",
            r"dismantl|open|tear|torn|overhang|resting|loaded|more than|hold|carry|carries|take|bear|room",
            r"limit|capacity|same (?:time|[a-z]+$|[a-z]+ )|possible|joins|in one|at all",
        ]),
        names: &[],
    };
    if !matches!(form, Form::Digits) || !sound(&page, &rules) {
        return None;
    }
    let fewest = pack(&sizes, room)?;
    if !whole {
        // Nothing says the items stay whole, so the answer must be the
        // same when they may be divided.
        if sum.div_ceil(room) != fewest {
            return None;
        }
    }
    Some(fewest.to_string())
}

/// "largest first", "from big to small", "in descending order": whether
/// the largest value comes first. The phrase is crossed out.
fn largest_first(page: &mut Page, span: Range<usize>) -> Option<bool> {
    let down = re!([
        concat!(
            r"\b(?:the )?(?:largest|highest|biggest|greatest|heaviest|dearest|most valuable|big|high)",
            r"(?:[- ]value[sd]?| coins?| ones?| tokens?| stamps?)?(?: coming| listed| going)? first\b",
        ),
        concat!(
            r"\b(?:from |going from )?(?:the )?(?:largest|highest|biggest|greatest|most valuable|big|high)",
            r"(?:est)?(?: value| coin)? (?:down )?to (?:the )?(?:smallest|lowest|least(?: valuable)?|small",
            r"|low)(?:est)?\b",
        ),
        r"\b(?:in )?(?:descending|decreasing|falling)(?: order)?(?: of value)?\b",
        r"\b(?:the )?(?:smallest|lowest|least) (?:value |coin |one )?last\b",
    ]);
    let up = re!([
        concat!(
            r"\b(?:the )?(?:smallest|lowest|least(?: valuable)?|lightest|cheapest|small|low)",
            r"(?:[- ]value[sd]?| coins?| ones?| tokens?| stamps?)?(?: coming| listed| going)? first\b",
        ),
        concat!(
            r"\b(?:from |going from )?(?:the )?(?:smallest|lowest|least(?: valuable)?|small|low)(?:est)?",
            r"(?: value| coin)? (?:up )?to (?:the )?(?:largest|highest|biggest|greatest|most valuable|big",
            r"|high)(?:est)?\b",
        ),
        r"\b(?:in )?(?:ascending|increasing|rising)(?: order)?(?: of value)?\b",
        r"\b(?:the )?(?:largest|highest|biggest|greatest) (?:value |coin |one )?last\b",
    ]);
    let text = page.seen_in(span.clone()).to_string();
    let found = |pattern: &Regex| -> Vec<Range<usize>> {
        pattern
            .find_iter(&text)
            .map(|m| span.start + m.start()..span.start + m.end())
            .collect()
    };
    let (downs, ups) = (found(down), found(up));
    // "Largest least first" says both.
    let torn = |at: &Range<usize>| {
        let before = page.seen_in(span.start..at.start);
        words(before, 0).last().is_some_and(|(_, word)| {
            ["most", "least"].contains(word) || (word.len() > 4 && word.ends_with("est"))
        })
    };
    if downs.iter().chain(&ups).any(torn) {
        return None;
    }
    let order = match (downs.len(), ups.len()) {
        (1, 0) => true,
        (0, 1) => false,
        _ => return None,
    };
    for span in downs.into_iter().chain(ups) {
        page.cross(span);
    }
    Some(order)
}

fn coin(noun: &str) -> bool {
    re!(r"^(?:coins?|tokens?|stamps?|pieces|notes)$").is_match(noun)
}

/// The ways of asking for the coins that pay, or how many they are.
fn payment<'a>() -> Asks<'a> {
    Asks {
        heads: re!(&format!(
            concat!(
                "{lead} {least}(?: possible)? (?:number|count) of (?P<kind>[a-z]+ )??(?P<noun>coins|tokens|stamps|pieces|notes)\\b",
                "|{lead} {least} (?:coins|tokens|stamps|pieces|notes)\\b",
                "|^how (?:many|few) (?P<sort>[a-z]+ )??(?:coins|tokens|stamps|pieces|notes)\\b",
                "|^(?:which|what) (?P<type>[a-z]+ )??(?:coins|tokens|stamps|pieces|notes)\\b",
                "|^(?:list|give|name|state|report|find|determine|tell)(?: me| us)? the (?:coins|tokens|stamps)\\b",
            ),
            lead = LEAD,
            least = LEAST,
        )),
        tail: re!(concat!(
            r"^(?:used|use|uses|using|hand|hands|handed|over|pay|pays|paid|paying|make|makes|making|up|give",
            r"|gives|total|buy|insert|inserted|put|needed|least|minimum|most|one|which|when|if|no|not",
            r"|change|exact|cover|covers|settle|settles|spend|necessary|fewest|smallest|take|takes|customer",
            r"|amount|price|priced|sum|coins?|tokens?|stamps?|do|enough|~)$",
        )),
        best: re!(r"^(?:number|count)$"),
        counts: &coin,
        done: false,
        says: re!(r"^(?:#|~)$"),
    }
}

pub(super) fn coins(mut page: Page, form: Form) -> Option<String> {
    // "the 1, the 9 and the 20 mark piece" is a list too.
    if let Some(found) = page.peek_from(
        re!(r"\bthe \d{1,5}(?:, the \d{1,5})*,? and the \d{1,5}\b"),
        0,
    ) {
        let span = found.span(0)?;
        page.unfold(span, "the");
    }
    let found = lists(&page, 2);
    let [list] = found.as_slice() else {
        return None;
    };
    let (mut values, unit) = (list.values.clone(), list.unit.clone());
    page.cross(list.span.clone());
    let amount = usize::try_from(limit(&mut page, unit.as_deref())?).ok()?;
    settle_counts(&mut page, &[values.len()]);
    page.own(re!(
        r"\bto the (last)\b|\b(another) (?:player|person|trader|customer)\b|\bno (others?)\b|\b(an? (?:fee|charge)) of (?:exactly )?#|\b(one of (?:his|her|the|their)) (?:neighbours?|friends?|customers?)\b"
    ));
    page.drop_labels();
    let seen = page.seen().to_string();
    // Without "exactly" or "no change" overpaying might be meant.
    let exact = re!([
        r"\bexact(?:ly)?\b|\bprecisely\b|\bno change\b|\bwithout (?:[a-z]+ )?change\b",
        r"\bchange is n(?:ot|ever)\b|\bnever gives? change\b",
        r"\b(?:not|nothing|no money)(?: [a-z]+){0,2} back\b|\bto the last\b",
    ]);
    let fewest = re!(r"\b(?:fewest|as few|smallest|least|minimum|minimal|lowest|how few)\b");
    // Coins are what pays; plenty of each is what the puzzle assumes.
    page.eat(re!([
        concat!(
            r"\b(?:any|each|every|a|the same|one) (?:coins?|values?|token|stamp|denomination|kind|type",
            r"|piece)? ?(?:may|can|could) (?:be used|appear|occur|be repeated) (?:more than once",
            r"|repeatedly|again|any number of times|as often as (?:needed|required|necessary|you like",
            r"|[a-z]+ likes?|wanted))",
        ),
        concat!(
            r"\bmore than one coin of (?:each|the same|any|a) (?:value|kind|type)\b[a-z ]{0,20}\b(?:may",
            r"|can) be used\b",
        ),
    ]));
    // Change that is given makes paying too much possible.
    let given = re!(r"\bchange\b").find_iter(&seen).any(|found| {
        let from = seen.get(..found.start()).unwrap_or("");
        let near = words(from, 0);
        let said_no = |word: &str| {
            ["no", "not", "never", "without", "exact", "nor", "neither"].contains(&word)
                || word.ends_with("n't")
        };
        let before = near
            .iter()
            .skip(near.len().saturating_sub(4))
            .any(|(_, word)| said_no(word));
        let after = words(seen.get(found.end()..).unwrap_or(""), 0)
            .iter()
            .take(4)
            .any(|(_, word)| said_no(word));
        !before && !after
    });
    // "The fewest kinds of coins" is another aim than the fewest coins.
    let kinds = re!([concat!(
        r"\b(?:fewest|least|smallest|minimum|minimal|lowest|as few|how few)(?: possible)?(?: number| count)?",
        r"(?: of)?(?: possible)?(?: different| distinct| separate)? (?:kinds?|types?|sorts?|values?",
        r"|denominations?|sizes?|varieties)\b",
    ),]);
    // A list of coins is not a number, and "each way" pays twice.
    let which = re!(r"\bwhich (?:[a-z]+ )?(?:coins|tokens|stamps)\b|\blist (?:the|which|all)\b");
    let twice =
        re!(r"\b(?:each way|both ways|per (?:person|car|head|trip)|twice|there and back)\b");
    if matches!(form, Form::Digits) && which.is_match(&seen) || twice.is_match(&seen) {
        return None;
    }
    if kinds.is_match(&seen) || !wants(&page, &payment()) {
        return None;
    }
    if given || !exact.is_match(&seen) || !fewest.is_match(&seen) || !one_unit(&mut page) {
        return None;
    }
    values.sort_unstable();
    let (count, chosen) = change(&values, amount)?;
    let answer = match form {
        Form::Digits => count.to_string(),
        Form::Array(span) => {
            // The order is stated in the instruction or right after it.
            let next = page
                .sentences()
                .into_iter()
                .map(|(next, _)| next)
                .find(|next| next.start > span.end)
                .unwrap_or(span.clone());
            let order = largest_first(&mut page, span.start..next.end.max(span.end))?;
            let each = re!([
                r"\b(?:for|per) (?:each|every|a) coin\b|\bper coin\b",
                r"\bone (?:entry|number|element|item|value) (?:per|for (?:each|every)) coin\b",
                r"\b(?:each|every) coin (?:[a-z]+ ){0,3}(?:appears|listed|separate|separately|its own)\b",
                r"\brepeat\w*\b|\bas many times\b|\bonce for (?:each|every)\b|\bseparate(?:ly)?\b",
                r"\bas often as\b|\bevery (?:coin|piece|token|stamp) used\b",
                r"\beach (?:coin|piece|token|stamp)(?: [a-z]+)? (?:used|handed|paid)\b",
                r"\bone (?:number|entry|element) (?:for|per)\b|\btwo times\b|\bone for each\b",
                r"\bwith (?:repeats|repetition|duplicates)\b",
            ])
            .is_match(&seen)
                || re!(r"\[(?:\d+, ?)*?(\d+)(?:, ?\d+)*\]").find_iter(&seen).any(|example| {
                    let shown: Vec<&str> = words(example.as_str(), 0).into_iter().map(|(_, word)| word).collect();
                    shown.windows(2).any(|pair| pair.first() == pair.last())
                });
            let mut chosen = chosen?;
            chosen.sort_unstable();
            // Unless every coin is said to get an entry, a value used twice
            // could be meant to appear once.
            if !each && chosen.windows(2).any(|pair| pair.first() == pair.last()) {
                return None;
            }
            if order {
                chosen.reverse();
            }
            serde_json::to_string(&chosen).ok()?
        }
        Form::Keys(_) => return None,
    };
    let rules = Rules {
        asks: re!(r"\b(?:coins?|tokens?|pay|paid|handed?|fewest|smallest|least|minimum|how few)\b"),
        deny: re!([
            r"\b(?:with|gets?|receives?|some|for) change\b|\b(?:done with|closed|shut|locked)\b",
            concat!(
                r"\b(?:most coins|as many coins as|maximum number|largest number|greatest number|ways",
                r"|combinations are|used (?:only |at most |just )?once|only once|at most once|limited|once",
                r" each|have (?:only|just)|has (?:only|just)|pocket|purse|wallet|greedy|overpay\w*|at least|or",
                r" more|more than|tip|how many (?:of each|different|kinds|types|values|denominations)|how many",
                r" (?:[a-z]+ )?(?:coins|pieces) of|total value|sum of the|left ?over|remaining|distinct",
                r"|different|unique|except|given away|two (?:people|customers)|both|small(?:er)? coins?|order ",
                r"(?:listed|given)|big(?:ger)? coins?|weigh\w*|no repeats|without (?:repeat\w*|duplicat\w*)|",
                r"(?:one|single|1|once)\b[^.;]{0,30}\b(?:of each|per (?:value|denomination|kind|type)|each ",
                r"(?:value|denomination|kind|type))|runs? out|short(?:age)? of|scarce)\b",
            ),
        ]),
        plain: re!([
            r"\bunlimited\b|\bany number of each\b|^pay(?: the amount exactly)?\b",
            r"\bgives (?:nothing|no change)\b|\bplenty of each\b|\bas many of each\b|\bno change\b",
            r"\bchange is (?:not|never) (?:given|possible|returned)\b",
            r"\b(?:plenty|enough|any number|an endless supply|a large supply) of (?:every|each|all)\b",
            r"\brepeat (?:a|each|the) (?:value|coin)\b|^(?:the [a-z ]+ )?never gives change$",
            r"^so a value appears as many times as it is used$|^never a decrease$",
            r"^that pays for the item exactly$|^all in [a-z]+$|^i hate carrying coins$|^values? in [a-z]+$",
            concat!(
                r"^(?:with )?(?:repeating|listing|writing|repeat|list|write) (?:a|each|every|the) (?:value",
                r"|coin|number) (?:separately|repeatedly|once|as many times|for|if)\b(?: (?:for|each|every",
                r"|coin|coins|of|that|it|value|used|i|use|the|a|is|as|repeatedly|separately|~|when|repeats",
                r"|times))*$",
            ),
            concat!(
                r"^(?:one|an?) (?:entry|element|number|item|value)?(?: appearing once)? ?(?:per|for each|for",
                r" every) coin#?$",
            ),
            r"^one per coin$|^each coin listed separately$",
            r"^with a value repeated for each coin(?: of it)?(?: (?:i|they|he|she|we) uses?)?$",
            r"^(?:so )?(?:he|she|they|i) wants? to pay the exact sum$",
            r"^a value appears as many times as it is used$|^# its coins$|^there is #$",
            r"\bchange is (?:ever )?returned\b|\bpay the amount exactly\b",
            concat!(
                r"^(?:he |she |who )?(?:asks for|wishes to|wants to) (?:hand over |pay with |part with )?as",
                r" few\b",
            ),
        ]),
        known: re!([
            r"\bchange (<not>) (?:given|returned|possible|available|expected|offered|back)",
            concat!(
                r"\b(<not>) (?:be |to )?(?:receive|give|given|return|get|expect|want|take|need)(?: any| me|",
                r" him| her)? (?:change|money|anything)\b",
            ),
            r"[#~][^.;]{0,40}\b(must|has to|have to|needs to|is to) be paid\b",
            r"\bchange (?:is |being )?(allowed|permitted)|\b(needs?|must have) (?:exactly )?[#~]",
            concat!(
                r"\b(only) (?:has |mints |uses |issues |strikes |knows )?(?:these )?coins (?:[#~]|of [#~]|of",
                r" value|of the|worth|are|in|it|with values)",
            ),
            r"\bthe (only) coins\b",
            r"\b(only) (?:in|of|worth|for) (?:denominations?|the values?|values?|[#~])",
            r"\b(only) [a-z]+ (?:coins )?(?:of|worth|with the values?) ?(?:[#~]|the)|\bare (only) coins\b",
            r"\b(just) [#~] (?:values|kinds|coins|types)",
            concat!(
                r"\b(must|has to|have to|had to|needs? to|should|wants to) (?:pay|be paid|hand over|feed in",
                r"|make(?: up)?|be fed|give|part with|settle|be settled|be made(?: up)?)\b[^.;]{0,30}(?:[#~]",
                r"|exactly)",
            ),
            r"\b(required) to (?:pay|make(?: up)?)\b|\b(insists?) on the exact\b",
            concat!(
                r"\b(can|could|may)(?: (?:be|we|you|i))* (?:used?|have|taken?|spent|spend) (?:every coin |each",
                r" coin |each |any coin )?(?:many times|as many|any number|as often|repeatedly|more than once",
                r"|again)",
            ),
            r"\bany number(?: of each| of them)? (can|may) be used\b",
            r"\b(?:no|without) change (can|may|could)\b",
            r"\bas (?:few|many)(?: [a-z]+){0,4} (can|could|may)\b|\bno [a-z]+ (can|may) be given\b",
            r"\b(needs?|requires?)(?: [a-z]+){0,3} (?:of )?exactly [#~~]|\b(if|when) the (only) coins\b",
            r"\b(must|should) (?:i|she|he|we|they|you) [a-z]+",
            r"\b(without) (?:expecting |receiving |getting |any |asking for )?change\b|\b(if) i use\b",
        ]),
        free: &[],
        licence: re!([
            r"change|the only|circulation|back|other|else|text|words|output|possible|times|like|excess",
            r"keeps|same value|repeat|per coin|(?:for|per) (?:each|every|a) coin",
        ]),
        names: &[],
    };
    sound(&page, &rules).then_some(answer)
}

// The goods, wherever they stand: a name, a weight in the unit of the
// limit, then a value, as "stove, 4 kg, worth 19 credits", "flares (6 kg,
// score 28)" or "tent - weight 7 kg - value 31"; or rows of a table whose
// heading names the columns.
fn stock(page: &mut Page, unit: &str) -> Option<Vec<Good>> {
    let low = page.low().to_string();
    let with_unit = re!(
        r"[\s,:(|/-]+(?:(?:weighs?|weighing|weight|of|at|is|mass) )*(\d{1,5}) ?([a-z]+)\b(?:[ ,;:=()/|-]|\b(?:and|with|has|an?|its|is|of|at|for|worth|valued?|values?|scores?|scoring|profits?|fees?|rating|rated|ratings|usefulness|insured|points?|prices?|priced|priority|importance|takings|benefit|sells?|brings?|earns?|pays?|credits?)\b){0,12}?(\d{1,6})\b\)?"
    );
    let bare = re!(r"\s*([|,/])\s*(\d{1,5})\s*[|,/]\s*(\d{1,6})\b");
    let mut rows: Vec<(Range<usize>, usize, u64)> = Vec::new();
    let mut from = 0;
    while let Some(found) = with_unit.captures_at(&low, from) {
        let (all, weight, worth) = (found.get(0)?, found.get(1)?, found.get(3)?);
        // A "worth" with the unit of weight is the weight of the next one.
        let next = low.get(worth.end()..)?.trim_start();
        let heavy = next.strip_prefix(unit).is_some_and(|rest| {
            !rest
                .trim_start_matches('s')
                .starts_with(|c: char| c.is_ascii_alphabetic())
        });
        if heavy || found.get(2)?.as_str().trim_end_matches('s') != unit {
            from = weight.end();
            continue;
        }
        from = all.end();
        rows.push((
            all.range(),
            weight.as_str().parse().ok()?,
            worth.as_str().parse().ok()?,
        ));
    }
    if rows.len() < 2 {
        rows.clear();
        // Which column is the weight is said by the heading.
        let first = bare.find(&low)?.start();
        let head = low.get(..first)?;
        let weight_at = re!(r"\b(?:weights?|kg|mass)\b")
            .find_iter(head)
            .last()?
            .start();
        let worth_at =
            re!(r"\b(?:values?|worth|scores?|profits?|prices?|points|priority|takings)\b")
                .find_iter(head)
                .last()?
                .start();
        for found in bare.captures_iter(&low) {
            let (all, a, b) = (found.get(0)?, found.get(2)?, found.get(3)?);
            let (a, b): (u64, u64) = (a.as_str().parse().ok()?, b.as_str().parse().ok()?);
            let (weight, worth) = if weight_at < worth_at { (a, b) } else { (b, a) };
            rows.push((all.range(), usize::try_from(weight).ok()?, worth));
        }
    }
    if rows.len() < 2 || rows.len() > MAX_GOODS {
        return None;
    }
    let mut goods = Vec::new();
    let mut from = 0;
    for (span, weight, worth) in &rows {
        // The name is what stands just before, back to the last separator.
        let lead = low.get(from..span.start)?;
        let cut = lead
            .rfind([',', ';', ':', '\n', '(', '|', '/', '.', ')'])
            .map_or(0, |at| at + 1);
        // "choosing among the oar (9 kg": the name follows the article.
        let phrase = lead.get(cut..)?;
        let far = phrase.split_whitespace().count() > 3;
        let article = [" the ", " a ", " an ", " are ", " is "]
            .iter()
            .filter_map(|word| phrase.rfind(word).map(|at| at + word.len()))
            .max()
            .filter(|_| far);
        let name = phrase.get(article.unwrap_or(0)..)?.trim();
        let name = ["and ", "the ", "a ", "an ", "or "]
            .iter()
            .fold(name, |name, lead| name.strip_prefix(lead).unwrap_or(name));
        let start = span.start.checked_sub(name.len())?;
        let plain = !name.is_empty()
            && name.split(' ').count() <= 3
            && name.split(' ').all(|word| {
                word.len() >= 2
                    && word
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b == b'\'' || b == b'-')
            });
        if !plain || no_name(name) || low.get(start..span.start) != Some(name) {
            return None;
        }
        goods.push(Good {
            name: page.original(start..span.start).to_string(),
            weight: *weight,
            worth: *worth,
        });
        page.cross(start..span.end);
        from = span.end;
    }
    Some(goods)
}

/// Whether what is asked is the worth of the whole load, not of one thing.
fn of_the_load(page: &Page, list: bool) -> bool {
    let sum = re!([concat!(
        r"\b(?:total|combined|overall|together|sum|load|set|selection|combination|collection|choice|group",
        r"|carr\w+|taken?|taking|brought|bring|pack\w*|chosen|choose|select\w*|pick\w*|stow\w*|fits?|gives?",
        r"|obtained|earn\w*|make|made|collect|should|can)\b",
    ),]);
    // "The greatest worth of a parcel", "the pair with", "the best single".
    let part = re!([
        r"\b(?:worth|values?|scores?|fee|profit|rating) (?:of|for|that) (?:an?|one|any|each|every|a single|the [a-z]+est) [a-z]+\b",
        r"\b(?:pairs?|trio|triple|couple|singles?|twos?|threes?) of\b|\bone [a-z]+ (?:has|is|can|with)\b",
        r"\b(?:left|leave|leaving|leaves|stays?|remains?|not) (?:behind|at home|out|over|taken|chosen|packed|loaded)\b",
    ]);
    page.sentences().into_iter().all(|(span, question)| {
        let text = page.seen_in(span.clone());
        let asked = question || page.replies(&span) && list;
        !asked || (page.replies(&span) || sum.is_match(text)) && !part.is_match(text)
    })
}

const WORTH: &str = r"(?:worth|values?|scores?|points|profits?|fees?|benefit|usefulness|ratings?|priority|importance|takings|income|earnings|revenue|credits)";

/// The ways of asking for the best load, or what it is worth.
fn cargo<'a>(list: bool) -> Asks<'a> {
    let heads = if list {
        re!(&format!(
            concat!(
                "^(?:which|what|{lead}) ?(?:(?:the|a|one|best|possible|whole) )*(?:set|combination|selection|collection|group|choice|load|assortment|mix|lot) of (?:the )?(?:[a-z]+ )??(?:[a-z]+s|gear|goods|kit|cargo|equipment)\\b",
                "|^(?:which|what|{lead}) ?(?:the )?(?:set|combination|selection|choice|load)\\b",
                "|^(?:which|what)(?: of the)? (?:[a-z]+ )??(?P<noun>[a-z]+s|gear|goods|kit|cargo|equipment|should|does|do|can) ",
                "|^(?:choose|pick|select|find|determine|identify|list|name|give)(?: me| us)?(?: the)? (?:[a-z]+s|gear|goods|kit|cargo|equipment)\\b",
            ),
            lead = &LEAD[1..],
        ))
    } else {
        re!(&format!(
            concat!(
                "{lead} (?:greatest|highest|largest|maximum|maximal|most|biggest|best)(?: possible)?(?: total| overall| combined| possible)* {worth}\\b",
                "|{lead} (?:maximum|maximal|total) (?:{worth}) of the (?:best|most valuable)\\b",
                "|^how (?:much|many (?:points|credits))(?: is| are| can| could)\\b",
            ),
            lead = LEAD,
            worth = WORTH,
        ))
    };
    Asks {
        heads,
        tail: re!(&format!(
            concat!(
                r"^(?:greatest|highest|largest|maximum|most|biggest|best|total|combined|overall|together",
                r"|carr\w*|take|taken|takes|taking|bring|brought|pack|packed|chosen|choose|selected|load|loaded|stow",
                r"|fits?|fitting|obtain\w*|obtained|achieve\w*|achieved|earn|earned|make|makes|made|give|gives|collect",
                r"|maximi[sz]e\w*|staying|stay|keeping|keep|within|under|below|over|going|exceeding|without|limit|weight",
                r"|capacity|while|when|if|one|single|by|flight|trip|go|useful|valuable|high|much|great|large|stays|remains|{worth})$",
            ),
            worth = WORTH,
        )),
        best: re!(&format!(r"^{WORTH}$")),
        counts: if list {
            &|noun| noun.len() > 2 && !re!(r"^(?:is|has|was|does|weighs)$").is_match(noun)
        } else {
            &|noun| re!(r"^(?:points|credits)$").is_match(noun)
        },
        done: false,
        says: re!(&format!(r"^(?:{WORTH}|total)$")),
    }
}

pub(super) fn knapsack(mut page: Page, form: Form) -> Option<String> {
    // The unit of weight is the one unit of weight the numbers carry.
    let mut units: Vec<String> = Vec::new();
    for single in singles(&page) {
        const WEIGHTS: [&str; 14] = [
            "kg", "kilogram", "kilo", "g", "gram", "lb", "pound", "tonne", "ton", "stone", "oz",
            "ounce", "litre", "liter",
        ];
        let unit = single.unit.trim_end_matches('s').to_string();
        if WEIGHTS.contains(&unit.as_str()) && !units.contains(&unit) {
            units.push(unit);
        }
    }
    // Beside another unit of weight, "pounds" are money.
    if units.len() > 1 {
        units.retain(|unit| unit != "pound");
    }
    let [unit] = units.as_slice() else {
        return None;
    };
    page.eat(re!(
        r"\b(?:nothing|none|no [a-z]+|[a-z]+ (?:cannot|can't|may not)) (?:can |may )?be halved\b"
    ));
    page.eat(re!(
        r"\b(?:0-1|0/1|zero-one) (?:knapsack|problem)\b|\bone of each\b"
    ));
    let goods = stock(&mut page, unit)?;
    let limits: Vec<Single> = singles(&page)
        .into_iter()
        .filter(|single| single.unit.trim_end_matches('s') == unit)
        .collect();
    let stated = limits.first()?;
    let room = usize::try_from(stated.value).ok()?;
    let exactly = re!(r"\b(?:exactly|precisely)$");
    if limits.iter().any(|other| {
        other.value != stated.value || !firm(&other.before) || exactly.is_match(&other.before)
    }) {
        return None;
    }
    for other in &limits {
        page.cross(other.span.clone());
    }
    settle_counts(&mut page, &[goods.len()]);
    page.own(re!(
        r"\b(?:or|either|is|be|stays?)\b[^.;]{0,30}\b(left (?:out|behind)|refused)\b|\b(spare) (?:capacity|room|space)\b|\b(another) (?:one|time)\b"
    ));
    page.drop_labels();
    let names: Vec<String> = goods.iter().map(|good| good.name.clone()).collect();
    let twice = names.iter().enumerate().any(|(at, name)| {
        names
            .iter()
            .skip(at + 1)
            .any(|other| other.eq_ignore_ascii_case(name))
    });
    let asks = re!([concat!(
        r"\b(?:most|maximum|maximal|maximi[sz]\w*|greatest|highest|largest|best|biggest|as (?:high",
        r"|much|large|great|big)(?: [a-z]+){0,3} as|which|choose|pick|select)\b",
    ),]);
    let goal = re!([concat!(
        r"\b(?:most|maximum|maximal|maximi[sz]\w*|greatest|highest|largest|best|biggest|as (?:high",
        r"|much|large|great|big)(?: [a-z]+){0,3} as)\b",
    ),]);
    let aims = goal.is_match(
        &page
            .seen()
            .replace("at most", "  ")
            .replace("at the most", "  "),
    );
    // Whether a thing may be taken in part must be said, not assumed.
    let whole = whole(&page)?;
    // "Credits each kg" is a rate, not the worth of the thing.
    let rate =
        re!(r"\b(?:each|per|every) (?:kg|kilos?|kilograms?|grams?|g|lbs?|pounds?|tonnes?)\b");
    if rate.is_match(page.seen()) {
        return None;
    }
    if twice || !aims || !whole || !one_unit(&mut page) {
        return None;
    }
    let list = matches!(form, Form::Array(_));
    if !wants(&page, &cargo(list)) || !of_the_load(&page, list) {
        return None;
    }
    let (most, chosen) = fill(&goods, room)?;
    let answer = match form {
        Form::Digits => most.to_string(),
        Form::Array(span) => {
            let order = re!(
                r"\b(?:in |into |by )?(?:alphabetical(?:ly)?|alphabetic|alphabet)(?: order)?\b|\ba to z\b|\ba-z\b"
            );
            let text = page.seen_in(span.clone()).to_string();
            let found = order.find(&text)?;
            if re!(r"\b(?:reverse|descending|z to a|backwards?)\b").is_match(&text) {
                return None;
            }
            page.cross(span.start + found.start()..span.start + found.end());
            let mut chosen: Vec<&str> = chosen?
                .into_iter()
                .filter_map(|at| goods.get(at).map(|good| good.name.as_str()))
                .collect();
            if chosen.is_empty() {
                return None;
            }
            chosen.sort_by_key(|name| name.to_ascii_lowercase());
            serde_json::to_string(&chosen).ok()?
        }
        _ => return None,
    };
    // A good named again outside the list is part of a rule not read.
    let own: Vec<String> = words(page.low(), 0)
        .into_iter()
        .filter(|(_, word)| names.iter().any(|name| name.eq_ignore_ascii_case(word)))
        .map(|(at, word)| page.original(at..at + word.len()).to_string())
        .collect();
    let rules = Rules {
        asks,
        deny: re!([
            r"\b(?:done with|closed|shut|locked)\b",
            concat!(
                r"\b(?:as many (?:of each|copies)|unlimited|any number of each|more than one of|multiple",
                r"|copies|several of|repeat\w*|per kg|per kilogram|ratio|density|least valuable|lowest|minimum",
                r" value|smallest|least|minim\w*|worst|poorest|lightest|heaviest|which (?:single |one )?",
                r"(?:item|thing|piece) |fewest|how many (?:of|items|things|parcels|crates|boxes|pieces|can",
                r"|could|should|will|does|do)|number of (?:items|things|parcels|crates|boxes|pieces)|how heavy",
                r"|total weight (?:of|is)|must include|must take|both|at least|volume|second limit|only [a-z]+",
                r" of (?:the|them)|no more than [a-z]+ (?:items|things|pieces)|exactly|fragile|already",
                r"|together|sorted by (?:value|weight)|order of (?:value|weight)|cheapest|cost)\b",
            ),
        ]),
        plain: re!([
            r"\bindivisible\b|\ball-or-nothing\b",
            concat!(
                r"\b(?:whole|entirely|complete|either brought)\b.*\b(?:not|leave|left|stay|stays|home",
                r"|nothing)\b",
            ),
            r"^no partial\b|^item\b|\|",
            r"\b(?:not|never|no)\b.*\b(?:split|divid|shared|cut|broken|separat|spread|dismantl|sawn)",
            r"\b(?:whole|complete|completely|entire|entirely|brought|taken|chosen|packed) or ~",
            r"\beither (?:takes?|brings?|packs?|carries|goes|comes)\b.*\bor (?:leaves?|not|stays?|does)\b",
            r"\beither [a-z]+ or not\b|^never in part$",
            concat!(
                r"^(?:staying|keeping|the [a-z ]*weight stays) (?:within|under|below) (?:what )?(?:the|its|my",
                r"|her|his) (?:[a-z]+'s )?[a-z]+(?: can (?:lift|take|carry|hold))?$",
            ),
            concat!(
                r"^(?:the|a) (?:value|score|points?|worth) (?:for how much )?(?:i|she|he|we) (?:put|puts",
                r"|wants?|gives?) (?:on )?it$",
            ),
            r"^how (?:many points|much) it is worth(?: to (?:me|her|him|us))?$",
            r"^each with the (?:weight|fee|value)[a-z ]*$|^the [a-z]+ value of each [a-z]+ are as follows$",
            r"^the value in points being given for each$|^ignore the [a-z]+ itself$",
            r"^(?:she|he|i|we|they) can expect$",
            r"^that (?:fits|can be obtained|can be got)(?: in(?:to)? the [a-z]+)?$",
            r"^the value to the [a-z]+ of each of ~ [a-z]+$|^an? [a-z]+ rating$",
        ]),
        known: re!([
            concat!(
                r"\b(<not>) (?:exceed\w*|weigh (?:over|more)|be (?:over|above|more|exceeded)|more|over|carry",
                r" more|hold more|go over|surpass)\b",
            ),
            concat!(
                r"\b(<not>) (?:to |possible to |allowed to |permitted to |be |going to |ever )*(?:(?:split",
                r"|divided?|be shared|cut up|cut into|broken|separated|spread|span|continued|dismantled|cut in",
                r"|sawn|sawed|taken apart|taken in part|taken partly|be taken in part)|cut|split|divide|break",
                r"|tear|open|saw|cut\w*|spill)\b",
            ),
            r"\b(can|may) be (?:taken|used|chosen|selected|packed) (?:at most |only )?once\b",
            r"\b(?:which|what) [a-z]+ (should|can|could) be (?:selected|chosen|taken|packed|loaded)\b",
            r"[#~][^.;]{0,20}\b(at most)\b",
            concat!(
                r"\b(can|could|may|might|must|should|cannot|can't)(?: (?:not|only|never|safely|legally|be))* ",
                r"(?:(?:hold|carry|take|bear|contain|store|lift|weigh|exceed|be more|be over|be loaded|be",
                r" filled|have|support|stand)|loaded|bring|weigh|filled)\b[^.;]{0,45}[#~]",
            ),
            concat!(
                r"\b(can|could|may|might) (?:lift|carry|hold|take)[a-z ]{0,20}(?:at most|up to|no more|a",
                r" maximum)",
            ),
            concat!(
                r"\b(cannot|can't|may not|must not|can never)(?: (?:be|we|i|a|an|the|ever|take|bring|carry))* ",
                r"(?:(?:split|divided?|be shared|cut up|cut into|broken|separated|spread|span|continued",
                r"|dismantled|cut in|sawn|sawed|taken apart|taken in part|taken partly|be taken in part)|in",
                r" part|part of|half)\b",
            ),
            concat!(
                r"\b(?:no|nothing|not)[a-z ]{0,20} (can|could|may|might) (?:be )?(?:(?:split|divided?|be",
                r" shared|cut up|cut into|broken|separated|spread|span|continued|dismantled|cut in|sawn|sawed",
                r"|taken apart|taken in part|taken partly|be taken in part)|taken (?:in part|more than",
                r" once))\b",
            ),
            concat!(
                r"\b(must|has to|have to|needs? to|should|can|may)(?: [a-z]+){0,4}? (?:(?:whole|entire(?:ly)?",
                r"|complete(?:ly)?|in one piece|(?:in|into|on|onto|from|out of|to|by) (?:just )?(?:one|a",
                r" single|the same|any one|exactly one) (?:unbroken |such |single )?[a-z]{3,}|not at all)|at",
                r" most once|or left|or not)\b",
            ),
            r"\b(at most) (?:once|[#~]|one of each)|\b(only) (?:the )?whole\b|\b(only) once\b",
            concat!(
                r"\b(?:that|things|items|which)(?: [a-z]+){0,3} (can|could|may|might)(?: still)? (?:be )?",
                r"(?:loaded|taken|sold|brought|sell|take|bring|carry|chosen|pack|packed)\b",
            ),
            r"\bas (?:large|much|high|valuable|great)(?: [a-z]+){0,4} (can)\b|\b(only|just) [#~] ",
            r"\b(can|may) (?:stow|manage|haul|pull|drag) [#~~]|\b(can) bring up\b|\b(can|may) be halved\b",
            r"\b(can|may) (only) (?:take|bring|pack|carry)[a-z ]{0,20} (?:whole|complete|entire)\b",
            concat!(
                r"\b(without) (?:exceeding|going over|overloading|breaking|passing|the (?:load|weight|total",
                r"|[a-z]+) (?:going|being|exceeding|passing))\b",
            ),
            r"\b(while) (?:staying|keeping|still|the [a-z ]{0,30}(?:stays|is|remains|keeps))\b",
            concat!(
                r"\b(so that|so as) (?:the|their|its|to)\b[^.;]{0,30}\b(?:values?|scores?|worth|usefulness",
                r"|ratings?|total|weight)\b",
            ),
            r"\b(must|should) (?:i|she|he|we|they|you) [a-z]+",
            r"\b(leave|leaving) (?:it|them) (?:at home|behind|out)\b|\b(when) (?:packed|full|loaded)\b",
        ]),
        free: &[],
        licence: re!([
            r"split|divid|part|half|partial|exceed|over|more than|limit|whole|left|at all|taken|other text",
            r"else|brought|loaded|or not|nothing|more$|no more|fraction|cut|piece|break|broken|halv|itself",
            r"refus|behind|home|flies|weigh|kg|complete",
        ]),
        names: &own,
    };
    sound(&page, &rules).then_some(answer)
}
