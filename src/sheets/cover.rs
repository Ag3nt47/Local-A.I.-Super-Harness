//! Minutes and stretches of a required window that no listed slot covers.

use super::exact::whole;
use super::lex::{each, idle, Sent};
use super::text::{group, same_word, set, Doc};

#[derive(Clone, Default)]
struct Rules {
    window: Option<(i128, i128)>,
    /// The word the question uses for a stretch without cover.
    ask: Option<String>,
    /// (true when minutes come first, stretch word)
    form: Option<(bool, String)>,
}

const GAPS: [&str; 16] = [
    "stretches",
    "stretch",
    "gaps",
    "gap",
    "periods",
    "period",
    "blocks",
    "spells",
    "intervals",
    "windows",
    "breaks",
    "runs",
    "lapses",
    "spans",
    "episodes",
    "segments",
];

/// Words of the sums themselves: a sentence with one of them that nobody
/// understood is a rule left unread.
const SUBJECT: [&str; 14] = [
    "gap",
    "gaps",
    "minute",
    "minutes",
    "covered",
    "uncovered",
    "staffed",
    "unstaffed",
    "overlap",
    "overlaps",
    "empty",
    "hours",
    "ends",
    "starts",
];

fn clock(hour: &str, minute: &str) -> Option<i128> {
    let (h, m) = (whole(hour)?, whole(minute)?);
    (h < 24 && m < 60 || h == 24 && m == 0).then_some(h * 60 + m)
}

fn read(sent: &mut Sent, rules: &mut Rules) -> Option<()> {
    let times = sent.takes(re!(r"(?-u)\b(\d{1,2}):(\d{2})\b"));
    if !times.is_empty() {
        // The only clock times in the wording are the two ends of the window.
        let [from, to] = &times[..] else { return None };
        let window = (
            clock(sent.low(from, 1), sent.low(from, 2))?,
            clock(sent.low(to, 1), sent.low(to, 2))?,
        );
        let shut = [
            "closed", "shut", "break", "lunch", "off", "away", "absent", "empty",
        ];
        if sent.ask
            || !sent.find(&shut).is_empty()
            || !sent.clean(
                &["until", "between", "should", "whenever", "when", "while"],
                &[],
            )
        {
            return None;
        }
        return set(&mut rules.window, window);
    }
    if sent.has(re!(r"(?-u)\bhow many\b")) {
        sent.take(re!(r"(?-u)\b(?:for )?how many minutes\b"))?;
        let other = sent.take(re!(r"(?-u)\bhow many\b"))?;
        let empty = sent.takes(re!(
            r"(?-u)\b(?:empty|nobody|no one|no-one|unstaffed|uncovered|unattended|unmanned|vacant|not (?:staffed|covered|manned|attended)|without (?:cover|anyone|staff)|with no (?:cover|one|staff)|no [a-z]+ (?:on duty|on shift|on hand|present|there|available|in attendance))\b"
        ));
        // The thing counted is named just after the second "how many".
        let asked = sent.word_from(other.to);
        let word = sent
            .find(&GAPS)
            .into_iter()
            .find(|i| (asked..asked + 3).contains(i))?;
        let found = sent.word(word).to_string();
        sent.mark_words(word, word + 1);
        // A question about covered time would use the same words without these.
        let filled = [
            "staffed", "covered", "manned", "attended", "occupied", "someone", "somebody",
        ];
        if empty.is_empty()
            || !sent.find(&filled).is_empty()
            || !sent.clean(&["within", "inside", "different", "single"], &[])
        {
            return None;
        }
        return set(&mut rules.ask, found);
    }
    if sent.replies() && sent.take(re!(r"(?-u)\b\d+\s*/\s*\d+")).is_some() {
        sent.bare();
        let minutes = sent.find(&["minutes"]);
        let other = sent.find(&GAPS);
        let (&[minutes], &[other]) = (&minutes[..], &other[..]) else {
            return None;
        };
        let found = (minutes < other, sent.word(other).to_string());
        sent.mark_words(minutes, minutes + 1);
        sent.mark_words(other, other + 1);
        const ALLOW: [&str; 8] = [
            "only", "just", "nothing", "else", "first", "then", "second", "single",
        ];
        if !sent.clean(&ALLOW, &[]) {
            return None;
        }
        return set(&mut rules.form, found);
    }
    if sent.has(re!(r"(?-u)\bminute\b")) {
        // Slots that touch leave no gap, which is how the sums below treat them.
        sent.take(re!(
            r"(?-u)\b(?:same|exact|exactly the|very|precise|precisely the)(?: same)? minute\b"
        ))?;
        sent.take(re!(
            r"(?-u)\b(?:leaves? no gap|there is no gap|no gap|not a gap|without a gap|(?:does not|doesn't|do not|don't|is not|isn't) (?:count as|make|leave|create|mean|open) a gap|(?:stays?|remains?|is still|is|counts as) (?:covered|staffed|manned|attended|unbroken|continuous)|no break)\b"
        ))?;
        return sent
            .clean(
                &[
                    "another", "other", "next", "between", "if", "when", "whenever", "where",
                    "once",
                ],
                &[],
            )
            .then_some(());
    }
    // Remarks on the list that do not change how it is read.
    let order = sent.takes(re!(
        r"(?-u)\b(?:no particular|no special|no set|no specific|random|arbitrary|no) order\b|\bnot in (?:any |time |a )?(?:particular |special |set )?order\b|\bout of order\b|\bunsorted\b|\bunordered\b|\bnot sorted\b|\bshuffled\b|\bjumbled\b"
    ));
    let overlap = sent.takes(re!(
        r"(?-u)\boverlap(?:s|ping)?(?: one another| each other)?\b"
    ));
    let beyond = sent.takes(re!(
        r"(?-u)\b(?:outside|beyond|past|before or after|before and after|earlier or later than|before opening|after closing)\b"
    ));
    (order.len() + overlap.len() + beyond.len() > 0
        && sent.clean(
            &[
                "few", "might", "could", "several", "below", "before", "after",
            ],
            &[],
        ))
    .then_some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("inutes") || block.len() > 100 {
        return None;
    }
    let mut slots = Vec::new();
    // The wording never needs to name a person from the list; a sentence that
    // does is a rule about that person.
    let people: Vec<&str> = block
        .iter()
        .flat_map(|l| l.split(|c: char| !c.is_ascii_alphabetic()))
        .filter(|w| w.len() > 1 && !matches!(*w, "to" | "until"))
        .collect();
    for line in block {
        let c = re!(
            r"(?i-u)^[a-z][a-z .'-]*?[\s,:|]+(\d{1,2}):(\d{2})\s*(?:-|to|until)\s*(\d{1,2}):(\d{2})$"
        )
        .captures(line)?;
        let (from, to) = (
            clock(group(&c, 1), group(&c, 2))?,
            clock(group(&c, 3), group(&c, 4))?,
        );
        // A slot that runs backwards would cross midnight; that is not this question.
        if from >= to {
            return None;
        }
        slots.push((from, to));
    }
    let mut rules = Rules::default();
    each(
        &doc.prose,
        &mut rules,
        |sent, rules| {
            let named = (0..sent.len()).any(|i| people.contains(&sent.raw_word(i)));
            (!named).then_some(()).and_then(|()| read(sent, rules))
        },
        |sent, first| {
            let named = (0..sent.len()).any(|i| people.contains(&sent.raw_word(i)));
            !named && idle(sent, &[], &[], first, &SUBJECT)
        },
    )?;
    let (open, close) = rules.window?;
    let (minutes_first, word) = rules.form?;
    if open >= close || !same_word(&rules.ask?, &word) {
        return None;
    }
    slots.sort_unstable();
    let (mut covered, mut empty, mut stretches) = (open, 0, 0);
    for (from, to) in slots {
        let from = from.min(close);
        if from > covered {
            empty += from - covered;
            stretches += 1;
        }
        covered = covered.max(to.min(close));
    }
    if close > covered {
        empty += close - covered;
        stretches += 1;
    }
    Some(if minutes_first {
        format!("{empty}/{stretches}")
    } else {
        format!("{stretches}/{empty}")
    })
}
