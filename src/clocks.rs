//! Clock, calendar, work-rate and timetable problems with exact time arithmetic.
//! A tool reads the whole question, defers on anything it cannot account
//! for and answers only in the reply form the question states.

/// A lazily compiled pattern that start-up preparation can compile early.
macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<crate::harness::pattern::Regex> =
            std::sync::LazyLock::new(|| crate::harness::pattern::Regex::new($pattern).unwrap());
        warmable!(PATTERN);
        &*PATTERN
    }};
}

#[path = "clocks/calendar.rs"]
mod calendar;
#[path = "clocks/common.rs"]
mod common;
#[path = "clocks/crew.rs"]
mod crew;
#[path = "clocks/dates.rs"]
mod dates;
#[path = "clocks/desk.rs"]
mod desk;
#[path = "clocks/devices.rs"]
mod devices;
#[path = "clocks/dials.rs"]
mod dials;
#[path = "clocks/drift.rs"]
mod drift;
#[path = "clocks/flows.rs"]
mod flows;
#[path = "clocks/gang.rs"]
mod gang;
#[path = "clocks/guard.rs"]
mod guard;
#[path = "clocks/hops.rs"]
mod hops;
#[path = "clocks/layout.rs"]
mod layout;
#[path = "clocks/lexicon.rs"]
mod lexicon;
#[path = "clocks/motion.rs"]
mod motion;
#[path = "clocks/plain.rs"]
mod plain;
#[path = "clocks/rails.rs"]
mod rails;
#[path = "clocks/rates.rs"]
mod rates;
#[path = "clocks/read.rs"]
mod read;
#[path = "clocks/scan.rs"]
mod scan;
#[path = "clocks/shifts.rs"]
mod shifts;
#[path = "clocks/slip.rs"]
mod slip;
#[path = "clocks/tank.rs"]
mod tank;
#[path = "clocks/timetable.rs"]
mod timetable;
#[path = "clocks/trains.rs"]
mod trains;
#[path = "clocks/trip.rs"]
mod trip;
#[path = "clocks/vet.rs"]
mod vet;
#[path = "clocks/whole.rs"]
mod whole;
#[path = "clocks/words.rs"]
mod words;
#[path = "clocks/workdays.rs"]
mod workdays;
#[path = "clocks/yearly.rs"]
mod yearly;
#[path = "clocks/zones.rs"]
mod zones;

pub(super) fn solve(task: &str) -> Option<String> {
    // Every family works with clock times or asks for a date layout.
    let bytes = task.as_bytes();
    let timed = bytes.windows(4).any(|w| {
        matches!(w, [a, b':', c, d] if a.is_ascii_digit() && c.is_ascii_digit() && d.is_ascii_digit())
    });
    if !timed && !task.contains("YYYY") && !task.contains("yyyy") {
        return None;
    }
    let (family, answer) = first(task).or_else(|| second(task))?;
    let mut page = plain::Page::read(task)?;
    let sound = guard::sound(&page, task, family);
    (sound && vet::vetted(&mut page, SPEECH.get(family)?)).then_some(answer)
}

/// What a sentence without figures may speak of, family by family.
const FLOWS: &[&str] = &[
    "rate",
    "rates",
    "flow",
    "flows",
    "speed",
    "speeds",
    "pipe",
    "pipes",
    "tap",
    "taps",
    "hose",
    "hoses",
    "valve",
    "valves",
    "pump",
    "pumps",
    "drain",
    "inlet",
    "inlets",
    "outlet",
    "outlets",
    "conveyors",
    "hopper",
    "tank",
    "pool",
];
const PACES: &[&str] = &[
    "rate", "rates", "speed", "speeds", "pace", "paces", "work", "works",
];
const JOURNEYS: &[&str] = &[
    "clocks",
    "clock",
    "flight",
    "flights",
    "plane",
    "planes",
    "itinerary",
    "connection",
    "connections",
    "layover",
    "zones",
    "lands",
    "landed",
    "trip",
];
const CLOCKS: &[&str] = &[
    "clock",
    "clocks",
    "watch",
    "watches",
    "rate",
    "rates",
    "timer",
    "timers",
    "chronometer",
    "chronometers",
    "losing",
    "gaining",
    "loses",
    "gains",
    "wristwatches",
];
const CALENDAR: &[&str] = &["calendar", "year", "years"];
const DAYS: &[&str] = &["day", "days", "closures", "weekdays", "date"];
const TRACKS: &[&str] = &[
    "train",
    "trains",
    "track",
    "tracks",
    "direction",
    "directions",
    "line",
    "railway",
    "rail",
    "express",
    "stop",
    "stops",
];
const SERVICES: &[&str] = &[
    "departure",
    "departures",
    "service",
    "services",
    "connection",
    "connections",
    "bus",
    "buses",
    "train",
    "trains",
    "tram",
    "trams",
    "ferry",
    "ferries",
    "coach",
    "coaches",
    "boat",
    "boats",
    "transfer",
    "transfers",
    "route",
    "vehicle",
    "sailing",
    "journey",
    "trip",
    "vehicles",
];

/// What such a sentence may say of them.
const FLOWS_SAY: &[&str] = &[
    "fed",
    "filled",
    "fill",
    "fills",
    "filling",
    "emptied",
    "empty",
    "served",
    "supplied",
    "connected",
    "feed",
    "feeds",
    "used",
    "stay",
    "stays",
    "remain",
    "remains",
    "keep",
    "keeps",
    "kept",
    "going",
    "goes",
    "run",
    "runs",
    "running",
    "work",
    "works",
    "open",
    "opened",
    "closed",
    "shut",
    "turned",
    "switched",
    "off",
    "out",
    "full",
    "becomes",
    "touched",
    "changed",
    "changes",
    "left",
    "leaving",
    "throughout",
    "start",
    "starts",
    "started",
    "stop",
    "stops",
    "inflows",
    "outflow",
    "plus",
    "minus",
    "close",
    "closes",
    "occur",
    "already",
    "take",
    "empties",
    "break",
    "effects",
    "noticing",
    "supply",
    "bottom",
    "stopper",
    "too",
    "water",
];
const PACES_SAY: &[&str] = &[
    "start",
    "starts",
    "stop",
    "stops",
    "stopped",
    "resume",
    "resumes",
    "leave",
    "leaves",
    "permanently",
    "break",
    "breaks",
    "pause",
    "until",
    "finished",
    "complete",
    "completed",
    "ready",
    "done",
    "continue",
    "continues",
    "carry",
    "carries",
    "keep",
    "keeps",
    "kept",
    "going",
    "paint",
    "thereafter",
    "afterwards",
    "working",
    "individually",
    "side",
    "alone",
    "solo",
    "unassisted",
    "share",
    "build",
    "builds",
    "changes",
    "change",
    "speeds",
    "make",
    "makes",
    "take",
    "takes",
    "interruption",
    "off",
    "names",
    "long",
    "day",
    "over",
    "otherwise",
    "combine",
];
const JOURNEYS_SAY: &[&str] = &[
    "flies",
    "fly",
    "flying",
    "flew",
    "travels",
    "travel",
    "travelling",
    "travelled",
    "takes",
    "take",
    "trip",
    "runs",
    "run",
    "goes",
    "go",
    "going",
    "connection",
    "stop",
    "change",
    "changes",
    "changing",
    "planes",
    "aircraft",
    "flown",
    "via",
    "way",
    "sends",
    "send",
    "sending",
    "sail",
    "sails",
    "lands",
    "landed",
    "coming",
    "visit",
    "weekday",
    "local",
    "arrival",
    "day",
    "long",
    "journey",
    "refuelling",
    "stopover",
    "direct",
    "involved",
    "places",
    "place",
    "airports",
    "airport",
    "year",
];
const CLOCKS_SAY: &[&str] = &[
    "gains",
    "gain",
    "gained",
    "gaining",
    "loses",
    "lose",
    "losing",
    "lost",
    "keeps",
    "keep",
    "kept",
    "goes",
    "go",
    "went",
    "going",
    "on",
    "continues",
    "continue",
    "continued",
    "thereafter",
    "afterwards",
    "touched",
    "touch",
    "adjusted",
    "corrected",
    "reset",
    "fast",
    "slow",
    "too",
    "old",
    "usual",
    "still",
    "shows",
    "show",
    "made",
    "correction",
    "changes",
    "change",
    "stay",
    "stays",
    "remain",
    "remains",
    "left",
    "test",
    "under",
    "run",
    "runs",
    "working",
    "hang",
    "stand",
    "stands",
    "number",
    "own",
    "owned",
    "lie",
    "speed",
    "synchronised",
    "reading",
    "give",
    "carry",
    "carries",
];
const CALENDAR_SAY: &[&str] = &[
    "applies", "apply", "used", "normal", "ordinary", "usual", "standard", "rules", "everyday",
    "is", "held", "takes", "place", "annual", "leap", "use", "city", "town", "village",
];
const DAYS_SAY: &[&str] = &[
    "count",
    "counts",
    "counted",
    "counting",
    "included",
    "working",
    "repairs",
    "open",
    "days",
    "only",
    "itself",
    "not",
    "hand-in",
    "drop-off",
    "filing",
    "delivery",
    "lodging",
    "giving",
    "submission",
    "receipt",
    "arrival",
    "measurements",
    "zero",
    "excluded",
    "gives",
    "given",
    "received",
    "left",
    "sent",
    "lodged",
    "filed",
    "brought",
    "submitted",
    "delivered",
    "handed",
    "arrives",
];
const TRACKS_SAY: &[&str] = &[
    "stop", "stops", "separate", "parallel", "each", "own", "towards", "opposite", "use", "uses",
    "run", "runs", "travel", "travels", "make", "makes", "halt", "halts", "double", "without",
    "apart", "way",
];
const SERVICES_SAY: &[&str] = &[
    "go",
    "goes",
    "take",
    "takes",
    "get",
    "gets",
    "getting",
    "leaves",
    "leave",
    "leaving",
    "departs",
    "depart",
    "departing",
    "ready",
    "catch",
    "caught",
    "board",
    "boarded",
    "reach",
    "reaches",
    "arrive",
    "arrives",
    "make",
    "made",
    "exactly",
    "very",
    "minute",
    "earliest",
    "early",
    "earlier",
    "later",
    "quickly",
    "soon",
    "route",
    "link",
    "links",
    "chain",
    "travel",
    "needed",
    "journey",
    "still",
    "used",
    "provided",
    "visit",
    "going",
    "want",
    "need",
    "parts",
    "arrival",
    "exact",
    "passenger",
    "traveller",
    "commuter",
    "student",
    "visitor",
    "person",
    "lives",
    "use",
    "time",
];

/// What each family's words are, in the order both readers list their tools.
const SPEECH: [vet::Speech; 8] = [
    vet::Speech {
        words: &[tank::WORDS, tank::ON, tank::OFF, tank::GOES],
        job: false,
        still: false,
        said: whole::Said {
            nouns: FLOWS,
            deeds: FLOWS_SAY,
        },
        odd: tank::odd,
    },
    vet::Speech {
        words: &[gang::WORDS, gang::ON, gang::OFF, gang::GOES, gang::DONE],
        job: true,
        still: false,
        said: whole::Said {
            nouns: PACES,
            deeds: PACES_SAY,
        },
        odd: gang::odd,
    },
    vet::Speech {
        words: &[trip::WORDS, trip::WAITS],
        job: false,
        still: true,
        said: whole::Said {
            nouns: JOURNEYS,
            deeds: JOURNEYS_SAY,
        },
        odd: trip::odd,
    },
    vet::Speech {
        words: &[slip::WORDS],
        job: false,
        still: true,
        said: whole::Said {
            nouns: CLOCKS,
            deeds: CLOCKS_SAY,
        },
        odd: slip::odd,
    },
    vet::Speech {
        words: &[yearly::WORDS],
        job: false,
        still: true,
        said: whole::Said {
            nouns: CALENDAR,
            deeds: CALENDAR_SAY,
        },
        odd: yearly::odd,
    },
    vet::Speech {
        words: &[desk::WORDS, desk::OPEN, desk::SHUT],
        job: false,
        still: true,
        said: whole::Said {
            nouns: DAYS,
            deeds: DAYS_SAY,
        },
        odd: desk::odd,
    },
    vet::Speech {
        words: &[rails::WORDS],
        job: false,
        still: true,
        said: whole::Said {
            nouns: TRACKS,
            deeds: TRACKS_SAY,
        },
        odd: rails::odd,
    },
    vet::Speech {
        words: &[hops::WORDS, hops::CHANGES],
        job: false,
        still: true,
        said: whole::Said {
            nouns: SERVICES,
            deeds: SERVICES_SAY,
        },
        odd: hops::odd,
    },
];

/// The first reader: each tool knows the shape of every sentence it accepts.
fn first(task: &str) -> Option<(usize, String)> {
    let problem = read::read(task)?;
    // Each tool first looks for its own telling words, then answers only
    // when it can account for every sentence.
    type Tool = fn(&read::Problem) -> Option<String>;
    let tools: [Tool; 8] = [
        rates::cistern,
        crew::crew,
        zones::journey,
        drift::drifting,
        dates::recurring,
        workdays::workdays,
        trains::line,
        timetable::connections,
    ];
    let found = |(family, tool): (usize, &Tool)| Some((family, tool(&problem)?));
    tools.iter().enumerate().find_map(found)
}

/// The second reader, for wording the first does not know: each tool finds
/// the data it needs wherever it stands and must then account for the rest.
fn second(task: &str) -> Option<(usize, String)> {
    type Tool = fn(&mut plain::Page) -> Option<String>;
    let tools: [Tool; 8] = [
        tank::tank,
        gang::gang,
        trip::trip,
        slip::slip,
        yearly::yearly,
        desk::desk,
        rails::rails,
        hops::hops,
    ];
    let found =
        |(family, tool): (usize, &Tool)| Some((family, tool(&mut plain::Page::read(task)?)?));
    tools.iter().enumerate().find_map(found)
}

#[cfg(test)]
#[path = "clocks/misread.rs"]
mod misread;
#[cfg(test)]
#[path = "clocks/reworded.rs"]
mod reworded;
#[cfg(test)]
#[path = "clocks/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "clocks/voices.rs"]
mod voices;
