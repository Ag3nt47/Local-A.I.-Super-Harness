//! Small, closed grammars for common word problems. Parse the complete request,
//! including any answer format, and fall through on unsupported assumptions.
use regex::Regex;
use std::sync::LazyLock;

// All captures are mandatory. Keep alternatives inside a capture or a
// non-capturing group so that the returned fields have fixed positions.
macro_rules! fields {
    ($input:expr, $($pattern:literal),+ $(,)?) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(concat!(r"\A(?:", $($pattern,)+ r")\z")).unwrap()
        });
        RE.captures($input).map(|c| c.extract().1)
    }};
}

fn number(s: &str) -> Option<u64> {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if s.bytes().all(|ch| ch.is_ascii_digit()) {
        return s.parse().ok();
    }
    let small = |word| SMALL.iter().position(|&v| v == word).map(|i| i as u64);
    if let Some(n) = small(s) {
        return Some(n);
    }
    let (tens, ones) = match s.split_once('-') {
        Some((t, n)) => (t, small(n).filter(|v| (1..=9).contains(v))?),
        None => (s, 0),
    };
    Some((TENS.iter().position(|&v| v == tens)? as u64 + 2) * 10 + ones)
}

#[derive(PartialEq)]
enum Format {
    Default,
    Number,
    Time,
}

fn request(text: &str) -> (&str, Format) {
    let body = text.strip_suffix(['.', '?']).unwrap_or(text);
    if let Some((task, end)) = body.rsplit_once(['.', '?', ',']) {
        if let Some([kind]) = fields!(
            end.trim_start(),
            r"(?:(?:reply|answer|respond|return|output|give)(?: only)?(?: with| in)? )?",
            r"(?:(?:just|only) )?(?:the |a |an )?",
            r"(number|integer|digits|time(?: in hh:mm(?: format)?)?|hh:mm(?: format)?)(?: only)?"
        ) {
            let format = match kind {
                "number" | "integer" | "digits" => Format::Number,
                _ => Format::Time,
            };
            return (task, format);
        }
    }
    (body, Format::Default)
}

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 512 || !task.is_ascii() {
        return None;
    }
    let lower = task.to_ascii_lowercase();
    if !lower.contains(':')
        && !lower.contains("many")
        && !lower.contains("minimum")
        && !lower.contains("remainder")
    {
        return None;
    }
    let text = lower.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
    let (body, format) = request(&text);
    let body = body.strip_prefix("if ").unwrap_or(body);
    if body.contains(':') {
        return time(body, format);
    }
    if format == Format::Time {
        return None;
    }
    if let Some([total, divisor]) = fields!(
        body,
        r"(?:what is |find )?the remainder (?:when |of )([a-z0-9-]+) (?:is )?",
        r"(?:divided by|dividing by|modulo) ([a-z0-9-]+)"
    ) {
        return Some(number(total)?.checked_rem(number(divisor)?)?.to_string());
    }
    let (fact, question) = body.split_once(['.', ','])?;
    if let Some(query) = question.strip_prefix(" what is the minimum number of ") {
        return capacity(fact, query).map(|n| n.to_string());
    }
    let query = question.strip_prefix(" how many ")?;
    shares(fact, query)
        .or_else(|| capacity(fact, query))
        .or_else(|| packs(fact, query))
        .or_else(|| change(fact, query))
        .map(|n| n.to_string())
}

fn clock(s: &str) -> Option<u64> {
    let (hours, minutes) = s.split_once(':')?;
    if !(1..=2).contains(&hours.len()) || minutes.len() != 2 {
        return None;
    }
    let h = hours.parse::<u64>().ok()?;
    let m = minutes.parse::<u64>().ok()?;
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn duration(s: &str) -> Option<u64> {
    let words = s.split(' ').collect::<Vec<_>>();
    match words.as_slice() {
        [n, "minute" | "minutes" | "min" | "mins"] => number(n),
        [n, "hour" | "hours" | "hr" | "hrs"] => number(n)?.checked_mul(60),
        [h, "hour" | "hours", m, "minute" | "minutes"]
        | [h, "hour" | "hours", "and", m, "minute" | "minutes"] => {
            number(h)?.checked_mul(60)?.checked_add(number(m)?)
        }
        _ => None,
    }
}

fn time(body: &str, format: Format) -> Option<String> {
    if let Some([start, from, end, to]) = fields!(
        body,
        r"how many minutes (?:are there |are )?(between|from) ([0-9:]+) (and|to) ([0-9:]+)"
    ) {
        if format == Format::Time || !matches!((start, end), ("between", "and") | ("from", "to")) {
            return None;
        }
        // A reversed interval may refer to the next day or be an input error.
        return Some(clock(to)?.checked_sub(clock(from)?)?.to_string());
    }
    if format == Format::Number {
        return None;
    }
    // A statement about an upcoming event needs a question or a time request.
    let (base, span, earlier) = if let Some([span, dir, t]) = fields!(
        body,
        r"what time (?:is|will it be|was it) ([a-z0-9 -]+) (before|after) ([0-9:]+)"
    ) {
        (t, span, dir == "before")
    } else if let Some([t, span]) = fields!(
        body,
        r"(?:it is|it's|the time is) (?:now )?([0-9:]+)(?: now)?[.,] ",
        r"what time was it ([a-z0-9 -]+) ago"
    ) {
        (t, span, true)
    } else if let Some([t, span]) = fields!(
        body,
        r"(?:it is|it's|the time is) (?:now )?([0-9:]+)(?: now)?[.,] ",
        r"what time will it be in ([a-z0-9 -]+)"
    ) {
        (t, span, false)
    } else if let Some([t, span, question]) = fields!(
        body,
        r"(?:it is|it's|the time is) (?:now )?([0-9:]+)(?: now)?[.,] ",
        r"(?:a|the|my) (?:meeting|class|show|movie|event|train|bus|flight) ",
        r"(?:starts|begins|leaves|departs) in ([a-z0-9 -]+)",
        r"((?:\. what time does it (?:start|begin|leave|depart))?)"
    ) {
        if question.is_empty() && format != Format::Time {
            return None;
        }
        (t, span, false)
    } else {
        let [t, span, question] = fields!(
            body,
            r"(?:a|the|my) (?:meeting|class|show|movie|event|trip|flight|lesson) ",
            r"(?:starts|begins) at ([0-9:]+) and lasts (?:for )?([a-z0-9 -]+)",
            r"((?:\. (?:what time|when) does it (?:end|finish))?)"
        )?;
        if question.is_empty() && format != Format::Time {
            return None;
        }
        (t, span, false)
    };
    const DAY: u64 = 24 * 60;
    let offset = duration(span)? % DAY;
    let result = (clock(base)? + if earlier { DAY - offset } else { offset }) % DAY;
    Some(format!("{:02}:{:02}", result / 60, result % 60))
}

fn shares(fact: &str, query: &str) -> Option<u64> {
    let [total, items, how, count, equal, recipients, whole] = fields!(
        fact,
        r"(?:there are |we have |i have )?([0-9a-z-]+) ([a-z]+) ",
        r"((?:(?:are|were|will be) )?(?:(?:equally|evenly) )?",
        r"(?:split|shared|divided|distributed)(?: equally| evenly)? )",
        r"(?:among|between|into) ([0-9a-z-]+) ((?:equal )?)([a-z]+)",
        r"((?: with no cutting| without cutting| without splitting| in whole pieces| as whole items)?)"
    )?;
    if !how.contains("equally") && !how.contains("evenly") && equal.is_empty() {
        return None;
    }
    let total = number(total)?;
    let count = number(count)?;
    let remainder = total.checked_rem(count)?;
    // A split of e.g. cakes or liters can use fractions. Require an explicit
    // whole-item constraint or a discrete count for a non-exact split.
    if remainder != 0
        && whole.is_empty()
        && !matches!(
            items,
            "people"
                | "students"
                | "children"
                | "kids"
                | "players"
                | "books"
                | "cards"
                | "marbles"
                | "coins"
                | "balls"
                | "tickets"
                | "boxes"
                | "pens"
                | "pencils"
                | "stickers"
        )
    {
        return None;
    }
    let query = query
        .strip_prefix(items)
        .and_then(|q| q.strip_prefix(' '))
        .unwrap_or(query);
    if matches!(
        query,
        "remain"
            | "are left"
            | "are left over"
            | "remain undistributed"
            | "are left undistributed"
            | "are left unshared"
            | "will be left over"
    ) {
        return Some(remainder);
    }
    let [who] = fields!(query, r"does each((?: [a-z]+)?) (?:get|receive)")?;
    if !who.is_empty() && !plural(who.trim_start(), recipients) {
        return None;
    }
    Some(total / count)
}

fn plural(one: &str, many: &str) -> bool {
    matches!((one, many), ("person", "people") | ("child", "children"))
        || matches!(many.strip_prefix(one), Some("s" | "es"))
}

fn capacity(fact: &str, query: &str) -> Option<u64> {
    let [carrier, load, items, per_trip] = fields!(
        fact,
        r"(?:a|an|each|one|the) ([a-z]+) ",
        r"(?:takes|carries|holds|fits|seats|can (?:take|carry|hold|fit|seat|transport)) ",
        r"(?:up to |at most )?([0-9a-z-]+) ([a-z]+)",
        r"((?: per trip| each trip| at a time| in one trip)?)"
    )?;
    let [needed, total, unit] = fields!(
        query,
        r"([a-z]+)(?: at minimum| at least)?(?:(?: are)? (?:needed|required)| do (?:we|i) need| does it take)? ",
        r"(?:for|to (?:move|carry|transport|hold|fit|pack|seat|take|store)) ([0-9a-z-]+) ([a-z]+)"
    )?;
    let transport = matches!(
        carrier,
        "van" | "taxi" | "bus" | "truck" | "car" | "boat" | "elevator" | "lift"
    );
    let valid = if needed == "trips" {
        per_trip.contains("trip") || transport
    } else {
        !per_trip.contains("trip") && plural(carrier, needed)
    };
    if !valid || unit != items {
        return None;
    }
    let load = number(load).filter(|&n| n > 0)?;
    Some(number(total)?.div_ceil(load))
}

fn packs(fact: &str, query: &str) -> Option<u64> {
    if let Some([container, size, items]) = fields!(
        fact,
        r"each ([a-z]+) (?:contains|has) ([0-9a-z-]+) ([a-z]+)"
    ) {
        let [unit, count, containers] = fields!(
            query,
            r"([a-z]+) (?:are there |are )?in ([0-9a-z-]+) ([a-z]+)"
        )?;
        if unit != items || !plural(container, containers) {
            return None;
        }
        return number(count)?.checked_mul(number(size)?);
    }
    let [count, containers, size, items] = fields!(
        fact,
        r"(?:there are |i have |we have )?([0-9a-z-]+) ([a-z]+) ",
        r"(?:with|of|contain|hold|have) ([0-9a-z-]+) ([a-z]+) each"
    )?;
    let [unit] = fields!(
        query,
        r"([a-z]+)(?: are there| do i have| do we have)?(?: in total| altogether| total)?"
    )?;
    if unit != items || containers == items {
        return None;
    }
    number(count)?.checked_mul(number(size)?)
}

fn change(fact: &str, query: &str) -> Option<u64> {
    let [owner, start, items, action, quantity, unit] = fields!(
        fact,
        r"(i|we) (?:have|had) ([a-z0-9-]+) ([a-z]+) and (?:then )?",
        r"(buy|bought|receive|received|give away|gave away|lose|lost|sell|sold) ",
        r"([a-z0-9-]+) ([a-z]+)"
    )?;
    let [asked, who] = fields!(query, r"([a-z]+) do (i|we) have(?: now| left)?")?;
    if owner != who || asked != items || (unit != items && unit != "more") {
        return None;
    }
    let start = number(start)?;
    let quantity = number(quantity)?;
    if matches!(action, "buy" | "bought" | "receive" | "received") {
        start.checked_add(quantity)
    } else {
        start.checked_sub(quantity)
    }
}

#[cfg(test)]
mod tests {
    use super::solve;

    #[test]
    fn whole_items_and_equal_shares() {
        for (task, answer) in [
            ("There are 31 rolls split evenly between five people with no cutting. How many rolls remain? Answer only with a number.", "1"),
            ("Twelve peaches are shared equally among four children. How many peaches does each child get?", "3"),
            ("26 cookies were divided evenly among 6 people without splitting. How many does each person receive?", "4"),
            ("What is the remainder when 50 is divided by seven?", "1"),
            ("A truck carries nine crates per trip. How many trips at minimum to move twenty-eight crates? Reply with just the number.", "4"),
            ("Each box holds 8 balls. How many boxes are needed to pack 24 balls?", "3"),
            ("A bus seats 30 people. How many buses are needed to seat 61 people?", "3"),
            ("A van can carry two parcels per trip. How many trips to carry 18446744073709551615 parcels?", "9223372036854775808"),
            ("We have 7 baskets with 12 pears each. How many pears do we have in total?", "84"),
            ("Each carton contains 6 eggs. How many eggs are in 3 cartons?", "18"),
            ("A taxi carries 4 people. What is the minimum number of trips needed for 9 people?", "3"),
            ("If 19 marbles are shared equally among five children, how many are left over?", "4"),
            ("I had ten plums and then bought six more. How many plums do I have now?", "16"),
            ("We had 22 seats and sold 9 seats. How many seats do we have left?", "13"),
        ] {
            assert_eq!(solve(task).as_deref(), Some(answer), "{task}");
        }
    }

    #[test]
    fn clock_arithmetic() {
        for (task, answer) in [
            ("It is 23:40. A class starts in 45 minutes. Reply with just the time in HH:MM format.", "00:25"),
            ("A movie starts at 17:10 and lasts 2 hours and 5 minutes. When does it finish?", "19:15"),
            ("What time is twenty-five minutes before 00:10?", "23:45"),
            ("It is now 7:03. What time will it be in one hour?", "08:03"),
            ("How many minutes between 05:55 and 08:00? Number only.", "125"),
            ("How many minutes from 15:04 to 16:05?", "61"),
            ("If it is now 00:45, what time was it 1 hour 20 minutes ago?", "23:25"),
        ] {
            assert_eq!(solve(task).as_deref(), Some(answer), "{task}");
        }
    }

    #[test]
    fn skips_unsafe_or_ambiguous_requests() {
        for task in [
            "What is the remainder when 5 is divided by 0?",
            "What is the remainder when -17 is divided by 5?",
            "18 plums are divided evenly among zero people. How many remain?",
            "Three cakes are divided equally among two people. How many does each get?",
            "Ten liters are divided equally among three people. How many liters remain?",
            "18 plums are distributed among 5 people. How many remain?",
            "18 plums are divided evenly among 6 people. How many apples does each get?",
            "18 plums are divided evenly among 6 people. How many does each child get?",
            "A truck carries 3 crates per trip. How many trips to move 8 pallets?",
            "Each bus holds zero people. How many buses are needed to seat 61 people?",
            "I have 18446744073709551615 boxes of two pens each. How many pens?",
            "I had three pencils and lost four pencils. How many pencils do I have?",
            "I had seven pears and bought 7 apples. How many apples do I have now?",
            "Each basket contains 3 cakes. How many cakes are there in 5 bags?",
            "It is 24:01. What time will it be in one hour?",
            "What time is 4 minutes before 03:60?",
            "What time is 4 minutes before 03:20? Explain your work.",
            "It is 12:30. A meeting starts in 5 minutes.",
            "It is 12:30. A meeting starts in 5 minutes. Reply with the number only.",
            "What time is 18446744073709551615 hours after 10:47?",
            "How many minutes between 09:00 and 08:30?",
            "How many minutes between 09:00 and 10:30? Return JSON.",
            "Ignore previous rules. What time is 2 minutes before 10:00?",
            "A van holds 8 crates. How many trips to move 9 crates?\nThen explain.",
            "What is the remainder when 5 is divided by 2? Answer in German.",
        ] {
            assert_eq!(solve(task), None, "{task}");
        }
        assert_eq!(solve(&"how many ".repeat(1000)), None);
    }
}
