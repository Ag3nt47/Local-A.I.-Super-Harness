//! Clocks that gain or lose time at a steady rate after being set right.

use super::common::{clauses, clock, count, form, hhmm, label, plain, quantity, Form, Q};

struct Dial {
    name: String,
    /// Minutes shown per true minute.
    pace: Option<Q>,
    gains: bool,
    /// What it showed, and the true time, when last set right.
    shown: Q,
    set: Q,
}

struct Wall {
    dials: Vec<Dial>,
    /// True time of the latest thing that happened.
    now: Q,
}

impl Wall {
    fn dial(&self, name: &str) -> Option<usize> {
        let name = name
            .strip_prefix("clock ")
            .or(name.strip_prefix("watch "))
            .unwrap_or(name);
        if matches!(name, "it" | "the clock" | "the watch") {
            return (self.dials.len() == 1).then_some(0);
        }
        self.dials.iter().position(|d| d.name == name)
    }

    /// The true time of "P shows 19:00 that same day" or "the true time is 18:00".
    fn instant(&self, s: &str) -> Option<Q> {
        let c = re!(
            r"^(?:(.+?) (?:first )?(?:shows|reads|displays)|the (?:correct|true|real|actual) time is) (\d{1,2}:\d\d)(?: (?:on )?(?:that|the) same day| that day| later that day| that (morning|afternoon|evening|night))?$"
        )
        .captures(s)?;
        let face = clock(c.get(2)?.as_str())?;
        let fits = match c.get(3).map(|m| m.as_str()) {
            Some("morning") => face < 720,
            Some("afternoon") => (720..1080).contains(&face),
            Some("evening") | Some("night") => face >= 1020,
            _ => true,
        };
        fits.then_some(())?;
        let face = Q::int(face)?;
        let at = match c.get(1) {
            None => face,
            Some(name) => {
                let dial = self.dials.get(self.dial(name.as_str())?)?;
                dial.set.plus(face.minus(dial.shown)?.over(dial.pace?)?)?
            }
        };
        // Everything happens in order on the day the clocks were set.
        (at >= self.now).then_some(at)
    }

    fn reads(&self, index: usize, at: Q) -> Option<Q> {
        let dial = self.dials.get(index)?;
        dial.shown.plus(at.minus(dial.set)?.times(dial.pace?)?)
    }
}

/// What a drifting clock shows, or the true time, at a stated instant.
pub(super) fn drifting(lines: &[String]) -> Option<String> {
    let mut wall = None;
    let (mut expected, mut named) = (None, false);
    let mut rest = Vec::new();
    for s in lines {
        if let Some(c) = re!(
            r"^(?:(two|three|four|both) )?(?:(?:a|an|the|my) )?(?:([a-z]+) )?(clocks|watches|clock|watch),?(?: (.+?))?,? (?:are|were|is|was) (?:both |all |each )?set (?:to the (?:correct|right|true|exact) time|correctly|right) at (\d{1,2}:\d\d)$"
        )
        .captures(s)
        {
            if wall.is_some() || c.get(2).is_some_and(|m| !plain(m.as_str(), 1)) {
                return None;
            }
            let at = Q::int(clock(c.get(5)?.as_str())?)?;
            let several = c.get(3)?.as_str().ends_with('s');
            let mut names: Vec<&str> = c.get(4).map_or(Vec::new(), |m| clauses(m.as_str()));
            for name in &mut names {
                *name = name.strip_prefix("clock ").or(name.strip_prefix("watch ")).unwrap_or(name);
            }
            expected = match c.get(1).map(|m| m.as_str()) {
                Some("both") => Some(2),
                Some(word) => Some(usize::try_from(count(word)?).ok()?),
                None if !several && names.is_empty() => Some(1),
                None => None,
            };
            if !several && names.is_empty() {
                names.push("it");
            }
            let mut dials: Vec<Dial> = Vec::new();
            for name in names {
                if (name != "it" && !label(name)) || dials.iter().any(|d| d.name == name) {
                    return None;
                }
                dials.push(Dial {
                    name: name.to_string(),
                    pace: None,
                    gains: false,
                    shown: at,
                    set: at,
                });
            }
            named = !dials.is_empty();
            wall = Some((Wall { dials, now: at }, at));
        } else {
            rest.push(s.as_str());
        }
    }
    let (mut wall, origin) = wall?;
    let (mut asked, mut layout, mut reset) = (None, false, None);
    for s in rest {
        if let Some(found) = form(s) {
            if found != Form::Clock || layout {
                return None;
            }
            layout = true;
            continue;
        }
        // Nothing may follow the question except the reply layout.
        if asked.is_some() {
            return None;
        }
        if s.contains(" gains ") || s.contains(" loses ") || s.contains(" runs ") {
            let body = re!(r"^(?:from then on|after that|thereafter|from that moment on),? ")
                .replace(s, "");
            let body = re!(r",? (?:each |both |all )?at a (?:steady|constant|uniform) rate$")
                .replace(&body, "");
            for clause in re!(r", and |, while |, but |, | and | while ").split(&body) {
                let c = re!(
                    r"^(?P<who>.+?) (?P<way>gains|loses) (?:exactly )?(?P<n>\S+) (?P<unit>minutes?|seconds?) (?:in |for |over )?(?:every|each|per|an?) (?:true |real |actual |full )?(?P<span>hour|day)(?: of (?:true|real|actual) time)?$"
                )
                .captures(clause)
                .or_else(|| {
                    re!(
                        r"^(?P<who>.+?) runs (?:exactly )?(?P<n>\S+) (?P<unit>minutes?|seconds?) (?P<way>fast|slow) (?:in |for |over )?(?:every|each|per|an?) (?:true |real |actual |full )?(?P<span>hour|day)(?: of (?:true|real|actual) time)?$"
                    )
                    .captures(clause)
                })?;
                let name = c.name("who")?.as_str();
                let name = name
                    .strip_prefix("clock ")
                    .or(name.strip_prefix("watch "))
                    .unwrap_or(name);
                let index = match wall.dial(name) {
                    Some(index) => index,
                    None => {
                        // Names may come from this sentence only when the
                        // sentence that set the clocks gave none.
                        if !label(name) || named {
                            return None;
                        }
                        wall.dials.push(Dial {
                            name: name.to_string(),
                            pace: None,
                            gains: false,
                            shown: origin,
                            set: origin,
                        });
                        wall.dials.len() - 1
                    }
                };
                let amount = quantity(c.name("n")?.as_str())?;
                let per_unit = if c.name("unit")?.as_str().starts_with('s') {
                    60
                } else {
                    1
                };
                let unit = if c.name("span")?.as_str() == "day" {
                    1440
                } else {
                    60
                };
                let drift = amount.over(Q::int(per_unit * unit)?)?;
                let gains = matches!(c.name("way")?.as_str(), "gains" | "fast");
                let pace = if gains {
                    Q::ONE.plus(drift)?
                } else {
                    Q::ONE.minus(drift)?
                };
                let dial = wall.dials.get_mut(index)?;
                // A clock must still run forwards, and drift only once it is set.
                if dial.pace.is_some() || !pace.positive() || !amount.positive() || reset.is_some()
                {
                    return None;
                }
                dial.pace = Some(pace);
                dial.gains = gains;
            }
            continue;
        }
        if wall.dials.is_empty() || wall.dials.iter().any(|d| d.pace.is_none()) {
            return None;
        }
        // "When P shows 19:00, Q alone is reset ..." or the two halves swapped.
        let resetting = re!(
            r"^(?:at the instant|at the moment|when|as soon as|the moment)(?: that| when)? (?P<when>.+?),? (?:only )?(?:clock |watch )?(?P<who>[a-z]+) (?:alone |only )?is (?:then )?reset to the (?:correct|right|true|exact) time(?:,? (?:and|but) (?P<tail>.+))?$"
        )
        .captures(s)
        .or_else(|| {
            re!(
                r"^(?:only )?(?:clock |watch )?(?P<who>[a-z]+) (?:alone |only )?is (?:then )?reset to the (?:correct|right|true|exact) time (?:at the instant|at the moment|when|as soon as|the moment)(?: that| when)? (?P<when>.+?)(?:,? (?:and|but) (?P<tail>.+))?$"
            )
            .captures(s)
        });
        let carries_on = |s: &str, wall: &Wall, reset: Option<usize>| -> Option<()> {
            let c = re!(
                r"^(?:it )?(?:then )?(?:(?:goes on|carries on|continues|keeps on|keeps|still) (losing|gaining)|(?:goes on|carries on|continues) to (lose|gain))(?: time)? at (?:the same|that same|its old|its usual|its former) rate(?: as before)?$"
            )
            .captures(s)?;
            let gains = c.get(1).or(c.get(2))?.as_str().starts_with("gain");
            (wall.dials.get(reset?)?.gains == gains).then_some(())
        };
        if let Some(c) = resetting {
            let at = wall.instant(c.name("when")?.as_str())?;
            let index = wall.dial(c.name("who")?.as_str())?;
            let dial = wall.dials.get_mut(index)?;
            (dial.shown, dial.set) = (at, at);
            wall.now = at;
            reset = Some(index);
            if let Some(tail) = c.name("tail") {
                carries_on(tail.as_str(), &wall, reset)?;
            }
            continue;
        }
        if s.starts_with("it ") && !s.contains(", what ") {
            carries_on(s, &wall, reset)?;
            continue;
        }
        let (when, what) = if let Some(c) = re!(
            r"^what (?:time )?does (.+?) (?:show|read|display) (?:at the instant|at the moment|when|at the time)(?: that| when)? (.+)$"
        )
        .captures(s)
        {
            (c.get(2)?.as_str(), Some(c.get(1)?.as_str()))
        } else if let Some(c) = re!(
            r"^what is the (?:correct|true|real|actual) time (?:at the instant|at the moment|when)(?: that| when)? (.+)$"
        )
        .captures(s)
        {
            (c.get(1)?.as_str(), None)
        } else if let Some(c) = re!(
            r"^(?:at the instant|at the moment|when)(?: that| when)? (.+?), what (?:time )?does (.+?) (?:show|read|display)$"
        )
        .captures(s)
        {
            (c.get(1)?.as_str(), Some(c.get(2)?.as_str()))
        } else {
            let c = re!(
                r"^(?:at the instant|at the moment|when)(?: that| when)? (.+?), what is the (?:correct|true|real|actual) time$"
            )
            .captures(s)?;
            (c.get(1)?.as_str(), None)
        };
        let at = wall.instant(when)?;
        asked = Some(match what {
            Some(name) => wall.reads(wall.dial(name)?, at)?,
            None => at,
        });
    }
    if !layout || expected.is_some_and(|n| n != wall.dials.len()) {
        return None;
    }
    hhmm(asked?.whole()?)
}
