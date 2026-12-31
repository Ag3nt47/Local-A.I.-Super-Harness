//! Keep the noun and owner attached to each quantity. A question must bind
//! to the supplied facts, and every clause must have a known interpretation.
use super::{
    discrete::numeric_body,
    exact,
    word_math::{cardinals, consumed, contest, holder, noun, number, pointer},
};
use crate::harness::pattern::Regex;
use std::sync::LazyLock;

macro_rules! parse {
    ($input:expr, $($pattern:literal),+ $(,)?) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(r"\A", $($pattern,)+ r"\z")).unwrap()
        });
        warmable!(RE);
        RE.captures($input).map(|c| c.extract().1)
    }};
}

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.is_ascii() {
        return None;
    }
    let lower = task.to_ascii_lowercase();
    if !lower.contains("how ") && !lower.contains("what ") {
        return None;
    }
    let text = lower.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
    let text = cardinals(&text);
    let body = numeric_body(&text).unwrap_or_else(|| text.strip_suffix('?').unwrap_or(&text));
    let format = &text[body.len()..];
    let body = body.strip_prefix("if ").unwrap_or(body);
    let (facts, query) = body
        .rsplit_once(". ")
        .or_else(|| body.rsplit_once("; "))
        .or_else(|| body.rsplit_once(", "))?;
    let result = if facts.contains('$') {
        prices(facts, query)?
    } else {
        counts(facts, query)
            .or_else(|| packages(facts, query))
            .map(|v| v.to_string())
            .or_else(|| rate(facts, query))?
    };
    if (result.contains('.')
        && (format.contains("integer") || format.contains("whole") || format.contains("digits")))
        || (result == "0" && format.contains("positive"))
        || (!facts.contains('$') && format.contains("currency"))
    {
        return None;
    }
    Some(result)
}

fn same_unit(a: &str, b: &str) -> bool {
    let plural = |a: &str, b: &str| {
        matches!((a, b), ("person", "people") | ("child", "children"))
            || matches!(b.strip_prefix(a), Some("s" | "es"))
    };
    a == b || plural(a, b) || plural(b, a)
}

/// People named by what they do or are to someone.
fn person(noun: &str) -> bool {
    matches!(
        noun,
        "artist"
            | "baker"
            | "boy"
            | "carpenter"
            | "chef"
            | "child"
            | "clerk"
            | "coach"
            | "cook"
            | "cyclist"
            | "doctor"
            | "driver"
            | "farmer"
            | "florist"
            | "gardener"
            | "girl"
            | "jogger"
            | "kid"
            | "librarian"
            | "man"
            | "nurse"
            | "painter"
            | "pupil"
            | "runner"
            | "seller"
            | "student"
            | "tailor"
            | "teacher"
            | "typist"
            | "walker"
            | "woman"
            | "worker"
            | "writer"
    )
}

/// Whether `reference` means the owner, who was named with or without an
/// `article`. In "The shelf has 20 books. He collects 5", he is not the shelf.
fn same_owner(article: &str, owner: &str, reference: &str) -> bool {
    if owner == reference {
        return true;
    }
    if owner == "i" || pointer(owner) {
        return false;
    }
    match reference {
        "he" | "she" | "they" => article.is_empty() || person(owner),
        "it" => !article.is_empty() && !person(owner),
        _ => false,
    }
}

/// Whether an owner is one person, who cannot be part of another owner.
/// "We" and "the family" may include whoever else is named.
fn individual(article: &str, owner: &str) -> bool {
    if article.is_empty() {
        matches!(owner, "he" | "she") || !pointer(owner)
    } else {
        person(owner)
    }
}

fn counts(facts: &str, query: &str) -> Option<u64> {
    static SEP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:[.,;] | and | then )(?:and )?(?:then )?").unwrap());
    warmable!(SEP);
    let mut clauses = SEP.split(facts);
    let [article, owner, verb, start, unit] = parse!(
        clauses.next()?,
        r"((?:the |a |an )?)([a-z]+) (?:initially )?(has|have|had|starts? with|started with|begins? with|began with|contains?|holds?) ",
        r"([0-9a-z-]+) ([a-z]+)"
    )?;
    if !noun(unit) || matches!(owner, "nobody" | "noone" | "none" | "neither") {
        return None;
    }
    let mut total = number(start)?;
    let mut other = None;
    let mut changed = false;
    let mut reduced = false;
    for clause in clauses {
        if let Some([person, count, item]) = parse!(
            clause,
            r"([a-z]+) (?:has|had|have) ([0-9a-z-]+)((?: [a-z]+)?)"
        ) {
            if changed
                || other.is_some()
                || same_owner(article, owner, person)
                || !individual(article, owner)
                || (verb == "have" && owner != "i")
                || pointer(person)
                || (!item.is_empty() && !same_unit(unit, item.trim()))
            {
                return None;
            }
            other = Some((person, number(count)?));
            continue;
        }
        // A third party could make a pronoun or an implicit recipient ambiguous.
        if other.is_some() {
            return None;
        }
        let [subject, action, n, item, away] = parse!(
            clause,
            r"((?:(?:the )?[a-z]+ )?)(?:then )?",
            r"(buys?|bought|gets?|got|receives?|received|finds?|found|wins?|won|adds?|added|collects?|collected|",
            r"loses?|lost|sells?|sold|eats?|ate|uses?|used|removes?|removed|gives? away|gave away|gives?|gave) ",
            r"([a-z0-9-]+)((?: more)?(?: [a-z]+)??)((?: away)?)"
        )?;
        let subject = subject
            .trim()
            .strip_prefix("the ")
            .unwrap_or(subject.trim());
        let item = item.trim();
        if (!subject.is_empty() && !same_owner(article, owner, subject))
            || (!matches!(item, "" | "more")
                && !same_unit(unit, item.strip_prefix("more ").unwrap_or(item)))
            || (matches!(action, "gives" | "give" | "gave") == away.is_empty())
        {
            return None;
        }
        if (matches!(action, "use" | "uses" | "used") && !consumed(unit))
            || (matches!(action, "win" | "wins" | "won" | "lose" | "loses" | "lost")
                && contest(unit))
        {
            return None;
        }
        let n = number(n)?;
        total = match action {
            "lose" | "loses" | "lost" | "sell" | "sells" | "sold" | "eat" | "eats" | "ate"
            | "use" | "uses" | "used" | "remove" | "removes" | "removed" | "give" | "gives"
            | "gave" | "give away" | "gives away" | "gave away" => {
                reduced = true;
                total.checked_sub(n)?
            }
            _ => total.checked_add(n)?,
        };
        changed = true;
    }

    if let Some((person, n)) = other {
        let amount = |who| {
            if who == owner {
                Some(total)
            } else if who == person {
                Some(n)
            } else {
                None
            }
        };
        if let Some([item, a, b]) = parse!(
            query,
            r"how many ([a-z]+) (?:do|will) ([a-z]+) and ([a-z]+) have(?: together| in total| altogether| combined)?"
        ) {
            return (a != b && same_unit(unit, item))
                .then(|| amount(a)?.checked_add(amount(b)?))?;
        }
        if let Some([item]) = parse!(
            query,
            r"how many ([a-z]+) do they have (?:together|in total|altogether|combined)"
        ) {
            // "They" leaves out whoever is asking.
            return (same_unit(unit, item) && owner != "i" && person != "i")
                .then(|| total.checked_add(n))?;
        }
        if let Some([direction, item, a, b]) = parse!(
            query,
            r"how many (more|fewer) ([a-z]+) (?:does|do) ([a-z]+) have than ([a-z]+)"
        ) {
            if a == b || !same_unit(unit, item) {
                return None;
            }
            return if direction == "more" {
                amount(a)?.checked_sub(amount(b)?)
            } else {
                amount(b)?.checked_sub(amount(a)?)
            };
        }
        let [item, a, b, kind] = parse!(
            query,
            r"how many ([a-z]+) (?:must|should|does) ([a-z]+) (?:need to )?give (?:to )?([a-z]+) ",
            r"(?:so (?:that )?they (?:both )?have|for them to have|to give them) ",
            r"(?:the same number|equal numbers|an equal number|equal amounts)((?: of [a-z]+)?)"
        )?;
        if a == b || !same_unit(item, unit) || (!kind.is_empty() && !same_unit(&kind[4..], unit)) {
            return None;
        }
        let delta = amount(a)?.checked_sub(amount(b)?)?;
        return delta.is_multiple_of(2).then_some(delta / 2);
    }
    let [item, who, still, tail] = parse!(
        query,
        r"how many ((?:[a-z]+ )?)(?:does|do|will) (?:the )?([a-z]+) ((?:now |still )?)",
        r"have((?: left| remaining| now| in total| altogether)?)"
    )?;
    // What is left was there before, so something must have gone.
    if (still == "still " || matches!(tail, " left" | " remaining")) && !reduced {
        return None;
    }
    (changed
        && (item.is_empty() || same_unit(item.trim(), unit))
        && same_owner(article, owner, who))
    .then_some(total)
}

fn packages(facts: &str, query: &str) -> Option<u64> {
    let [who, count, containers, rest] = parse!(
        facts,
        r"((?:(?:[a-z]+ (?:has|have|had|buys?|bought|gets?|got)|there are|there were) )?)",
        r"([a-z0-9-]+) ([a-z]+)(.+)"
    )?;
    let count = number(count)?;
    let (size, item) = if let Some([container, size, item]) = parse!(
        rest,
        r"(?:[.,;] | and )each ([a-z]+) (?:has|holds|contains|carries) ([a-z0-9-]+) ([a-z]+)"
    ) {
        if !same_unit(container, containers) {
            return None;
        }
        (size, item)
    } else {
        let [size, item, per] = parse!(
            rest,
            r" (?:each (?:have|hold|contain)|of|with) ([a-z0-9-]+) ([a-z]+)((?: (?:each|apiece|in each))?)"
        )?;
        if rest.starts_with(" with ") && per.is_empty() {
            return None;
        }
        (size, item)
    };
    let [unit, subject] = parse!(
        query,
        r"how many ([a-z]+)(?: are there| are in (?:the |all (?:the )?)?[a-z]+| (?:does|do) [a-z]+ have|)",
        r"((?: in total| altogether| total| in all)?)"
    )?;
    if !same_unit(unit, item)
        || same_unit(containers, item)
        || !noun(item)
        || !noun(containers)
        // What Ann's brothers have is not hers.
        || (!who.is_empty() && !who.starts_with("there ") && !holder(containers))
    {
        return None;
    }
    let request = &query[..query.len() - subject.len()];
    if let Some((_, container)) = request.split_once(" are in ") {
        if container.split_whitespace().next_back()? != containers {
            return None;
        }
    } else if let Some(person) = request.strip_suffix(" have") {
        let owner = who.split_whitespace().next()?;
        if owner == "there" || !same_owner("", owner, person.split_whitespace().next_back()?) {
            return None;
        }
    }
    count.checked_mul(number(size)?)
}

// Generate only arithmetic with already validated inputs. The exact evaluator
// preserves decimal precision and refuses overflow or division by zero.
fn decimal(value: &str) -> Option<String> {
    if let Some(n) = number(value) {
        return Some(n.to_string());
    }
    let (whole, part) = value.split_once('.')?;
    (!whole.is_empty()
        && !part.is_empty()
        && value.len() <= 20
        && whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit()))
    .then(|| value.to_owned())
}

fn prices(facts: &str, query: &str) -> Option<String> {
    let answer = price_calculation(facts, query)?;
    (!answer.contains('/')
        && !answer.starts_with('-')
        && answer.split_once('.').is_none_or(|(_, p)| p.len() <= 2))
    .then_some(answer)
}

fn price_calculation(facts: &str, query: &str) -> Option<String> {
    if let Some([price, pct, change]) = parse!(
        facts,
        r"(?:a|an|the) [a-z]+ (?:costs|is|sells for|is priced at) \$([0-9.]+) ",
        r"after (?:a |an )?([a-z0-9.-]+)% (discount|reduction|increase|markup)"
    ) {
        let [before] = parse!(query,
            r"what (?:is|was) (?:its|the) (?:original|initial|regular) (?:price|cost)(?: in dollars)?",
            r"((?: before the [a-z]+)?)"
        ).or_else(||parse!(query,
            r"what (?:is|was) (?:its|the) (?:price|cost)(?: in dollars)?( before the [a-z]+)"
        ))?;
        if (!before.is_empty() && before.strip_prefix(" before the ") != Some(change))
            || price.split_once('.').is_some_and(|(_, p)| p.len() > 2)
        {
            return None;
        }
        let op = if matches!(change, "discount" | "reduction") {
            "-"
        } else {
            "+"
        };
        let factor = exact::solve(&format!("100 {op} {}", decimal(pct)?))?;
        if factor.starts_with('-') {
            return None;
        }
        return exact::solve(&format!("{} * 100 / {factor}", decimal(price)?));
    }
    let [n, item, price, each] = parse!(
        facts,
        r"([a-z0-9-]+) ([a-z]+) (?:costs?|is|are|sells? for) \$([0-9.]+)((?: each| apiece| in total| altogether)?)"
    )?;
    let n = match n {
        "each" | "one" | "a" | "an" => 1,
        _ => number(n)?,
    };
    if n == 0 || price.split_once('.').is_some_and(|(_, f)| f.len() > 2) {
        return None;
    }
    let per = if matches!(each, " each" | " apiece") {
        1
    } else {
        n
    };
    let [qty,requested] = parse!(query,
        r"(?:at (?:the|that) same (?:rate|price), )?(?:how much|how many dollars) (?:do|does|would|will) ",
        r"([a-z0-9-]+) ([a-z]+) cost(?: in total| altogether| in dollars| at the same (?:rate|price))?"
    ).or_else(|| parse!(query,
        r"what (?:is|would be) the (?:total )?(?:cost|price) (?:of|for) ([a-z0-9-]+) ([a-z]+)(?: in dollars)?"
    ))?;
    if !noun(item) || !same_unit(item, requested) {
        return None;
    }
    let count = match qty {
        "one" | "a" | "an" => 1,
        _ => number(qty)?,
    };
    exact::solve(&format!("{} * {count} / {per}", decimal(price)?))
}

fn seconds(unit: &str) -> Option<u64> {
    Some(match unit {
        "h" | "hr" | "hrs" | "hour" | "hours" => 3600,
        "min" | "mins" | "minute" | "minutes" => 60,
        "second" | "seconds" | "sec" | "secs" => 1,
        _ => return None,
    })
}

fn rate(facts: &str, query: &str) -> Option<String> {
    let facts = facts
        .replace(" km/h", " km per hour")
        .replace(" mph", " miles per hour");
    let [article, who, action, amount, unit, interval, time] = parse!(
        &facts,
        r"((?:a |an |the )?)([a-z]+) (?:can )?(travels?|drives?|walks?|runs?|cycles?|covers?|",
        r"prints?|produces?|makes?|fills?|reads?|packs?|processes?|writes?) ",
        r"(?:at (?:a (?:constant )?speed of )?)?([a-z0-9.-]+) ([a-z]+) ",
        r"(?:in |every |per |an? )((?:[a-z0-9.-]+ )?)([a-z]+)(?: at a constant (?:rate|speed|pace))?"
    )?;
    let interval = if interval.is_empty() {
        "1".to_owned()
    } else {
        decimal(interval.trim())?
    };
    let amount = decimal(amount)?;
    let time = seconds(time)?;
    let query = query
        .strip_prefix("at the same rate, ")
        .or_else(|| query.strip_prefix("at this rate, "))
        .unwrap_or(query);
    let (inverse, [asked, actor, verb, qty, given]) = if let Some(fields) = parse!(
        query,
        r"how many ([a-z]+) (?:can|does|will|would|do) (?:the )?([a-z]+) ([a-z]+) ",
        r"in ([a-z0-9.-]+) ([a-z]+)(?: at (?:this|the same|that) (?:rate|speed|pace))?"
    ) {
        (false, fields)
    } else {
        (
            true,
            parse!(
                query,
                r"how many ([a-z]+) (?:does|will|would) (?:it take (?:for )?)?(?:the )?([a-z]+) ",
                r"(?:need |take )?to ([a-z]+) ([a-z0-9.-]+) ([a-z]+)(?: at (?:this|the same|that) (?:rate|speed|pace))?"
            )?,
        )
    };
    // An oven or a kiln finishes a whole load at once, full or not.
    if !noun(unit)
        || matches!(
            who,
            "dishwasher"
                | "dryer"
                | "freezer"
                | "grill"
                | "kiln"
                | "microwave"
                | "oven"
                | "stove"
                | "toaster"
                | "washer"
        )
    {
        return None;
    }
    if !same_owner(article, who, actor)
        || !(action == verb || action.strip_suffix('s') == Some(verb))
    {
        return None;
    }
    let distance = matches!(
        unit,
        "km" | "kilometer" | "kilometers" | "kilometres" | "miles" | "mile" | "meters" | "metres"
    );
    let qty = decimal(qty)?;
    if !distance && (amount.contains('.') || inverse && qty.contains('.')) {
        return None;
    }
    if interval.bytes().all(|b| matches!(b, b'0' | b'.')) {
        return None;
    }
    let result = if inverse {
        if !same_unit(given, unit) {
            return None;
        }
        let asked = seconds(asked)?;
        exact::solve(&format!("{qty} * {time} * {interval} / {amount} / {asked}"))?
    } else {
        if !same_unit(asked, unit) {
            return None;
        }
        let given = seconds(given)?;
        exact::solve(&format!("{qty} * {given} * {amount} / {time} / {interval}"))?
    };
    (!result.contains('/') && (inverse || distance || !result.contains('.'))).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::solve;

    #[test]
    fn composition() {
        for (task, result) in [
            ("Leo starts with 22 seeds. He gives away 5, then buys seven more and plants 2. How many seeds does he have left?", None),
            ("I have three pears, buy 4 and then eat 2. How many pears do I have left?", Some("5")),
            ("Kai had 14 cards. She gave 4 away and received two more cards. How many cards does Kai have now?", Some("12")),
            ("Jane has eight cups and Joe has 14. How many cups do they have together? Give just the integer.", Some("22")),
            ("June has nine cards and Paul has 5 cards. How many fewer cards does Paul have than June?",Some("4")),
            ("A has 6 books. B has 10. How many books should B give to A so they have the same number?",Some("2")),
            ("There are six boxes. Each box contains four balls. How many balls are in the boxes?", Some("24")),
            ("Sam bought three packs of six cans each. How many cans does Sam have in total?", Some("18")),
            ("If four notebooks cost $9, how much would seven notebooks cost? Give only the number.",Some("15.75")),
            ("A pencil costs $0.35. What is the cost of 7 pencils?", Some("2.45")),
            ("A copier prints 180 pages in 3 minutes. How many pages can it print in 45 seconds?",Some("45")),
            ("A dress costs $45 after a 25% discount. What was the original price?", Some("60")),
            ("A pump fills 150 tanks every 5 hours. How many minutes would the pump need to fill 12 tanks?", Some("24")),
            ("A truck travels at 45 km/h. How many km will the truck travel in 30 minutes?",Some("22.5")),
        ] {
            assert_eq!(solve(task).as_deref(),result,"{task}");
        }
    }

    #[test]
    fn uncertain() {
        for task in [
            "I have 12 seats and sell 3 tickets. How many seats do I have left?",
            "Matt has nine balls. Simon loses 2. How many balls does Matt have?",
            "Dan has 12 toys. He sells 15 and buys 4. How many toys does he have?",
            "A has 6 books. B has 11. How many books should B give to A so they have the same number?",
            "A has 6 books. B has 10. How many books should B give to C so they have the same number?",
            "I have 5 crates with 20 pears. How many pears do I have?",
            "There are 3 cartons. Each box holds five eggs. How many eggs are there in total?",
            "I have 18446744073709551615 boxes of two pens each. How many pens?",
            "If four books cost $9, how much would seven pencils cost?",
            "A toy costs $1.50. What is the cost of three toys? Integer only.",
            "A book costs $15 after a 100% reduction. What was its original cost?",
            "A book costs $15 after a 50% reduction. What was its cost before the increase?",
            "A toy costs $1.50. What is the cost of three toys? Return JSON.",
            "Three books cost $10. How much would one book cost?",
            "A copier prints 180 pages in 3 minutes. How many pages can it print in 45 seconds? Explain.",
            "A car travels at 60 km/h. How many miles can it travel in four hours?",
            "A copier prints 180 pages in 0 minutes. How many pages can it print in 45 seconds?",
            "A copier prints 30 pages in 1 minute. How many pages can it print in 45 seconds?",
        ] {
            assert_eq!(solve(task),None,"{task}");
        }
    }

    #[test]
    fn a_pronoun_does_not_stand_for_a_thing() {
        for (task, answer) in [
            (
                "The baker has 20 rolls. She sells 3. How many rolls does the baker have left?",
                Some("17"),
            ),
            (
                "The bowl has 12 apples. The bowl gets 5. How many apples does the bowl have now?",
                Some("17"),
            ),
            (
                "The store has 20 shirts. She buys 3. How many shirts does the store have left?",
                None,
            ),
            (
                "The bowl has 12 apples. She gets 5. How many apples does the bowl have left?",
                None,
            ),
            (
                "The shelf has 20 books. He collects 5. How many books does the shelf have left?",
                None,
            ),
            (
                "The store has 30 hats. He buys 4. How many hats does the store have now?",
                None,
            ),
            (
                "A drawer has 9 spoons. They add 2. How many spoons does he have now?",
                None,
            ),
            (
                "The shop has 9 lamps and she has 4. How many lamps do they have together?",
                None,
            ),
            (
                "Nobody has 5 pens and buys 3. How many pens does nobody have now?",
                None,
            ),
        ] {
            assert_eq!(solve(task).as_deref(), answer, "{task}");
        }
    }

    #[test]
    fn a_durable_thing_is_still_there_after_use() {
        for (task, answer) in [
            (
                "Alice has 10 eggs and uses 3. How many eggs does Alice have left?",
                Some("7"),
            ),
            (
                "Tom has 12 stamps. He uses 5. How many stamps does he have now?",
                Some("7"),
            ),
            (
                "A baker has 3 ovens and uses 2. How many ovens does the baker have?",
                None,
            ),
            (
                "Alice has 10 pens and uses 3. How many pens does Alice have in total?",
                None,
            ),
            (
                "Omar has 6 chairs. He uses 4. How many chairs does Omar have now?",
                None,
            ),
            (
                "The teacher has 8 maps and used 2. How many maps does the teacher have?",
                None,
            ),
        ] {
            assert_eq!(solve(task).as_deref(), answer, "{task}");
        }
    }

    #[test]
    fn left_needs_a_loss_and_a_game_won_is_no_gift() {
        for (task, answer) in [
            (
                "Sam has 12 cards and wins 3. How many cards does Sam have now?",
                Some("15"),
            ),
            (
                "Tom has 12 games and wins 3. How many games does Tom have left?",
                None,
            ),
            (
                "Tom has 12 games and loses 3. How many games does Tom have now?",
                None,
            ),
            (
                "Mia has 20 beads and finds 4. How many beads does Mia have left?",
                None,
            ),
            (
                "Raj has 9 coins and buys 5. How many coins does Raj still have?",
                None,
            ),
            (
                "Eva has 7 matches and wins 2. How many matches does Eva have now?",
                None,
            ),
        ] {
            assert_eq!(solve(task).as_deref(), answer, "{task}");
        }
    }

    #[test]
    fn a_number_word_is_not_an_item() {
        for (task, answer) in [
            (
                "Sam has twenty five pens and buys three. How many pens does Sam have now?",
                Some("28"),
            ),
            (
                "Two books cost $5. How much would thirty five books cost?",
                Some("87.5"),
            ),
            (
                "Sam has twenty five and buys three. How many does Sam have now?",
                None,
            ),
            (
                "Sam has twenty five and loses three. How many does Sam have now?",
                None,
            ),
            (
                "Twenty five cost $50. How much would thirty five cost?",
                None,
            ),
            (
                "Sam has two hundred and buys 4. How many does Sam have now?",
                None,
            ),
            (
                "Sam has 3 dozen and buys 4. How many does Sam have now?",
                None,
            ),
            (
                "Lena has forty two and sells six. How many does Lena have now?",
                None,
            ),
            (
                "Two hundred cost $50. How much would three hundred cost?",
                None,
            ),
            (
                "Lena has 5 thousand and finds 9. How many does Lena have now?",
                None,
            ),
            (
                "There are 3 dozen. Each dozen has 4 eggs. How many eggs are there?",
                None,
            ),
        ] {
            assert_eq!(solve(task).as_deref(), answer, "{task}");
        }
    }

    #[test]
    fn what_someones_brothers_have_is_not_theirs() {
        for (task, answer) in [
            ("Ann has 3 boxes. Each box has 4 coins. How many coins does Ann have?", Some("12")),
            ("There are 3 brothers. Each brother has 4 coins. How many coins are there in total?", Some("12")),
            ("Sam has 3 friends with 4 cats each. How many cats does Sam have?", None),
            ("Ann has 3 brothers. Each brother has 4 coins. How many coins does Ann have?", None),
            ("Leo has 6 students. Each student has 2 pencils. How many pencils does Leo have?", None),
            ("Kim has 2 aunts with 5 cars each. How many cars does she have in total?", None),
        ] {
            assert_eq!(solve(task).as_deref(), answer, "{task}");
        }
    }

    #[test]
    fn owners_who_may_overlap_are_not_added() {
        for (task, answer) in [
            (
                "I have 10 books and Tom has 4. How many books do I and Tom have together?",
                Some("14"),
            ),
            (
                "We have 10 books and I have 4. How many books do they have together?",
                None,
            ),
            (
                "The family has 6 phones and Mia has 2. How many phones do they have together?",
                None,
            ),
            (
                "The team has 9 balls and Raj has 3. How many balls do they have in total?",
                None,
            ),
            (
                "They have 7 bikes and Lee has 2. How many bikes do they have altogether?",
                None,
            ),
            (
                "Kids have 7 bikes and Lee has 2. How many bikes do they have altogether?",
                None,
            ),
            (
                "I have 10 books and Tom has 4. How many books do they have together?",
                None,
            ),
        ] {
            assert_eq!(solve(task).as_deref(), answer, "{task}");
        }
    }

    #[test]
    fn a_whole_load_takes_the_same_time_part_filled() {
        for (task, answer) in [
            ("An oven bakes 12 cookies in 10 minutes. How many minutes does it take to bake 6 cookies?", None),
            ("An oven makes 12 rolls in 10 minutes. How many minutes does it take to make 6 rolls?", None),
            ("A kiln produces 30 tiles in 6 hours. How many hours will the kiln need to produce 10 tiles?", None),
            ("A baker bakes 24 pies in 2 hours. How many pies can he bake in 1 hour?", None),
        ] {
            assert_eq!(solve(task).as_deref(), answer, "{task}");
        }
    }
}
