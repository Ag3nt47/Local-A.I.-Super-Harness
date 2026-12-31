//! Arrangements in a row of different things that fall into a few kinds,
//! under conditions on which kinds stand together, apart or at the ends.
//! Every pattern of kinds is listed and checked; each pattern stands for as
//! many arrangements as there are orders within the kinds.
use super::plain::{aside, settled};
use super::rowrules::every;
use super::text::{cap, cut, idle, loaded, named, opens, small, words, Reply};
use super::Question;

/// More patterns of kinds than this would take too long to list.
const PATTERNS: u128 = 150_000;

pub(super) enum Rule {
    /// All of one kind stand in an unbroken run.
    Block(usize),
    /// The kind does not form one unbroken run.
    Split(usize),
    /// No two of the kind are neighbours (for two kinds: none of the first
    /// next to any of the second).
    Apart(usize, usize),
    /// The kind at the left end, the right end or both ends.
    Ends(usize, bool, bool),
    /// The kind at neither end.
    Inside(usize),
}

impl Rule {
    pub(super) fn holds(&self, row: &[usize]) -> bool {
        let pairs = || row.iter().zip(row.iter().skip(1));
        // A kind is in one run when it starts exactly once.
        let runs = |kind: usize| {
            usize::from(row.first() == Some(&kind))
                + pairs().filter(|(a, b)| **a != kind && **b == kind).count()
        };
        match self {
            Rule::Block(kind) => runs(*kind) == 1,
            Rule::Split(kind) => runs(*kind) > 1,
            Rule::Apart(a, b) => !pairs().any(|(x, y)| (x == a && y == b) || (x == b && y == a)),
            Rule::Ends(kind, left, right) => {
                (!left || row.first() == Some(kind)) && (!right || row.last() == Some(kind))
            }
            Rule::Inside(kind) => row.first() != Some(kind) && row.last() != Some(kind),
        }
    }
}

type Kinds<'a> = Vec<(&'a str, usize)>;

/// The kinds, each with its plural as written and its size.
pub(super) struct Shelf<'a> {
    /// The plural noun for all the things, as in "books".
    pub(super) items: &'a str,
    pub(super) kinds: Kinds<'a>,
}

impl Shelf<'_> {
    pub(super) fn total(&self) -> usize {
        self.kinds.iter().map(|(_, size)| size).sum()
    }

    /// The kind of two or more named by its plural as written.
    pub(super) fn plural(&self, word: &str) -> Option<usize> {
        self.kinds
            .iter()
            .position(|(name, size)| *name == word && *size > 1)
    }

    /// The kind named by a singular, undoing the usual plural endings.
    pub(super) fn one(&self, word: &str) -> Option<usize> {
        let fits = |(name, size): &(&str, usize)| {
            if *size == 1 {
                return *name == word;
            }
            name.strip_suffix('s') == Some(word)
                || name.strip_suffix("es") == Some(word)
                || name
                    .strip_suffix("ies")
                    .is_some_and(|stem| word.strip_suffix('y') == Some(stem))
        };
        let mut hits = (0..self.kinds.len()).filter(|i| self.kinds.get(*i).is_some_and(fits));
        let kind = hits.next()?;
        hits.next().is_none().then_some(kind)
    }

    /// "the three novels": the kind, checked against a stated count.
    pub(super) fn group(&self, count: &str, word: &str) -> Option<(usize, usize)> {
        let kind = self.plural(word)?;
        let size = self.kinds.get(kind)?.1;
        (count.is_empty() || small(count) == Some(size)).then_some((kind, size))
    }
}

/// "three novels, two atlases and two cookbooks" or "3 are novels and 2
/// are atlases". A kind of one is kept under its singular. The flags say
/// which entries were themselves called different.
fn kinds(list: &str) -> Option<(Kinds<'_>, Vec<bool>)> {
    let mut out: Kinds = Vec::new();
    let mut marks = Vec::new();
    let entries = list.split(", ").flat_map(|part| part.split(" and "));
    for entry in entries {
        let found = re!(
            "^(?:and )?(",
            num!(),
            r") (?:of (?:them|these) )?(?:(?:are|is) )?(different |distinct )?([a-z]+)$"
        )
        .captures(entry)?;
        let (size, name) = (small(cap(&found, 1))?, cap(&found, 3));
        if size == 0 || out.iter().any(|k| k.0 == name) || loaded(name) {
            return None;
        }
        marks.push(found.get(2).is_some());
        out.push((name, size));
    }
    (2..=7).contains(&out.len()).then_some((out, marks))
}

/// A phrase that puts things in a row; taking it out also takes its
/// "one" or "single".
fn row(text: &mut String) -> bool {
    let pattern = re!(
        r"\b(?:(?:in|into|on|along|across) (?:(?:a|one|the|this) )?(?:single |straight |long ",
        r"|horizontal )*(?:row|line|queue)|side by side|(?:from )?left[- ]to[- ]right",
        r"|(?:a|one|the|my) (?:single )?(?:shelf|rack) (?:holds|has|contains|carries))\b"
    );
    let mut seen = false;
    while cut(text, pattern, |_| Some(())).is_some() {
        seen = true;
    }
    seen || words(text).any(|word| matches!(word, "shelf" | "rack" | "row"))
}

fn factorial(n: usize) -> Option<u128> {
    (1..=n).try_fold(1u128, |product, k| {
        product.checked_mul(u128::try_from(k).ok()?)
    })
}

/// Count the patterns of kinds that meet every rule.
fn patterns(left: &mut Vec<usize>, row: &mut Vec<usize>, rules: &[Rule]) -> u128 {
    if left.iter().all(|n| *n == 0) {
        return u128::from(rules.iter().all(|rule| rule.holds(row)));
    }
    let mut count = 0;
    for kind in 0..left.len() {
        let Some(slot) = left.get_mut(kind).filter(|n| **n > 0) else {
            continue;
        };
        *slot -= 1;
        row.push(kind);
        count += patterns(left, row, rules);
        row.pop();
        if let Some(slot) = left.get_mut(kind) {
            *slot += 1;
        }
    }
    count
}

pub(super) fn solve(question: &Question) -> Option<String> {
    let (ask, facts) = question.low.split_last()?;
    if facts.len() > 4 || !matches!(question.reply, None | Some(Reply::Number)) {
        return None;
    }
    let found = re!(
        r"^(?:(?:if|given that|provided that) (?P<pre>.+), )?",
        r"(?:(?:in )?how many|(?:find|count|determine|compute|calculate|work out|what is|give) ",
        r"(?:the )?(?:total )?(?:number of|how many)|count the) (?P<head>.+?)",
        r"(?:,? (?:so that|such that|if|in which|where|given that|provided that|provided|when",
        r"|that have|that keep|have|keep|with|having|keeping) ",
        r"(?P<rules>.+))?$"
    )
    .captures(ask)?;
    let head = named(&found, "head").replace("line-ups", "lineups");
    let counted = [
        "orders",
        "ways",
        "arrangements",
        "orderings",
        "sequences",
        "permutations",
        "lineups",
        "layouts",
    ];
    if !words(&head).any(|word| counted.contains(&word)) {
        return None;
    }
    // The list of kinds, wherever it stands in the sentences before.
    let list = re!(
        "(?P<list>",
        num!(),
        r" (?:of (?:them|these) )?(?:(?:are|is) )?(?:(?:different|distinct) )?[a-z]+",
        r"(?:(?:, and |, | and )",
        num!(),
        r" (?:(?:are|is) )?(?:(?:different|distinct) )?[a-z]+)+)"
    );
    // The question may itself introduce the things, so it is read with the
    // sentences before it.
    let mut parts: Vec<String> = facts.iter().map(|fact| fact.replace(" - ", ", ")).collect();
    parts.push(head);
    let mut touched = vec![false; parts.len()];
    let mut held = None;
    for (part, touched) in parts.iter_mut().zip(touched.iter_mut()) {
        if let Some(found) = cut(part, list, |found| Some(named(found, "list").to_string())) {
            if held.replace(found).is_some() {
                return None;
            }
            // A list that goes on to either side of what was read has an
            // entry without a count ("a dictionary, three novels and ...").
            let (before, after) = part.split_once('~')?;
            let more = re!(r"^,? ?(?:and|or|plus|with|as well as) ");
            if !opens(before) || more.is_match(after.trim_start()) {
                return None;
            }
            *touched = true;
        }
    }
    let held = held?;
    let (mut kinds, mut marks) = kinds(&held)?;
    // "Six different trophies, three cups, two shields and one plaque":
    // the first entry is the whole when it alone is called different and
    // the others add up to it.
    let mut items = String::new();
    let rest: usize = kinds.iter().skip(1).map(|(_, size)| size).sum();
    let whole = marks.first() == Some(&true)
        && kinds.len() > 2
        && kinds.first().is_some_and(|(_, size)| *size == rest)
        && !marks.iter().skip(1).any(|mark| *mark);
    if whole {
        items = kinds.remove(0).0.to_string();
        marks.clear();
    }
    let said = marks.iter().zip(&kinds);
    let marked = whole || said.clone().all(|(mark, (_, size))| *mark || *size == 1);
    if !(2..=6).contains(&kinds.len()) {
        return None;
    }
    let mut shelf = Shelf { items: "", kinds };
    let total = shelf.total();
    // The things have to be called different: "seven different books", "all
    // different", or each kind on its own.
    let stated = re!(
        r"\b(?P<n>",
        num!(),
        r") (?:(?:different|distinct|distinguishable|unique) (?P<a>(?:[a-z]+ )?[a-z]+s)\b",
        r"|(?P<b>(?:[a-z]+ )?[a-z]+s),? (?:all|each)(?: of them)? (?:different|distinct)\b)",
        r"|,? ?\b(?:all|each)(?: of them)?(?: are| being)? ",
        r"(?:different|distinct|distinguishable)(?: from (?:each other|one another))?\b,?"
    );
    let mut different = marked;
    let mut lined = false;
    for (part, touched) in parts.iter_mut().zip(touched.iter_mut()) {
        let read = |found: &regex::Captures| {
            let count = match named(found, "n") {
                "" => None,
                count => Some(small(count)?),
            };
            let items = found
                .name("a")
                .or(found.name("b"))
                .map_or("", |m| m.as_str());
            idle(items, &[]).then(|| (count, items.to_string()))
        };
        if let Some((count, name)) = cut(part, stated, read) {
            if count.is_some_and(|count| count != total) {
                return None;
            }
            different = true;
            items = name;
            *touched = true;
        }
        if *touched {
            lined |= row(part);
        }
    }
    shelf.items = items.rsplit(' ').next().unwrap_or("");
    let named_kind = |text: &str| {
        words(text).any(|word| shelf.plural(word).is_some() || shelf.one(word).is_some())
    };
    // The question: what is counted, and of which things.
    let all_of = re!(
        r"\b(?:(?:all )?(?:the|these|those) |all )?(?P<n>",
        num!(),
        r") (?:(?:different|distinct) )?(?P<of>(?:[a-z]+ )?[a-z]+s)\b"
    );
    let things: Vec<&str> = words(&items).collect();
    let head = parts.last_mut()?;
    if all_of.is_match(head)
        && cut(head, all_of, |found| {
            let fits = small(named(found, "n")) == Some(total) && idle(named(found, "of"), &[]);
            fits.then_some(())
        })
        .is_none()
    {
        return None;
    }
    lined |= row(head);
    let fillers = [
        "can",
        "could",
        "may",
        "different",
        "distinct",
        "possible",
        "there",
        "all",
        "these",
        "must",
        "might",
        "order",
    ];
    #[rustfmt::skip]
    const SET: &[&str] = &[
        "hang", "hangs", "hung", "stand", "stands", "sit", "sits", "placed", "arranged", "arrange",
        "shelf", "rack", "row", "line", "lined", "side", "put", "order", "ordered", "lie", "etc",
        "must", "seated", "displayed", "lineups",
    ];
    let known = [&fillers[..], &counted[..], &things[..], SET].concat();
    if !different || !lined || !idle(head, &fillers) || !settled(head, &known) || named_kind(head) {
        return None;
    }
    let head_at = parts.len() - 1;
    let mut all = Vec::new();
    for text in [found.name("pre"), found.name("rules")]
        .into_iter()
        .flatten()
    {
        every(text.as_str(), &shelf, &mut all)?;
    }
    // A sentence nothing was read from states rules, or sets the scene
    // before the things are introduced.
    let first = touched.iter().position(|touched| *touched)?;
    for (at, (part, touched)) in parts.iter().zip(&touched).enumerate() {
        if at == head_at {
            continue;
        }
        if *touched {
            // "A curator must hang ...": who arranges them may be obliged to.
            if !idle(part, &["must", "should", "needs", "need"])
                || !settled(part, &known)
                || named_kind(part)
            {
                return None;
            }
        } else if !(at < first && aside(part) && !named_kind(part)) {
            every(part, &shelf, &mut all)?;
        }
    }
    if all.is_empty() {
        return None;
    }
    let sizes: Vec<usize> = shelf.kinds.iter().map(|(_, size)| *size).collect();
    arrangements(&sizes, &all)
}

/// How many rows of different things, grouped into kinds of these sizes,
/// meet every rule.
pub(super) fn arrangements(sizes: &[usize], rules: &[Rule]) -> Option<String> {
    let total: usize = sizes.iter().sum();
    // The number of patterns is a multinomial; refuse before listing too many.
    let mut within = 1u128;
    for size in sizes {
        within = within.checked_mul(factorial(*size)?)?;
    }
    if total > 14 || factorial(total)? / within > PATTERNS {
        return None;
    }
    let mut left = sizes.to_vec();
    let fitting = patterns(&mut left, &mut Vec::new(), rules);
    // No arrangement at all usually means a condition was misread.
    (fitting > 0).then_some(fitting.checked_mul(within)?.to_string())
}
