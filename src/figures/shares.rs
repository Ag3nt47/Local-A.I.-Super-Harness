//! Several stocks held in one ratio, changed by stated amounts and then held
//! in another, read by role: the two ratios in the order they are told, the
//! names they apply to, and each amount with the verb that says whether it
//! left or arrived.
use super::free::{unbracket, Loose, Slate};
use super::*;

macro_rules! ratio {
    () => {
        r"\b\d+(?:\.\d+)?(?: ?(?::|to) ?\d+(?:\.\d+)?)+\b"
    };
}
macro_rules! leaving {
    () => {
        concat!(
            r"\b(?:used up|used|uses up|uses|use up|sold off|sold|sells off|sells|sell|consumed|consumes|removed|removes",
            r"|eaten|eats|spent|spends|lost|loses|shipped out|shipped|ships out|ships|dispatched|dispatches|discarded",
            r"|discards|withdrawn|withdraws|drained|taken (?:out|away|off)|takes (?:out|away)|given away|gives away",
            r"|thrown (?:out|away)|throws (?:out|away)|poured away|sent out|sends out|gone|goes|went)\b"
        )
    };
}
macro_rules! arriving {
    () => {
        concat!(
            r"\b(?:delivered|delivery|deliveries|added|adds|add|bought|buys|buy|received|receives|restocked|restocks",
            r"|purchased|purchases|supplied|acquired|acquires|arrived|arrives|arrive|gained|gains|brought in|brings in",
            r"|taken in|takes in|topped up|come in|comes in|came in)\b"
        )
    };
}

#[derive(Default)]
struct Stocks {
    items: Vec<String>,
    before: Vec<Q>,
    /// Signed change of each stock, in `unit`.
    change: Vec<Q>,
    after: Vec<Q>,
    unit: String,
}

fn parts(text: &str) -> Option<Vec<Q>> {
    re!(r" ?(?::|to) ?")
        .split(text)
        .map(|n| Q::parse(n).filter(|q| q.positive()))
        .collect()
}

/// The first and last word of a name, counted in words of the text.
type Span = (usize, usize);
/// A list of names and where it stands in the text.
type Listing = (std::ops::Range<usize>, Vec<String>);

/// Lists of names such as "flour, sugar and butter" or "oak to pine", with
/// where each stands in the text. A name may run to two words, so every
/// way of cutting a run of words into names is offered.
fn lists(text: &str) -> Vec<Listing> {
    let words: Vec<Span> = re!(r"[a-z][a-z-]*")
        .find_iter(text)
        .map(|m| (m.start(), m.end()))
        .collect();
    let word = |i: usize| words.get(i).and_then(|&(from, to)| text.get(from..to));
    // What stands between one word and the next.
    let gap = |i: usize| match (words.get(i), words.get(i + 1)) {
        (Some(&(_, end)), Some(&(start, _))) => text.get(end..start).unwrap_or("."),
        _ => ".",
    };
    let mut found = Vec::new();
    for start in 0..words.len() {
        for ranged in [false, true] {
            // Partial lists: the next word, the names so far, and whether
            // the next name is the one after "and".
            let mut open: Vec<(usize, Vec<Span>, bool)> = vec![(start, Vec::new(), false)];
            while let Some((at, names, closing)) = open.pop() {
                if found.len() >= 1000 {
                    return found;
                }
                for last in [at, at + 1] {
                    let whole =
                        (at..=last).all(|i| word(i).is_some_and(|w| !matches!(w, "and" | "to")));
                    if !whole || last > at && gap(at) != " " {
                        continue;
                    }
                    let mut names = names.clone();
                    names.push((at, last));
                    let listed = |names: &[Span]| -> Option<Listing> {
                        let begin = words.get(names.first()?.0)?.0;
                        let end = words.get(names.last()?.1)?.1;
                        let name = |&(a, b): &Span| {
                            Some(text.get(words.get(a)?.0..words.get(b)?.1)?.to_string())
                        };
                        Some((begin..end, names.iter().map(name).collect::<Option<_>>()?))
                    };
                    let (link, after) = (word(last + 1), gap(last + 1) == " ");
                    if ranged {
                        if names.len() >= 2 {
                            found.extend(listed(&names));
                        }
                        if names.len() < 6 && gap(last) == " " && link == Some("to") && after {
                            open.push((last + 2, names, false));
                        }
                    } else if closing {
                        found.extend(listed(&names));
                    } else if names.len() < 6 {
                        if matches!(gap(last), " " | ", ") && link == Some("and") && after {
                            open.push((last + 2, names.clone(), true));
                        }
                        if gap(last) == ", " && link != Some("and") {
                            open.push((last + 1, names, false));
                        }
                    }
                }
            }
        }
    }
    found
}

/// A word of a two-word name must never stand outside a full name, or
/// the name was cut in the wrong place.
fn whole(names: &[String], text: &str) -> bool {
    let covered: Vec<std::ops::Range<usize>> = names
        .iter()
        .flat_map(|name| spots(text, name).into_iter().map(|at| at..at + name.len()))
        .collect();
    names
        .iter()
        .filter(|name| name.contains(' '))
        .flat_map(|name| name.split(' '))
        .flat_map(|word| spots(text, word))
        .all(|at| covered.iter().any(|range| range.contains(&at)))
}

/// Where a name stands in a text as whole words.
fn spots(text: &str, name: &str) -> Vec<usize> {
    let joined = |ch: Option<char>| ch.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-');
    text.match_indices(name)
        .map(|(at, _)| at)
        .filter(|&at| {
            let before = text.get(..at).and_then(|t| t.chars().next_back());
            let after = text.get(at + name.len()..).and_then(|t| t.chars().next());
            !joined(before) && !joined(after)
        })
        .collect()
}

impl Stocks {
    fn index(&self, name: &str) -> Option<usize> {
        self.items.iter().position(|item| item == name)
    }

    /// The amounts before and after, when the statements pin them down.
    fn amounts(&self) -> Option<(Vec<Q>, Vec<Q>)> {
        // before[i] * t + change[i] = after[i] * u, for every stock i.
        let n = self.items.len();
        let mut scales = None;
        'pairs: for i in 0..n {
            for j in i + 1..n {
                let (a, b, e) = (
                    *self.before.get(i)?,
                    *self.after.get(i)?,
                    *self.change.get(i)?,
                );
                let (c, d, f) = (
                    *self.before.get(j)?,
                    *self.after.get(j)?,
                    *self.change.get(j)?,
                );
                let det = c.mul(b)?.sub(a.mul(d)?)?;
                if det.n != 0 {
                    let t = e.mul(d)?.sub(f.mul(b)?)?.div(det)?;
                    let u = c.mul(e)?.sub(a.mul(f)?)?.div(det)?;
                    scales = Some((t, u));
                    break 'pairs;
                }
            }
        }
        let (t, u) = scales?;
        if !t.positive() || !u.positive() {
            return None;
        }
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for i in 0..n {
            let start = self.before.get(i)?.mul(t)?;
            let end = self.after.get(i)?.mul(u)?;
            if start.add(*self.change.get(i)?)? != end {
                return None;
            }
            before.push(start);
            after.push(end);
        }
        Some((before, after))
    }
}

/// A verb of leaving or arriving in the question asks about a change, not
/// about a stock.
fn moving(ask: &str) -> bool {
    re!(leaving!()).is_match(ask) || re!(arriving!()).is_match(ask)
}

pub(super) fn solve(p: &Loose) -> Option<String> {
    // Work on the statements as one text so that order can be compared.
    let bare = |fact: &&String| !fact.bytes().any(|b| b.is_ascii_digit());
    if p.facts.iter().filter(bare).any(|fact| !p.scene(fact, &[])) {
        return None;
    }
    let text = unbracket(&p.facts.join(" . "));
    if super::free::hedged(&text) {
        return None;
    }
    let mut slate = Slate::new(&text);
    let ratios: Vec<(std::ops::Range<usize>, Vec<Q>)> = re!(ratio!())
        .find_iter(&text)
        .map(|m| Some((m.range(), parts(m.as_str())?)))
        .collect::<Option<_>>()?;
    let [(first_at, before), (second_at, after)] = ratios.as_slice() else {
        return None;
    };
    let n = before.len();
    if !(2..=6).contains(&n) || after.len() != n {
        return None;
    }
    // The amounts that change: "30 kg of flour", each naming a stock. The
    // name is settled once the list of stocks is known.
    let amounts: Vec<(std::ops::Range<usize>, Q, String)> =
        re!(r"\b(\d+(?:\.\d+)?) ?([a-z]+) of (?:the )?")
            .captures_iter(&text)
            .map(|c| {
                Some((
                    c.get(0)?.range(),
                    Q::parse(c.get(1)?.as_str())?,
                    unit(c.get(2)?.as_str()),
                ))
            })
            .collect::<Option<_>>()?;
    if amounts.is_empty()
        || amounts
            .iter()
            .any(|(at, ..)| at.start < first_at.end || at.end > second_at.start)
    {
        return None;
    }
    // The names the first ratio applies to: the nearest list before it that
    // has the right length and holds every stock that changes.
    let all = lists(&text);
    let named = |names: &[String], at: usize| {
        let rest = text.get(at..).unwrap_or("");
        names
            .iter()
            .filter(|name| rest.starts_with(name.as_str()) && spots(rest, name).first() == Some(&0))
            .max_by_key(|name| name.len())
            .cloned()
    };
    const NEVER: &[&str] = &[
        "the", "a", "an", "of", "in", "is", "are", "was", "were", "has", "have", "had", "by", "at",
        "on", "to", "and", "or", "be", "been", "it", "its", "their", "then", "now", "with", "for",
        "from", "as",
    ];
    let fits = |names: &[String]| {
        let apart = (0..names.len()).all(|i| {
            names.iter().enumerate().all(|(j, other)| {
                i == j
                    || names
                        .get(i)
                        .is_some_and(|name| spots(other, name).is_empty())
            })
        });
        names.len() == n
            && apart
            && names
                .iter()
                .flat_map(|name| name.split(' '))
                .all(|word| free(word) && !NEVER.contains(&word))
            && amounts
                .iter()
                .all(|(at, ..)| named(names, at.end).is_some())
            && whole(names, &text)
            && whole(names, &p.ask)
    };
    let (named_at, items) = all
        .iter()
        .filter(|(at, names)| at.end <= first_at.start && fits(names))
        .max_by_key(|(at, _)| at.end)?;
    let moved: Vec<(std::ops::Range<usize>, Q, String, String)> = amounts
        .iter()
        .map(|(at, amount, measure)| {
            let item = named(items, at.end)?;
            Some((
                at.start..at.end + item.len(),
                *amount,
                measure.clone(),
                item,
            ))
        })
        .collect::<Option<_>>()?;
    let mut stocks = Stocks {
        items: items.clone(),
        before: before.clone(),
        change: vec![Q::ZERO; n],
        ..Stocks::default()
    };
    // The second ratio may list the stocks again, in any order.
    let clause_start = moved.last()?.0.end;
    let relisted = all
        .iter()
        .filter(|(at, names)| {
            let known = names.iter().all(|name| stocks.index(name).is_some());
            at.start >= clause_start && at.end <= second_at.start && names.len() == n && known
        })
        .max_by_key(|(at, _)| at.end);
    let order: Vec<usize> = match relisted {
        Some((_, names)) => names
            .iter()
            .map(|name| stocks.index(name))
            .collect::<Option<_>>()?,
        None => (0..n).collect(),
    };
    let mut placed = vec![None; n];
    for (&i, part) in order.iter().zip(after) {
        if placed.get_mut(i)?.replace(*part).is_some() {
            return None;
        }
    }
    stocks.after = placed.into_iter().collect::<Option<_>>()?;
    // Each amount takes its direction from a verb: the one before it when
    // someone acts ("sells 24 litres"), the one after when it is told in
    // the passive ("30 kg have been used").
    let mut events: Vec<(usize, Option<bool>, usize)> = Vec::new();
    for (i, (at, ..)) in moved.iter().enumerate() {
        events.push((at.start, None, i));
    }
    let between = text.get(first_at.end..second_at.start)?;
    for (pattern, up) in [(re!(leaving!()), false), (re!(arriving!()), true)] {
        for m in pattern.find_iter(between) {
            events.push((first_at.end + m.start(), Some(up), 0));
            slate.strike(first_at.end + m.start()..first_at.end + m.end());
        }
    }
    events.sort_by_key(|e| e.0);
    // Clauses are read one at a time, so that "sells 40 kg of rice, and
    // 10 kg of oats are delivered" may change voice between them.
    let breaks: Vec<usize> = re!(r", and |; | \. |, then |, while |, but ")
        .find_iter(between)
        .map(|m| first_at.end + m.start())
        .collect();
    let mut waiting: Vec<usize> = Vec::new();
    let mut seen = vec![false; n];
    let mut apply = |stocks: &mut Stocks, which: usize, up: bool| -> Option<()> {
        let (_, amount, measure, item) = moved.get(which)?;
        if stocks.unit.is_empty() {
            stocks.unit = measure.clone();
        }
        let at = stocks.index(item)?;
        if stocks.unit != *measure || std::mem::replace(seen.get_mut(at)?, true) {
            return None;
        }
        let slot = stocks.change.get_mut(at)?;
        *slot = if up {
            slot.add(*amount)?
        } else {
            slot.sub(*amount)?
        };
        Some(())
    };
    let mut rest = events.as_slice();
    while !rest.is_empty() {
        let start = rest.first()?.0;
        let stop = breaks
            .iter()
            .find(|&&b| b > start)
            .copied()
            .unwrap_or(usize::MAX);
        let len = rest.iter().take_while(|e| e.0 < stop).count();
        let (clause, later) = rest.split_at_checked(len)?;
        rest = later;
        if matches!(clause.first(), Some((_, Some(_), _))) {
            // A verb governs the amounts after it, and must have some.
            waiting.is_empty().then_some(())?;
            let mut sign = None;
            for (i, &(_, verb, which)) in clause.iter().enumerate() {
                match verb {
                    Some(up) => {
                        // "a delivery adds": two words for one arrival.
                        match clause.get(i + 1) {
                            Some((_, None, _)) => {}
                            Some((_, Some(next), _)) if *next == up => {}
                            _ => return None,
                        }
                        sign = Some(up);
                    }
                    None => apply(&mut stocks, which, sign?)?,
                }
            }
        } else {
            // Amounts wait for the verb that follows them. A clause of
            // amounts alone is the start of a list that runs on.
            let mut last = None;
            for &(_, verb, which) in clause {
                match verb {
                    Some(up) => {
                        (!waiting.is_empty() || last == Some(up)).then_some(())?;
                        for which in waiting.drain(..) {
                            apply(&mut stocks, which, up)?;
                        }
                        last = Some(up);
                    }
                    None => {
                        waiting.push(which);
                        last = None;
                    }
                }
            }
            let verbs = clause.iter().any(|e| e.1.is_some());
            if verbs && !waiting.is_empty() {
                return None;
            }
        }
    }
    if !waiting.is_empty() {
        return None;
    }
    // Everything understood is struck; the rest must be filler.
    slate.strike(named_at.clone());
    if let Some((at, _)) = relisted {
        slate.strike(at.clone());
    }
    for (at, ..) in &ratios {
        slate.strike(at.clone());
    }
    for (at, ..) in &moved {
        slate.strike(at.clone());
    }
    slate.drop_all(re!(
        r"\b(?:(?:are|is|were|was|stand|stands|stood) )?(?:now |then )?in (?:the|a) ratio(?: of)?\b|\bthe ratio(?: of| between)?\b|\bratio\b|\bby (?:weight|volume|mass|number|count)\b|\brespectively\b"
    ));
    slate.drop_all(re!(
        r"\b(?:(?:over|during|in) (?:a|the|one|that) (?:day|week|month|year|season|weekend|morning|afternoon|evening)|after (?:these|those|the|all these|both) changes|(?:at|by) the end(?: of (?:the|that) (?:day|week|month|year|season|weekend|morning|afternoon|evening|period))?|in the end|after which|after this|after that|after|once|afterwards|later|next|now|then|have been|has been|had been)\b"
    ));
    // "the three stocks": a count of the stocks must be the right one.
    while let Some(found) = slate.take(re!(r"\b(?:the|all|these|those) (\d+)\b")) {
        (count(found.get(1)?) == i128::try_from(n).ok()).then_some(())?;
    }
    let words: Vec<String> = stocks
        .items
        .iter()
        .flat_map(|name| name.split(' '))
        .map(str::to_string)
        .collect();
    if !slate.harmless(&words) {
        return None;
    }
    let (before, after) = stocks.amounts()?;
    // The question: one stock or all of them, at the start or at the end.
    let mut ask = Slate::new(&p.ask);
    let measured = ask
        .take(re!(r"\bhow many ([a-z]+)\b"))
        .or_else(|| ask.take(re!(r",? in ([a-z]+)(?:$|,)")))?;
    if unit(measured.get(1)?) != stocks.unit {
        return None;
    }
    ask.drop_all(re!(r"\b(?:what|how much) (?:is|was|were|are)\b"));
    let start = ask
        .take(re!(
            r"\b(?:at the (?:very )?(?:start|beginning|outset)|at first|initially|originally|to begin with|to start with|in the beginning|before (?:the|these|any|all this|any of this)(?: (?:changes?|sales?|deliver(?:y|ies)|purchases?|transactions?|movements?))?|start(?:ed)? (?:out |off )?with|beg[ai]n with)\b"
        ))
        .is_some();
    let end = ask
        .take(re!(
            r"\b(?:now|at the end|afterwards|in the end|finally|after (?:the|these|all this|all these|both)(?: (?:changes?|sales?|deliver(?:y|ies)|purchases?|transactions?|movements?))?|end(?:ed|s)? up with|currently|(?:are |is )?left(?: over)?|remains?|remaining)\b"
        ))
        .is_some();
    if start == end {
        return None;
    }
    let amounts = if start { before } else { after };
    let single: Vec<usize> = stocks
        .items
        .iter()
        .enumerate()
        .flat_map(|(i, name)| spots(&p.ask, name).into_iter().map(move |_| i))
        .collect();
    if let [i] = single.as_slice() {
        let name = stocks.items.get(*i)?;
        let at = *spots(&ask.0, name).first()?;
        ask.strike(at..at + name.len());
        if moving(&ask.0) || !ask.harmless(&[]) {
            return None;
        }
        return render(*amounts.get(*i)?, &p.form);
    }
    // Naming every stock asks for them all, as counting them does.
    let every = (0..n).all(|i| single.iter().filter(|&&s| s == i).count() == 1);
    if every {
        for name in &stocks.items {
            let at = *spots(&ask.0, name).first()?;
            ask.strike(at..at + name.len());
        }
    }
    if !single.is_empty() && !every {
        return None;
    }
    // All of them: said with "altogether", or by counting the stocks.
    let counted = ask.take(re!(r"\b(?:these|those|the|all) (\d+)\b"));
    let together =
        re!(r"\b(?:altogether|together|in total|in all|combined|total|all told|in sum|overall)\b");
    let summed = together.is_match(&ask.0);
    ask.drop_all(together);
    let agrees = match &counted {
        Some(found) => count(found.get(1)?) == i128::try_from(n).ok(),
        None => summed,
    };
    ask.drop_all(re!(r"\band\b"));
    if !agrees || moving(&ask.0) || !ask.harmless(&[]) {
        return None;
    }
    let total = amounts.iter().try_fold(Q::ZERO, |sum, &q| sum.add(q))?;
    render(total, &p.form)
}
