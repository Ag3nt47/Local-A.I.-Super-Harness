//! Minutes and stretches of a required window that no listed slot covers.

use super::talk::talks;
use super::{prose_from, Kind, Page, Prose, Sent};

/// Rule words that are part of any telling of this problem.
const BASE: &[&str] = &[
    "count",
    "counts",
    "counted",
    "counting",
    "add",
    "adds",
    "then",
    "next",
    "outside",
    "inside",
    "within",
    "beyond",
    "before",
    "after",
    "past",
    "both",
    "also",
    "each",
    "every",
    "other",
    "another",
    "same",
    "when",
    "if",
    "where",
    "while",
    "but",
    "too",
    "still",
    "whole",
    "between",
    "times",
    "once",
    "over",
    "floor",
    "overlap",
    "overlaps",
    "overlapped",
    "overlapping",
    "separate",
    "manned",
    "supervised",
    "attendance",
    "continuously",
    "unordered",
    "moment",
    "touching",
    "early",
    "clocks",
    "handover",
    "off",
    "distinct",
    "break",
    "closing",
];

const REFS: &[&str] = &[
    "shift", "slot", "minute", "gap", "hours", "period", "cover", "covered", "staffed", "entry",
    "rota", "list", "line", "time", "window", "session", "stretch", "spell", "interval", "stint",
    "answer", "reply",
];

struct Form {
    minutes_first: bool,
}

/// The slots in minutes, the words of their headers and those who took them.
type Slots<'a> = (Vec<(i128, i128)>, Vec<&'a str>, Vec<&'a str>);

/// Lines such as "Dev 12:05-13:30" or "12:05 to 13:30 Dev".
fn slots<'a>(page: &'a Page) -> Option<Slots<'a>> {
    let named = re!(
        r"(?i-u)^(?:[-*] +)?([a-z][a-z0-9 .'_-]{0,30}?)[\s,:|]+(\d{1,2}):(\d{2})\s*(?:-|to|until|till|,|\|)\s*(\d{1,2}):(\d{2})$"
    );
    let timed = re!(
        r"(?i-u)^(?:[-*] +)?(\d{1,2}):(\d{2})\s*(?:-|to|until|till)\s*(\d{1,2}):(\d{2})[\s,:|-]+([a-z][a-z0-9 .'_-]{0,30})$"
    );
    let clock = |h: &str, m: &str| -> Option<i128> {
        let (h, m) = (h.parse::<i128>().ok()?, m.parse::<i128>().ok()?);
        (h < 24 && m < 60 || h == 24 && m == 0).then_some(h * 60 + m)
    };
    let (mut found, mut people, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for line in &page.lines {
        let text = |c: &regex::Captures<'a>, i: usize| c.get(i).map_or("", |m| m.as_str());
        let (who, from, to) = if let Some(c) = named.captures(line) {
            (
                text(&c, 1),
                clock(text(&c, 2), text(&c, 3))?,
                clock(text(&c, 4), text(&c, 5))?,
            )
        } else if let Some(c) = timed.captures(line) {
            (
                text(&c, 5),
                clock(text(&c, 1), text(&c, 2))?,
                clock(text(&c, 3), text(&c, 4))?,
            )
        } else {
            rest.push(*line);
            continue;
        };
        // "Opening hours: 07:00-19:00" gives the window, not a slot.
        if re!(r"(?i-u)\b(?:hours|window|open|opening|period|session|required|needed|cover|shift time)\b").is_match(who) {
            rest.push(*line);
            continue;
        }
        // A slot that runs backwards would cross midnight; that is not this question.
        if from >= to || talks(who) || super::talk::turning(who) || who.split(' ').count() > 3 {
            return None;
        }
        found.push((from, to));
        people.extend(who.split(' ').filter(|w| w.len() > 1));
    }
    ((2..=100).contains(&found.len())).then_some((found, people, rest))
}

/// Ways of saying that no time is lost between two slots.
fn joined() -> &'static crate::harness::pattern::Regex {
    re!(
        r"(?-u)\b(?:no|not|without|never|isn't|doesn't|don't|is not|does not|do not)(?: \w+){0,4}? (?:gap|break|hole|stretch|interruption|interval|closure|lapse|void|outage|pause|uncovered minute|alone|empty|unattended|unstaffed|closed)\b|\bcontinuous(?:ly)?\b|\bunbroken\b|\b(?:stays?|remains?|is|counts? as) (?:still )?(?:covered|supervised|staffed|attended|manned|guarded|occupied)\b|\bstill covered\b|\bleave the \w+ open\b|\bthat's fine\b|\bnot a gap\b"
    )
}

/// True when the sentence says what happens where one slot ends as another
/// begins.
fn abuts(s: &Sent) -> bool {
    // A sentence with clock times is about the window, not about meeting slots.
    // unless it is one time told twice: "one ends 10:00, the next starts 10:00".
    let clocks: Vec<i128> = s
        .nums
        .iter()
        .filter(|n| n.kind == Kind::Clock)
        .map(|n| n.value)
        .collect();
    match clocks[..] {
        [] => {}
        [a, b] if a == b => {}
        _ => return false,
    }
    let same = s.has(re!(
        r"(?-u)\b(?:same|exact|exactly|very|precise) (?:the )?(?:minute|time|moment|instant)|\bat the minute\b|\bthe minute (?:that |at which )?(?:another|the next)\b"
    ));
    let ends = s.has(re!(r"(?-u)\b(?:end\w*|finish\w*|stops?|leaves?|clocks? off|(?:go|goes|went|comes?|came|signs?|signed) off)\b"));
    let starts = s.has(re!(r"(?-u)\b(?:start\w*|begin\w*|next|takes over|arrives?|clocks? on|(?:goes|went|comes?|came|signs?|signed) on)\b"));
    // "Handover on the same minute is not a gap."
    let hands = s.has(re!(
        r"(?-u)\b(?:hand(?:s|ing|ed)?[- ]?overs?|change[- ]?overs?|takeovers?)\b"
    ));
    same && (ends && starts || hands)
        || ends && starts && s.has(joined())
        || s.has(re!(
            r"(?-u)\bend to start\b|\bback[- ]to[- ]back\b|\btouching\b|\bend(?: time)? = (?:the )?next start\b|\bmeet\b"
        ))
}

/// Where a text first speaks of minutes.
fn minutes(text: &str) -> Option<usize> {
    re!(r"(?-u)\bmin(?:ute)?s?\b").find(text).map(|m| m.start())
}

fn form(prose: &Prose) -> Option<Form> {
    let mut found: Option<bool> = None;
    let mut seen = false;
    let asked = |s: &Sent| -> Option<bool> {
        // Which is spoken of first: the minutes, or how many stretches.
        let minute = minutes(&s.low).or_else(|| s.low.find("how long"))?;
        let count = re!(r"(?-u)\b(?:how many|number of|count)\b(?: \w+){0,3}? [a-z]+s\b")
            .find_iter(&s.low)
            .find(|m| !m.as_str().ends_with("minutes") && !m.as_str().ends_with("mins"))?
            .start();
        Some(minute < count)
    };
    for s in &prose.sents {
        let example = re!(r"(?-u)(?:^|[\s(])(\d+)/(\d+)(?:$|[\s).,])");
        let words = re!(r"(?-u)(?:^|[\s(])([a-z]+|\([a-z]+\))/([a-z]+|\([a-z]+\))(?:$|[\s).,])");
        let mut here = false;
        let mut order: Option<bool> = None;
        if let Some(c) = example.captures(&s.low) {
            for n in &s.nums {
                let inside = c
                    .get(0)
                    .is_some_and(|m| m.start() <= n.from && n.to <= m.end());
                if inside && n.kind == Kind::Plain {
                    s.use_num(n);
                }
            }
            here = true;
        }
        if let Some(c) = words.captures(&s.low) {
            let (a, b) = (
                c.get(1).map_or("", |m| m.as_str()),
                c.get(2).map_or("", |m| m.as_str()),
            );
            let minute = |w: &str| w.starts_with("minute") || w == "mins";
            order = match (minute(a), minute(b)) {
                (true, false) => Some(true),
                (false, true) => Some(false),
                // "(i)/(ii)", "a/b": the parts are told apart where they are set out.
                (false, false) => {
                    let part = |mark: &str| {
                        let mark = format!("({}) ", mark.trim_matches(['(', ')']));
                        prose.sents.iter().find_map(|t| {
                            let at = t.low.find(&mark)?;
                            let rest = t.low.get(at + mark.len()..)?;
                            let end = re!(r"(?-u)\((?:[a-h]|i+|\d)\) ")
                                .find(rest)
                                .map_or(rest.len(), |m| m.start());
                            rest.get(..end).map(|r| minutes(r).is_some())
                        })
                    };
                    match (part(a), part(b)) {
                        (Some(true), Some(false)) => Some(true),
                        (Some(false), Some(true)) => Some(false),
                        _ => None,
                    }
                }
                _ => return None,
            };
            order?;
            here = true;
        }
        if s.has(re!(r"(?-u)\bslash\b")) {
            here = true;
        }
        if !here {
            continue;
        }
        seen = true;
        // Failing a pattern such as "minutes/gaps", the sentence may say the order in words.
        let order = order.or_else(|| asked(s)).or_else(|| {
            let minute = minutes(&s.low)?;
            let other = re!(r"(?-u)\b(?:then|followed by|and then|second(?: number| figure| one| come\w*)?$|second the)\b").find(&s.low)?;
            Some(minute < other.start())
        });
        if let Some(order) = order {
            if found.is_some_and(|f| f != order) {
                return None;
            }
            found = Some(order);
        }
        s.takes(re!(r"(?-u)\b(?:only|just|first|then|second|total)\b"));
        s.touch(&["no", "not", "nothing"]);
    }
    if !seen {
        return None;
    }
    // An example alone follows the order of the question.
    let minutes_first = match found {
        Some(order) => order,
        None => {
            let mut orders = prose.sents.iter().filter_map(asked);
            let (first, None) = (orders.next()?, orders.next()) else {
                return None;
            };
            first
        }
    };
    Some(Form { minutes_first })
}

pub(super) fn solve(page: &Page) -> Option<String> {
    if !page.grids.is_empty() {
        return None;
    }
    let (mut found, people, rest) = slots(page)?;
    let prose = prose_from(rest.iter().copied())?;
    // The window: the only two clock times the wording gives.
    let mut times: Vec<i128> = Vec::new();
    for s in &prose.sents {
        let example = abuts(s);
        for n in s.open(Kind::Clock) {
            if example {
                s.use_num(&n);
                continue;
            }
            if !times.contains(&n.value) {
                times.push(n.value);
            }
            s.use_num(&n);
            s.touch(&["between", "from", "until", "whole", "over", "total"]);
        }
        s.takes(re!(r"(?-u)\b(?:they|it|bookings|shifts|times|slots|names|entries|periods)(?: is| are| were|'re|'s)(?: \w+)? in the order (?:they|people|we|it) (?:were |was |came )?\w*(?: them| it)?|\b(?:they|it|its|it's|they're|times|shifts|slots|bookings|entries)(?: is| are| were|'re|'s)? (?:all |a bit )?(?:jumbled|muddled|mixed)(?: up)?\b|\bout of order\b|^(?:first,? )?(?:put|sort|arrange) the (?:shifts|slots|times|bookings|periods|entries) (?:in(?:to)? order )?(?:of|by) (?:start|starting|their start)(?: time)?s?\b"));
        s.takes(re!(r"(?-u)\b(?:is|are|was|were) (?:meant|supposed) to be (?:on duty|staffed|covered|attended|manned|present|there|open|somebody|someone)\b"));
        s.takes(re!(
            r"(?-u)\b(?:in )?(?:a random|random|no (?:particular|special|specific|real|set|sensible)) order\b|\b(?:not|isn't|aren't) (?:listed |sorted |given |shown |arranged )?in (?:time|chronological|any|date|start[- ]time|clock) order\b|\b(?:not|isn't|aren't) (?:in )?(?:time order|sorted|ordered)\b|\b(?:not|isn't|aren't) in order\b"
        ));
    }
    let [a, b] = times[..] else {
        return None;
    };
    let (open, close) = (a.min(b), a.max(b));
    let form = form(&prose)?;
    // What is counted: time with nobody there, never time with somebody.
    let absent = re!(
        r"(?-u)\b(?:empty|unattended|unstaffed|unmanned|uncovered|unoccupied|unfilled|unsupervised|unguarded|vacant|there (?:was|is|were|had been) (?:nobody|no[- ]one)|(?:nobody|no[- ]one)(?: (?:at all|was|is|were|had been|actually|else))* (?:on|at|in|there|here|present|about|around|cover\w*|watch\w*|work\w*|mann?\w*|staff\w*|mind\w*|signed|rostered|available|to|looking|looked|sat|stood|answering|behind)\b|not (?:covered|staffed|manned|attended|occupied|filled)|closed|gaps?|holes?|without (?:any|a|anyone|cover)\b|(?:with )?no (?:\w+ )?(?:on|at|in|was|were|there|present|available|covering|covers?)|absent|left alone)\b"
    );
    let present = re!(
        r"(?-u)\b(?:staffed|covered|manned|attended|occupied|filled|full|someone|somebody|anyone|anybody)\b"
    );
    let asks = re!(
        r"(?-u)\b(?:how long|how many|number of|min(?:ute)?s?|count (?:of|the|how|up|each|every|separate|distinct))\b|\bcount$"
    );
    let mut gone = false;
    let mut counted = false;
    for s in &prose.sents {
        if abuts(s) {
            // "That's a gap", with no denial right before it.
            let said = re!(r"(?-u)\b(?:that's|thats|that is|it's|its|is|are|be|as|makes?|leaves?|still|call it) an? (?:\w+ )?(?:gap|hole|break)\b")
                .find_iter(&s.low)
                .any(|m| !re!(r"(?-u)\b(?:not|never|no|\w+n't|dont|doesnt|isnt|nobody)(?: \w+){0,3} $").is_match(s.before(m.start(), 40)));
            if said {
                return None;
            }
            // Meeting slots leave no gap; a wording that says they do is another problem.
            let joined = s.takes(joined());
            if joined == 0 {
                return None;
            }
            s.touch(&[
                "no", "not", "never", "next", "first", "count", "counts", "counted", "treat",
                "treated",
            ]);
            s.vouch();
            continue;
        }
        if s.has(re!(
            r"(?-u)\bonly\b[ -~]*\b(?:inside|within|during|between)\b[ -~]*\b(?:hours|window|period|times?|session)\b"
        )) {
            s.takes(re!(r"(?-u)\bonly\b"));
            s.touch(&[]);
        }
        // "Only time between 06:00 and 18:00 counts": the window said again.
        if s.nums.iter().filter(|n| n.kind == Kind::Clock).count() == 2 {
            s.takes(re!(r"(?-u)\bthroughout\b|\bthe whole time\b"));
            s.takes(re!(
                r"(?-u)\bonly (?:count )?(?:the )?(?:time|minutes|hours) (?:between|from|within)\b"
            ));
            let edges = re!(r"(?-u)\bbefore \d\d?:\d\d (?:or|and) after \d\d?:\d\d\b");
            if s.has(edges) {
                let waved = s.takes(re!(r"(?-u)\b(?:ignor\w+|disregard\w*|(?:does|do|is|are)(?: not|n't) (?:count|matter|counted)|irrelevant)\b"));
                if waved == 0 {
                    return None;
                }
            }
            s.takes(re!(
                r"(?-u)\bwhenever (?:it|we|they|the \w+)(?: is| are|'s|'re) open\b"
            ));
        }
        // Overlaps and slots that reach past the window change nothing.
        if s.has(re!(
            r"(?-u)\boverlap\w*|\b(?:same time|double[d]? up|unsorted|unordered)\b|\b(?:stick|run|spill|extend|fall|start|begin|end|finish|go|come|stay)\w*\b[ -~]{0,30}\b(?:beyond|outside|past|over|before|after|early|late)\b"
        )) {
            s.takes(re!(r"(?-u)\bdoubl\w+ up\b"));
            s.takes(re!(r"(?-u)\b(?:do|does|don't|doesn't|dont|doesnt)(?: not)?(?: really)? (?:matter|count|change|help)\b"));
            s.touch(&["sometimes", "first", "next", "outside", "either"]);
            if s.has(re!(r"(?-u)\boverlap\w*|\b(?:hours|window|session|opening|closing|we (?:open\w*|clos\w*))\b")) {
                s.vouch();
            }
        }
        // "Ignore any time worked outside the opening hours."
        let beyond = re!(
            r"(?-u)\b(?:time|times|anything|whatever|minutes|hours|work|cover)\b(?: \w+){0,3}? (?:outside|before|after|beyond) (?:of )?(?:(?:those|these|the|that|our|its|this) )?(?:\w+ )?(?:hours|window|opening|closing|session|period|times|it|that|this)\b"
        );
        if s.has(beyond) && s.nums.is_empty() {
            let waved = s.takes(re!(
                r"(?-u)\b(?:ignor\w+|disregard\w*|(?:do|does|is|are)(?: not|n't) (?:matter|count|counted|relevant|of interest)|irrelevant|makes? no difference|leave (?:it )?out)\b"
            ));
            if waved > 0 {
                s.touch(&[]);
                continue;
            }
        }
        if s.has(re!(r"(?-u)\b(?:two|several|more than one) (?:people|persons?|of them|\w+s)(?: \w+){0,4}? (?:at once|at the same time|together)\b")) {
            s.touch(&["still", "just"]);
        }
        if !asks.is_match(&s.low) && s.nums.is_empty() && s.has(absent) {
            s.touch(&[]);
            // "Find the parts of the day when there was nobody at the door."
            if s.has(re!(r"(?-u)\b(?:find|look for|see|spot|work out)\b[ -~]*\b(?:parts|times|periods|stretches|moments|gaps|when|how)\b")) {
                s.vouch();
            }
        }
        if !asks.is_match(&s.low) {
            continue;
        }
        // "First number: the minutes": it must be the order of the form.
        if let Some(c) =
            re!(r"(?-u)^(?:the )?(?:(first)|second) (?:number|figure|one|part)\b").captures(&s.low)
        {
            let minutes = s.has(re!(r"(?-u)\bmin(?:ute)?s?\b"));
            if minutes != (c.get(1).is_some() == form.minutes_first) {
                return None;
            }
            s.takes(re!(
                r"(?-u)^(?:the )?(?:first|second) (?:number|figure|one|part)\b"
            ));
        }
        // "How many minutes was somebody there, and how many gaps" asks for the other time.
        let told = absent
            .find_iter(&s.low)
            .any(|m| !m.as_str().starts_with("gap") && !m.as_str().starts_with("hole"));
        let none = s.takes(absent) > 0;
        gone |= none;
        // "How many minutes was a trainee on the till, and how many gaps".
        if !told
            && s.has(re!(r"(?-u)\bhow (?:long|many min(?:ute)?s)\b"))
            && s.has(re!(
                r"(?-u)\b(?:was|were|had|is|are) an? [a-z]+\b|\ban? [a-z]+ (?:was|were|is|are)\b"
            ))
        {
            return None;
        }
        if !told
            && s.has(re!(r"(?-u)\bhow (?:long|many min(?:ute)?s)\b|\bminutes\b"))
            && present.is_match(&s.low)
        {
            return None;
        }
        if re!(r"(?-u)\b(?:how many|number of|count)\b(?: \w+){0,3}? [a-z]+s\b")
            .find_iter(&s.low)
            .any(|m| !m.as_str().ends_with("minutes") && !m.as_str().ends_with("mins"))
        {
            counted = true;
        }
        s.touch(&["total", "sum", "add", "first", "then", "next"]);
    }
    if !gone {
        // The absence may be told in a sentence of its own.
        gone = prose.sents.iter().any(|s| !abuts(s) && s.takes(absent) > 0);
    }
    if !gone || !counted || open >= close {
        return None;
    }
    if prose.against(re!(
        r"(?-u)\b(?:quarter|half)[- ](?:of an )?hours?\b|\bsame (?:hour|day)\b|\b(?:night|day|morning|evening|early|late) (?:shifts?|slots?)\b|\bhow many (?:hours|days|people|shifts|slots)\b|\b(?:overlapping|long|longer|short|shorter|big|small|covered|staffed|full) (?:\w+ )?(?:gaps?|breaks?|stretch(?:es)?|periods?|intervals?|spells?|holes?)\b|\btotal as well\b|\b(?:and|plus) (?:a|the) total\b|\b(?:minutes|time uncovered) outside\b"
    )) {
        return None;
    }
    if !prose.denials(re!(
        r"(?-u)\b(?:should |must )?never be (?:empty|unattended|left)\b|\bdouble up\b|\b(?:do|does) not (?:make|leave|count as) an? (?:gap|hole|break)\b|\bno (?:gaps?|holes?|breaks?|stretch|intervals?|spells?)\b|\bnot an? (?:gap|hole|break)\b|\b(?:isn't|isnt|doesn't count as|doesnt count as) an? (?:gap|hole|break)\b|\b(?:not|never|don't|dont) (?:to )?(?:be |to be )?(?:counted|treated|taken|regarded|treat|count)(?: that| this| it)? as an? (?:gap|hole|break)\b|\b(?:nobody|no one|noone|no-one)\b(?: (?:was|were|is|being))?(?: (?:there|on|at|in|to|covering|behind))+\b|\b(?:no|without an?|without any) [a-z]+(?: [a-z]+)? (?:(?:was|were|is|being) )?(?:on|at|in|there|covers?|covering|while)\b|\bnot without an? [a-z]+\b|\b(?:didnt|didn't|did not)(?: today| yesterday| happen|$)"
    )) {
        return None;
    }
    if !prose.settled(BASE, REFS, &people) {
        return None;
    }
    found.sort_unstable();
    let (mut covered, mut empty, mut stretches) = (open, 0, 0);
    for (from, to) in found {
        let from = from.min(close);
        if from > covered {
            empty += from - covered;
            stretches += 1;
        }
        covered = covered.max(to.min(close));
    }
    if close > covered {
        empty += close - covered;
        stretches += 1;
    }
    Some(if form.minutes_first {
        format!("{empty}/{stretches}")
    } else {
        format!("{stretches}/{empty}")
    })
}
