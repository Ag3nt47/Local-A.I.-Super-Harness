//! How many things of each kind, when the kinds differ in a value (a price,
//! a weight), and the number of things and the sum of their values are
//! known. The kinds are found by their data: the names asked for in the
//! reply with a price beside each, or the list of weights. Statements that
//! compare two kinds are reduced to their bones (the two kinds, the numbers
//! and the words of comparison) and must then fit a known shape exactly.
use super::page::{self, clean, numbers, strike, Number, Page};
use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Equal,
    Above,
    Below,
}

/// `sum of coef * count  op  rhs`.
struct Rule {
    coef: Vec<i128>,
    rhs: i128,
    op: Op,
}

struct Model {
    values: Vec<Q>,
    count: i128,
    total: Q,
    rules: Vec<Rule>,
    least: i128,
}

impl Model {
    fn holds(&self, x: &[i128]) -> bool {
        self.rules.iter().all(|rule| {
            let sum = rule
                .coef
                .iter()
                .zip(x)
                .try_fold(0_i128, |acc, (c, x)| acc.checked_add(c.checked_mul(*x)?));
            match (sum, rule.op) {
                (Some(sum), Op::Equal) => sum == rule.rhs,
                (Some(sum), Op::Above) => sum > rule.rhs,
                (Some(sum), Op::Below) => sum < rule.rhs,
                (None, _) => false,
            }
        })
    }

    /// The one way to share the count among the kinds, if there is one.
    fn counts(&self) -> Option<Vec<i128>> {
        let k = self.values.len();
        let cap = match k {
            2 | 3 => 20_000,
            4 => 600,
            5 => 100,
            _ => return None,
        };
        if self.count < 1 || self.count > cap || self.least < 0 {
            return None;
        }
        // Whole numbers throughout: scale the values by their common denominator.
        let mut scale = 1_i128;
        for q in self.values.iter().chain([&self.total]) {
            scale = scale.checked_mul(q.d / gcd(scale, q.d))?;
        }
        let whole = |q: &Q| q.n.checked_mul(scale / q.d);
        let values: Vec<i128> = self.values.iter().map(whole).collect::<Option<_>>()?;
        let total = whole(&self.total)?;
        for (i, v) in values.iter().enumerate() {
            if *v <= 0 || values.iter().skip(i + 1).any(|o| o == v) {
                return None;
            }
        }
        let (a, b) = (*values.get(k - 2)?, *values.get(k - 1)?);
        let mut found: Option<Vec<i128>> = None;
        let mut x = vec![self.least; k];
        // Walk the first kinds; the last two follow from the two sums.
        loop {
            let used: i128 = x.iter().take(k - 2).sum();
            let spent = x
                .iter()
                .zip(&values)
                .take(k - 2)
                .try_fold(0_i128, |acc, (x, v)| acc.checked_add(x.checked_mul(*v)?))?;
            let (n, t) = (self.count - used, total.checked_sub(spent)?);
            // p + q = n and a p + b q = t.
            let top = t.checked_sub(b.checked_mul(n)?)?;
            if n >= 0 && top % (a - b) == 0 {
                let p = top / (a - b);
                let q = n - p;
                if p >= self.least && q >= self.least {
                    let mut full: Vec<i128> = x.iter().take(k - 2).copied().collect();
                    full.extend([p, q]);
                    if self.holds(&full) {
                        if found.is_some() {
                            return None;
                        }
                        found = Some(full);
                    }
                }
            }
            // Next setting of the walked kinds.
            let mut i = 0;
            loop {
                if i + 2 >= k {
                    return found;
                }
                let slot = x.get_mut(i)?;
                *slot += 1;
                let used: i128 = x.iter().take(k - 2).sum();
                if used <= self.count {
                    break;
                }
                *x.get_mut(i)? = self.least;
                i += 1;
            }
        }
    }
}

/// The bones of a statement: kinds as `k0`, numbers as `#5`, multiples as
/// `*2`, and the words of comparison. A risky word that is none of these
/// becomes `?`, which no shape accepts.
fn bones(marked: &str) -> String {
    let text = marked
        .replace("how many", " ")
        .replace("how much", " ")
        .replace("the same as", " ")
        .replace("equal to", " ")
        .replace("as many", "asmany")
        .replace("as much", "asmany")
        .replace("at least", "?")
        .replace("at most", "?");
    // "6 above", "6 up on" and "6 short of" compare as "6 more than" does.
    let text = re!(
        r"\b(\d+) (?:above|over|up on|ahead of|beyond|(?:greater|higher|larger|bigger) than)\b"
    )
    .replace_all(&text, "$1 more than");
    let text = re!(r"\b(?:(?:falls?|fell|comes?|came|is|was|were|are) )?(\d+) (?:below|under|down on|behind|short of|(?:smaller|lower) than)\b")
        .replace_all(&text, "$1 fewer than");
    let text = re!(r"\b(\d+) times\b").replace_all(&text, "*$1");
    // "As often as", "as numerous as"; "not as numerous as" is fewer.
    let alike = re!(
        r"\b(not )?(?:as|so) (?:often|frequently|numerous|plentiful|common|popular|asmany) as\b"
    );
    let text = alike.replace_all(&text, |c: &regex::Captures| {
        if c.get(1).is_some() { "fewer than" } else { "" }.to_string()
    });
    let text = re!(r"(\btwice|\bhalf|\bthrice|\*\d+) asmany as\b").replace_all(&text, "$1");
    let text = re!(r"\b(?:is|are|was|were) (?:outnumbered|exceeded|outsold) by\b")
        .replace_all(&text, "fewer than");
    let text = re!(r"\bnot asmany (K\d) as\b").replace_all(&text, "fewer $1 than");
    let text = re!(r"\bfor (?:every|each)(?: one| single)?\b").replace_all(&text, "foreach");
    // "Add 6 to twice the k1 and you have the k0."
    let text = re!(r"\badd(?:ing)? (\d+) (?:more )?to\b").replace_all(&text, "add $1");
    let text = re!(r"\b(?:subtract(?:ing)?|tak(?:e|ing)|deduct(?:ing)?) (\d+) (?:away )?from\b")
        .replace_all(&text, "take $1");
    let text = re!(r"\b(?:surpass|beat)(?:es|ed|s)?\b").replace_all(&text, "exceed");
    let text =
        re!(r"\b(?:trail(?:s|ed)?|lag(?:s|ged)?)(?: behind)?\b").replace_all(&text, "fewer than");
    let text = re!(r"\bin excess of\b").replace_all(&text, "more than");
    let summing = re!(r"\b(?:add|take) \d").is_match(&text);
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|ch: char| {
        !(ch.is_ascii_alphanumeric() || matches!(ch, '*' | '?' | '\'' | '.' | '$' | '%'))
    }) {
        let word = word.trim_matches(['\'', '.']);
        let token = match word {
            "" => continue,
            "?" => "?".to_string(),
            w if w.starts_with('K') && w.len() == 2 => w.to_ascii_lowercase(),
            w if w.starts_with('*') => w.to_string(),
            w if w.bytes().all(|b| b.is_ascii_digit()) => format!("#{w}"),
            "twice" | "double" => "*2".to_string(),
            "half" => "*1/2".to_string(),
            "thrice" | "triple" => "*3".to_string(),
            "more" | "greater" | "bigger" | "larger" | "higher" => "more".to_string(),
            "fewer" | "smaller" | "lower" => "fewer".to_string(),
            "less" | "than" | "foreach" | "asmany" | "as" | "by" | "plus" | "minus" | "and" => {
                word.to_string()
            }
            "add" | "take" if summing => word.to_string(),
            "exceed" | "exceeds" | "exceeded" | "exceeding" => "exceed".to_string(),
            "outnumber" | "outnumbers" | "outnumbered" => "outnumber".to_string(),
            "sum" | "total" | "together" | "combined" | "altogether" => "sum".to_string(),
            "is" | "was" | "were" | "are" | "be" | "equal" | "equals" | "equalled" | "one"
            | "ones" | "also" | "exactly" | "precisely" => continue,
            w if !clean(w, &[]) => "?".to_string(),
            _ => continue,
        };
        out.push(token);
    }
    out.join(" ")
}

/// The rule a statement's bones state, for `k` kinds.
fn rule(bones: &str, k: usize) -> Option<Rule> {
    let int = |s: &str| s.parse::<i128>().ok().filter(|n| *n < 1_000_000);
    let kind = |s: &str| s.parse::<usize>().ok().filter(|i| *i < k);
    // A multiple `p/q` or `p`.
    let factor = |s: Option<regex::Match>| -> Option<(i128, i128)> {
        match s {
            None => Some((1, 1)),
            Some(m) => match m.as_str().split_once('/') {
                Some((p, q)) => Some((int(p)?, int(q)?)),
                None => Some((int(m.as_str())?, 1)),
            },
        }
        .filter(|(p, q)| *p > 0 && *q > 0)
    };
    // `fa * A = fb * B + add`, as whole coefficients.
    let linear = |a: usize, fa: (i128, i128), b: usize, fb: (i128, i128), add: i128, op: Op| {
        if a == b {
            return None;
        }
        let mut coef = vec![0_i128; k];
        // fa.0/fa.1 A - fb.0/fb.1 B = add; multiply through by fa.1 * fb.1.
        *coef.get_mut(a)? = fa.0.checked_mul(fb.1)?;
        *coef.get_mut(b)? = -(fb.0.checked_mul(fa.1)?);
        Some(Rule {
            coef,
            rhs: add.checked_mul(fa.1)?.checked_mul(fb.1)?,
            op,
        })
    };
    let signed = |word: &str, n: i128| if word == "more" { n } else { -n };
    macro_rules! k {
        () => {
            r"k(\d)"
        };
    }
    macro_rules! m {
        () => {
            r"\*(\d+(?:/\d+)?)"
        };
    }
    if let Some(c) = re!(
        "^",
        k!(),
        r" #(\d+) (more|fewer|less) than(?: ",
        m!(),
        ")? ",
        k!(),
        "$"
    )
    .captures(bones)
    {
        let add = signed(c.get(3)?.as_str(), int(c.get(2)?.as_str())?);
        return linear(
            kind(c.get(1)?.as_str())?,
            (1, 1),
            kind(c.get(5)?.as_str())?,
            factor(c.get(4))?,
            add,
            Op::Equal,
        );
    }
    if let Some(c) = re!(
        r"^#(\d+) (more|fewer|less) ",
        k!(),
        " than(?: ",
        m!(),
        ")? ",
        k!(),
        "$"
    )
    .captures(bones)
    {
        let add = signed(c.get(2)?.as_str(), int(c.get(1)?.as_str())?);
        return linear(
            kind(c.get(3)?.as_str())?,
            (1, 1),
            kind(c.get(5)?.as_str())?,
            factor(c.get(4))?,
            add,
            Op::Equal,
        );
    }
    if let Some(c) = re!(
        "^",
        m!(),
        " ",
        k!(),
        r" #(\d+) (more|fewer|less) than ",
        k!(),
        "$"
    )
    .captures(bones)
    {
        let add = signed(c.get(4)?.as_str(), int(c.get(3)?.as_str())?);
        return linear(
            kind(c.get(2)?.as_str())?,
            factor(c.get(1))?,
            kind(c.get(5)?.as_str())?,
            (1, 1),
            add,
            Op::Equal,
        );
    }
    if let Some(c) = re!(
        "^",
        k!(),
        " ",
        m!(),
        " ",
        k!(),
        r"(?: (plus|and|minus|less) #(\d+)( more)?)?$"
    )
    .captures(bones)
    {
        let add = match (c.get(4).map(|m| m.as_str()), c.get(5), c.get(6)) {
            (None, _, _) => 0,
            (Some("plus"), Some(n), None) | (Some("and"), Some(n), Some(_)) => int(n.as_str())?,
            (Some("minus" | "less"), Some(n), None) => -int(n.as_str())?,
            _ => return None,
        };
        return linear(
            kind(c.get(1)?.as_str())?,
            (1, 1),
            kind(c.get(3)?.as_str())?,
            factor(c.get(2))?,
            add,
            Op::Equal,
        );
    }
    if let Some(c) = re!("^(?:", m!(), " )?asmany ", k!(), " as ", k!(), "$").captures(bones) {
        return linear(
            kind(c.get(2)?.as_str())?,
            (1, 1),
            kind(c.get(3)?.as_str())?,
            factor(c.get(1))?,
            0,
            Op::Equal,
        );
    }
    // "For every k1 there were 4 k2", either way round.
    if let Some(c) = re!(
        "^(?:foreach ",
        k!(),
        r" #(\d+) ",
        k!(),
        r"|#(\d+) ",
        k!(),
        " foreach ",
        k!(),
        ")$"
    )
    .captures(bones)
    {
        let one = c.get(1).or(c.get(6))?.as_str();
        let many = c.get(3).or(c.get(5))?.as_str();
        let by = int(c.get(2).or(c.get(4))?.as_str()).filter(|n| *n > 0)?;
        return linear(kind(many)?, (1, 1), kind(one)?, (by, 1), 0, Op::Equal);
    }
    if let Some(c) = re!(
        "^",
        k!(),
        " (?:exceed|outnumber|more than|(fewer than)) (?:",
        m!(),
        " )?",
        k!(),
        r" by #(\d+)$"
    )
    .captures(bones)
    {
        let add = int(c.get(5)?.as_str())?;
        let add = if c.get(2).is_some() { -add } else { add };
        return linear(
            kind(c.get(1)?.as_str())?,
            (1, 1),
            kind(c.get(4)?.as_str())?,
            factor(c.get(3))?,
            add,
            Op::Equal,
        );
    }
    // Sums told as steps: "twice the k1 plus 6 gives the k0".
    if let Some(c) = re!(
        r"^(add|take) #(\d+) (?:",
        m!(),
        " )?",
        k!(),
        " (?:and )?",
        k!(),
        "$"
    )
    .captures(bones)
    {
        let add = int(c.get(2)?.as_str())?;
        let add = if c.get(1)?.as_str() == "take" {
            -add
        } else {
            add
        };
        return linear(
            kind(c.get(5)?.as_str())?,
            (1, 1),
            kind(c.get(4)?.as_str())?,
            factor(c.get(3))?,
            add,
            Op::Equal,
        );
    }
    if let Some(c) = re!(
        "^",
        m!(),
        " ",
        k!(),
        r" (plus|minus|less) #(\d+) ",
        k!(),
        "$"
    )
    .captures(bones)
    {
        let add = int(c.get(4)?.as_str())?;
        let add = if c.get(3)?.as_str() == "plus" {
            add
        } else {
            -add
        };
        return linear(
            kind(c.get(5)?.as_str())?,
            (1, 1),
            kind(c.get(2)?.as_str())?,
            factor(c.get(1))?,
            add,
            Op::Equal,
        );
    }
    if let Some(c) = re!(
        "^(?:sum )?",
        k!(),
        " (?:plus|and) ",
        k!(),
        r"(?: sum)? #(\d+)$"
    )
    .captures(bones)
    {
        let (a, b) = (kind(c.get(1)?.as_str())?, kind(c.get(2)?.as_str())?);
        if a == b {
            return None;
        }
        let mut coef = vec![0_i128; k];
        *coef.get_mut(a)? = 1;
        *coef.get_mut(b)? = 1;
        return Some(Rule {
            coef,
            rhs: int(c.get(3)?.as_str())?,
            op: Op::Equal,
        });
    }
    if let Some(c) = re!(
        "^(?:more ",
        k!(),
        " than ",
        k!(),
        "|",
        k!(),
        " more than ",
        k!(),
        "|",
        k!(),
        " (?:outnumber|exceed) ",
        k!(),
        ")$"
    )
    .captures(bones)
    {
        let a = c.get(1).or(c.get(3)).or(c.get(5))?;
        let b = c.get(2).or(c.get(4)).or(c.get(6))?;
        return linear(
            kind(a.as_str())?,
            (1, 1),
            kind(b.as_str())?,
            (1, 1),
            0,
            Op::Above,
        );
    }
    if let Some(c) = re!(
        "^(?:(?:fewer|less) ",
        k!(),
        " than ",
        k!(),
        "|",
        k!(),
        " (?:fewer|less) than ",
        k!(),
        ")$"
    )
    .captures(bones)
    {
        let a = c.get(1).or(c.get(3))?;
        let b = c.get(2).or(c.get(4))?;
        return linear(
            kind(a.as_str())?,
            (1, 1),
            kind(b.as_str())?,
            (1, 1),
            0,
            Op::Below,
        );
    }
    None
}

/// Parts of a sentence that each make one statement, with their offsets.
fn parts(sentence: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    for m in re!(
        r"; and |; |, and |, but |: |, (?:find|calculate|determine|work out|compute|state|how many|what|which)\b"
    )
    .find_iter(sentence)
    {
        if let Some(part) = sentence.get(start..m.start()) {
            out.push((start, part));
        }
        // A cut before a task word keeps the word.
        let tasked = m.as_str().starts_with(", ") && !matches!(m.as_str(), ", and " | ", but ");
        start = if tasked { m.start() + 2 } else { m.end() };
    }
    if let Some(part) = sentence.get(start..) {
        out.push((start, part));
    }
    out
}

/// Scene-setting words that say nothing about the numbers: times, and the
/// toll of a toll bridge.
fn strike_times(slates: &mut [String]) {
    for slate in slates {
        page::strike_all(
            slate,
            re!(r"\btoll (?:keeper|bridge|road|gate|booth|collector|house)s?\b"),
        );
        page::strike_all(
            slate,
            re!(
                r"\b(?:last|this|that|one|the other) (?:night|evening|morning|afternoon|day|week|weekend|month|year|season|monday|tuesday|wednesday|thursday|friday|saturday|sunday)\b|\bat the end\b|\bby the end\b|\bin the end\b"
            ),
        );
    }
}

const FILLER: &[&str] = &[
    "each",
    "every",
    "exactly",
    "total",
    "altogether",
    "together",
    "only",
    "all",
    "combined",
    "sum",
    "overall",
    "either",
    "single",
    "gross",
];

/// True when the question sentences ask for counts and for nothing else.
fn asks_counts(page: &Page, slates: &[String]) -> bool {
    let mut asked = false;
    for (sentence, slate) in page.sentences.iter().zip(slates) {
        if !sentence.asks {
            continue;
        }
        asked |= re!(r"\bhow many\b|\bnumbers?\b|\bcounts?\b|\bquantity\b|\bquantities\b|\btally\b|\btallies\b|\bsplit\b|\bbreakdown\b")
            .is_match(slate);
        let other = re!(
            r"\b(?:revenue|money|dollars?|income|takings|sales|receipts|billings|turnover|earn(?:ed|s)?|percent(?:age)?|share|fraction|cost|costs|price|prices|profit|worth|value|paid|how much)\b"
        );
        if other.is_match(slate) || !clean(slate, &["exactly", "each", "every", "all"]) {
            return false;
        }
    }
    asked
}

fn render_counts(keys: &[String], x: &[i128]) -> Option<String> {
    let mut out = String::from("{");
    for (i, (key, n)) in keys.iter().zip(x).enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&serde_json::to_string(key).ok()?);
        out.push(':');
        out.push_str(&n.to_string());
    }
    out.push('}');
    Some(out)
}

/// Where each kind is named: sentence, start, end, kind.
type Mention = (usize, usize, usize, usize);

fn mentions(slates: &[String], keys: &[String]) -> Option<Vec<Mention>> {
    let mut out = Vec::new();
    for (kind, key) in keys.iter().enumerate() {
        let key = key.to_ascii_lowercase();
        if key.is_empty()
            || key.len() > 30
            || !key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || matches!(b, b' ' | b'-'))
        {
            return None;
        }
        let spaced = regex::escape(&key)
            .replace(['-', ' '], "[- ]")
            .replace("\\[- ]", "[- ]");
        let stem = regex::escape(&singular(&key))
            .replace(['-', ' '], "[- ]")
            .replace("\\[- ]", "[- ]");
        // Plurals that do more than add an "s".
        let bent = match (
            key.as_str(),
            key.strip_suffix('y'),
            key.strip_suffix("fe").or(key.strip_suffix('f')),
        ) {
            ("child" | "children", _, _) => "child(?:ren)?".to_string(),
            ("man" | "men", _, _) => "m[ae]n".to_string(),
            ("woman" | "women", _, _) => "wom[ae]n".to_string(),
            ("person" | "people", _, _) => "person|people".to_string(),
            (_, Some(root), _) => format!("{}ies", regex::escape(root)),
            (_, _, Some(root)) => format!("{}ves", regex::escape(root)),
            _ => spaced.clone(),
        };
        let pattern = crate::harness::pattern::Regex::new(&format!(
            r"\b(?:{spaced}|{stem}(?:s|es)?|{bent})\b"
        ))
        .ok()?;
        for (s, slate) in slates.iter().enumerate() {
            out.extend(
                pattern
                    .find_iter(slate)
                    .map(|m| (s, m.start(), m.end(), kind)),
            );
        }
    }
    // A name inside another ("adult" in "young adult") would be read twice.
    let clash = out.iter().any(|a| {
        out.iter()
            .any(|b| a.3 != b.3 && a.0 == b.0 && a.1 < b.2 && b.1 < a.2)
    });
    (!clash).then_some(out)
}

/// Kinds named by the keys of the reply, each with a price.
fn named(page: &Page, keys: &[String]) -> Option<String> {
    let k = keys.len();
    if !(2..=5).contains(&k) {
        return None;
    }
    let mut slates = page.slates();
    let found = mentions(&slates, keys)?;
    // Sums of money: marked with `$`, or else the one unit met once per kind and once more.
    let all: Vec<(usize, Number)> = slates
        .iter()
        .enumerate()
        .flat_map(|(s, slate)| numbers(slate).into_iter().map(move |n| (s, n)))
        .collect();
    let mut money: Vec<&(usize, Number)> = all.iter().filter(|(_, n)| n.money).collect();
    if money.is_empty() {
        let mut units: Vec<&str> = all.iter().map(|(_, n)| n.unit.as_str()).collect();
        units.sort_unstable();
        units.dedup();
        let fits: Vec<&str> = units
            .into_iter()
            .filter(|u| !u.is_empty() && all.iter().filter(|(_, n)| n.unit == *u).count() == k + 1)
            .collect();
        let [one] = fits.as_slice() else {
            return None;
        };
        money = all.iter().filter(|(_, n)| n.unit == *one).collect();
    }
    if money.len() != k + 1 {
        return None;
    }
    // One sum is the total; each other stands beside the name of its kind,
    // all before their names or all after, with no comma between the two.
    let mut readings: Vec<(usize, Vec<(usize, usize)>)> = Vec::new();
    for total in 0..money.len() {
        for before in [true, false] {
            let mut pairs = Vec::new();
            for (i, (s, n)) in money.iter().enumerate().map(|(i, m)| (i, (m.0, &m.1))) {
                if i == total {
                    continue;
                }
                let floor = money
                    .iter()
                    .filter(|(o, m)| *o == s && m.at < n.at)
                    .map(|(_, m)| m.end)
                    .max()
                    .unwrap_or(0);
                let roof = money
                    .iter()
                    .filter(|(o, m)| *o == s && m.at > n.at)
                    .map(|(_, m)| m.at)
                    .min()
                    .unwrap_or(usize::MAX);
                let near = if before {
                    found
                        .iter()
                        .filter(|m| m.0 == s && m.2 <= n.at && m.1 >= floor)
                        .max_by_key(|m| m.1)
                } else {
                    found
                        .iter()
                        .filter(|m| m.0 == s && m.1 >= n.end && m.2 <= roof)
                        .min_by_key(|m| m.1)
                };
                let Some(m) = near else { break };
                let gap = if before { m.2..n.at } else { n.end..m.1 };
                let joined = slates.get(s).and_then(|t| t.get(gap)).is_some_and(|gap| {
                    !gap.contains([',', ';'])
                        && gap.len() < 40
                        && clean(gap, &["each", "every", "per", "single"])
                });
                if !joined || pairs.iter().any(|(_, kind)| *kind == m.3) {
                    break;
                }
                pairs.push((i, m.3));
            }
            let top = money.get(total).map(|(_, n)| n.value)?;
            let below = money
                .iter()
                .all(|(_, n)| top.sub(n.value).is_some_and(|d| d.n >= 0));
            if pairs.len() == k
                && below
                && !readings.iter().any(|(t, p)| *t == total && *p == pairs)
            {
                readings.push((total, pairs));
            }
        }
    }
    let [(total, pairs)] = readings.as_slice() else {
        return None;
    };
    let mut values = vec![Q::ZERO; k];
    for (i, kind) in pairs {
        let (s, n) = money.get(*i).map(|(s, n)| (*s, n))?;
        *values.get_mut(*kind)? = n.value;
        // Strike the price with the name beside it and the words between.
        let name = found
            .iter()
            .filter(|m| m.0 == s && m.3 == *kind)
            .min_by_key(|m| m.1.abs_diff(n.at))?;
        let range = name.1.min(n.at)..name.2.max(n.end);
        strike(slates.get_mut(s)?, range);
    }
    let (s, n) = money.get(*total).map(|(s, n)| (*s, n))?;
    let sum = n.value;
    strike(slates.get_mut(s)?, n.at..n.end);
    // Statements that compare kinds.
    let mut rules = Vec::new();
    for (s, sentence) in page.sentences.iter().enumerate() {
        let slate = slates.get(s)?.clone();
        for (at, part) in parts(&slate) {
            let mut here: Vec<&Mention> = found
                .iter()
                .filter(|m| m.0 == s && m.1 >= at && m.2 <= at + part.len())
                .filter(|m| !slate.get(m.1..m.2).is_some_and(|t| t.contains('#')))
                .collect();
            here.sort_by_key(|m| m.1);
            let mut kinds: Vec<usize> = here.iter().map(|m| m.3).collect();
            kinds.dedup();
            if kinds.len() < 2 {
                continue;
            }
            let mut marked = part.to_string();
            for m in here.iter().rev() {
                marked.replace_range(m.1 - at..m.2 - at, &format!(" K{} ", m.3));
            }
            let bones = bones(&marked);
            // A bare list of the kinds states nothing.
            if re!(r"^(?:k\d|and| )+$").is_match(&bones) {
                continue;
            }
            // In the question sentence the kinds may simply be listed again.
            if sentence.asks
                && !bones.contains(['#', '*'])
                && !re!(r"\b(?:more|fewer|less|than|asmany|exceed|outnumber|plus|minus|sum)\b")
                    .is_match(&bones)
                && !bones.contains('?')
            {
                continue;
            }
            let read = rule(&bones, k)?;
            rules.push(read);
            strike(slates.get_mut(s)?, at..at + part.len());
        }
    }
    strike_times(&mut slates);
    // What is left with a number is the count of all things (and perhaps
    // the count of kinds).
    let mut count = None;
    let mut kinds_told = 0;
    let mut things: Vec<String> = keys.to_vec();
    for slate in &mut slates {
        for n in numbers(&slate.clone()) {
            let whole = n
                .value
                .whole()
                .filter(|_| !(n.money || n.percent || n.ordinal || n.glued))?;
            if usize::try_from(whole).ok() == Some(k) && kinds_told == 0 {
                kinds_told += 1;
            } else if count.replace(whole).is_some() {
                return None;
            }
            things.push(n.unit.clone());
            strike(slate, n.at..n.end);
        }
    }
    // A lone number equal to the number of kinds is the count after all.
    let count = match (count, kinds_told) {
        (Some(n), _) => n,
        (None, 1) => i128::try_from(k).ok()?,
        _ => return None,
    };
    // "Some were adult tickets" counts a kind already counted in full,
    // and money "was raised" as it was taken.
    for slate in &mut slates {
        let raised: Vec<_> = re!(
            r"# (?:was|were|is|are) (raised)(?:$|[.,;]| (?:in|at|on|from|altogether|overall)\b)"
        )
        .captures_iter(slate)
        .filter_map(|c| c.get(1).map(|m| m.range()))
        .collect();
        for range in raised {
            strike(slate, range);
        }
        let some: Vec<_> = re!(r"\b(some) (?:were |are |being |of them (?:were |are )?)?#")
            .captures_iter(slate)
            .filter_map(|c| c.get(1).map(|m| m.range()))
            .collect();
        for range in some {
            strike(slate, range);
        }
    }
    if !asks_counts(page, &slates)
        || told_more(page, &slates, &things)
        || !slates.iter().all(|s| clean(s, FILLER))
    {
        return None;
    }
    let model = Model {
        values,
        count,
        total: sum,
        rules,
        least: 0,
    };
    let x = model.counts()?;
    render_counts(keys, &x)
}

/// Kinds told apart by a weight (or another measure), one of them asked for.
fn weighed(page: &Page) -> Option<String> {
    let mut slates = page.slates();
    // The list of weights: numbers in a row, joined as a list, the unit
    // after each or after the last.
    let mut list: Option<(usize, Vec<Number>)> = None;
    for (s, slate) in slates.iter().enumerate() {
        let all = numbers(slate);
        let mut i = 0;
        while i < all.len() {
            let mut j = i;
            while let (Some(a), Some(b)) = (all.get(j), all.get(j + 1)) {
                let gap = slate.get(a.end..b.at).unwrap_or("");
                if !re!(r"^(?:[ -]?[a-z]+){0,2}?(?:, ?| / |,? (?:or|and) )(?:some (?:of )?|others? |either |an? )?$").is_match(gap) {
                    break;
                }
                j += 1;
            }
            let mut run: Vec<Number> = all.get(i..=j)?.to_vec();
            // "Three weights, 11 kg, 16 kg and 19 kg": the list starts
            // where its measure starts.
            let measure = run.last().map_or(String::new(), |n| n.unit.clone());
            while run
                .first()
                .is_some_and(|n| !matches!(n.unit.as_str(), "" | "or" | "and") && n.unit != measure)
            {
                run.remove(0);
            }
            let plain = run
                .iter()
                .all(|n| !(n.money || n.percent || n.ordinal || n.glued));
            if run.len() >= 2
                && plain
                && list.as_ref().is_none_or(|(_, best)| run.len() > best.len())
            {
                list = Some((s, run));
            }
            i = j + 1;
        }
    }
    let (at, list) = list?;
    let measure = list.last()?.unit.clone();
    if measure.is_empty() || list.len() > 5 || measure != "$" && !clean(&measure, &[]) {
        return None;
    }
    // Each member carries the measure or leaves it to the last.
    let slate = slates.get(at)?.clone();
    // "Some hold 2 litres, some 10 and some 13": each kind is there.
    let first_at = list.first()?.at;
    let mut some = Vec::new();
    for (i, n) in list.iter().enumerate() {
        let from = if i == 0 {
            0
        } else {
            list.get(i - 1).map_or(0, |p| p.end)
        };
        let lead = slate.get(from..n.at).unwrap_or("");
        let word = if i == 0 {
            re!(r"\b(some)(?: [a-z]+){0,3} (?:of )?$")
        } else {
            re!(r"\b(some|others?) (?:of )?$")
        };
        some.extend(
            word.captures(lead)
                .and_then(|c| c.get(1))
                .map(|m| from + m.start()..from + m.end()),
        );
    }
    let each_told = some.len() == list.len();
    if each_told {
        for range in some.into_iter().filter(|r| r.end <= first_at) {
            strike(slates.get_mut(at)?, range);
        }
    } else if !some.is_empty() {
        return None;
    }
    for (n, next) in list.iter().zip(list.iter().skip(1)) {
        let gap = slate.get(n.end..next.at).unwrap_or("");
        let named = re!(r"^[ -]?([a-z]+)").captures(gap).and_then(|c| c.get(1));
        if named.is_some_and(|u| !matches!(u.as_str(), "or" | "and") && unit(u.as_str()) != measure)
        {
            return None;
        }
    }
    let weights: Vec<Q> = list.iter().map(|n| n.value).collect();
    let k = weights.len();
    let (first, last) = (list.first()?, list.last()?);
    strike(slates.get_mut(at)?, first.at..last.unit_end);
    let class = |n: &Number| {
        (n.unit == measure && !n.money && !n.percent)
            .then(|| weights.iter().position(|w| *w == n.value))
            .flatten()
    };
    // The one other amount in that measure is the sum.
    let mut total = None;
    for slate in &mut slates {
        for n in numbers(&slate.clone()) {
            if n.unit == measure && class(&n).is_none() {
                if total.replace(n.value).is_some() {
                    return None;
                }
                strike(slate, n.at..n.unit_end);
            }
        }
    }
    let total = total?;
    // Statements about two kinds compare them; one kind alone, in the
    // question, is the kind asked for.
    let mut rules = Vec::new();
    let mut target = None;
    for (s, sentence) in page.sentences.iter().enumerate() {
        let slate = slates.get(s)?.clone();
        for (at, part) in parts(&slate) {
            let here: Vec<(Number, usize)> = numbers(part)
                .into_iter()
                .filter_map(|n| class(&n).map(|kind| (n, kind)))
                .collect();
            match here.as_slice() {
                [] => {}
                [(n, kind)] => {
                    if !sentence.asks || target.replace(*kind).is_some() {
                        return None;
                    }
                    strike(slates.get_mut(s)?, at + n.at..at + n.unit_end);
                }
                [_, _] => {
                    let mut marked = part.to_string();
                    for (n, kind) in here.iter().rev() {
                        marked.replace_range(n.at..n.unit_end, &format!(" K{kind} "));
                    }
                    let bones = bones(&marked);
                    let read = rule(&bones, k)?;
                    rules.push(read);
                    strike(slates.get_mut(s)?, at..at + part.len());
                }
                _ => return None,
            }
        }
    }
    let target = target?;
    // A statement that every kind is there, with or without a least number.
    let mut least = each_told.then_some(1);
    for (s, sentence) in page.sentences.iter().enumerate() {
        if sentence.asks {
            continue;
        }
        let slate = slates.get(s)?.clone();
        for (at, part) in page::clauses(&slate) {
            let lone = numbers(part).iter().all(|n| {
                n.value == Q::int(1)
                    || n.value.whole().and_then(|v| usize::try_from(v).ok()) == Some(k)
                    || part
                        .get(..n.at)
                        .is_some_and(|t| t.ends_with("at least ") || t.ends_with("minimum "))
            });
            if !lone || part.contains('#') {
                continue;
            }
            let floor =
                re!(r"\b(?:at least|minimum|a minimum of) (\d+|one|once)\b|\b(\d+|one) or more\b")
                    .captures(part)
                    .and_then(|c| c.get(1).or(c.get(2)))
                    .map(|m| match m.as_str() {
                        "one" | "once" => Some(1),
                        n => n.parse::<i128>().ok(),
                    });
            let negated = re!(r"\b(?:no|none|not|never|neither|without)\b|n't\b").is_match(part);
            let all_there = re!(r"\b(?:all|each|every|both)\b").is_match(part)
                && re!(r"\b(?:\d|weights?|sizes?|mass|masses|kinds?|types?|sorts?|values?|varieties|variety|classes|denominations?)\b").is_match(part)
                || re!(r"\bsome of (?:each|every)\b").is_match(part);
            let none_missing = re!(r"\b(?:no|none|neither)\b.*\b(?:absent|missing|lacking|left out|omitted|unrepresented)\b").is_match(part);
            let n = match floor {
                Some(n) if !negated => n?,
                None if all_there && !negated || none_missing => 1,
                _ => continue,
            };
            if least.replace(n).is_some_and(|old| old != n) {
                return None;
            }
            // Nothing else in the clause may weaken it ("usually").
            let mut bare = re!(r"\d+|\bat least\b|\bor more\b")
                .replace_all(part, " ")
                .into_owned();
            if none_missing {
                bare = re!(r"\b(?:no|none|neither)\b")
                    .replace_all(&bare, " ")
                    .into_owned();
            }
            if !clean(
                &bare,
                &[
                    "each", "every", "all", "both", "some", "minimum", "once", "single", "missing",
                    "left",
                ],
            ) {
                return None;
            }
            strike(slates.get_mut(s)?, at..at + part.len());
        }
    }
    strike_times(&mut slates);
    let mut count = None;
    let mut kinds_told = 0;
    let mut things: Vec<String> = Vec::new();
    for slate in &mut slates {
        for n in numbers(&slate.clone()) {
            let whole = n
                .value
                .whole()
                .filter(|_| !(n.money || n.percent || n.ordinal || n.glued))?;
            if usize::try_from(whole).ok() == Some(k) && kinds_told == 0 {
                kinds_told += 1;
            } else if count.replace(whole).is_some() {
                return None;
            }
            things.push(n.unit.clone());
            strike(slate, n.at..n.end);
        }
    }
    let count = count?;
    // The question must not ask for an amount in the measure itself.
    let measured = page.sentences.iter().zip(&slates).any(|(sentence, slate)| {
        sentence.asks
            && page::words(slate).any(|w| unit(w) == measure && w != "weights" && w != "weight")
    });
    if measured
        || !asks_counts(page, &slates)
        || told_more(page, &slates, &things)
        || !slates.iter().all(|s| clean(s, FILLER))
    {
        return None;
    }
    let model = Model {
        values: weights,
        count,
        total,
        rules,
        least: least.unwrap_or(0),
    };
    let x = model.counts()?;
    // Unless the text says so, a kind with nothing of it is not believed.
    if x.iter().any(|n| *n < 1) {
        return None;
    }
    render(Q::int(*x.get(target)?), &page.form)
}

/// Something besides the things counted is in the total, the total is of
/// another sort, or it is not to be trusted.
pub(super) fn besides(lower: &str) -> bool {
    re!(
        r"\b(?:includ(?:es?|ed|ing)|inclusive of|with|plus|without|not counting) (?:the|its|their|an?|one|all) (?:empty )?(?:lids?|pallets?|packag\w+|packing|wrapp\w+|tare|trailer|truck|van|lorry|cart|trolley|lift|crane|box|crate|container|vehicle|driver|porter|postage|delivery|tips?|donations?|refunds?|drinks?|snacks?)\b",
        r"|\b(?:lift|cart|trailer|truck|van|lorry|trolley|pallets?|container|box|packaging|driver|porter|tare|tips|donations|refunds|vat|tax) (?:is |are )?(?:included|inclusive)\b",
        r"|\band (?:an?|one|its|the) (?:porter|driver|man|woman|passenger|operator|attendant|worker|boy|girl|guard)\b",
        r"|\b(?:costs|expenses|outlay|spending|profits?) (?:came|come|amounted|totall?ed|were|was|added)\b",
        r"|\b(?:faulty|broken|inaccurate|unreliable|misprint\w*|mistaken|wrong|incorrect|(?:not|in)accurate)\b"
    )
    .is_match(lower)
}

/// A statement told after the count that names the things counted, yet had
/// nothing in it to read: "the heaviest crate breaks" may change them.
fn told_more(page: &Page, slates: &[String], names: &[String]) -> bool {
    let told = page
        .sentences
        .iter()
        .position(|s| !s.asks && s.text.contains(|c: char| c.is_ascii_digit()));
    page.sentences
        .iter()
        .zip(slates)
        .enumerate()
        .any(|(i, (sentence, slate))| {
            !sentence.asks
                && told.is_some_and(|first| i > first)
                && !slate.contains('#')
                && page::words(slate).any(|w| names.iter().any(|name| same_noun(w, name)))
        })
}

pub(super) fn solve(page: &Page, lower: &str) -> Option<String> {
    if !re!(r"how many|number|count|quantit|tally|tallies|split|breakdown").is_match(lower)
        || besides(lower)
    {
        return None;
    }
    match &page.form {
        Form::Json(keys) => named(page, keys),
        Form::Whole | Form::Number => weighed(page),
    }
}
