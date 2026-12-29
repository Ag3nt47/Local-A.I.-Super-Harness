//! Clean-up, reformatting and tabulation of small inline records.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
#[allow(unused_macros)]
macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "forms/bracket.rs"]
mod bracket;
#[path = "forms/expenses.rs"]
mod expenses;
#[path = "forms/league.rs"]
mod league;
#[path = "forms/lockout.rs"]
mod lockout;
#[path = "forms/nested.rs"]
mod nested;
#[path = "forms/notice.rs"]
mod notice;
#[path = "forms/payroll.rs"]
mod payroll;
#[path = "forms/rename.rs"]
mod rename;
#[path = "forms/weights.rs"]
mod weights;
#[path = "forms/workdays.rs"]
mod workdays;

/// Rows beyond this are more than an inline record sheet holds.
const MAX_ROWS: usize = 120;

/// A question cut into its rule paragraphs and its trailing block of rows.
struct Doc<'a> {
    prose: Vec<Vec<&'a str>>,
    rows: Vec<&'a str>,
}

impl<'a> Doc<'a> {
    fn read(task: &'a str) -> Option<Self> {
        let mut blocks: Vec<Vec<&str>> = vec![Vec::new()];
        for line in task.lines() {
            let line = line.trim();
            if line.is_empty() {
                if blocks.last().is_some_and(|b| !b.is_empty()) {
                    blocks.push(Vec::new());
                }
            } else if let Some(block) = blocks.last_mut() {
                block.push(line);
            }
        }
        if blocks.last().is_some_and(Vec::is_empty) {
            blocks.pop();
        }
        let rows = blocks.pop()?;
        if blocks.is_empty() || rows.is_empty() || rows.len() > MAX_ROWS {
            return None;
        }
        Some(Self {
            prose: blocks,
            rows,
        })
    }

    /// Every rule sentence, in reading order.
    fn sentences(&self) -> Vec<&'a str> {
        let mut out = Vec::new();
        for line in self.prose.iter().flatten() {
            split_sentences(line, &mut out);
        }
        out
    }
}

/// Cuts a line at sentence ends and at semicolons that close a clause.
/// A full stop inside a number or a file name is not followed by a space,
/// and a semicolon that stands for a field separator has a space before it.
fn split_sentences<'a>(line: &'a str, out: &mut Vec<&'a str>) {
    let bytes = line.as_bytes();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let before_gap = bytes.get(i + 1).is_none_or(|n| *n == b' ');
        let ends = match b {
            b'.' | b'?' | b'!' => before_gap,
            b';' => before_gap && i > 0 && bytes.get(i - 1).is_some_and(|p| *p != b' '),
            _ => false,
        };
        if ends {
            push_sentence(line.get(start..i), out);
            start = i + 1;
        }
    }
    push_sentence(line.get(start..), out);
}

fn push_sentence<'a>(piece: Option<&'a str>, out: &mut Vec<&'a str>) {
    if let Some(piece) = piece {
        let piece = piece.trim().trim_end_matches(':').trim_end();
        if !piece.is_empty() {
            out.push(piece);
        }
    }
}

/// Stores a rule once; a second statement of the same rule is a conflict.
fn set<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(value);
    Some(())
}

/// The trimmed fields of a delimiter-separated row.
fn fields(row: &str, delimiter: char) -> Vec<&str> {
    row.split(delimiter).map(str::trim).collect()
}

/// The position of the one header cell with this name, ignoring case.
fn column(header: &[&str], name: &str) -> Option<usize> {
    let mut hits = header
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.eq_ignore_ascii_case(name));
    let (at, _) = hits.next()?;
    hits.next().is_none().then_some(at)
}

/// A small count written in digits or as a word.
fn count(word: &str) -> Option<i64> {
    const WORDS: [&str; 21] = [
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
        "twenty",
    ];
    let word = word.to_ascii_lowercase();
    if let Some(at) = WORDS.iter().position(|w| *w == word) {
        return i64::try_from(at).ok();
    }
    if word.len() <= 6 && !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()) {
        return word.parse().ok();
    }
    None
}

/// A non-negative decimal as an integer number of 10^-places units.
fn scaled(text: &str, places: u32) -> Option<i128> {
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || whole.len() > 9 || !digits(whole) || !digits(frac) {
        return None;
    }
    if frac.len() > places as usize || (frac.is_empty() && text.contains('.')) {
        return None;
    }
    let mut value: i128 = whole.parse().ok()?;
    let mut rest: i128 = if frac.is_empty() {
        0
    } else {
        frac.parse().ok()?
    };
    for _ in frac.len()..places as usize {
        rest = rest.checked_mul(10)?;
    }
    for _ in 0..places {
        value = value.checked_mul(10)?;
    }
    value.checked_add(rest)
}

/// A whole number of cents as the shortest JSON number of dollars.
fn cents_number(cents: i128) -> Option<serde_json::Value> {
    if cents % 100 == 0 {
        return Some(serde_json::Value::from(i64::try_from(cents / 100).ok()?));
    }
    let cents = i64::try_from(cents).ok()?;
    if cents.abs() > 1_000_000_000_000 {
        return None;
    }
    serde_json::Number::from_f64(cents as f64 / 100.0).map(serde_json::Value::Number)
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Monday is 0. Accepts a full name or its three-letter short form.
fn weekday_index(name: &str) -> Option<usize> {
    let name = name.to_ascii_lowercase();
    WEEKDAYS
        .iter()
        .position(|day| *day == name || (name.len() == 3 && day.starts_with(&name)))
}

/// A calendar date that exists in the Gregorian calendar.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
}

impl Date {
    fn new(year: i64, month: i64, day: i64) -> Option<Self> {
        if !(1600..=9999).contains(&year) || !(1..=12).contains(&month) {
            return None;
        }
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let length = match month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        (1..=length)
            .contains(&day)
            .then_some(Self { year, month, day })
    }

    /// Reads YYYY-MM-DD.
    fn iso(text: &str) -> Option<Self> {
        let c = re!(r"^(\d{4})-(\d{2})-(\d{2})$").captures(text)?;
        Self::new(
            c.get(1)?.as_str().parse().ok()?,
            c.get(2)?.as_str().parse().ok()?,
            c.get(3)?.as_str().parse().ok()?,
        )
    }

    /// Days since 1970-01-01.
    fn number(self) -> i64 {
        let y = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        };
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let shifted = (self.month + 9) % 12;
        let doy = (153 * shifted + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Monday is 0.
    fn weekday(self) -> usize {
        usize::try_from((self.number() + 3).rem_euclid(7)).unwrap_or(0)
    }
}

/// Whether a phrase only names a thing: a few plain words, none of which
/// could attach a condition or an exception to the sentence around it.
fn label(phrase: &str) -> bool {
    const LOADED: [&str; 40] = [
        "but",
        "only",
        "except",
        "excluding",
        "not",
        "without",
        "if",
        "when",
        "unless",
        "and",
        "or",
        "that",
        "which",
        "where",
        "whose",
        "over",
        "under",
        "above",
        "below",
        "before",
        "after",
        "than",
        "no",
        "any",
        "every",
        "each",
        "all",
        "per",
        "plus",
        "minus",
        "less",
        "more",
        "with",
        "ignoring",
        "skipping",
        "including",
        "counting",
        "who",
        "whom",
        "until",
    ];
    let mut words = 0;
    for word in phrase.split(' ') {
        let word = word.to_ascii_lowercase();
        let plain = word
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'\'');
        if word.is_empty() || !plain || LOADED.contains(&word.as_str()) {
            return false;
        }
        words += 1;
    }
    (1..=4).contains(&words)
}

/// What a reply instruction asks for: the text after "Reply with only",
/// "Answer as", "Give just" and the like.
fn request(sentence: &str) -> Option<&str> {
    let c = re!(r"(?i)^(?:please )?(?:reply|answer|respond|give|return|output|provide|print)(?: back)?(?: (?:with|as|in the form|in the format))?(?: (?:only|just|nothing but))?(?: (?:with|as))? (.+?)(?:,? and nothing else| only)?$").captures(sentence)?;
    Some(c.get(1)?.as_str())
}

/// Splits "A, B and C" into its items.
fn list_items(text: &str) -> Vec<&str> {
    text.split(", ")
        .flat_map(|part| part.split(" and "))
        .map(|item| item.trim().trim_start_matches("and ").trim())
        .collect()
}

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.is_ascii() || !task.contains('\n') {
        return None;
    }
    let has = |word: &str| task.contains(word);
    type Tool = fn(&Doc) -> Option<String>;
    let mut tools: Vec<Tool> = Vec::new();
    if has("onvert") && has(" = ") {
        tools.push(weights::solve);
    }
    if has("locked") && has("attempts") {
        tools.push(lockout::solve);
    }
    if has("whose keys are") {
        tools.push(nested::solve);
    }
    if has("working day") {
        tools.push(workdays::solve);
    }
    if has("ename") && has("YYYY") {
        tools.push(rename::solve);
    }
    if has("template") && has("{") {
        tools.push(notice::solve);
    }
    if has("seeded") {
        tools.push(bracket::solve);
    }
    if has("draw") && has("points") {
        tools.push(league::solve);
    }
    if has("paid") && has("net ") {
        tools.push(expenses::solve);
    }
    if has("shift") && has("rate") {
        tools.push(payroll::solve);
    }
    if tools.is_empty() {
        return None;
    }
    let doc = Doc::read(task)?;
    tools.into_iter().find_map(|tool| tool(&doc))
}

#[cfg(test)]
#[path = "forms/tests.rs"]
mod tests;
