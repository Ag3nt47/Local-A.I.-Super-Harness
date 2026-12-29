//! The cost of one journey, read by role: every quantity is classed by its
//! units (a distance, a speed, fuel per distance, money per unit of fuel,
//! money per hour) wherever it stands, and lengths are converted only by a
//! factor the question itself supplies.
use super::free::{self, unbracket, Loose, Slate};
use super::*;

macro_rules! number {
    () => {
        r"\d+(?:\.\d+)?"
    };
}
/// Words that lead into a stated conversion: "taking 1 mile as ...".
macro_rules! lead {
    () => {
        r"(?:\b(?:taking|take|counting|count|treating|treat|assume|assuming|use|using|given that|given|reckoning|reckon|note that|recall that|with|if|since|as|there are|there is) (?:that |the conversion |the fact that )?)?"
    };
}
macro_rules! length {
    () => {
        r"(?:miles?|mi|km|kms|kilometres?|kilometers?|metres?|meters?)"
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
    /// Money per unit of fuel: amount, currency, fuel unit.
    price: Option<(Q, String, String)>,
    /// Money per hour.
    wage: Option<(Q, String)>,
    /// `1 a = factor b`.
    exchange: Option<(String, Q, String)>,
}

fn set<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    slot.replace(value).is_none().then_some(())
}

fn is_length(measure: &str) -> bool {
    matches!(measure, "km" | "mile" | "m")
}

impl Trip {
    /// Note the fuel a statement names; every statement must name the same.
    fn fuelled(&mut self, named: &str) -> Option<()> {
        if named.is_empty() || named == "fuel" {
            return Some(());
        }
        free::harmless(named, &[]).then_some(())?;
        if self.fuel.is_empty() {
            self.fuel = named.to_string();
        }
        (self.fuel == named).then_some(())
    }

    /// Strike every quantity in a statement and file it by its units.
    fn read(&mut self, slate: &mut Slate) -> Option<()> {
        // "taking 1 mile as exactly 1.6 km", "1.6 km to the mile".
        let told = slate
            .take(re!(
                lead!(),
                r"\b(?:1|one|a|each|every) (",
                length!(),
                r") (?:(?:as|is|are|=|equals?|equal|to|be|being|at|taken|counted|treated|reckoned|assumed|defined|exactly|precisely) ){1,5}(",
                number!(),
                r") ?(",
                length!(),
                r")\b(?: exactly| precisely)?"
            ))
            .map(|g| (g.get(1).cloned(), g.get(2).cloned(), g.get(3).cloned()))
            .or_else(|| {
                slate
                    .take(re!(
                        lead!(),
                        r"\b(?:exactly |precisely )?(",
                        number!(),
                        r") ?(",
                        length!(),
                        r") (?:to|in|per|for|make|makes) (?:the|a|1|one|each|every) (",
                        length!(),
                        r")\b"
                    ))
                    .map(|g| (g.get(3).cloned(), g.get(1).cloned(), g.get(2).cloned()))
            });
        if let Some((a, rate, b)) = told {
            let rate = Q::parse(&rate?)?;
            let (a, b) = (unit(&a?), unit(&b?));
            if !rate.positive() || a == b {
                return None;
            }
            set(&mut self.exchange, (a, rate, b))?;
        }
        // Speeds written with an abbreviation.
        while let Some(g) = slate.take(re!(r"\b(", number!(), r") ?(mph|km/h|kph|kmh)(?:\b|$)")) {
            let per = if g.get(2)? == "mph" { "mile" } else { "km" };
            set(&mut self.speed, (Q::parse(g.get(1)?)?, per.to_string()))?;
        }
        // "A per B": the units on each side say what the rate is.
        while let Some(g) = slate.take(re!(
            r"(\$)?\b(",
            number!(),
            r")(?: ?([a-z]+))?(?: of ([a-z]+))?(?: (?:per|for each|for every|each|every|an|a|to the) | ?/ ?)(?:(",
            number!(),
            r") ?)?([a-z]+)\b"
        )) {
            let amount = Q::parse(g.get(2)?)?;
            let top = if g.get(1)?.is_empty() {
                unit(g.get(3)?)
            } else {
                "$".to_string()
            };
            let every = match g.get(5)?.as_str() {
                "" => Q::int(1),
                n => Q::parse(n)?,
            };
            let under = unit(g.get(6)?);
            let named = g.get(4)?;
            if top.is_empty() || !amount.positive() || !every.positive() || !g.get(1)?.is_empty() && !g.get(3)?.is_empty() {
                return None;
            }
            let rate = amount.div(every)?;
            if matches!(under.as_str(), "hour" | "hr" | "h") {
                named.is_empty().then_some(())?;
                if is_length(&top) {
                    set(&mut self.speed, (rate, top))?;
                } else {
                    set(&mut self.wage, (rate, top))?;
                }
            } else if is_length(&under) {
                // Fuel used over a distance.
                (!is_length(&top)).then_some(())?;
                self.fuelled(named)?;
                set(&mut self.burn, (rate, top, under))?;
            } else if is_length(&top) {
                // Distance covered on one unit of fuel.
                named.is_empty().then_some(())?;
                set(&mut self.burn, (Q::int(1).div(rate)?, under, top))?;
            } else {
                named.is_empty().then_some(())?;
                set(&mut self.price, (rate, top, under))?;
            }
        }
        // "For every 100 km it burns 30 litres": the distance told first.
        if let Some(g) = slate.take(re!(
            r"\b(?:for every|for each|every|each|per) (?:(",
            number!(),
            r") ?)?(",
            length!(),
            r"),?((?: [a-z]+){0,4}?) (",
            number!(),
            r") ?([a-z]+)(?: of ([a-z]+))?\b"
        )) {
            let every = match g.get(1)?.as_str() {
                "" => Q::int(1),
                n => Q::parse(n)?,
            };
            let (amount, top, named) = (Q::parse(g.get(4)?)?, unit(g.get(5)?), g.get(6)?);
            let plain = free::harmless(g.get(3)?, &[]);
            if !plain
                || !every.positive()
                || !amount.positive()
                || is_length(&top)
                || top.is_empty()
            {
                return None;
            }
            self.fuelled(named)?;
            set(&mut self.burn, (amount.div(every)?, top, unit(g.get(2)?)))?;
        }
        // "A litre of diesel costs 1.40 marks": the same rate told the other way round.
        while let Some(g) = slate.take(re!(
            r"\b(?:a|an|1|one|each|every) ([a-z]+)(?: of ([a-z]+))? (?:costs?|is|sells for|goes for|is priced at|is worth|comes to|earns|pays|brings) (?:(?:the|a|an) [a-z]+ )?(\$)?(",
            number!(),
            r")(?: ?([a-z]+))?\b"
        )) {
            let rate = Q::parse(g.get(4)?)?;
            let top = if g.get(3)?.is_empty() {
                unit(g.get(5)?)
            } else {
                "$".to_string()
            };
            let (under, named) = (unit(g.get(1)?), g.get(2)?);
            if top.is_empty() || !rate.positive() || is_length(&under) || is_length(&top) {
                return None;
            }
            if matches!(under.as_str(), "hour" | "hr" | "h") {
                named.is_empty().then_some(())?;
                set(&mut self.wage, (rate, top))?;
            } else {
                self.fuelled(named)?;
                set(&mut self.price, (rate, top, under))?;
            }
        }
        // What is left with a length unit is the distance travelled.
        if let Some(g) = slate.take(re!(r"\b(", number!(), r")[ -]?(", length!(), r")\b")) {
            let q = Q::parse(g.get(1)?)?;
            q.positive().then_some(())?;
            set(&mut self.distance, (q, unit(g.get(2)?)))?;
        }
        Some(())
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

    fn fuel_cost(&self) -> Option<(Q, &str)> {
        let (distance, measure) = self.distance.as_ref()?;
        let (rate, burned_in, per) = self.burn.as_ref()?;
        let (price, currency, sold_in) = self.price.as_ref()?;
        (burned_in == sold_in).then_some(())?;
        let burned = self.convert(*distance, measure, per)?.mul(*rate)?;
        Some((burned.mul(*price)?, currency))
    }

    fn pay(&self) -> Option<(Q, &str)> {
        let (distance, measure) = self.distance.as_ref()?;
        let (speed, per) = self.speed.as_ref()?;
        let (wage, currency) = self.wage.as_ref()?;
        let hours = self.convert(*distance, measure, per)?.div(*speed)?;
        Some((hours.mul(*wage)?, currency))
    }
}

// Words for things a plain one-way journey at one speed does not have.
const DETOURS: &[&str] = &[
    "ways",
    "idle",
    "idling",
    "waiting",
    "wait",
    "waits",
    "break",
    "breaks",
    "stop",
    "stops",
    "overtime",
    "loading",
    "unloading",
    "detour",
    "laden",
    "unladen",
    "uphill",
    "downhill",
    "night",
    "weekend",
    "passenger",
    "passengers",
    "hour",
    "hours",
    "long",
    "far",
    "fast",
    "speed",
    "litre",
    "litres",
    "liter",
    "liters",
    "gallon",
    "gallons",
    "mile",
    "miles",
    "km",
];

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Scene,
    Fuel,
    Pay,
    Unread,
}

/// Every word of the statements with the role of the clause it stands in.
fn roles(facts: &[String]) -> Vec<(Role, &str)> {
    let mut found = Vec::new();
    for fact in facts {
        for clause in re!(r", and |; |, | and |: ").split(fact) {
            let mut one = Trip::default();
            let read = one.read(&mut Slate::new(clause)).is_some();
            let (fuel, pay) = (
                one.burn.is_some() || one.price.is_some(),
                one.wage.is_some(),
            );
            let role = match (read, fuel, pay) {
                (true, false, false) => Role::Scene,
                (true, true, false) => Role::Fuel,
                (true, false, true) => Role::Pay,
                _ => Role::Unread,
            };
            found.extend(
                clause
                    .split(|ch: char| !ch.is_ascii_alphabetic())
                    .filter(|w| !w.is_empty())
                    .map(|w| (role, w)),
            );
        }
    }
    found
}

pub(super) fn solve(p: &Loose) -> Option<String> {
    let mut trip = Trip::default();
    let detours: Vec<String> = DETOURS.iter().map(|w| w.to_string()).collect();
    let mut priced_with = String::new();
    for fact in &p.facts {
        let fact = &unbracket(fact);
        if free::hedged(fact) || !fact.bytes().any(|b| b.is_ascii_digit()) && !p.scene(fact, &[]) {
            return None;
        }
        let mut slate = Slate::new(fact);
        let before = (trip.price.is_some(), trip.wage.is_some());
        trip.read(&mut slate)?;
        if !before.0 && trip.price.is_some() {
            priced_with = fact.clone();
        }
        // Money by the hour is someone's pay only if the statement says so.
        let earned = re!(
            r"\b(?:paid|pay|pays|wages?|earns?|earning|earnings|salary|gets|receives?|makes|charges?|fee)\b"
        );
        if !before.1 && trip.wage.is_some() && !earned.is_match(fact) {
            return None;
        }
        slate.drop_all(re!(
            r"\bhour of (?:driving|work|travel)\b|\bhours?\b|\bspeed\b"
        ));
        if !slate.harmless(&detours) {
            return None;
        }
    }
    // The price must be for the fuel that is burned.
    let fuel_words = [trip.fuel.as_str(), "fuel"];
    if !trip.fuel.is_empty()
        && trip.fuel != "fuel"
        && !priced_with
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .any(|w| fuel_words.contains(&w))
    {
        return None;
    }
    // The question may open with the conversion.
    let mut ask = Slate::new(&p.ask);
    let seen = (
        trip.distance.is_some(),
        trip.speed.is_some(),
        trip.burn.is_some(),
    );
    trip.read(&mut ask)?;
    if seen
        != (
            trip.distance.is_some(),
            trip.speed.is_some(),
            trip.burn.is_some(),
        )
    {
        return None;
    }
    let (fuel_cost, currency) = trip.fuel_cost()?;
    let (pay, paid_in) = trip.pay()?;
    (currency == paid_in).then_some(())?;
    for c in re!(r"\bhow many ([a-z]+)\b|,? in ([a-z]+)$|^in ([a-z]+),").captures_iter(&p.ask) {
        let named = format!(
            "{}{}{}",
            c.get(1).map_or("", |m| m.as_str()),
            c.get(2).map_or("", |m| m.as_str()),
            c.get(3).map_or("", |m| m.as_str())
        );
        if unit(&named) != currency {
            return None;
        }
        ask.strike(c.get(0)?.range());
    }
    // Which costs are asked for: the fuel, the pay, or the journey as a whole.
    let costly = re!(
        r"\b(?:cost|costs|come to|comes to|came to|total|altogether|spent|spend|bill|expense|expenses|sum|amount to|amounts to|add up to|adds up to|outlay)\b"
    )
    .is_match(&ask.0);
    let whole = re!(r"\b(?:trip|journey|run|drive|haul|delivery)\b").is_match(&ask.0);
    ask.drop_all(re!(
        r"\b(?:the total cost|total|altogether|together|combined|overall|in all|all told|plus|sum|added to|as well as|adds? up to|amounts? to)\b"
    ));
    const COSTS: &[&str] = &[
        "cost", "costs", "come", "comes", "came", "spent", "spend", "bill", "expense", "expenses",
        "outlay", "money", "whole", "entire", "trip", "journey", "run", "drive", "haul",
        "delivery", "outing", "ride", "travel",
    ];
    const PAY: &[&str] = &["pay", "wage", "wages", "earnings", "salary"];
    if !costly || !ask.harmless(&detours) {
        return None;
    }
    // Every other word of the question is placed by the statement it comes
    // from: one used only where the fuel is told asks for the fuel, one
    // used only where the pay is told asks for the pay.
    let roles = roles(&p.facts);
    let (mut fuel, mut wages) = (false, false);
    for word in ask
        .0
        .split(|ch: char| !(ch.is_ascii_alphabetic() || ch == '\''))
        .map(|w| w.trim_matches('\'').trim_end_matches("'s"))
        .filter(|w| !w.is_empty())
    {
        let used = |role: Role| {
            roles
                .iter()
                .any(|(r, w)| *r == role && (*w == word || same_noun(w, word)))
        };
        if word == "fuel" || word == trip.fuel {
            fuel = true;
        } else if PAY.contains(&word) {
            wages = true;
        } else if free::asking(word) || COSTS.contains(&word) || used(Role::Scene) {
        } else if used(Role::Fuel) && !used(Role::Pay) && !used(Role::Unread) {
            fuel = true;
        } else if used(Role::Pay) && !used(Role::Fuel) && !used(Role::Unread) {
            wages = true;
        } else {
            return None;
        }
    }
    // "The combined cost of ... and the wage" must name both of its parts.
    let joined =
        re!(r"\b(?:and|plus|combined|together|both|sum|add|added|adding)\b").is_match(&p.ask);
    if joined && fuel != wages {
        return None;
    }
    let cost = match (fuel, wages, whole) {
        (true, true, _) | (false, false, true) => fuel_cost.add(pay)?,
        (true, false, _) => fuel_cost,
        (false, true, _) => pay,
        (false, false, false) => return None,
    };
    // Money that is not a whole amount has no single agreed spelling.
    cost.whole().and_then(|n| render(Q::int(n), &p.form))
}
