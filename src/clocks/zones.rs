//! A journey of timed legs between places whose clocks differ by fixed amounts.

use super::calendar::{weekday, weekday_title};
use super::common::{clock, form, hhmm, ordinal, plain, span, Form, Q};

struct Trip {
    traveller: String,
    places: Vec<String>,
    /// (a, b, minutes): the clocks of `a` are that far ahead of the clocks of `b`.
    gaps: Vec<(usize, usize, Q)>,
    legs: Vec<Option<Q>>,
    waits: Vec<Option<Q>>,
    /// Local minute of the week at the first departure.
    leaves: Option<i128>,
    vehicle: Option<String>,
}

impl Trip {
    fn place(&self, s: &str) -> Option<usize> {
        let s = s.strip_prefix("the ").unwrap_or(s);
        self.places.iter().position(|p| p == s)
    }

    fn pronoun(&self, s: &str) -> bool {
        matches!(s, "she" | "he" | "they") || s == self.traveller
    }

    fn vehicle(&mut self, s: &str) -> Option<()> {
        match &self.vehicle {
            Some(known) => (known == s).then_some(()),
            None => {
                self.vehicle = Some(s.to_string());
                plain(s, 1).then_some(())
            }
        }
    }

    fn leg(&mut self, index: usize, minutes: Q) -> Option<()> {
        let slot = self.legs.get_mut(index)?;
        if slot.is_some() || !minutes.positive() {
            return None;
        }
        *slot = Some(minutes);
        Some(())
    }

    /// "Kessby's clocks are always 5 hours ahead of Port Arlo's".
    fn gap(&mut self, clause: &str) -> Option<()> {
        let c = re!(
            r"^(?:the )?(?:clocks in |time in )?(.+?)(?:'s clocks|'s time| clocks| time)? (?:are|is|run|runs) (?:always |permanently |exactly |constantly )?(.+?) (ahead of|behind) (?:those in |the clocks in |clocks in |the time in )?(.+?)(?:'s clocks|'s time|'s| clocks| time)?(?: all year| all year round| throughout the year| at all times)?$"
        )
        .captures(clause)?;
        let (a, b) = (
            self.place(c.get(1)?.as_str())?,
            self.place(c.get(4)?.as_str())?,
        );
        let minutes = span(c.get(2)?.as_str())?;
        if a == b || minutes.negative() {
            return None;
        }
        let ahead = c.get(3)?.as_str() == "ahead of";
        let signed = if ahead {
            minutes
        } else {
            Q::ZERO.minus(minutes)?
        };
        self.gaps.push((a, b, signed));
        Some(())
    }

    /// Each place's clock relative to the first place, when the gaps agree.
    fn offsets(&self) -> Option<Vec<Option<Q>>> {
        let mut known: Vec<Option<Q>> = vec![None; self.places.len()];
        *known.first_mut()? = Some(Q::ZERO);
        for _ in 0..self.places.len() {
            for &(a, b, gap) in &self.gaps {
                match (known.get(a).copied()?, known.get(b).copied()?) {
                    (Some(x), Some(y)) if x.minus(y)? != gap => return None,
                    (Some(x), None) => *known.get_mut(b)? = Some(x.minus(gap)?),
                    (None, Some(y)) => *known.get_mut(a)? = Some(y.plus(gap)?),
                    _ => {}
                }
            }
        }
        Some(known)
    }
}

/// The local weekday and time at the end of a journey across time zones.
pub(super) fn journey(lines: &[String]) -> Option<String> {
    let mut trip = None;
    let mut route = None;
    for (index, s) in lines.iter().enumerate() {
        let Some(c) = re!(
            r"^([a-z]+) (?:flies|travels|goes|sails|rides|journeys|drives|is flying|is travelling|is traveling) from (.+?) to (.+)$"
        )
        .captures(s) else {
            continue;
        };
        if trip.is_some() {
            return None;
        }
        let mut places = vec![c.get(2)?.as_str().to_string()];
        for stop in re!(r",? and then (?:on )?to |,? then (?:on )?to ").split(c.get(3)?.as_str()) {
            if places.iter().any(|p| p == stop) {
                return None;
            }
            places.push(stop.to_string());
        }
        let traveller = c.get(1)?.as_str().to_string();
        if !(2..=6).contains(&places.len())
            || places.iter().any(|p| !plain(p, 3))
            || !plain(&traveller, 1)
        {
            return None;
        }
        let legs = places.len() - 1;
        route = Some(index);
        trip = Some(Trip {
            traveller,
            places,
            gaps: Vec::new(),
            legs: vec![None; legs],
            waits: vec![None; legs.saturating_sub(1)],
            leaves: None,
            vehicle: None,
        });
    }
    let mut trip = trip?;
    let last = trip.places.len() - 1;
    let (mut target, mut layout) = (None, false);
    for (index, s) in lines.iter().enumerate() {
        if route == Some(index) {
            continue;
        }
        if let Some(found) = form(s) {
            if found != Form::DayClock || layout {
                return None;
            }
            layout = true;
            continue;
        }
        if s.contains(" ahead of ") || s.contains(" behind ") {
            for clause in re!(r", and |, but |, while |, | and ").split(s) {
                trip.gap(clause)?;
            }
            continue;
        }
        if let Some(c) = re!(
            r"^(?:her|his|their|the) (first |only )?([a-z]+) (?:leaves|departs from|departs|takes off from|sets off from) (.+?) (?:at (\d{1,2}:\d\d) (?:on )?([a-z]+)|on ([a-z]+) at (\d{1,2}:\d\d))(?:,? \(?(.+?) time\)?)?,? (?:and (?:lasts|takes)|lasting|taking) (.+)$"
        )
        .captures(s)
        {
            if trip.leaves.is_some() || (c.get(1).is_none() && last != 1) {
                return None;
            }
            trip.vehicle(c.get(2)?.as_str())?;
            let from = trip.place(c.get(3)?.as_str())?;
            let at = clock(c.get(4).or(c.get(7))?.as_str())?;
            let day = weekday(c.get(5).or(c.get(6))?.as_str())?;
            // The departure time must be on the departure place's own clock.
            let local = c.get(8).is_none_or(|m| m.as_str() == "local" || trip.place(m.as_str()) == Some(0));
            if from != 0 || !local {
                return None;
            }
            trip.leaves = Some(day * 1440 + at);
            trip.leg(0, span(c.get(9)?.as_str())?)?;
            continue;
        }
        // The question names the clock to read and, perhaps, where she lands.
        let question = if let Some(c) = re!(
            r"^what (?:(?:are|is) the (?:local )?(?:day and time|weekday and time|day and local time|weekday and local time|day of the week and time)|(?:day and time|weekday and time) is it) in (.+?) when ([a-z]+) (?:lands|arrives|touches down|land|arrive|touch down)(?: there| in (.+))?$"
        )
        .captures(s)
        {
            Some((c.get(1), c.get(2), c.get(3)))
        } else if let Some(c) = re!(
            r"^on what (?:day|weekday)(?: of the week)? and at what time,? \(?(?:in )?(?:local|(.+?)) time\)?,? does ([a-z]+) (?:land|arrive)(?: there| in (.+))?$"
        )
        .captures(s)
        {
            Some((c.get(1), c.get(2), c.get(3)))
        } else {
            re!(r"^when does ([a-z]+) (?:land|arrive) in (.+?),? \(?(?:in )?(?:local|(.+?)) time\)?$")
                .captures(s)
                .map(|c| (c.get(3), c.get(1), c.get(2)))
        };
        if let Some((clock_place, who, landing)) = question {
            let lands = match landing {
                Some(m) => trip.place(m.as_str())?,
                None => last,
            };
            // "Local" time is the time where she lands.
            let shown = match clock_place {
                Some(m) => trip.place(m.as_str())?,
                None => last,
            };
            // Without a named landing place, only the final stop is unambiguous.
            let vague = landing.is_none() && shown != last;
            if target.is_some() || lands != last || vague || !trip.pronoun(who?.as_str()) {
                return None;
            }
            target = Some(shown);
            continue;
        }
        // "After a layover of 2 hours in Kessby, her second flight lasts ...".
        let after = re!(
            r"^after (?:an? (?:layover|stopover|wait|stop) of|waiting for|waiting) (.+?) in (.+?), (.+)$"
        )
        .captures(s)
        .or_else(|| {
            re!(r"^after an? (.+?) (?:layover|stopover|wait|stop) in (.+?), (.+)$").captures(s)
        });
        let rewritten;
        let s = match after {
            Some(c) => {
                rewritten = format!(
                    "{} waits {} in {} and {}",
                    trip.traveller,
                    c.get(1)?.as_str(),
                    c.get(2)?.as_str(),
                    c.get(3)?.as_str()
                );
                rewritten.as_str()
            }
            None => s.as_str(),
        };
        for clause in re!(r", and | and ").split(s) {
            if let Some(c) = re!(
                r"^([a-z]+) (?:then )?(?:waits for|wait for|waits|wait|has a layover of|has a stopover of|has a wait of|spends|stops for) (.+?) in (.+)$"
            )
            .captures(clause)
            {
                let stop = trip.place(c.get(3)?.as_str())?;
                let minutes = span(c.get(2)?.as_str())?;
                let named = trip.pronoun(c.get(1)?.as_str());
                let slot = trip.waits.get_mut(stop.checked_sub(1)?)?;
                if slot.is_some() || !named {
                    return None;
                }
                *slot = Some(minutes);
            } else {
                let c = re!(
                    r"^(?:then )?(?:her|his|their|the) ([a-z]+) ([a-z]+) (?:then )?(?:lasts|takes) (.+)$"
                )
                .captures(clause)?;
                let which = match c.get(1)?.as_str() {
                    "last" | "final" => i128::try_from(last).ok()?,
                    word => ordinal(word)?,
                };
                trip.vehicle(c.get(2)?.as_str())?;
                let index = usize::try_from(which - 1).ok().filter(|i| *i > 0)?;
                trip.leg(index, span(c.get(3)?.as_str())?)?;
            }
        }
    }
    let shown = target?;
    if !layout {
        return None;
    }
    let offsets = trip.offsets()?;
    let mut total = Q::ZERO;
    for part in trip.legs.iter().chain(&trip.waits) {
        total = total.plus((*part)?)?;
    }
    // Clocks at the place asked about, relative to those at the start.
    let shift = offsets.get(shown).copied()??;
    let local = Q::int(trip.leaves?)?.plus(total)?.plus(shift)?.whole()?;
    let day = weekday_title(local.div_euclid(1440))?;
    Some(format!("{day} {}", hhmm(local.rem_euclid(1440))?))
}
