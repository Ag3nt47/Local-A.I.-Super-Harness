//! Totals of accepted amounts per item, with names folded together and
//! every amount converted to one stated unit.

use super::{fields, scaled, Doc};

/// Unit names as written in prose, with the symbol used on the rows.
pub(super) const UNITS: &[(&str, &str)] = &[
    ("millimetres", "mm"),
    ("millimeters", "mm"),
    ("millimetre", "mm"),
    ("millimeter", "mm"),
    ("kilometres", "km"),
    ("kilometers", "km"),
    ("kilometre", "km"),
    ("kilometer", "km"),
    ("metre", "m"),
    ("meter", "m"),
    ("centimetre", "cm"),
    ("centimeter", "cm"),
    ("yards", "yd"),
    ("yard", "yd"),
    ("foot", "ft"),
    ("inch", "in"),
    ("miles", "mi"),
    ("mile", "mi"),
    ("tonne", "t"),
    ("tons", "t"),
    ("stone", "st"),
    ("quart", "qt"),
    ("cups", "cup"),
    ("decilitres", "dl"),
    ("deciliters", "dl"),
    ("grams", "g"),
    ("gram", "g"),
    ("g", "g"),
    ("kilograms", "kg"),
    ("kilogram", "kg"),
    ("kilos", "kg"),
    ("kilo", "kg"),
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
pub(super) fn symbol(word: &str) -> String {
    let word = word.to_ascii_lowercase();
    UNITS
        .iter()
        .find(|(name, _)| *name == word)
        .map_or(word.clone(), |(_, s)| (*s).to_string())
}

/// The one delimiter that cuts every row into two or three fields.
fn delimiter(rows: &[&str]) -> Option<char> {
    let mut fitting = [';', '|', '\t', ',', '/', ':'].into_iter().filter(|d| {
        rows.iter()
            .all(|row| matches!(row.split(*d).count(), 2 | 3))
    });
    let found = fitting.next()?;
    fitting.next().is_none().then_some(found)
}

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.first().is_some_and(|row| {
        row.bytes().any(|b| b.is_ascii_digit())
            && re!(r"[;|,/:\t] *\d+(?:\.\d+)? ?[A-Za-z]+ *(?:[;|,/:\t]|$)").is_match(row)
    })
}

pub(super) struct Rules {
    /// Unit as written and its worth in the reply unit, in 10^-4.
    pub(super) factors: Vec<(String, i128)>,
    pub(super) target: String,
    pub(super) marker: Option<String>,
    /// Whether names are folded together, and into upper case.
    pub(super) fold: Option<bool>,
    pub(super) any_case: bool,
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
    let r = super::weights_roles::read_rules(doc, &markers, delimiter)?;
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
    let mut out = crate::harness::ordered::Object::new();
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
    Some(out.to_string())
}
