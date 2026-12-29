//! Arrangements in a row of different things that fall into a few kinds,
//! under conditions on which kinds stand together, apart or at the ends.
//! Every pattern of kinds is listed and checked; each pattern stands for as
//! many arrangements as there are orders within the kinds.
use super::text::{cap, eat, number, small, Reply};
use super::Question;

/// More patterns of kinds than this would take too long to list.
const PATTERNS: u128 = 150_000;

enum Rule {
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
    fn holds(&self, row: &[usize]) -> bool {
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

/// The kinds, each with its plural as written and its size.
struct Shelf<'a> {
    /// The plural noun for all the things, as in "books".
    items: &'a str,
    kinds: Vec<(&'a str, usize)>,
}

impl Shelf<'_> {
    fn total(&self) -> usize {
        self.kinds.iter().map(|(_, size)| size).sum()
    }

    /// The kind of two or more named by its plural as written.
    fn plural(&self, word: &str) -> Option<usize> {
        self.kinds
            .iter()
            .position(|(name, size)| *name == word && *size > 1)
    }

    /// The kind named by a singular, undoing the usual plural endings.
    fn one(&self, word: &str) -> Option<usize> {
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
    fn group(&self, count: &str, word: &str) -> Option<(usize, usize)> {
        let kind = self.plural(word)?;
        let size = self.kinds.get(kind)?.1;
        (count.is_empty() || small(count) == Some(size)).then_some((kind, size))
    }
}

/// Ways of saying that things form one unbroken run.
macro_rules! joined {
    () => {
        concat!(
            r"(?:(?:next to|beside|adjacent to|alongside) (?:one another|each other)|side by side",
            r"|together|adjacent|consecutive|in consecutive (?:places|positions))",
            r"(?:,? (?:as|in|forming) (?:an? |one )?(?:unbroken |single |solid )?",
            r"(?:block|group|unit|run))?",
            r"|(?:as|in) (?:an? |one )?(?:unbroken |single |solid )?(?:block|group|unit|run)"
        )
    };
}

/// "the three novels", "all the novels", "both atlases".
macro_rules! group {
    () => {
        concat!(
            r"(?:the |all (?:of )?the |all |both (?:of the )?)?(?:(",
            num!(),
            r") )?([a-z]+)"
        )
    };
}

fn rules<'a>(text: &'a str, shelf: &Shelf) -> Option<(Vec<Rule>, &'a str)> {
    if let Some((found, rest)) = eat(
        rule!(
            group!(),
            r" (?:(?:all )?(?:stand|are|sit|stay|remain|are kept|are placed|appear|come)",
            r"|(?:must|have to|should)(?: all)? (?:be|stand|sit|stay|remain|be kept|be placed))",
            r"(?: all)? (?:",
            joined!(),
            ")"
        ),
        text,
    ) {
        let (kind, _) = shelf.group(cap(&found, 1), cap(&found, 2))?;
        return Some((vec![Rule::Block(kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            group!(),
            r" (?:must |have to |should )?(?:forms?|makes?|make up|stand as|sit as) ",
            r"(?:an? |one )(?:unbroken |single |solid )?(?:block|group|unit|run)"
        ),
        text,
    ) {
        let (kind, _) = shelf.group(cap(&found, 1), cap(&found, 2))?;
        return Some((vec![Rule::Block(kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            group!(),
            r" (?:are not|do not|must not|cannot|may not|never|are never|must never|should not)",
            r"( all)?(?: stand| sit| be| appear| come| end up| placed)? (?:",
            joined!(),
            ")"
        ),
        text,
    ) {
        let (kind, size) = shelf.group(cap(&found, 1), cap(&found, 2))?;
        // For three or more, "not together" could mean no two touch or just
        // not all in one run; "not all together" is the only clear wording.
        if size < 2 || (size > 2 && found.get(3).is_none()) {
            return None;
        }
        return Some((vec![Rule::Split(kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            group!(),
            r" (?:are|stand|sit|must be|are kept|must stand|must be kept|stay) ",
            r"(?:apart|separated|separate)(?: from (?:each other|one another))?",
            r"|no two(?: of the)? ([a-z]+) (?:are|stand|sit|may be|can be|may stand|can stand|end up) ",
            r"(?:(?:next to|beside|adjacent to) (?:each other|one another)|side by side|adjacent",
            r"|together|neighbours|neighbors)"
        ),
        text,
    ) {
        let kind = if found.get(3).is_some() {
            shelf.plural(cap(&found, 3))?
        } else {
            let (kind, size) = shelf.group(cap(&found, 1), cap(&found, 2))?;
            if size < 2 {
                return None;
            }
            kind
        };
        return Some((vec![Rule::Apart(kind, kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"no ([a-z]+) (?:stands|is|sits|may stand|may be|can be|can stand|ends up) ",
            r"(?:next to|beside|adjacent to|alongside) (?:an?|any|the|(another)) ([a-z]+)"
        ),
        text,
    ) {
        let (a, b) = (shelf.one(cap(&found, 1))?, shelf.one(cap(&found, 3))?);
        // "another" needs the same kind twice, "a" two different kinds.
        if (a == b) != found.get(2).is_some() {
            return None;
        }
        return Some((vec![Rule::Apart(a, b)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:there is )?(?:(an?|the)|no) ([a-z]+) (?:stands|is|sits|must be|must stand)? ?",
            r"(?:at|on) (each end|both ends|(the left end|the left-hand end|the start|the beginning)",
            r"|(the right end|the right-hand end|the end)|either end|an end)",
            r"(?: of the (?:row|line|shelf))?"
        ),
        text,
    ) {
        let kind = shelf.one(cap(&found, 2))?;
        // "The dictionary" only names a kind of one.
        if cap(&found, 1) == "the" && shelf.kinds.get(kind)?.1 != 1 {
            return None;
        }
        let rule = match (found.get(1).is_some(), cap(&found, 3)) {
            (true, "each end" | "both ends") => Rule::Ends(kind, true, true),
            (false, "either end" | "an end" | "each end" | "both ends") => Rule::Inside(kind),
            (true, _) if found.get(4).is_some() => Rule::Ends(kind, true, false),
            (true, _) if found.get(5).is_some() => Rule::Ends(kind, false, true),
            // "A novel at either end" may mean one end or both.
            _ => return None,
        };
        return Some((vec![rule], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(r"the (?:row|line|shelf) (?:(begins|starts)( and ends)?|ends) with an? ([a-z]+)"),
        text,
    ) {
        let kind = shelf.one(cap(&found, 3))?;
        let left = found.get(1).is_some();
        let right = !left || found.get(2).is_some();
        return Some((vec![Rule::Ends(kind, left, right)], rest));
    }
    let (found, rest) = eat(
        rule!(
            r"(?:all )?(?:the )?([a-z]+) of (?:the same|each) (?:kind|type|sort|category|subject|genre) ",
            r"(?:stand|are|stay|must be|are kept|must stay|remain|sit)(?: all)? (?:",
            joined!(),
            ")"
        ),
        text,
    )?;
    if !shelf.items.is_empty() && cap(&found, 1) != shelf.items {
        return None;
    }
    Some(((0..shelf.kinds.len()).map(Rule::Block).collect(), rest))
}

/// "three novels, two atlases and two cookbooks". A kind of one is kept
/// under its singular. The flag says every kind of two or more was itself
/// called different.
fn kinds(list: &str) -> Option<(Vec<(&str, usize)>, bool)> {
    let mut out: Vec<(&str, usize)> = Vec::new();
    let mut marked = true;
    let entries = list.split(", ").flat_map(|part| part.split(" and "));
    for entry in entries {
        let found =
            re!("^(?:and )?(", num!(), r") (different |distinct )?([a-z]+)$").captures(entry)?;
        let (size, name) = (small(cap(&found, 1))?, cap(&found, 3));
        if size == 0 || (size > 1) != name.ends_with('s') || out.iter().any(|k| k.0 == name) {
            return None;
        }
        marked &= size == 1 || found.get(2).is_some();
        out.push((name, size));
    }
    (2..=6).contains(&out.len()).then_some((out, marked))
}

fn shelf(setup: &str) -> Option<Shelf<'_>> {
    let found = re!(
        "^(?:(",
        num!(),
        r") (?:different|distinct|distinguishable) ([a-z]+) (?:stand|sit|are|are placed",
        r"|are lined up|are arranged|are to be arranged|are to be placed|will be arranged",
        r"|must be arranged|are set|lie|hang|are to stand)(?: side by side)? (?:in|on) ",
        r"(?:a|one) (?:single |straight )?(?:row|line|shelf)(?: (?:on|along) (?:a|the|one) [a-z]+)?",
        r"|(?:(?:a|the|one|my) (?:shelf|row|line|rack) (?:holds|has|contains|carries|is to hold",
        r"|will hold)|there are) (",
        num!(),
        r") (?:different|distinct|distinguishable) ([a-z]+)",
        r"(?: (?:in|standing in|on) (?:a|one) (?:single )?(?:row|line|shelf|rack))?): (.+)$"
    )
    .captures(setup);
    if let Some(found) = found {
        let shelf = Shelf {
            items: found.get(2).or(found.get(4))?.as_str(),
            kinds: kinds(cap(&found, 5))?.0,
        };
        let count = found.get(1).or(found.get(3))?.as_str();
        return (small(count) == Some(shelf.total())).then_some(shelf);
    }
    // "Three different novels and two different atlases are to be arranged
    // in a row": every kind has to be called different.
    let found = re!(
        r"^(.+?)(,? all (?:of them )?(?:different|distinct),?)? (?:are to be|will be|must be|are",
        r"|have to be) (?:arranged|placed|lined up|set|put|stood)(?: side by side)? (?:in|on) ",
        r"(?:a|one) (?:single |straight )?(?:row|line|shelf)(?: (?:on|along) (?:a|the|one) [a-z]+)?$"
    )
    .captures(setup)?;
    let (kinds, marked) = kinds(cap(&found, 1))?;
    (marked || found.get(2).is_some()).then_some(Shelf { items: "", kinds })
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
    let [setup, ask] = question.low.as_slice() else {
        return None;
    };
    if !ask.contains("how many") || !matches!(question.reply, None | Some(Reply::Number)) {
        return None;
    }
    let shelf = shelf(setup)?;
    let found = re!(
        r"^(?:in )?how many (?:different |distinct )?(?:orders|ways|arrangements|sequences) ",
        r"(?:can|could|may) (?:they|(?:the|these|all|all the)(?: (",
        num!(),
        r"))? ([a-z]+)) be (?:arranged|placed|lined up|ordered|put|set|shelved|set out)",
        r"(?: (?:in|on|along) (?:a|the) (?:single )?(?:row|line|shelf))?,? ",
        r"(?:so that|such that|if|given that|provided that) (.+)$",
        r"|^how many (?:different |distinct )?(?:arrangements|orders|orderings) (?:of (?:the|these)",
        r"(?: (",
        num!(),
        r"))? ([a-z]+) )?(?:are there|are possible|exist) (?:in which|where|if|such that",
        r"|so that) (.+)$"
    )
    .captures(ask)?;
    let (count, items, text) = if found.get(3).is_some() {
        (1, 2, 3)
    } else {
        (4, 5, 6)
    };
    let total = shelf.total();
    let stated = cap(&found, count);
    if !(stated.is_empty() || number(stated) == u64::try_from(total).ok())
        || !(shelf.items.is_empty() || matches!(cap(&found, items), "" | "items" | "things"))
            && cap(&found, items) != shelf.items
    {
        return None;
    }
    let mut rest = cap(&found, text);
    let mut all = Vec::new();
    loop {
        let (more, after) = rules(rest, &shelf)?;
        all.extend(more);
        if after.is_empty() {
            break;
        }
        if all.len() > 12 {
            return None;
        }
        rest = [", and ", ", but ", ", ", " and ", " but "]
            .iter()
            .find_map(|joiner| after.strip_prefix(joiner))?;
    }
    // The number of patterns is a multinomial; refuse before listing too many.
    let mut within = 1u128;
    for (_, size) in &shelf.kinds {
        within = within.checked_mul(factorial(*size)?)?;
    }
    if total > 14 || factorial(total)? / within > PATTERNS {
        return None;
    }
    let mut left: Vec<usize> = shelf.kinds.iter().map(|(_, size)| *size).collect();
    let fitting = patterns(&mut left, &mut Vec::new(), &all);
    // No arrangement at all usually means a condition was misread.
    (fitting > 0).then_some(fitting.checked_mul(within)?.to_string())
}
