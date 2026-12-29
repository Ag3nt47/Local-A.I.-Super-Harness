//! Totals of accepted weights per item, with names folded together and
//! every weight converted to one stated unit.

use super::{fields, label, list_items, request, scaled, set, Doc};

/// Unit names as written in prose, with the symbol used on the rows.
const UNITS: [(&str, &str); 14] = [
    ("grams", "g"),
    ("g", "g"),
    ("kilograms", "kg"),
    ("kg", "kg"),
    ("milligrams", "mg"),
    ("mg", "mg"),
    ("ounces", "oz"),
    ("oz", "oz"),
    ("pounds", "lb"),
    ("lb", "lb"),
    ("millilitres", "ml"),
    ("milliliters", "ml"),
    ("litres", "l"),
    ("liters", "l"),
];

#[derive(Default)]
struct Rules<'a> {
    nouns: Vec<&'a str>,
    intro: bool,
    delimiter: Option<char>,
    marker: Option<&'a str>,
    upper: Option<bool>,
    any_case: bool,
    target: Option<&'a str>,
    factors: Vec<(String, i128)>,
    /// The unit the reply is asked in.
    reply: Option<&'a str>,
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    for s in doc.sentences() {
        if let Some(c) = re!(r"(?i)^(?:total|sum|add up) the (?:accepted )?(?:weights?|amounts?|quantity|quantities)(?: accepted)? (?:per|for each|of each) ([a-z]+)(?: (?:from|in|on) (?:this|the) ([a-z ]+))?$").captures(s) {
            if std::mem::replace(&mut r.intro, true) || c.get(2).is_some_and(|m| !label(m.as_str())) {
                return None;
            }
            r.nouns.push(c.get(1)?.as_str());
        } else if let Some(c) = re!(r"(?i)^each (?:line|row|entry) (?:is|reads|has|gives) ([a-z]+) (\S) (?:weight|amount|quantity)(?:(?:, and|,| and) (some .+))?$").captures(s) {
            let mut chars = c.get(2)?.as_str().chars();
            let delimiter = chars.next().filter(|d| matches!(d, ';' | '|' | ','))?;
            set(&mut r.delimiter, delimiter)?;
            r.nouns.push(c.get(1)?.as_str());
            if let Some(tail) = c.get(3) {
                set(&mut r.marker, marker(tail.as_str())?)?;
            }
        } else if let Some(found) = marker(s) {
            set(&mut r.marker, found)?;
        } else if let Some(c) = re!(r"(?i)^([a-z]+) names (?:differ|vary) only in (?:letter )?case and (?:stray|extra) spaces: treat them as the same ([a-z]+) and write each name in (lower|upper) case with single spaces$").captures(s) {
            r.nouns.push(c.get(1)?.as_str());
            r.nouns.push(c.get(2)?.as_str());
            set(&mut r.upper, c.get(3)?.as_str().eq_ignore_ascii_case("upper"))?;
        } else if re!(r"(?i)^units (?:may|can|might) (?:be|appear|be written) in any (?:letter )?case$").is_match(s) {
            r.any_case = true;
        } else if let Some(c) = re!(r"(?i)^convert (?:everything|all weights|every weight|each weight|all of them) (?:to|into) ([a-z]+) using (.+)$").captures(s) {
            set(&mut r.target, c.get(1)?.as_str())?;
            for part in list_items(c.get(2)?.as_str()) {
                let f = re!(r"^1 ([A-Za-z]+) = (\d+(?:\.\d+)?) ([A-Za-z]+)$").captures(part)?;
                // Every factor must lead straight to the target unit.
                let to = symbol(f.get(3)?.as_str());
                if to.is_none() || to != symbol(r.target?) {
                    return None;
                }
                let from = f.get(1)?.as_str().to_string();
                let factor = scaled(f.get(2)?.as_str(), 4)?;
                if factor == 0 || r.factors.iter().any(|(u, _)| u.eq_ignore_ascii_case(&from)) {
                    return None;
                }
                r.factors.push((from, factor));
            }
        } else {
            let c = re!(r"(?i)^a json object mapping (?:each )?([a-z]+)(?: names?)? to (?:its |the )?total ([a-z]+)(?: as whole numbers| as integers)?$").captures(request(s)?)?;
            r.nouns.push(c.get(1)?.as_str());
            set(&mut r.reply, c.get(2)?.as_str())?;
        }
    }
    Some(r)
}

/// The word that marks a line to be skipped, from the sentence that says so.
fn marker(sentence: &str) -> Option<&str> {
    let c = re!(r"(?i)^some (?:lines|rows|entries) (?:carry|have|end with|include) a third field ([A-Za-z]+) - (?:skip|ignore|drop|leave out) those (?:lines|rows|entries)(?: entirely| completely)?$").captures(sentence)?;
    Some(c.get(1)?.as_str())
}

fn symbol(word: &str) -> Option<&'static str> {
    let word = word.to_ascii_lowercase();
    UNITS
        .iter()
        .find(|(name, _)| *name == word)
        .map(|(_, s)| *s)
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let (delimiter, target) = (r.delimiter?, symbol(r.target?)?);
    let one_noun = r
        .nouns
        .iter()
        .all(|n| r.nouns.first().is_some_and(|f| f.eq_ignore_ascii_case(n)));
    if symbol(r.reply?) != Some(target) || !r.intro || !one_noun || r.factors.is_empty() {
        return None;
    }
    // Weights carry four decimals and so do factors, so sums are in 10^-8.
    const UNIT: i128 = 100_000_000;
    let mut totals: Vec<(String, i128)> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for row in &doc.rows {
        let cells = fields(row, delimiter);
        let (name, weight) = (cells.first()?, cells.get(1)?);
        let folded = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if folded.is_empty()
            || !folded
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b'-')
        {
            return None;
        }
        let key = match r.upper {
            Some(true) => folded.to_ascii_uppercase(),
            Some(false) => folded.to_ascii_lowercase(),
            // Without a folding rule, names must already agree exactly.
            None if folded == *name => folded,
            None => return None,
        };
        let w = re!(r"^(\d+(?:\.\d+)?) ?([A-Za-z]+)$").captures(weight)?;
        let unit = w.get(2)?.as_str();
        let same = |known: &str| {
            if r.any_case {
                known.eq_ignore_ascii_case(unit)
            } else {
                known == unit
            }
        };
        let factor = if same(target) {
            10_000
        } else {
            r.factors.iter().find(|(u, _)| same(u)).map(|(_, f)| *f)?
        };
        let amount = scaled(w.get(1)?.as_str(), 4)?.checked_mul(factor)?;
        match cells.get(2..)? {
            [] => match totals.iter_mut().find(|(k, _)| *k == key) {
                Some((_, sum)) => *sum = sum.checked_add(amount)?,
                None => totals.push((key, amount)),
            },
            [flag] if Some(*flag) == r.marker => skipped.push(key),
            _ => return None,
        }
    }
    // An item seen only on skipped lines could be listed as zero or left out.
    if skipped.iter().any(|k| !totals.iter().any(|(t, _)| t == k)) {
        return None;
    }
    if r.upper.is_none() {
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
    serde_json::to_string(&out).ok()
}
