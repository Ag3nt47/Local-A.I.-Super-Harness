//! A price carried through successive percentage changes, read by role:
//! each percentage with its direction, the amount finally paid, and a
//! question about the price everything started from. Every change must act
//! on the price the change before it produced.
use super::free::{harmless, hedged, Loose, Slate};
use super::*;

macro_rules! percent {
    () => {
        r"\b(\d+(?:\.\d+)?) ?(?:%|percent\b|per cent\b)"
    };
}
macro_rules! rises {
    () => {
        concat!(
            r"\b(?:above|over|more than|higher than|greater than|up|mark-?up|added|adds|add|adding|plus|on top(?: of)?",
            r"|increase[ds]?|increasing|raise[ds]?|raising|sales tax|tax|taxes|vat|gst|surcharge|premium|levy|duty",
            r"|gratuity|service charge|commission)\b"
        )
    };
}
macro_rules! falls {
    () => {
        concat!(
            r"\b(?:off|below|under|less than|lower than|cut|cuts|cutting|reduce[ds]?|reducing|reduction|lower(?:s|ed|ing)?",
            r"|discount(?:s|ed)?|mark-?down|knock(?:s|ed)?|slash(?:es|ed)?|drop(?:s|ped)?|deduct(?:s|ed)?|falls?|fell|falling",
            r"|subtract(?:s|ed)?|rebate|saving|saves?|saved|down|remove[sd]?|taken? away|waived?|refund(?:s|ed)?|minus|less)\b"
        )
    };
}
/// A mention of a price: its describing words, and whoever pays it.
macro_rules! mention {
    () => {
        concat!(
            r"\b(?:the|this|that|its|their) ((?:[a-z'-]+ ){0,3}?)(?:price|amount|cost|bill|total|figure|sum|charge|value|fare)\b",
            r"(?: (?:that )?(?:the|a|an) ((?:[a-z'-]+ ){1,3}?)",
            r"(?:(?:is|are|was|were|gets|has been) (?:charged|billed|asked|quoted)|pays|paid|owes|has to pay|must pay))?",
            r"|\bwhat (?:the|a|an) ((?:[a-z'-]+ ){1,3}?)(?:pays|paid|owes|is charged|was charged|has to pay|must pay)\b"
        )
    };
}

// Names by which the first selling price goes, whatever the story calls it.
const LISTED: &[&str] = &[
    "list",
    "listed",
    "marked",
    "sticker",
    "tag",
    "tagged",
    "shelf",
    "ticket",
    "ticketed",
    "asking",
    "retail",
    "display",
    "displayed",
    "advertised",
    "label",
    "labelled",
    "labeled",
    "regular",
    "normal",
    "selling",
    "standard",
    "usual",
    "catalogue",
    "catalog",
    "posted",
    "quoted",
    "window",
];
// Names that always mean the latest price.
const LATEST: &[&str] = &["new", "resulting", "current", "latest", "same", "running"];
// Words for a price from before the changes; a later change must not use one.
const EARLY: &[&str] = &[
    "original",
    "initial",
    "starting",
    "wholesale",
    "undiscounted",
    "full",
    "base",
    "opening",
    "earlier",
    "old",
    "former",
    "cost",
];
// What a statement of the amount paid may be made of besides the payer.
const PAYING: &[&str] = &[
    "the",
    "a",
    "an",
    "final",
    "total",
    "end",
    "ends",
    "ended",
    "up",
    "paying",
    "pays",
    "paid",
    "pay",
    "is",
    "was",
    "charged",
    "hands",
    "handed",
    "over",
    "at",
    "till",
    "checkout",
    "counter",
    "register",
    "bill",
    "price",
    "amount",
    "comes",
    "came",
    "to",
    "in",
    "altogether",
    "all",
    "told",
    "exactly",
    "of",
    "for",
    "it",
    "then",
    "finally",
    "eventually",
    "so",
    "therefore",
    "result",
    "resulting",
    "this",
    "that",
    "and",
    "everything",
    "included",
    "costs",
    "costing",
    "owes",
    "sum",
    "giving",
    "making",
    "which",
    "makes",
    "brings",
    "bringing",
    "works",
    "out",
    "by",
    "now",
    "must",
    "has",
    "parts",
    "with",
    "one",
    "payment",
    "cost",
];
const ASKING: &[&str] = &[
    "what",
    "how",
    "much",
    "many",
    "did",
    "does",
    "do",
    "was",
    "is",
    "were",
    "the",
    "a",
    "an",
    "for",
    "of",
    "to",
    "in",
    "it",
    "its",
    "itself",
    "originally",
    "first",
    "initially",
    "at",
    "have",
    "by",
    "that",
    "this",
    "price",
    "amount",
    "sum",
    "money",
    "work",
    "out",
    "find",
    "determine",
    "calculate",
    "exactly",
    "actually",
    "pay",
    "paid",
    "cost",
    "wholesale",
    "purchase",
    "purchased",
    "bought",
    "buy",
    "spend",
    "spent",
    "on",
    "when",
    "buying",
    "trade",
    "supplier",
    "figure",
];

fn words(text: &str) -> Vec<String> {
    text.split(|ch: char| !(ch.is_ascii_alphabetic() || ch == '\''))
        .map(|w| w.trim_matches('\'').trim_end_matches("'s").to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// True when a word is one of a list, allowing for an ending such as the
/// plural or "promotion" beside "promotional".
fn among<S: AsRef<str>>(list: &[S], word: &str) -> bool {
    list.iter().any(|known| {
        let known = known.as_ref();
        let stem = known.len().min(word.len()) >= 5
            && (known.starts_with(word) || word.starts_with(known));
        known == word || same_noun(known, word) || stem
    })
}

fn based(text: &str) -> bool {
    re!(
        r"\b(?:paid|pays|pay|cost|costs|wholesale|purchase|purchased|bought|buys|buying|trade|supplier|acquired)\b"
    )
    .is_match(text)
}

/// The words before and after a verb of buying, when someone buys: the
/// buyer's side and the seller's side.
fn sides(text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let verb = re!(r"\b(?:pay|pays|paid|buy|buys|bought|purchases|purchased|acquires|acquired)\b")
        .find(text)?;
    let (before, after) = (text.get(..verb.start())?, text.get(verb.end()..)?);
    // "Was paid by" has the two the other way round.
    if re!(r"\b(?:is|was|are|were|been|be|being|gets|got) $").is_match(before)
        || after.starts_with(" by ")
    {
        return None;
    }
    // Only the words that can name a party count.
    const SMALL: &[&str] = &[
        "the", "a", "an", "it", "its", "did", "does", "do", "how", "much", "many", "what", "was",
        "is", "for", "of", "to", "in", "at", "on", "by", "that", "this", "then", "and", "had",
        "has", "have", "she", "he", "they", "her", "his", "their", "which", "who", "when", "price",
        "amount",
    ];
    let named = |text: &str| -> Vec<String> {
        words(text)
            .into_iter()
            .filter(|w| !SMALL.contains(&w.as_str()))
            .collect()
    };
    Some((named(before), named(after)))
}

/// One change of price and the words that may name the price it gives.
struct Step {
    factor: Q,
    up: bool,
    names: Vec<String>,
}

/// Places at which a statement may be cut between two events, best first.
fn cut_between(text: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    let between = text.get(from..to)?;
    for mark in [
        "; ",
        ", and ",
        ", then ",
        " and then ",
        ", ",
        " and ",
        " then ",
    ] {
        if let Some(i) = between.rfind(mark) {
            return Some((from + i, from + i + mark.len()));
        }
    }
    None
}

pub(super) fn solve(p: &Loose) -> Option<String> {
    // Cut the statements into segments holding one number each.
    let mut segments: Vec<String> = Vec::new();
    let mut lead = String::new();
    for fact in &p.facts {
        if hedged(fact) {
            return None;
        }
        let events: Vec<(usize, usize)> = re!(r"\$?\d+(?:\.\d+)?")
            .find_iter(fact)
            .map(|m| (m.start(), m.end()))
            .collect();
        if events.is_empty() {
            // A statement without a number only sets the scene for the next.
            if !p.scene(fact, &[]) {
                return None;
            }
            lead.push_str(fact);
            lead.push(' ');
            continue;
        }
        let mut start = 0;
        for pair in events.windows(2) {
            let (&(_, a_end), &(b_start, _)) = (pair.first()?, pair.get(1)?);
            let (end, next) = cut_between(fact, a_end, b_start)?;
            segments.push(format!("{lead}{}", fact.get(start..end)?));
            lead.clear();
            start = next;
        }
        segments.push(format!("{lead}{}", fact.get(start..)?));
        lead.clear();
    }
    if !lead.is_empty() || segments.len() < 2 || segments.len() > 9 {
        return None;
    }
    let (given, changes) = segments.split_last()?;
    let mut steps: Vec<Step> = Vec::new();
    let mut opening = Vec::new();
    let mut buying = None;
    // What the story calls the first selling price.
    let mut set_names: Vec<String> = Vec::new();
    for text in changes {
        let mut slate = Slate::new(text);
        let found = slate.take(re!(percent!()))?;
        let rate = Q::parse(found.get(1)?)?;
        // "The discounted price" names a price; it is not a change itself.
        let bare = match steps.is_empty() {
            true => slate.0.clone(),
            false => re!(mention!()).replace_all(&slate.0, "#").into_owned(),
        };
        let (up, down) = (re!(rises!()).is_match(&bare), re!(falls!()).is_match(&bare));
        if up == down
            || !rate.positive()
            || rate.n > rate.d.checked_mul(if up { 1000 } else { 99 })?
        {
            return None;
        }
        let hundred = Q::int(100);
        let part = if up {
            hundred.add(rate)
        } else {
            hundred.sub(rate)
        }?;
        let factor = part.div(hundred)?;
        let mut names = Vec::new();
        if let Some(prev) = steps.last() {
            // The price this change acts on must be the one just produced.
            let first = steps.len() == 1;
            let mentions: Vec<(String, String)> = re!(mention!())
                .captures_iter(&slate.0)
                .map(|c| {
                    let payer = format!(
                        "{}{}",
                        c.get(2).map_or("", |m| m.as_str()),
                        c.get(3).map_or("", |m| m.as_str())
                    );
                    (c.get(1).map_or("", |m| m.as_str()).to_string(), payer)
                })
                .collect();
            for (describing, payer) in mentions {
                let fits = |w: &String| {
                    among(&prev.names, w)
                        || LATEST.contains(&w.as_str())
                        || first && LISTED.contains(&w.as_str())
                        || !first
                            && matches!(
                                (w.as_str(), prev.up),
                                ("reduced" | "discounted" | "lower" | "lowered", false)
                                    | ("increased" | "higher" | "raised", true)
                            )
                };
                // Only a buyer from a later step has a price of their own.
                let paying = words(&payer);
                if !words(&describing).iter().all(fits)
                    || !paying.iter().all(|w| among(&prev.names, w))
                    || first && !paying.is_empty()
                {
                    return None;
                }
            }
            slate.drop_all(re!(mention!()));
            let cues: Vec<String> = re!(rises!())
                .find_iter(&slate.0)
                .chain(re!(falls!()).find_iter(&slate.0))
                .flat_map(|m| words(m.as_str()))
                .collect();
            slate.drop_all(re!(rises!()));
            slate.drop_all(re!(falls!()));
            // "An end-of-season sale" names the sale.
            slate.drop_all(re!(r"\b(?:end|start|middle)-of-[a-z]+\b|\bmid-[a-z]+\b"));
            slate.drop_all(re!(
                r"^after\b|\b(?:further|another|additional|extra|also|next|later|after that|after which|after this|afterwards|lastly|in turn|on top of that|first|second|applied|applies|apply)\b"
            ));
            let early: Vec<String> = EARLY.iter().map(|w| w.to_string()).collect();
            if !slate.harmless(&early) {
                return None;
            }
            names.extend(words(&slate.0));
            names.extend(cues);
        } else {
            // The first change sets the selling price from what was paid.
            let after = text.get(text.find(found.first()?.as_str())?..)?;
            let compared = re!(
                r"\b(?:above|over|more than|higher than|greater than|below|under|less than|lower than)\b(.*)$"
            )
            .captures(after);
            let grounded = match &compared {
                Some(c) => based(c.get(1)?.as_str()),
                None => based(text),
            };
            if !grounded {
                return None;
            }
            slate.drop_all(re!(rises!()));
            slate.drop_all(re!(falls!()));
            if !slate.harmless(&[]) {
                return None;
            }
            opening = words(text);
            buying = sides(text);
            // The price may be given a name before the percentage.
            let before = text.get(..text.find(found.first()?.as_str())?)?;
            names.extend(words(before));
            for c in re!(r"\b(?:the|a|an|its) ((?:[a-z'-]+ ){0,2}?)price\b").captures_iter(before) {
                set_names.extend(words(c.get(1)?.as_str()));
            }
        }
        steps.push(Step { factor, up, names });
    }
    if steps.is_empty() {
        return None;
    }
    // The amount paid in the end: the one number that is not a percentage.
    let text = given;
    let mut slate = Slate::new(text);
    let found = slate.take(re!(r"(\$\d+(?:\.\d+)?)|\b(\d+(?:\.\d+)?) ([a-z]+)\b"))?;
    let (paid, currency) = match found.get(1)?.as_str() {
        "" => (Q::parse(found.get(2)?)?, unit(found.get(3)?)),
        money => amount(money)?,
    };
    if !paid.positive() || re!(percent!()).is_match(text) || re!(falls!()).is_match(&slate.0) {
        return None;
    }
    // "... for the coat": the thing bought may be named again.
    if let Some(c) =
        re!(r"\bfor (?:the|this|that|a|an|his|her|their) ([a-z-]+)$").captures(&slate.0)
    {
        if among(&opening, c.get(1)?.as_str()) {
            let range = c.get(0)?.range();
            slate.strike(range);
        }
    }
    let later: Vec<&String> = steps.iter().skip(1).flat_map(|s| &s.names).collect();
    let buyer = |w: &str| matches!(w, "customer" | "buyer" | "shopper" | "purchaser" | "client");
    let known = |w: &String| buyer(w) || among(PAYING, w) || among(&later, w);
    // "A staff member": a word for a person after a known buyer's name.
    let said = words(&slate.0);
    let named = |i: usize, w: &String| {
        let person = matches!(
            w.as_str(),
            "member" | "members" | "holder" | "holders" | "person"
        );
        known(w) || person && i > 0 && said.get(i - 1).is_some_and(|before| among(&later, before))
    };
    if !said.iter().enumerate().all(|(i, w)| named(i, w))
        || slate.0.bytes().any(|b| b.is_ascii_digit())
    {
        return None;
    }
    // The question must be about what was paid before any change.
    let mut ask = Slate::new(&p.ask);
    for c in re!(r"\bhow many ([a-z]+)\b|,? in ([a-z]+)$|^in ([a-z]+),").captures_iter(&p.ask) {
        let named: String = c.iter().skip(1).flatten().map(|m| m.as_str()).collect();
        if unit(&named) != currency {
            return None;
        }
        ask.strike(c.get(0)?.range());
    }
    for c in re!(r"\b(?:the|its) ((?:[a-z'-]+ ){0,2}?)price\b").captures_iter(&p.ask) {
        let fits = |w: &String| {
            matches!(
                w.as_str(),
                "cost" | "wholesale" | "purchase" | "trade" | "buying"
            )
        };
        if !words(c.get(1)?.as_str()).iter().all(fits) {
            return None;
        }
    }
    ask.drop_all(re!(
        r"\b(?:originally|initially|at first|first|to begin with)\b"
    ));
    let asked = |w: &String| {
        // "Retailer" is a party, not the "retail" price, so the list is
        // matched exactly.
        (among(ASKING, w) || among(&opening, w))
            && !LISTED.contains(&w.as_str())
            && !among(&set_names, w)
    };
    if !based(&ask.0) || !words(&ask.0).iter().all(asked) || !harmless(&ask.0, &[]) {
        return None;
    }
    // "How much did the supplier pay" turns the buyer and the seller round.
    // The thing bought may stand on either side, so only the one who pays
    // in the question is checked.
    if let (Some((buyer, seller)), Some((subject, _))) = (&buying, sides(&p.ask)) {
        if subject
            .iter()
            .any(|w| seller.contains(w) && !buyer.contains(w))
        {
            return None;
        }
    }
    let mut value = paid;
    for step in &steps {
        value = value.div(step.factor)?;
    }
    // Money that is not a whole amount has no single agreed spelling.
    value.whole().and_then(|n| render(Q::int(n), &p.form))
}
