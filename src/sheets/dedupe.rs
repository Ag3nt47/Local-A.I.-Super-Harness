//! Merging rows of a sign-up sheet that match on a normalised field.

use super::exact::whole;
use super::lex::{each, idle, Named, Sent};
use super::text::{set, table, Doc, Table};

#[derive(Clone, Copy, PartialEq)]
enum Fold {
    Case,
    Digits,
}

#[derive(Clone, Default)]
struct Rules {
    fields: Vec<(usize, Fold)>,
    blank: Vec<usize>,
    unused: Vec<usize>,
    chain: bool,
    /// (the lowest number of each group rather than the highest, its column)
    pick: Option<(bool, usize)>,
    /// The reply lists the numbers upwards.
    up: Option<bool>,
}

/// Names a column can go by: its header, and the usual words for what it holds.
fn aliases<'a>(table: &'a Table<'a>) -> Vec<(usize, &'a str)> {
    let mut out: Vec<(usize, &str)> = Vec::new();
    for (col, head) in table.head.iter().enumerate() {
        out.push((col, head.as_str()));
        let filled = || table.cells(col).filter(|c| !c.is_empty());
        if filled().count() == 0 {
            continue;
        }
        if filled().all(|c| c.contains('@')) {
            out.extend(["email", "e mail", "mail"].map(|w| (col, w)));
        } else if filled().all(|c| {
            c.bytes().any(|b| b.is_ascii_digit())
                && c.bytes()
                    .all(|b| b.is_ascii_digit() || b" ().+-/".contains(&b))
        }) && !table.cells(col).all(|c| whole(c).is_some())
        {
            out.extend(["phone", "telephone", "mobile", "cell"].map(|w| (col, w)));
        } else if filled().all(|c| {
            c.bytes()
                .all(|b| b.is_ascii_alphabetic() || b" .'-".contains(&b))
        }) {
            out.push((col, "name"));
        }
    }
    out
}

fn read(sent: &mut Sent, table: &Table, rules: &mut Rules) -> Option<()> {
    if sent.ask {
        return None;
    }
    // The row-number column is named all the time, as "rows"; it is never a field.
    let numeric = |c: usize| table.cells(c).all(|v| whole(v).is_some());
    let every: Vec<Named> = sent.named(&aliases(table));
    let pick = re!(
        r"(?-u)\b(lowest|smallest|first|earliest|minimum|least|highest|largest|biggest|last|latest|maximum|greatest)\b"
    );
    // Which number stands for a person: "the lowest row number".
    let picked = sent.spots(pick).into_iter().find_map(|hit| {
        let after = sent.word_from(hit.to);
        let near = |n: &&Named| n.first == after && numeric(n.col);
        let col = match every.iter().find(near) {
            Some(named) => named.col,
            None if matches!(sent.word(after), "number" | "numbers") => {
                let mut whole_cols = (0..table.head.len()).filter(|&c| numeric(c));
                let (col, None) = (whole_cols.next()?, whole_cols.next()) else {
                    return None;
                };
                col
            }
            None => return None,
        };
        Some((hit, col))
    });
    let speaks = sent.replies() || picked.is_some();
    if !speaks {
        for named in every.iter().filter(|n| numeric(n.col)) {
            sent.mark_named(named);
        }
    }
    let cols: Vec<Named> = every
        .iter()
        .filter(|n| speaks || !numeric(n.col))
        .copied()
        .collect();
    if speaks {
        let listed = sent.replies();
        if listed {
            sent.take(re!(r"(?-u)\bjson (?:array|list)\b"))?;
            sent.bare();
            let up = sent.take(re!(
                r"(?-u)\b(?:ascending|increasing|(?:low|lowest|smallest|least)(?: one| number)? (?:to|up to) (?:the )?(?:high|highest|largest|biggest|greatest)|(?:smallest|lowest) first|in (?:numeric|numerical|number) order)\b"
            ));
            let down = sent.take(re!(
                r"(?-u)\b(?:descending|decreasing|(?:high|highest|largest|biggest|greatest)(?: one| number)? (?:to|down to) (?:the )?(?:low|lowest|smallest|least)|(?:largest|highest|biggest) first)\b"
            ));
            let up = match (up, down) {
                (Some(_), None) => true,
                (None, Some(_)) => false,
                _ => return None,
            };
            set(&mut rules.up, up)?;
        }
        // The pick may sit in the reply sentence or in one of its own.
        let picked = sent.spots(pick).into_iter().find_map(|hit| {
            picked
                .as_ref()
                .filter(|(first, _)| first.from == hit.from)
                .map(|(_, col)| (hit, *col))
        });
        let number = match picked {
            Some((hit, col)) => {
                let low = matches!(
                    sent.low(&hit, 1),
                    "lowest" | "smallest" | "first" | "earliest" | "minimum" | "least"
                );
                sent.mark(hit.from, hit.to);
                set(&mut rules.pick, (low, col))?;
                Some(col)
            }
            None => None,
        };
        // "For every entrant": a column's name standing for the person.
        let noun = |n: &Named| {
            n.first > 0
                && matches!(
                    sent.word(n.first - 1),
                    "each" | "every" | "per" | "one" | "a" | "the"
                )
        };
        let known = cols
            .iter()
            .all(|n| Some(n.col) == number || numeric(n.col) || noun(n));
        for named in &cols {
            sent.mark_named(named);
        }
        const ALLOW: [&str; 4] = ["only", "just", "else", "other"];
        if !sent.clean(&ALLOW, &[]) || !known {
            return None;
        }
        return Some(());
    }
    let blank = sent.take(re!(r"(?-u)\b(?:blank|empty|missing|absent)\b"));
    if blank.is_some() {
        sent.take(re!(
            r"(?-u)\b(?:match(?:es)? (?:nothing|no (?:other )?\w+)|(?:never|not|cannot|can't|doesn't|does not|do not|don't) (?:be )?match(?:es|ed)?(?: with)?(?: anything| any(?: other)? \w+| another \w+)?|is (?:not|never) a match)\b"
        ))?;
        if cols.is_empty() {
            return None;
        }
        for named in &cols {
            sent.mark_named(named);
            rules.blank.push(named.col);
        }
        return sent.clean(&[], &[]).then_some(());
    }
    let case = re!(
        r"(?-u)\b(?:case|capitali[sz]ation|capitals|capital letters?|upper|lower|uppercase|lowercase)\b"
    );
    let digit = re!(r"(?-u)\bdigits?\b");
    let non = re!(
        r"(?-u)\bnon-?digits?\b|\b(?:not|isn't|aren't|other than|except|but|besides)(?: a| the)? digits?\b"
    );
    let strips = re!(r"(?-u)\b(?:remov\w+|stripp\w+|strip|dropp\w+|drop|discard\w*|delet\w+)\b");
    if sent.has(case) || sent.has(digit) {
        // "Same when A matches, or when B matches": each field has its own fold.
        // "...as one entrant when": a column's name used as the word for a person.
        let noun = |n: &Named| {
            n.first > 0
                && matches!(
                    sent.word(n.first - 1),
                    "one" | "a" | "an" | "single" | "same"
                )
                && matches!(sent.word(n.end), "if" | "when" | "whenever" | "where")
        };
        let (nouns, cols): (Vec<Named>, Vec<Named>) = cols.iter().partition(|n| noun(n));
        for named in &nouns {
            sent.mark_named(named);
        }
        if cols.is_empty() {
            return None;
        }
        // A fold named before any field would belong to a field that went unread.
        let lead = sent.at(cols.first()?.first);
        if [case, digit]
            .iter()
            .any(|p| sent.spots(p).iter().any(|h| h.from < lead))
        {
            return None;
        }
        let mut found = Vec::new();
        for (k, named) in cols.iter().enumerate() {
            let end = cols.get(k + 1).map_or(sent.len(), |n| n.first);
            let (from, to) = (sent.at(named.first), sent.at(end));
            let within = |pattern: &regex::Regex, sent: &Sent| {
                sent.spots(pattern)
                    .iter()
                    .any(|h| h.from >= from && h.to <= to)
            };
            let fold = match (within(case, sent), within(digit, sent)) {
                (true, false) => Fold::Case,
                (false, true) => Fold::Digits,
                _ => return None,
            };
            // What is stripped away must be everything except the digits.
            if fold == Fold::Digits && within(strips, sent) != within(non, sent) {
                return None;
            }
            // Fields are alternatives only when "or" joins them.
            if k > 0 {
                let before = cols.get(k - 1)?.end;
                let joint = (before..named.first)
                    .rev()
                    .map(|i| sent.word(i))
                    .find(|w| matches!(*w, "or" | "and" | "nor" | "but"));
                if joint != Some("or") {
                    return None;
                }
            }
            if fold == Fold::Case {
                let loose = re!(
                    r"(?-u)\b(?:ignor\w+|disregard\w*|regardless|insensitive\w*|irrespective|aside|not matter\w*|no matter|n't matter|makes? no difference)\b"
                );
                let strict = re!(r"(?-u)\b(?:sensitive|including|exact|exactly|respecting)\b");
                let strict_here = sent.spots(strict).iter().any(|h| {
                    h.from >= from
                        && h.to <= to
                        && !sent.text().get(..h.from).is_some_and(|t| t.ends_with("in"))
                });
                if !within(loose, sent) || strict_here {
                    return None;
                }
            }
            found.push((named.col, fold));
        }
        for named in &cols {
            sent.mark_named(named);
        }
        sent.takes(case);
        sent.takes(non);
        sent.takes(re!(
            r"(?-u)\b(?:ignor\w+|disregard\w*|regardless|irrespective|insensitive\w*|aside|remov\w+|stripp\w+|strip|dropp\w+|discard\w*|not matter\w*|no matter|(?:do|does)n't matter|makes? no difference)\b"
        ));
        const ALLOW: [&str; 15] = [
            "two", "same", "if", "when", "once", "after", "either", "treat", "treated", "only",
            "whenever", "where", "both", "equal", "single",
        ];
        // "only" may describe the digits, never the rule as a whole.
        let only = sent.find(&["only"]);
        if !sent.clean(&ALLOW, &[])
            || only
                .iter()
                .any(|&i| !matches!(sent.word(i.wrapping_sub(1)), "digits" | "digit"))
        {
            return None;
        }
        rules.fields.extend(found);
        return Some(());
    }
    if sent.has(re!(
        r"(?-u)\b(?:chain\w*|transitive\w*|carr(?:y|ies) (?:through|over|on|across)|indirect\w*)\b"
    )) || ["A", "B", "C"].iter().all(|l| !sent.value(l).is_empty())
    {
        // Chained matches join; a denial anywhere means some other rule.
        let denied = (0..sent.len()).any(|i| {
            let w = sent.word(i);
            w.ends_with("n't") || matches!(w, "not" | "no" | "never" | "neither" | "nor" | "unless")
        });
        // A column's name may stand for the person here, as in "a single entrant".
        let noun = |n: &Named| {
            n.first > 0
                && matches!(
                    sent.word(n.first - 1),
                    "one" | "a" | "an" | "single" | "same"
                )
        };
        if denied || !cols.iter().all(noun) {
            return None;
        }
        for named in &cols {
            sent.mark_named(named);
        }
        // "(A = B and B = C implies A = C)"
        sent.takes(re!(r"(?-u)\b[a-d] ?= ?[a-d]\b"));
        for letter in ["A", "B", "C", "D"] {
            for i in sent.value(letter) {
                sent.mark_words(i, i + 1);
            }
        }
        const ALLOW: [&str; 11] = [
            "if", "when", "then", "three", "same", "single", "also", "too", "both", "whenever",
            "four",
        ];
        if !sent.clean(&ALLOW, &[]) || rules.chain {
            return None;
        }
        rules.chain = true;
        return Some(());
    }
    // A field that takes no part in matching.
    sent.take(re!(
        r"(?-u)\bplays? no (?:part|role)\b|\b(?:are|is) (?:ignored|irrelevant|not used|not compared|disregarded|to be ignored)\b|\b(?:ignore|disregard)\b|\b(?:do not|don't|does not|doesn't|never) (?:matter|count|compare|use|look at|match on|go by)\b|\bmakes? no difference\b"
    ))?;
    if cols.is_empty() {
        return None;
    }
    for named in &cols {
        sent.mark_named(named);
        rules.unused.push(named.col);
    }
    sent.clean(&[], &[]).then_some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("JSON") || !task.contains('@') {
        return None;
    }
    let table = table(block)?;
    let mut rules = Rules::default();
    // The opening may speak of the job itself in these words.
    let subject = ["remove", "removing", "duplicate", "duplicates"];
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| read(sent, &table, rules),
        |sent, first| idle(sent, &[], &[&table], first, &subject),
    )?;
    let ((low, number), up) = (rules.pick?, rules.up?);
    if rules.fields.is_empty() || table.rows.len() > 100 {
        return None;
    }
    let numbers: Vec<i128> = table.cells(number).map(whole).collect::<Option<_>>()?;
    if numbers
        .iter()
        .enumerate()
        .any(|(i, n)| numbers.iter().skip(i + 1).any(|o| o == n))
    {
        return None;
    }
    let mut keys: Vec<Vec<Option<String>>> = Vec::new();
    let mut used = vec![number];
    for (col, fold) in &rules.fields {
        if used.contains(col) {
            return None;
        }
        used.push(*col);
        let may_be_blank = rules.blank.contains(col);
        let mut column = Vec::new();
        for cell in table.cells(*col) {
            let folded = match fold {
                Fold::Case => cell.to_ascii_lowercase(),
                Fold::Digits => cell.chars().filter(char::is_ascii_digit).collect(),
            };
            // A blank needs its stated rule; text with no digits at all has none.
            if folded.is_empty() && !(cell.is_empty() && may_be_blank) {
                return None;
            }
            column.push((!folded.is_empty()).then_some(folded));
        }
        keys.push(column);
    }
    // Every "plays no part" and "blank" remark must point at a fitting column.
    if rules.unused.iter().any(|c| used.contains(c))
        || rules
            .blank
            .iter()
            .any(|c| !used.contains(c) || *c == number)
    {
        return None;
    }
    let size = table.rows.len();
    let matches = |a: usize, b: usize| {
        keys.iter().any(|column| matches!((column.get(a), column.get(b)), (Some(Some(x)), Some(Some(y))) if x == y))
    };
    let mut owner: Vec<usize> = (0..size).collect();
    for a in 0..size {
        for b in a + 1..size {
            if matches(a, b) {
                let (keep, lose) = (owner.get(a).copied()?, owner.get(b).copied()?);
                if keep != lose {
                    owner
                        .iter_mut()
                        .filter(|o| **o == lose)
                        .for_each(|o| *o = keep);
                }
            }
        }
    }
    if !rules.chain {
        // Without the chaining rule the groups are only clear if every pair inside matches.
        for a in 0..size {
            for b in a + 1..size {
                if owner.get(a) == owner.get(b) && !matches(a, b) {
                    return None;
                }
            }
        }
    }
    let mut picks: Vec<i128> = Vec::new();
    for group in 0..size {
        let members = (0..size)
            .filter(|&i| owner.get(i) == Some(&group))
            .filter_map(|i| numbers.get(i).copied());
        let pick = if low { members.min() } else { members.max() };
        picks.extend(pick);
    }
    picks.sort_unstable();
    if !up {
        picks.reverse();
    }
    let picks: Vec<i64> = picks
        .into_iter()
        .map(i64::try_from)
        .collect::<Result<_, _>>()
        .ok()?;
    serde_json::to_string(&picks).ok()
}
