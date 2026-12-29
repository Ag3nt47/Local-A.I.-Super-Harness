//! Readings that several problems share: comparisons, the reply's form, the
//! unit of money and counts of rows.

use super::exact::UNIT;
use super::{Grid, Kind, Prose, Sent};
use crate::harness::pattern::Regex;

/// Ways of saying that something is left out of the reckoning.
pub(super) fn leaves_out() -> &'static Regex {
    re!(
        r"(?-u)\b(?:ignor\w+|skip\w*|exclud\w+|omit\w*|drop\w*|disregard\w*|discard\w*|remov\w+|(?:leave|leaves|leaving|left) (?:\w+ )?out|cross\w* (?:\w+ )?(?:out|off)|str(?:ike|ikes|uck) (?:\w+ )?(?:out|off)|throw\w* (?:\w+ )?(?:out|away)|rul\w+ (?:\w+ )?out|eliminat\w+|not counting|set (?:\w+ )?aside|pass(?:es)? over|bin|bins|binned|ditch\w*|chuck\w*|toss\w*)\b"
    )
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Cmp {
    Ge,
    Le,
    Gt,
    Lt,
}

impl Cmp {
    pub(super) fn holds(self, value: i128, bound: i128) -> bool {
        match self {
            Cmp::Ge => value >= bound,
            Cmp::Le => value <= bound,
            Cmp::Gt => value > bound,
            Cmp::Lt => value < bound,
        }
    }

    /// The comparison that holds exactly when this one does not.
    pub(super) fn not(self) -> Cmp {
        match self {
            Cmp::Ge => Cmp::Lt,
            Cmp::Le => Cmp::Gt,
            Cmp::Gt => Cmp::Le,
            Cmp::Lt => Cmp::Ge,
        }
    }

    /// True when the comparison keeps the high side.
    pub(super) fn high(self) -> bool {
        matches!(self, Cmp::Ge | Cmp::Gt)
    }
}

/// Reads how a figure bounds something from the words right before and
/// after it: "at least 5", "5 or more", "under 5", ">= 5", "no more than 5".
/// Marks the words it used. `None` when the figure stands without a bound.
pub(super) fn bound(s: &Sent, from: usize, to: usize) -> Option<Cmp> {
    let lead = re!(
        r"(?-u)(?:(\bat least|\bno (?:less|fewer|lower) than|\bnot (?:less|fewer|lower|below|under) ?(?:than)?|\ba minimum of|\bminimum(?: of|:)?|\bmin:?|>=|=>)|(\bat most|\bno (?:more|higher|greater) than|\bnot (?:more|higher|greater|above|over|exceeding) ?(?:than)?|\ba maximum of|\bmaximum(?: of|:)?|\bmax:?|\bup to|<=|=<)|(\bmore than|\bover|\babove|\bgreater than|\bhigher than|\bexceeds?|\bexceeding|\bin excess of|\bbeyond|\bpast|\bbigger than|\blarger than|>)|(\bless than|\bfewer than|\bunder|\bbelow|\blower than|\bsmaller than|\bshort of|<))(?: an?| the| a total of)? ?\$?$"
    );
    let tail = re!(
        r"(?-u)^%?(?: \w+){0,2}? ?(?:(or (?:more|higher|above|over|greater|better|upwards?|up)|and (?:above|over|up|upwards)|\+)|(or (?:less|fewer|below|lower|under|worse|down)|and (?:below|under)))\b"
    );
    let before = s.before(from, 28);
    let base = from - before.len();
    let mut found: Option<Cmp> = None;
    if let Some(c) = lead.captures(before) {
        let cmp = if c.get(1).is_some() {
            Cmp::Ge
        } else if c.get(2).is_some() {
            Cmp::Le
        } else if c.get(3).is_some() {
            Cmp::Gt
        } else {
            Cmp::Lt
        };
        let mut cmp = cmp;
        if let Some(m) = c.get(0) {
            s.mark(base + m.start(), base + m.end());
            s.turned
                .borrow_mut()
                .push((base + m.start(), base + m.end()));
            // "must not have more than": the denial turns the bound round.
            let lead = before.get(..m.start()).unwrap_or("");
            if let Some(d) = re!(
                r"(?-u)\b(?:not|never|cannot|\w+n't)(?: (?:be|have|has|had|been|get|is|are|any|a|an|the)){0,2} $"
            )
            .find(lead)
            {
                // "Not no more than" turns it twice.
                if c.get(1).or(c.get(2)).is_some_and(|m| m.as_str().starts_with('n')) {
                    return None;
                }
                s.mark(base + d.start(), base + d.end());
                s.turned.borrow_mut().push((base + d.start(), base + d.end()));
                cmp = cmp.not();
            }
        }
        found = Some(cmp);
    }
    // "8 or more than 140 jobs" begins another bound.
    let ends = |c: &regex::Captures| {
        let end = c.get(0).map_or(0, |m| m.end());
        !s.after(to + end, 5).starts_with(" than")
    };
    if let Some(c) = tail.captures(s.after(to, 30)).filter(ends) {
        let cmp = if c.get(1).is_some() { Cmp::Ge } else { Cmp::Le };
        if let Some(m) = c.get(1).or(c.get(2)) {
            s.mark(to + m.start(), to + m.end());
        }
        // "more than 3 or more" says two things.
        if found.is_some_and(|f| f != cmp) {
            return None;
        }
        found = Some(cmp);
    }
    found
}

/// Money replies: two decimals, and the currency sign, when spoken of, left
/// off. Marks the words; false when the reply is to look otherwise.
pub(super) fn plain_money(prose: &Prose) -> bool {
    let mut places = false;
    for s in &prose.sents {
        let mut here = false;
        for c in re!(
            r"(?-u)\b(two|one|three|four|zero|no|\d+) ?(?:decimal (?:places?|digits?|figures?)|decimals|decimal\b|d\.p\b\.?|dp\b|digits after the (?:decimal )?point|places after the (?:decimal )?point)"
        )
        .captures_iter(&s.low)
        {
            let (Some(all), Some(n)) = (c.get(0), c.get(1)) else {
                continue;
            };
            if !matches!(n.as_str(), "two" | "2") {
                return false;
            }
            s.mark(all.start(), all.end());
            places = true;
            here = true;
        }
        // "e.g. 123.45", "in the form 123.45": the places shown by example.
        let shown = s.has(re!(
            r"(?-u)\b(?:e\.g|example|like|such as|form|format|instance|style|look|looks)\b"
        ));
        for n in s.open(Kind::Plain) {
            let hundredths = s
                .text(n.from, n.to)
                .split_once('.')
                .is_some_and(|(_, part)| part.len() == 2);
            let alone =
                re!(r"(?-u)^(?:$|[,;:)\x22]| (?:and|with|without)\b)").is_match(s.after(n.to, 9));
            if shown && hundredths && alone {
                s.use_num(&n);
                places = true;
                here = true;
            }
        }
        for m in re!(
            r"(?-u)\b(?:currency|dollar|pound|euro|money) ?(?:signs?|symbols?|marks?|prefix)|\$ ?(?:signs?|symbols?)|\$"
        )
        .find_iter(&s.low)
        {
            // A sign in front of a figure is an amount, not talk about the sign.
            let amount = m.as_str() == "$"
                && s.after(m.end(), 2)
                    .trim_start()
                    .starts_with(|c: char| c.is_ascii_digit());
            if amount || !s.free(m.start(), m.end()) {
                continue;
            }
            let before = s.before(m.start(), 24);
            let Some(cue) = re!(
                r"(?-u)\b(?:no|without|omit|omitting|drop|dropping|leave off|leaving off|leave out|leaving out|minus|skip|skipping|strip|not include|don't include|do not include)(?: the| a| any| leading)*(?: \w+)? ?$"
            )
            .find(before) else {
                // A sign that is asked for is a form this reader does not write.
                return false;
            };
            s.mark(m.start() - (before.len() - cue.start()), m.end());
            here = true;
        }
        if here {
            s.takes(re!(r"(?-u)\b(?:or|nor) (?:any )?(?:explanations?|words?|text|comments?|commentary|units?|workings?)\b"));
            s.takes(re!(
                r"(?-u)\b(?:only|just|alone|solely|simply|rounded|round(?:ed)? (?:it )?to)\b"
            ));
            s.touch(&["total", "sum", "whole", "but", "also", "too"]);
        }
    }
    places
}

/// True when the prose asks for everything added together.
pub(super) fn totalled(prose: &Prose) -> bool {
    prose.sents.iter().any(|s| {
        re!(
            r"(?-u)\b(?:total|totals|totalled|totaled|sum|sums|summed|altogether|combined|overall|add(?:s|ed)? (?:\w+ ){0,4}?(?:up|together)|add up|adding up|in all|grand|(?:come|comes|amount|amounts) to|put together)\b"
        )
        .is_match(&s.low)
    })
}

/// Takes counts that the data bears out, as in "all ten households" or "the
/// 8 clients": so many rows, groups or picks as there are.
pub(super) fn head_count(prose: &Prose, known: &[usize]) {
    for s in &prose.sents {
        for n in &s.nums {
            let count = match n.kind {
                Kind::Word => n.value,
                Kind::Plain if n.value % UNIT == 0 => n.value / UNIT,
                _ => continue,
            };
            // The count stands right before its noun: "nine flats", "8 bills".
            let noun = re!(r"(?-u)^ (?:[a-z-]+ ){0,2}[a-z]+s\b").is_match(s.after(n.to, 36))
                || s.after(n.to, 8) == " of them"
                || re!(r"(?-u)\b(?:all|those|these) $").is_match(s.before(n.from, 7))
                    && s.after(n.to, 1).trim().is_empty();
            let bounded = re!(r"(?-u)(?:\b(?:than|least|most|over|under|above|below|to|next|first|last|by|after|beyond|every)|[<>=]) ?$")
                .is_match(s.before(n.from, 12));
            let here = re!(r"(?-u)^ (?:[a-z-]+ ){0,2}[a-z]+s (?:in the table|in the list|below|above|listed|here|underneath)\b")
                .is_match(s.after(n.to, 48));
            let unit = !here && re!(r"(?-u)^ (?:\w+ )?(?:days|units|minutes|hours|points|decimals|places|kilos|kilograms|months|weeks|cents)\b")
                .is_match(s.after(n.to, 24));
            let held = usize::try_from(count).is_ok_and(|c| known.contains(&c));
            if noun && !bounded && !unit && held && s.free(n.from, n.to) {
                s.use_num(n);
            }
        }
    }
}

/// Words for the rows and the result that any of these problems may use.
pub(super) const COMMON: [&str; 30] = [
    "row", "line", "entry", "record", "item", "value", "figure", "number", "total", "sum",
    "amount", "answer", "result", "reply", "output", "list", "array", "object", "key", "table",
    "column", "cell", "field", "name", "bill", "charge", "fee", "cost", "price", "rate",
];

/// The words of a table's headers and title, with the common ones.
pub(super) fn refs<'a>(grids: &'a [Grid<'a>]) -> Vec<&'a str> {
    let mut out: Vec<&str> = COMMON.to_vec();
    for grid in grids {
        out.extend(grid.title.split(' ').filter(|w| w.len() > 2));
        for head in &grid.head {
            out.extend(head.split(' ').filter(|w| w.len() > 2));
        }
    }
    out
}

/// A reply as one JSON object, or one JSON array. Marks the words; false
/// when the wording asks for the other, or for values written some other way.
pub(super) fn json_reply(prose: &Prose, array: bool) -> bool {
    let mut found = false;
    for s in &prose.sents {
        let free = re!(r"(?-u)\bjson\b")
            .find_iter(&s.low)
            .any(|m| s.free(m.start(), m.end()));
        if !free {
            continue;
        }
        let object = s.has(re!(
            // "json, name: amount" shows an object by its shape.
            r"(?-u)\b(?:object|dictionary|dict|map|mapping|maps|mapped|keys?)\b|->|\bjson\b[ ,:(-]+(?:only |just |like |as |with |in the form |e\.g\. )*(?:only)?(?:: )?(?:\{ ?)?\x22?\w+(?: \w+)?\x22? ?(?::|=>|=) ?\w+"
        ));
        // "The list is to be supplied as a JSON object."
        let called = s.has(re!(
            r"(?-u)^(?:the|this|that|your) list (?:is|should|must|shall)\b"
        )) && s.has(re!(r"(?-u)\bas an? (?:\w+ )?json object\b"));
        let list = !called && s.has(re!(r"(?-u)\b(?:array|list)\b"));
        let odd = re!(
            r"(?-u)\b(?:strings?|quoted|quotes|cents|pence|pennies|thousands|nested|pairs?|tuples?|upper|lower|uppercase|lowercase|capitals?|percent|percentage|csv|markdown)\b"
        )
        .find_iter(&s.low)
        .any(|m| s.free(m.start(), m.end()));
        let object = object
            && !(list
                && !s.has(re!(
                    r"(?-u)\b(?:object|dictionary|dict|map|mapping|maps|mapped|keys?)\b|->"
                )));
        if object == list || list != array || odd {
            return false;
        }
        s.takes(re!(
            r"(?-u)\b(?:only|just|alone|solely|simply|exactly one|exactly|bare|plain|single)\b"
        ));
        // "One JSON object", though not "all but one".
        for m in re!(r"(?-u)\bone (?:json|array|object|list|map|flat|line)\b").find_iter(&s.low) {
            s.mark(m.start(), m.start() + 3);
        }
        s.touch(&[
            "each", "every", "whole", "but", "also", "too", "where", "total", "totals",
        ]);
        s.vouch();
        found = true;
    }
    found
}
