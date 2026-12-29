//! Several stocks held in one ratio, changed by stated amounts and then held
//! in another ratio. The two ratios and the changes fix the actual amounts.
use super::*;

macro_rules! stock {
    () => {
        r"(?:stocks|stock|supplies|supply|amounts|quantities|holdings|reserves|stores|levels|weights|volumes|numbers|piles)"
    };
}
macro_rules! ratio {
    () => {
        r"\d+(?:\.\d+)?(?: ?(?::|to) ?\d+(?:\.\d+)?)+"
    };
}
macro_rules! names {
    () => {
        r"[a-z][a-z-]*(?: [a-z][a-z-]*)?(?:(?:, and |, | and )[a-z][a-z-]*(?: [a-z][a-z-]*)?)+"
    };
}

#[derive(Default)]
struct Stocks {
    owner: Vec<String>,
    items: Vec<String>,
    before: Vec<Q>,
    /// Signed change of each stock, in `unit`.
    change: Vec<Q>,
    after: Vec<Q>,
    unit: String,
}

fn parts(text: &str) -> Option<Vec<Q>> {
    re!(r" ?(?::|to) ?")
        .split(text)
        .map(|n| Q::parse(n).filter(|q| q.positive()))
        .collect()
}

fn who(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter(|w| !matches!(*w, "a" | "an" | "the"))
        .map(|w| w.trim_end_matches("'s").to_string())
        .collect()
}

impl Stocks {
    fn index(&self, name: &str) -> Option<usize> {
        self.items.iter().position(|item| item == name)
    }

    /// "a bakery's stocks of flour, sugar and butter are in the ratio 9 : 4 : 2 by weight"
    fn open(&mut self, s: &str) -> Option<()> {
        let c = re!(
            r"^(?:(?P<owner>(?:a|an|the) (?:[a-z][a-z-]* )?[a-z][a-z-]*'s) ",
            stock!(),
            r" of (?P<items>",
            names!(),
            r") (?:are|were|stand) in the ratio",
            r"|(?P<owner2>(?:a|an|the) (?:[a-z][a-z-]* )?[a-z][a-z-]*) (?:has|holds|keeps|stocks|stores|owns) (?P<items2>",
            names!(),
            r") in the ratio) (?P<ratio>",
            ratio!(),
            r")(?: by (?:weight|volume|mass|number|count))?(?:,? respectively)?$"
        )
        .captures(s)?;
        let owner = format!("{}{}", group(&c, "owner"), group(&c, "owner2"));
        let list = format!("{}{}", group(&c, "items"), group(&c, "items2"));
        self.owner = who(&owner);
        self.items = items(&list).into_iter().map(str::to_string).collect();
        self.before = parts(group(&c, "ratio"))?;
        let n = self.items.len();
        let distinct = (0..n).all(|i| {
            self.items
                .iter()
                .skip(i + 1)
                .all(|x| Some(x) != self.items.get(i))
        });
        if !(2..=6).contains(&n)
            || self.before.len() != n
            || !distinct
            || !free(&list)
            || !free(&owner)
        {
            return None;
        }
        self.change = vec![Q::ZERO; n];
        Some(())
    }

    /// "30 kg of flour and 10 kg of sugar have been used up and 5 kg of butter has been delivered"
    fn changes(&mut self, text: &str) -> Option<()> {
        let mut rest = text;
        let mut waiting: Vec<(usize, Q)> = Vec::new();
        let mut seen = vec![false; self.items.len()];
        while !rest.is_empty() {
            let c = re!(
                r"^(?P<n>\d+(?:\.\d+)?) (?P<u>[a-z]+) of (?P<item>[a-z][a-z-]*(?: [a-z][a-z-]*)??)",
                r"(?: (?:have|has|had|are|is|were|was)(?: been)? (?:",
                r"(?P<down>used up|used|sold|consumed|removed|taken out|taken away|eaten|spent|lost|shipped out",
                r"|sent out|given away|thrown away|thrown out|discarded|withdrawn|sold off)",
                r"|(?P<up>delivered|added|bought|received|restocked|purchased|brought in|put in|supplied|donated|acquired)))?",
                r"(?:, and |, | and |$)"
            )
            .captures(rest)?;
            let i = self.index(group(&c, "item"))?;
            let measure = unit(group(&c, "u"));
            if self.unit.is_empty() {
                self.unit = measure.clone();
            }
            if self.unit != measure || std::mem::replace(seen.get_mut(i)?, true) {
                return None;
            }
            waiting.push((i, Q::parse(group(&c, "n"))?));
            // A verb closes the group of amounts listed before it.
            if c.name("down").is_some() || c.name("up").is_some() {
                for (i, amount) in waiting.drain(..) {
                    let slot = self.change.get_mut(i)?;
                    *slot = if c.name("up").is_some() {
                        slot.add(amount)?
                    } else {
                        slot.sub(amount)?
                    };
                }
            }
            rest = rest.get(c.get(0)?.end()..)?;
        }
        waiting.is_empty().then_some(())
    }

    /// Changes told either way; a failed reading must leave nothing behind.
    fn moves(&mut self, text: &str) -> Option<()> {
        let before = self.change.clone();
        if self.changes(text).is_some() {
            return Some(());
        }
        (self.change == before).then_some(())?;
        self.acts(text)
    }

    /// "the bakery uses 30 kg of flour and 10 kg of sugar and receives 5 kg of butter"
    fn acts(&mut self, text: &str) -> Option<()> {
        let c = re!(r"^(?P<who>it|they|(?:a|an|the) (?:[a-z][a-z-]* )??[a-z][a-z-]*) (?:then |later |next )?(?P<rest>.+)$")
            .captures(text)?;
        let actor = group(&c, "who");
        if !(matches!(actor, "it" | "they") || who(actor) == self.owner) {
            return None;
        }
        let mut rest = group(&c, "rest");
        let mut sign = None;
        let mut seen = vec![false; self.items.len()];
        while !rest.is_empty() {
            let c = re!(
                r"^(?:(?:(?P<down>uses up|uses|sells off|sells|consumes|removes|takes out|eats|spends|loses|ships out",
                r"|sends out|gives away|throws away|throws out|discards|withdraws)",
                r"|(?P<up>takes delivery of|adds|buys|receives|restocks with|purchases|brings in|puts in|acquires|is given)) )?",
                r"(?P<n>\d+(?:\.\d+)?) (?P<u>[a-z]+) of (?P<item>[a-z][a-z-]*(?: [a-z][a-z-]*)??)(?:, and |, | and |$)"
            )
            .captures(rest)?;
            if c.name("down").is_some() {
                sign = Some(false);
            } else if c.name("up").is_some() {
                sign = Some(true);
            }
            let i = self.index(group(&c, "item"))?;
            let measure = unit(group(&c, "u"));
            if self.unit.is_empty() {
                self.unit = measure.clone();
            }
            if self.unit != measure || std::mem::replace(seen.get_mut(i)?, true) {
                return None;
            }
            let amount = Q::parse(group(&c, "n"))?;
            let slot = self.change.get_mut(i)?;
            *slot = if sign? {
                slot.add(amount)?
            } else {
                slot.sub(amount)?
            };
            rest = rest.get(c.get(0)?.end()..)?;
        }
        Some(())
    }

    /// "the stocks of flour, sugar and butter are [now] in the ratio 12 : 6 : 5"
    fn close(&mut self, s: &str) -> Option<()> {
        let c = re!(
            r"^(?:(?:the|its|their) ",
            stock!(),
            r" of (?P<items>",
            names!(),
            r") (?:are|were|stand) (?:now |then )?in the ratio",
            r"|the ratio (?:of (?P<items2>[a-z][a-z-]*(?: [a-z][a-z-]*)?(?: to [a-z][a-z-]*(?: [a-z][a-z-]*)?)+) )?",
            r"(?:becomes|is now|is then|is|changes to|has become)|they are (?:now )?in the ratio) (?P<ratio>",
            ratio!(),
            r")(?: by (?:weight|volume|mass|number|count))?(?:,? respectively)?$"
        )
        .captures(s)?;
        let given = parts(group(&c, "ratio"))?;
        if given.len() != self.items.len() || !self.after.is_empty() {
            return None;
        }
        // The stocks may be listed again in a different order.
        let order: Vec<usize> = match (c.name("items"), c.name("items2")) {
            (Some(list), _) => items(list.as_str())
                .into_iter()
                .map(|name| self.index(name))
                .collect::<Option<_>>()?,
            (None, Some(list)) => list
                .as_str()
                .split(" to ")
                .map(|name| self.index(name))
                .collect::<Option<_>>()?,
            (None, None) => (0..given.len()).collect(),
        };
        let mut after = vec![None; given.len()];
        for (&i, part) in order.iter().zip(given) {
            if after.get_mut(i)?.replace(part).is_some() {
                return None;
            }
        }
        self.after = after.into_iter().collect::<Option<_>>()?;
        Some(())
    }

    /// The amounts before and after, when the statements pin them down.
    fn amounts(&self) -> Option<(Vec<Q>, Vec<Q>)> {
        // before[i] * t + change[i] = after[i] * u, for every stock i.
        let n = self.items.len();
        let mut scales = None;
        'pairs: for i in 0..n {
            for j in i + 1..n {
                let (a, b, e) = (
                    *self.before.get(i)?,
                    *self.after.get(i)?,
                    *self.change.get(i)?,
                );
                let (c, d, f) = (
                    *self.before.get(j)?,
                    *self.after.get(j)?,
                    *self.change.get(j)?,
                );
                let det = c.mul(b)?.sub(a.mul(d)?)?;
                if det.n != 0 {
                    let t = e.mul(d)?.sub(f.mul(b)?)?.div(det)?;
                    let u = c.mul(e)?.sub(a.mul(f)?)?.div(det)?;
                    scales = Some((t, u));
                    break 'pairs;
                }
            }
        }
        let (t, u) = scales?;
        if !t.positive() || !u.positive() {
            return None;
        }
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for i in 0..n {
            let start = self.before.get(i)?.mul(t)?;
            let end = self.after.get(i)?.mul(u)?;
            if start.add(*self.change.get(i)?)? != end {
                return None;
            }
            before.push(start);
            after.push(end);
        }
        Some((before, after))
    }
}

pub(super) fn solve(p: &Problem) -> Option<String> {
    let (first, rest) = p.facts.split_first()?;
    let mut stocks = Stocks::default();
    stocks.open(first)?;
    for &fact in rest {
        if let Some(c) =
            re!(r"^(?:after|once|when) (?P<changes>.+?), (?P<then>(?:the|its|their|they) .+)$")
                .captures(fact)
        {
            stocks.moves(group(&c, "changes"))?;
            stocks.close(group(&c, "then"))?;
            continue;
        }
        let fact = re!(r"^(?:then|later|next|now|afterwards|after this|after that),? ")
            .find(fact)
            .and_then(|m| fact.get(m.end()..))
            .unwrap_or(fact);
        if stocks.close(fact).is_none() {
            stocks.moves(fact)?;
        }
    }
    if stocks.after.is_empty() {
        return None;
    }
    let (before, after) = stocks.amounts()?;
    let c = re!(
        r"^how many (?P<u>[a-z]+) of (?:(?P<group>(?:these|those|the|all) (?:(?P<k>[a-z]+|\d+) )?[a-z]+)|(?P<item>[a-z][a-z-]*(?: [a-z][a-z-]*)?)) ",
        r"(?:(?:did|does) (?P<owner>(?:a|an|the) (?:[a-z][a-z-]* )?[a-z][a-z-]*|it|they) have|were there|are there|was there|is there)",
        r"(?: altogether| in total| in all| combined)? ",
        r"(?:(?P<start>at the start|at first|initially|originally|to begin with|at the beginning|at the outset)",
        r"|(?P<end>now|at the end|afterwards|in the end|after (?:the|these) changes))",
        r"(?: altogether| in total| in all| combined)?$"
    )
    .captures(p.ask)?;
    let owner = group(&c, "owner");
    if unit(group(&c, "u")) != stocks.unit
        || !(matches!(owner, "" | "it" | "they") || who(owner) == stocks.owner)
    {
        return None;
    }
    let amounts = if c.name("start").is_some() {
        before
    } else {
        after
    };
    if let Some(item) = c.name("item") {
        return render(*amounts.get(stocks.index(item.as_str())?)?, &p.form);
    }
    if c.name("k")
        .is_some_and(|k| count(k.as_str()) != i128::try_from(amounts.len()).ok())
    {
        return None;
    }
    let total = amounts.iter().try_fold(Q::ZERO, |sum, &q| sum.add(q))?;
    render(total, &p.form)
}
