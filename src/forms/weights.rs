//! Totals of accepted amounts per item, with names folded together and
//! every amount converted to one stated unit.

use super::read::{record_words, Page};
use super::vocab::weights::{CASE_WORDS, FLAG_WORDS, FOLD_WORDS};
use super::{fields, scaled, Doc, ASKING, LAYOUT_WORDS};

/// Unit names as written in prose, with the symbol used on the rows.
const UNITS: &[(&str, &str)] = &[
    ("grams", "g"),
    ("gram", "g"),
    ("g", "g"),
    ("kilograms", "kg"),
    ("kilogram", "kg"),
    ("kilos", "kg"),
    ("kg", "kg"),
    ("milligrams", "mg"),
    ("mg", "mg"),
    ("ounces", "oz"),
    ("ounce", "oz"),
    ("oz", "oz"),
    ("pounds", "lb"),
    ("pound", "lb"),
    ("lbs", "lb"),
    ("lb", "lb"),
    ("tonnes", "t"),
    ("millilitres", "ml"),
    ("milliliters", "ml"),
    ("millilitre", "ml"),
    ("milliliter", "ml"),
    ("ml", "ml"),
    ("centilitres", "cl"),
    ("centiliters", "cl"),
    ("cl", "cl"),
    ("litres", "l"),
    ("liters", "l"),
    ("litre", "l"),
    ("liter", "l"),
    ("l", "l"),
    ("gallons", "gal"),
    ("gallon", "gal"),
    ("gal", "gal"),
    ("pints", "pt"),
    ("pint", "pt"),
    ("pt", "pt"),
    ("quarts", "qt"),
    ("qt", "qt"),
    ("metres", "m"),
    ("meters", "m"),
    ("centimetres", "cm"),
    ("centimeters", "cm"),
    ("feet", "ft"),
    ("inches", "in"),
];

/// The row symbol a unit word stands for; an unknown word stands for itself.
fn symbol(word: &str) -> String {
    let word = word.to_ascii_lowercase();
    UNITS
        .iter()
        .find(|(name, _)| *name == word)
        .map_or(word.clone(), |(_, s)| (*s).to_string())
}

/// The one delimiter that cuts every row into two or three fields.
fn delimiter(rows: &[&str]) -> Option<char> {
    let mut fitting = [';', '|', '\t', ',', '/'].into_iter().filter(|d| {
        rows.iter()
            .all(|row| matches!(row.split(*d).count(), 2 | 3))
    });
    let found = fitting.next()?;
    fitting.next().is_none().then_some(found)
}

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.first().is_some_and(|row| {
        row.bytes().any(|b| b.is_ascii_digit())
            && re!(r"[;|,/\t] *\d+(?:\.\d+)? ?[A-Za-z]+ *(?:[;|,/\t]|$)").is_match(row)
    })
}

struct Rules {
    /// Unit as written and its worth in the reply unit, in 10^-4.
    factors: Vec<(String, i128)>,
    target: String,
    marker: Option<String>,
    /// Whether names are folded together, and into upper case.
    fold: Option<bool>,
    any_case: bool,
}

fn read_rules(doc: &Doc, markers: &[&str]) -> Option<Rules> {
    let sentences = doc.sentences();
    let mut page = Page::new(&sentences, record_words(&doc.rows), &[]);
    // Conversion factors, each leading straight to the reply unit.
    let mut stated: Vec<(String, i128, String)> = Vec::new();
    let mut factor_places = Vec::new();
    for hit in page.all(re!(
        r"(?i)\b(?:1|one|an?) ?([a-z]+) (?:=|is|equals|being|as|counts as|makes|comes to) (\d+(?:\.\d+)?) ?([a-z]+)\b"
    )) {
        factor_places.push(hit.at);
        stated.push((
            hit.get(1)?.to_string(),
            scaled(hit.get(2)?, 4)?,
            symbol(hit.get(3)?),
        ));
    }
    for hit in page.all(re!(
        r"(?i)\b(?:there are )?(\d+(?:\.\d+)?) ?([a-z]+) (?:to|per|in|for) (?:the|an?|one|1|each|every) ([a-z]+)\b"
    )) {
        factor_places.push(hit.at);
        stated.push((
            hit.get(3)?.to_string(),
            scaled(hit.get(1)?, 4)?,
            symbol(hit.get(2)?),
        ));
    }
    let target = stated.first()?.2.clone();
    let mut factors: Vec<(String, i128)> = Vec::new();
    for (from, factor, to) in stated {
        let known = factors
            .iter()
            .any(|(unit, _)| symbol(unit) == symbol(&from));
        if to != target || factor == 0 || known || symbol(&from) == target {
            return None;
        }
        factors.push((from, factor));
    }
    // Any unit still unread in the rules must be the reply unit.
    let loose = page.loose();
    let mut target_names: Vec<&str> = Vec::new();
    for (name, unit) in UNITS {
        if *unit == target {
            target_names.push(name);
        } else if name.len() > 1 && loose.iter().any(|w| w == name) {
            return None;
        }
    }
    // Around the factors there is only the request to convert.
    factor_places.dedup();
    for at in factor_places {
        let converting = [
            "convert",
            "express",
            "work",
            "using",
            "taking",
            "where",
            "everything",
            "weights",
            "use",
            "given",
            "amounts",
            "lengths",
            "volumes",
            "turn",
            "change",
            "put",
            "state",
            "report",
            "give",
            "figure",
            "quantity",
            "quantities",
            "measure",
            "measures",
            "all",
        ];
        page.bag_in(at, &[], &converting, &target_names, 1);
    }
    // The line layout, when given, names the item and then its amount.
    page.take(re!(concat!(
        r"(?i)\b(?:(?:each|every|a|an|one|the) )?",
        line!(),
        r" (?:is|are|reads?|has|have|gives?|shows?|holds?|contains?|lists?|looks? like|takes? the form|goes)(?: (?:written|laid out|set out|formatted|given|typed|entered|recorded))?(?: as| in the form| of| like)?:? (?:an? |the )?[a-z]+ ?(?:[;|,/-]|then|and then|followed by|and) ?(?:the |its |an? )?[a-z]+\b"
    )));
    // The flag on lines that are left out of the totals.
    let marker = match markers {
        [] => sentences
            .iter()
            .flat_map(|s| re!(r"\b[A-Z]{3,}(?: [A-Z]{3,})*\b").find_iter(s))
            .map(|m| m.as_str())
            .find(|word| *word != "JSON")
            .map(str::to_string),
        [one] => Some((*one).to_string()),
        _ => return None,
    };
    if let Some(marker) = &marker {
        let spots = page.take_literal(marker);
        let (at, _) = *spots.first()?;
        if spots.iter().any(|(other, _)| *other != at) {
            return None;
        }
        let denied = page
            .take_in(at, re!(r"(?i)\b(?:does|do|must|should|is|are|will|shall|may|can)(?: not|n't)(?: to)? (?:count|be counted|counted|be included|included|contribute|matter|be used|be added|be totalled|be summed|be tallied)\b"))
            .is_some();
        let left_out = page
            .take_in(at, re!(r"(?i)\b(?:leave|leaving|left|filter|filtered|throw|thrown|take|taken) (?:(?:it|them|those|that|these|such) )?(?:(?:lines?|rows?|entries|entry|records?|items?) )?out\b"))
            .is_some();
        let need: &[&str] = if denied || left_out {
            &[]
        } else {
            &["skip|skipped|ignore|ignored|drop|dropped|omit|omitted|exclude|excluded|discard|discarded|disregard|disregarded|remove|removed"]
        };
        let (_, pos) = *spots.first()?;
        if !page.bag_in(at, need, FLAG_WORDS, &[], 2)
            && !page.bag_clause(at, pos, need, FLAG_WORDS, &[], 2)
        {
            return None;
        }
        // What is left of that sentence can only describe the lines.
        page.take_in(at, re!(r"(?i)\b[a-z]+ ?[|;/] ?[a-z]+\b"));
        page.bag_in(at, &["line|row|entry|record"], LAYOUT_WORDS, &[], 6);
    }
    // Said some other way, a layout sentence still only names fields.
    page.bag(&["line|row|entry|record"], LAYOUT_WORDS, &[], 6);
    // Whether unit symbols match whatever their letter case. The sentence
    // has to say that case varies or is ignored, not merely mention it.
    let any_case = page
        .find(re!(
            r"(?i)\b(?:case[- ]insensitive|not case[- ]sensitive|(?:regardless|irrespective) of (?:letter )?case|whatever (?:the|their) (?:letter )?case)\b"
        ))
        .first()
        .is_some_and(|hit| {
            // Said outright, it leaves no room for a "not" beside it.
            let allow: Vec<&str> = CASE_WORDS.iter().copied().filter(|w| *w != "not").collect();
            page.bag_fits_after(hit, &["unit|units"], &allow)
        })
        || page
            .bag(
                &[
                    "unit|units",
                    "case|capitalisation|capitalization|capitals|uppercase|lowercase|cased",
                    "any|mixed|either|vary|varies|varying|upper|lower|uppercase|lowercase|not|differ|differs|different|inconsistent",
                ],
                CASE_WORDS,
                &[],
                0,
            )
            .is_some();
    // Names that differ in case and spacing become one, in a stated case.
    let cased = page.take(re!(
        r"(?i)\b(?:in |to |as |into )?(?:all[- ])?(lower|upper)[- ]?case(?:d)?(?: letters)?\b"
    ));
    let fold = match cased {
        Some(hit) => {
            page.take_in(
                hit.at,
                re!(r"(?i)\b(?:with |using |and )?(?:single spaces|single-spaced|singly spaced|single spacing|(?:a single|one|a|exactly one) space (?:between|separating) (?:the |each pair of |adjacent |consecutive )?words|(?:a single|one) space)\b"),
            )?;
            // "Not always written the same way" only says that names vary.
            page.all(re!(r"(?i)\b(?:(?:is|are) )?not (?:(?:always|necessarily|consistently) )?(?:typed|written|spelled|spelt|entered|given|shown|recorded|put|keyed)(?: in)?(?: exactly)? (?:the same(?: way)?|consistently|uniformly)\b"));
            let need = [
                "case|capitalisation|capitalization|capitals|casing|capital|capitalised|capitalized",
                "space|spacing|whitespace|blank|gap",
            ];
            // The differences may be named in a sentence of their own.
            if !page.bag_in(hit.at, &need, FOLD_WORDS, &[], 2)
                && !(page.bag_in(hit.at, &[], FOLD_WORDS, &[], 2)
                    && page.bag(&need, FOLD_WORDS, &[], 2).is_some())
            {
                return None;
            }
            Some(hit.get(1)?.eq_ignore_ascii_case("upper"))
        }
        None => None,
    };
    // The reply: one total per name, in the reply unit.
    let asked = [
        "total", "integer", "whole", "amount", "sum", "combined", "accepted", "kept",
    ];
    page.bag(
        &["json", "object|dictionary|mapping|map"],
        &[ASKING, &asked[..]].concat(),
        &target_names,
        2,
    )?;
    // The task may be stated with the marker's own word in it.
    let low = marker.as_deref().map(str::to_ascii_lowercase);
    let marked: Vec<&str> = low.iter().flat_map(|m| m.split(' ')).collect();
    // A denial belongs there only right before that word.
    if let Some(low) = &low {
        page.take_literal(&format!("not {low}"));
    }
    let task = [
        "want",
        "one",
        "per",
        "count",
        "only",
        "that",
        "were",
        "was",
        "accept",
        "kept",
        "actually",
        "how",
        "much",
        "many",
        "weight",
        "amount",
        "need",
        "work",
        "out",
        "find",
        "taken",
        "received",
        "took",
        "got",
        "arrived",
        "delivered",
        "bottle",
        "line",
        "row",
    ];
    page.bag(&["total|sum|tally|add"], &task, &marked, 3);
    let summing = sentences.iter().any(|s| {
        re!(r"(?i)\b(?:totals?|sums?|add(?:s|ed)? up|tally|altogether|combined|overall)\b")
            .is_match(s)
    });
    (summing && page.settled()).then_some(Rules {
        factors,
        target,
        marker,
        fold,
        any_case,
    })
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let delimiter = delimiter(&doc.rows)?;
    let mut markers: Vec<&str> = Vec::new();
    for row in &doc.rows {
        if let Some(flag) = fields(row, delimiter).get(2) {
            if !markers.contains(flag) {
                markers.push(flag);
            }
        }
    }
    let r = read_rules(doc, &markers)?;
    // Amounts carry four decimals and so do factors, so sums are in 10^-8.
    const UNIT: i128 = 100_000_000;
    let mut totals: Vec<(String, i128)> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for row in &doc.rows {
        let cells = fields(row, delimiter);
        let (name, amount) = (cells.first()?, cells.get(1)?);
        let folded = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if folded.is_empty()
            || !folded
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b'-')
        {
            return None;
        }
        let key = match r.fold {
            Some(true) => folded.to_ascii_uppercase(),
            Some(false) => folded.to_ascii_lowercase(),
            // Without a folding rule, names must already agree exactly.
            None if folded == *name => folded,
            None => return None,
        };
        let w = re!(r"^(\d+(?:\.\d+)?) ?([A-Za-z]+)$").captures(amount)?;
        let unit = w.get(2)?.as_str();
        let same = |known: &str| {
            if r.any_case {
                known.eq_ignore_ascii_case(unit)
            } else {
                known == unit
            }
        };
        let factor = if same(&r.target) {
            10_000
        } else {
            r.factors.iter().find(|(u, _)| same(u)).map(|(_, f)| *f)?
        };
        let amount = scaled(w.get(1)?.as_str(), 4)?.checked_mul(factor)?;
        match cells.get(2) {
            None => match totals.iter_mut().find(|(k, _)| *k == key) {
                Some((_, sum)) => *sum = sum.checked_add(amount)?,
                None => totals.push((key, amount)),
            },
            Some(flag) if Some(*flag) == r.marker.as_deref() => skipped.push(key),
            Some(_) => return None,
        }
    }
    // An item seen only on skipped lines could be listed as zero or left out.
    if skipped.iter().any(|k| !totals.iter().any(|(t, _)| t == k)) {
        return None;
    }
    if r.fold.is_none() {
        let clash = totals.iter().enumerate().any(|(i, (a, _))| {
            totals
                .iter()
                .skip(i + 1)
                .any(|(b, _)| a.eq_ignore_ascii_case(b))
        });
        if clash {
            return None;
        }
    }
    let mut out = serde_json::Map::new();
    for (key, sum) in totals {
        if sum % UNIT != 0 {
            return None;
        }
        out.insert(
            key,
            serde_json::Value::from(i64::try_from(sum / UNIT).ok()?),
        );
    }
    if out.is_empty() {
        return None;
    }
    serde_json::to_string(&out).ok()
}
