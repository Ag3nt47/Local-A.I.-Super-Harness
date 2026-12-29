//! Rows of a sign-up sheet that are one person: the same email whatever
//! the capitals, or the same digits in the phone number.

use super::dedupe_rules::{mentions, often, read, Rules, Sheet};
use super::exact::whole;
use super::{json_reply, prose_of, refs, Grid, Kind, Page};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "same",
    "each",
    "every",
    "also",
    "too",
    "both",
    "either",
    "whole",
    "if",
    "when",
    "where",
    "once",
    "after",
    "other",
    "another",
    "then",
    "but",
    "while",
    "still",
    "count",
    "counts",
    "counted",
    "treat",
    "treats",
    "treated",
    "different",
    "again",
    "times",
    "more",
    "since",
    "because",
    "though",
    "although",
    "however",
    "whenever",
    "before",
    "per",
    "between",
    "yet",
    "second",
    "duplicate",
    "duplicates",
    "duplicated",
    "merge",
    "merged",
    "correct",
    "first row",
    "first line",
    "first entry",
    "first record",
    "a third",
    "missing",
    "digits",
    "case",
    "capital",
    "chain",
    "chains",
    "chained",
    "transitive",
    "punctuation",
    "punctuated",
    "insensitive",
    "insensitively",
    "spaced",
    "links",
    "tied",
    "distinct",
    "strip",
    "stripping",
    "deleted",
    "unreliable",
    "sharing",
    "direct",
];

/// Which rows are alike by email or by phone under one reading of the rules.
fn alike(grid: &Grid, sheet: &Sheet, fold: bool, digits: bool, blanks: bool) -> Vec<Vec<bool>> {
    let emails: Vec<String> = grid
        .cells(sheet.email)
        .map(|c| {
            if fold {
                c.to_ascii_lowercase()
            } else {
                c.to_string()
            }
        })
        .collect();
    let phones: Vec<String> = grid
        .cells(sheet.phone)
        .map(|c| {
            if digits {
                c.chars().filter(char::is_ascii_digit).collect()
            } else {
                c.to_string()
            }
        })
        .collect();
    let rows: Vec<(&String, &String)> = emails.iter().zip(&phones).collect();
    rows.iter()
        .map(|a| {
            rows.iter()
                .map(|b| a.0 == b.0 || a.1 == b.1 && (blanks || !a.1.is_empty()))
                .collect()
        })
        .collect()
}

/// The person of each row, by the first row of theirs, when matches carry over.
fn owners(alike: &[Vec<bool>]) -> Vec<usize> {
    let mut owner: Vec<usize> = (0..alike.len()).collect();
    for (a, row) in alike.iter().enumerate() {
        for (b, _) in row.iter().enumerate().filter(|(_, same)| **same) {
            if let (Some(&x), Some(&y)) = (owner.get(a), owner.get(b)) {
                let (keep, lose) = (x.min(y), x.max(y));
                owner
                    .iter_mut()
                    .filter(|o| **o == lose)
                    .for_each(|o| *o = keep);
            }
        }
    }
    owner
}

/// True when some person's rows hang together only through other rows.
fn chained(alike: &[Vec<bool>]) -> bool {
    let owner = owners(alike);
    alike.iter().enumerate().any(|(a, row)| {
        row.iter()
            .enumerate()
            .any(|(b, same)| !same && owner.get(a) == owner.get(b))
    })
}

/// The lowest (or highest) number of each person, in rising order.
fn people(grid: &Grid, sheet: &Sheet, alike: &[Vec<bool>], low: bool) -> Option<Vec<i128>> {
    let numbers: Vec<i128> = grid.cells(sheet.id).map(whole).collect::<Option<_>>()?;
    let owner = owners(alike);
    let mut picks: Vec<i128> = Vec::new();
    for group in 0..owner.len() {
        let members = owner
            .iter()
            .zip(&numbers)
            .filter(|(o, _)| **o == group)
            .map(|(_, n)| *n);
        picks.extend(if low { members.min() } else { members.max() });
    }
    picks.sort_unstable();
    Some(picks)
}

pub(super) fn solve(page: &Page) -> Option<String> {
    let [grid] = &page.grids[..] else { return None };
    let width = grid.head.len();
    if !(3..=6).contains(&width) || grid.rows.len() > 100 {
        return None;
    }
    let filled = |c: usize| grid.cells(c).filter(|v| !v.is_empty());
    let emails: Vec<usize> = (0..width)
        .filter(|&c| grid.cells(c).all(|v| v.contains('@') && !v.contains(' ')))
        .collect();
    let [email] = emails[..] else { return None };
    let id = 0;
    if !grid.is_whole(id) || grid.distinct(id).len() != grid.rows.len() {
        return None;
    }
    let phones: Vec<usize> = (1..width)
        .filter(|&c| {
            filled(c).count() >= 2
                && filled(c).all(|v| {
                    v.bytes().filter(u8::is_ascii_digit).count() >= 3
                        && v.bytes()
                            .all(|b| b.is_ascii_digit() || b" ().+-/".contains(&b))
                })
        })
        .collect();
    let [phone] = phones[..] else { return None };
    let names: Vec<usize> = (1..width).filter(|&c| c != email && c != phone).collect();
    if !names.iter().all(|&c| grid.is_text(c)) {
        return None;
    }
    let sheet = Sheet {
        id,
        email,
        phone,
        names,
    };
    let prose = prose_of(page)?;
    if !json_reply(&prose, true) {
        return None;
    }
    let mut rules = Rules::default();
    // "The lowest no of each person": the header, not a denial.
    if let Some("no") = grid.head.first().map(String::as_str) {
        for s in &prose.sents {
            s.takes(re!(
                r"(?-u)\bno\b(?: (?:of|for|per|in|from) (?:each|every|the|a|any)\b| per\b|$|,)"
            ));
        }
    }
    // "JO@X.com and jo@x.com are the same email": likewise.
    for s in &prose.sents {
        let shown = re!(
            r"(?-u)([A-Za-z0-9.]+@[A-Za-z0-9.]+) (?:and|is the same as|=|equals|matches) ([A-Za-z0-9.]+@[A-Za-z0-9.]+)\b"
        );
        if let Some(c) = shown.captures(&s.raw) {
            let text = |i: usize| c.get(i).map_or("", |m| m.as_str());
            let same = s.has(re!(r"(?-u)\b(?:same|match\w*|equal\w*|one)\b"))
                && !s.has(re!(r"(?-u)\b(?:not|never|\w+n't|different)\b"));
            if let (Some(all), true) = (
                c.get(0),
                same && text(1) != text(2) && text(1).eq_ignore_ascii_case(text(2)),
            ) {
                s.mark(all.start(), all.end());
                rules.fold_case = Some(true);
                s.touch(&[]);
            }
        }
    }
    // "555-0101 and 555 0101 are the same phone": the comparing shown.
    for s in &prose.sents {
        let shown = re!(
            r"(?-u)(\+?[0-9(][0-9 ().-]{4,20}[0-9]) (?:and|is the same as|=|equals|matches) (\+?[0-9(][0-9 ().-]{4,20}[0-9])\b"
        );
        for c in shown.captures_iter(&s.low) {
            let digits = |i: usize| -> String {
                c.get(i)
                    .map_or("", |m| m.as_str())
                    .chars()
                    .filter(char::is_ascii_digit)
                    .collect()
            };
            let same = s.has(re!(r"(?-u)\b(?:same|match\w*|equal\w*|one)\b"))
                && !s.has(re!(r"(?-u)\b(?:not|never|\w+n't|different)\b"));
            if let (Some(all), true) = (c.get(0), same && digits(1) == digits(2)) {
                s.mark(all.start(), all.end());
                rules.digits = Some(true);
                s.touch(&[]);
            }
        }
    }
    for s in &prose.sents {
        read(s, grid, &sheet, &mut rules)?;
        // How often people turn up is talk, not a rule.
        // "Every line is there two times" would double the list.
        if mentions(s, grid, &sheet).is_empty() && !s.has(re!(r"(?-u)\b(?:each|every|all)\b")) {
            s.takes(often());
        }
        // Matches pass along a chain: the examples in it are not rules.
        if s.has(re!(
            r"(?-u)\bsame (?:\w+ )?as\b[ -~]*\bsame (?:\w+ )?as\b|\bmatch\w* [ -~]*\bmatch\w* [ -~]*\b(?:one|same|all)\b|\bchain\w*|\btransitiv\w*|\bcarr(?:y|ies|ied) over\b|\bindirect\w*|\bin turn\b|\ball three\b|\ba third\b|\bby extension\b|\b(?:link\w*|connect\w*|join\w*|match\w*|carr\w+|pass\w*|follow\w*)(?: \w+){0,3} through\b|\bvia\b|\b(?:connect\w*|join\w*|link\w*) (?:to each other )?by (?:a |any )?(?:chain|sequence|series|string|run)\b|\bpass(?:es)? (?:along|on)\b|\bwithout sharing anything directly\b"
        )) {
            for n in &s.nums {
                if matches!(n.kind, Kind::Plain | Kind::Word | Kind::Ordinal) {
                    s.use_num(n);
                }
            }
            s.touch(&["first", "last", "next"]);
            if s.has(re!(r"(?-u)\bchain\w*|\btransitiv\w*|\bmatch\w*|\blink\w*|\bsame\b|~")) {
                s.vouch();
            }
            rules.chain = true;
        }
        let up = s.takes(re!(
            r"(?-u)\b(?:ascending|increasing|rising|(?:from )?(?:the )?(?:smallest|lowest|low|small)(?: \w+)? (?:first|(?:up )?to(?: the)? (?:largest|highest|high|biggest|greatest|big))|going up|numerical order|numeric order|sorted|in order)\b"
        )) > 0;
        let down = s.takes(re!(
            r"(?-u)\b(?:descending|decreasing|falling|reverse\w*|(?:from )?(?:the )?(?:largest|highest|biggest|high|big)(?: \w+)? (?:first|(?:down )?to(?: the)? (?:smallest|lowest|low|small|least))|going down)\b"
        )) > 0;
        // "First" and "last" pick a row only where one is spoken of: not in
        // "last year", nor in "read the rules first".
        let picks = s.has(re!(r"(?-u)\b(?:keep\w*|kept|each|every|per|give|return|report|json|list (?:the|each|every|all)|person|people|group|appear\w*)\b"));
        let place = |pattern: &crate::harness::pattern::Regex| -> bool {
            let mut found = false;
            if !picks {
                return found;
            }
            for m in pattern.find_iter(&s.low) {
                let talk =
                    re!(r"(?-u)^(?:$|,| (?:time|year|month|week|names?|thing|of all|then|and)\b)")
                        .is_match(s.after(m.end(), 8));
                if !talk && s.free(m.start(), m.end()) {
                    s.mark(m.start(), m.end());
                    found = true;
                }
            }
            found
        };
        let low = place(re!(r"(?-u)\b(?:first)\b"))
            | (s.takes(re!(
                r"(?-u)\b(?:lowest|smallest|least|minimum|min|earliest|lowest-numbered)\b"
            )) > 0);
        let high = place(re!(r"(?-u)\b(?:last|final)\b"))
            | (s.takes(re!(
                r"(?-u)\b(?:highest|largest|greatest|biggest|maximum|max)\b"
            )) > 0);
        if low && s.has(re!(r"(?-u)\b(?:row|line|entry|record|id|ids|number|no)\b")) {
            s.vouch();
        }
        rules.low |= low;
        rules.high |= high;
        rules.up |= up;
        rules.down |= down;
        if low || high || up || down {
            s.touch(&[]);
        }
    }
    if rules.low == rules.high || rules.up && rules.down {
        return None;
    }
    let mut values: Vec<&str> = Vec::new();
    for &c in &sheet.names {
        values.extend(grid.cells(c));
    }
    // An empty number is never the same as another; two rows are.
    let blank = re!(r"(?-u)\b(?:empty|blank|missing|no|without|haven't|hasn't)\b");
    if prose
        .sents
        .iter()
        .any(|s| s.has(re!(r"(?-u)\b(?:never|not) the same\b")) && !s.has(blank))
    {
        return None;
    }
    let strict = prose.sents.iter().any(|s| {
        re!(r"(?-u)\b(?:case|capitals?)[- ]sensitiv\w*")
            .find_iter(&s.low)
            .any(|m| {
                !re!(r"(?-u)\b(?:not|never|isn't|aren't) (?:to be )?$")
                    .is_match(s.before(m.start(), 16))
            })
    });
    // "FULL_NAME: used": nothing says that it is left out.
    let named = prose
        .sents
        .iter()
        .any(|s| s.has(re!(r"(?-u)\bname[a-z]*: ?(?:used|compared|must|same)\b")));
    if strict || named {
        return None;
    }
    if prose.against(re!(
        r"(?-u)\barrays? of (?:groups|pairs|arrays|objects|lists|sets)\b|\b(?:newest|oldest|latest)\b|\brandom\b|\bin any order\b|\brespected\b|\b(?:count|consider|respect|mind|keep) (?:case|capitals?|spaces|punctuation|upper|everything|all|any)\b|\b(?:capitals|case) (?:is|are) (?:taken|counted|considered)\b|\b(?:ignor\w+|strip\w*|remov\w*|drop\w*)\b[ -~]* (?:is|are) an? digits?\b|\b(?:each|every one|along) with (?:its|their|the|his|her) (?:name|e-?mail|phone|number|count)|\balongside\b|\bbefore (?:you )?(?:strip|remov|drop|all non-digit|taking)\w*"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:don't|dont|do not|never|must not|not to|should not|shouldn't|cannot|can't)(?: be)? (?:go by|use|used|look at|matched?|compared?|linked?|rely on|trust)\b|\b(?:not|never)(?: be| to be)? (?:used|matched|linked|compared|evidence|counted as|taken as something|taken into account)\b|(?::|\bis|\bare) not used\b|\bnever (?:match(?:es)?|links?|counts?|the same)\b|\b(?:match(?:es)?|equals?|links? to) nothing\b|\b(?:doesn't|doesnt|does not|don't|do not) (?:match|link|count|identify)\b|\bplays? no (?:part|role)\b|\b(?:no|without an?|haven't got an?|hasn't got an?|without|with no|without any) (?:[a-z]+ )?(?:numbers?|phones?|mobiles?|tel|telephones?|emails?|address)\b|\b(?:that|which) (?:is not|isn't|are not|aren't) an? digits?\b|\bexcept (?:the |for the )?digits\b|\bnot the (?:way|spaces|punctuation|dashes)\b|\b(?:not|don't|dont) want (?:anybody|anyone|people|somebody|to) (?:to )?(?:get|receive|be sent|send)\b(?: (?:it|this|one|two|them) twice\b)?|\b(?:lowest|smallest|highest|largest|row|entry|the|each|its|their) no\b|\b(?:on|in) (?:it|here|there|the list) twice\b|\bsign\w* up twice\b|\bno account\b|\bwithout (?:regard|respect) (?:to|for)\b|\b(?:prove|proves|means?|say|says) nothing\b|\bnot (?:how|a match|reliable)\b|\bnever make a match\b|\b(?:don't|do not) treat\b|\bno evidence\b|\b(?:first|lowest|smallest) no of\b|\b(?:doesn't|don't|does not|do not) make an?\b|\b(?:get|receive|gets|sent) (?:it|this|one|two) twice\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs(std::slice::from_ref(grid)), &values) {
        return None;
    }
    let rows = alike(grid, &sheet, true, true, false);
    // Matches that carry over must be spoken of where it matters.
    if !rules.chain && chained(&rows) {
        return None;
    }
    let answer = people(grid, &sheet, &rows, rules.low)?;
    // A rule left unsaid must make no difference here.
    let unsaid = [
        (rules.fold_case.is_none(), (false, true, false)),
        (rules.digits.is_none(), (true, false, false)),
        (!rules.blank_apart, (true, true, true)),
    ];
    for (open, (fold, digits, blanks)) in unsaid {
        if open
            && people(
                grid,
                &sheet,
                &alike(grid, &sheet, fold, digits, blanks),
                rules.low,
            )? != answer
        {
            return None;
        }
    }
    let mut picks: Vec<i64> = answer
        .into_iter()
        .map(i64::try_from)
        .collect::<Result<_, _>>()
        .ok()?;
    if rules.down {
        picks.reverse();
    }
    serde_json::to_string(&picks).ok()
}
