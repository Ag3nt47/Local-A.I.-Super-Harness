//! Counts of a few kinds of item fixed by totals and comparisons. Every
//! whole-number assignment within the totals is tried, and an answer is given
//! only when exactly one fits.
use super::search::{search, Op, Rule};
use super::*;

/// A count in digits or as a number word; never any other word.
macro_rules! cardinal {
    () => {
        r"(?:\d+|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty)"
    };
}

struct Kind {
    /// A name such as "adult", or the written value such as "4 kg".
    label: String,
    value: Q,
    by_value: bool,
}

#[derive(Default)]
struct Model {
    /// The counted thing: its full phrase and the last word of it.
    phrase: String,
    noun: String,
    /// The words of the opening statement, which later subjects may reuse.
    scene: Vec<String>,
    kinds: Vec<Kind>,
    /// How many kinds the opening says there are, if it says.
    stated: Option<i128>,
    unit: String,
    total: Option<i128>,
    worth: Option<Q>,
    floor: Option<i128>,
    rules: Vec<Rule>,
}

impl Model {
    /// True when a subject such as "the fair sold" only repeats the opening.
    /// Anything new there ("yesterday", another seller) could change the facts.
    fn familiar(&self, subject: &str) -> bool {
        subject.split_whitespace().all(|w| {
            matches!(w, "the" | "a" | "an" | "it" | "they")
                || self.scene.iter().any(|known| known == w)
        })
    }

    /// True when a trailing phrase is plain and names none of the kinds.
    fn plain(&self, tail: &str) -> bool {
        free(tail)
            && tail.split_whitespace().all(|w| {
                !self
                    .kinds
                    .iter()
                    .any(|k| !k.by_value && same_noun(w, &k.label))
            })
    }

    fn is_noun(&self, text: &str) -> bool {
        text == self.phrase || same_noun(text, &self.noun)
    }

    /// The kind a phrase such as "youth tickets" or "the 11 kg sacks" names.
    fn kind(&self, phrase: &str) -> Option<usize> {
        let p = phrase.strip_prefix("the ").unwrap_or(phrase);
        let bare = p
            .strip_suffix(self.phrase.as_str())
            .or_else(|| p.strip_suffix(self.noun.as_str()))
            .or_else(|| p.strip_suffix(singular(&self.noun).as_str()))
            .map_or(p, |rest| rest.trim_end_matches([' ', '-']));
        if bare.is_empty() {
            return None;
        }
        let named = |k: &Kind| {
            if k.by_value {
                amount(bare).is_some_and(|(v, u)| v == k.value && u == self.unit)
            } else {
                bare == k.label || bare.strip_suffix('s') == Some(k.label.as_str())
            }
        };
        let mut hits = self.kinds.iter().enumerate().filter(|(_, k)| named(k));
        let (i, _) = hits.next()?;
        hits.next().is_none().then_some(i)
    }

    fn add_kind(&mut self, label: &str, text: &str, by_value: bool) -> Option<()> {
        let text = text
            .strip_suffix(" each")
            .or_else(|| text.strip_suffix(" apiece"))
            .unwrap_or(text);
        let (value, u) = amount(text)?;
        if !value.positive() || self.kinds.len() >= 6 {
            return None;
        }
        if self.kinds.is_empty() {
            self.unit = u;
        } else if self.unit != u {
            return None;
        }
        let label = if by_value { text } else { label };
        let clash = |k: &Kind| k.label == label || by_value && k.value == value;
        if label.is_empty() || !by_value && !free(label) || self.kinds.iter().any(clash) {
            return None;
        }
        self.kinds.push(Kind {
            label: label.to_string(),
            value,
            by_value,
        });
        Some(())
    }

    /// `x[a] * den = x[b] * num + add * den`, or the inequality `>=`.
    fn relate(&mut self, a: usize, b: usize, factor: Q, add: i128, op: Op) -> Option<()> {
        if a == b {
            return None;
        }
        let mut coef = vec![0; self.kinds.len()];
        *coef.get_mut(a)? = factor.d;
        *coef.get_mut(b)? = factor.n.checked_neg()?;
        self.rules.push(Rule {
            coef,
            op,
            rhs: add.checked_mul(factor.d)?,
        });
        Some(())
    }

    fn bound(&mut self, a: usize, sign: i128, op: Op, rhs: i128) -> Option<()> {
        let mut coef = vec![0; self.kinds.len()];
        *coef.get_mut(a)? = sign;
        self.rules.push(Rule { coef, op, rhs });
        Some(())
    }
}

/// "<someone> sold 120 entry tickets of three kinds: adult at $9, ..." or the
/// same without the list. Must open the problem.
fn opening(m: &mut Model, s: &str) -> Option<()> {
    let c = re!(
        r"^(?:there (?:are|were) |(?P<subj>(?:[a-z][a-z'-]* ){1,7}?))",
        r"(?:exactly |a total of |altogether |in total )?(?P<n>\d{1,7}) ",
        r"(?P<np>(?:[a-z][a-z-]* ){0,2}?[a-z][a-z-]*)",
        r"(?: (?:in|on|at|inside|aboard) (?P<place>(?:a|an|the|its) (?:[a-z][a-z'-]* ){0,2}[a-z][a-z'-]*))?",
        r"(?: in total| altogether| in all)?",
        r"(?: (?:of|in|across) (?:(?P<k>",
        cardinal!(),
        r") )?(?:different |distinct )?",
        r"(?:kinds|types|sorts|categories|varieties|classes|sizes|grades))?",
        r"(?:: (?P<list>.+))?$"
    )
    .captures(s)?;
    let np = group(&c, "np");
    if !free(group(&c, "subj")) || !free(np) || !free(group(&c, "place")) {
        return None;
    }
    m.phrase = np.to_string();
    for part in ["subj", "np", "place"] {
        m.scene
            .extend(group(&c, part).split_whitespace().map(str::to_string));
    }
    m.noun = np.rsplit(' ').next()?.to_string();
    m.total = Some(count(group(&c, "n"))?);
    // "of three kinds": the number of kinds must match however they are told.
    if let Some(k) = c.name("k") {
        m.stated = Some(count(k.as_str())?);
    }
    let list = group(&c, "list");
    if list.is_empty() {
        return Some(());
    }
    for item in items(list) {
        let i = re!(
            r"^(?P<label>[a-z][a-z-]*(?: [a-z][a-z-]*)?) ",
            r"(?:at|for|costing|priced at|worth|weighing|scoring) (?P<v>\$?\d\S*(?: [a-z]+){0,2})$"
        )
        .captures(item)?;
        let label = group(&i, "label");
        let label = match label.rsplit_once(' ') {
            Some((name, noun)) if same_noun(noun, &m.noun) => name,
            Some(_) => return None,
            None => label,
        };
        m.add_kind(label, group(&i, "v"), false)?;
    }
    Some(())
}

/// "Each sack weighs 4 kg, 7 kg or 11 kg": the kinds are told apart by value.
fn valued(m: &mut Model, s: &str) -> Option<()> {
    let c = re!(
        r"^(?:each|every) (?P<n>[a-z][a-z-]*) ",
        r"(?P<verb>is worth|is priced at|sells for|[a-z]+)(?: either| exactly)? (?P<list>[$\d].+)$"
    )
    .captures(s)?;
    let n = group(&c, "n");
    if !(n == "one" || same_noun(n, &m.noun)) || !free(group(&c, "verb")) || !m.kinds.is_empty() {
        return None;
    }
    for item in items(group(&c, "list")) {
        m.add_kind("", item, true)?;
    }
    (m.kinds.len() >= 2).then_some(())
}

/// "Adult tickets cost $9, youth tickets cost $5 and senior tickets $6."
fn priced(m: &mut Model, s: &str) -> Option<()> {
    if !m.kinds.is_empty() {
        return None;
    }
    for (at, item) in items(s).into_iter().enumerate() {
        let i = re!(
            r"^(?:an? |the |each )?(?P<label>[a-z][a-z-]*) (?P<noun>[a-z][a-z-]*)",
            r"(?P<verb> costs?| weighs?| is| are| sells? for| goes? for| (?:is|are) priced at| (?:is|are) worth| scores?)?",
            r" (?P<v>\$?\d\S*(?: [a-z]+){0,2})$"
        )
        .captures(item)?;
        if !same_noun(group(&i, "noun"), &m.noun) || at == 0 && i.name("verb").is_none() {
            return None;
        }
        m.add_kind(group(&i, "label"), group(&i, "v"), false)?;
    }
    (m.kinds.len() >= 2).then_some(())
}

/// The value of everything together, in the unit the kinds are valued in.
fn worth(m: &mut Model, s: &str) -> Option<()> {
    let lead = re!(
        r"^(?:together|altogether|in total|in all|combined),? (?:the |they |all the |all )",
        r"(?:(?P<np>(?:[a-z][a-z-]* ){0,2}?[a-z][a-z-]*) )??(?P<verb>[a-z]+) (?:exactly |a total of )?",
        r"(?P<v>\$\d+(?:\.\d+)?|\d+(?:\.\d+)? ?[a-z]+)$"
    );
    let named = re!(
        r"^(?:the|their|its|total) (?:(?:total|combined|overall|full|whole|entire|gross|ticket|day's) )?",
        r"(?:takings|receipts|revenue|sales|income|proceeds|earnings|total|bill|cost|weight|load|mass|value|price",
        r"|score|sum|amount|collection|payment|turnover|haul)",
        r"(?: of (?:the |all the |all )?(?P<np>(?:[a-z][a-z-]* ){0,2}[a-z][a-z-]*))? ",
        r"(?:came to|comes to|come to|was|were|is|are|totalled|totaled|totals|total|amounted to|amounts to",
        r"|added up to|adds up to|add up to|equals|equalled|reached) (?:exactly |a total of )?",
        r"(?P<v>\$\d+(?:\.\d+)?|\d+(?:\.\d+)? ?[a-z]+)(?: in total| altogether| in all)?$"
    );
    let marked = re!(
        r"^(?P<subj>(?:[a-z][a-z'-]* ){1,5}?)(?P<m0>together |altogether )?(?P<verb>[a-z]+(?: in)?) ",
        r"(?P<m1>exactly |a total of )?(?P<v>\$\d+(?:\.\d+)?|\d+(?:\.\d+)? ?[a-z]+)",
        r"(?P<m2> in total| altogether| in all| together| combined)?$"
    );
    let c = if let Some(c) = lead.captures(s) {
        c
    } else if let Some(c) = named.captures(s) {
        c
    } else {
        // Without a word for "all of it" this could be a statement about one item.
        let c = marked.captures(s)?;
        if ["m0", "m1", "m2"].iter().all(|k| c.name(k).is_none()) {
            return None;
        }
        if !m.familiar(group(&c, "subj")) {
            return None;
        }
        c
    };
    let np = group(&c, "np");
    if !free(group(&c, "subj")) || !free(group(&c, "verb")) || !(np.is_empty() || m.is_noun(np)) {
        return None;
    }
    let (value, u) = amount(group(&c, "v"))?;
    if u != m.unit || m.worth.replace(value).is_some() {
        return None;
    }
    Some(())
}

/// "... at least one sack of each weight."
fn floor(m: &mut Model, s: &str) -> Option<()> {
    let c = re!(
        r"^(?:there (?:is|are|was|were) |(?P<subj>(?:[a-z][a-z'-]* ){1,5}?))?at least (?P<k>",
        cardinal!(),
        r") ",
        r"(?:(?P<np>(?:[a-z][a-z-]* ){0,2}[a-z][a-z-]*) )?of each ",
        r"(?:kind|type|sort|category|variety|class|size|grade|weight|price|value)",
        r"(?: (?P<tail>(?:[a-z][a-z'-]* ){0,5}[a-z][a-z'-]*))?$"
    )
    .captures(s)?;
    let np = group(&c, "np");
    if !m.familiar(group(&c, "subj"))
        || !m.plain(group(&c, "tail"))
        || !(np.is_empty() || m.is_noun(np))
    {
        return None;
    }
    let k = count(group(&c, "k"))?;
    m.floor.replace(k).is_none().then_some(())
}

fn relation(m: &mut Model, s: &str) -> Option<()> {
    let down = |dir: &str| !matches!(dir, "more" | "greater" | "higher" | "larger");
    if let Some(c) = re!(
        r"^the number of (?P<a>.+?) (?:is|was|are|were|equals|equalled) (?:exactly )?",
        r"(?:(?P<k>",
        cardinal!(),
        r") (?P<dir>more|greater|higher|larger|fewer|less|smaller|lower) than )?",
        r"(?P<eq>equal to |the same as )?",
        r"(?:(?P<m>twice|double|triple|thrice|half|(?:",
        cardinal!(),
        r") times|(?:a|one) third of|(?:a|one) quarter of) )?",
        r"(?:the number of|that of) (?P<b>.+)$"
    )
    .captures(s)
    {
        let (a, b) = (m.kind(group(&c, "a"))?, m.kind(group(&c, "b"))?);
        let factor = match c.name("m") {
            Some(f) => multiple(f.as_str())?,
            None => Q::int(1),
        };
        let add = match c.name("k") {
            Some(k) if down(group(&c, "dir")) => count(k.as_str())?.checked_neg()?,
            Some(k) => count(k.as_str())?,
            None => 0,
        };
        let stated = c.name("m").is_some() || c.name("k").is_some() || c.name("eq").is_some();
        if !stated && !s.contains(" equal") {
            return None;
        }
        return m.relate(a, b, factor, add, Op::Eq);
    }
    if let Some(c) = re!(
        r"^the number of (?P<a>.+?) exceed(?:s|ed) the number of (?P<b>.+?)(?: by (?P<k>",
        cardinal!(),
        r"))?$"
    )
    .captures(s)
    {
        let (a, b) = (m.kind(group(&c, "a"))?, m.kind(group(&c, "b"))?);
        return match c.name("k") {
            Some(k) => m.relate(a, b, Q::int(1), count(k.as_str())?, Op::Eq),
            None => m.relate(a, b, Q::int(1), 1, Op::Ge),
        };
    }
    if let Some(c) = re!(r"^(?:the )?(?P<a>.+?) outnumber(?:ed|s)? (?:the )?(?P<b>.+)$").captures(s)
    {
        let (a, b) = (m.kind(group(&c, "a"))?, m.kind(group(&c, "b"))?);
        return m.relate(a, b, Q::int(1), 1, Op::Ge);
    }
    // The remaining forms open with "there are" or with a subject and verb.
    let c = re!(
        r"^(?:there (?:are|were|is|was) |(?P<subj>(?:[a-z][a-z'-]* ){1,5}?))(?:",
        r"(?:exactly )?(?P<k>",
        cardinal!(),
        r") (?P<kdir>more|fewer|less) (?P<a1>.+?) than ",
        r"(?:(?P<m1>twice|double|triple|thrice|half|(?:",
        cardinal!(),
        r") times) (?:the number of )?)?(?P<b1>.+)",
        r"|(?P<dir>more|fewer|less) (?P<a2>.+?) than (?P<b2>.+)",
        r"|(?:exactly )?(?P<m>twice|double|triple|thrice|half|(?:",
        cardinal!(),
        r") times) as many (?P<a3>.+?) as (?P<b3>.+)",
        r"|(?P<least>at least )?(?:exactly )?(?:as many|the same number of) (?P<a4>.+?) as (?P<b4>.+)",
        r"|(?P<q>exactly|at least|at most|more than|fewer than|less than|no more than|no fewer than) ",
        r"(?P<n>",
        cardinal!(),
        r") (?P<a5>.+)",
        r"|(?P<n6>\d+) (?P<a6>.+)",
        r")$"
    )
    .captures(s)?;
    if !m.familiar(group(&c, "subj")) {
        return None;
    }
    if c.name("a1").is_some() {
        let (a, b) = (m.kind(group(&c, "a1"))?, m.kind(group(&c, "b1"))?);
        let k = count(group(&c, "k"))?;
        let k = if down(group(&c, "kdir")) { -k } else { k };
        let factor = match c.name("m1") {
            Some(f) => multiple(f.as_str())?,
            None => Q::int(1),
        };
        return m.relate(a, b, factor, k, Op::Eq);
    }
    if c.name("a2").is_some() {
        let (a, b) = (m.kind(group(&c, "a2"))?, m.kind(group(&c, "b2"))?);
        return if down(group(&c, "dir")) {
            m.relate(b, a, Q::int(1), 1, Op::Ge)
        } else {
            m.relate(a, b, Q::int(1), 1, Op::Ge)
        };
    }
    if c.name("a3").is_some() {
        let (a, b) = (m.kind(group(&c, "a3"))?, m.kind(group(&c, "b3"))?);
        return m.relate(a, b, multiple(group(&c, "m"))?, 0, Op::Eq);
    }
    if c.name("a4").is_some() {
        let (a, b) = (m.kind(group(&c, "a4"))?, m.kind(group(&c, "b4"))?);
        let op = if c.name("least").is_some() {
            Op::Ge
        } else {
            Op::Eq
        };
        return m.relate(a, b, Q::int(1), 0, op);
    }
    if c.name("a5").is_some() {
        let a = m.kind(group(&c, "a5"))?;
        let n = count(group(&c, "n"))?;
        return match group(&c, "q") {
            "exactly" => m.bound(a, 1, Op::Eq, n),
            "at least" | "no fewer than" => m.bound(a, 1, Op::Ge, n),
            "more than" => m.bound(a, 1, Op::Ge, n + 1),
            "at most" | "no more than" => m.bound(a, -1, Op::Ge, -n),
            _ => m.bound(a, -1, Op::Ge, 1 - n),
        };
    }
    let a = m.kind(group(&c, "a6"))?;
    m.bound(a, 1, Op::Eq, count(group(&c, "n6"))?)
}

pub(super) fn solve(p: &Problem) -> Option<String> {
    let mut m = Model::default();
    // The statement of the kinds' values may come before the opening count.
    let mut facts = p.facts.clone();
    if facts
        .first()
        .is_some_and(|s| s.starts_with("each ") || s.starts_with("every "))
        && facts.len() > 1
    {
        facts.swap(0, 1);
    }
    let (first, rest) = facts.split_first()?;
    opening(&mut m, first)?;
    // One statement may define the kinds; all others refer to them.
    let mut pending = Vec::new();
    for &s in rest {
        if !m.kinds.is_empty() {
            pending.push(s);
            continue;
        }
        // A reading that fails part-way must not leave kinds behind.
        let mut defines = |read: fn(&mut Model, &str) -> Option<()>, text: &str| {
            let read = read(&mut m, text).is_some();
            if !read {
                m.kinds.clear();
            }
            read
        };
        if defines(valued, s) || defines(priced, s) {
            continue;
        }
        match s.split_once(", and ") {
            Some((head, tail)) if defines(valued, head) => pending.push(tail),
            _ => pending.push(s),
        }
    }
    let counted = i128::try_from(m.kinds.len()).ok();
    if m.kinds.len() < 2
        || m.kind(&m.phrase).is_some()
        || m.stated.is_some_and(|k| Some(k) != counted)
    {
        return None;
    }
    for s in pending {
        let clause = |m: &mut Model, s: &str| {
            worth(m, s)
                .or_else(|| floor(m, s))
                .or_else(|| relation(m, s))
        };
        let before = (m.rules.len(), m.worth, m.floor);
        if clause(&mut m, s).is_none() {
            // A failed attempt must leave nothing behind before retrying in parts.
            if (m.rules.len(), m.worth, m.floor) != before {
                return None;
            }
            let (head, tail) = s.split_once(", and ").or_else(|| s.split_once("; "))?;
            clause(&mut m, head)?;
            clause(&mut m, tail)?;
        }
    }
    let n = m.kinds.len();
    let mut rules = std::mem::take(&mut m.rules);
    if let Some(total) = m.total {
        rules.push(Rule {
            coef: vec![1; n],
            op: Op::Eq,
            rhs: total,
        });
    }
    if let Some(worth) = m.worth {
        // Clear decimals so that prices in cents stay whole.
        let mut scale = 1_i128;
        for d in m.kinds.iter().map(|k| k.value.d).chain([worth.d]) {
            scale = scale.checked_mul(d / gcd(scale, d))?;
        }
        let whole = |q: Q| q.n.checked_mul(scale / q.d);
        rules.push(Rule {
            coef: m
                .kinds
                .iter()
                .map(|k| whole(k.value))
                .collect::<Option<_>>()?,
            op: Op::Eq,
            rhs: whole(worth)?,
        });
    }
    if let Some(least) = m.floor {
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
    let answer = search(n, &rules)?;

    if let Some(c) = re!(
        r"^how many (?:(?P<np>(?:[a-z][a-z-]* ){0,2}[a-z][a-z-]*) )?of each ",
        r"(?:kind|type|sort|category|variety|class|size|grade|weight|price|value)",
        r"(?: of (?P<np2>(?:[a-z][a-z-]* ){0,2}[a-z][a-z-]*))? (?:were|was|are|is|did|does|do|have|has|had) ",
        r"(?P<tail>(?:[a-z][a-z'-]* ){0,7}[a-z][a-z'-]*)$"
    )
    .captures(p.ask)
    {
        let nouns = [group(&c, "np"), group(&c, "np2")];
        if !m.plain(group(&c, "tail")) || nouns.iter().any(|np| !(np.is_empty() || m.is_noun(np))) {
            return None;
        }
        let Form::Json(keys) = &p.form else {
            return None;
        };
        if keys.len() != n {
            return None;
        }
        let mut object = serde_json::Map::new();
        for key in keys {
            let i = m.kind(&key.to_ascii_lowercase())?;
            let value = i64::try_from(*answer.get(i)?).ok()?;
            if object.insert(key.clone(), value.into()).is_some() {
                return None;
            }
        }
        return serde_json::to_string(&object).ok();
    }
    let c = re!(
        r"^how many (?P<a>.+?) (?:were|was|are|is|did|does|do|have|has|had) ",
        r"(?P<tail>(?:[a-z][a-z'-]* ){0,7}[a-z][a-z'-]*)$"
    )
    .captures(p.ask)?;
    if !m.plain(group(&c, "tail")) {
        return None;
    }
    let i = m.kind(group(&c, "a"))?;
    render(Q::int(*answer.get(i)?), &p.form)
}
