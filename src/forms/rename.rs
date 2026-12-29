//! File names rewritten by a numbered list of stated steps.

use super::{label, request, set, split_sentences, Date, Doc};

/// One date layout: its three parts in order and the two separators.
#[derive(Clone, Copy)]
struct Layout {
    parts: [u8; 3],
    gaps: [Option<u8>; 2],
}

impl Layout {
    fn read(text: &str) -> Option<Self> {
        let c =
            re!(r"(?i)^(DD|MM|YYYY)([-/._]?)(DD|MM|YYYY)([-/._]?)(DD|MM|YYYY)$").captures(text)?;
        let part = |i: usize| {
            c.get(i)
                .map(|m| m.as_str().as_bytes().first().map(u8::to_ascii_uppercase))?
        };
        let gap = |i: usize| c.get(i).and_then(|m| m.as_str().bytes().next());
        let parts = [part(1)?, part(3)?, part(5)?];
        let distinct = b"DMY".iter().all(|p| parts.contains(p));
        distinct.then_some(Self {
            parts,
            gaps: [gap(2), gap(4)],
        })
    }

    /// Reads a date off the front of a name; returns it with the remainder.
    fn take(self, name: &str) -> Option<(Date, &str)> {
        let (mut at, mut year, mut month, mut day) = (0, 0, 0, 0);
        for (i, part) in self.parts.iter().enumerate() {
            let width = if *part == b'Y' { 4 } else { 2 };
            let digits = name.get(at..at + width)?;
            if !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let value: i64 = digits.parse().ok()?;
            match part {
                b'Y' => year = value,
                b'M' => month = value,
                _ => day = value,
            }
            at += width;
            if let Some(Some(gap)) = self.gaps.get(i) {
                if name.as_bytes().get(at) != Some(gap) {
                    return None;
                }
                at += 1;
            }
        }
        Some((Date::new(year, month, day)?, name.get(at..)?))
    }

    fn write(self, date: Date) -> String {
        let mut out = String::new();
        for (i, part) in self.parts.iter().enumerate() {
            match part {
                b'Y' => out.push_str(&format!("{:04}", date.year)),
                b'M' => out.push_str(&format!("{:02}", date.month)),
                _ => out.push_str(&format!("{:02}", date.day)),
            }
            if let Some(Some(gap)) = self.gaps.get(i) {
                out.push(char::from(*gap));
            }
        }
        out
    }
}

#[derive(Default)]
struct Rules<'a> {
    intro: bool,
    /// Step numbers at which each kind of step was given.
    date: Option<(usize, Layout, Layout)>,
    marker: Option<usize>,
    lower: Option<usize>,
    swap: Option<(usize, Vec<u8>, u8)>,
    join: Option<(usize, u8)>,
    example: Option<(&'a str, &'a str)>,
    /// None keeps the given order; otherwise whether the newest comes first.
    order: Option<Option<bool>>,
}

fn mark(word: &str) -> Option<u8> {
    match word.to_ascii_lowercase().as_str() {
        "space" => Some(b' '),
        "underscore" => Some(b'_'),
        "hyphen" | "dash" => Some(b'-'),
        _ => None,
    }
}

fn read_step<'a>(r: &mut Rules<'a>, number: usize, text: &'a str) -> Option<()> {
    let text = text.trim_end_matches('.');
    if let Some(c) = re!(r"(?i)^(?:the|each|every) (?:file ?)?name (?:starts|begins|opens) with a date (?:written|formatted|given)(?: as| in the form)? ([DMY./_-]+)\. (?:rewrite|change|convert|write) it (?:as|to|into) ([DMY./_-]+)$").captures(text) {
        let (from, to) = (Layout::read(c.get(1)?.as_str())?, Layout::read(c.get(2)?.as_str())?);
        // A slash cannot appear in a file name.
        if to.gaps.contains(&Some(b'/')) {
            return None;
        }
        set(&mut r.date, (number, from, to))
    } else if re!(r"(?i)^(?:remove|delete|strip|drop) any copy marker - a number in (?:parentheses|round brackets|brackets) such as \(\d+\) - (?:together|along) with the space (?:in front of|before) it$").is_match(text) {
        set(&mut r.marker, number)
    } else if re!(r"(?i)^(?:lowercase everything|make everything lower ?case|convert everything to lower ?case|put everything in lower ?case), including the extension$").is_match(text) {
        set(&mut r.lower, number)
    } else if let Some(c) = re!(r"(?i)^in the part between the date and the extension, (?:turn|change|replace|convert) (?:every|each|any) ([a-z]+)(?: or ([a-z]+))? (?:into|with|to) an? ([a-z]+)$").captures(text) {
        let mut from = vec![mark(c.get(1)?.as_str())?];
        if let Some(second) = c.get(2) {
            from.push(mark(second.as_str())?);
        }
        let to = mark(c.get(3)?.as_str())?;
        if to == b' ' || from.contains(&to) || from.first() == from.get(1) {
            return None;
        }
        set(&mut r.swap, (number, from, to))
    } else if let Some(c) = re!(r"(?i)^(?:join|connect|link) the date (?:and|to) the rest with (?:a single|one|a) ([a-z]+)$").captures(text) {
        set(&mut r.join, (number, mark(c.get(1)?.as_str()).filter(|m| *m != b' ')?))
    } else {
        None
    }
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    let mut steps = 0;
    for line in doc.prose.iter().flatten() {
        if let Some(c) = re!(r"^(\d{1,2})[.)] (.+)$").captures(line) {
            steps += 1;
            if c.get(1)?.as_str().parse::<usize>().ok()? != steps {
                return None;
            }
            read_step(&mut r, steps, c.get(2)?.as_str())?;
            continue;
        }
        if let Some(c) = re!(r"(?i)^(?:example|for example): (.+) becomes (.+)$").captures(line) {
            set(&mut r.example, (c.get(1)?.as_str(), c.get(2)?.as_str()))?;
            continue;
        }
        let mut sentences = Vec::new();
        split_sentences(line, &mut sentences);
        for s in sentences {
            if let Some(c) =
                re!(r"(?i)^rename these (?:[a-z]+ )?files(?: for ([a-z ]+))?$").captures(s)
            {
                let named = c.get(1).is_none_or(|m| label(m.as_str()));
                if std::mem::replace(&mut r.intro, true) || !named {
                    return None;
                }
            } else if re!(r"(?i)^for (?:each|every) file$").is_match(s) {
            } else {
                let c = re!(r"(?i)^a json array of the new names,? (?:(?:ordered|sorted) from the (oldest|newest) date to the (oldest|newest)|(in the order given|in the original order|in the same order))$").captures(request(s)?)?;
                let order = match (c.get(1), c.get(2)) {
                    (Some(a), Some(b)) => {
                        let newest_first = a.as_str().eq_ignore_ascii_case("newest");
                        if newest_first == b.as_str().eq_ignore_ascii_case("newest") {
                            return None;
                        }
                        Some(newest_first)
                    }
                    _ => None,
                };
                set(&mut r.order, order)?;
            }
        }
    }
    Some(r)
}

/// Applies the steps to one name; returns its date and the new name.
fn apply(r: &Rules, name: &str) -> Option<(Date, String)> {
    let (_, from, to) = r.date?;
    let (date, rest) = from.take(name)?;
    let rest = rest.strip_prefix(' ')?;
    let (stem, extension) = rest.rsplit_once('.')?;
    let plain = |s: &str, extra: &[u8]| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
    };
    if !plain(extension, b"") || extension.len() > 8 || !plain(stem, b" _-()") {
        return None;
    }
    let mut stem = stem.to_string();
    if r.marker.is_some() {
        stem = re!(r" \(\d+\)").replace_all(&stem, "").into_owned();
        // A bracket that is not a copy marker has no stated treatment.
        if stem.contains(['(', ')']) {
            return None;
        }
    }
    let edge = |b: Option<u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric() && b != b')');
    if edge(stem.bytes().next()) || edge(stem.bytes().last()) {
        return None;
    }
    let mut extension = extension.to_string();
    if r.lower.is_some() {
        stem.make_ascii_lowercase();
        extension.make_ascii_lowercase();
    }
    if let Some((_, from, to)) = &r.swap {
        stem = stem
            .bytes()
            .map(|b| char::from(if from.contains(&b) { *to } else { b }))
            .collect();
    }
    let (_, join) = r.join?;
    Some((
        date,
        format!(
            "{}{}{}.{}",
            to.write(date),
            char::from(join),
            stem,
            extension
        ),
    ))
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let order = r.order?;
    let ((dated, _, _), (joined, _)) = (r.date?, r.join?);
    if !r.intro || dated > joined {
        return None;
    }
    // The steps are applied in one fixed order, so they must be listed in
    // an order that gives the same result.
    if let Some((swapped, _, _)) = &r.swap {
        if r.marker.is_some_and(|m| m > *swapped) || *swapped > joined {
            return None;
        }
    }
    if let Some((before, after)) = r.example {
        if apply(&r, before)?.1 != after {
            return None;
        }
    }
    let mut names: Vec<(Date, String)> = doc
        .rows
        .iter()
        .map(|row| apply(&r, row))
        .collect::<Option<_>>()?;
    for (i, (_, name)) in names.iter().enumerate() {
        if names.iter().skip(i + 1).any(|(_, other)| other == name) {
            return None;
        }
    }
    if let Some(newest_first) = order {
        names.sort_by_key(|(date, _)| *date);
        if names
            .windows(2)
            .any(|pair| matches!(pair, [a, b] if a.0 == b.0))
        {
            return None;
        }
        if newest_first {
            names.reverse();
        }
    }
    let names: Vec<String> = names.into_iter().map(|(_, name)| name).collect();
    serde_json::to_string(&names).ok()
}
