//! A container of a two-part mixture from which some is drawn off and other
//! liquid added, step by step. The volume and the amount of the tracked
//! ingredient are kept as exact fractions.
use super::*;

macro_rules! number {
    () => {
        r"\d+(?:\.\d+)?"
    };
}
macro_rules! removed {
    () => {
        r"(?:drawn off|removed|drained off|drained|taken out|poured out|poured off|poured away|siphoned off|tipped out|scooped out|ladled out|discarded|run off)"
    };
}
macro_rules! when {
    () => {
        r"(?: now| at the end| in the end| afterwards| after (?:this|that|both steps|these steps|the second step|the last step))?"
    };
}

struct Tank {
    container: Vec<String>,
    liquid: Vec<String>,
    unit: String,
    /// The tracked ingredient and, if named, what the rest is.
    part: String,
    rest: String,
    volume: Q,
    amount: Q,
    /// How many steps have changed the contents, and whether one was "finally".
    changes: usize,
    closed: bool,
}

impl Tank {
    /// "a vat holds 40 litres of a drink that is 15% syrup by volume, the rest water"
    fn open(s: &str) -> Option<Tank> {
        let c = re!(
            r"^(?P<cont>(?:a|an|the) (?:[a-z][a-z-]* )?[a-z][a-z-]*) ",
            r"(?:initially |at first )?(?:holds|contains|has|is filled with|starts with|is holding) ",
            r"(?P<v>",
            number!(),
            r") (?P<u>[a-z]+) of (?:a |an )?(?:(?P<liq>(?:[a-z][a-z-]* )?[a-z][a-z-]*) (?:that|which) is ",
            r"(?P<p>",
            number!(),
            r") ?(?:%|percent) (?P<part>[a-z][a-z-]*)|(?P<p2>",
            number!(),
            r") ?(?:%|percent) (?P<part2>[a-z][a-z-]*) (?P<liq2>[a-z][a-z-]*))(?: by (?:volume|weight|mass))?",
            r"(?:,? (?:and )?(?:with )?the rest (?:being |is |of it )?(?:plain |pure )?(?P<rest>[a-z][a-z-]*))?$"
        )
        .captures(s)?;
        let volume = Q::parse(group(&c, "v"))?;
        let share =
            Q::parse(&format!("{}{}", group(&c, "p"), group(&c, "p2")))?.div(Q::int(100))?;
        let part = format!("{}{}", group(&c, "part"), group(&c, "part2"));
        let liquid = format!("{}{}", group(&c, "liq"), group(&c, "liq2"));
        let (part, rest) = (part.as_str(), group(&c, "rest"));
        let plain = free(group(&c, "cont")) && free(&liquid) && free(part) && free(rest);
        if !volume.positive() || share.n > share.d || part == rest || !plain {
            return None;
        }
        Some(Tank {
            container: group(&c, "cont")
                .split(' ')
                .skip(1)
                .map(str::to_string)
                .collect(),
            liquid: liquid.split(' ').map(str::to_string).collect(),
            unit: unit(group(&c, "u")),
            part: part.to_string(),
            rest: rest.to_string(),
            volume,
            amount: volume.mul(share)?,
            changes: 0,
            closed: false,
        })
    }

    /// True when the word names everything that is not the tracked part.
    fn is_rest(&self, word: &str) -> bool {
        word != self.part && (word == self.rest || self.rest.is_empty() && word == "water")
    }

    /// The share of the tracked ingredient in a liquid that is added.
    fn share(&self, mix: &str) -> Option<Q> {
        if let Some(c) = re!(
            r"^(?:a |an |the |the same |more of the )?(?:(?P<liq>(?:[a-z][a-z-]* )?[a-z][a-z-]*) (?:that|which) is (?P<p>",
            number!(),
            r") ?(?:%|percent) (?P<part>[a-z][a-z-]*)|(?P<p2>",
            number!(),
            r") ?(?:%|percent) (?P<part2>[a-z][a-z-]*) (?P<liq2>[a-z][a-z-]*))(?: by (?:volume|weight|mass))?$"
        )
        .captures(mix)
        {
            let share = Q::parse(&format!("{}{}", group(&c, "p"), group(&c, "p2")))?.div(Q::int(100))?;
            let part = format!("{}{}", group(&c, "part"), group(&c, "part2"));
            let plain = free(group(&c, "liq")) && free(group(&c, "liq2"));
            return (part == self.part && share.n <= share.d && plain).then_some(share);
        }
        let c =
            re!(r"^(?:plain |pure |clean |fresh |clear |neat |undiluted )?(?P<w>[a-z][a-z-]*)$")
                .captures(mix)?;
        let word = group(&c, "w");
        if word == self.part {
            Some(Q::int(1))
        } else if self.is_rest(word) {
            Some(Q::ZERO)
        } else {
            None
        }
    }

    fn quantity(&self, value: &str, measure: &str) -> Option<Q> {
        let q = Q::parse(value)?;
        (q.positive() && unit(measure) == self.unit).then_some(q)
    }

    /// Take some of the well-mixed contents away.
    fn draw(&mut self, taken: Q) -> Option<()> {
        let left = self.volume.sub(taken)?;
        if left.n < 0 {
            return None;
        }
        self.amount = self.amount.mul(left)?.div(self.volume)?;
        self.volume = left;
        Some(())
    }

    fn pour(&mut self, added: Q, share: Q) -> Option<()> {
        self.amount = self.amount.add(added.mul(share)?)?;
        self.volume = self.volume.add(added)?;
        Some(())
    }

    fn step(&mut self, s: &str) -> Option<()> {
        // Steps are applied as written, so "first" and "finally" must agree
        // with where the step stands in the text.
        let lead = re!(
            r"^(?:(?P<first>first)|(?P<last>finally|lastly)|then|next|after that|afterwards|later|second|secondly|and then),? "
        )
        .captures(s);
        let s = match &lead {
            Some(c) => s.get(c.get(0)?.end()..)?,
            None => s,
        };
        if !self.apply(s)? {
            return Some(());
        }
        // Nothing may follow a step marked as the last one.
        if self.closed {
            return None;
        }
        if let Some(c) = &lead {
            if c.name("first").is_some() != (self.changes == 0) {
                return None;
            }
            self.closed = c.name("last").is_some();
        }
        self.changes += 1;
        Some(())
    }

    /// Carry out one clause; `false` when it only stirs.
    fn apply(&mut self, s: &str) -> Option<bool> {
        if let Some(c) = re!(
            r"^(?P<x>",
            number!(),
            r") (?P<u>[a-z]+)(?: of (?:the |its )?(?:mixture|contents|liquid|solution))? (?:are|is|were|was) (?:then )?",
            removed!(),
            r"(?: and (?:replaced|topped up|refilled) (?:with|by) ",
            r"(?:(?P<y>",
            number!(),
            r") (?P<u2>[a-z]+) of |(?:the same|an equal) (?:amount|volume|quantity) of )?(?P<mix>.+))?$"
        )
        .captures(s)
        {
            let taken = self.quantity(group(&c, "x"), group(&c, "u"))?;
            let Some(mix) = c.name("mix") else {
                return self.draw(taken).map(|()| true);
            };
            let share = self.share(mix.as_str())?;
            let added = match c.name("y") {
                Some(y) => self.quantity(y.as_str(), group(&c, "u2"))?,
                None => taken,
            };
            self.draw(taken)?;
            return self.pour(added, share).map(|()| true);
        }
        // The same steps told with someone doing them.
        if let Some(c) = re!(
            r"^(?P<who>someone|(?:a|an|the) (?:[a-z][a-z-]* )?[a-z][a-z-]*) (?:then )?(?:",
            r"(?:draws off|removes|drains off|drains|takes out|pours out|pours off|pours away|siphons off|tips out",
            r"|scoops out|ladles out|discards) (?P<x>",
            number!(),
            r") (?P<u>[a-z]+)(?: of (?:the |its )?(?:mixture|contents|liquid|solution))?",
            r"(?: and (?:replaces|tops up|refills) (?:it|them|this|that) (?:with|by) ",
            r"(?:(?P<y>",
            number!(),
            r") (?P<u2>[a-z]+) of |(?:the same|an equal) (?:amount|volume|quantity) of )?(?P<mix>.+))?",
            r"|(?:adds|pours in|stirs in|mixes in|tips in) (?P<y2>",
            number!(),
            r") (?P<u3>[a-z]+) of (?P<mix2>.+))$"
        )
        .captures(s)
        {
            if !free(group(&c, "who")) {
                return None;
            }
            if let Some(mix) = c.name("mix2") {
                let added = self.quantity(group(&c, "y2"), group(&c, "u3"))?;
                let share = self.share(mix.as_str())?;
                return self.pour(added, share).map(|()| true);
            }
            let taken = self.quantity(group(&c, "x"), group(&c, "u"))?;
            let Some(mix) = c.name("mix") else {
                return self.draw(taken).map(|()| true);
            };
            let share = self.share(mix.as_str())?;
            let added = match c.name("y") {
                Some(y) => self.quantity(y.as_str(), group(&c, "u2"))?,
                None => taken,
            };
            self.draw(taken)?;
            return self.pour(added, share).map(|()| true);
        }
        if let Some(c) = re!(
            r"^(?P<y>",
            number!(),
            r") (?P<u>[a-z]+) of (?P<mix>.+?) (?:are|is|were|was) (?:then )?",
            r"(?:added|poured in|stirred in|mixed in|tipped in|put in)$"
        )
        .captures(s)
        {
            let added = self.quantity(group(&c, "y"), group(&c, "u"))?;
            let share = self.share(group(&c, "mix"))?;
            return self.pour(added, share).map(|()| true);
        }
        // Stirring changes nothing: every draw already assumes an even mixture.
        let c = re!(
            r"^(?:it|(?:the|its) (?P<what>(?:[a-z][a-z-]* )?[a-z][a-z-]*)) (?:is|are|was|were) (?:then )?",
            r"(?:stirred|mixed|shaken|blended)(?: again)?(?: thoroughly| well| completely| evenly| fully)?$"
        )
        .captures(s)?;
        self.about(group(&c, "what")).then_some(false)
    }

    /// True when a phrase can only mean what is in the container.
    fn about(&self, phrase: &str) -> bool {
        phrase.split_whitespace().all(|w| {
            let w = w.trim_end_matches("'s").to_string();
            matches!(
                w.as_str(),
                "the" | "its" | "of" | "in" | "contents" | "mixture" | "liquid"
            ) || self.container.contains(&w)
                || self.liquid.contains(&w)
        })
    }
}

pub(super) fn solve(p: &Problem) -> Option<String> {
    let (first, rest) = p.facts.split_first()?;
    let mut tank = Tank::open(first)?;
    for fact in rest {
        for clause in fact.split(", and ") {
            tank.step(clause)?;
        }
    }
    if !tank.volume.positive() {
        return None;
    }
    let c = re!(
        r"^(?:what (?:percentage|percent|per cent) of (?P<ref>[a-z' ]+?) is (?P<what>[a-z][a-z-]*)",
        r"|what is the percentage of (?P<what2>[a-z][a-z-]*) in (?P<ref2>[a-z' ]+?)",
        r"|how many (?P<u>[a-z]+) of (?P<what3>[a-z][a-z-]*) (?:are|is) (?:there )?(?:in (?P<ref3>[a-z' ]+?))?)",
        when!(),
        "$"
    )
    .captures(p.ask)?;
    let about = format!(
        "{}{}{}",
        group(&c, "ref"),
        group(&c, "ref2"),
        group(&c, "ref3")
    );
    let what = format!(
        "{}{}{}",
        group(&c, "what"),
        group(&c, "what2"),
        group(&c, "what3")
    );
    if !tank.about(&about) {
        return None;
    }
    let amount = if what == tank.part {
        tank.amount
    } else if tank.is_rest(&what) {
        tank.volume.sub(tank.amount)?
    } else {
        return None;
    };
    match c.name("u") {
        Some(u) if unit(u.as_str()) == tank.unit => render(amount, &p.form),
        Some(_) => None,
        None => render(amount.mul(Q::int(100))?.div(tank.volume)?, &p.form),
    }
}
