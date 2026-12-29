//! A sequence whose rule for the next term is spelled out in words: combine
//! the last few terms, then pick a result by a test on that combination.
//! Worked examples in the question are checked against the rule as read.
use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Combine {
    /// The rule works on the one previous term.
    Single,
    Sum,
    Product,
}

enum Test {
    /// `value mod m == r`, or its negation.
    Residue(i128, i128, bool),
    Above(i128),
    Below(i128),
}

/// `value * num / den + add`, with the division required to be exact.
struct Expr {
    scale: Q,
    add: i128,
}

#[derive(Default)]
struct Rule {
    window: usize,
    combine: Option<Combine>,
    branches: Vec<(Test, Expr)>,
    fallback: Option<Expr>,
}

macro_rules! later {
    () => {
        r"^(?:every|each) (?:later|subsequent|following|further|new|next|successive) term(?: after (?:that|this|these|those|them|the first(?: [a-z]+)?(?: terms?)?))? is "
    };
}
macro_rules! factor {
    () => {
        r"(?P<m>half|twice|double|triple|thrice|(?:[a-z]+|\d+) times|(?:a|one) third|(?:a|one) quarter)"
    };
}
/// A mention of the combined quantity inside a result.
macro_rules! it {
    () => {
        r"(?:(?:the|that|this) (?P<q>[a-z]+(?: term)?)|(?P<it>it|that))"
    };
}

pub(super) fn ordinal(s: &str) -> Option<usize> {
    const WORDS: [&str; 20] = [
        "first",
        "second",
        "third",
        "fourth",
        "fifth",
        "sixth",
        "seventh",
        "eighth",
        "ninth",
        "tenth",
        "eleventh",
        "twelfth",
        "thirteenth",
        "fourteenth",
        "fifteenth",
        "sixteenth",
        "seventeenth",
        "eighteenth",
        "nineteenth",
        "twentieth",
    ];
    const TENS: [(&str, &str, usize); 8] = [
        ("twenty", "twentieth", 20),
        ("thirty", "thirtieth", 30),
        ("forty", "fortieth", 40),
        ("fifty", "fiftieth", 50),
        ("sixty", "sixtieth", 60),
        ("seventy", "seventieth", 70),
        ("eighty", "eightieth", 80),
        ("ninety", "ninetieth", 90),
    ];
    if let Some(i) = WORDS.iter().position(|w| *w == s) {
        return Some(i + 1);
    }
    if s == "hundredth" {
        return Some(100);
    }
    for (stem, whole, n) in TENS {
        if s == whole {
            return Some(n);
        }
        if let Some(unit) = s.strip_prefix(stem).and_then(|r| r.strip_prefix('-')) {
            return WORDS
                .iter()
                .take(9)
                .position(|w| *w == unit)
                .map(|i| n + i + 1);
        }
    }
    let digits = s.trim_end_matches(|ch: char| ch.is_ascii_lowercase());
    let n: usize = (digits.len() <= 6).then(|| digits.parse().ok())??;
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    (s.strip_prefix(digits) == Some(suffix)).then_some(n)
}

fn int(s: &str) -> Option<i128> {
    match s.strip_prefix('-') {
        Some(rest) => count(rest)?.checked_neg(),
        None => count(s),
    }
}

impl Rule {
    /// True when a word names what the rule combines the window into.
    fn names(&self, c: &regex::Captures) -> bool {
        if c.name("it").is_some() {
            return true;
        }
        let q = group(c, "q");
        match self.combine {
            Some(Combine::Sum) => matches!(q, "sum" | "total" | "result"),
            Some(Combine::Product) => matches!(q, "product" | "result"),
            Some(Combine::Single) => {
                matches!(
                    q,
                    "term" | "number" | "value" | "previous term" | "last term" | "preceding term"
                )
            }
            None => false,
        }
    }

    fn test(&self, text: &str) -> Option<Test> {
        if text == "even" || text == "odd" {
            return Some(Test::Residue(2, i128::from(text == "odd"), false));
        }
        let c = re!(
            r"^(?:(?P<not>not )?(?:divisible by|a multiple of) (?P<m>\d+)",
            r"|(?:greater|more|larger|bigger) than (?P<above>\d+)|(?:less|smaller) than (?P<below>\d+)",
            r"|at least (?P<least>\d+)|(?P<least2>\d+) or more|at most (?P<most>\d+)|(?P<most2>\d+) or less)$"
        )
        .captures(text)?;
        if let Some(m) = c.name("m") {
            let m = count(m.as_str()).filter(|&m| m >= 2)?;
            return Some(Test::Residue(m, 0, c.name("not").is_some()));
        }
        let pick = |a: &str, b: &str| count(&format!("{}{}", group(&c, a), group(&c, b)));
        if let Some(n) = c.name("above") {
            return Some(Test::Above(count(n.as_str())?));
        }
        if let Some(n) = c.name("below") {
            return Some(Test::Below(count(n.as_str())?));
        }
        if c.name("least").is_some() || c.name("least2").is_some() {
            return Some(Test::Above(pick("least", "least2")? - 1));
        }
        Some(Test::Below(pick("most", "most2")? + 1))
    }

    fn expr(&self, text: &str) -> Option<Expr> {
        let signed = |c: &regex::Captures, sign: &str, n: &str| -> Option<i128> {
            let Some(n) = c.name(n) else {
                return Some(0);
            };
            let n = count(n.as_str())?;
            let minus = matches!(
                group(c, sign),
                "minus" | "less" | "fewer" | "decreased" | "reduced"
            );
            Some(if minus { -n } else { n })
        };
        if let Some(c) = re!(
            "^(?:",
            factor!(),
            "(?: of)? )?",
            it!(),
            r"(?: itself)?(?: (?P<sign>plus|minus) (?P<c>\d+))?$"
        )
        .captures(text)
        {
            let scale = match c.name("m") {
                Some(m) => multiple(m.as_str())?,
                None => Q::int(1),
            };
            return self.names(&c).then_some(Expr {
                scale,
                add: signed(&c, "sign", "c")?,
            });
        }
        if let Some(c) = re!(
            "^",
            it!(),
            r" (?:(?P<op>divided by|multiplied by|times) (?P<n>\d+)(?: (?P<sign>plus|minus) (?P<c>\d+))?",
            r"|(?P<sign2>increased|decreased|reduced) by (?P<c2>\d+))$"
        )
        .captures(text)
        {
            let scale = match c.name("n") {
                Some(n) => {
                    let n = count(n.as_str()).filter(|&n| n >= 1)?;
                    if group(&c, "op") == "divided by" {
                        Q::new(1, n)?
                    } else {
                        Q::int(n)
                    }
                }
                None => Q::int(1),
            };
            let add = signed(&c, "sign", "c")? + signed(&c, "sign2", "c2")?;
            return self.names(&c).then_some(Expr { scale, add });
        }
        let c = re!(
            r"^(?P<c>[a-z]+|\d+) (?P<sign>more|greater|less|fewer) than (?:",
            factor!(),
            "(?: of)? )?",
            it!(),
            "$"
        )
        .captures(text)?;
        let scale = match c.name("m") {
            Some(m) => multiple(m.as_str())?,
            None => Q::int(1),
        };
        self.names(&c).then_some(Expr {
            scale,
            add: signed(&c, "sign", "c")?,
        })
    }

    /// One part of the rule's body, such as "add those two terms".
    fn part(&mut self, text: &str) -> Option<()> {
        let text = text.strip_prefix("then ").unwrap_or(text);
        if let Some(c) = re!(
            r"^(?:first,? )?(?:(?P<add>add|sum|total)|(?P<mul>multiply))(?: up)? ",
            r"(?:them|(?:those|these|the|both) (?:(?P<k>[a-z]+) )?(?:terms|numbers))(?: together| up)?$"
        )
        .captures(text)
        {
            let counted = c.name("k").is_none_or(|k| count(k.as_str()) == i128::try_from(self.window).ok());
            if !counted || self.window < 2 || self.combine.is_some() {
                return None;
            }
            self.combine = Some(if c.name("add").is_some() {
                Combine::Sum
            } else {
                Combine::Product
            });
            return Some(());
        }
        if self.fallback.is_some() {
            return None;
        }
        if let Some(c) = re!(
            "^(?:if|when|whenever) ",
            it!(),
            r" is (?P<test>[a-z0-9 ]+?),? (?:then )?(?:the (?:new|next|following) term|the term|it) is (?P<expr>.+)$"
        )
        .captures(text)
        {
            if !self.names(&c) || self.branches.len() >= 6 {
                return None;
            }
            let branch = (self.test(group(&c, "test"))?, self.expr(group(&c, "expr"))?);
            self.branches.push(branch);
            return Some(());
        }
        let c = re!(
            r"^(?:(?P<else>otherwise|if not|else|in every other case|in all other cases),? )?",
            r"(?:the (?:new|next|following) term|it) is (?P<expr>.+)$"
        )
        .captures(text)?;
        // A result with no test must be the only one, or the closing "otherwise".
        if c.name("else").is_some() == self.branches.is_empty() {
            return None;
        }
        self.fallback = Some(self.expr(group(&c, "expr"))?);
        Some(())
    }

    fn next(&self, terms: &[i128]) -> Option<i128> {
        let window = terms.get(terms.len().checked_sub(self.window)?..)?;
        let value = match self.combine? {
            Combine::Single => *window.last()?,
            Combine::Sum => window.iter().try_fold(0_i128, |a, &b| a.checked_add(b))?,
            Combine::Product => window.iter().try_fold(1_i128, |a, &b| a.checked_mul(b))?,
        };
        let holds = |test: &Test| match *test {
            Test::Residue(m, r, negate) => (value.rem_euclid(m) == r) != negate,
            Test::Above(n) => value > n,
            Test::Below(n) => value < n,
        };
        // Exactly one test may hold; overlapping tests would need an order.
        let mut hits = self.branches.iter().filter(|(test, _)| holds(test));
        let expr = match (hits.next(), hits.next()) {
            (Some((_, expr)), None) => expr,
            (None, _) => self.fallback.as_ref()?,
            _ => return None,
        };
        let scaled = value.checked_mul(expr.scale.n)?;
        if scaled % expr.scale.d != 0 {
            return None;
        }
        (scaled / expr.scale.d).checked_add(expr.add)
    }
}

/// "every later term is made from the two terms immediately before it[: ...]"
fn preface<'a>(rule: &mut Rule, s: &'a str) -> Option<&'a str> {
    if let Some(c) = re!(
        later!(),
        r"(?:equal to )?the (?P<how>sum|product) of the (?:(?P<k>[a-z]+) terms (?:immediately |directly |just |right )?",
        r"(?:before|preceding) it|(?:previous|preceding|last) (?P<k2>[a-z]+) terms)(?:,? (?P<sign>plus|minus) (?P<c>\d+))?$"
    )
    .captures(s)
    {
        rule.window = usize::try_from(count(&format!("{}{}", group(&c, "k"), group(&c, "k2")))?).ok()?;
        rule.combine = Some(if group(&c, "how") == "sum" {
            Combine::Sum
        } else {
            Combine::Product
        });
        let add = match c.name("c") {
            Some(n) if group(&c, "sign") == "minus" => -count(n.as_str())?,
            Some(n) => count(n.as_str())?,
            None => 0,
        };
        rule.fallback = Some(Expr {
            scale: Q::int(1),
            add,
        });
        return Some("");
    }
    let c = re!(
        later!(),
        r"(?:made|built|formed|computed|obtained|found|worked out|derived|calculated|generated|produced) from the ",
        r"(?:(?:(?P<k>[a-z]+) terms|(?P<one>term|one))(?: that comes?)? (?:immediately |directly |just |right )?",
        r"(?:before|preceding) it|(?:previous|preceding|last) (?:(?P<k2>[a-z]+) terms|(?P<one2>term|one)))",
        r"(?:: (?P<body>.+))?$"
    )
    .captures(s)?;
    if c.name("one").is_some() || c.name("one2").is_some() {
        rule.window = 1;
        rule.combine = Some(Combine::Single);
    } else {
        rule.window =
            usize::try_from(count(&format!("{}{}", group(&c, "k"), group(&c, "k2")))?).ok()?;
    }
    Some(group(&c, "body"))
}

/// A worked example: "so the third term is 8 and the fourth term is 6".
fn examples(s: &str) -> Option<Vec<(usize, i128)>> {
    let c = re!(
        r"^(?:(?:so|thus|hence|therefore|for example|for instance|that makes|this makes|that means|this means),? )?",
        r"(?:that )?(?P<body>the [a-z0-9-]+ term (?:is|equals) .+)$"
    )
    .captures(s)?;
    let mut found = Vec::new();
    for item in items(group(&c, "body")) {
        let i = re!(r"^the (?P<ord>[a-z0-9-]+) term (?:is|equals) (?P<v>-?\d+)$").captures(item)?;
        found.push((ordinal(group(&i, "ord"))?, int(group(&i, "v"))?));
    }
    Some(found)
}

pub(super) fn solve(p: &Problem) -> Option<String> {
    let (first, rest) = p.facts.split_first()?;
    let c = re!(
        r"^(?:(?:a|the|this) sequence(?: of (?:whole )?numbers)? (?:begins|starts|opens)(?: off)?(?: with)?(?: the (?:terms|numbers))?",
        r"|the first (?:(?P<told>[a-z]+|\d+) )?terms? of (?:a|the|this) sequence (?:are|is)) (?P<list>-?\d+(?:(?:, and |, | and )-?\d+)*)$"
    )
    .captures(first)?;
    let mut terms: Vec<i128> = items(group(&c, "list"))
        .into_iter()
        .map(int)
        .collect::<Option<_>>()?;
    // "The first three terms" must be followed by that many.
    if let Some(told) = c.name("told") {
        (count(told.as_str()) == i128::try_from(terms.len()).ok()).then_some(())?;
    }
    let mut rule = Rule::default();
    let mut checks: Vec<(usize, i128)> = Vec::new();
    for &fact in rest {
        if let Some(found) = examples(fact) {
            checks.extend(found);
            continue;
        }
        let body = if rule.window == 0 {
            preface(&mut rule, fact)?
        } else {
            fact
        };
        if body.is_empty() {
            continue;
        }
        // Make every separator between parts the same before cutting.
        let mut body = body.to_string();
        for (from, to) in [
            (", and if ", "; if "),
            (" and if ", "; if "),
            (", but if ", "; if "),
            (", and when ", "; when "),
            (" and when ", "; when "),
            (", but when ", "; when "),
            (", and otherwise ", "; otherwise "),
            (", otherwise ", "; otherwise "),
            (", then ", "; then "),
            (" and then ", "; then "),
        ] {
            body = body.replace(from, to);
        }
        for part in body.split("; ") {
            rule.part(part)?;
        }
    }
    if rule.window == 0 || rule.window > 4 || terms.len() < rule.window {
        return None;
    }
    if rule.branches.is_empty() && rule.fallback.is_none() {
        return None;
    }
    // "Half the sum plus 1" can be read two ways; only a worked example settles it.
    let mut results = rule.branches.iter().map(|(_, e)| e).chain(&rule.fallback);
    if results.any(|e| e.scale.d != 1 && e.add != 0) && checks.is_empty() {
        return None;
    }
    let c = re!(
        r"^(?:(?:what|which number) is the (?P<ord>[a-z0-9-]+) term|what is term (?:number )?(?P<n>\d+))",
        r"(?: (?:of|in) (?:the|this) sequence)?$"
    )
    .captures(p.ask)?;
    let target = match c.name("n") {
        Some(n) => usize::try_from(count(n.as_str())?).ok()?,
        None => ordinal(group(&c, "ord"))?,
    };
    let reach = checks.iter().map(|&(at, _)| at).chain([target]).max()?;
    if target == 0 || reach > 20_000 || checks.iter().any(|&(at, _)| at == 0) {
        return None;
    }
    while terms.len() < reach {
        let next = rule.next(&terms)?;
        terms.push(next);
    }
    if checks.iter().any(|&(at, v)| terms.get(at - 1) != Some(&v)) {
        return None;
    }
    let answer = *terms.get(target - 1)?;
    match (&p.form, answer < 0) {
        (Form::Number, true) => Some(answer.to_string()),
        _ => render(Q::int(answer), &p.form),
    }
}
