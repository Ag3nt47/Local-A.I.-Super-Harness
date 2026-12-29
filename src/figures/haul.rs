//! The cost of one journey: fuel burned over the distance at a price per
//! unit of fuel, and a driver paid by the hour for the time the distance
//! takes at the stated speed. Each quantity is known by its units wherever
//! it stands; lengths are converted only by the factor the text supplies.
use super::page::{self, clean, strike, Page};
use super::*;

macro_rules! number {
    () => {
        r"(\d+(?:\.\d+)?)"
    };
}
macro_rules! length {
    () => {
        r"(miles?|km|kms|kilometres?|kilometers?)"
    };
}
macro_rules! fuel {
    () => {
        r"(litres?|liters?|l|gallons?)"
    };
}
/// Words that lead into a stated conversion: "taking 1 mile as ...".
macro_rules! lead {
    () => {
        r"(?:\b(?:taking|take|counting|count|treating|treat|assume|assuming|use|using|given|reckoning|reckon|note|recall|with|since|if|as|where|when)(?: that| the conversion| the fact that)? )?"
    };
}
macro_rules! each {
    () => {
        r"(?:per|the|an|a|each|every|for each|for every|for one|for 1|for a|for an|in every|in each|in an|in 1|in one)"
    };
}

// Things a plain one-way journey at one speed does not have.
const DETOURS: &[&str] = &[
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
    "passenger",
    "passengers",
    "ways",
    "outbound",
    "homeward",
];

#[derive(Default)]
struct Trip {
    distance: Option<(Q, String)>,
    speed: Option<(Q, String)>,
    /// Fuel per length: amount, fuel unit, length, length unit.
    burn: Option<(Q, String, Q, String)>,
    /// Money per unit of fuel: amount, currency, fuel unit.
    price: Option<(Q, String, String)>,
    wage: Option<(Q, String)>,
    /// One of the first unit is this many of the second.
    exchange: Option<(String, Q, String)>,
    fuel: String,
}

fn set<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    slot.replace(value).is_none().then_some(())
}

/// Every match of a pattern, struck, with its groups.
fn take(slate: &mut String, pattern: &crate::harness::pattern::Regex) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    loop {
        let (range, groups) = {
            let Some(c) = pattern.captures(slate) else {
                break;
            };
            let groups: Vec<String> = c
                .iter()
                .map(|g| g.map_or(String::new(), |m| m.as_str().to_string()))
                .collect();
            let Some(range) = c.get(0).map(|m| m.range()) else {
                break;
            };
            (range, groups)
        };
        strike(slate, range);
        out.push(groups);
        if out.len() > 4 {
            break;
        }
    }
    out
}

impl Trip {
    fn read(&mut self, slate: &mut String) -> Option<()> {
        let part = |g: &[String], i: usize| g.get(i).cloned().unwrap_or_default();
        // "1 mile is exactly 1.6 km", "1.6 km to the mile".
        for g in take(
            slate,
            re!(
                lead!(),
                r"\b(?:1|one|a|each|every) ",
                length!(),
                r"\b(?: is| are| =| equals?| as| to| be| being| at| taken| counts?| counted| treated| reckoned| set| makes| measures| considered| assumed| exactly| precisely| equal| for| (?:this|the) (?:purpose|sum|calculation)){1,7} ",
                number!(),
                " ?",
                length!(),
                r"\b(?: exactly| precisely| \(exact\))?"
            ),
        ) {
            let (a, b) = (unit(&part(&g, 1)), unit(&part(&g, 3)));
            set(&mut self.exchange, (a, Q::parse(&part(&g, 2))?, b))?;
        }
        for g in take(
            slate,
            re!(
                lead!(),
                r"\b(?:exactly |precisely )?",
                number!(),
                " ?",
                length!(),
                r" (?:to|in|per|for|make|makes) (?:the|a|1|one|each|every) ",
                length!(),
                r"\b(?: exactly| precisely)?"
            ),
        ) {
            let (a, b) = (unit(&part(&g, 3)), unit(&part(&g, 2)));
            set(&mut self.exchange, (a, Q::parse(&part(&g, 1))?, b))?;
        }
        // Speed.
        for g in take(
            slate,
            re!(r"\b", number!(), r" ?(mph|km/h|kph|kmh)(?:\b|$)"),
        ) {
            let per = if part(&g, 2) == "mph" { "mile" } else { "km" };
            set(&mut self.speed, (Q::parse(&part(&g, 1))?, per.to_string()))?;
        }
        for g in take(
            slate,
            re!(
                r"\b",
                number!(),
                "[ -]?",
                length!(),
                "(?: ",
                each!(),
                r" | ?/ ?)(?:hour|hr|h)\b"
            ),
        ) {
            set(
                &mut self.speed,
                (Q::parse(&part(&g, 1))?, unit(&part(&g, 2))),
            )?;
        }
        // Fuel over a length, told either way round.
        for g in take(
            slate,
            re!(
                r"\b",
                number!(),
                " ?",
                fuel!(),
                r"\b(?: of ([a-z]+))?((?: [a-z']+){0,5}?)(?: (?:per|for every|for each|every|each|for|to|over) | ?/ ?)",
                number!(),
                " ?",
                length!(),
                r"\b"
            ),
        ) {
            clean(&part(&g, 4), &[]).then_some(())?;
            self.fuel = part(&g, 3);
            set(
                &mut self.burn,
                (
                    Q::parse(&part(&g, 1))?,
                    unit(&part(&g, 2)),
                    Q::parse(&part(&g, 5))?,
                    unit(&part(&g, 6)),
                ),
            )?;
        }
        for g in take(
            slate,
            re!(
                r"\b(?:per|for every|for each|every|each|over) ",
                number!(),
                " ?",
                length!(),
                r"\b,?((?: [a-z']+){0,5}?) ",
                number!(),
                " ?",
                fuel!(),
                r"\b(?: of ([a-z]+))?"
            ),
        ) {
            clean(&part(&g, 3), &[]).then_some(())?;
            self.fuel = part(&g, 6);
            set(
                &mut self.burn,
                (
                    Q::parse(&part(&g, 4))?,
                    unit(&part(&g, 5)),
                    Q::parse(&part(&g, 1))?,
                    unit(&part(&g, 2)),
                ),
            )?;
        }
        // Money for one unit of fuel, or for one hour.
        for g in take(
            slate,
            re!(
                r"(\$)?\b",
                number!(),
                "(?: ?([a-z]+))?(?: ",
                each!(),
                r" | ?/ ?)(?:(hour|hr|h)|",
                fuel!(),
                r")\b"
            ),
        ) {
            let currency = match (part(&g, 1).as_str(), part(&g, 3).as_str()) {
                ("$", "") => "$".to_string(),
                ("", word) if !word.is_empty() && clean(word, &[]) => unit(word),
                _ => return None,
            };
            let amount = Q::parse(&part(&g, 2))?;
            if part(&g, 4).is_empty() {
                set(&mut self.price, (amount, currency, unit(&part(&g, 5))))?;
            } else {
                set(&mut self.wage, (amount, currency))?;
            }
        }
        for g in take(
            slate,
            re!(
                r"\b(?:a|an|1|one|each|every) (?:(hour|hr)|",
                fuel!(),
                r")\b(?: of ([a-z]+))?((?: [a-z']+){0,4}?) (\$)?",
                number!(),
                r"(?: ?([a-z]+))?\b"
            ),
        ) {
            let currency = match (part(&g, 5).as_str(), part(&g, 7).as_str()) {
                ("$", _) => "$".to_string(),
                ("", word) if !word.is_empty() && clean(word, &[]) => unit(word),
                _ => return None,
            };
            clean(&part(&g, 4), &[]).then_some(())?;
            let amount = Q::parse(&part(&g, 6))?;
            if part(&g, 1).is_empty() {
                set(&mut self.price, (amount, currency, unit(&part(&g, 2))))?;
            } else {
                set(&mut self.wage, (amount, currency))?;
            }
        }
        // A length that is left is the distance.
        for g in take(slate, re!(r"\b", number!(), "[ -]?", length!(), r"\b")) {
            set(
                &mut self.distance,
                (Q::parse(&part(&g, 1))?, unit(&part(&g, 2))),
            )?;
        }
        Some(())
    }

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
}

/// More trips than the one told, or costs besides fuel and wage.
pub(super) fn besides(lower: &str) -> bool {
    re!(
        r"\b(?:daily|nightly|weekly|monthly|yearly|fortnight\w*|a day|a week|(?:for|in|over) the (?:week|month|year)|there and back|(?:drives?|drove|driving|driven|goes|comes|heads?|then) (?:back|home)|way (?:back|home)|return (?:leg|trip|journey|run)|round trip|commut\w+|ferry|ferries|tolls?|parking|convoy|fleet)\b"
    )
    .is_match(lower)
}

pub(super) fn solve(page: &Page, lower: &str) -> Option<String> {
    let hourly = lower.contains(" hour")
        || lower.contains("mph")
        || lower.contains("km/h")
        || lower.contains("/hour");
    let fuelled = lower.contains("litre") || lower.contains("liter") || lower.contains("gallon");
    if !hourly || !fuelled || matches!(page.form, Form::Json(_)) {
        return None;
    }
    if besides(lower) {
        return None;
    }
    let mut slates = page.slates();
    let mut trip = Trip::default();
    for slate in &mut slates {
        page::strike_all(
            slate,
            re!(r"\b(?:never|without|not) (?:once )?(?:changing|varying|altering)\b"),
        );
        trip.read(slate)?;
    }
    let (distance, measured) = trip.distance.clone()?;
    let (speed, per_hour) = trip.speed.clone()?;
    let (burned, fuel_unit, over, over_unit) = trip.burn.clone()?;
    let (price, currency, sold_by) = trip.price.clone()?;
    let (wage, paid_in) = trip.wage.clone()?;
    let positive = [distance, speed, burned, over, price, wage]
        .iter()
        .all(|q| q.positive());
    if !positive
        || currency != paid_in
        || fuel_unit != sold_by
        || trip
            .exchange
            .as_ref()
            .is_some_and(|(a, rate, b)| a == b || !rate.positive())
    {
        return None;
    }
    let hours = trip.convert(distance, &measured, &per_hour)?.div(speed)?;
    // The time alone may be asked for without the conversion being told.
    let fuel = trip
        .convert(distance, &measured, &over_unit)
        .and_then(|q| q.div(over)?.mul(burned));
    // The price must be for the fuel that is burned.
    const FUELS: &[&str] = &[
        "diesel",
        "petrol",
        "gas",
        "gasoline",
        "fuel",
        "lpg",
        "biodiesel",
        "ethanol",
        "kerosene",
        "oil",
    ];
    let named: Vec<&str> = page::words(lower)
        .filter(|w| FUELS.contains(w) && *w != "fuel")
        .collect();
    if named.iter().any(|w| named.first() != Some(w))
        || !trip.fuel.is_empty() && !FUELS.contains(&trip.fuel.as_str()) && !clean(&trip.fuel, &[])
    {
        return None;
    }
    // Statements: nothing left that could change the journey.
    let asks: Vec<&str> = page
        .sentences
        .iter()
        .zip(&slates)
        .filter(|(s, _)| s.asks)
        .map(|(_, slate)| slate.as_str())
        .collect();
    let [ask] = asks.as_slice() else {
        return None;
    };
    for (sentence, slate) in page.sentences.iter().zip(&slates) {
        let detour = page::words(slate).any(|w| DETOURS.contains(&w));
        if detour
            || !sentence.asks
                && !clean(
                    slate,
                    &[&["rate", "exactly", "all", "unit"], page::ORDER].concat(),
                )
        {
            return None;
        }
    }
    // The question: which costs, and in which money.
    let ask = re!(r"\b(?:driving|driver's|driver) time\b")
        .replace_all(ask, "driver")
        .into_owned();
    let ask = ask.as_str();
    // The fuel itself, or the time, may be asked for instead of the money.
    let money = re!(
        r"\b(?:cost|costs|price|pay|paid|pays|spend|spent|wage|wages|earn|earns|earned|money|bill|per|dollars?|euros?)\b|\$"
    );
    if let Some(c) = re!(
        r"^(?:[a-z ,]*#*[a-z ,]* )?how many ([a-z]+)(?: of ([a-z]+))? (?:does|do|did|will|is|are) "
    )
    .captures(ask)
    {
        let named = unit(c.get(1).map_or("", |m| m.as_str()));
        let of = c.get(2).map_or("", |m| m.as_str());
        let used = re!(r"\b(?:use|uses|used|burn|burns|burned|burnt|consume|consumes|consumed|need|needs|needed|require|requires|required|get through|go through)\b").is_match(ask);
        let lasting = re!(r"\b(?:take|takes|took|last|lasts|lasted|drive|drives|driven|driving|on the road|need|needed)\b").is_match(ask);
        let plain = !money.is_match(ask) && clean(ask, &["last"]) && named != currency;
        // It is asked of the vehicle. Asked of the trip, or of the driver, it
        // may take in more than the driving that was told.
        let vehicle = !re!(r"\b(?:do|does|did|will|is|are) (?:the|this|that|a|an|his|her|my|our|their|your|whole|entire|full|round|one)(?: (?:whole|entire|full|round))? ?(?:trips?|journeys?|legs?|runs?|tours?|routes?|drives?|hauls?|drivers?)\b").is_match(ask);
        if plain
            && vehicle
            && named == fuel_unit
            && used
            && (of.is_empty() || trip.fuel.is_empty() || of == trip.fuel || of == "fuel")
        {
            return render(fuel?, &page.form);
        }
        if plain && named == "hour" && lasting && of.is_empty() {
            return render(hours, &page.form);
        }
    }
    let (fuel_cost, pay) = (fuel?.mul(price)?, hours.mul(wage)?);
    let joining = [
        "total",
        "altogether",
        "together",
        "combined",
        "plus",
        "sum",
        "add",
        "adding",
        "added",
        "adds",
        "both",
        "all",
        "overall",
        "exactly",
    ];
    let other = page::words(ask).any(|w| {
        matches!(
            unit(w).as_str(),
            "l" | "gal" | "km" | "mile" | "hour" | "minute"
        ) || matches!(
            w,
            "time"
                | "long"
                | "far"
                | "fast"
                | "speed"
                | "distance"
                | "cheaper"
                | "save"
                | "saved"
                | "saving"
                | "profit"
                | "litres"
                | "hours"
                | "minutes"
        )
    });
    if other || !clean(ask, &joining) {
        return None;
    }
    for c in re!(r"\bhow many ([a-z]+)\b|\bin ([a-z]+)(?:$|,)").captures_iter(ask) {
        let named = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        if unit(named) != currency && !matches!(named, "total" | "all" | "full") {
            return None;
        }
    }
    let costly = re!(r"\b(?:cost|costs|come to|comes to|came to|total|altogether|spent|spend|bill|expense|expenses|sum|amount to|amounts to|add up to|adds up to|outlay|how much|how many)\b").is_match(ask);
    let whole = re!(r"\b(?:trip|journey|run|drive|haul|delivery|job|outing|ride)\b").is_match(ask);
    let fuel_asked =
        page::words(ask).any(|w| FUELS.contains(&w) || !trip.fuel.is_empty() && w == trip.fuel);
    let pay_asked = page::words(ask).any(|w| {
        matches!(
            w,
            "driver"
                | "drivers"
                | "pay"
                | "wage"
                | "wages"
                | "earnings"
                | "salary"
                | "remuneration"
                | "labour"
                | "labor"
                | "chauffeur"
        )
    });
    let joined =
        re!(r"\b(?:and|plus|combined|together|both|sum|add|added|adding|adds)\b").is_match(ask);
    let cost = match (fuel_asked, pay_asked) {
        (true, true) => fuel_cost.add(pay)?,
        (false, false) if whole && !joined => fuel_cost.add(pay)?,
        (true, false) if !joined => fuel_cost,
        (false, true) if !joined => pay,
        _ => return None,
    };
    if !costly {
        return None;
    }
    // Money that is not a whole amount has no single agreed spelling.
    cost.whole().and_then(|n| render(Q::int(n), &page.form))
}
