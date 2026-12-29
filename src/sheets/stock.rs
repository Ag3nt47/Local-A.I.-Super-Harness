//! A stock book checked against a count: opening figures, a log of coded
//! movements, and the items whose count is not what the log leaves.

use super::stock_log::{book, count_first, directions, Book, Entry};
use super::{json_reply, names, prose_from, Kind, Page};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "each",
    "every",
    "then",
    "also",
    "too",
    "both",
    "whole",
    "first",
    "last",
    "next",
    "more",
    "less",
    "further",
    "another",
    "other",
    "same",
    "when",
    "if",
    "where",
    "once",
    "after",
    "before",
    "while",
    "but",
    "still",
    "again",
    "total",
    "totals",
    "add",
    "adds",
    "added",
    "adding",
    "count",
    "counts",
    "counted",
    "counting",
    "top",
    "bottom",
    "since",
    "until",
    "different",
    "because",
    "per",
    "minus",
    "plus",
    "earliest",
    "oldest",
    "latest",
    "newest",
    "between",
    "extra",
    "second",
    "increases",
    "decreases",
    "base",
    "off",
];

const REFS: &[&str] = &[
    "item",
    "log",
    "count",
    "shelf",
    "stock",
    "unit",
    "code",
    "opening",
    "movement",
    "entry",
    "difference",
    "figure",
    "line",
    "book",
    "balance",
    "answer",
    "reply",
    "object",
    "key",
    "value",
    "number",
    "list",
    "name",
    "record",
    "amount",
    "quantity",
    "expected",
    "physical",
    "article",
    "product",
    "good",
    "resulting",
];

/// How many items come out as counted under one reading of the codes.
struct Reading<'a> {
    /// 1, -1 or 0 for each code: what it does to the stock.
    signs: Vec<(&'a str, i128)>,
    forward: bool,
}

fn worked<'a>(book: &Book<'a>, reading: &Reading) -> Option<Vec<(&'a str, i128)>> {
    let mut stock: Vec<(&str, i128)> = book.lists.first()?.1.clone();
    let mut shift = |item: &str, by: i128| -> Option<()> {
        let slot = stock.iter_mut().find(|(name, _)| *name == item)?;
        slot.1 = slot.1.checked_add(by)?;
        Some(())
    };
    for entry in &book.log {
        match entry {
            Entry::One(code, item, n) => {
                let sign = reading.signs.iter().find(|(c, _)| c == code)?.1;
                shift(item, sign * n)?;
            }
            Entry::Move(_, from, to, n) => {
                let (from, to) = if reading.forward {
                    (from, to)
                } else {
                    (to, from)
                };
                shift(from, -*n)?;
                shift(to, *n)?;
            }
        }
    }
    Some(stock)
}

fn agreeing(book: &Book, reading: &Reading) -> Option<usize> {
    let stock = worked(book, reading)?;
    let count = &book.lists.get(1)?.1;
    Some(
        stock
            .iter()
            .filter(|(item, n)| count.iter().any(|(i, c)| i == item && c == n))
            .count(),
    )
}

pub(super) fn solve(page: &Page) -> Option<String> {
    if page
        .lines
        .iter()
        .filter(|l| l.contains('=') || l.contains(':'))
        .count()
        < 2
    {
        return None;
    }
    let book = book(page)?;
    let (opening_label, opening) = book.lists.first()?;
    let (count_label, count) = book.lists.get(1)?;
    // The same items on both lists, each once.
    let once = |list: &Vec<(&str, i128)>| {
        list.iter()
            .enumerate()
            .all(|(i, a)| !list.iter().skip(i + 1).any(|b| a.0 == b.0))
    };
    if opening.len() != count.len()
        || opening.len() > 40
        || !once(opening)
        || !opening
            .iter()
            .all(|(item, _)| count.iter().any(|(i, _)| i == item))
    {
        return None;
    }
    let mut codes: Vec<&str> = Vec::new();
    let mut moves: Vec<&str> = Vec::new();
    for entry in &book.log {
        let (code, list) = match entry {
            Entry::One(code, ..) => (*code, &mut codes),
            Entry::Move(code, ..) => (*code, &mut moves),
        };
        if !list.contains(&code) {
            list.push(code);
        }
    }
    if codes.len() > 8 || codes.iter().any(|c| moves.contains(c)) {
        return None;
    }
    let prose = prose_from(book.rest.iter().copied())?;
    if !json_reply(&prose, false) {
        return None;
    }
    if codes
        .iter()
        .chain(&moves)
        .any(|code| !prose.sents.iter().any(|s| names(s, code)))
    {
        return None;
    }
    for s in &prose.sents {
        s.takes(re!(r"(?-u)\bthere (?:should|ought to) (?:have been|be)\b"));
    }
    // "Start from the opening stock and work through the log in order."
    for s in &prose.sents {
        s.takes(re!(r"(?-u)\bin the order (?:in which )?(?:they|things|it|we) (?:were made|were written|were entered|took place|happened|came in|occurred|wrote them)\b|\bwhat (?:we|i|they|was) (?:actually )?counted\b|\b(?:oldest|earliest) (?:one |entry )?first\b"));
    }
    for s in &prose.sents {
        let from = s.has(re!(r"(?-u)\b(?:opening|start\w*|begin\w*|initial)\b"));
        let log = s.has(re!(r"(?-u)\b(?:log|entries|movements|ledger|lines|what happened|transactions|everything (?:in|on|that|you)|records?)\b"));
        let walk = s.has(re!(
            r"(?-u)\b(?:start|begin|take|run|work|apply|go|plus|with|then|add|follow|expected)\b"
        ));
        // "Then all of this happened, in this order."
        let told = s.has(re!(
            r"(?-u)^(?:then |after that,? )?(?:all (?:of )?)?(?:this|these things|the following) happened,?(?: in (?:this|that|the same) order)?$"
        ));
        if told {
            s.touch(&["all", "then", "order"]);
            s.vouch();
        }
        if from && log && walk {
            s.touch(&["order"]);
        }
    }
    let said = directions(&prose, &codes, &moves)?;
    let first = count_first(&prose, opening_label, count_label)?;
    // Only the items that are out: said so, and nowhere asked of every item.
    let mut only = false;
    for s in &prose.sents {
        let narrow = re!(
            r"(?-u)\b(?:differ|differs|differed|differing|differences?|different (?:from|to|than|count|number|figure|total|amount|value)|disagree\w*|mismatch\w*|discrepan\w+|(?:not|\w+n't)(?: \w+)? (?:what|agree|match|equal|the same|tally|tie|add up|balance|line up|square|appear|include|list|be (?:listed|included|stated|reported|shown|given|mentioned)|show)|(?:is|are|look\w*|seem\w*|go\w*|be) wrong|wrong (?:items?|ones?|counts?)|out of line|non-?zero|(?:not|isn't|other than) (?:0|zero|nil)|only|just|dont put in|(?:leave|left|leaving) (?:\w+ )?out|omit\w*|skip\w*|exclud\w+)\b"
        );
        // Leaving out has to be about the items or how they compare.
        let about = s.has(re!(
            r"(?-u)\b(?:items?|things?|differ\w*|disagree\w*|agree\w*|match\w*|mismatch\w*|discrepan\w+|wrong|right|correct|json|zero|0|line up|tally|balance|equal|non-?zero|same)\b"
        ));
        // "Tell me the difference from last year" compares something else.
        let ours = s.has(re!(
            r"(?-u)\b(?:items?|things?|ones?|articles?|products?|goods|those|which|what|where|whose|that|json|counts?|counted|shelf|expected|0|zero|nothing|any|book|books|stock)\b"
        ));
        let out = about && ours && s.has(narrow);
        for n in s
            .nums
            .iter()
            .filter(|n| n.kind == Kind::Plain && n.value == 0)
        {
            if re!(r"(?-u)\b(?:not|isn't|other than) $").is_match(s.before(n.from, 12)) {
                s.use_num(n);
            }
        }
        if out {
            s.takes(narrow);
        }
        for m in re!(r"(?-u)\b(?:all|every|each)(?: of)?(?: the)? (?:single )?items?\b")
            .find_iter(&s.low)
        {
            let narrowed =
                re!(r"(?-u)^,? (?:where|whose|that|which|with|for which|in which|on which)\b")
                    .is_match(s.after(m.end(), 12));
            if !narrowed {
                return None;
            }
        }
        if s.has(re!(
            r"(?-u)\b(?:absolute|magnitude|unsigned|percent\w*|ratio|sorted|order of size)\b"
        )) {
            return None;
        }
        // "Members of staff are not to appear" is about something else.
        let whose = s.has(re!(
            r"(?-u)\b(?:items?|things?|articles?|products?|goods|parts?|kinds?|ones?|any|anything|those|that|which|what|where|rest|others?|match\w*|agree\w*|right|correct|differ\w*|zero|difference\w*|json)\b"
        ));
        let shown = re!(
            r"(?-u)\b(?:not|\w+n't)(?: \w+){0,3}? (?:appear|be (?:listed|included|shown|stated))\b"
        );
        if s.has(shown) && !whose {
            return None;
        }
        if out {
            only = true;
            s.touch(&[
                "wrong", "error", "errors", "mistake", "mistakes", "not", "no", "don't", "doesn't",
                "isn't", "aren't", "nothing", "none",
            ]);
        }
    }
    if !only {
        return None;
    }
    for s in &prose.sents {
        // Counts of things in passing: "the five items".
        for n in s.nums.iter().filter(|n| n.kind == Kind::Word) {
            let noun = s.after(n.to, 12);
            if n.value == opening.len() as i128
                && re!(r"(?-u)^ (?:items?|lines?|kinds?|things)\b").is_match(noun)
            {
                s.use_num(n);
            }
        }
    }
    if re!(r"(?i-u)\b(?:clos\w+|end|ending|final|last|after)\b").is_match(opening_label) {
        return None;
    }
    let values: Vec<&str> = opening.iter().map(|(item, _)| *item).collect();
    // The lists' own labels name them: "the Friday count".
    let labels = format!("{opening_label} {count_label}").to_ascii_lowercase();
    let mut refs: Vec<&str> = REFS.to_vec();
    refs.extend(
        labels
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| w.len() > 3),
    );
    // "List the items that agree": the other half of the shelf.
    let agree = re!(
        r"(?-u)\b(?:items?|ones|articles|goods|lines|skus|parts) (?:match|agree)$|\b(?:that|which) (?:match|agree|tally|balance)\b"
    );
    let same_count = re!(
        r"(?-u)\b(?:whose|where)\b[ -~]* (?:match(?:es)?|agrees?|equals?|is the same as|tall(?:y|ies))\b"
    );
    let kept = re!(
        r"(?-u)\b(?:not|don't|skip|left|leave|leaving|omit\w*|\w+n't|dont|never|without|ignor\w+|exclud\w+|drop)\b"
    );
    if prose
        .sents
        .iter()
        .any(|s| (s.has(agree) || s.has(same_count)) && !s.has(kept))
    {
        return None;
    }
    if prose.against(re!(
        r"(?-u)\bcop(?:y|ies)\b|\b(?:since|from|with|at) (?:the )?clos(?:e|ing)\b|\b(?:is|are) what (?:the|our|we|my|it)\b|\bcame out of\b|\bputs? (?:them|it) out of\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:doesn't|don't|do not|does not|doesnt|dont|didn't) (?:match|agree|tally|add up|balance|line up)\b|\b(?:is|are|was|were) not (?:the same as |equal to )?what\b|\b(?:isn't|aren't) what\b|\b(?:must|should|shall|need|do|are|is) not (?:to )?(?:be )?(?:appear|stated|listed|shown|included|mentioned|named|in the)\b|\b(?:shouldn't|needn't) (?:be )?(?:appear|stated|listed|shown|included|mentioned)\b|\band no others\b|\bdifference is not 0\b|\b(?:do not|don't) (?:list|show|include|mention|name) (?:items|ones|anything|the)\b|\b(?:no|without a) (?:difference|discrepancy|variance|mismatch)\b"
    )) {
        return None;
    }
    if !prose.settled(BASE, &refs, &values) {
        return None;
    }
    // The count bears the reading out: of all the ways to take the codes
    // the wording leaves open, one makes the most items agree, and no code
    // the wording did settle would do better turned round.
    let open: Vec<usize> = (0..said.len())
        .filter(|&i| said.get(i).is_some_and(|s| s.1.is_none()))
        .collect();
    if open.len() > 4 {
        return None;
    }
    // `way` holds a digit of base three for each open code; a code left open
    // may also do nothing.
    let reading = |way: usize, flip: Option<usize>, forward: bool| Reading {
        signs: said
            .iter()
            .enumerate()
            .map(|(i, (code, up))| {
                let sign = match open.iter().position(|&o| o == i) {
                    Some(k) => (0..k).fold(way, |w, _| w / 3) as i128 % 3 - 1,
                    None if up.unwrap_or(false) != (flip == Some(i)) => 1,
                    None => -1,
                };
                (*code, sign)
            })
            .collect(),
        forward,
    };
    let mut best: Option<(usize, usize)> = None;
    let mut tied = false;
    for way in 0..open.iter().fold(1usize, |all, _| all * 3) {
        let score = agreeing(&book, &reading(way, None, true))?;
        match best {
            Some((top, _)) if score < top => {}
            Some((top, _)) if score == top => tied = true,
            _ => {
                best = Some((score, way));
                tied = false;
            }
        }
    }
    let (score, way) = best?;
    let idle = reading(way, None, true)
        .signs
        .iter()
        .any(|(_, sign)| *sign == 0);
    if tied || idle || score < 2 {
        return None;
    }
    let turned = (0..said.len())
        .filter(|i| !open.contains(i))
        .map(|i| agreeing(&book, &reading(way, Some(i), true)))
        .chain(
            std::iter::once(agreeing(&book, &reading(way, None, false)))
                .filter(|_| !moves.is_empty()),
        );
    for other in turned {
        if other? > score {
            return None;
        }
    }
    let stock = worked(&book, &reading(way, None, true))?;
    let mut out = serde_json::Map::new();
    for (item, held) in count {
        let (_, due) = stock.iter().find(|(name, _)| name == item)?;
        let gap = if first { held - due } else { due - held };
        if gap != 0 {
            out.insert(
                item.to_string(),
                serde_json::Value::from(i64::try_from(gap).ok()?),
            );
        }
    }
    serde_json::to_string(&serde_json::Value::Object(out)).ok()
}
