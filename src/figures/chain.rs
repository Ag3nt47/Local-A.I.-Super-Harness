//! A price carried through successive percentage changes. Each change must
//! act on the price the previous one produced; the known final amount is
//! then worked back to the price that is asked for.
use super::*;

/// Words for an article-led phrase such as "a club member".
macro_rules! phrase {
    () => {
        r"(?:a|an|the) (?:[a-z][a-z'-]* ){0,2}?[a-z][a-z'-]*"
    };
}
macro_rules! percent {
    () => {
        r"(?P<p>\d+(?:\.\d+)?) ?(?:%|percent|per cent)"
    };
}
/// A mention of the price a change acts on.
macro_rules! refer {
    () => {
        r"(?P<ref>(?:the|this|that|its) (?:(?P<q>[a-z][a-z'-]*) )?price|it)"
    };
}
macro_rules! money {
    () => {
        r"(?P<amt>\$\d+(?:\.\d+)?|\d+(?:\.\d+)? [a-z]+)"
    };
}

#[derive(Default)]
struct Chain {
    /// Words that may name each successive price; the first is the base.
    names: Vec<Vec<String>>,
    /// Whether the price at that position was given a name outright.
    explicit: Vec<bool>,
    /// `factors[i]` turns price `i` into price `i + 1`.
    factors: Vec<Q>,
    /// Who the base price was paid by, when it is described that way.
    buyer: Option<Vec<String>>,
    item: Vec<String>,
    /// The one person the personal discounts apply to.
    payer: Option<Vec<String>>,
    paid: Option<(Q, String)>,
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter(|w| !matches!(*w, "a" | "an" | "the" | "its"))
        .map(|w| singular(w.trim_end_matches("'s")))
        .collect()
}

fn factor(p: &str, up: bool) -> Option<Q> {
    let p = Q::parse(p)?;
    if !p.positive() || p.n > p.d.checked_mul(if up { 1000 } else { 99 })? {
        return None;
    }
    let hundred = Q::int(100);
    let part = if up { hundred.add(p) } else { hundred.sub(p) }?;
    part.div(hundred)
}

impl Chain {
    /// True when a qualifier ("sale" in "the sale price") names the latest
    /// price and no earlier one.
    fn current(&self, qualifier: &str) -> bool {
        let q = singular(qualifier.trim_end_matches("'s"));
        if q.is_empty() || matches!(q.as_str(), "new" | "resulting" | "current" | "latest") {
            return true;
        }
        let Some((last, earlier)) = self.names.split_last() else {
            return false;
        };
        last.contains(&q) && !earlier.iter().any(|names| names.contains(&q))
    }

    fn push(&mut self, names: Vec<String>, explicit: bool, factor: Q) {
        self.names.push(names);
        self.explicit.push(explicit);
        self.factors.push(factor);
    }

    /// The first statement: a price set a percentage away from the base.
    fn define(&mut self, s: &str) -> Option<()> {
        let c = re!(
            r"^(?P<actor>",
            phrase!(),
            r") (?:(?:sets|set|fixes|fixed|puts|put|prices|priced|marks|marked) the (?P<name>[a-z][a-z'-]*) price ",
            r"(?:of|for|on) (?P<item>",
            phrase!(),
            r") (?:at |to be |to )?",
            percent!(),
            r" (?P<dir>above|over|higher than|more than|below|under|lower than|less than)",
            r"|(?:marks|marked) (?P<item2>",
            phrase!(),
            r") up (?:by )?(?P<p2>\d+(?:\.\d+)?) ?(?:%|percent|per cent) (?:over|above|on|from)",
            r"|(?P<verb>prices|priced|lists|listed|tags|tagged|marks|marked|offers|offered) (?P<item3>",
            phrase!(),
            r") (?:at |for )?(?P<p3>\d+(?:\.\d+)?) ?(?:%|percent|per cent) ",
            r"(?P<dir3>above|over|higher than|more than|below|under|lower than|less than)",
            r") (?P<base>.+)$"
        )
        .captures(s)?;
        if !free(group(&c, "actor")) {
            return None;
        }
        let actor = words(group(&c, "actor"));
        let item = format!(
            "{}{}{}",
            group(&c, "item"),
            group(&c, "item2"),
            group(&c, "item3")
        );
        let base = group(&c, "base");
        if !free(&item) {
            return None;
        }
        let b = re!(
            r"^(?:what (?P<who>it|they|he|she|",
            phrase!(),
            r") (?:paid|pays|had paid|originally paid)(?: for (?P<what>it|them|",
            phrase!(),
            r"))?|(?:the|its) (?P<name>[a-z][a-z'-]*) price|(?P<cost>(?:its |the )?cost(?: price)?))$"
        )
        .captures(base)?;
        let mut base_names = Vec::new();
        let mut named = false;
        if let Some(who) = b.name("who") {
            let who = words(who.as_str());
            let pronoun = matches!(
                who.first().map(String::as_str),
                Some("it" | "they" | "he" | "she")
            );
            if !pronoun && who != actor {
                return None;
            }
            let what = group(&b, "what");
            if !(matches!(what, "" | "it" | "them") || words(what) == words(&item)) {
                return None;
            }
            self.buyer = Some(actor);
        } else if let Some(name) = b.name("name") {
            base_names.push(singular(name.as_str()));
            named = true;
        } else {
            base_names.push("cost".to_string());
            named = true;
        }
        let dir = format!("{}{}", group(&c, "dir"), group(&c, "dir3"));
        let up = matches!(
            dir.as_str(),
            "above" | "over" | "higher than" | "more than" | ""
        );
        let percent = format!("{}{}{}", group(&c, "p"), group(&c, "p2"), group(&c, "p3"));
        let rate = factor(&percent, up)?;
        // A price set without a name can still be called by the verb that set it.
        let (name, explicit) = match (c.name("name"), group(&c, "verb")) {
            (Some(name), _) => (vec![singular(name.as_str())], true),
            (None, "lists" | "listed") => (vec!["list".to_string(), "listed".to_string()], false),
            (None, "tags" | "tagged") => (vec!["tag".to_string(), "tagged".to_string()], false),
            (None, "prices" | "priced" | "offers" | "offered") => (Vec::new(), false),
            (None, _) => (vec!["marked".to_string()], false),
        };
        if name.iter().any(|n| base_names.contains(n)) {
            return None;
        }
        self.item = words(&item);
        self.names.push(base_names);
        self.explicit.push(named);
        self.push(name, explicit, rate);
        Some(())
    }

    /// One later change, with the words of any "in a sale" lead-in.
    fn change(&mut self, s: &str, context: &[String]) -> Option<()> {
        let mut names = context.to_vec();
        if let Some(c) = re!(
            "^",
            refer!(),
            r" (?:is|was|gets|got) (?:then |next |later |further |also )?",
            r"(?P<verb>cut|reduced|lowered|discounted|marked down|dropped|decreased|slashed",
            r"|raised|increased|marked up|lifted|put up|hiked) by (?:a further |another |an extra |an additional )?",
            percent!(),
            "$"
        )
        .captures(s)
        {
            let verb = group(&c, "verb");
            let up = matches!(verb, "raised" | "increased" | "marked up" | "lifted" | "put up" | "hiked");
            if !self.current(group(&c, "q")) {
                return None;
            }
            names.extend(words(verb));
            self.push(names, false, factor(group(&c, "p"), up)?);
            return Some(());
        }
        if let Some(c) = re!(
            r"^(?P<actor>",
            phrase!(),
            r") (?:then |also |next |finally )?(?:gets|receives|is given|takes|enjoys|has|is offered|earns) ",
            r"(?:a further |another |an extra |an additional |a )?",
            percent!(),
            r" (?:off|(?:discount|reduction)(?: on| off| from)?)(?: ",
            refer!(),
            r")?$"
        )
        .captures(s)
        {
            let actor = words(group(&c, "actor"));
            if !self.current(group(&c, "q")) || !free(group(&c, "actor")) {
                return None;
            }
            // Discounts for two different people do not stack.
            match &self.payer {
                Some(payer) if !actor.iter().all(|w| payer.contains(w)) => return None,
                Some(_) => {}
                None => self.payer = Some(actor.clone()),
            }
            names.extend(actor);
            names.push("discounted".to_string());
            self.push(names, false, factor(group(&c, "p"), false)?);
            return Some(());
        }
        let c = re!(
            r"^(?:a |an )?",
            percent!(),
            r" (?P<what>(?:[a-z]+ )?(?P<kind>tax|surcharge|fee|charge|levy|tip|duty|vat|gst|commission",
            r"|premium|markup|discount|rebate|reduction)) (?:is|was) (?:then |finally |also )?",
            r"(?P<verb>added on|added|applied|charged|levied|put|taken off|deducted|subtracted|taken)",
            r"(?: (?:to|on|onto|from|off))?(?: ",
            refer!(),
            r")?$"
        )
        .captures(s)?;
        let up = !matches!(group(&c, "kind"), "discount" | "rebate" | "reduction");
        let adds = !matches!(
            group(&c, "verb"),
            "taken off" | "deducted" | "subtracted" | "taken"
        );
        let neutral = group(&c, "verb") == "applied";
        if !self.current(group(&c, "q")) || (!neutral && up != adds) || !free(group(&c, "what")) {
            return None;
        }
        names.extend(words(group(&c, "what")));
        self.push(names, false, factor(group(&c, "p"), up)?);
        Some(())
    }

    /// The amount finally paid.
    fn given(&mut self, s: &str) -> Option<()> {
        let c = re!(
            r"^(?:(?P<actor>",
            phrase!(),
            r") (?:then |finally |eventually |ends up |end up )?(?:pays|paid|paying|is charged|was charged|hands over)",
            r"|the (?:final|total|end|resulting|last) (?:price|bill|amount|cost|charge|total|sum)(?: paid| charged)? ",
            r"(?:is|was|comes to|came to)) (?:exactly |a total of )?",
            money!(),
            r"(?: in total| altogether| in all| in the end| at the till| at the checkout| at the counter)?$"
        )
        .captures(s)?;
        if let Some(actor) = c.name("actor") {
            // The payer must be the person the discounts were for, or, when
            // none were personal, an ordinary buyer.
            let known = |w: &String| match &self.payer {
                Some(payer) => payer.contains(w),
                None => {
                    matches!(
                        w.as_str(),
                        "customer" | "buyer" | "shopper" | "purchaser" | "client"
                    ) || self.names.iter().skip(1).any(|names| names.contains(w))
                }
            };
            if !words(actor.as_str()).iter().all(known) {
                return None;
            }
        }
        let paid = amount(group(&c, "amt"))?;
        (paid.0.positive() && self.paid.replace(paid).is_none()).then_some(())
    }

    fn clause(&mut self, s: &str) -> Option<()> {
        let s = re!(
            r"^(?:(?:first|then|next|after that|afterwards|finally|lastly|later|and then|and finally|and",
            r"|after all this|after all that|in the end|in total|altogether),? )?(?P<rest>.+)$"
        )
        .captures(s)
        .map_or(s, |c| group(&c, "rest"));
        if self.names.is_empty() {
            return self.define(s);
        }
        if self.given(s).is_some() {
            return Some(());
        }
        // Nothing may change the price after the amount paid is stated.
        if self.paid.is_some() || self.factors.len() >= 12 {
            return None;
        }
        if self.change(s, &[]).is_some() {
            return Some(());
        }
        // "In a sale ...": the lead-in may give the new price its name.
        let c = re!(r"^(?:in|during|at|for|on) (?:a|an|the|its) (?P<rest>.+)$").captures(s)?;
        let rest = group(&c, "rest");
        let mut at = 0;
        for _ in 0..3 {
            at += rest.get(at..)?.find(' ')? + 1;
            let (context, tail) = rest.split_at_checked(at)?;
            let context = context.trim().trim_end_matches(',');
            let tail = tail.strip_prefix("then ").unwrap_or(tail);
            if free(context) && self.change(tail, &words(context)).is_some() {
                return Some(());
            }
        }
        None
    }
}

pub(super) fn solve(p: &Problem) -> Option<String> {
    let mut chain = Chain::default();
    for fact in &p.facts {
        for clause in re!(r", and |; |, then ").split(fact) {
            chain.clause(clause)?;
        }
    }
    let (paid, currency) = chain.paid.clone()?;
    let c = re!(
        r"^(?:(?:how many (?P<u>[a-z]+)|how much|what) did (?P<actor>",
        phrase!(),
        r") (?:originally |first |initially )?pay for (?P<item>it|",
        phrase!(),
        r")|(?:what|how much|how many (?P<u3>[a-z]+)) (?:is|was) the (?P<name>[a-z][a-z'-]*) price(?: of (?P<item2>",
        phrase!(),
        r"))?)(?:,? in (?P<u2>[a-z]+))?$"
    )
    .captures(p.ask)?;
    for u in ["u", "u2", "u3"] {
        if c.name(u).is_some_and(|u| unit(u.as_str()) != currency) {
            return None;
        }
    }
    let item = format!("{}{}", group(&c, "item"), group(&c, "item2"));
    if !(matches!(item.as_str(), "" | "it") || words(&item) == chain.item) {
        return None;
    }
    let target = if let Some(actor) = c.name("actor") {
        (chain.buyer.as_ref()? == &words(actor.as_str())).then_some(0)?
    } else {
        let name = singular(group(&c, "name"));
        let mut hits = (0..chain.names.len()).filter(|&i| {
            chain.explicit.get(i) == Some(&true)
                && chain.names.get(i).is_some_and(|n| n.contains(&name))
        });
        let hit = hits.next()?;
        hits.next().is_none().then_some(hit)?
    };
    let mut value = paid;
    for f in chain.factors.get(target..)? {
        value = value.div(*f)?;
    }
    // Money that is not a whole amount has no single agreed spelling.
    value.whole().and_then(|n| render(Q::int(n), &p.form))
}
