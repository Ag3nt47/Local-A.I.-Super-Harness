//! Two vehicles on one line between two places, with timed halts on the way.

use super::common::{hhmm, Form, Q};
use super::motion::{passing, Path, Train};
use super::read::{
    grounded, named, names, scan, timed, Found, Item, Kind, Line, Problem, Val, EVERYDAY,
};

/// Roles: `L` sets out, `H` halts, `z` never stops, `s` the same speed,
/// `m` meet, `a` arrive.
const ROLES: &[(&str, char)] = &[
    ("leaves", 'L'),
    ("leave", 'L'),
    ("departs", 'L'),
    ("depart", 'L'),
    ("sets out", 'L'),
    ("sets off", 'L'),
    ("set out", 'L'),
    ("set off", 'L'),
    ("pulls out", 'L'),
    ("starts out", 'L'),
    ("starts", 'L'),
    ("heads out", 'L'),
    ("heads off", 'L'),
    ("moves off", 'L'),
    ("is dispatched", 'L'),
    ("halts", 'H'),
    ("halt", 'H'),
    ("stops", 'H'),
    ("stop", 'H'),
    ("waits", 'H'),
    ("wait", 'H'),
    ("pauses", 'H'),
    ("pause", 'H'),
    ("is held", 'H'),
    ("held", 'H'),
    ("rests", 'H'),
    ("stands", 'H'),
    ("stationary", 'H'),
    ("without stopping", 'z'),
    ("without a stop", 'z'),
    ("without any stops", 'z'),
    ("without any stop", 'z'),
    ("with no stops", 'z'),
    ("with no stop", 'z'),
    ("with no halts", 'z'),
    ("without halting", 'z'),
    ("without a halt", 'z'),
    ("non-stop", 'z'),
    ("nonstop", 'z'),
    ("does not stop", 'z'),
    ("never stops", 'z'),
    ("makes no stops", 'z'),
    ("no stops", 'z'),
    ("the same speed", 's'),
    ("same speed", 's'),
    ("its original speed", 's'),
    ("its previous speed", 's'),
    ("its earlier speed", 's'),
    ("its former speed", 's'),
    ("the speed it had before", 's'),
    ("pass", 'm'),
    ("passes", 'm'),
    ("meet", 'm'),
    ("meets", 'm'),
    ("cross", 'm'),
    ("crosses", 'm'),
    ("reach", 'a'),
    ("reaches", 'a'),
    ("arrive", 'a'),
    ("arrives", 'a'),
    ("get to", 'a'),
    ("gets to", 'a'),
    ("pull into", 'a'),
    ("pulls into", 'a'),
    ("get into", 'a'),
    ("gets into", 'a'),
    ("one track for each direction", ' '),
    ("a separate track for each direction", ' '),
    ("a track for each direction", ' '),
    ("separate tracks", ' '),
    ("its own track", ' '),
    ("two tracks", ' '),
    ("each other", ' '),
    ("one another", ' '),
    ("the two", ' '),
    ("apart", ' '),
    ("and then", ' '),
    ("then", ' '),
];

const VOUCHED: &[&str] = &["after", "before", "double-track", "twin-track"];
const TRACKS: &[&str] = &["track", "tracks", "double-track", "twin-track"];
/// Words that would make the line more than two free-running vehicles.
const UNSOUND: &[&str] = &[
    "single",
    "single-track",
    "slows",
    "speeds",
    "accelerates",
    "returns",
    "back",
];

struct Rail {
    places: Vec<Vec<String>>,
    /// The words that name each vehicle, in the order they set out.
    titles: Vec<Vec<String>>,
    trains: Vec<Train>,
    length: Option<Q>,
    metric: Option<bool>,
}

/// The words between an article and the verb of setting out: "a freight train leaves".
fn title(line: &Line) -> Option<Vec<String>> {
    let verb = (0..line.toks.len()).find(|i| {
        ROLES
            .iter()
            .any(|(words, kind)| *kind == 'L' && words.split(' ').next() == Some(line.text(*i)))
    })?;
    let mut words = Vec::new();
    for i in (0..verb).rev() {
        let tok = line.toks.get(i)?;
        let text = tok.text.as_str();
        if !tok.word()
            || tok.stop
            || EVERYDAY.contains(&text)
            || matches!(text, "another" | "second")
        {
            break;
        }
        words.insert(0, text.to_string());
    }
    let plain = !words.iter().any(|w| super::read::risky(w));
    (words.len() <= 3 && plain).then_some(words)
}

impl Rail {
    fn vehicle(&self, line: &Line, at: usize) -> Found {
        let (index, name) = self
            .titles
            .iter()
            .enumerate()
            .find(|(_, name)| name.first().is_some_and(|w| w == line.text(at)))?;
        let mut len = 1;
        while name.get(len).is_some_and(|w| w == line.text(at + len)) {
            len += 1;
        }
        if len == name.len()
            && name.last().is_some_and(|w| w != "train")
            && line.text(at + len) == "train"
        {
            len += 1;
        }
        Some(('N', len, Val::N(i128::try_from(index).ok()?)))
    }

    fn scan(&self, line: &Line) -> super::read::Scan {
        scan(line, ROLES, |at| {
            if let Some((index, len)) = named(line, at, &self.places) {
                return Some(('P', len, Val::N(i128::try_from(index).ok()?)));
            }
            if line.text(at) == "it" {
                return Some(('I', 1, Val::None));
            }
            // "One track in each direction" counts tracks, and means two.
            let tracks = matches!(line.toks.get(at).map(|t| &t.kind), Some(Kind::Num(_)))
                && matches!(line.text(at + 1), "track" | "tracks" | "line" | "lines")
                && matches!(line.text(at + 2), "in" | "for" | "per" | "each");
            if tracks {
                return Some((' ', 1, Val::None));
            }
            self.vehicle(line, at).or_else(|| timed(line, at))
        })
    }

    /// Checks that a distance or speed is in the units used so far.
    fn unit(&mut self, line: &Line, item: &Item) -> Option<Q> {
        let metric = match line.toks.get(item.at).map(|t| &t.kind)? {
            Kind::Dist(_, metric) | Kind::Speed(_, metric) => *metric,
            _ => return None,
        };
        if *self.metric.get_or_insert(metric) != metric {
            return None;
        }
        item.q().filter(|q| q.positive())
    }

    /// A stop on the way: how long, where, and the speed afterwards.
    fn halt(&mut self, line: &Line, items: &[Item], who: usize) -> Option<()> {
        let kinds: String = items
            .iter()
            .filter(|m| !"HNI".contains(m.kind))
            .map(|m| m.kind)
            .collect();
        let halted = items.iter().any(|m| m.kind == 'H');
        if !halted || !re!(r"^(?:dkP?|kP?d)[vs]?$").is_match(&kinds) {
            return None;
        }
        let pick = |kind: char| items.iter().position(|m| m.kind == kind);
        let pause = items.get(pick('d')?)?.q().filter(|q| q.positive())?;
        let at = pick('k')?;
        let mark = self.unit(line, items.get(at)?)?;
        let from = self.trains.get(who)?.from;
        let near = match items.get(at + 1).filter(|m| m.kind == 'P') {
            Some(place) => {
                // "90 km from Alder", "30 km short of Dunsfold".
                let between: Vec<&str> = (items.get(at)?.at + 1..place.at)
                    .map(|i| line.text(i))
                    .collect();
                let tied = matches!(
                    between.as_slice(),
                    ["from"]
                        | ["out", "of"]
                        | ["short", "of"]
                        | ["before"]
                        | ["beyond"]
                        | ["past"]
                        | ["outside"]
                );
                tied.then_some(())?;
                place.index()?
            }
            None => {
                // "After 135 km" is measured from where the vehicle set out,
                // "20 km short of its destination" from the far end.
                let token = items.get(at)?.at;
                let far = line.has_any(&["destination", "short", "remaining", "terminus"]);
                let covered = [
                    "covering",
                    "covered",
                    "travelling",
                    "travelled",
                    "traveling",
                    "traveled",
                ];
                let own = line.before(token) == "after"
                    || matches!(line.text(token + 1), "into" | "along" | "out")
                    || line.has_any(&covered);
                match (far, own) {
                    (true, false) => usize::from(from == 0),
                    (false, true) => from,
                    _ => return None,
                }
            }
        };
        let onward = match pick('v') {
            Some(v) => Some(self.unit(line, items.get(v)?)?),
            None => None,
        };
        let mark = if near == from {
            mark
        } else {
            self.length?.minus(mark)?
        };
        let train = self.trains.get_mut(who)?;
        if train.halts.len() >= 6 {
            return None;
        }
        train.halts.push((mark, pause, onward));
        Some(())
    }

    /// A vehicle setting out: where from, which way, when and how fast.
    fn departure(&mut self, line: &Line, items: &[Item]) -> Option<()> {
        let cut = items
            .iter()
            .position(|m| "Hdk".contains(m.kind))
            .unwrap_or(items.len());
        let (head, tail) = items.split_at(cut);
        let kinds: String = head
            .iter()
            .filter(|m| m.kind != 'N')
            .map(|m| m.kind)
            .collect();
        let mut sorted: Vec<char> = kinds.chars().collect();
        sorted.sort_unstable();
        let sorted: String = sorted.into_iter().collect();
        if !matches!(sorted.as_str(), "@LPPv" | "@LPv") {
            return None;
        }
        let (mut from, mut to) = (None, None);
        for place in head.iter().filter(|m| m.kind == 'P') {
            let lead = line.before(place.at);
            let after_verb = head.iter().any(|m| m.kind == 'L' && m.at < place.at)
                && (lead != "from" && lead != "of")
                && line
                    .toks
                    .get(place.at.wrapping_sub(1))
                    .is_some_and(|t| t.word())
                && ROLES
                    .iter()
                    .any(|(w, k)| *k == 'L' && w.split(' ').next_back() == Some(lead));
            let slot = match lead {
                "from" | "of" => &mut from,
                "for" | "to" | "towards" | "toward" => &mut to,
                _ if after_verb => &mut from,
                _ => return None,
            };
            if slot.is_some() {
                return None;
            }
            *slot = Some(place.index()?);
        }
        let from = from.or(to.map(|t| 1 - t))?;
        if to.is_some_and(|t| t == from) || from > 1 {
            return None;
        }
        let pick = |kind: char| head.iter().find(|m| m.kind == kind);
        let speed = self.unit(line, pick('v')?)?;
        self.trains.push(Train {
            from,
            leaves: pick('@')?.n()?,
            speed,
            halts: Vec::new(),
            nonstop: false,
        });
        if !tail.is_empty() {
            self.halt(line, tail, self.trains.len() - 1)?;
        }
        Some(())
    }
}

/// When two vehicles heading towards each other pass, or when one arrives.
pub(super) fn line(problem: &Problem) -> Option<String> {
    let lines = &problem.lines;
    let far = |l: &Line| l.toks.iter().any(|t| matches!(t.kind, Kind::Dist(..)));
    if problem.form != Form::Clock || !lines.iter().any(far) {
        return None;
    }
    let mut rail = Rail {
        places: names(lines, None),
        titles: lines
            .iter()
            .filter(|l| l.clocks() == 1 && !l.asks)
            .filter_map(title)
            .collect(),
        trains: Vec::new(),
        length: None,
        metric: None,
    };
    let firsts: Vec<&String> = rail.titles.iter().filter_map(|t| t.first()).collect();
    let distinct = firsts
        .iter()
        .enumerate()
        .all(|(i, w)| !firsts.iter().skip(i + 1).any(|v| v == w));
    if rail.places.len() != 2 || !distinct || !(1..=2).contains(&rail.titles.len()) {
        return None;
    }
    // The length of the line is needed to place a stop measured from the far end.
    let mut asked = None;
    let mut claims = Vec::new();
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|i| {
        lines
            .get(*i)
            .is_some_and(|l| l.clocks() > 0 || l.spans() > 0 || l.asks)
    });
    for index in order {
        let line = lines.get(index)?;
        let found = rail.scan(line);
        if !found.safe(line, VOUCHED) || found.rest(line).any(|w| UNSOUND.contains(&w)) {
            return None;
        }
        let mut items = found.items.clone();
        let nonstop = items.iter().any(|m| m.kind == 'z');
        items.retain(|m| m.kind != 'z');
        let shape: String = items.iter().map(|m| m.kind).collect();
        if line.asks {
            let wh = line.has("when") || (line.has("what") && line.has_any(&["time", "moment"]));
            if asked.is_some()
                || !wh
                || !grounded(lines, line, &found, &["trains", "train", "vehicles"])
            {
                return None;
            }
            let who: Vec<usize> = items
                .iter()
                .filter(|m| m.kind == 'N')
                .filter_map(Item::index)
                .collect();
            asked = Some(if re!(r"^(?:m|NmN|NNm)$").is_match(&shape) {
                (who, None)
            } else if re!(r"^NaP$").is_match(&shape) {
                (who, items.last()?.index())
            } else if shape == "IaP" && rail.titles.len() == 1 {
                // "When does it arrive?" of the only vehicle there is.
                (vec![0], items.last()?.index())
            } else {
                return None;
            });
        } else if line.clocks() > 0 {
            if rail.trains.len() >= rail.titles.len() {
                return None;
            }
            // "... bound for Jarl, 200 miles away": the length of the line.
            let away = items
                .iter()
                .position(|m| m.kind == 'k' && line.text(m.at + 1) == "away");
            if let Some(at) = away {
                let after_place = at
                    .checked_sub(1)
                    .and_then(|i| items.get(i))
                    .is_some_and(|m| m.kind == 'P');
                if rail.length.is_some() || !after_place {
                    return None;
                }
                rail.length = Some(rail.unit(line, items.get(at)?)?);
                items.remove(at);
            }
            rail.departure(line, &items)?;
            rail.trains.last_mut()?.nonstop = nonstop;
        } else if matches!(shape.as_str(), "PPk" | "PkP" | "kPP" | "#PPk") {
            // "Two towns, ..." must be two.
            let count = items.iter().find(|m| m.kind == '#');
            count.is_none_or(|m| m.n() == Some(2)).then_some(())?;
            let ends: Vec<usize> = items
                .iter()
                .filter(|m| m.kind == 'P')
                .filter_map(Item::index)
                .collect();
            let length = rail.unit(line, items.iter().find(|m| m.kind == 'k')?)?;
            if rail.length.is_some() || ends.first() == ends.last() {
                return None;
            }
            rail.length = Some(length);
        } else if shape.contains('d') {
            // "It" is the vehicle described just before.
            let who = match items.iter().find(|m| m.kind == 'N') {
                Some(name) => name.index()?,
                None => rail.trains.len().checked_sub(1)?,
            };
            (!nonstop).then_some(())?;
            rail.halt(line, &items, who)?;
        } else if nonstop && shape == "N" {
            // "The express does not stop": checked against its halts later.
            claims.push(items.first()?.index()?);
        } else {
            let idle = shape.bytes().all(|b| b"NI".contains(&b)) && !nonstop;
            (idle && (index == 0 || line.has_any(TRACKS))).then_some(())?;
        }
    }
    for who in claims {
        rail.trains.get_mut(who)?.nonstop = true;
    }
    let length = rail.length?;
    if rail.trains.len() != rail.titles.len()
        || rail.trains.iter().any(|t| t.nonstop && !t.halts.is_empty())
    {
        return None;
    }
    let moment = match asked? {
        (who, Some(to)) => {
            let train = rail.trains.get(*who.first()?)?;
            if to == train.from {
                return None;
            }
            Path::of(train, length)?.arrives
        }
        (who, None) => {
            let [one, other] = rail.trains.as_slice() else {
                return None;
            };
            if one.from == other.from
                || who.first() != who.last() && who.len() != 2
                || who.len() == 1
            {
                return None;
            }
            if who.len() == 2 && who.first() == who.last() {
                return None;
            }
            passing(&Path::of(one, length)?, &Path::of(other, length)?, length)?
        }
    };
    hhmm(moment.whole()?)
}
