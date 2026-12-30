//! Counts of a few kinds of item, read by role: the kinds and what each is
//! worth, the number of items, what they come to together, and comparisons
//! between kinds. Every number must find a role, and the counts are given
//! only when exactly one assignment fits.
use super::free::{clauses, harmless, unbracket, Loose, Slate};
use super::search::{search, Op, Rule};
use super::*;

struct Kind {
    /// A name such as "adult", or the written value such as "4 kg".
    label: String,
    value: Q,
}

enum Effect {
    Total(i128),
    Worth(Q),
    Floor(i128),
    Rule(Rule),
}

#[derive(Default)]
struct Model {
    kinds: Vec<Kind>,
    by_value: bool,
    unit: String,
    noun: String,
    /// A word the named list puts between a name and its value.
    said: String,
    /// Words of the statement that counts the items, and of the question.
    scene: Vec<String>,
    total: Option<i128>,
    worth: Option<Q>,
    floor: Option<i128>,
    rules: Vec<Rule>,
}

macro_rules! amt {
    () => {
        r"\$\d+(?:\.\d+)?|\d+(?:\.\d+)?[ -]?[a-z]+"
    };
}
macro_rules! mult {
    () => {
        r"twice|double|triple|thrice|half|\d+ times"
    };
}
/// A small count: digits, or "one" as a word.
macro_rules! num {
    () => {
        r"\d+|one"
    };
}
/// Words that may stand before a comparison: "there were", "the shop sold".
macro_rules! pre {
    () => {
        r"^(?P<pre>(?:[a-z'-]+ ){0,6}?)"
    };
}

impl Model {
    fn add(&mut self, label: &str, value: Q, measure: String) -> Option<()> {
        if !value.positive() || self.kinds.len() >= 6 {
            return None;
        }
        if self.kinds.is_empty() {
            self.unit = measure;
        } else if self.unit != measure {
            return None;
        }
        let clash = |k: &Kind| k.label == label || self.by_value && k.value == value;
        if label.is_empty() || self.kinds.iter().any(clash) {
            return None;
        }
        self.kinds.push(Kind {
            label: label.to_string(),
            value,
        });
        Some(())
    }

    /// "... weighs 4 kg, 7 kg or 11 kg": kinds told apart by their value.
    fn valued(&mut self, fact: &mut Slate) -> Option<()> {
        let (range, list) = {
            let c = re!(
                r"(?P<list>\$?\d+(?:\.\d+)?(?:[ -]?[a-z]+)?(?:, \$?\d+(?:\.\d+)?(?:[ -]?[a-z]+)?)*,? (?:or|and) (?:",
                amt!(),
                r"))(?: each| apiece)?"
            )
            .captures(&fact.0)?;
            (c.get(0)?.range(), group(&c, "list").to_string())
        };
        let parts = items(&list);
        let (_, measure) = amount(parts.last()?)?;
        self.by_value = true;
        for part in parts {
            // A bare number shares the unit written after the last one.
            let (value, own) = match amount(part) {
                Some(found) => found,
                None => (Q::parse(part)?, measure.clone()),
            };
            self.add(part, value, own)?;
        }
        // "Each sack", "every one of them": the words that lead into the list.
        let lead_start = fact
            .0
            .get(..range.start)?
            .rfind([',', ';', ':'])
            .map_or(0, |i| i + 1);
        let lead = fact.0.get(lead_start..range.start)?.to_string();
        for m in re!(
            r"\b(?:each|every)(?: single)?(?: one)?(?: of (?:them|the|these))?\b|\b(?:either|exactly|precisely|one of)\b"
        )
        .find_iter(&lead)
        {
            fact.strike(lead_start + m.start()..lead_start + m.end());
        }
        fact.strike(range);
        (self.kinds.len() >= 2).then_some(())
    }

    /// "adult at $9, youth at $5 and senior at $6": kinds told apart by name.
    fn named(&mut self, fact: &mut Slate) -> Option<()> {
        macro_rules! item {
            () => {
                concat!(
                    r"(?:(?:the|an?) )?(?P<label>[a-z][a-z-]*)(?: (?P<noun>[a-z][a-z-]*))??",
                    r"(?: (?P<con>at|for|costs?|costing|priced at|(?:is|are|was|were)(?: priced at| sold (?:at|for))?",
                    r"|sells? (?:for|at)|selling (?:for|at)|sold (?:for|at)|go(?:es|ing)? for|went for|worth",
                    r"|weigh(?:s|ing)?|scor(?:es?|ing)))? (?P<par>\()?(?P<v>\$\d+(?:\.\d+)?|\d+(?:\.\d+)?[ -]?[a-z]+)",
                    r"(?: each| apiece)?\)?"
                )
            };
        }
        let text = fact.0.clone();
        // Pieces between list separators, with where each starts.
        let mut pieces: Vec<(usize, &str)> = Vec::new();
        let mut at = 0;
        for m in re!(r", and |, or |; |: |, | and | or ").find_iter(&text) {
            pieces.push((at, text.get(at..m.start())?));
            at = m.end();
        }
        pieces.push((at, text.get(at..)?));
        for first in 0..pieces.len() {
            let mut found: Vec<(std::ops::Range<usize>, String, String, String, bool)> = Vec::new();
            for (i, &(start, piece)) in pieces.iter().enumerate().skip(first) {
                // The first item may follow other words; later ones may not.
                let whole = re!("^", item!(), "$").captures(piece);
                let c = match (whole, i == first) {
                    (Some(c), _) => Some((c, start)),
                    (None, true) => (0..piece.len())
                        .rev()
                        .filter(|&j| j == 0 || piece.as_bytes().get(j - 1) == Some(&b' '))
                        .find_map(|j| {
                            let c = re!("^", item!(), "$").captures(piece.get(j..)?)?;
                            (c.name("con").is_some() || c.name("par").is_some())
                                .then_some((c, start + j))
                        }),
                    (None, false) => re!("^", item!()).captures(piece).map(|c| (c, start)),
                };
                let Some((c, offset)) = c else { break };
                let span = c.get(0)?.range();
                let ends = span.end == piece.len() || i == first;
                found.push((
                    offset + span.start..offset + span.end,
                    group(&c, "label").to_string(),
                    group(&c, "noun").to_string(),
                    group(&c, "v").to_string(),
                    c.name("con").is_some() || c.name("par").is_some(),
                ));
                if !ends {
                    break;
                }
            }
            if found.len() < 2 {
                continue;
            }
            // Items either all carry the same noun or need a linking word.
            let noun = found.iter().map(|f| f.2.as_str()).find(|n| !n.is_empty());
            self.said = noun.unwrap_or("").to_string();
            for (_, label, own, value, linked) in &found {
                let fits = own.is_empty() && *linked || Some(own.as_str()) == noun;
                let (value, measure) = amount(value)?;
                if !fits || !free(label) {
                    return None;
                }
                self.add(label, value, measure)?;
            }
            for (range, ..) in found {
                fact.strike(range);
            }
            return Some(());
        }
        None
    }

    /// The thing being counted: a word that follows a plain number in the
    /// statements and is asked about.
    fn noun(&self, facts: &[Slate], ask: &str) -> Option<String> {
        let kinds = i128::try_from(self.kinds.len()).ok()?;
        let mut seen: Vec<(i128, String, bool)> = Vec::new();
        let asked = |word: &str| {
            ask.split(|ch: char| !ch.is_ascii_alphabetic())
                .any(|w| same_noun(w, word))
        };
        for fact in facts {
            for c in re!(r"(?:^|[ (])(\d+)((?: [a-z][a-z-]*){1,3})").captures_iter(&fact.0) {
                let n = count(c.get(1)?.as_str())?;
                // The words up to the first that is a rule word or the unit.
                let words: Vec<&str> = c
                    .get(2)?
                    .as_str()
                    .split_whitespace()
                    .take_while(|w| free(w) && unit(w) != self.unit)
                    .collect();
                match (words.iter().find(|w| asked(w)), words.first()) {
                    (Some(word), _) => seen.push((n, singular(word), true)),
                    (None, Some(word)) => seen.push((n, singular(word), false)),
                    (None, None) => {}
                }
            }
        }
        if seen.iter().any(|s| s.2) {
            seen.retain(|s| s.2);
        }
        let distinct = |seen: &[(i128, String, bool)]| {
            let first = seen.first()?.1.clone();
            seen.iter().all(|s| s.1 == first).then_some(first)
        };
        if let Some(noun) = distinct(&seen) {
            return Some(noun);
        }
        // "of three kinds" counts the kinds, not the items.
        seen.retain(|s| s.0 != kinds);
        distinct(&seen)
    }

    /// Replace every mention of a kind by `@` and its index.
    fn mark(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        if self.by_value {
            for c in re!(
                r"(?:\b(?P<pn>[a-z][a-z-]*) (?:(?:that|which) )?(?:weighing|weigh|weighs|weighed|costing|cost|costs|priced at|worth|of|at) (?:exactly )?)?",
                r"(?:\bthe )?(?P<v>\$?\b\d+(?:\.\d+)?)(?:[ -]?(?P<u>[a-z]+))?(?:[ -](?P<fn>[a-z][a-z-]*))?"
            )
            .captures_iter(text)
            {
                                let written = group(&c, "v");
                let (measure, after) = match written.strip_prefix('$') {
                    Some(_) => ("$".to_string(), c.name("u")),
                    None => (unit(group(&c, "u")), c.name("fn")),
                };
                let value = Q::parse(written.trim_start_matches('$'));
                let Some(i) = self
                    .kinds
                    .iter()
                    .position(|k| Some(k.value) == value && measure == self.unit)
                else {
                    continue;
                };
                let pronoun = |w: &str| matches!(w, "ones" | "one") || same_noun(w, &self.noun);
                let Some(written_at) = c.name("v") else { continue };
                let start = match c.name("pn") {
                    Some(pn) if same_noun(pn.as_str(), &self.noun) => pn.start(),
                    // Keep "the" with the amount it introduces.
                    _ => text
                        .get(..written_at.start())
                        .filter(|t| t.ends_with("the "))
                        .map_or(written_at.start(), |_| written_at.start().saturating_sub(4)),
                };
                let measured = match (written.starts_with('$'), c.name("u")) {
                    (false, Some(u)) => u.end(),
                    _ => written_at.end(),
                };
                let end = match after {
                    Some(word) if pronoun(word.as_str()) => word.end(),
                    _ => measured,
                };
                if start < copied || end < start {
                    continue;
                }
                out.push_str(text.get(copied..start).unwrap_or(""));
                out.push_str(&format!("@{i}"));
                copied = end;
            }
        } else {
            let mut words = re!(r"[a-z][a-z'-]*").find_iter(text).peekable();
            while let Some(word) = words.next() {
                let Some(i) = self
                    .kinds
                    .iter()
                    .position(|k| word.as_str() == k.label || same_noun(word.as_str(), &k.label))
                else {
                    continue;
                };
                let mut end = word.end();
                if let Some(next) = words.peek() {
                    let joined = text.get(word.end()..next.start()) == Some(" ");
                    let follows = matches!(next.as_str(), "ones" | "one")
                        || same_noun(next.as_str(), &self.noun);
                    if joined && follows {
                        end = next.end();
                        words.next();
                    }
                }
                out.push_str(text.get(copied..word.start()).unwrap_or(""));
                out.push_str(&format!("@{i}"));
                copied = end;
            }
        }
        out.push_str(text.get(copied..).unwrap_or(""));
        // "... than weigh @1": the noun was said once and not repeated.
        re!(r"\b(?:that |which )?(?:weigh|weighs|weighing|weighed|cost|costs|costing|worth) @")
            .replace_all(&out, "@")
            .into_owned()
    }

    fn familiar(&self, word: &str) -> bool {
        matches!(
            word,
            "there"
                | "it"
                | "they"
                | "the"
                | "a"
                | "an"
                | "has"
                | "have"
                | "is"
                | "are"
                | "was"
                | "were"
        ) || self.scene.iter().any(|known| known == word)
    }

    fn rule(&self, a: usize, b: usize, factor: Q, add: i128, op: Op) -> Option<Rule> {
        if a == b {
            return None;
        }
        // x[a] * den = x[b] * num + add * den, or the inequality `>=`.
        let mut coef = vec![0; self.kinds.len()];
        *coef.get_mut(a)? = factor.d;
        *coef.get_mut(b)? = factor.n.checked_neg()?;
        Some(Rule {
            coef,
            op,
            rhs: add.checked_mul(factor.d)?,
        })
    }

    /// `x[a] > factor * x[b]`, for a whole factor.
    fn above(&self, a: usize, b: usize, factor: Q) -> Option<Rule> {
        (factor.d == 1).then_some(())?;
        self.rule(a, b, factor, 1, Op::Ge)
    }

    /// A clause that compares kinds; it must be understood in full.
    fn relation(&self, text: &str) -> Option<Rule> {
        let t = re!(
            r"(?:\b(?:the|a) )?(?:(?:total|overall) )?(?:number|count|quantity|tally) of (?:the )?@"
        )
        .replace_all(text, "@");
        let t = re!(r"\b(?:that|those) of (?:the )?@").replace_all(&t, "@");
        let t = re!(r"\bthe @").replace_all(&t, "@");
        // "10 more @1 were sold than ...": the verb repeats the scene.
        let t = re!(r"(@\d) (?:were|was|are|is|got|get) ([a-z]+) than\b").replace_all(
            &t,
            |c: &regex::Captures| {
                let verb = c.get(2).map_or("", |m| m.as_str());
                if self.familiar(verb) && free(verb) {
                    format!("{} than", c.get(1).map_or("", |m| m.as_str()))
                } else {
                    c.get(0).map_or("", |m| m.as_str()).to_string()
                }
            },
        );
        // Words that only repeat the scene after a mention: "@1 sold was ...".
        const KEEP: [&str; 14] = [
            "is", "was", "are", "were", "than", "as", "by", "and", "at", "exactly", "equals",
            "equalled", "equaled", "to",
        ];
        let mut words: Vec<&str> = Vec::new();
        let mut trailing = false;
        for word in t.split(' ') {
            let plain = word.trim_end_matches(',');
            if trailing && self.familiar(plain) && !KEEP.contains(&plain) && free(plain) {
                continue;
            }
            trailing = word.starts_with('@');
            words.push(word);
        }
        // "... than @1 were sold", "... than @1 in the till": scene words
        // after the last mention add nothing.
        while words.last().is_some_and(|w| {
            let scene = self.familiar(w)
                || matches!(*w, "in" | "on" | "at" | "inside" | "aboard" | "among");
            !w.starts_with('@') && scene && free(w)
        }) {
            words.pop();
        }
        let t = words.join(" ");
        let index = |c: &regex::Captures, name: &str| group(c, name).parse::<usize>().ok();
        let factor = |c: &regex::Captures| match c.name("m") {
            Some(m) => multiple(m.as_str()),
            None => Some(Q::int(1)),
        };
        let lead =
            |c: &regex::Captures| group(c, "pre").split_whitespace().all(|w| self.familiar(w));
        let down = |dir: &str| !matches!(dir, "more" | "greater" | "higher" | "larger" | "plus");
        let signed = |k: &str, dir: &str| {
            let k = count(k)?;
            Some(if down(dir) { -k } else { k })
        };
        // "@1 was 8 fewer than 3 times @2", or the same with the sides swapped:
        // one side is a plain count, the other a multiple with a difference.
        if let Some(c) = re!(
            r"^(?:(?P<lk>",
            num!(),
            r") (?P<ldir>more|greater|higher|larger|fewer|less|smaller|lower) than )?(?:(?P<lm>",
            mult!(),
            r")(?: as many as| as much as)? )?@(?P<a>\d)(?:,? (?P<lsign>plus|minus|less) (?P<lk2>",
            num!(),
            r"),?)? (?P<verb>is|was|are|were|equals?|equalled|equaled|numbered?|comes? to|came to|gives?|makes?|matche[sd]) ",
            r"(?:exactly |precisely )?(?P<eq>equal to |the same as )?(?:(?P<rk>",
            num!(),
            r") (?P<rdir>more|greater|higher|larger|fewer|less|smaller|lower) than )?(?:(?P<rm>",
            mult!(),
            r")(?: as many as| as much as)? )?@(?P<b>\d)(?:,? (?P<rsign>plus|minus|less) (?P<rk2>",
            num!(),
            r"))?$"
        )
        .captures(&t)
        {
            let side = |m: &str, k: &str, dir: &str, k2: &str, sign: &str| -> Option<(Q, i128, bool)> {
                let scale = match c.name(m) {
                    Some(m) => multiple(m.as_str())?,
                    None => Q::int(1),
                };
                let add = match (c.name(k), c.name(k2)) {
                    (Some(_), Some(_)) => return None,
                    (Some(k), None) => signed(k.as_str(), group(&c, dir))?,
                    (None, Some(k)) => signed(k.as_str(), group(&c, sign))?,
                    (None, None) => 0,
                };
                Some((scale, add, c.name(m).is_none() && add == 0))
            };
            let (left, right) = (
                side("lm", "lk", "ldir", "lk2", "lsign")?,
                side("rm", "rk", "rdir", "rk2", "rsign")?,
            );
            let (a, b) = (index(&c, "a")?, index(&c, "b")?);
            return match (left, right) {
                ((_, _, true), (_, _, true)) => {
                    // Two plain counts are equal only if the words say so.
                    let said = c.name("eq").is_some() || group(&c, "verb").starts_with("equal");
                    said.then_some(())?;
                    self.rule(a, b, Q::int(1), 0, Op::Eq)
                }
                ((_, _, true), (scale, add, false)) => self.rule(a, b, scale, add, Op::Eq),
                ((scale, add, false), (_, _, true)) => self.rule(b, a, scale, add, Op::Eq),
                _ => None,
            };
        }
        if let Some(c) = re!(
            pre!(),
            r"(?:exactly )?(?P<k>\d+|one) (?P<dir>more|fewer|less) (?:of (?:the )?)?@(?P<a>\d) than (?:(?P<m>",
            mult!(),
            r")(?: as many)? )?@(?P<b>\d)$"
        )
        .captures(&t)
        {
            lead(&c).then_some(())?;
            let add = signed(group(&c, "k"), group(&c, "dir"))?;
            return self.rule(index(&c, "a")?, index(&c, "b")?, factor(&c)?, add, Op::Eq);
        }
        if let Some(c) = re!(
            pre!(),
            r"(?P<dir>more|fewer|less) (?:of (?:the )?)?@(?P<a>\d) than @(?P<b>\d)$"
        )
        .captures(&t)
        {
            lead(&c).then_some(())?;
            let (a, b) = (index(&c, "a")?, index(&c, "b")?);
            return if down(group(&c, "dir")) {
                self.above(b, a, Q::int(1))
            } else {
                self.above(a, b, Q::int(1))
            };
        }
        if let Some(c) = re!(
            r"^@(?P<a>\d) (?:outnumber(?:s|ed)?|exceed(?:s|ed)?) (?:(?P<m>",
            mult!(),
            r") )?@(?P<b>\d)(?: by (?:exactly )?(?P<k>\d+|one))?$"
        )
        .captures(&t)
        {
            let (a, b) = (index(&c, "a")?, index(&c, "b")?);
            return match c.name("k") {
                Some(k) => self.rule(a, b, factor(&c)?, count(k.as_str())?, Op::Eq),
                None => self.above(a, b, factor(&c)?),
            };
        }
        if let Some(c) = re!(
            r"^@(?P<a>\d) (?:is|are|was|were) (?:(?P<under>outnumbered by|fewer than|fewer in number than|less numerous than",
            r"|less than|smaller than|lower than)|more numerous than|greater in number than|greater than|more than|larger than",
            r"|higher than|bigger than) @(?P<b>\d)$"
        )
        .captures(&t)
        {
            let (a, b) = (index(&c, "a")?, index(&c, "b")?);
            return if c.name("under").is_some() {
                self.above(b, a, Q::int(1))
            } else {
                self.above(a, b, Q::int(1))
            };
        }
        if let Some(c) = re!(
            pre!(),
            r"(?:exactly )?(?P<m>",
            mult!(),
            r") as many @(?P<a>\d) as @(?P<b>\d)(?:,? (?P<sign>plus|minus) (?P<k>\d+|one)|,? and (?P<k3>\d+|one) more)?$"
        )
        .captures(&t)
        {
            lead(&c).then_some(())?;
            let add = match (c.name("k"), c.name("k3")) {
                (Some(k), _) => signed(k.as_str(), group(&c, "sign"))?,
                (None, Some(k)) => count(k.as_str())?,
                (None, None) => 0,
            };
            return self.rule(index(&c, "a")?, index(&c, "b")?, factor(&c)?, add, Op::Eq);
        }
        if let Some(c) = re!(
            pre!(),
            r"(?P<least>at least )?(?:exactly )?(?:as many|the same number of) @(?P<a>\d) as @(?P<b>\d)$"
        )
        .captures(&t)
        {
            lead(&c).then_some(())?;
            let op = if c.name("least").is_some() {
                Op::Ge
            } else {
                Op::Eq
            };
            return self.rule(index(&c, "a")?, index(&c, "b")?, Q::int(1), 0, op);
        }
        let c = re!(
            pre!(),
            r"(?P<q>exactly|at least|at most|more than|fewer than|less than|no more than|no fewer than) (?P<n>\d+|one) @(?P<a>\d)$"
        )
        .captures(&t)?;
        lead(&c).then_some(())?;
        let n = count(group(&c, "n"))?;
        let (sign, op, rhs) = match group(&c, "q") {
            "exactly" => (1, Op::Eq, n),
            "at least" | "no fewer than" => (1, Op::Ge, n),
            "more than" => (1, Op::Ge, n + 1),
            "at most" | "no more than" => (-1, Op::Ge, -n),
            _ => (-1, Op::Ge, 1 - n),
        };
        let mut coef = vec![0; self.kinds.len()];
        *coef.get_mut(index(&c, "a")?)? = sign;
        Some(Rule { coef, op, rhs })
    }

    /// Everything one clause states, or `None` if part of it is not understood.
    fn clause(&self, text: &str) -> Option<Vec<Effect>> {
        if text.contains('@') {
            return Some(vec![Effect::Rule(self.relation(text)?)]);
        }
        let kinds = i128::try_from(self.kinds.len()).ok()?;
        let agrees = |k: &str| k.is_empty() || count(k.trim()) == Some(kinds);
        let mut slate = Slate::new(text);
        let mut effects = Vec::new();
        // "in one evening" sets the scene and counts nothing.
        slate.drop_all(re!(
            r"\b(?:(?:for|in|on|during|over) )?one (?:day|evening|morning|afternoon|night|weekend|week|month|season|year|screening|show|sitting|session|monday|tuesday|wednesday|thursday|friday|saturday|sunday)\b",
            r"|\b(?:yesterday|today|last (?:night|week|weekend|month|year|season)|this (?:morning|week|weekend|month|year|season))\b",
            r"|\bon (?:monday|tuesday|wednesday|thursday|friday|saturday|sunday)\b"
        ));
        // "at least one sack of each weight", "each of the three weights
        // occurs at least once", "all three weights are present".
        if let Some(g) = slate.take(re!(
            r"\bat least (\d+|one)((?: [a-z][a-z-]*){0,3}?) (?:of|in|from|for|at) (?:each|every)(?: of the(?: (\d+))?)?((?: [a-z][a-z-]*)?)"
        )) {
            (agrees(g.get(3)?) && harmless(g.get(2)?, &[]) && harmless(g.get(4)?, &[])).then_some(())?;
            effects.push(Effect::Floor(count(g.get(1)?)?));
        } else if let Some(g) = slate.take(re!(
            r"\b(?:each|every|all)(?: one)?(?: of)?(?: the)?(?: (\d+))?((?: [a-z][a-z-]*){2,4}?) at least (once|twice|\d+ times|\d+|one)\b"
        )) {
            (agrees(g.get(1)?) && harmless(g.get(2)?, &[])).then_some(())?;
            let times = match g.get(3)?.as_str() {
                "once" => 1,
                "twice" => 2,
                n => count(n.trim_end_matches(" times"))?,
            };
            effects.push(Effect::Floor(times));
        } else if let Some(g) = slate.take(re!(
            r"\b(?:all|each|every)(?: of)?(?: the)?(?: (\d+))?( [a-z][a-z-]*(?: of [a-z][a-z-]*)?) (?:(?:is|are|was|were) (?:all )?(?:present|represented|included|there|found|in use|on board|used)|occurs?|appears?|features?|turns? up|shows? up)\b",
            r"|\bno( [a-z][a-z-]*) (?:is|was) (?:missing|absent|left out|unused|unrepresented)\b"
        )) {
            let said = [g.get(2)?, g.get(3)?];
            (agrees(g.get(1)?) && said.iter().all(|w| harmless(w, &[]))).then_some(())?;
            effects.push(Effect::Floor(1));
        }
        // "of three kinds", "in three price bands".
        // A crate of "26 weights" counts the items themselves.
        let sorted = re!(
            r"\b(\d+)(?: different| distinct| separate)?((?: [a-z][a-z-]*)?) (kinds|types|sorts|categories|varieties|classes|sizes|grades|bands|tiers|levels|weights|prices|flavours|flavors|colours|colors|styles|denominations|options|versions|ranges|rates|brackets|groups|values|models|brands|lines|formats)\b"
        );
        let items = sorted
            .captures(&slate.0)
            .is_some_and(|c| c.get(3).is_some_and(|w| same_noun(w.as_str(), &self.noun)));
        if let Some(g) = (!items).then(|| slate.take(sorted)).flatten() {
            (agrees(g.get(1)?) && harmless(g.get(2)?, &[])).then_some(())?;
        }
        // The number of items: a plain number before the counted noun.
        let found = re!(
            r"(?:^|[ (])(?:(?:exactly|precisely|a total of) )?(?P<n>\d+)(?P<words>(?: [a-z][a-z-]*){1,3})"
        )
        .captures_iter(&slate.0)
        .find_map(|c| {
            let words = c.name("words")?;
            let mut end = words.start();
            for word in words.as_str().split_whitespace() {
                end += 1 + word.len();
                if same_noun(word, &self.noun) {
                    return Some((c.get(0)?.start()..end, count(group(&c, "n"))?));
                }
                if !harmless(word, &[]) {
                    break;
                }
            }
            None
        });
        if let Some((range, n)) = found {
            slate.strike(range);
            effects.push(Effect::Total(n));
        }
        // What everything comes to, in the unit the kinds are valued in.
        let amounts: Vec<(std::ops::Range<usize>, Q)> =
            re!(r"(?:\b(?:exactly|precisely|a total of) )?(?P<v>\$\d+(?:\.\d+)?|\b\d+(?:\.\d+)?[ -]?[a-z]+)")
                .captures_iter(&slate.0)
                .filter_map(|c| {
                    let (value, measure) = amount(group(&c, "v"))?;
                    (measure == self.unit).then_some((c.get(0)?.range(), value))
                })
                .collect();
        if let [(range, value)] = amounts.as_slice() {
            re!(
                r"\b(?:takings?|took|take|taken|taking|receipts?|revenue|sales|income|proceeds|earned|earning|earnings|collected|collecting",
                r"|raised|raising|raises?|made|making|brought|bringing|brings?|netted|netting|grossing|fetching|totalling|totaling",
                r"|came|comes|come|totalled|totaled|totals?|amount(?:ed|s)?|worth|altogether|together|in all|sum|bill|costs?",
                r"|weigh|weighs|weighed|weight|load|mass|combined|whole|overall|adds? up|added up|fetched|grossed|value",
                r"|haul|score[ds]?|points|paid|spent|banked|yielded|generated)\b"
            )
            .is_match(&slate.0)
            .then_some(())?;
            slate.strike(range.clone());
            effects.push(Effect::Worth(*value));
        }
        if effects
            .iter()
            .any(|e| matches!(e, Effect::Total(_) | Effect::Worth(_)))
        {
            slate.drop_all(re!(
                r"\b(?:in total|altogether|all together|together|in all|all told|the total|total|combined|overall|in sum|the sum)\b"
            ));
        }
        let names: Vec<String> = self.kinds.iter().map(|k| k.label.clone()).collect();
        slate.harmless(&names).then_some(effects)
    }

    fn apply(&mut self, effects: Vec<Effect>) -> Option<()> {
        for effect in effects {
            let fresh = match effect {
                Effect::Total(n) => self.total.replace(n).is_none(),
                Effect::Worth(q) => self.worth.replace(q).is_none(),
                // Saying the same floor twice changes nothing.
                Effect::Floor(k) => self.floor.replace(k).is_none_or(|old| old == k),
                Effect::Rule(rule) => {
                    self.rules.push(rule);
                    self.rules.len() <= 12
                }
            };
            fresh.then_some(())?;
        }
        Some(())
    }

    fn counts(&mut self) -> Option<Vec<i128>> {
        let n = self.kinds.len();
        let mut rules = std::mem::take(&mut self.rules);
        rules.push(Rule {
            coef: vec![1; n],
            op: Op::Eq,
            rhs: self.total?,
        });
        if let Some(worth) = self.worth {
            // Clear decimals so that prices in cents stay whole.
            let mut scale = 1_i128;
            for d in self.kinds.iter().map(|k| k.value.d).chain([worth.d]) {
                scale = scale.checked_mul(d / gcd(scale, d))?;
            }
            let whole = |q: Q| q.n.checked_mul(scale / q.d);
            rules.push(Rule {
                coef: self
                    .kinds
                    .iter()
                    .map(|k| whole(k.value))
                    .collect::<Option<_>>()?,
                op: Op::Eq,
                rhs: whole(worth)?,
            });
        }
        if let Some(least) = self.floor {
            for i in 0..n {
                let mut coef = vec![0; n];
                *coef.get_mut(i)? = 1;
                rules.push(Rule {
                    coef,
                    op: Op::Ge,
                    rhs: least,
                });
            }
        }
        search(n, &rules)
    }
}

// Verbs that say where the counted things are or went, in any tense.
const KEEPING: &[&str] = &[
    "sell",
    "sells",
    "sold",
    "hold",
    "holds",
    "held",
    "contain",
    "contains",
    "contained",
    "carry",
    "carries",
    "carried",
    "have",
    "has",
    "had",
    "include",
    "includes",
    "included",
    "stock",
    "stocks",
    "stocked",
];

/// Whoever keeps the counted things, named anew in the question: "does the
/// cart carry".
macro_rules! keeper {
    () => {
        r"\b(?:does|do|did) the [a-z]+ (?:sell|hold|contain|carry|have|include|stock)\b"
    };
}

pub(super) fn solve(p: &Loose) -> Option<String> {
    let mut m = Model::default();
    let mut facts: Vec<Slate> = p.facts.iter().map(|f| Slate::new(f)).collect();
    // One statement lists the kinds, by value or by name.
    let mut defined = false;
    for named in [false, true] {
        for fact in &mut facts {
            let read = if named { m.named(fact) } else { m.valued(fact) };
            if !defined && read.is_some() {
                defined = true;
            } else if !defined {
                // A reading that fails part-way must leave nothing behind.
                m.kinds.clear();
                m.said.clear();
                m.unit.clear();
                m.by_value = false;
            }
        }
    }
    if m.kinds.len() < 2 {
        return None;
    }
    m.noun = m.noun(&facts, &p.ask)?;
    // A word between a name and its value must be the thing counted.
    let odd = !(m.said.is_empty() || same_noun(&m.said, &m.noun));
    if odd || m.kinds.iter().any(|k| same_noun(&k.label, &m.noun)) {
        return None;
    }
    let marked: Vec<String> = facts.iter().map(|f| m.mark(&unbracket(&f.0))).collect();
    let ask = m.mark(&p.ask);
    let words = |text: &str| -> Vec<String> {
        text.split(|ch: char| !(ch.is_ascii_alphabetic() || ch == '\''))
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    m.scene = words(&ask);
    for fact in &marked {
        let counted = re!(r"(?:^|[ (])\d+(?: [a-z][a-z-]*){1,3}")
            .find_iter(fact)
            .any(|found| found.as_str().split(' ').any(|w| same_noun(w, &m.noun)));
        if counted && !fact.contains('@') {
            m.scene.extend(words(fact));
        }
    }
    for (fact, told) in marked.iter().zip(&p.facts) {
        // A statement is one clause, or several that each stand alone.
        let mut said = 0;
        match m.clause(fact) {
            Some(effects) => {
                said += effects.len();
                m.apply(effects)?;
            }
            None => {
                for part in clauses(fact) {
                    let effects = m.clause(part)?;
                    said += effects.len();
                    m.apply(effects)?;
                }
            }
        }
        // A statement with no number and nothing read from it must be scenery.
        if said == 0 && !told.bytes().any(|b| b.is_ascii_digit()) && !p.scene(told, &[]) {
            return None;
        }
    }
    let n = m.kinds.len();
    let answer = m.counts()?;
    // Named kinds are all on sale; an answer that leaves one out is a sign
    // that a statement was misread.
    if !m.by_value && m.floor.is_none() && answer.contains(&0) {
        return None;
    }
    let names: Vec<String> = m.kinds.iter().map(|k| k.label.clone()).collect();
    let mut slate = Slate::new(&ask);
    // What is counted must be the things themselves: "how many dollars
    // did the adult tickets bring in" asks for something else.
    let counted =
        re!(r"\b(?:how many|the number of)((?: [a-z][a-z'-]*){0,4}?) (?:@\d|each|every)\b")
            .captures(&ask)?;
    // Between the two the counted noun must stand, if anything does:
    // "how many kg do the ..." asks for a weight, not a count.
    const LINKS: &[&str] = &[
        "of", "the", "these", "those", "are", "were", "is", "was", "in", "for", "from", "at",
    ];
    let told: Vec<&str> = counted
        .get(1)?
        .as_str()
        .split_whitespace()
        .filter(|w| !LINKS.contains(w))
        .collect();
    let known = |w: &str| {
        let helper = matches!(w, "do" | "does" | "did" | "much");
        m.scene.iter().any(|seen| seen == w) && free(w) && unit(w) != m.unit && !helper
    };
    let plain = told.is_empty()
        || told.iter().any(|w| same_noun(w, &m.noun))
            && told.iter().all(|w| same_noun(w, &m.noun) || known(w));
    if !plain {
        return None;
    }
    slate
        .take(re!(r"\bhow many\b|\bthe number of\b"))
        .map(|_| ())?;
    if let Some(found) = re!(r"@(\d)").captures(&ask) {
        // One kind is asked for.
        (ask.matches('@').count() == 1).then_some(())?;
        let i: usize = found.get(1)?.as_str().parse().ok()?;
        slate.drop_all(re!(r"(?:\bof )?(?:\b(?:the|these|those) )?@\d"));
        // "sold on Monday" asks about a day the statements never told of.
        slate.drop_all(re!(keeper!()));
        if !slate.harmless(&names) || !p.settled(&slate.0, KEEPING) {
            return None;
        }
        return render(Q::int(*answer.get(i)?), &p.form);
    }
    // Every kind is asked for, under the names the reply form gives.
    let each = slate.take(re!(
        r"\b(?:of |in |for |from |at |to )?(?:each|every)(?: of the(?: (\d+))?)?((?: [a-z][a-z-]*)?)"
    ))?;
    let stated = each.get(1)?;
    let plain = harmless(each.get(2)?, &names);
    if !(stated.is_empty() || count(stated) == i128::try_from(n).ok())
        || !plain
        || !slate.harmless(&names)
    {
        return None;
    }
    slate.drop_all(re!(keeper!()));
    if !p.settled(&slate.0, KEEPING) {
        return None;
    }
    let Form::Json(keys) = &p.form else {
        return None;
    };
    if keys.len() != n {
        return None;
    }
    let mut object = crate::harness::ordered::Object::new();
    for key in keys {
        let lower = key.to_ascii_lowercase();
        let i = m.kinds.iter().position(|k| k.label == lower)?;
        let value = i64::try_from(*answer.get(i)?).ok()?;
        if object.insert(key.clone(), value.into()).is_some() {
            return None;
        }
    }
    Some(object.to_string())
}
