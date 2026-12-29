//! Count the whole numbers in a stated range that meet a list of conditions,
//! by testing every one of them.
use super::clauses;
use super::cond::{self, Cond, Test};
use super::text::{cap, number, Reply};
use super::Question;

/// More candidates than this would take too long to test one by one.
const SPAN: u64 = 100_000;

macro_rules! kind {
    () => {
        r"(?:(positive|natural|counting|whole) )?(?:whole )?(?:numbers|integers)"
    };
}

/// The range a question counts over and the conditions that follow it.
fn range(ask: &str) -> Option<(u64, u64, &str)> {
    if let Some(found) = re!(
        r"^how many (?:of the )?",
        kind!(),
        r" (?:are there )?(from|between) (",
        num!(),
        r") (to|through|and|up to) (",
        num!(),
        r")(?:,? (inclusive|exclusive|inclusively))?,? (?:that |which )?(.+)$"
    )
    .captures(ask)
    {
        let (low, high) = (number(cap(&found, 3))?, number(cap(&found, 5))?);
        let ends = match (found.get(2)?.as_str(), found.get(4)?.as_str(), found.get(6)) {
            ("from", "to" | "through" | "up to", None) => true,
            ("from", "to" | "through" | "up to", Some(word)) | ("between", "and", Some(word)) => {
                word.as_str() != "exclusive"
            }
            // "between 10 and 20" alone does not say whether the ends count.
            _ => return None,
        };
        let rest = ask.get(found.get(7)?.start()..)?;
        return if ends {
            Some((low, high, rest))
        } else {
            Some((low.checked_add(1)?, high.checked_sub(1)?, rest))
        };
    }
    if let Some(found) = re!(
        r"^how many (",
        num!(),
        r")-digit ",
        kind!(),
        r" (?:are there )?(?:that |which )?(.+)$"
    )
    .captures(ask)
    {
        // Whether 0 is a one-digit number is a matter of taste.
        let length = u32::try_from(number(cap(&found, 1))?).ok()?;
        if !(2..=5).contains(&length) {
            return None;
        }
        let low = 10u64.checked_pow(length - 1)?;
        let rest = ask.get(found.get(3)?.start()..)?;
        return Some((low, low.checked_mul(10)?.checked_sub(1)?, rest));
    }
    let found = re!(
        r"^how many ",
        kind!(),
        r" (?:are there )?(?:(less than|below|under|smaller than)",
        r"|up to|not exceeding|no greater than|not greater than|at most|less than or equal to) (",
        num!(),
        r"),? (?:that |which )?(.+)$"
    )
    .captures(ask)?;
    // Zero is a whole number and a multiple of everything, so the kind has
    // to rule it out for the count to start at 1.
    if !matches!(found.get(1)?.as_str(), "positive" | "natural" | "counting") {
        return None;
    }
    let bound = number(cap(&found, 3))?;
    let high = if found.get(2).is_some() {
        bound.checked_sub(1)?
    } else {
        bound
    };
    Some((1, high, ask.get(found.get(4)?.start()..)?))
}

pub(super) fn solve(question: &Question) -> Option<String> {
    let [ask] = question.low.as_slice() else {
        return None;
    };
    if !ask.contains("how many ") || !matches!(question.reply, None | Some(Reply::Number)) {
        return None;
    }
    // "Among the whole numbers from 1 to 50, how many are odd" is put back
    // into the usual order, and "even whole numbers" becomes a condition.
    let turned = re!(r"^(?:among|of) (?:all )?the (.+?),? how many (.+)$")
        .captures(ask)
        .map(|found| format!("how many {} {}", cap(&found, 1), cap(&found, 2)));
    let ask = turned.as_deref().unwrap_or(ask);
    let parity = re!(r"^how many (even|odd) ").captures(ask);
    let plain = parity.as_ref().map(|found| {
        format!(
            "how many {}",
            ask.get(found.get(0).map_or(0, |m| m.end())..).unwrap_or("")
        )
    });
    let (low, high, rest) = range(plain.as_deref().unwrap_or(ask))?;
    if low > high || high - low >= SPAN {
        return None;
    }
    let mut conds = clauses::read(rest, &["they", "that", "which", "each"])?;
    if let Some(found) = parity {
        conds.push(Cond::Value(Test::Even(cap(&found, 1) == "even")));
    }
    let mut count = 0u64;
    let mut buffer = [0u8; 20];
    for value in low..=high {
        if cond::all(&conds, value, cond::digits(value, &mut buffer))? {
            count += 1;
        }
    }
    Some(count.to_string())
}
