//! File names rewritten by a numbered list of stated steps.

use super::read::Page;
use super::vocab_log::rename::{CASE_WORDS, JOIN_WORDS, MARKER_WORDS};
use super::{split_sentences, Date, Doc, ASKING};

/// One date layout: its three parts in order and the two separators.
#[derive(Clone, Copy)]
struct Layout {
    parts: [u8; 3],
    gaps: [Option<u8>; 2],
}

impl Layout {
    fn read(text: &str) -> Option<Self> {
        let c =
            re!(r"^(DD|MM|YYYY)([-/._ ]?)(DD|MM|YYYY)([-/._ ]?)(DD|MM|YYYY)$").captures(text)?;
        let part = |i: usize| c.get(i).and_then(|m| m.as_str().bytes().next());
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

/// What one numbered step does.
enum Step {
    Date(Layout, Layout),
    /// The opening bracket of a numbered marker that is removed.
    Marker(u8),
    /// Whether everything goes to upper case rather than lower.
    Case(bool),
    /// Characters replaced in the middle part, what replaces them, and
    /// whether the step says it is the middle part only.
    Swap(Vec<u8>, u8, bool),
    Join(String),
}

#[derive(Default)]
struct Rules<'a> {
    /// Each kind of step with the number it was given at.
    date: Option<(usize, Layout, Layout)>,
    marker: Option<(usize, u8)>,
    case: Option<bool>,
    swap: Option<(usize, Vec<u8>, u8)>,
    join: Option<(usize, String)>,
    example: Option<(&'a str, &'a str)>,
    /// None keeps the given order; otherwise whether the newest comes first.
    newest_first: Option<bool>,
}

/// One punctuation mark as a capture group, by name.
macro_rules! mark {
    () => {
        r"(space|underscore|hyphen|dash|dot|period|full stop|plus sign|comma)"
    };
}

/// How many of a mark, as a capture group that may be empty.
macro_rules! times {
    () => {
        r"((?:a single|a|an|one|exactly one|two|a double|double|three|a triple|triple) )?"
    };
}

fn mark(word: &str) -> Option<u8> {
    match word.to_ascii_lowercase().as_str() {
        "space" => Some(b' '),
        "underscore" => Some(b'_'),
        "hyphen" | "dash" => Some(b'-'),
        "dot" | "period" | "full stop" => Some(b'.'),
        "plus sign" => Some(b'+'),
        "comma" => Some(b','),
        _ => None,
    }
}

fn times(word: Option<&str>) -> usize {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("two" | "a double" | "double") => 2,
        Some("three" | "a triple" | "triple") => 3,
        _ => 1,
    }
}

fn read_step(whole: &str) -> Option<Step> {
    // Where a swap applies may be said anywhere in its step; it is lifted
    // out so that the rest reads the same wherever it stood.
    let scope = re!(r"(?i)\b(?:in|within|inside|for|throughout|across) the (?:part|bit|section|portion|text|title|rest|remainder|middle|stem|name|body|words)(?: of the name)?,? ?\(?(?:that is,? |i\.e\.,? |- )?(?:which is |that lies |lying |sitting |everything |the text |the part )*(?:between the date and the extension|after the date and before the extension|before the extension and after the date)\)?,?|(?i)\b(?:(?:that|which) (?:are|is|lie|lies|sit|sits|come|comes) |lying |sitting |found |appearing )?between the date and the extension\b,?").find(whole);
    let lifted = scope.map(|m| {
        let (before, after) = (whole.get(..m.start())?, whole.get(m.end()..)?);
        Some(format!("{} {}", before.trim_end(), after.trim_start()))
    });
    let lifted = match lifted {
        Some(text) => Some(text?),
        None => None,
    };
    let text = lifted.as_deref().map_or(whole, str::trim);
    let scoped = scope.is_some();
    let mut sentences = Vec::new();
    split_sentences(text, &mut sentences);
    // Words that would turn a step into keeping or moving something.
    const KEEPING: &[&str] = &[
        "kept",
        "keep",
        "keeps",
        "stay",
        "stays",
        "remain",
        "remains",
        "retain",
        "retained",
        "moved",
        "move",
        "moves",
        "untouched",
        "unchanged",
        "preserved",
        "preserve",
    ];
    let mut page = Page::new(&sentences, Vec::new(), KEEPING);
    let layouts = page.all(re!(r"\b(?:DD|MM|YYYY)(?:[-/._ ]?(?:DD|MM|YYYY)){2}\b"));
    if let [from, to] = layouts.as_slice() {
        page.all(re!(r"(?i)\binstead\b"));
        let (from, to) = (Layout::read(from.get(0)?)?, Layout::read(to.get(0)?)?);
        // A slash or a space cannot separate the parts of the new name.
        let dated = text.to_ascii_lowercase().contains("date");
        let usable = !to.gaps.contains(&Some(b'/')) && !to.gaps.contains(&Some(b' '));
        return (dated && usable && page.settled_fully()).then_some(Step::Date(from, to));
    }
    if !layouts.is_empty() {
        return None;
    }
    if let Some(hit) = page.take(re!(r"(?i)\b(lower|upper)[- ]?case[ds]?\b")) {
        let upper = hit.get(1)?.eq_ignore_ascii_case("upper");
        let read = page.bag_in(hit.at, &[], CASE_WORDS, &[], 0) || page.settled_fully();
        return (read && page.settled_fully()).then_some(Step::Case(upper));
    }
    if let Some(hit) = page.take(re!(concat!(
        r"(?i)\b(?:join|connect|link|glue|attach|separate|combine|stitch)\w* the date (?:and|to|from|with) the (?:rest|title|remainder|name|other part|remaining part)(?: of the name)? (?:with|by|using|via) ",
        times!(),
        mark!(),
        r"s?\b"
    )))
    .or_else(|| {
        page.take(re!(concat!(
            r"(?i)\b(?:put|place|insert|use|leave|add|set|write) ",
            times!(),
            mark!(),
            r"s? between the date and the (?:rest|title|remainder|name|remaining part)(?: of the name)?\b"
        )))
    })
    .or_else(|| {
        page.take(re!(concat!(
            r"(?i)\bthe date and the (?:rest|title|remainder|name) (?:are|is|should be|must be|get) (?:joined|separated|linked|connected) (?:by|with) ",
            times!(),
            mark!(),
            r"s?\b"
        )))
    }) {
        let glyph = mark(hit.get(2)?).filter(|m| *m != b' ')?;
        let joiner = String::from(char::from(glyph)).repeat(times(hit.get(1)));
        return page.settled_fully().then_some(Step::Join(joiner));
    }
    if let Some(hit) = page.take(re!(concat!(
        r"(?i)\b(?:turn|change|replace|convert|swap|substitute|make|switch) (?:(?:every|each|any|all) )?",
        mark!(),
        r"s?(?:(?:,| or| and|, and|, or|,? as well as) (?:(?:every|each|any|all) )?",
        mark!(),
        r"s?)?(?:(?:,| or| and|, and|, or) (?:(?:every|each|any|all) )?",
        mark!(),
        r"s?)? (?:into|with|to|for|by) (?:an? |one |a single )?",
        mark!(),
        r"s?\b"
    )))
    .or_else(|| {
        // The same said of the marks rather than to the reader.
        page.take(re!(concat!(
            r"(?i)\b(?:(?:every|each|any|all) )?",
            mark!(),
            r"s?(?:(?:,| or| and|, and|, or|,? as well as) (?:(?:every|each|any|all) )?",
            mark!(),
            r"s?)?(?:(?:,| or| and|, and|, or) (?:(?:every|each|any|all) )?",
            mark!(),
            r"s?)? (?:(?:is|are|gets?|should be|must be|is to be|are to be) (?:replaced|turned|changed|converted|swapped|substituted|switched|exchanged) (?:into|with|to|for|by)|becomes?|turns? into) (?:an? |one |a single )?",
            mark!(),
            r"s?\b"
        )))
    }) {
        let mut from = Vec::new();
        for group in 1..=3 {
            if let Some(word) = hit.get(group) {
                let glyph = mark(word)?;
                if from.contains(&glyph) {
                    return None;
                }
                from.push(glyph);
            }
        }
        // A dangling "or" or a second mark says more was meant.
        let before = page.text(hit.at).get(..hit.start())?.trim_end().to_ascii_lowercase();
        if before.ends_with(" or") || before.ends_with(" and") {
            return None;
        }
        if !page.find(re!(concat!(r"(?i)\b", mark!(), r"s?\b"))).is_empty() {
            return None;
        }
        let to = mark(hit.get(4)?)?;
        if to == b' ' || from.contains(&to) || from.contains(&b'.') {
            return None;
        }
        return page.settled_fully().then_some(Step::Swap(from, to, scoped));
    }
    let marks = page.find(re!(concat!(r"(?i)\b", times!(), mark!(), r"s?\b")));
    if let [only] = marks.as_slice() {
        let need = [
            "join|joined|joining|between|separate|separated|link|linked|connect|connected|joins",
            "date",
        ];
        if !scoped && page.bag_fits_after(only, &need, JOIN_WORDS) {
            let glyph = mark(only.get(2)?).filter(|m| *m != b' ')?;
            let joiner = String::from(char::from(glyph)).repeat(times(only.get(1)));
            return page.settled_fully().then_some(Step::Join(joiner));
        }
    }
    let open = page
        .take(re!(r"[(\[{<]\d+[)\]}>]"))
        .and_then(|hit| hit.get(0))
        .and_then(|shown| {
            let (first, last) = (shown.bytes().next()?, shown.bytes().last()?);
            let closes = match first {
                b'(' => b')',
                b'[' => b']',
                b'{' => b'}',
                _ => b'>',
            };
            (last == closes).then_some(first)
        });
    let named = page
        .take(re!(r"(?i)\b(?:in |inside |within |between )?(parentheses|round brackets|square brackets|curly braces|curly brackets|braces|angle brackets|brackets)\b"))
        .and_then(|hit| hit.get(1))
        .map(|word| match word.to_ascii_lowercase().as_str() {
            "parentheses" | "round brackets" => Some(b'('),
            "square brackets" => Some(b'['),
            "curly braces" | "curly brackets" | "braces" => Some(b'{'),
            "angle brackets" => Some(b'<'),
            _ => None,
        });
    let bracket = match (open, named) {
        (Some(shown), Some(Some(word))) if shown == word => shown,
        (Some(shown), Some(None) | None) => shown,
        (None, Some(Some(word))) => word,
        _ => return None,
    };
    // Without its space the marker would leave two spaces or none.
    page.take(re!(r"(?i),? ?\b(?:together with|along with|and|plus|as well as|including|with)(?: also)? the (?:single )?space (?:just |right |immediately |directly )?(?:in front of|before|preceding|ahead of) it\b"))?;
    let need = [
        "remove|delete|strip|drop|cut|erase|discard|lose|removed|deleted|stripped|dropped|erased|discarded|lost|goes",
    ];
    // "Take out" is a way of removing; "take" alone may be the tag's name.
    let taken = page
        .take(re!(r"(?i)\b(?:take|takes|taken) out\b"))
        .is_some();
    let need: &[&str] = if taken { &[] } else { &need };
    let read = (0..page.len()).any(|at| page.bag_in(at, need, MARKER_WORDS, &[], 3));
    (read && page.settled_fully()).then_some(Step::Marker(bracket))
}

fn read_rules<'a>(doc: &Doc<'a>) -> Option<Rules<'a>> {
    let mut r = Rules::default();
    let mut steps = 0;
    let mut sentences = Vec::new();
    for line in doc.prose.iter().flatten() {
        if let Some(c) = re!(r"^(?i:step )?(\d{1,2})[.):] (.+)$").captures(line) {
            steps += 1;
            if c.get(1)?.as_str().parse::<usize>().ok()? != steps || r.example.is_some() {
                return None;
            }
            let fresh = match read_step(c.get(2)?.as_str())? {
                Step::Date(from, to) => r.date.replace((steps, from, to)).is_none(),
                Step::Marker(open) => r.marker.replace((steps, open)).is_none(),
                Step::Case(upper) => r.case.replace(upper).is_none(),
                Step::Swap(from, to, scoped) => {
                    // Unscoped, the swap would also reach into the new date.
                    let date_safe = scoped
                        || r.date.is_some_and(|(_, _, layout)| {
                            layout.gaps.iter().flatten().all(|gap| !from.contains(gap))
                        });
                    date_safe && r.swap.replace((steps, from, to)).is_none()
                }
                Step::Join(joiner) => r.join.replace((steps, joiner)).is_none(),
            };
            if !fresh {
                return None;
            }
        } else if let Some(c) = re!(r"^(?i:example|for example|e\.g\.|for instance|so|thus)[:,]? (.+?) (?i:becomes|turns into|is renamed to|is renamed|would become|ends up as|should become|gives|->|=>) (.+?)\.?$").captures(line) {
            if r.example.replace((c.get(1)?.as_str(), c.get(2)?.as_str())).is_some() {
                return None;
            }
        } else {
            split_sentences(line, &mut sentences);
        }
    }
    // Words that would ask for something other than the list of new names.
    const OTHER: &[&str] = &[
        "old",
        "original",
        "former",
        "previous",
        "current",
        "existing",
        "pair",
        "pairs",
        "object",
        "map",
        "mapping",
        "count",
        "number",
        "total",
        "unchanged",
    ];
    let mut page = Page::new(&sentences, Vec::new(), OTHER);
    let old = |word: &str| matches!(word.to_ascii_lowercase().as_str(), "oldest" | "earliest");
    if let Some(hit) = page.take(re!(r"(?i),? ?\b(?:(?:ordered|sorted|arranged|listed|going|running) )?from (?:the )?(oldest|earliest|newest|latest|most recent)(?: date| file| one)? to (?:the )?(oldest|earliest|newest|latest|most recent)(?: date| file| one)?\b")) {
        let (first, last) = (old(hit.get(1)?), old(hit.get(2)?));
        if first == last {
            return None;
        }
        r.newest_first = Some(!first);
    } else if let Some(hit) = page.take(re!(r"(?i),? ?\b(?:(?:ordered|sorted|arranged|listed) )?(?:with )?(?:the )?(oldest|earliest|newest|latest|most recent)(?: date| file| one)? first(?:,? (?:and )?(?:the )?(oldest|earliest|newest|latest|most recent)(?: date| file| one)? last)?\b")) {
        let first = old(hit.get(1)?);
        if hit.get(2).is_some_and(|last| old(last) == first) {
            return None;
        }
        r.newest_first = Some(!first);
    } else if let Some(hit) = page.take(re!(r"(?i),? ?\b(?:(?:ordered|sorted|arranged|listed) )?(?:in|by) (ascending|chronological|increasing|descending|reverse chronological|decreasing) (?:date )?order(?: of date| by date)?\b")) {
        let way = hit.get(1)?.to_ascii_lowercase();
        r.newest_first = Some(way.starts_with("desc") || way.starts_with("rev") || way.starts_with("decr"));
    } else {
        page.take(re!(r"(?i),? ?\bin the (?:order given|original order|same order|given order|order listed|order they appear|listed order|order shown|(?:same )?order (?:in which )?(?:the |that )?(?:files|names|they|these|those)(?: are| were)? (?:listed|given|shown|appear|come|stand|written))(?: above| below)?\b"));
    }
    // A lead-in that only says to work through the steps as numbered.
    let working = [
        "apply", "follow", "do", "carry", "perform", "work", "through", "order", "turn",
        "sequence", "given", "listed", "below", "another", "by", "file", "name", "numbered",
        "shown", "written", "exactly",
    ];
    page.bag(
        &["step|rule|change|instruction|following"],
        &working,
        &[],
        0,
    );
    let asked = [
        "new",
        "renamed",
        "filename",
        "file",
        "ordered",
        "sorted",
        "date",
        "arranged",
        "list",
        "name",
        "result",
        "resulting",
        "final",
    ];
    page.bag(
        &["json", "array|list"],
        &[ASKING, &asked[..]].concat(),
        &[],
        1,
    )?;
    (steps > 0 && page.settled()).then_some(r)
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
    if !plain(extension, b"") || extension.len() > 8 || !plain(stem, b" _-()[]{}<>") {
        return None;
    }
    let mut stem = stem.to_string();
    if let Some((_, open)) = r.marker {
        let pattern = match open {
            b'(' => re!(r" \(\d+\)"),
            b'[' => re!(r" \[\d+\]"),
            b'{' => re!(r" \{\d+\}"),
            _ => re!(r" <\d+>"),
        };
        stem = pattern.replace_all(&stem, "").into_owned();
    }
    // A bracket that is not a removed marker has no stated treatment.
    if stem.contains(['(', ')', '[', ']', '{', '}', '<', '>']) {
        return None;
    }
    let edge = |b: Option<u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
    if edge(stem.bytes().next()) || edge(stem.bytes().last()) || stem.contains("  ") {
        return None;
    }
    let mut extension = extension.to_string();
    match r.case {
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
    if let Some((_, from, to)) = &r.swap {
        stem = stem
            .bytes()
            .map(|b| char::from(if from.contains(&b) { *to } else { b }))
            .collect();
    }
    let (_, join) = r.join.as_ref()?;
    Some((date, format!("{}{join}{stem}.{extension}", to.write(date))))
}

pub(super) fn fits(doc: &Doc) -> bool {
    let mut lines = doc.prose.iter().flatten();
    lines.clone().any(|line| line.contains("YYYY"))
        && lines.any(|line| {
            line.starts_with("1.") || line.starts_with("1)") || line.starts_with("Step 1")
        })
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let r = read_rules(doc)?;
    let ((dated, _, _), (joined, _)) = (r.date?, r.join.as_ref()?);
    // The steps are applied in one fixed order, so they must be listed in
    // an order that gives the same result.
    if dated > *joined {
        return None;
    }
    if let Some((swapped, _, _)) = &r.swap {
        if r.marker.is_some_and(|(m, _)| m > *swapped) || swapped > joined {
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
