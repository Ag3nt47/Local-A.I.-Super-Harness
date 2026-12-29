//! A sequence whose rule is told in words, read by role: the opening terms,
//! how many earlier terms a new one draws on, how they are combined, and
//! what is done to the result under each condition. The reading is trusted
//! when the worked examples in the question confirm every branch, or, where
//! there are none, when no branch is told in words with a second reading.
use super::free::{Loose, Slate};
use super::page::ordinal;
use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Combine {
    Single,
    Sum,
    Product,
}

#[derive(Clone, Copy)]
enum Test {
    /// `value mod m == r`, or its negation.
    Residue(i128, i128, bool),
    Above(i128),
    Below(i128),
    Always,
}

/// `value * scale + add`, with any division required to be exact.
#[derive(Clone, Copy)]
struct Expr {
    scale: Q,
    add: i128,
}

/// A condition or an operation found in the rule, with where it stands.
enum Event {
    When(Test),
    Scale(Q),
    Add(i128),
    Keep,
}

macro_rules! thing {
    () => {
        r"(?:terms|numbers|entries|values|ones|members|elements)"
    };
}
macro_rules! one {
    () => {
        r"(?:term|number|entry|value|one|member|element)"
    };
}
/// A mention of the value being worked on, between a verb and its number.
macro_rules! it {
    () => {
        r"(?:it |that |this |them |the (?:sum|total|product|result|term|number|value) |that (?:sum|total|product|result|term) )?"
    };
}

// Words for other ways of making a term; none of them is understood here.
const OTHER: &[&str] = &[
    "prime",
    "composite",
    "digit",
    "digits",
    "larger",
    "smaller",
    "bigger",
    "greater",
    "lesser",
    "position",
    "index",
    "absolute",
    "negative",
    "positive",
    "alternate",
    "alternating",
    "alternately",
    "power",
    "factorial",
    "modulo",
    "mod",
    "quotient",
    "floor",
    "ceiling",
    "nearest",
    "ignoring",
    "skip",
    "skipping",
    "reset",
    "resets",
];

/// The places and values in "the third term is 8 and the fourth term is 6".
fn stated(text: &str) -> Option<(Vec<(usize, i128)>, Slate)> {
    let mut slate = Slate::new(text);
    let mut found: Vec<(usize, Option<usize>, Option<i128>)> = Vec::new();
    for m in re!(
        r"\b(?:the |its )?(?P<ord>[a-z]+(?:-[a-z]+)?|\d+(?:st|nd|rd|th))(?: (?:term|number|entry|value|one|member|element))?\b|(?P<int>-?\b\d+)\b"
    )
    .captures_iter(text)
    {
        let whole = m.get(0)?;
        if let Some(int) = m.name("int") {
            let value = int.as_str().parse::<i128>().ok().filter(|v| v.abs() <= 1_000_000_000)?;
            found.push((whole.start(), None, Some(value)));
            slate.strike(whole.range());
        } else if let Some(place) = ordinal(group(&m, "ord")) {
            found.push((whole.start(), Some(place), None));
            slate.strike(whole.range());
        }
    }
    // Places and values must alternate, whichever comes first.
    let mut pairs = Vec::new();
    for pair in found.chunks(2) {
        match pair {
            [(_, Some(place), None), (_, None, Some(value))]
            | [(_, None, Some(value)), (_, Some(place), None)] => pairs.push((*place, *value)),
            _ => return None,
        }
    }
    (!pairs.is_empty()).then_some((pairs, slate))
}

struct Rule {
    window: usize,
    combine: Combine,
    branches: Vec<(Test, Expr)>,
    /// Branches whose wording could be read two ways ("half the sum plus 1").
    unsure: Vec<bool>,
}

impl Rule {
    /// The next term and which branch made it.
    fn next(&self, terms: &[i128]) -> Option<(i128, usize)> {
        let window = terms.get(terms.len().checked_sub(self.window)?..)?;
        let value = match self.combine {
            Combine::Single => *window.last()?,
            Combine::Sum => window.iter().try_fold(0_i128, |a, &b| a.checked_add(b))?,
            Combine::Product => window.iter().try_fold(1_i128, |a, &b| a.checked_mul(b))?,
        };
        let holds = |test: &Test| match *test {
            Test::Residue(m, r, negate) => (value.rem_euclid(m) == r) != negate,
            Test::Above(n) => value > n,
            Test::Below(n) => value < n,
            Test::Always => false,
        };
        // Exactly one test may hold; overlapping tests would need an order.
        let mut hits = (0..self.branches.len())
            .filter(|&i| self.branches.get(i).is_some_and(|(test, _)| holds(test)));
        let at = match (hits.next(), hits.next()) {
            (Some(at), None) => at,
            (None, _) => self
                .branches
                .iter()
                .position(|(test, _)| matches!(test, Test::Always))?,
            _ => return None,
        };
        let expr = self.branches.get(at)?.1;
        let scaled = value.checked_mul(expr.scale.n)?;
        if scaled % expr.scale.d != 0 {
            return None;
        }
        Some(((scaled / expr.scale.d).checked_add(expr.add)?, at))
    }
}

/// Read the rule from the statements that tell it.
fn rule(text: &str) -> Option<Rule> {
    // "Even places" test where a term stands, not what it is.
    if re!(
        r"\b(?:even|odd)(?:-numbered|-indexed| numbered| indexed| (?:term|entry|step) (?:number|position|index)| places?| positions?| index(?:es)?| steps?)\b"
    )
    .is_match(text)
    {
        return None;
    }
    let mut slate = Slate::new(text);
    // How many earlier terms a new term is made from.
    let mut windows: Vec<usize> = Vec::new();
    let several = [
        re!(
            r"\b(?:the |its )?(?:(\d+)|both|pair of) ",
            thing!(),
            r" (?:that |which )?(?:come |came |stand |lie |are |appear )?(?:immediately |directly |just |right |straight )?(?:before|preceding|ahead of|prior to|precede|precedes|preceded)(?: it| that| them)?\b"
        ),
        re!(
            r"\b(?:the |its )?(?:immediately |directly )?(?:previous|preceding|prior|last|latest|foregoing) (\d+) ",
            thing!(),
            r"\b"
        ),
        re!(
            r"\b(?:the |its )?(\d+) (?:immediately |directly )?(?:previous|preceding|prior|last|latest|foregoing) ",
            thing!(),
            r"\b"
        ),
        re!(r"\b(?:the |its )?(\d+) (?:immediate )?predecessors\b"),
    ];
    for pattern in several {
        while let Some(found) = slate.take(pattern) {
            let stated = found.get(1)?;
            windows.push(if stated.is_empty() {
                2
            } else {
                usize::try_from(count(stated)?).ok()?
            });
        }
    }
    let single = [
        re!(
            r"\b(?:the |its )?",
            one!(),
            r" (?:that |which )?(?:comes |came |stands |is )?(?:immediately |directly |just |right |straight )?(?:before|preceding)(?: it| that)?\b"
        ),
        re!(
            r"\b(?:the |its )?(?:immediately |directly )?(?:previous|preceding|prior|last|latest|foregoing) ",
            one!(),
            r"\b"
        ),
        re!(r"\b(?:the |its )?(?:immediate )?predecessor\b"),
    ];
    for pattern in single {
        while slate.take(pattern).is_some() {
            windows.push(1);
        }
    }
    let window = *windows.first()?;
    // "An even term" is the sum's parity only when one term is looked at.
    if window > 1 && re!(r"\b(?:even|odd) (?:terms?|entry|entries)\b").is_match(text) {
        return None;
    }
    if windows.iter().any(|&w| w != window) || !(1..=4).contains(&window) {
        return None;
    }
    // "those two terms": a later mention must agree with the window.
    while let Some(found) = slate.take(re!(
        r"\b(?:those|these|the|both|both of the) (\d+)(?: ",
        thing!(),
        r")?\b"
    )) {
        (usize::try_from(count(found.get(1)?)?).ok() == Some(window)).then_some(())?;
    }
    if window == 2 {
        slate.drop_all(re!(
            r"\b(?:the|that|this) pair\b|\bboth(?: of them| ",
            thing!(),
            r")?\b"
        ));
    }
    // Operations and conditions, in the order they are told.
    let mut events: Vec<(usize, Event)> = Vec::new();
    let mut note = |slate: &mut Slate,
                    pattern: &crate::harness::pattern::Regex,
                    make: &dyn Fn(&regex::Captures) -> Option<Event>|
     -> Option<()> {
        loop {
            let (range, event) = {
                let Some(c) = pattern.captures(&slate.0) else {
                    return Some(());
                };
                (c.get(0)?.range(), make(&c)?)
            };
            events.push((range.start, event));
            slate.strike(range);
        }
    };
    let number = |c: &regex::Captures| {
        c.iter()
            .skip(1)
            .flatten()
            .find_map(|m| count(m.as_str()))
            .filter(|n| *n <= 1_000_000)
    };
    note(
        &mut slate,
        re!(r"\b(not )?(?:exactly )?(?:divisible by|a multiple of|multiples? of) (\d+)\b"),
        &|c| {
            let m = count(c.get(2)?.as_str()).filter(|&m| m >= 2)?;
            Some(Event::When(Test::Residue(m, 0, c.get(1).is_some())))
        },
    )?;
    note(
        &mut slate,
        re!(
            r"\b(\d+|one) (?:more|greater|larger|bigger|higher) than\b|\bplus (\d+|one)\b|\badd(?:s|ing|ed)? (\d+|one)\b|\b(\d+|one) (?:is |are |gets |being |has been )?added\b|\bincreas(?:e|ed|es|ing) ",
            it!(),
            r"by (\d+)\b|\bgo(?:es)? up by (\d+)\b|\braise[ds]? ",
            it!(),
            r"by (\d+)\b"
        ),
        &|c| Some(Event::Add(number(c)?)),
    )?;
    note(
        &mut slate,
        re!(
            r"\b(\d+|one) (?:less|fewer|smaller|lower) than\b|\bminus (\d+|one)\b|\bsubtract(?:s|ing|ed)? (\d+|one)\b|\b(\d+|one) (?:is |are |gets |being |has been )?(?:subtracted|taken away|taken off|deducted|removed)\b|\b(?:decreas|reduc)(?:e|ed|es|ing) ",
            it!(),
            r"by (\d+)\b|\btakes? away (\d+)\b|\blower(?:s|ed)? ",
            it!(),
            r"by (\d+)\b"
        ),
        &|c| Some(Event::Add(number(c)?.checked_neg()?)),
    )?;
    note(
        &mut slate,
        re!(
            r"\b(?:half|halved|halve|halving|halves)\b(?: of)?|\b(?:a|one|1) (third|quarter)\b(?: of)?|\bdivid(?:e|ed|ing) ",
            it!(),
            r"by (\d+)\b|\bover (\d+)\b"
        ),
        &|c| {
            let by = match (c.get(1).map(|m| m.as_str()), c.get(2).or(c.get(3))) {
                (Some("third"), _) => 3,
                (Some(_), _) => 4,
                (None, Some(n)) => count(n.as_str()).filter(|&n| (2..=1000).contains(&n))?,
                (None, None) => 2,
            };
            Some(Event::Scale(Q::new(1, by)?))
        },
    )?;
    note(
        &mut slate,
        re!(
            r"\b(?:twice|double[ds]?|doubling)\b|\b(triple[ds]?|tripling|thrice)\b|\b(\d+) times\b|\btimes (\d+)\b|\bmultipl(?:y|ied|ying|ies) ",
            it!(),
            r"by (\d+)\b"
        ),
        &|c| {
            let by = match (c.get(1), c.get(2).or(c.get(3)).or(c.get(4))) {
                (Some(_), _) => 3,
                (None, Some(n)) => count(n.as_str()).filter(|&n| (2..=1000).contains(&n))?,
                (None, None) => 2,
            };
            Some(Event::Scale(Q::int(by)))
        },
    )?;
    note(
        &mut slate,
        re!(
            r"\b(?:the (?:sum|total|product|result|term)|it) itself\b|\bunchanged\b|\bas it (?:is|stands)\b|\bleft alone\b"
        ),
        &|_| Some(Event::Keep),
    )?;
    note(&mut slate, re!(r"\beven\b"), &|_| {
        Some(Event::When(Test::Residue(2, 0, false)))
    })?;
    note(&mut slate, re!(r"\bodd\b"), &|_| {
        Some(Event::When(Test::Residue(2, 1, false)))
    })?;
    note(
        &mut slate,
        re!(
            r"\b(?:greater|more|larger|bigger|higher) than (\d+)\b|\b(?:exceeds|above|over) (\d+)\b"
        ),
        &|c| Some(Event::When(Test::Above(number(c)?))),
    )?;
    note(
        &mut slate,
        re!(r"\b(?:less|smaller|lower) than (\d+)\b|\b(?:below|under) (\d+)\b"),
        &|c| Some(Event::When(Test::Below(number(c)?))),
    )?;
    note(
        &mut slate,
        re!(r"\bat least (\d+)\b|\b(\d+) or (?:more|greater|above)\b"),
        &|c| Some(Event::When(Test::Above(number(c)? - 1))),
    )?;
    note(
        &mut slate,
        re!(r"\bat most (\d+)\b|\b(\d+) or (?:less|fewer|below)\b"),
        &|c| Some(Event::When(Test::Below(number(c)? + 1))),
    )?;
    note(
        &mut slate,
        re!(r"\b(?:otherwise|if not|else|in (?:every|all|any) other cases?|in the other case)\b"),
        &|_| Some(Event::When(Test::Always)),
    )?;
    events.sort_by_key(|(at, _)| *at);
    // Each stated condition must be one that was understood.
    let marks = re!(r"\b(?:if|when|whenever|where|in case)\b")
        .find_iter(&slate.0)
        .count();
    let tests = events
        .iter()
        .filter(|(_, e)| matches!(e, Event::When(test) if !matches!(test, Test::Always)))
        .count();
    if marks != 0 && marks != tests {
        return None;
    }
    slate.drop_all(re!(r"\b(?:if|when|whenever|where|in case)\b"));
    // How the earlier terms are combined, from the words left over.
    let adds = re!(r"\b(?:sum|sums|summed|add|adds|added|adding|total|totals|totalled|totaled)\b")
        .is_match(&slate.0);
    let multiplies =
        re!(r"\b(?:product|multiply|multiplies|multiplied|multiplying)\b").is_match(&slate.0);
    let combine = match (window, adds, multiplies) {
        (1, false, false) => Combine::Single,
        (2.., true, false) => Combine::Sum,
        (2.., false, true) => Combine::Product,
        _ => return None,
    };
    slate.drop_all(re!(
        r"\b(?:sum|sums|summed|add|adds|added|adding|total|totals|totalled|totaled|product|multiply|multiplies|multiplied|multiplying)\b(?: up| together)?"
    ));
    slate.drop_all(re!(
        r"\b(?:every|each|all|any)(?: (?:later|subsequent|following|further|new|next|successive))? (?:term|number|entry|one)s?(?: (?:after|beyond|past|following|from|starting from|starting with) (?:that|this|these|those|them|the (?:first|second|third|fourth)(?: \d+)?(?: terms?| one)?)(?: on| onwards?| onward)?)?\b"
    ));
    slate.drop_all(re!(
        r"\b(?:from then on|from there on|thereafter|after that|subsequently|(?:the|a) (?:new|next|following|resulting) (?:term|number|one|entry)|together|then|(?:is |are )?equal to|equals)\b"
    ));
    // "halve it when even or add 3 when odd": the branches are alternatives.
    slate.drop_all(re!(r"\bor\b"));
    let other: Vec<String> = OTHER.iter().map(|w| w.to_string()).collect();
    if !slate.harmless(&other) {
        return None;
    }
    // A rule is told in few words; one outside them may be a rule not read.
    const TELLING: &[&str] = &[
        "a",
        "an",
        "and",
        "the",
        "is",
        "are",
        "be",
        "it",
        "its",
        "of",
        "on",
        "to",
        "by",
        "from",
        "in",
        "for",
        "as",
        "with",
        "that",
        "this",
        "their",
        "them",
        "they",
        "those",
        "these",
        "which",
        "while",
        "whereas",
        "but",
        "so",
        "has",
        "have",
        "get",
        "gets",
        "got",
        "give",
        "gives",
        "giving",
        "given",
        "take",
        "takes",
        "taken",
        "taking",
        "made",
        "make",
        "makes",
        "built",
        "build",
        "formed",
        "form",
        "found",
        "find",
        "determined",
        "determine",
        "computed",
        "compute",
        "calculated",
        "calculate",
        "obtained",
        "obtain",
        "produced",
        "produce",
        "generated",
        "defined",
        "worked",
        "work",
        "out",
        "depends",
        "depend",
        "term",
        "terms",
        "sequence",
        "number",
        "value",
        "result",
        "rule",
        "follows",
        "follow",
        "way",
        "case",
        "becomes",
        "become",
        "comes",
        "come",
        "just",
        "simply",
        "here",
        "how",
        "what",
        "you",
        "we",
        "write",
        "written",
        "down",
        "set",
        "let",
        "using",
        "use",
        "used",
        "like",
    ];
    let told = slate
        .0
        .split(|ch: char| !ch.is_ascii_alphabetic())
        .all(|w| w.is_empty() || TELLING.contains(&w));
    if !told {
        return None;
    }
    // Group the operations under their conditions: either every condition
    // comes before its operations or every one comes after.
    let leads = matches!(events.first(), Some((_, Event::When(_))));
    let mut branches: Vec<(Option<Test>, Vec<&Event>)> = Vec::new();
    for (_, event) in &events {
        match (event, leads) {
            (Event::When(test), true) => branches.push((Some(*test), Vec::new())),
            (Event::When(test), false) => match branches.last_mut() {
                Some((slot @ None, _)) => *slot = Some(*test),
                _ => return None,
            },
            (op, true) => branches.last_mut()?.1.push(op),
            (op, false) => match branches.last_mut() {
                Some((None, ops)) => ops.push(op),
                _ => branches.push((None, vec![op])),
            },
        }
    }
    let conditional = events.iter().any(|(_, e)| matches!(e, Event::When(_)));
    if branches.is_empty() && combine != Combine::Single {
        // "The sum of the two terms before it", with nothing done to it.
        branches.push((None, Vec::new()));
    }
    let mut read = Vec::new();
    let mut unsure = Vec::new();
    for (test, ops) in branches {
        let mut expr = Expr {
            scale: Q::int(1),
            add: 0,
        };
        let (mut scaled, mut added, mut kept) = (false, false, false);
        for op in &ops {
            match op {
                Event::Scale(q) if !scaled => (expr.scale, scaled) = (*q, true),
                Event::Add(n) if !added => (expr.add, added) = (*n, true),
                Event::Keep if !kept => kept = true,
                _ => return None,
            }
        }
        // A branch must say what it does, and a condition needs a result.
        if kept && (scaled || added) || conditional && ops.is_empty() {
            return None;
        }
        let test = match (test, conditional) {
            (Some(test), _) => test,
            (None, false) => Test::Always,
            (None, true) => return None,
        };
        read.push((test, expr));
        // "Three times that term plus 1" is read one way; "half the sum
        // plus 1" is not.
        let plain = expr.scale.d == 1 && matches!(ops.first(), Some(Event::Scale(_)));
        unsure.push(scaled && added && !plain);
    }
    let fallbacks = read
        .iter()
        .filter(|(test, _)| matches!(test, Test::Always))
        .count();
    (!read.is_empty() && read.len() <= 6 && fallbacks <= 1).then_some(Rule {
        window,
        combine,
        branches: read,
        unsure,
    })
}

pub(super) fn solve(p: &Loose) -> Option<String> {
    let (first, rest) = p.facts.split_first()?;
    // The opening terms: by place, or as a list in order.
    let mut opening = Slate::new(first);
    let told = opening.take(re!(
        r"\bfirst (\d+) (?:terms|numbers|entries|values|members|elements)\b"
    ));
    // "Start a sequence with ...": an opening verb, not a point in time.
    opening.drop_all(re!(r"^(?:start|begin|open) "));
    let mut terms: Vec<i128> = Vec::new();
    if let (None, Some((pairs, slate))) = (&told, stated(first)) {
        for (i, (place, value)) in pairs.into_iter().enumerate() {
            (place == i + 1).then_some(())?;
            terms.push(value);
        }
        opening = slate;
    } else {
        while let Some(found) = opening.take(re!(r"-?\b\d+\b")) {
            let value = found.first()?.parse::<i128>().ok()?;
            (value.abs() <= 1_000_000_000).then_some(())?;
            terms.push(value);
        }
    }
    if let Some(told) = told {
        (usize::try_from(count(told.get(1)?)?).ok() == Some(terms.len())).then_some(())?;
    }
    if terms.is_empty()
        || terms.len() > 8
        || !re!(r"\b(?:sequence|series|progression|list|chain)\b").is_match(first)
        || !opening.harmless(&[])
    {
        return None;
    }
    // Worked examples are statements of place and value with no rule words.
    let mut checks: Vec<(usize, i128)> = Vec::new();
    let mut telling = String::new();
    for fact in rest {
        let ruled = re!(
            r"\b(?:if|when|whenever|even|odd|otherwise|every|each|before|previous|preceding)\b"
        )
        .is_match(fact);
        match (ruled, stated(fact)) {
            (false, Some((pairs, mut slate))) => {
                slate.drop_all(re!(
                    r"\b(?:so|thus|hence|therefore|for example|for instance|that makes|this makes|that gives|this gives|that means|this means|as a check|to illustrate|which makes|which gives|is|are|equals|and|comes out (?:as|at)|works out (?:as|at)|as|to be|being|while|then)\b"
                ));
                if !slate.harmless(&[]) {
                    return None;
                }
                checks.extend(pairs);
            }
            _ => {
                telling.push_str(fact);
                telling.push_str(" ; ");
            }
        }
    }
    let rule = rule(&telling)?;
    if terms.len() < rule.window {
        return None;
    }
    // "Is the 12th term even?" is not answered by the term.
    if re!(r"^(?:is|does|was|will|are) |\b(?:even|odd)\b").is_match(p.ask.trim_start()) {
        return None;
    }
    let mut ask = Slate::new(&p.ask);
    let target = match ask.take(re!(r"\bterm (?:number |no\. )?(\d+)\b")) {
        Some(found) => usize::try_from(count(found.get(1)?)?).ok()?,
        None => {
            let (range, place) = re!(
                r"\b(?:the )?([a-z]+(?:-[a-z]+)?|\d+(?:st|nd|rd|th)) (?:term|number|entry|value|member|element)\b"
            )
            .captures_iter(&p.ask)
            .find_map(|c| Some((c.get(0)?.range(), ordinal(c.get(1)?.as_str())?)))?;
            ask.strike(range);
            place
        }
    };
    let other: Vec<String> = OTHER.iter().map(|w| w.to_string()).collect();
    const PLACED: &[&str] = &["sequence", "series", "list", "term"];
    if !ask.harmless(&other) || !p.settled(&ask.0, PLACED) {
        return None;
    }
    let reach = checks.iter().map(|&(at, _)| at).chain([target]).max()?;
    if target == 0 || reach > 20_000 || checks.iter().any(|&(at, _)| at == 0) {
        return None;
    }
    // Which branch made each computed term, to see what the examples cover.
    let given = terms.len();
    let mut made: Vec<usize> = Vec::new();
    while terms.len() < reach {
        let (next, branch) = rule.next(&terms)?;
        terms.push(next);
        made.push(branch);
    }
    if checks.iter().any(|&(at, v)| terms.get(at - 1) != Some(&v)) {
        return None;
    }
    let covered = |branch: usize| {
        checks
            .iter()
            .any(|&(at, _)| at > given && made.get(at - given - 1) == Some(&branch))
    };
    // Without an example every branch must be told in only one way, and
    // the branches must leave no case open.
    let sure = checks.is_empty() && !rule.unsure.contains(&true) && rule.branches.len() <= 2;
    // An example must bear on the rule, and settle any branch in doubt.
    let settled = |branch: usize| covered(branch) || rule.unsure.get(branch) == Some(&false);
    if !(sure || (0..rule.branches.len()).any(covered)) || !(0..rule.branches.len()).all(settled) {
        return None;
    }
    let answer = *terms.get(target - 1)?;
    match (&p.form, answer < 0) {
        (Form::Number, true) => Some(answer.to_string()),
        _ => render(Q::int(answer), &p.form),
    }
}
