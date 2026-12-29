//! Remainders: a count known only by what is left over when it is grouped
//! several ways, and the remainder of a sum of large powers.
use super::text::{cap, eat, number, plural, Reply};
use super::Question;

/// The most candidates a search for the unknown count walks through.
const SPAN: u64 = 1_000_000;

/// Inclusive bounds read from phrases such as "more than 10 but fewer than
/// 20". The flag says the ends were left open to interpretation.
fn bounds(text: &str) -> Option<(u64, u64, bool)> {
    let found = re!(
        r"^(?:(more than|over|above|greater than|at least|no fewer than|not fewer than) (",
        num!(),
        r"),? (?:but|and|yet) (fewer than|less than|under|below|at most|no more than",
        r"|not more than) (",
        num!(),
        r")|between (",
        num!(),
        r") and (",
        num!(),
        r")(?:,? (inclusive|exclusive))?|from (",
        num!(),
        r") to (",
        num!(),
        "))$"
    )
    .captures(text)?;
    if found.get(1).is_some() {
        let (low, high) = (number(cap(&found, 2))?, number(cap(&found, 4))?);
        let low = if matches!(
            cap(&found, 1),
            "at least" | "no fewer than" | "not fewer than"
        ) {
            low
        } else {
            low.checked_add(1)?
        };
        let high = if matches!(cap(&found, 3), "at most" | "no more than" | "not more than") {
            high
        } else {
            high.checked_sub(1)?
        };
        return Some((low, high, false));
    }
    if found.get(5).is_some() {
        let (low, high) = (number(cap(&found, 5))?, number(cap(&found, 6))?);
        return match cap(&found, 7) {
            "inclusive" => Some((low, high, false)),
            "exclusive" => Some((low.checked_add(1)?, high.checked_sub(1)?, false)),
            _ => Some((low, high, true)),
        };
    }
    Some((number(cap(&found, 8))?, number(cap(&found, 9))?, false))
}

/// What the opening sentence fixed: the range and the words to expect later.
struct Setting<'a> {
    range: (u64, u64, bool),
    /// The plural noun being counted; empty for a bare number.
    items: &'a str,
    holder: &'a str,
    /// The words after the noun, as in "students signed up".
    action: &'a str,
}

fn setting(sentence: &str) -> Option<Setting<'_>> {
    if let Some(found) = re!(
        r"^(?:a|an|the|my|our|one) ([a-z]+(?: [a-z]+)?) (?:holds|contains|has|carries|stores",
        r"|houses) (.+) ([a-z]+)$"
    )
    .captures(sentence)
    {
        return Some(Setting {
            range: bounds(cap(&found, 2))?,
            items: cap(&found, 3),
            holder: cap(&found, 1),
            action: "",
        });
    }
    if let Some(found) = re!(
        r"^there are (.+?) ([a-z]+)(?: (?:in|on|at|inside) (?:a|an|the|my|our) ",
        r"([a-z]+(?: [a-z]+)?))?$"
    )
    .captures(sentence)
    {
        if let Some(range) = bounds(cap(&found, 1)) {
            return Some(Setting {
                range,
                items: cap(&found, 2),
                holder: cap(&found, 3),
                action: "",
            });
        }
    }
    if let Some(found) = re!(
        r"^the number of ([a-z]+)(?: (?:in|on|at|inside) (?:a|an|the|my|our) ",
        r"([a-z]+(?: [a-z]+)?))? is (.+)$"
    )
    .captures(sentence)
    {
        return Some(Setting {
            range: bounds(cap(&found, 3))?,
            items: cap(&found, 1),
            holder: cap(&found, 2),
            action: "",
        });
    }
    if let Some(found) = re!(
        r"^(?:(?:a|the|my) (?:certain )?(?:whole |positive )?(?:number|integer) (?:is|lies)",
        r"|i am thinking of a (?:whole |positive )?(?:number|integer)(?: that (?:is|lies))?) (.+)$"
    )
    .captures(sentence)
    {
        return Some(Setting {
            range: bounds(cap(&found, 1))?,
            items: "",
            holder: "",
            action: "",
        });
    }
    // "Between 70 and 110 students signed up": the closing words are kept
    // and have to come back unchanged in the question.
    let found =
        re!(r"^((?:between|more than|over|at least|from) .*\d) ([a-z]+) ([a-z]+(?: [a-z]+){0,3})$")
            .captures(sentence)?;
    Some(Setting {
        range: bounds(cap(&found, 1))?,
        items: cap(&found, 2),
        holder: "",
        action: cap(&found, 3),
    })
}

/// "3 washers", "of them" or nothing between the count and "left over".
fn names(word: &str, items: &str) -> bool {
    word.is_empty()
        || word == "of them"
        || (!items.is_empty() && (word == items || Some(word) == items.strip_suffix('s')))
}

fn left(word: &str) -> Option<u64> {
    match word {
        "none" | "no" | "nothing" => Some(0),
        _ => number(word),
    }
}

/// The grouping statements of one sentence as (group size, left over).
fn groupings(sentence: &str, items: &str, out: &mut Vec<(u64, u64)>) -> Option<()> {
    let mut rest = sentence;
    loop {
        let (size, over, after) = if let Some((found, after)) = eat(
            rule!(
                r"(?:(?:when|if) )?(?:(?:they are|the ([a-z]+) are|it is) )?(?:([a-z]+)",
                r"(?: out| up| off)? )?(?:in|into|by) (?:[a-z]+ of )?(",
                num!(),
                r"|[a-z]+s),? (?:there (?:are|is) )?(none|no|nothing|",
                num!(),
                r")(?: (of them|[a-z]+))?? (?:(?:are|is) )?(?:left over|left|remaining|remains?)"
            ),
            rest,
        ) {
            // "in bags of 11, 5 are left over" may drop the verb once an
            // earlier statement has set the scene.
            let verb = cap(&found, 2);
            let grouped = verb.ends_with("ed")
                || matches!(verb, "put" | "split" | "dealt" | "laid" | "set" | "taken")
                || (verb.is_empty() && !out.is_empty());
            if !grouped || !names(cap(&found, 1), items) || !names(cap(&found, 5), items) {
                return None;
            }
            let size = cap(&found, 3);
            (
                number(size).or_else(|| plural(size))?,
                left(cap(&found, 4))?,
                after,
            )
        } else if let Some((found, after)) = eat(
            rule!(
                r"[a-z]+ing (?:them )?(?:into |in )?(?:as many )?[a-z]+ of (",
                num!(),
                r")(?: as possible)?(?: instead)? leaves (none|no|nothing|",
                num!(),
                r")(?: (of them|[a-z]+))??(?: left)?(?: over| remaining| behind| unused| spare)"
            ),
            rest,
        ) {
            if !names(cap(&found, 3), items) {
                return None;
            }
            (number(cap(&found, 1))?, left(cap(&found, 2))?, after)
        } else if let Some((found, after)) = eat(
            rule!(
                r"(?:(?:it|the number|the total|the count|the number of ([a-z]+)) )?",
                r"(?:leaves |gives |has )?(?:a )?(?:remainder )?(?:of )?(",
                num!(),
                r") (?:when|on being|if)(?: it is)? divided by (",
                num!(),
                ")"
            ),
            rest,
        ) {
            if !names(cap(&found, 1), items) {
                return None;
            }
            (number(cap(&found, 3))?, number(cap(&found, 2))?, after)
        } else {
            let (found, after) = eat(
                rule!(
                    r"(?:when |if )?(?:it is |the number is )?divided by (",
                    num!(),
                    r"),? (?:it leaves |the remainder is |leaves |it gives |gives )",
                    r"(?:a )?(?:remainder )?(?:of )?(",
                    num!(),
                    ")"
                ),
                rest,
            )?;
            (number(cap(&found, 1))?, number(cap(&found, 2))?, after)
        };
        if size < 2 || over >= size || out.len() >= 8 {
            return None;
        }
        out.push((size, over));
        if after.is_empty() {
            return Some(());
        }
        rest = [", and ", "; and ", ", ", "; ", " and ", " but "]
            .iter()
            .find_map(|joiner| after.strip_prefix(joiner))?;
    }
}

fn asked(ask: &str, setting: &Setting) -> bool {
    if setting.items.is_empty() {
        return re!(
            r"^(?:what is|find|determine|work out) (?:the|my|that) (?:number|integer)$",
            r"|^(?:what|which) (?:number|integer) (?:is it|am i thinking of)$"
        )
        .is_match(ask);
    }
    let Some(tail) = ask
        .strip_prefix("exactly ")
        .unwrap_or(ask)
        .strip_prefix("how many ")
        .and_then(|rest| rest.strip_prefix(setting.items))
        .and_then(|rest| rest.strip_prefix(' '))
    else {
        return false;
    };
    if !setting.action.is_empty() {
        return tail == setting.action;
    }
    if matches!(
        tail,
        "are there" | "are there in all" | "are there altogether" | "are there in total"
    ) {
        return true;
    }
    let held = re!(
        r"^(?:(?:are|were) (?:there )?(?:in|on|at|inside) the (.+)",
        r"|(?:does|did) the (.+) (?:hold|contain|have|carry|store|house))$"
    )
    .captures(tail);
    held.is_some_and(|found| {
        let holder = found.get(1).or(found.get(2)).map_or("", |m| m.as_str());
        let last = setting.holder.rsplit(' ').next().unwrap_or("");
        !holder.is_empty() && (holder == setting.holder || holder == last)
    })
}

/// A count in a stated range, pinned down by several remainders.
pub(super) fn together(question: &Question) -> Option<String> {
    let (ask, facts) = question.low.split_last()?;
    let wordy = |s: &String| s.contains("left") || s.contains("remain") || s.contains(" over");
    if facts.len() < 2 || !facts.iter().any(wordy) {
        return None;
    }
    if !matches!(question.reply, None | Some(Reply::Number)) {
        return None;
    }
    let (first, clues) = facts.split_first()?;
    let setting = setting(first)?;
    if !asked(ask, &setting) {
        return None;
    }
    let mut groups = Vec::new();
    for clue in clues {
        groupings(clue, setting.items, &mut groups)?;
    }
    let (low, high, loose) = setting.range;
    let (step, over) = groups.iter().copied().max()?;
    if low > high || (high - low) / step >= SPAN {
        return None;
    }
    // Walk the candidates of the largest group size only.
    let mut value = low.checked_add((over + step - low % step) % step)?;
    let mut found = None;
    while value <= high {
        if groups.iter().all(|(k, r)| value % k == *r) {
            // An end of "between a and b" may or may not count.
            if found.is_some() || (loose && (value == low || value == high)) {
                return None;
            }
            found = Some(value);
        }
        value = value.checked_add(step)?;
    }
    found.map(|value| value.to_string())
}

/// Raise to a power under a modulus by repeated squaring.
fn raise(base: u64, exponent: u64, modulus: u64) -> u64 {
    let modulus = u128::from(modulus);
    let (mut result, mut square, mut left) = (1 % modulus, u128::from(base) % modulus, exponent);
    while left > 0 {
        if left & 1 == 1 {
            result = result * square % modulus;
        }
        square = square * square % modulus;
        left >>= 1;
    }
    u64::try_from(result).unwrap_or(0)
}

/// A sum of products of powers, reduced by a modulus. The true value is
/// tracked too while it fits, so a negative total can be refused.
fn reduce(expression: &str, modulus: u64) -> Option<u64> {
    if !re!(r"^\d+(?: ?(?:\^|\*\*|\*|\+|-) ?\d+)*$").is_match(expression) {
        return None;
    }
    let plain = expression.replace(' ', "").replace("**", "^");
    let wide = u128::from(modulus);
    let (mut total, mut exact) = (0u128, Some(0i128));
    let mut start = 0;
    let mut ends: Vec<usize> = plain.match_indices(['+', '-']).map(|(at, _)| at).collect();
    ends.push(plain.len());
    for end in ends {
        let negative = start > 0 && plain.get(start - 1..start) == Some("-");
        let (mut term, mut value) = (1u128, Some(1i128));
        for factor in plain.get(start..end)?.split('*') {
            let mut parts = factor.split('^');
            let base = number(parts.next()?)?;
            let exponent = parts.next().map_or(Some(1), number)?;
            // A tower of powers is read differently by different people.
            if parts.next().is_some() || (base == 0 && exponent == 0) {
                return None;
            }
            term = term * u128::from(raise(base, exponent, modulus)) % wide;
            value = value.and_then(|v| {
                let power = i128::from(base).checked_pow(u32::try_from(exponent).ok()?)?;
                v.checked_mul(power)
            });
        }
        total = (total + if negative { wide - term } else { term }) % wide;
        exact = exact.and_then(|e| {
            if negative {
                e.checked_sub(value?)
            } else {
                e.checked_add(value?)
            }
        });
        start = end + 1;
    }
    // The remainder of a negative number has no single convention.
    if plain.contains('-') && !exact.is_some_and(|e| e >= 0) {
        return None;
    }
    u64::try_from(total).ok()
}

/// The remainder of an arithmetic expression with powers.
pub(super) fn power(question: &Question) -> Option<String> {
    let (ask, notes) = question.low.split_first()?;
    if !matches!(question.reply, None | Some(Reply::Number)) || notes.len() > 1 {
        return None;
    }
    let (expression, modulus) = if let Some(found) = re!(
        r"^(?:(?:what|which) (?:is the )?remainder (?:is left |results |do you get |do we get ",
        r"|is obtained |remains )?when",
        r"|(?:find|compute|calculate|determine|work out|what is|give) the remainder when) ",
        r"(?:the (?:sum|number|expression|value of) )?(.+) is divided by (\d+)$",
        r"|^(?:what is|find|compute|calculate|evaluate) (?:the value of )?(.+) ",
        r"(?:mod|modulo) (\d+)$",
        r"|^(?:what is|find|compute|calculate|determine|work out) the remainder ",
        r"(?:of|on dividing|when dividing) (.+?),? (?:when (?:it is )?)?(?:divided )?by (\d+)$"
    )
    .captures(ask)
    {
        let at = [1, 3, 5]
            .into_iter()
            .find(|group| found.get(*group).is_some())?;
        (cap(&found, at), number(cap(&found, at + 1))?)
    } else {
        let found = re!(
            r"^(?:what is|find|compute|calculate|determine|work out) the (?:last|units|ones|final) ",
            r"digit of (.+)$"
        )
        .captures(ask)?;
        (cap(&found, 1), 10)
    };
    // One pair of brackets around the whole expression changes nothing.
    let bare = expression
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(expression);
    if !(2..=1_000_000_000_000).contains(&modulus) {
        return None;
    }
    // The only extra sentence allowed explains the power sign in use.
    if let Some(note) = notes.first() {
        let found = re!(
            r"^(?:here,? |note that |note: )?(?:the symbol |the sign )?(\^|\*\*) ",
            r"(?:means|denotes|stands for|indicates|represents|is) ",
            "\"?(?:raised )?(?:to the power(?: of)?|exponentiation|a power|power)\"?$"
        )
        .captures(note)?;
        if !bare.contains(cap(&found, 1)) {
            return None;
        }
    }
    reduce(bare.trim(), modulus).map(|value| value.to_string())
}
