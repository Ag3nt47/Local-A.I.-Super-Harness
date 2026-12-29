//! The cost of one journey: fuel burned over the distance plus pay for the
//! hours it takes. Every quantity keeps its unit, and units are converted
//! only by a factor the question itself supplies.
use super::*;

macro_rules! number {
    () => {
        r"\d+(?:\.\d+)?"
    };
}
macro_rules! money {
    () => {
        r"(?:\$\d+(?:\.\d+)?|\d+(?:\.\d+)? [a-z]+)"
    };
}
macro_rules! each {
    () => {
        r"(?:per|for each|for every|each|every|an|a)"
    };
}
macro_rules! vehicle {
    () => {
        r"(?P<veh>it|(?:a|an|the) (?:[a-z][a-z-]* )?[a-z][a-z-]*)"
    };
}

#[derive(Default)]
struct Trip {
    distance: Option<(Q, String)>,
    /// Distance covered in one hour.
    speed: Option<(Q, String)>,
    /// Fuel per unit of distance: amount, fuel unit, distance unit.
    burn: Option<(Q, String, String)>,
    fuel: String,
    /// Money per unit of fuel.
    price: Option<(Q, String, String)>,
    /// Money per hour, and who earns it.
    wage: Option<(Q, String)>,
    worker: String,
    vehicle: String,
    /// `1 a = factor b`.
    exchange: Option<(String, Q, String)>,
}

/// Store a fact once; a second statement of the same fact is a conflict.
fn set<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    slot.replace(value).is_none().then_some(())
}

impl Trip {
    /// Every mention must be of the one vehicle: "a van", then "it" or "the van".
    fn vehicle(&mut self, c: &regex::Captures) -> Option<()> {
        let mention = group(c, "veh");
        let name = mention.rsplit(' ').next()?;
        if matches!(mention, "" | "it") {
            return Some(());
        }
        if self.vehicle.is_empty() {
            self.vehicle = name.to_string();
        }
        (self.vehicle == name && free(mention)).then_some(())
    }

    fn fuel(&mut self, name: &str) -> Option<()> {
        if self.fuel.is_empty() {
            self.fuel = name.to_string();
        }
        (self.fuel == name && free(name)).then_some(())
    }

    fn length(value: &str, measure: &str) -> Option<(Q, String)> {
        let q = Q::parse(value)?;
        q.positive().then(|| (q, unit(measure)))
    }

    fn clause(&mut self, s: &str) -> Option<()> {
        if let Some(c) = re!(
            "^",
            vehicle!(),
            r" (?:drives|travels|covers|goes|runs|is driven|makes a (?:trip|journey|run) of|completes a (?:trip|journey|run) of) ",
            r"(?P<d>",
            number!(),
            r") (?P<du>[a-z]+)(?: at (?:a |an )?(?:steady |constant |uniform |average )?(?:speed of )?(?P<v>",
            number!(),
            r") (?:(?P<vu>[a-z]+) (?:per|an|each|every) hour|(?P<mph>mph)|(?P<kmh>km/h|kph)))?$"
        )
        .captures(s)
        {
            self.vehicle(&c)?;
            set(&mut self.distance, Self::length(group(&c, "d"), group(&c, "du"))?)?;
            if c.name("v").is_some() {
                return self.pace(&c);
            }
            return Some(());
        }
        if let Some(c) = re!(
            r"^(?:",
            vehicle!(),
            r" (?:travels|drives|moves|goes|cruises|runs) at|its (?:steady |constant |average )?speed is) ",
            r"(?:a |an )?(?:steady |constant |uniform |average )?(?:speed of )?(?P<v>",
            number!(),
            r") (?:(?P<vu>[a-z]+) (?:per|an|each|every) hour|(?P<mph>mph)|(?P<kmh>km/h|kph))$"
        )
        .captures(s)
        {
            self.vehicle(&c)?;
            return self.pace(&c);
        }
        if let Some(c) = re!(
            "^(?:",
            vehicle!(),
            r" (?:burns|uses|consumes|needs|gets through|drinks)|its (?:fuel )?consumption is) (?P<f>",
            number!(),
            r") (?P<fu>[a-z]+) of (?P<fuel>[a-z]+) ",
            each!(),
            r" (?:(?P<n>",
            number!(),
            r") )?(?P<du>[a-z]+)$"
        )
        .captures(s)
        {
            self.vehicle(&c)?;
            self.fuel(group(&c, "fuel"))?;
            let per = match c.name("n") {
                Some(n) => Q::parse(n.as_str())?,
                None => Q::int(1),
            };
            let rate = Q::parse(group(&c, "f"))?.div(per)?;
            rate.positive().then_some(())?;
            return set(
                &mut self.burn,
                (rate, unit(group(&c, "fu")), unit(group(&c, "du"))),
            );
        }
        if let Some(c) = re!(
            r"^(?:(?:the )?(?P<fuel>[a-z]+) (?:costs|is|is priced at|sells for|is sold at) (?P<m>",
            money!(),
            ") ",
            each!(),
            r" (?P<fu>[a-z]+)|(?:a|one|each) (?P<fu2>[a-z]+) of (?P<fuel2>[a-z]+) costs (?P<m2>",
            money!(),
            "))$"
        )
        .captures(s)
        {
            self.fuel(&format!("{}{}", group(&c, "fuel"), group(&c, "fuel2")))?;
            let (value, currency) = amount(&format!("{}{}", group(&c, "m"), group(&c, "m2")))?;
            let measure = unit(&format!("{}{}", group(&c, "fu"), group(&c, "fu2")));
            value.positive().then_some(())?;
            return set(&mut self.price, (value, currency, measure));
        }
        if let Some(c) = re!(
            r"^the (?P<who>[a-z]+) (?:is paid|earns|gets|receives|charges|makes|is paid a wage of) (?P<m>",
            money!(),
            ") ",
            each!(),
            r" hour(?: of (?:driving|work|travel)| driven| worked| on the road| at the wheel| spent driving)?$"
        )
        .captures(s)
        {
            self.worker = group(&c, "who").to_string();
            free(&self.worker).then_some(())?;
            return set(&mut self.wage, amount(group(&c, "m"))?);
        }
        let c = re!(
            r"^(?:(?:taking|take|assume|assuming|use|using|given|treat|treating|counting|count) (?:that )?)?",
            r"(?:1|one) (?P<a>[a-z]+) (?:as|to be|is|equals|=|as equal to|equal to) (?:exactly )?(?P<f>",
            number!(),
            r") (?P<b>[a-z]+)$"
        )
        .captures(s)?;
        let rate = Q::parse(group(&c, "f"))?;
        let (a, b) = (unit(group(&c, "a")), unit(group(&c, "b")));
        if !rate.positive() || a == b {
            return None;
        }
        set(&mut self.exchange, (a, rate, b))
    }

    fn pace(&mut self, c: &regex::Captures) -> Option<()> {
        let measure = if c.name("mph").is_some() {
            "mile"
        } else if c.name("kmh").is_some() {
            "km"
        } else {
            group(c, "vu")
        };
        set(&mut self.speed, Self::length(group(c, "v"), measure)?)
    }

    /// Express a length in another unit using only the stated factor.
    fn convert(&self, length: Q, from: &str, to: &str) -> Option<Q> {
        if from == to {
            return Some(length);
        }
        let (a, rate, b) = self.exchange.as_ref()?;
        if a == from && b == to {
            length.mul(*rate)
        } else if a == to && b == from {
            length.div(*rate)
        } else {
            None
        }
    }

    fn hours(&self) -> Option<Q> {
        let (distance, measure) = self.distance.as_ref()?;
        let (speed, per) = self.speed.as_ref()?;
        self.convert(*distance, measure, per)?.div(*speed)
    }

    /// Fuel used over the whole distance, in the unit it is burned in.
    fn burned(&self) -> Option<Q> {
        let (distance, measure) = self.distance.as_ref()?;
        let (rate, _, per) = self.burn.as_ref()?;
        self.convert(*distance, measure, per)?.mul(*rate)
    }

    fn fuel_cost(&self) -> Option<(Q, &str)> {
        let (price, currency, measure) = self.price.as_ref()?;
        (measure == &self.burn.as_ref()?.1).then_some(())?;
        Some((self.burned()?.mul(*price)?, currency))
    }

    fn pay(&self) -> Option<(Q, &str)> {
        let (wage, currency) = self.wage.as_ref()?;
        Some((self.hours()?.mul(*wage)?, currency))
    }
}

pub(super) fn solve(p: &Problem) -> Option<String> {
    let mut trip = Trip::default();
    for fact in &p.facts {
        for clause in re!(r", and |; ").split(fact) {
            trip.clause(clause)?;
        }
    }
    // The question may open with the conversion: "taking 1 mile as 1.6 km, what ...".
    let ask =
        match re!(r"^(?P<lead>[a-z]+ (?:that )?(?:1|one) [^,]+), (?P<rest>.+)$").captures(p.ask) {
            Some(c) => {
                trip.clause(group(&c, "lead"))?;
                group(&c, "rest")
            }
            None => p.ask,
        };
    macro_rules! journey {
        () => {
            r"(?: (?:for|on|of|over|during) (?:this|the|that|its) (?:trip|journey|run|drive))?"
        };
    }
    // "what is the total cost of A plus B ..." or "how much do A and B cost ...".
    let costs = re!(
        r"^what is the (?:total |combined |overall )?cost of (?:",
        r"(?:the )?(?P<fuel>[a-z]+) (?:plus|and|together with|added to) the (?P<who>[a-z]+)'s (?:pay|wages|wage|earnings|fee)",
        r"|the (?P<who2>[a-z]+)'s (?:pay|wages|wage|earnings|fee) (?:plus|and|together with|added to) (?:the )?(?P<fuel2>[a-z]+)",
        r"|(?P<all>(?:this|the|that) (?:trip|journey|run|drive))",
        r"|the (?P<who3>[a-z]+)'s (?:pay|wages|wage|earnings|fee)|(?:the )?(?P<only>[a-z]+))",
        journey!(),
        r"(?:,? in (?P<cur>[a-z]+))?$"
    )
    .captures(ask)
    .or_else(|| {
        re!(
            r"^how (?:much|many (?P<cur>[a-z]+)) (?:do|does|did|will) (?:",
            r"(?:the )?(?P<fuel>[a-z]+) (?:plus|and) the (?P<who>[a-z]+)'s (?:pay|wages|wage|earnings|fee)",
            r"|the (?P<who2>[a-z]+)'s (?:pay|wages|wage|earnings|fee) (?:plus|and) (?:the )?(?P<fuel2>[a-z]+)",
            r"|(?P<all>(?:this|the|that) (?:trip|journey|run|drive))|(?:the )?(?P<only>[a-z]+)) cost",
            r"(?: in total| altogether| in all)?",
            journey!(),
            r"(?:,? in (?P<cur2>[a-z]+))?$"
        )
        .captures(ask)
    });
    if let Some(c) = costs {
        let fuel = format!("{}{}", group(&c, "fuel"), group(&c, "fuel2"));
        let who = format!("{}{}", group(&c, "who"), group(&c, "who2"));
        let only = group(&c, "only");
        let (cost, currency) = if !fuel.is_empty() || c.name("all").is_some() {
            if c.name("all").is_none() && (fuel != trip.fuel || who != trip.worker) {
                return None;
            }
            let (fuel_cost, a) = trip.fuel_cost()?;
            let (pay, b) = trip.pay()?;
            (a == b).then_some(())?;
            (fuel_cost.add(pay)?, a)
        } else if c.name("who3").is_some() {
            (group(&c, "who3") == trip.worker).then_some(())?;
            trip.pay()?
        } else if only == trip.fuel {
            trip.fuel_cost()?
        } else {
            return None;
        };
        for cur in ["cur", "cur2"] {
            if c.name(cur)
                .is_some_and(|cur| unit(cur.as_str()) != currency)
            {
                return None;
            }
        }
        return cost.whole().and_then(|n| render(Q::int(n), &p.form));
    }
    if let Some(c) = re!(
        r"^how many (?P<fu>[a-z]+) of (?P<fuel>[a-z]+) (?:does|did|will) ",
        vehicle!(),
        r" (?:burn|use|consume|need|get through)",
        journey!(),
        "$"
    )
    .captures(ask)
    {
        trip.vehicle(&c)?;
        let measure = &trip.burn.as_ref()?.1;
        if group(&c, "fuel") != trip.fuel || &unit(group(&c, "fu")) != measure {
            return None;
        }
        return render(trip.burned()?, &p.form);
    }
    re!(
        r"^how many hours (?:does|did|will) (?:the|this|that) (?:trip|journey|run|drive) (?:take|last)$"
    )
    .is_match(ask)
    .then_some(())?;
    render(trip.hours()?, &p.form)
}
