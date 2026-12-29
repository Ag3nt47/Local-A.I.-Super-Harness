//! Minutes and stretches of a required window that no listed slot covers.

use super::exact::whole;
use super::text::{group, intro, reply, set, Doc};

#[derive(Default)]
struct Rules {
    window: Option<(i128, i128)>,
    listed: bool,
    /// (empty-state word seen, stretch word)
    ask: Option<String>,
    /// true when minutes come first
    form: Option<(bool, String)>,
}

fn clock(hour: &str, minute: &str) -> Option<i128> {
    let (h, m) = (whole(hour)?, whole(minute)?);
    (h < 24 && m < 60 || h == 24 && m == 0).then_some(h * 60 + m)
}

fn read(text: &str, ask: bool, rules: &mut Rules) -> Option<()> {
    if ask {
        let c = re!(
            r"(?i-u)^(?:for )?how many minutes (?:inside|within|during|of) (?:the |those )?(?:[\w-]+ )?hours was (?:the |it )(?:[\w-]+ ){0,2}?(?:empty|unstaffed|uncovered|unattended|unmanned|left empty|not staffed|not covered),? and in how many (?:separate |distinct |different )?(stretches|gaps|periods|blocks|spells)$"
        )
        .captures(text)?;
        return set(&mut rules.ask, group(&c, 1).to_ascii_lowercase());
    }
    if let Some(rest) = reply(text) {
        let c = re!(
            r"(?i-u)^(?:in the form )?(\w+)/(\w+),? (?:for example|e\.g\.,?|such as|like) \d+/\d+$"
        )
        .captures(rest)?;
        let (a, b) = (
            group(&c, 1).to_ascii_lowercase(),
            group(&c, 2).to_ascii_lowercase(),
        );
        return match (a.as_str(), b.as_str()) {
            ("minutes", _) => set(&mut rules.form, (true, b)),
            (_, "minutes") => set(&mut rules.form, (false, a)),
            _ => None,
        };
    }
    if let Some(c) = re!(
        r"(?i-u)^[a-z][a-z' -]*? (?:has to|must|needs to|should|is to) be (?:staffed|covered|manned|attended|occupied) (?:from|between) (\d{1,2}):(\d{2}) (?:until|to|till|through to|and) (\d{1,2}):(\d{2})$"
    )
    .captures(text)
    {
        let window = (clock(group(&c, 1), group(&c, 2))?, clock(group(&c, 3), group(&c, 4))?);
        return set(&mut rules.window, window);
    }
    if re!(
        r"(?i-u)^(?:these|here|below) are (?:today's |the |this \w+'s |all the )?(?:[\w-]+ ){0,3}?(?:slots|shifts|sessions|sign-ins|entries)(?:, (?:listed |given )?in no particular order)?$"
    )
    .is_match(text)
    {
        rules.listed = true;
        return Some(());
    }
    // Remarks that describe the list without changing how it is read.
    let remark = re!(
        r"(?i-u)^some (?:\w+ )?(?:may )?overlap(?:,? and some (?:\w+ )?(?:may )?(?:extend|run|fall|spill|reach|stretch) (?:outside|beyond|past) (?:the )?(?:[\w-]+ )?hours)?$"
    )
    .is_match(text)
        || re!(r"(?i-u)^some (?:\w+ )?(?:may )?(?:extend|run|fall|spill|reach|stretch) (?:outside|beyond|past) (?:the )?(?:[\w-]+ )?hours$")
            .is_match(text)
        || re!(
            r"(?i-u)^a (?:slot|shift|session) that ends (?:at|in|on) the (?:same|very) minute (?:that )?another (?:one )?(?:begins|starts) leaves no gap$"
        )
        .is_match(text);
    remark.then_some(())
}

pub(super) fn solve(task: &str, doc: &Doc) -> Option<String> {
    let [block] = &doc.data[..] else { return None };
    if !task.contains("ow many minutes") || block.len() > 100 {
        return None;
    }
    let mut rules = Rules::default();
    for (i, sentence) in doc.prose.iter().enumerate() {
        if read(&sentence.text, sentence.ask, &mut rules).is_none()
            && !(i == 0 && intro(sentence, &[]))
        {
            return None;
        }
    }
    let (open, close) = rules.window?;
    let (minutes_first, word) = rules.form?;
    if open >= close || !rules.listed || rules.ask? != word {
        return None;
    }
    let mut slots = Vec::new();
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
