//! File names rewritten by a numbered list of stated steps.

use super::{Date, Doc};

/// One date layout: its three parts in order and the two separators.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Layout {
    parts: [u8; 3],
    pub(super) gaps: [Option<u8>; 2],
}

/// A numbered tag: what stands before its digits and what after.
#[derive(Clone, PartialEq)]
pub(super) struct Tag {
    pub(super) open: String,
    pub(super) close: String,
}

impl Tag {
    /// The name without any such tag or the space before it. A tag ends
    /// at a space or at the end of the name.
    pub(super) fn strip(&self, stem: &str) -> String {
        let lead = format!(" {}", self.open);
        let mut out = String::new();
        let mut rest = stem;
        while let Some(at) = rest.find(&lead) {
            let after = rest.get(at + lead.len()..).unwrap_or("");
            let digits = after.bytes().take_while(u8::is_ascii_digit).count();
            let tail = after.get(digits..).unwrap_or("");
            let closed = tail.strip_prefix(self.close.as_str());
            match closed {
                Some(left) if digits > 0 && (left.is_empty() || left.starts_with(' ')) => {
                    out.push_str(rest.get(..at).unwrap_or(""));
                    rest = left;
                }
                _ => {
                    out.push_str(rest.get(..at + lead.len()).unwrap_or(""));
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }
}

impl Layout {
    pub(super) fn read(text: &str) -> Option<Self> {
        let c = re!(r"^(DD|MM|YYYY|Mon)([-/._ ]?)(DD|MM|YYYY|Mon)([-/._ ]?)(DD|MM|YYYY|Mon)$")
            .captures(text)?;
        // A month given by its three-letter name is part `N`.
        let part = |i: usize| {
            c.get(i).and_then(|m| match m.as_str() {
                "Mon" => Some(b'N'),
                other => other.bytes().next(),
            })
        };
        let gap = |i: usize| c.get(i).and_then(|m| m.as_str().bytes().next());
        let parts = [part(1)?, part(3)?, part(5)?];
        let distinct = parts.contains(&b'D')
            && parts.contains(&b'Y')
            && parts.iter().filter(|p| **p == b'M' || **p == b'N').count() == 1;
        distinct.then_some(Self {
            parts,
            gaps: [gap(2), gap(4)],
        })
    }

    /// Reads a date off the front of a name; returns it with the remainder.
    pub(super) fn take(self, name: &str) -> Option<(Date, &str)> {
        let (mut at, mut year, mut month, mut day) = (0, 0, 0, 0);
        for (i, part) in self.parts.iter().enumerate() {
            let width = match part {
                b'Y' => 4,
                b'N' => 3,
                _ => 2,
            };
            let digits = name.get(at..at + width)?;
            let value: i64 = if *part == b'N' {
                let found = super::MONTHS.iter().position(|m| {
                    m.get(..3)
                        .is_some_and(|short| short.eq_ignore_ascii_case(digits))
                })?;
                i64::try_from(found + 1).ok()?
            } else {
                if !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                digits.parse().ok()?
            };
            match part {
                b'Y' => year = value,
                b'M' | b'N' => month = value,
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

    pub(super) fn write(self, date: Date) -> String {
        let mut out = String::new();
        for (i, part) in self.parts.iter().enumerate() {
            match part {
                b'Y' => out.push_str(&format!("{:04}", date.year)),
                b'M' => out.push_str(&format!("{:02}", date.month)),
                b'N' => {
                    let name = usize::try_from(date.month - 1)
                        .ok()
                        .and_then(|at| super::MONTHS.get(at))
                        .and_then(|m| m.get(..3))
                        .unwrap_or("");
                    out.push_str(name);
                }
                _ => out.push_str(&format!("{:02}", date.day)),
            }
            if let Some(Some(gap)) = self.gaps.get(i) {
                out.push(char::from(*gap));
            }
        }
        out
    }
}

pub(super) struct Rules {
    /// The layout the names start with and the one they are to have.
    pub(super) date: (Layout, Layout),
    pub(super) marker: Option<Tag>,
    pub(super) upper: Option<bool>,
    /// The characters that give way and the one that takes their place.
    pub(super) swap: Option<(Vec<u8>, u8)>,
    pub(super) join: String,
    /// None keeps the given order; otherwise whether the newest comes first.
    pub(super) newest_first: Option<bool>,
}

/// Applies the steps to one name; returns its date and the new name.
pub(super) fn apply(r: &Rules, name: &str) -> Option<(Date, String)> {
    let (from, to) = r.date;
    let (date, rest) = from.take(name)?;
    let rest = rest.strip_prefix(' ')?;
    let (stem, extension) = rest.rsplit_once('.')?;
    let plain = |s: &str, extra: &[u8]| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
    };
    if !plain(extension, b"") || extension.len() > 8 || !plain(stem, b" _-()[]{}<>.#") {
        return None;
    }
    let mut stem = stem.to_string();
    if let Some(tag) = &r.marker {
        stem = tag.strip(&stem);
    }
    // A bracket that is not a removed marker has no stated treatment.
    if stem.contains(['(', ')', '[', ']', '{', '}', '<', '>', '#']) {
        return None;
    }
    let edge = |b: Option<u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
    if edge(stem.bytes().next()) || edge(stem.bytes().last()) || stem.contains("  ") {
        return None;
    }
    let mut extension = extension.to_string();
    match r.upper {
        Some(true) => {
            stem.make_ascii_uppercase();
            extension.make_ascii_uppercase();
        }
        Some(false) => {
            stem.make_ascii_lowercase();
            extension.make_ascii_lowercase();
        }
        None => {}
    }
    if let Some((from, to)) = &r.swap {
        stem = stem
            .bytes()
            .map(|b| char::from(if from.contains(&b) { *to } else { b }))
            .collect();
    }
    let join = &r.join;
    Some((date, format!("{}{join}{stem}.{extension}", to.write(date))))
}

pub(super) fn fits(doc: &Doc) -> bool {
    let mut lines = doc.prose.iter().flatten();
    lines.any(|line| line.contains("YYYY"))
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = super::rename_roles::read_rules(doc)?;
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
    if let Some(newest_first) = r.newest_first {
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
