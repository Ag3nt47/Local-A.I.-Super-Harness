//! The weighing rules read by role: conversion factors, the flag that
//! drops a line, how names are folded and whether unit case matters.

use super::read::Page;
use super::roles::{
    echo_header, goal_talk, holds_phrase, idioms, json_reply, layout_talk, unquoted, Shape, TURNS,
};
use super::weights::{symbol, Rules, UNITS};
use super::{fields, scaled, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "total", "sum", "tot", "unit", "units", "weight", "mass", "volume", "length", "quantity",
    "amount", "grams", "gram", "kilograms", "millilitres", "centimetres", "metres", "litres",
    "material", "product", "ingredient", "goods", "liquid", "drink", "stock", "food", "usable",
    "accepted", "actually", "spelling", "abbreviation", "symbol", "variant", "naming",
    "convention", "inconsistent", "inconsistently",
];

/// Words that would change how amounts are totalled.
const RISK: &[&str] = &[
    "round", "average", "net", "gross", "tare", "heaviest", "lightest", "per cent",
];

/// Words around a flag that drops a line.
#[rustfmt::skip]
const FLAG_NOISE: &[&str] = &[
    "flagged", "marked", "useless", "broken", "unusable", "piece", "means", "tin", "so", "its",
    "still", "a", "bit", "back", "sent", "gone", "bad", "tagged", "refused", "returned",
    "thrown", "away", "anything", "out", "rejected", "third", "second", "another", "further",
    "extra", "additional", "one", "more", "must", "should", "when", "where", "if", "whenever",
    "any", "all", "entirely", "completely", "altogether", "whole", "last", "final", "other",
    "only", "after", "but", "however", "these", "each", "every", "two",
];

/// Words that say how names or unit symbols vary in their letters.
#[rustfmt::skip]
const CASE_NOISE: &[&str] = &[
    "still", "likewise", "entries", "refer", "kind", "piece", "colour", "colours", "spelled",
    "consistently", "vary", "merge", "capitalisation", "capitalization", "repeated", "blanks",
    "way", "ways", "typed", "attention", "careless", "difference", "caps", "big", "small",
    "inside", "identical", "normalisation", "after", "compared", "regards", "several", "these",
    "those", "such", "they", "he", "it", "stuff", "doesn't", "well", "too", "appear",
    "permitted", "denote", "always", "same", "any", "either", "both", "may", "can", "might",
    "upper", "lower", "mixed", "case", "capitals", "capital", "lowercase", "uppercase",
    "different", "differ", "differently", "only", "other", "otherwise", "two", "double",
    "extra", "stray", "one", "single", "must", "should", "could", "wasn't", "weren't", "isn't",
    "aren't", "exactly", "more", "when", "where", "capitalised", "capitalized", "but", "though",
    "although", "however", "sometimes", "all", "every", "each", "whether", "letters", "once",
    "ignore", "left", "nothing", "matter",
];

/// A flag that sends a line out of the totals.
macro_rules! dropping {
    () => {
        r"(?i)(?:\b(?:skip(?:s|ped|ping)?|ignor(?:e|es|ed|ing)|exclud(?:e|es|ed|ing)|omit(?:s|ted|ting)?|drop(?:s|ped|ping)?|discard(?:s|ed|ing)?|disregard(?:s|ed|ing)?|remov(?:e|es|ed|ing)|scrap(?:ped)?)|\b(?:leave|leaves|leaving|left|throw|throws|thrown|threw|filter|filtered|strike|struck|cross|crossed)\b[^.;]{0,30}?\b(?:out|away)|(?:\bnot|\bnever|\b[a-z]+n't)\b[^.,;]{0,25}?\b(?:count(?:ed|s)?|use|used|includ(?:e|ed)|add(?:ed)?|total(?:led)?|sum(?:med)?|accepted|contribute|matter|part)|\b(?:play|take|have) no part)\b"
    };
}

/// The letter case names are to be written in. "With capital letters"
/// is left out: it is how a writer describes untidy input.
macro_rules! written_in {
    () => {
        r"(?i)\b(?:(?:in|into|to|as|using|use) (?:all[- ]|only )?(lower|upper|small)|(?:in|into|as|using) (?:all[- ]|only )?(capital|big)|with (?:all[- ]|only )?(lower|small))[- ]?(?:case|cased|letters)\b"
    };
}

pub(super) fn read_rules(doc: &Doc, markers: &[&str], delimiter: char) -> Option<Rules> {
    let statements = doc.statements();
    // Item names: a one-word name may not be spoken of in the rules, and
    // neither may a longer one outside a quoted pair of spellings.
    let mut items: Vec<String> = Vec::new();
    for row in &doc.rows {
        let name = fields(row, delimiter).first()?.to_ascii_lowercase();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if !items.contains(&name) {
            items.push(name);
        }
    }
    let marker = match markers {
        [] => statements
            .iter()
            .flat_map(|s| re!(r"\b[A-Z]{3,}(?: [A-Z]{3,})*\b").find_iter(s))
            .map(|m| m.as_str())
            .find(|word| *word != "JSON")
            .map(str::to_string),
        [one] => Some((*one).to_string()),
        _ => return None,
    };
    let low = marker.as_deref().map(str::to_ascii_lowercase);
    let mut names: Vec<String> = items.iter().filter(|n| !n.contains(' ')).cloned().collect();
    names.extend(low.iter().filter(|m| !m.contains(' ')).cloned());
    for text in &statements {
        // The marker as the records write it is read further down.
        let text = match &marker {
            Some(marker) => unquoted(&text.replace(marker.as_str(), " ")),
            None => unquoted(text),
        };
        let phrase = |p: &String| p.contains(' ') && holds_phrase(&text, p);
        if items.iter().any(phrase) || low.iter().any(phrase) {
            return None;
        }
    }
    let mut page = Page::new(&statements, names, RISK);
    page.knows(SUBJECT.iter().copied());
    // Two spellings of one name, quoted to show that they are the same.
    for hit in page.find(re!(r#""([^"]{1,40})""#)) {
        let said = hit.get(1)?.to_ascii_lowercase();
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        if items.contains(&said) {
            page.mark(hit.at, hit.start(), hit.end());
        }
    }
    // What the lines name: "fluid names", "the material name".
    let kinds: Vec<&str> = page
        .find(re!(r"(?i)\b([a-z]{3,}) (?:names?|types?|kinds?)\b"))
        .iter()
        .filter_map(|hit| hit.get(1))
        .filter(|kind| !re!(r"(?i)^(?:the|and|each|every|same|all|their|its|such|identical|other|these|those|two|write|give|treat|wrong|one|any|first|last)$").is_match(kind))
        .collect();
    page.knows(kinds);
    // Conversion factors, each leading straight to the reply unit.
    let mut stated: Vec<(String, i128, String)> = Vec::new();
    for hit in page.all(re!(
        r"(?i)\b(?:1 ?|(?:one|an?) )([a-z]+)(?: \([a-z]+\))? (?:(?:=|is|equals|being|as|counts as|makes|comes to|(?:is |be |are )?(?:taken|counted|treated|reckoned) as|weighs|holds|to|:) )?(\d+(?:\.\d+)?) ?([a-z]+)\b"
    )) {
        stated.push((
            hit.get(1)?.to_string(),
            scaled(hit.get(2)?, 4)?,
            symbol(hit.get(3)?),
        ));
    }
    for hit in page.all(re!(
        r"(?i)\b(?:there are )?(\d+(?:\.\d+)?) ?([a-z]+) (?:to|per|in|for) (?:the|an?|one|1|each|every) ([a-z]+)\b"
    )) {
        stated.push((
            hit.get(3)?.to_string(),
            scaled(hit.get(1)?, 4)?,
            symbol(hit.get(2)?),
        ));
    }
    page.excuse_where(
        re!(r"(?i)\b(?:1|one|an?) ?[a-z]+ (?:[a-z=:]+ ){0,3}\d+(?:\.\d+)? ?[a-z]+\b"),
        &[
            "where",
            "each",
            "every",
            "all",
            "both",
            "throughout",
            "whole",
            "per",
        ],
    );
    let target = stated.first()?.2.clone();
    let mut factors: Vec<(String, i128)> = Vec::new();
    for (from, factor, to) in stated {
        let known = factors
            .iter()
            .any(|(unit, _)| symbol(unit) == symbol(&from));
        if to != target || factor == 0 || known || symbol(&from) == target {
            return None;
        }
        // A unit written out in full stands on the rows as its symbol.
        let short = symbol(&from);
        factors.push((
            if from.eq_ignore_ascii_case(&short) {
                from
            } else {
                short
            },
            factor,
        ));
    }
    // The flag and what becomes of its lines.
    if let Some(marker) = &marker {
        let spots = page.take_literal(marker);
        let mut places: Vec<usize> = spots.iter().map(|(at, _)| *at).collect();
        places.dedup();
        if places.is_empty() {
            return None;
        }
        // A sentence that says "those lines" right after belongs with it.
        let mut dropped = false;
        for at in places {
            // "Refused entries are not counted", of lines just called so.
            let next = page.text(at + 1);
            let again = re!(r"(?i)^(?:the )?(these|those|such|[a-z]+) (?:lines|rows|entries|records|items|ones)\b")
                .captures(next)
                .and_then(|c| c.get(1))
                .is_some_and(|m| {
                    re!(r"(?i)^(?:these|those|such)$").is_match(m.as_str())
                        || holds_phrase(&unquoted(page.text(at)), &m.as_str().to_ascii_lowercase())
                });
            if again && page.take_in(at + 1, re!(dropping!())).is_some() {
                dropped = true;
                page.excuse(at + 1, FLAG_NOISE);
            }
            if page.take_in(at, re!(dropping!())).is_some() {
                dropped = true;
                page.all_in(at, re!(dropping!()));
            }
            page.excuse(at, FLAG_NOISE);
        }
        if !dropped {
            let next = page.take(re!(concat!(
                r"(?i)^(?:do not|don't|never) (?:use|count|include|add) (?:these|those|such|them)\b|^(?:these|those|such) (?:lines|rows|entries|records) ",
                r"(?:are|must be|should be|get) (?:skipped|ignored|left out|dropped|excluded|omitted|not counted)\b"
            )))?;
            page.excuse(next.at, FLAG_NOISE);
        }
        if let Some(low) = &low {
            let spots = page.take_literal(&format!("not {low}"));
            for (at, _) in spots {
                page.excuse(at, &["only", "count", "counts", "counted"]);
            }
        }
    }
    // Rules under which two spellings stay two names or two units.
    let apart = statements.iter().any(|s| {
        re!(r"(?i)\bnot (?:be )?(?:treated as )?case[- ]insensitive\b|\bcase(?: also| still)? matters\b|\bcapitals(?: also| still)? matter\b|\b(?:are|as|means?|be|stay|remain)(?: an?)?(?: two)? (?:different|separate|distinct|another)\b").is_match(s)
            || (re!(r"(?i)\bcase[- ]sensitive\b").is_match(s)
                && !re!(r"(?i)\bnot case[- ]sensitive\b").is_match(s))
    });
    if apart {
        return None;
    }
    // Unit symbols written in any letter case.
    let mut any_case = false;
    for hit in page.find(re!(r"\b([A-Za-z]{1,4}) (?:is|means|and|=) (?:just |simply |the same (?:thing )?as |also )?([A-Za-z]{1,4})\b(?: (?:are|is) the same)?")) {
        let (a, b) = (hit.get(1)?, hit.get(2)?);
        if a != b && a.eq_ignore_ascii_case(b) && (a.eq_ignore_ascii_case(&target) || factors.iter().any(|(unit, _)| unit.eq_ignore_ascii_case(a))) {
            any_case = true;
            page.mark(hit.at, hit.start(), hit.end());
            page.excuse(hit.at, CASE_NOISE);
        }
    }
    for at in page.places(re!(r"(?i)\b(?:units?|abbreviations?|symbols?)\b")) {
        let text = page.text(at);
        if re!(r"(?i)\bsensitive\b").is_match(text) {
            page.take_in(
                at,
                re!(r"(?i)\b(?:case[- ]insensitive|not case[- ]sensitive)\b"),
            )?;
            any_case = true;
        } else if re!(
            r"(?i)\b(?:case|capitals?|caps|upper|lower|uppercase|lowercase|big|small|mixed)\b"
        )
        .is_match(text)
            && !re!(written_in!()).is_match(text)
        {
            any_case = true;
            page.serve(at);
            page.excuse(at, CASE_NOISE);
        }
    }
    // Names that differ in case and spacing become one, in a stated case.
    let cased = page.all(re!(written_in!()));
    let mut fold = None;
    for hit in &cased {
        let said = (1..=3).find_map(|group| hit.get(group))?;
        let upper = ["upper", "capital", "big"]
            .iter()
            .any(|w| said.eq_ignore_ascii_case(w));
        if fold.is_some_and(|known| known != upper) {
            return None;
        }
        fold = Some(upper);
    }
    // "(Lowercase)" beside the names and "in upper case" elsewhere.
    let named = |way: bool| {
        statements.iter().any(|s| {
            re!(r"(?i)\b(?:names?|keys?)\b").is_match(s)
                && !re!(r"(?i)\b(?:units?|not|either|any|mixed|or)\b").is_match(s)
                && if way {
                    re!(r"(?i)\blower-?case\b").is_match(s)
                } else {
                    re!(r"(?i)\bupper-?case\b").is_match(s)
                }
        })
    };
    if fold.is_some_and(named) {
        return None;
    }
    // Said without "in": "name (lowercase, single-spaced)".
    if fold.is_none() {
        for at in 0..page.len() {
            let text = page.text(at);
            let words = re!(r"(?i)\b(lower|upper)-?case\b");
            let mut said = words.captures_iter(text).filter_map(|c| c.get(1));
            let (Some(one), None) = (said.next(), said.next()) else {
                continue;
            };
            if re!(r"(?i)\b(?:units?|not|either|any|mixed|or)\b").is_match(text)
                || !re!(r"(?i)\b(?:names?|keys?)\b").is_match(text)
            {
                continue;
            }
            fold = Some(one.as_str().eq_ignore_ascii_case("upper"));
            page.all_in(at, words);
        }
    }
    let spaced = !page
        .all(re!(
            r"(?i)\b(?:single spaces?|single-spaced|single spacing|(?:a single|one|exactly one|just one|only one) space|words separated by (?:one|a single|exactly one) space)\b"
        ))
        .is_empty();
    let gaps = doc.rows.iter().any(|row| {
        fields(row, delimiter)
            .first()
            .is_some_and(|name| name.contains("  "))
    });
    if fold.is_some() && gaps && !spaced {
        return None;
    }
    let varying = page.all(re!(
        r"(?i)(?:\bnot|\b[a-z]+n't) (?:(?:always|necessarily|consistently|very) )?(?:typed|written|spelled|spelt|entered|given|shown|recorded|put|keyed|consistent|careful)\b"
    ));
    // "Entries are not recorded as name, weight" is about something else.
    if varying.iter().any(|hit| {
        page.text(hit.at)
            .get(hit.end()..)
            .is_some_and(|rest| re!(r"(?i)^ (?:as|in (?:either|any|mixed))\b").is_match(rest))
    }) {
        return None;
    }
    for hit in varying {
        page.excuse(hit.at, CASE_NOISE);
    }
    page.all(re!(r"(?i)\bcase[- ]insensitive\b|\bwithout regard (?:to|for)\b|\b(?:regardless|irrespective) of\b"));
    page.excuse_where(
        re!(r"(?i)\b(?:capitals?|caps|capitali[sz]ation|capitali[sz]ed|case|cased|letters|spaces?|spacing|spaced|whitespace)\b"),
        CASE_NOISE,
    );
    // How the names vary, and that such variants are one thing.
    let varies = re!(
        r"(?i)\b(?:may|can|might|vary|varies|differ|differs|sometimes|not always|no attention|careless|careful|inconsistent(?:ly)?|consistently|different(?:ly)?|repeated|whether|no difference|compared|doesn't matter)\b"
    );
    let other = re!(
        r"(?i)\b(?:counts?|counted|skip|drop|leave|only (?:[a-hj-z]|in (?:upper|lower|capital))|twice|double|separate(?:ly)?|exclude|discard|unless|except|if|when)\b"
    );
    for at in page.places(re!(r"(?i)\b(?:capitals?|caps|capitali[sz]ation|capitali[sz]ed|case|case-insensitive|letters?|spaces?|spacing|blanks)\b|(?i)\bnames are typed inconsistently$")) {
        let text = page.text(at);
        if varies.is_match(text) && !other.is_match(text) {
            page.serve(at);
            page.excuse(at, CASE_NOISE);
            let one = re!(
                r"(?i)^(?:and |so )?(?:it(?:'s| is)|those are|these are|such [a-z]+ (?:are|denote|mean)|identical [a-z]+ after [a-z]+ are) (?:still |all )?(?:the same|one) [a-z]+$"
            );
            if one.is_match(page.text(at + 1)) {
                page.serve(at + 1);
                page.excuse(at + 1, CASE_NOISE);
            }
        }
    }
    // The separator of the lines, shown between the field names.
    page.excuse_phrases(re!(r"(?:^| )[;|/](?: |$)"));
    // Every unit still spoken of must be the one the factors lead to.
    for word in page.loose() {
        let sym = symbol(&word);
        let source = factors.iter().any(|(unit, _)| symbol(unit) == sym) && word.len() >= 2;
        let named = UNITS.iter().any(|(name, _)| *name == word) && word.len() > 2;
        if (source || named) && sym != target {
            return None;
        }
    }
    let summing = statements.iter().any(|s| {
        re!(r"(?i)\b(?:totals?|sums?|add(?:s|ed)? (?:[a-z]+ ){0,3}up|adding up|tot(?:ted|ting)? up|tally|altogether|combined|overall|how (?:much|many))\b")
            .is_match(s)
    });
    let unit = target.clone();
    page.knows([unit.as_str()]);
    page.knows(
        UNITS
            .iter()
            .filter(|(_, short)| *short == target)
            .map(|(name, _)| *name),
    );
    // Something thrown away and yet counted is not a rule to follow.
    if !page.places(re!(r"(?i)^(?:[^.;]*[^a-z.;])?[A-Z]{4,}[^.;]*\b(?:must|should|shall|is to|are to|do|does|still|and is|and are)\b (?:still |also )*(?:be )?(?:count(?:s|ed)?|included?|accepted)\b")).is_empty() {
        return None;
    }
    // A total for a stretch of time is not a total for each material.
    if !page.places(re!(r"(?i)\b(?:totals?|sum|tally)\b.*\b(?:for|of|by|per) (?:the |this |each |every |a |all )?(?:whole )?(?:day|week|month|year|season|quarter|lot|page|line|row)s?\b")).is_empty() {
        return None;
    }
    goal_talk(
        &mut page,
        re!(
            r"(?i)\b(?:how (?:much|many)|weight|quantity|totals?|sum|tot|tally|add up)\b.*\b(?:of|for|per|by|below|this|each|every|the)\b"
        ),
    );
    page.excuse_phrases(re!(
        r"(?i)^the key is the [a-z]+ name and the value is the (?:total |sum of the )?[a-z]+(?: as a whole number)?$|^(?:change|convert|express) (?:all |the |every )*(?:weights?|volumes?|lengths?|amounts?|everything) (?:in)?to [a-z]+$|\b(?:each|every) (?:row|line|entry)(?: of the list)? is [a-z]+(?: ?[;,|/] ?[a-z]+)?$|\bentries are recorded as [a-z]+$|\bone thing\b|\bfor conversion\b|\bconversions?(?: factors?)?\b|\b(?:actually )?(?:take|taken|took) in\b|^\(?data handling\)?$|\bfield says\b|\bthat (?:actually )?(?:passed [a-z]+|(?:was|were) (?:actually )?(?:accepted|taken in|kept))\b|\bin some cases a (?:third|further) (?:entry|field|column|word)\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\b(?:values|totals|numbers)(?: are|:| should be| must be)? (?:the )?(?:whole numbers|integers|numbers)\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)^[a-z]+ are the same if their names are equal after ignoring case and collapsing repeated spaces$|\bignore case and (?:extra|repeated|double) spaces when (?:comparing|matching)$|^entries that match apart from that are one and the same [a-z]+$|^(?:the )?[a-z]+ were entered by (?:two|three|several|different|three different) people\b(?:,? which is why\b)?|^product names: ignore case and extra spaces when comparing$"
    ));
    page.excuse_phrases(re!(
        r"(?i)^(?:every |each |the )?lines? (?:goes|go|are written|is written|reads?) [a-z]+ ?[;|/,] ?[a-z]+$"
    ));
    // The spelling varies, which the rules allow for.
    page.denials(re!(
        r"(?i)\b(?:does|do) not (?:matter|follow a naming)\b|\b(?:makes?|made) no difference\b|, (?:and )?(?:neither|nor) do\b|\bpaid no attention to (?:capital|case|upper|letter|spac)[a-z]*\b|\bnot always (?:in|written|typed|spelled)\b|\bno caps\b|\bno part in\b"
    ));
    for at in page.places(re!(r"(?i)\bspace between words\b")) {
        page.gloss(at, &["words"]);
    }
    idioms(&mut page);
    echo_header(&mut page, doc);
    layout_talk(&mut page);
    for at in 0..page.len() {
        page.excuse(at, TURNS);
    }
    (summing && json_reply(&mut page, Shape::Object) && page.rest_is_idle()).then_some(Rules {
        factors,
        target,
        marker,
        fold,
        any_case,
    })
}
