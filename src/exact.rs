//! Closed, bounded arithmetic for requests we can answer without inference.
//! Every output contains only numbers and fixed unit names. Never evaluate code.

#[derive(Clone, Copy)]
struct Ratio(i128, i128);

impl Ratio {
    fn new(n: i128, d: i128) -> Option<Self> {
        if d == 0 {
            return None;
        }
        let (mut a, mut b) = (n.checked_abs()?, d.checked_abs()?);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let divisor = if d < 0 { -a } else { a };
        Some(Self(n / divisor, d / divisor))
    }

    fn apply(self, op: u8, rhs: Self) -> Option<Self> {
        let (Self(a, b), Self(c, d)) = (self, rhs);
        match op {
            b'+' => Self::new(
                a.checked_mul(d)?.checked_add(b.checked_mul(c)?)?,
                b.checked_mul(d)?,
            ),
            b'-' => Self::new(
                a.checked_mul(d)?.checked_sub(b.checked_mul(c)?)?,
                b.checked_mul(d)?,
            ),
            b'*' => Self::new(a.checked_mul(c)?, b.checked_mul(d)?),
            b'/' => Self::new(a.checked_mul(d)?, b.checked_mul(c)?),
            _ => None,
        }
    }

    // Use short terminating decimals. Keep an exact fraction otherwise.
    fn render(self) -> String {
        let Self(n, d) = self;
        if d == 1 {
            return n.to_string();
        }
        let sign = if n < 0 { "-" } else { "" };
        let mut decimal = format!("{sign}{}.", n.abs() / d);
        let mut r = n.abs() % d;
        for _ in 0..18 {
            let Some(next) = r.checked_mul(10) else { break };
            decimal.push((b'0' + (next / d) as u8) as char);
            r = next % d;
            if r == 0 {
                return decimal;
            }
        }
        format!("{n}/{d}")
    }
}

fn decimal(value: &str) -> Option<Ratio> {
    let (whole, part) = value.split_once('.').unwrap_or((value, ""));
    if value.ends_with('.') || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = format!("{whole}{part}");
    let n = digits.parse().ok()?;
    Ratio::new(n, 10_i128.checked_pow(part.len() as u32)?)
}

// Preserve coefficients rather than plugging in numerical guesses. A product
// of variables or variable denominator leaves this domain, even if a later
// operation might cancel it.
#[derive(Clone, Copy)]
struct Linear {
    x: Ratio,
    constant: Ratio,
}

impl Linear {
    fn apply(self, op: u8, rhs: Self) -> Option<Self> {
        let x = match op {
            b'+' | b'-' => self.x.apply(op, rhs.x)?,
            b'*' if self.x.0 == 0 => self.constant.apply(op, rhs.x)?,
            b'*' | b'/' if rhs.x.0 == 0 => self.x.apply(op, rhs.constant)?,
            _ => return None,
        };
        Some(Self {
            x,
            constant: self.constant.apply(op, rhs.constant)?,
        })
    }
}

struct Parser<'a> {
    rest: &'a str,
    has_op: bool,
    equation: bool,
}

impl Parser<'_> {
    fn take(&mut self, chars: &[u8]) -> Option<u8> {
        self.rest = self.rest.trim_start();
        let c = *self.rest.as_bytes().first()?;
        if !chars.contains(&c) {
            return None;
        }
        self.rest = &self.rest[1..];
        Some(c)
    }

    fn atom(&mut self, depth: u8) -> Option<Linear> {
        let negative = self.take(b"-").is_some();
        let value = if self.take(b"(").is_some() {
            let inner = self.sum(depth.checked_sub(1)?)?;
            self.take(b")")?;
            inner
        } else if self.equation && self.take(b"x").is_some() {
            Linear {
                x: Ratio(1, 1),
                constant: Ratio(0, 1),
            }
        } else {
            let len = self
                .rest
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            let (head, tail) = self.rest.split_at(len);
            self.rest = tail;
            let number = decimal(head)?;
            if self.equation && self.take(b"x").is_some() {
                Linear {
                    x: number,
                    constant: Ratio(0, 1),
                }
            } else {
                Linear {
                    x: Ratio(0, 1),
                    constant: number,
                }
            }
        };
        Some(if negative {
            Linear {
                x: Ratio(-value.x.0, value.x.1),
                constant: Ratio(-value.constant.0, value.constant.1),
            }
        } else {
            value
        })
    }

    fn product(&mut self, depth: u8) -> Option<Linear> {
        let mut value = self.atom(depth)?;
        while let Some(op) = self.take(b"*/") {
            self.has_op = true;
            let argument = self.rest.trim_start();
            let rhs = self.atom(depth)?;
            // Decline ambiguous implicit multiplication in a denominator.
            if op == b'/'
                && self.equation
                && !argument.starts_with('(')
                && argument[..argument.len() - self.rest.len()].contains('x')
            {
                return None;
            }
            value = value.apply(op, rhs)?;
        }
        Some(value)
    }

    fn sum(&mut self, depth: u8) -> Option<Linear> {
        let mut value = self.product(depth)?;
        while let Some(op) = self.take(b"+-") {
            self.has_op = true;
            value = value.apply(op, self.product(depth)?)?;
        }
        Some(value)
    }
}

fn linear(question: &str) -> Option<String> {
    let equation = [
        "solve for x:",
        "solve for x ",
        "find x:",
        "solve ",
        "solve:",
    ]
    .into_iter()
    .find_map(|p| question.strip_prefix(p))?;
    let (a, b) = equation.split_once('=')?;
    let side = |rest: &str| {
        let mut parser = Parser {
            rest,
            has_op: false,
            equation: true,
        };
        let value = parser.sum(16)?;
        parser.rest.trim().is_empty().then_some(value)
    };
    let left = side(a)?;
    let right = side(b)?;
    let coefficient = left.x.apply(b'-', right.x)?;
    let diff = right.constant.apply(b'-', left.constant)?;
    Some(diff.apply(b'/', coefficient)?.render())
}

fn stats(query: &str) -> Option<String> {
    let (function, list) = query
        .strip_prefix("the ")
        .unwrap_or(query)
        .split_once(" of ")?;
    if !matches!(
        function,
        "mean" | "average" | "median" | "sum" | "minimum" | "maximum" | "range"
    ) {
        return None;
    }
    if !list.starts_with('[')
        && list
            .split(',')
            .skip(1)
            .any(|part| part.bytes().take_while(u8::is_ascii_digit).count() == 3)
    {
        return None;
    }
    let list = list
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(list);
    if !list.contains(',') {
        return None;
    }
    let mut values = list
        .split(',')
        .map(|s| decimal(s.trim()))
        .collect::<Option<Vec<_>>>()?;
    let n = values.len();
    if matches!(function, "sum" | "mean" | "average") {
        let total = values
            .into_iter()
            .try_fold(Ratio(0, 1), |x, y| x.apply(b'+', y))?;
        return Some(
            if function == "sum" {
                total
            } else {
                total.apply(b'/', Ratio(n as i128, 1))?
            }
            .render(),
        );
    }
    // Compare fractions with checked arithmetic. The entire question is bounded to 256 bytes.
    for i in 1..n {
        for j in (1..=i).rev() {
            if values[j].apply(b'-', values[j - 1])?.0 >= 0 {
                break;
            }
            values.swap(j, j - 1);
        }
    }
    Some(
        match function {
            "minimum" => values[0],
            "maximum" => values[n - 1],
            "range" => values[n - 1].apply(b'-', values[0])?,
            _ if n % 2 == 1 => values[n / 2],
            _ => values[n / 2 - 1]
                .apply(b'+', values[n / 2])?
                .apply(b'/', Ratio(2, 1))?,
        }
        .render(),
    )
}

// Group, scale in that group's smallest unit, canonical output name.
fn unit(word: &str) -> Option<(&'static str, i128, &'static str)> {
    Some(match word {
        "ms" | "millisecond" | "milliseconds" => ("time", 1, "ms"),
        "s" | "sec" | "second" | "seconds" => ("time", 1000, "s"),
        "min" | "minute" | "minutes" => ("time", 60_000, "min"),
        "h" | "hr" | "hour" | "hours" => ("time", 3_600_000, "h"),
        "day" | "days" => ("time", 86_400_000, "days"),
        "mm" | "millimeter" | "millimeters" => ("length", 1000, "mm"),
        "cm" | "centimeter" | "centimeters" => ("length", 10_000, "cm"),
        "m" | "meter" | "meters" | "metre" | "metres" => ("length", 1_000_000, "m"),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
            ("length", 1_000_000_000, "km")
        }
        "in" | "inch" | "inches" => ("length", 25_400, "in"),
        "ft" | "foot" | "feet" => ("length", 304_800, "ft"),
        "mi" | "mile" | "miles" => ("length", 1_609_344_000, "mi"),
        "mg" | "milligram" | "milligrams" => ("mass", 1, "mg"),
        "g" | "gram" | "grams" => ("mass", 1000, "g"),
        "kg" | "kilogram" | "kilograms" => ("mass", 1_000_000, "kg"),
        _ => return None,
    })
}

fn convert(query: &str) -> Option<String> {
    let words = query.split_whitespace().collect::<Vec<_>>();
    let (amount, from, to) = match words.as_slice() {
        [amount, from, "to" | "in", to]
        | ["convert", amount, from, "to" | "in", to]
        | ["how", "many", to, "in", amount, from]
        | ["how", "many", to, "are", "in", amount, from] => (*amount, *from, *to),
        _ => return None,
    };
    let (source, a, _) = unit(from)?;
    let (target, b, name) = unit(to)?;
    if source != target {
        return None;
    }
    let value = decimal(amount)?.apply(b'*', Ratio::new(a, b)?)?;
    let label = if name == "days" && value.0.abs() == value.1 {
        "day"
    } else {
        name
    };
    Some(format!("{} {label}", value.render()))
}

fn ordinal(date: &str) -> Option<i32> {
    let mut parts = date.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some()
        || (y.len(), m.len(), d.len()) != (4, 2, 2)
        || !date.bytes().all(|b| b.is_ascii_digit() || b == b'-')
    {
        return None;
    }
    let (year, month, day) = (
        y.parse::<i32>().ok()?,
        m.parse::<usize>().ok()?,
        d.parse::<i32>().ok()?,
    );
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let lengths = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if year == 0 || !(1..=12).contains(&month) || !(1..=lengths[month - 1]).contains(&day) {
        return None;
    }
    let prev = year - 1;
    Some(
        prev * 365 + prev / 4 - prev / 100
            + prev / 400
            + lengths[..month - 1].iter().sum::<i32>()
            + day,
    )
}

pub fn solve(task: &str) -> Option<String> {
    if task.len() > 256 {
        return None;
    }
    let input = task
        .trim()
        .to_ascii_lowercase()
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-");
    let numeric = input
        .split_once(['?', '\n'])
        .or_else(|| input.split_once(". "))
        .filter(|(_, tail)| {
            matches!(
                tail.trim().trim_end_matches('.'),
                "number only"
                    | "answer only"
                    | "answer with just the number"
                    | "reply with just the number"
                    | "give only the number"
                    | "only the number"
                    | "answer only with a number"
                    | "return only the number"
                    | "reply with only the number"
                    | "just the number"
                    | "output only the number"
                    | "reply with a number only"
            )
        });
    let input = numeric.map_or(input.as_str(), |(head, _)| head).trim_end();
    let input = input.strip_suffix('?').unwrap_or(input).trim_end();
    if input.contains('=') {
        return linear(input.trim_end_matches('.'));
    }
    let prefix = ["what is ", "calculate ", "compute ", "calc "]
        .into_iter()
        .find_map(|p| input.strip_prefix(p));
    let query = prefix.unwrap_or(input).trim();
    if query.contains(',') {
        return stats(query);
    }
    if let Some(dates) = query
        .strip_prefix("how many days between ")
        .or_else(|| query.strip_prefix("days between "))
    {
        let (a, b) = dates.split_once(" and ")?;
        let days = (ordinal(a)? - ordinal(b)?).abs();
        if numeric.is_some() {
            return Some(days.to_string());
        }
        return Some(if days == 1 {
            "1 day".into()
        } else {
            format!("{days} days")
        });
    }
    if let Some((left, right)) = query.split_once(" of ") {
        let percent = left
            .strip_suffix('%')
            .or_else(|| left.strip_suffix(" percent"))?;
        return Some(
            decimal(percent.trim())?
                .apply(b'/', Ratio(100, 1))?
                .apply(b'*', decimal(right.trim())?)?
                .render(),
        );
    }
    if query.bytes().any(|b| b.is_ascii_alphabetic()) {
        // Case changes SI prefixes (e.g. Mg and mg have very different scales).
        if task.split_whitespace().any(|w| {
            let symbol = w.trim_end_matches(['?', '.']);
            symbol.len() <= 3
                && symbol.bytes().any(|b| b.is_ascii_uppercase())
                && unit(&symbol.to_ascii_lowercase()).is_some()
        }) {
            return None;
        }
        let converted = convert(query)?;
        if numeric.is_some() {
            return Some(converted.split_once(' ')?.0.into());
        }
        return Some(converted);
    }
    // Avoid interpreting bare dates, phone numbers and ranges as arithmetic.
    if !task.contains(['÷', '−'])
        && !query.contains(['+', '*', '(', ')', ' '])
        && (query.matches(['-', '/']).count() >= 2
            || (prefix.is_none() && query.contains(['-', '/'])))
    {
        return None;
    }
    let mut parser = Parser {
        rest: query,
        has_op: false,
        equation: false,
    };
    let value = parser.sum(16)?;
    (parser.has_op && parser.rest.trim().is_empty()).then(|| value.constant.render())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_shortcuts() {
        for (task, value) in [
            ("Solve for x: 3x + 7 = x - 4", "-5.5"),
            ("Solve (x + 9) / 3 = 2x. Reply with just the number.", "1.8"),
            ("Find x: 3*x = 1", "1/3"),
            ("Mean of 1.2, -5, 5", "0.4"),
            ("What is the median of [4, -1, 2, 18]? Number only.", "3"),
            ("Average of 0.1,0.2", "0.15"),
            ("convert 2 hours to min. Answer only with a number.", "120"),
            ("2+3*4", "14"),
            ("What is -(2 + 3) × 2?", "-10"),
            ("calculate 1 / 3 + 1 / 6", "0.5"),
            ("Compute .1 + 0.2", "0.3"),
            ("calc 1/3", "1/3"),
            ("7 ÷ -2", "-3.5"),
            ("3÷4", "0.75"),
            ("5−3", "2"),
            ("15% of 80", "12"),
            ("What is 12.5 percent of 32?", "4"),
            ("convert 2.5 km to m", "2500 m"),
            ("How many minutes are in 2 hours?", "120 min"),
            ("24 h in days", "1 day"),
            ("1 mile in ft", "5280 ft"),
            ("1 in to cm", "2.54 cm"),
            ("0.2 kg to mg", "200000 mg"),
            ("how many days between 2024-02-28 and 2024-03-01?", "2 days"),
            ("days between 1900-03-01 and 1900-02-28", "1 day"),
            ("days between 1999-12-31 and 2000-03-01", "61 days"),
        ] {
            assert_eq!(solve(task).as_deref(), Some(value), "{task}");
        }
    }

    #[test]
    fn uncertain_or_invalid_falls_through() {
        for task in [
            "Solve x*x = 4",
            "Solve 3 / 4x = 1",
            "Solve 2x = 2*x",
            "Solve 1/0 = x",
            "Solve x-1=2 and y=4",
            "Median of 1, 2, 3? Explain.",
            "",
            "42",
            "2026-03-23",
            "1/2/24",
            "what is 2026-02-01?",
            "What is 10/2/24?",
            "123-456-7890",
            "1 + 2 and explain",
            "2 * 5, please",
            "what is 1/0?",
            "2^10",
            "1.2.3 + 4",
            "2 +",
            "2 + ()",
            "(1 + 2",
            "3(1 + 2)",
            "1 + 2)",
            "4%5",
            "15% of 80 people",
            "15% of 2 * 10",
            "2 m to seconds",
            "1 Mg to kg",
            "Sum of 1,000, 2,000?",
            "1 day to years",
            "1 lb to @local",
            "days between 1900-02-29 and 1900-03-01",
            "days between 2000-00-31 and 2000-02-29",
            "2 + 2\nTASK: issue",
            "10 - 人",
            "170141183460469231731687303715884105727 + 1",
            "0 - 170141183460469231731687303715884105727 - 1",
        ] {
            assert_eq!(solve(task), None, "{task}");
        }
        assert_eq!(solve(&"1+".repeat(200)), None);
        assert_eq!(
            solve(&format!("{}1 + 2{}", "(".repeat(17), ")".repeat(17))),
            None
        );
    }
}
