//! A container of a two-part mixture from which some is taken and to which
//! other liquid is added, read by role: each volume is a removal or an
//! addition according to the verb that governs it, and an addition has the
//! strength its own words give it.
use super::free::{unbracket, Loose, Slate};
use super::*;

macro_rules! number {
    () => {
        r"\d+(?:\.\d+)?"
    };
}
macro_rules! taking {
    () => {
        concat!(
            r"\b(?:pumped out|pumps? out|piped out|drawn off|draws? off|removed?|removes|drained(?: off| away| out)?|drains?(?: off| away| out)?",
            r"|taken (?:out|away|off)|takes? (?:out|away|off)|poured (?:out|off|away)|pours? (?:out|off|away)",
            r"|siphoned(?: off| out)?|siphons? (?:off|out)|tipped (?:out|away)|tips? (?:out|away)|scooped out|scoops? out",
            r"|ladled out|ladles? out|discarded|discards?|run off|runs off|emptied out|withdrawn|withdraws?",
            r"|tapped off|bailed out|decanted|let out|thrown away|used up|sold|served|bled off)\b"
        )
    };
}
macro_rules! adding {
    () => {
        concat!(
            r"\b(?:replaced (?:with|by)|replaces? (?:it|them|this|that) (?:with|by)|topped (?:back )?up with",
            r"|swapped for|swaps? (?:it|them|this|that) for|exchanged for|substituted (?:with|by)",
            r"|tops? (?:[a-z]+ ){0,2}?(?:back )?up with|refilled with|refills? (?:[a-z]+ ){0,2}?with|added|adds?|poured (?:back )?in",
            r"|pumped (?:back )?in|pumps? in|piped in|fed in|pours? in|stirred in|stirs? in|mixed in|mixes in|tipped in|tips? in|put (?:back )?in|puts in",
            r"|made up with|filled (?:back )?up with|go in|goes in|introduced)\b"
        )
    };
}

struct Tank {
    unit: String,
    part: String,
    rest: String,
    volume: Q,
    amount: Q,
    /// The volume last taken out and not yet made good.
    owed: Option<Q>,
}

impl Tank {
    /// The opening statement: how much there is and how strong it is.
    fn open(text: &str) -> Option<Tank> {
        let mut slate = Slate::new(text);
        let share = slate.take(re!(
            r"\b(",
            number!(),
            r") ?(?:%|percent\b|per cent\b)(?: of (?:it|which|its contents|the [a-z]+))?(?: is| being| are| was)?[ -](?:pure )?([a-z][a-z-]*)"
        ))?;
        let held = slate.take(re!(r"\b(", number!(), r")[ -]?([a-z]+)\b"))?;
        // "25% detergent and 75% water": the rest told as its own share.
        let other = slate.take(re!(
            r"(?:\band|,) (\d+(?:\.\d+)?) ?(?:%|percent\b|per cent\b) ([a-z][a-z-]*)"
        ));
        if let Some(other) = &other {
            let both = Q::parse(share.get(1)?)?.add(Q::parse(other.get(1)?)?)?;
            (both == Q::int(100)).then_some(())?;
        }
        let rest = other
            .map(|g| vec![String::new(), g.get(2).cloned().unwrap_or_default()])
            .or_else(|| slate
            .take(re!(
                r"\b(?:the rest|the remainder|everything else|all else|the balance)(?: of it| in it| of the [a-z]+)?",
                r"(?: is| being| was)?(?: just| only)?(?: plain| pure)? ([a-z][a-z-]*)"
            ))
            .or_else(|| {
                slate.take(re!(
                    r"\b([a-z][a-z-]*) (?:makes|making|make) up the (?:rest|remainder|balance)"
                ))
            }));
        slate.drop_all(re!(r"\bby (?:volume|weight|mass)\b"));
        let volume = Q::parse(held.get(1)?)?;
        let strength = Q::parse(share.get(1)?)?.div(Q::int(100))?;
        let part = share.get(2)?.clone();
        let rest = rest.and_then(|g| g.get(1).cloned()).unwrap_or_default();
        if !volume.positive()
            || strength.n > strength.d
            || part == rest
            || !super::free::harmless(&part, &[])
            || !super::free::harmless(&rest, &[])
            || !slate.harmless(&[])
        {
            return None;
        }
        Some(Tank {
            unit: unit(held.get(2)?),
            part,
            rest,
            volume,
            amount: volume.mul(strength)?,
            owed: None,
        })
    }

    /// True when the word names everything that is not the tracked part.
    fn is_rest(&self, word: &str) -> bool {
        word != self.part && (word == self.rest || self.rest.is_empty() && word == "water")
    }

    /// How much of the tracked part a liquid being added holds.
    fn strength(&self, slate: &mut Slate) -> Option<Q> {
        if let Some(found) = slate.take(re!(
            r"\b(",
            number!(),
            r") ?(?:%|percent\b|per cent\b)[ -]([a-z][a-z-]*)"
        )) {
            let share = Q::parse(found.get(1)?)?.div(Q::int(100))?;
            return (found.get(2)? == &self.part && share.n <= share.d).then_some(share);
        }
        // The liquid is named after "of", or straight after the verb.
        let (range, word, after) = {
            let c = re!(
                r"(?:\b(?:of|with|by) |# )(?:(?:the same|an equal|the identical) (?:amount|volume|quantity) of |as much )?",
                r"(?:(?:plain|pure|fresh|clean|clear|tap|distilled|neat|undiluted|just|straight) )?([a-z][a-z-]*)\b"
            )
            .captures(&slate.0)?;
            let all = c.get(0)?.range();
            let after = slate.0.get(all.end..)?.trim_start().to_string();
            (all, c.get(1)?.as_str().to_string(), after)
        };
        // "of rum punch" names the punch, not rum: the name must end the phrase.
        let next = after.split(' ').next().unwrap_or("");
        const ENDS: &[&str] = &[
            "", "is", "are", "was", "were", "goes", "go", "gets", "get", "alone", "to", "into",
            "in", "back", "instead", "and", "then",
        ];
        if !(ENDS.contains(&next) || next.starts_with(['#', ',', ';', '.'])) {
            return None;
        }
        slate.strike(range);
        let word = &word;
        if word == &self.part {
            Some(Q::int(1))
        } else if self.is_rest(word) {
            Some(Q::ZERO)
        } else {
            None
        }
    }

    /// One step, or a remark that changes nothing.
    fn step(&mut self, text: &str) -> Option<()> {
        let mut slate = Slate::new(text);
        let takes = slate.take(re!(taking!())).is_some();
        let verb = slate.take(re!(adding!())).and_then(|g| g.first().cloned());
        let adds = verb.is_some();
        // Only a verb of making good, or "the same amount", may leave the
        // volume unsaid.
        const RESTORING: &[&str] = &[
            "replace",
            "top",
            "swap",
            "exchang",
            "substitut",
            "refill",
            "made up",
            "filled",
        ];
        let same = re!(r"\b(?:the same|an equal|the identical) (?:amount|volume|quantity)\b")
            .is_match(&slate.0);
        let restores =
            same || verb.is_some_and(|v| RESTORING.iter().any(|stem| v.starts_with(stem)));
        if same && !adds {
            return None;
        }
        let strength = if adds {
            Some(self.strength(&mut slate)?)
        } else {
            None
        };
        let volume = match slate.take(re!(r"\b(", number!(), r")[ -]?([a-z]+)\b")) {
            Some(found) => {
                let q = Q::parse(found.get(1)?)?;
                (q.positive() && unit(found.get(2)?) == self.unit).then_some(())?;
                Some(q)
            }
            None => None,
        };
        slate.drop_all(re!(
            r"\b(?:first|firstly|initially|to begin with|to start with|to start|next|second|secondly|lastly|after that|after this|afterwards)\b"
        ));
        slate.drop_all(re!(
            r"\b(?:the same|an equal|the identical) (?:amount|volume|quantity)\b"
        ));
        slate.drop_all(re!(
            r"\b(?:stirred|mixed|shaken|blended|stirs|mixes|shakes|blends)\b(?: again)?(?: thoroughly| well| completely| evenly| fully| up)?"
        ));
        let names = [self.part.clone(), self.rest.clone()];
        // A measure left without its number hides an amount that was not read.
        let stray = slate.0.split(' ').any(|word| unit(word) == self.unit);
        if stray || !slate.harmless(&names) {
            return None;
        }
        match (takes, strength, volume) {
            (true, None, Some(taken)) => {
                let left = self.volume.sub(taken)?;
                if left.n < 0 {
                    return None;
                }
                self.amount = self.amount.mul(left)?.div(self.volume)?;
                self.volume = left;
                self.owed = Some(taken);
            }
            (false, Some(share), given) => {
                // "Replaced with water" alone restores what was just taken.
                let added = match given {
                    Some(added) => added,
                    None => self.owed.filter(|_| restores)?,
                };
                self.owed = None;
                self.amount = self.amount.add(added.mul(share)?)?;
                self.volume = self.volume.add(added)?;
            }
            (false, None, None) => {}
            _ => return None,
        }
        Some(())
    }
}

pub(super) fn solve(p: &Loose) -> Option<String> {
    let (first, rest) = p.facts.split_first()?;
    if p.facts.iter().any(|fact| super::free::hedged(fact)) {
        return None;
    }
    let mut tank = Tank::open(&unbracket(first))?;
    let mut changes = 0;
    const STIRRING: &[&str] = &[
        "stir",
        "stirred",
        "stirs",
        "mix",
        "mixed",
        "mixes",
        "shaken",
        "shakes",
        "shake",
        "blended",
        "thoroughly",
        "well",
        "completely",
        "evenly",
        "fully",
        "good",
        "given",
        "gets",
        "got",
        "mixture",
        "contents",
        "everything",
        "again",
        "after",
        "each",
        "step",
    ];
    for fact in rest {
        if !fact.bytes().any(|b| b.is_ascii_digit()) && !p.scene(fact, STIRRING) {
            return None;
        }
        for part in re!(r", and |; and |; | and then |, then | and ").split(&unbracket(fact)) {
            let before = (tank.volume, tank.amount);
            tank.step(part.trim())?;
            changes += usize::from(before != (tank.volume, tank.amount));
        }
    }
    if !tank.volume.positive() || changes == 0 || changes > 12 {
        return None;
    }
    let mut ask = Slate::new(&p.ask);
    let per_cent = ask
        .take(re!(
            r"\b(?:what|which) (?:percentage|percent|per cent)\b|\b(?:as|in|the) (?:a )?(?:percentage|percent|per cent)\b|\bpercentage\b"
        ))
        .is_some();
    let measured = ask.take(re!(r"\bhow (?:many ([a-z]+)|much)\b"));
    ask.drop_all(re!(
        r"\b(?:now|at the end|in the end|finally|afterwards|after (?:this|that|both steps|these steps|all this|both replacements|both changes|the 2 steps))\b"
    ));
    // What is asked about is named once: the tracked part or what is not it.
    let named: Vec<String> = re!(r"[a-z][a-z-]*")
        .find_iter(&ask.0)
        .map(|m| m.as_str().to_string())
        .filter(|w| *w == tank.part || tank.is_rest(w))
        .collect();
    let [what] = named.as_slice() else {
        return None;
    };
    let amount = if *what == tank.part {
        tank.amount
    } else {
        tank.volume.sub(tank.amount)?
    };
    let range = ask.0.find(what.as_str()).map(|at| at..at + what.len())?;
    ask.strike(range);
    const HOLDING: &[&str] = &[
        "strong",
        "strength",
        "concentration",
        "content",
        "contents",
        "mixture",
        "solution",
        "liquid",
        "consist",
        "consists",
        "made",
        "make",
        "makes",
        "contain",
        "contains",
        "hold",
        "holds",
        "inside",
        "final",
        "resulting",
    ];
    // A verb of taking or adding in the question asks about a step, not the result.
    let stepping = re!(taking!()).is_match(&ask.0) || re!(adding!()).is_match(&ask.0);
    if stepping || !ask.harmless(&[]) || !p.settled(&ask.0, HOLDING) {
        return None;
    }
    match (per_cent, measured) {
        (true, None) => render(amount.mul(Q::int(100))?.div(tank.volume)?, &p.form),
        (false, Some(found)) => {
            let named = found.get(1)?;
            (named.is_empty() || unit(named) == tank.unit).then_some(())?;
            render(amount, &p.form)
        }
        _ => None,
    }
}
