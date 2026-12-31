//! The question as a page that a tool crosses out as it reads. A tool first
//! takes what its problem must have out of the whole question - the data in
//! whatever layout, the named roles, the reply form - and then checks what is
//! left over: no number, no name from the problem, no word of a variant it
//! does not solve, and no negation or condition that one of its own rules
//! does not explain close by.
use super::count;
use crate::harness::pattern::Regex;
use std::ops::Range;

/// Words that always make a tool defer when it has not read them itself:
/// another amount, another rounding, another kind of reply.
fn hard() -> &'static Regex {
    re!([
        r"\b(?:no|nothing|nobody|neither|none)(?: [a-z]+){0,3} (?:not|never|cannot)\b",
        r"\b(?:not|never) (?:be )?(?:not|never)\b",
        r"\ball (?:of )?(?:the |other |these )?[a-z]+ (?:can|may|are|is|must) ?(?:be )?(?:not|never)\b",
        r"\ball (?:of )?(?:the |other |these )?[a-z]+ cannot\b",
        r"\b(?:is|are|was|been|has|have|can|be|must|would|do|does|to) cannot\b",
        r"\bhave (?:not|never) to\b|\bhalf the\b|\bin turn\b|\band so on *[.?!;]",
        r"\b(?:first|second|third|last|next) (?:time|round|go)\b",
        concat!(
            r"\b(?:day (?:after|before)|less the|unless|except(?:ing)?|excluding|instead|otherwise|twice",
            r"|thrice|doubl(?:e|es|ed|ing)|tripl(?:e|es|ed|ing)|treble|halv(?:e|es|ed|ing)|percent(?:age)?",
            r"|discount(?:s|ed)?|tax(?:es|ed)?|surcharge|bonus|penalt(?:y|ies)|refund|rebate|average",
            r"|multipl(?:y|ied|ies)|subtract(?:ed|s)?|round(?:ed|ing)|round (?:up|down|off|to|it|the|your)",
            r"|nearest|roman|spel(?:l|led|t)|decimals?|fractions?|binary|hexadecimal|explain|explanation",
            r"|reasoning|justify|seldom|rarely|hardly|scarcely|barely|occasionally|sometimes|usually",
            r"|mostly|partly|almost|nearly|roughly|approximately|although|despite|second[- ](?:best",
            r"|shortest|cheapest|smallest|fewest|longest)|runner-up|dozens?|couple|tenth|quarters?|thirty",
            r"|forty|fifty|sixty|seventy|eighty|ninety|squared|cubed|square (?:of|root)|sum of the digits|",
            r"(?:in|as|using) (?:words|letters)|written out)\b",
        ),
    ])
}

/// Words that need one of the tool's own rules close by to explain them.
#[rustfmt::skip]
pub(super) const RISKY: &[&str] = &[
    "no", "not", "never", "nor", "neither", "none", "nothing", "nobody", "cannot", "without",
    "non", "if", "whenever", "whether", "assuming", "provided", "supposing", "suppose",
    "imagine", "pretend", "more", "less",
    "fewer", "than", "extra", "additional", "another", "further", "same", "different",
    "remaining", "rest", "again", "per", "limit", "limited", "half", "ignore", "ignoring",
    "skip", "skipped", "hundred", "thousand", "million", "hundreds", "thousands", "millions",
    "third", "fourth", "fifth", "sixth", "several",
];

/// Whether a count is a measure, as in "4 years", and so counts nothing
/// that a tool has listed.
pub(super) fn measured(after: &[String]) -> bool {
    #[rustfmt::skip]
    const MEASURES: [&str; 40] = [
        "years", "year", "months", "month", "weeks", "week", "days", "day", "hours", "hour",
        "minutes", "minute", "seconds", "second", "times", "percent", "km", "miles", "metres",
        "meters", "kg", "cm", "mm", "litres", "liters", "gallons", "old", "pounds", "dollars",
        "euros", "pence", "cents", "degrees", "o'clock", "am", "pm", "st", "nd", "rd", "th",
    ];
    after
        .first()
        .is_some_and(|next| MEASURES.contains(&next.as_str()))
}

/// Whether a name read from a list holds a word that no name has: "all
/// except the drill" and "not the drill" name nothing.
pub(super) fn no_name(name: &str) -> bool {
    #[rustfmt::skip]
    const NEVER: [&str; 44] = [
        "not", "no", "never", "except", "cannot", "without", "only", "half", "unless", "double",
        "twice", "after", "before", "when", "if", "any", "all", "each", "every", "than", "more",
        "less", "least", "most", "must", "may", "can", "one", "first", "last", "second", "other",
        "both", "either", "neither", "seldom", "once", "extra", "same", "and", "or", "but", "is",
        "are",
    ];
    words(name, 0).iter().any(|(_, word)| {
        let word = word.to_ascii_lowercase();
        NEVER.contains(&word.as_str()) || (word.len() > 1 && count(&word).is_some())
    })
}

/// Verbs that open an order to the solver, such as "Show your working".
#[rustfmt::skip]
const ORDERS: &[&str] = &[
    "reply", "respond", "answer", "give", "write", "output", "return", "provide", "state",
    "type", "use", "say", "print", "enter", "supply", "report", "express", "present", "show",
    "list", "include", "add", "describe", "name", "mark", "label", "sort", "prefix", "append",
    "format", "put", "do", "don't", "keep", "make", "begin", "start", "end", "finish", "count",
    "treat", "remember", "omit", "leave", "take", "exclude", "convert", "find", "determine",
    "compute", "calculate", "work", "tell", "send", "choose", "pick", "select", "identify",
    "draw", "prove", "check", "verify", "estimate", "what", "which", "how", "who", "why",
];

/// Orders that would change the task, unless a tool knows the phrase.
#[rustfmt::skip]
const CHANGES: &[&str] = &[
    "leave", "omit", "exclude", "treat", "remember", "keep", "make", "include", "add", "count",
    "convert", "begin", "start", "end", "finish", "take", "use", "put",
];

#[derive(Clone)]
pub(super) struct Page {
    raw: String,
    /// Lower case; everything a tool has accounted for reads as `#`.
    low: String,
    /// Lower case and never crossed out: where cues are looked for.
    seen: String,
    /// Where the reply form was read.
    reply_at: Vec<usize>,
}

/// The spans of a match, group by group.
pub(super) struct Found(Vec<Option<Range<usize>>>);

impl Found {
    pub(super) fn span(&self, group: usize) -> Option<Range<usize>> {
        self.0.get(group).cloned().flatten()
    }
}

fn blank(text: &mut String, pattern: &Regex) {
    let spans: Vec<Range<usize>> = pattern.find_iter(text).map(|m| m.range()).collect();
    for span in spans {
        let spaces = " ".repeat(span.len());
        text.replace_range(span, &spaces);
    }
}

/// The words of a text with their offsets from `base`.
pub(super) fn words(text: &str, base: usize) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (at, byte) in text.bytes().chain(std::iter::once(b' ')).enumerate() {
        let inside = byte.is_ascii_alphanumeric() || byte == b'\'';
        match (inside, start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                let word = text.get(from..at).unwrap_or("").trim_matches('\'');
                if !word.is_empty() {
                    let lead = text
                        .get(from..at)
                        .map_or(0, |all| all.len() - all.trim_start_matches('\'').len());
                    out.push((base + from + lead, word));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

impl Page {
    /// The question with layout marks blanked: bullets, list numbers,
    /// exercise headings and marks awarded.
    pub(super) fn new(task: &str) -> Option<Page> {
        if task.len() > 4096 {
            return None;
        }
        let mut raw: String = task
            .replace(['\u{2013}', '\u{2014}', '\u{2212}'], "-")
            .replace(['\u{2018}', '\u{2019}'], "'")
            .replace(['\u{201c}', '\u{201d}', '`'], "\"")
            .replace('\u{2192}', ">")
            .replace('\u{2022}', "*")
            .replace("**", "  ")
            .replace("e.g.", "eg  ")
            .replace("i.e.", "ie  ")
            .replace(['\t', '\r'], " ");
        if !raw.is_ascii() {
            return None;
        }
        // "A (2; none)": a semicolon in brackets ends no sentence.
        let split: Vec<usize> = re!(r"\([^()\n]{0,40};[^()\n]{0,40}\)")
            .find_iter(&raw)
            .flat_map(|m| {
                m.as_str()
                    .match_indices(';')
                    .map(|(at, _)| m.start() + at)
                    .collect::<Vec<_>>()
            })
            .collect();
        for at in split {
            raw.replace_range(at..at + 1, ",");
        }
        for marks in [
            // The rule under the heading of a table.
            re!(r"(?m)^[ |:+-]*-{3,}[ |:+-]*$"),
            re!(
                r"(?m)^ *(?:[-*+]|\d{1,2}[.)]|\((?:\d|[a-h]|i{1,3}|iv|v)\)|(?:[a-h]|i{1,3}|iv|v)\)) +"
            ),
            re!(r"(?mi)^ *(?:question|q|exercise|problem|puzzle) ?\d{1,3} ?[.:)]"),
            re!(r"(?i)\A *(?:(?:question|exercise|problem|puzzle) |q)\d{1,3}\b"),
            // "Suppose six towns are joined by" only sets the scene.
            re!(r"(?i)\A\s*(?:suppose|imagine|consider|picture)(?: that)?\b"),
            re!(r"(?i)\bone (?:more|last|other) thing\b"),
            re!(
                r"(?i)\b(?:requirement|rule|condition|constraint|note|part|question|fact) \d{1,2} ?[:.)]"
            ),
            re!(r"(?i)[\[(]\d{1,2} ?(?:marks?|points?|pts)[\])]"),
        ] {
            blank(&mut raw, marks);
        }
        let low = raw.to_ascii_lowercase();
        // A decimal number is not one any tool here can read.
        let bracketed = re!(r"\(\d+,\d+\)|\[[\d, ]+\]").replace_all(&low, "#");
        if re!(r"\d[.,]\d").is_match(&bracketed) {
            return None;
        }
        let mut page = Page {
            seen: low.clone(),
            low,
            raw,
            reply_at: Vec::new(),
        };
        // Asides about the asker's own trouble with the puzzle say nothing
        // about the puzzle.
        page.eat(re!([
            concat!(
                r"\b(?:i |we |one i |one we )?(?:can't|cannot|couldn't|could not|can never|never could) ",
                r"(?:quite |seem to |ever )?(?:crack|solve|figure (?:it |this )?out|work (?:it |this )?out|get",
                r" my head (?:a)?round)\b",
            ),
        ]));
        page.own(re!(
            r"\b(even) (?:when|if|though|so|through|via|by)\b|\badds? up\b|\b(?:first|second|next|last) question\b|\bfor the (?:first|second) part\b"
        ));
        Some(page)
    }

    pub(super) fn raw(&self) -> &str {
        &self.raw
    }

    pub(super) fn low(&self) -> &str {
        &self.low
    }

    pub(super) fn seen(&self) -> &str {
        &self.seen
    }

    pub(super) fn original(&self, span: Range<usize>) -> &str {
        self.raw.get(span).unwrap_or("")
    }

    pub(super) fn cross(&mut self, span: Range<usize>) {
        if self.low.get(span.clone()).is_some() {
            let marks = "#".repeat(span.len());
            self.low.replace_range(span, &marks);
        }
    }

    /// Blanks a word that only repeats itself inside a list.
    pub(super) fn unfold(&mut self, span: Range<usize>, word: &str) {
        let Some(text) = self.low.get(span.clone()) else {
            return;
        };
        let text = text.replace(&format!("{word} "), &" ".repeat(word.len() + 1));
        self.low.replace_range(span, &text);
    }

    /// Whether a span is still wholly unread.
    pub(super) fn standing(&self, span: Range<usize>) -> bool {
        self.low.get(span).is_some_and(|text| !text.contains('#'))
    }

    /// The first match of a lower-case pattern in what is unread, from
    /// `from` on; it is crossed out.
    pub(super) fn take_from(&mut self, pattern: &Regex, from: usize) -> Option<Found> {
        let found = self.peek_from(pattern, from)?;
        self.cross(found.span(0)?);
        Some(found)
    }

    pub(super) fn peek_from(&self, pattern: &Regex, from: usize) -> Option<Found> {
        let rest = self.low.get(from..)?;
        let caps = pattern.captures(rest)?;
        Some(Found(
            (0..caps.len())
                .map(|group| caps.get(group).map(|m| from + m.start()..from + m.end()))
                .collect(),
        ))
    }

    pub(super) fn take(&mut self, pattern: &Regex) -> Option<Found> {
        self.take_from(pattern, 0)
    }

    /// Crosses out every match and says how many there were.
    pub(super) fn eat(&mut self, pattern: &Regex) -> usize {
        let mut eaten = 0;
        while eaten < 64 && self.take(pattern).is_some() {
            eaten += 1;
        }
        eaten
    }

    /// Crosses out the tool's own uses of words that would otherwise be
    /// taken for a rule: the first group of each match, or all of it.
    pub(super) fn own(&mut self, pattern: &Regex) {
        let spans: Vec<Range<usize>> = pattern
            .captures_iter(&self.low)
            .filter_map(|found| found.get(1).or_else(|| found.get(0)))
            .map(|m| m.range())
            .collect();
        for span in spans {
            self.settle(span);
        }
    }

    /// Crosses out words that are accounted for without being data.
    pub(super) fn settle(&mut self, span: Range<usize>) {
        if self.low.get(span.clone()).is_some() {
            let marks = "~".repeat(span.len());
            self.low.replace_range(span, &marks);
        }
    }

    /// The sentences, as spans, with whether each is a question. A line
    /// break and a semicolon end a sentence as a full stop does.
    pub(super) fn sentences(&self) -> Vec<(Range<usize>, bool)> {
        let bytes = self.seen.as_bytes();
        let mut out = Vec::new();
        let mut start = 0;
        for (at, byte) in bytes.iter().enumerate() {
            let next = bytes.get(at + 1).copied();
            let ends = match byte {
                b'\n' | b';' => true,
                b'.' | b'?' | b'!' => next.is_none_or(|next| b" \n\"')".contains(&next)),
                _ => false,
            };
            if ends {
                if at > start {
                    out.push((start..at, *byte == b'?'));
                }
                start = at + 1;
            }
        }
        if start < bytes.len() {
            out.push((start..bytes.len(), false));
        }
        out
    }

    /// The sentence an offset lies in.
    pub(super) fn sentence(&self, at: usize) -> Range<usize> {
        self.sentences()
            .into_iter()
            .map(|(span, _)| span)
            .find(|span| span.start <= at && at <= span.end)
            .unwrap_or(at..at)
    }

    /// Whether the reply form was read in this sentence.
    pub(super) fn replies(&self, span: &Range<usize>) -> bool {
        self.reply_at.iter().any(|at| span.contains(at))
    }

    pub(super) fn seen_in(&self, span: Range<usize>) -> &str {
        self.seen.get(span).unwrap_or("")
    }

    /// Labels inside a sentence, as in "(a) ... (b) ..." or "the answer to
    /// (1)", are blanked once the data, which may use brackets, is read.
    pub(super) fn drop_labels(&mut self) {
        let labels: Vec<Range<usize>> = re!(r"\((?:\d|[a-h]|i{1,3}|iv|v)\)")
            .find_iter(&self.low)
            .map(|m| m.range())
            .collect();
        for span in labels {
            let spaces = " ".repeat(span.len());
            self.low.replace_range(span.clone(), &spaces);
            self.seen.replace_range(span, &spaces);
        }
    }

    /// Stated counts still standing, each with its offset and the two
    /// words after it. "one" counts nothing here.
    pub(super) fn counts(&self) -> Vec<(usize, usize, Vec<String>)> {
        let all = words(&self.low, 0);
        let mut out = Vec::new();
        for (index, (at, word)) in all.iter().enumerate() {
            let digits = word.len() <= 3 && word.bytes().all(|b| b.is_ascii_digit());
            let Some(value) = count(word).filter(|value| *value >= 2 || digits) else {
                continue;
            };
            let after = all
                .iter()
                .skip(index + 1)
                .take(3)
                .take_while(|(next, _)| {
                    self.low
                        .get(*at..*next)
                        .is_some_and(|gap| !gap.contains(['.', '?', ';', '\n', '#', ':']))
                })
                .map(|(_, next)| next.to_string())
                .collect();
            out.push((*at, value, after));
        }
        out
    }

    /// Crosses out a count word found by `counts`.
    pub(super) fn cross_word(&mut self, at: usize) {
        let len = self.low.get(at..).map_or(0, |rest| {
            rest.bytes()
                .take_while(|b| b.is_ascii_alphanumeric())
                .count()
        });
        self.settle(at..at + len);
    }
}

/// Words that single out a member of the data without its name ("the first
/// one", "one of them", "the longest") or change what was stated ("also",
/// "added", "an hour"). A tool crosses out its own uses of them; any other
/// may be a rule about something the tool has not placed.
fn singles_out() -> &'static Regex {
    re!([concat!(
        r"\b(?:first|second|last|next|former|latter|middle|top|bottom|edges?|(?:one|some|two|three",
        r"|half|most|many|few|none|either|any|each|both) of (?:the|them|these|those|its|his|her|their)",
        r"|[a-z]+(?:er|est) ones|(?:short|long|small|big|large|heavy|light|cheap|dear|expensive) ones",
        r"|others?|another|new|newly|already|again|added|adds?|adding|even|odd|optional|left out|left",
        r" behind|left over|taken up|gone up|went up|falls?|fell|rises?|rose|mondays?|tuesdays?",
        r"|wednesdays?|thursdays?|fridays?|saturdays?|sundays?|noon|midday|lunch|(?:an?|one|half an?) ",
        r"(?:minute|hour|day|week|month|second|km|kilomet(?:re|er)|mile|met(?:re|er)|kg|kilo|kilogram",
        r"|tonne|gram|litre|liter|gallon|pint|fee|charge|share|bonus|unit|turn|rest|break|pause|gap",
        r"|wait))\b",
    ),])
}

/// Superlatives, which a statement uses to single something out where a
/// question uses them for its goal, and words that add to what was said.
fn extremes() -> &'static Regex {
    re!([concat!(
        r"\b(?:additional|extra|also|too|as well|spare|largest|biggest|heaviest|smallest|lightest",
        r"|longest|shortest|cheapest|dearest|most (?:expensive|valuable|costly)|least (?:expensive",
        r"|valuable)|highest|lowest|greatest|widest|narrowest|busiest|oldest|newest|nearest|farthest",
        r"|furthest)\b",
    ),])
}

/// Words that can hold a rule wherever they stand: what is denied (a "not"
/// belongs to the verb before it) and what a hung-on clause opens with.
const TURNING: &str = r"\b(?:must|may|might|can|could|should|shall|ought|is|are|was|were|has|have|had|do|does|did|will|would|be|been) (?:not|never|no longer)\b|\bcannot\b|\b[a-z]+n't\b|\b(?:if|when|whenever|while|provided (?:that|the|no|he|she|it|they)|given that|assuming|counting|ignoring|leaving|leave|starting with|starting from|beginning|so that|so as|as long as|without|only|must|allowed|permitted|every (?:stop|place|one)|for (?:somebody|someone|anyone)|as (?:light|heavy|little|cheap|early|late)(?: [a-z~#]+)? as)\b";

/// Words that make a statement a rule: also what may or need be.
const RULING: &str = r"|\b(?:may|might|can|could|just|has to|have to|had to|having to|needs?|needed|should|shall|ought|allows?|permits?|forbid(?:s|den)?|prohibited|banned|requir(?:e|es|ed|ing)|always|every time|at least|at most|insists?|refuses?|until|before|after)\b";

/// In a question or an order.
fn turning() -> &'static Regex {
    re!(TURNING)
}

/// In a statement.
fn setting() -> &'static Regex {
    re!(&format!("{TURNING}{RULING}"))
}

/// Turns of phrase about the request itself, whatever the problem.
fn courtesies() -> &'static Regex {
    re!(
        r"\banswer (should|must|has to|needs to)\b|\b(should|must|has to|needs to) be (?:given|written|returned|stated|supplied)\b|\b(could) use a hand\b|\b(required|needed):|\b[a-z]+ (needed)\s*$|\b(only|just) (?:the |these |those |have |got |has )?[#~]|[#~] ?(only)\b|\b(need|just want|have) (?:to (?:know|find|work out|see|say)|[#~])|\bare (required) to (?:state|find|determine|give|calculate|work out)\b|\b(just) (?:want|wondering|curious|the)\b|\b(don't) (?:worry|know|mind|care|want|need)\b|\b(?:it's|it is|i'm|i am|that's|we're) (just)\b"
    )
}

/// Remarks that hold for any of the problems.
fn remarks() -> &'static Regex {
    re!([
        concat!(
            r"^(?:(?:so|ok|okay|and|then|quick|question|a|an|puzzle|problem|for|you|help|needed|wanted",
            r"|with|me|out|some|this|my|the|here|is|are|here's|thanks|thank|very|much|many|lot|in|advance",
            r"|again|hi|hello|hey|there|all|everyone|folks|please|just|wondering|i|wonder|any|appreciated",
            r"|welcome|would|be|cheers|good|luck|pick|gets|built|small|extension|count|how|many|routes|are",
            r"|possible|budgeting|homework|data|figures|numbers|details|facts|rules|list|setup|situation",
            r"|deal|what|know|have|it|goes)(?: |$))+$",
        ),
        concat!(
            r"^(?:my |the |our |your )?(?:goal|objective|aim|target|task|question|problem|subject|topic)",
            r"(?: is|:)",
        ),
        r"^values are (?:whole|positive|integer)",
        concat!(
            r"^(?:i|we|she|he|they) (?:want|would like|wish|need|hope|prefer)s?\b.*\b(?:fewest|as few",
            r"|smallest|least|minimum|shortest|quickest|cheapest|as little|as soon|most|largest|highest",
            r"|exact)\b",
        ),
        concat!(
            r"^i(?:'m| am) (?:writing|planning|preparing|doing|working on|stuck)(?: (?:up|to|with|on|out|a",
            r"|an|my|our|the|this|it|for|of|little|small|new|some|[a-z]+(?: [a-z]+)?)){1,6}$",
        ),
        r"^(?:i|we|you) (?:have|are given|get|consider)\b|^the table (?:shows|gives|lists)\b[^,]*$",
        r"^nothing else\b|\bwrite it\b|\bkeys\b",
        r"^count the (?:routes|paths|ways|number|different|distinct)\b",
        concat!(
            r"\b(?:fewest|as few (?:[a-z]+ )?as|(?:minimum|smallest|least)(?: possible)? number|highest",
            r" total|greatest total|as much as possible|as valuable as possible|(?:the |a )?(?:least",
            r"|minimum|lowest|smallest)(?: possible| total)* (?:cost|price|time|sum))\b",
        ),
        concat!(
            r"^(?:all |the )?[a-z]+ (?:are|is) (?:given |measured |stated )?in (?:kilometres|kilometers|km",
            r"|miles|metres|meters|minutes|hours|days|weeks|litres|pints|gallons|kg|tonnes)$",
        ),
    ])
}

/// What was read counts as one mark, however long: `#` with data in it,
/// `~` without.
fn shorten(statement: &str) -> String {
    re!(r"[#~]+(?:[ ,]*[#~]+)*|\s+")
        .replace_all(statement, |found: &regex::Captures| {
            let all = found.get(0).map_or("", |all| all.as_str());
            match (all.contains('#'), all.contains('~')) {
                (true, _) => "#",
                (_, true) => "~",
                _ => " ",
            }
        })
        .into_owned()
}

/// Whether the opening statement only sets the scene. It does when it says
/// how many of a thing there are and that count was read ("six towns", but
/// not "the two" or "two of them"), or when it is a bare title.
fn opens(statement: &str) -> bool {
    let title = re!([concat!(
        r"^[a-z]+(?: [a-z]+)? (?:data|question|problem|puzzle|exercise|schedule|plan|list|table",
        r"|register|inspection)(?: needed)?$",
    ),]);
    // "A team of six", "a pair of" and "the two of us" name a count too.
    let plain = re!(r"\b(?:an?|the) (?:team|crew|list|network|group|set|map|staff) of ~|^an? ~ of|\bjust the ~ of us\b")
        .replace_all(statement, "~");
    title.is_match(statement) || counts_things(&plain)
}

/// "Six towns" counts what the problem has; "the two" and "two of them"
/// point back at it and may tell something new.
fn counts_things(plain: &str) -> bool {
    let counted = re!(r"(?:^|[^a-z])~ (?:[a-z-]+ )?(?:[a-z]+[a-rt-z]s|classes|[a-z]+esses|grid|children|people|men|women)\b").is_match(plain);
    let pointing = re!([
        r"\b(?:result|answer|outcome)\b|\b(?:the|these|those|of|other|no) ~",
        r"~ (?:[a-z-]+ )?(?:this|his|its|as|yes|always|perhaps|days|years)\b",
        r"~ (?:ways|parts|halves|pairs|of|is|are|was|were|times?)\b",
    ])
    .is_match(plain);
    counted && !pointing
}

/// Whether a sentence is a heading: it leads up to a colon, or it names
/// the columns of a table.
fn titled(statement: &str) -> bool {
    let text = statement.trim();
    text.ends_with(':')
        || text.contains('|')
        || re!(r"^(?:[a-z]+(?: \([a-z ]+\))?, ){2,}[a-z]+(?: \([a-z ]+\))?$").is_match(text)
}

/// Whether each word that makes the statement a rule stands in a turn of
/// phrase the tool knows. In a phrase with groups only the groups count, so
/// a rule inside one of its gaps is not covered by it.
fn explained(statement: &str, words: &Regex, known: &Regex) -> bool {
    let statement = &shorten(statement);
    let mut open: Vec<Range<usize>> = words
        .find_iter(statement)
        .map(|word| word.range())
        .collect();
    for pattern in [known, courtesies()] {
        let mut from = 0;
        let mut turns = 0;
        while !open.is_empty() {
            let Some(found) = pattern.captures_at(statement, from) else {
                break;
            };
            let Some(all) = found.get(0) else {
                break;
            };
            for group in found.iter().skip(1).flatten() {
                open.retain(|word| word.start < group.start() || word.end > group.end());
            }
            // The gaps of a phrase are searched again for further ones.
            let Some(gap) = statement.get(all.start()..).and_then(|rest| rest.find(' ')) else {
                break;
            };
            from = all.start() + gap + 1;
            turns += 1;
            if turns > 80 {
                return false;
            }
        }
    }
    open.is_empty()
}

/// What a tool hands over for the check of the leftovers.
pub(super) struct Rules<'a> {
    /// What a question or an order must ask for to count as read.
    pub(super) asks: &'a Regex,
    /// Words of variants the tool does not solve.
    pub(super) deny: &'a Regex,
    /// Risky words that are harmless in this kind of problem.
    pub(super) free: &'a [&'a str],
    /// Statements without any of the data that change nothing. A statement
    /// after the first data must match these, or hold a phrase of `known`.
    pub(super) plain: &'a Regex,
    /// The turns of phrase in which this kind of problem states its rules.
    /// A "must", "may" or "only" outside of them is a rule of another kind.
    pub(super) known: &'a Regex,
    /// The tool's own rules: one of them near a risky word explains it.
    pub(super) licence: &'a Regex,
    /// Names from the problem; none may be left standing.
    pub(super) names: &'a [String],
}

/// Whether a lone capital letter is the article or the pronoun and not a
/// name: it stands before an ordinary lower-case word, and "A" also opens
/// its sentence, since inside one the article is not a capital.
pub(super) fn is_plain_letter(page: &Page, at: usize, names: &[String]) -> bool {
    #[rustfmt::skip]
    const PRONOUN: &[&str] = &[
        "need", "want", "am", "have", "would", "will", "like", "just", "also", "do", "don't",
        "can't", "cannot", "hate", "manage", "run", "walk", "go", "got", "wish", "care", "owe",
        "only", "really", "think", "know", "use", "mean", "must", "should", "could", "can", "was",
        "did", "had", "get", "take", "put", "give", "pay",
    ];
    // A name does these; an article never stands before them.
    #[rustfmt::skip]
    const VERBS: &[&str] = &[
        "needs", "need", "requires", "depends", "relies", "waits", "follows", "precedes", "takes",
        "lasts", "has", "have", "is", "was", "comes", "must", "can", "cannot", "can't", "starts",
        "begins", "ends", "finishes", "finished", "done", "complete", "completed", "over", "ready",
        "and", "or", "to", "before", "after", "once", "when", "until", "as", "may", "might",
        "should", "will", "does", "goes", "then", "with", "in", "for", "on", "at", "of", "by",
        "awaits", "unlocks", "enables", "leads", "first", "plus", "if", "are", "be", "alone",
        "itself", "only", "not", "never", "being", "having", "runs", "costs", "weighs", "gets",
    ];
    let raw = page.raw();
    let letter = raw.get(at..at + 1).unwrap_or("");
    let rest = raw.get(at + 1..).unwrap_or("");
    let Some(rest) = rest.strip_prefix(' ') else {
        return false;
    };
    let next: String = rest
        .chars()
        .take_while(|c| c.is_ascii_lowercase() || *c == '\'')
        .collect();
    match letter {
        "A" => {
            let before = raw.get(..at).unwrap_or("").trim_end_matches(' ');
            let opens = before.is_empty()
                || before.ends_with(['.', '?', '!', ':', ';', '\n', '(', '-', '"']);
            opens && next.len() > 1 && !VERBS.contains(&next.as_str())
        }
        "I" => {
            // "I must be preceded by E" speaks of a task.
            let sentence = page.sentence(at);
            let others = words(page.original(sentence.clone()), sentence.start)
                .iter()
                .any(|(other, word)| *other != at && names.iter().any(|name| name == word));
            PRONOUN.contains(&next.as_str()) && !others
        }
        _ => false,
    }
}

/// Whether an instruction to reply is about nothing but the reply. A
/// condition hung on it is still a condition: "in digits, if it rains".
fn fits_reply(page: &Page, span: &Range<usize>, statement: &str, rules: &Rules) -> bool {
    let hangs = re!([concat!(
        r"\b(?:if|unless|provided|except|while|until|after|before|where|ignoring|counting|assuming",
        r"|given|supposing|for somebody)\b",
    ),]);
    // The question itself may stand in the same sentence.
    let asks = re!(r"\b(?:what|how)\b|^\s*(?:and |then )?(?:which|find|determine)\b");
    // How often a value stands in a list: "repeating a value for each coin".
    let entries = re!([concat!(
        r"^(?: ?\b(?:in|which|with|and|a|the|each|every|any|one|value|coin|coins|used|is|it|i|she|he",
        r"|use|uses|pays|repeat|repeats|repeated|repeating|once|for|of|that|per|as|separate|separately",
        r"|entry|element|number|appears|appearing|listed|listing|writing|written|even|when|handed",
        r"|over)\b)+$",
    ),]);
    // How the figures are laid out: "alphabetically", "from big to small".
    let layout = re!([concat!(
        r"^(?:alphabetical|alphabetically|ascending|descending|increasing|decreasing|back|back|back",
        r"|back|back|back|back|back|back|back|high|low|highest|lowest|big|small|z|from|given|fine",
        r"|could|can|you|use|has|have|hold|whose|which|both|each|every|for|on|so|many|extra|except",
        r"|their|its|they|items?|total|thousands|hundreds|pounds|crowns|credits|points|hours|minutes",
        r"|weeks|km|miles|length|lengths|names?)$",
    ),]);
    let formal = |word: &str| {
        FORMAL.contains(&word)
            || about_reply().is_match(word)
            || layout.is_match(word)
            // "The chosen crate names", "the time in hours".
            || super::edges::theme(page, word)
    };
    let statement = &shorten(statement);
    let fits = statement.split([',', '(', ')', ';', ':']).all(|part| {
        let asked = rules.asks.is_match(part) && asks.is_match(part);
        asked || entries.is_match(part) || words(part, 0).iter().all(|(_, word)| formal(word))
    });
    let hung = statement
        .split([',', '(', ';'])
        .any(|part| hangs.is_match(part) && !rules.asks.is_match(part) && !part.contains('#'));
    let denied = re!(
        r"\b(?:has|have|are|is|be) (?:not|never)\b|\b(?:each|the) other\b|\bnow\b|\bthe back\b"
    )
    .is_match(page.seen_in(span.clone()));
    fits && !denied && (!hung || explained(statement, hangs, rules.known))
}

/// Clauses that say over again what the figures are.
fn restating() -> &'static Regex {
    re!([
        concat!(
            r"^(?:(?:the|their|its|these|this|his|her|each|every|with|some|all|delivery|resale|usefulness",
            r"|usefulness score|immediate|are|is|have|has|had|taking|takes?|needs?|needed|wants?|following",
            r"|of|in|for|from|one|it|a|an|as|follows|given|listed|shown|stated|below|here|where|quoted",
            r"|number|numbers|figures?|lengths?|distances?|durations?|weights?|costs?|times?|values?",
            r"|prices?|fees?|scores?|rating|predecessors?|prerequisites?|tasks?|jobs?|activit(?:y|ies)",
            r"|items?|machines?|cables?|roads?|paths?|paid|carrying|carry|what|would|me|how long|they|to",
            r"|begin|start|start to finish|possible|link|fixed|#|whose|points|worth|(?:km|kilomet(?:re",
            r"|er)s|miles|met(?:re|er)s|minutes|hours|days|weeks|months|seconds|kg|kilos|kilograms|tonnes",
            r"|grams|pounds|dollars|euros|crowns|furlongs|[#~]))(?: |$))+$",
        ),
        concat!(
            r"^(?:either |possibly |perhaps |maybe |directly or )*(?:directly|indirectly|~ through ~",
            r" [a-z]+|(?:directly or )?(?:through|via|by way of|over|passing through)(?: (?:any |each ",
            r"|every )?~(?: [a-z]+)?| [a-z]+ [a-z]+)?)(?:,? or indirectly)?$",
        ),
        r"^could use a hand$|^what is the ~ (?:of |days |weeks |hours |minutes |months )[a-z ~]+$",
        concat!(
            r"^whose [a-z]+ in (?:km|kilomet(?:re|er)s|miles|met(?:re|er)s|minutes|hours|days|weeks|months",
            r"|seconds|kg|kilos|kilograms|tonnes|grams|pounds|dollars|euros|crowns|furlongs|[#~]) (?:is",
            r"|are)$",
        ),
        r"^once it is in$|^giving each [a-z]+ as an? # of (?:km|miles|metres|[a-z]+)$",
        r"^# (?:values only|for both)$|^because (?:it is|they are) #(?: (?:promised|ordered|agreed))?$",
        r"^each holding a #$",
        r"^(?:~ (?:task|job|activity|step|stage) )?(?:kept|keeps|keeping) to its stated time$",
        r"^with the minutes each will take$",
        concat!(
            r"^(?:with|at|in|as|which take)(?: (?:the|each|these|their|preparation|thing's|real|following",
            r"|costs?|lengths?|distances?|prices?|weights?|times?|numbers?|of|in|digging|laying|name|score",
            r"|priority|weeks|days|hours|minutes|leagues|pounds|one|entry|per|coin|/|kg|#|~|after the",
            r" start|intersections|labelled))+$",
        ),
        r"^or ~ up(?:wards?)?$|^on (?:its own|in order)$",
        r"^of (?:a journey made up of these|a set of [a-z]+ that includes that) [a-z]+$",
        r"^to be paid exactly$",
        concat!(
            r"^without (?:making|extending|lengthening) the (?:total time|project|whole)(?: (?:bigger",
            r"|longer))?$",
        ),
        r"^with nothing given back$|^by [a-z]+ lines$",
        r"^without making (?:that|the [a-z]+(?: finish)?) any later$",
        r"^with the (?:[a-z]+'s )?[a-z]+ included$|^through further [a-z]+ if necessary$",
    ])
}

/// Whether a stretch brings data of its own: a row that pairs names and
/// figures, three and more that the page had not shown before, or one of
/// those said to be a size, a limit or a sum.
fn introduces(page: &Page, span: Range<usize>) -> bool {
    let low = page.low.get(span.clone()).unwrap_or("");
    let mut fresh = 0;
    re!(r"#(?:[# ,]*#)?").find_iter(low).any(|run| {
        let from = span.start + run.start();
        let raw = page.raw.get(from..span.start + run.end()).unwrap_or("");
        let telling = |word: &str| word.bytes().any(|b| b.is_ascii_digit() || b.is_ascii_uppercase());
        let all: Vec<(usize, &str)> = words(raw, from).into_iter().filter(|(_, word)| telling(word)).collect();
        let figures = all.iter().filter(|(_, word)| word.bytes().all(|b| b.is_ascii_digit())).count();
        fresh += all
            .iter()
            .filter(|(at, word)| !words(page.raw.get(..*at).unwrap_or(""), 0).iter().any(|(_, other)| other == word))
            .count();
        figures > 0 && all.len() > 1 || fresh > 2
    }) || fresh > 0
        && re!([
            concat!(
                r"\b(?:holds?|holding|hold up|carr(?:y|ies)|can take|takes? (?:at most|up to|a|#)|lifts?",
                r"|bears?|fits?|has|have|be) (?:up to |at most |maximum |no more than |more than |exceed ",
                r"|place for |room for |exactly |a load of (?:at most )?)?#",
            ),
            concat!(
                r"\b(?:capacity|capacities|limit|room|price|amount|load|rated|wide|length|given|exceed|has",
                r"|have)\b[a-z ,:~]*#",
            ),
            concat!(
                r"\b(?:limited to|loaded with|maximum of|stow|bring|gives|one for|that are all|disks with",
                r"|drums of|minutes of|rehearsals of|sold in|lengths of|weigh (?:no more than|over|more than)",
                r"|payment of) #",
            ),
            r"\bexactly #|\ban? (?:[a-z]+ )?#|\bone # |\bone of (?:capacity )?#|\bempty #|\bof # and #",
            r"~ (?:[a-z]+ )*(?:holding|are) # and #|\bfrom # to #|\b(?:in|de)creases [a-z]? ?#",
            r"# (?:cm|m|mm|minutes|kg|gb) (?:wide|each|long|and no more)|\b(?:here's|have to|are|jobs,) #$",
        ])
        .is_match(&shorten(low))
}

/// Whether a statement about data named before is a use of it known here:
/// a road that is closed, a line that is promised, a goal, a heading. All
/// its words must belong to such talk.
fn renews(page: &Page, statement: &str) -> bool {
    let cue = re!([
        concat!(
            r"\b(?:closed|shut|blocked|impassable|collapsed|(?:cannot|can't) (?:be used|use)|resurfaced",
            r"|resurfacing|re-roofed|without that|no longer open|out of use)\b",
        ),
        concat!(
            r"\b(?:mandatory|obligatory|compulsory|promised|signed|agreed|obliges|insists|under",
            r" construction|goes ahead|going in|begun work|paid the deposit|must be (?:included|built|laid",
            r"|used)|has to be (?:in|included|among|used)|(?:will )?be (?:laid|built) no matter|will be ",
            r"(?:laid|built)|has been ordered|must build)\b",
        ),
        concat!(
            r"\b(?:order|ordering|orders?|dependencies|rules?|constraints?|restrictions?|prerequisites",
            r"|restricted as follows|way the work fits together|order matters|required)\b[a-z ~]*[:,] ?#$",
        ),
        r"\b(?:prices?|costs?|limit|lengths?|distances?|weights?)\b[a-z ,]*#",
        r"\b(?:holds?|carr(?:y|ies)|takes?|lifts?|bears?|fits?) (?:at most|up to|no more than|#)",
        r"\b(?:shortest|cheapest|quickest|minimum)\b.*#",
        r"\b(?:get|go|walk|ride|drive|called|wants|moves?|starts?|start on) (?:to )?#",
        r"\b(?:is|are|goes) (?:either |always )?(?:from )?# (?:to|or) (?:to )?#|\bfrom # to #\b",
        r"^ ?# ?$|\blabelled #|\bno prerequisites$",
    ]);
    #[rustfmt::skip]
    const TALK: [&str; 220] = [
        "agree", "agreed", "agreement", "ahead", "allowed", "along", "among", "assumed", "at",
        "bag", "be", "because", "begun", "between", "blocked", "blocks", "boat", "bridge",
        "build", "buildings", "builds", "built", "called", "can't", "cannot", "case", "cheapest",
        "chosen", "city", "closed", "collapsed", "commitment", "committed", "company",
        "completed", "compulsory", "connecting", "constraint", "constraints", "construction",
        "contract", "cost", "costs", "council", "crawling", "currently", "decided", "definite",
        "definitely", "dependencies", "deposit", "destination", "dijkstra", "distance", "due",
        "each", "either", "else", "event", "every", "existing", "explorer", "few", "find", "fits",
        "flooded", "flooding", "following", "follows", "footpath", "further", "goes", "going",
        "grid", "having", "hold", "holds", "huts", "impassable", "important", "include",
        "included", "insists", "instruction", "intersections", "islands", "item", "items", "job",
        "jobs", "kind", "kinds", "known", "labelled", "laid", "landslide", "lane", "law", "lay",
        "laying", "lift", "lifts", "line", "link", "links", "local", "looking", "lorry", "main",
        "mandatory", "matter", "matters", "mayor", "metres", "most", "must", "my", "national",
        "neighbour", "network", "nobody", "nodes", "notice", "now", "obligatory", "obliged",
        "obliges", "old", "only", "opened", "order", "ordered", "ordering", "out", "owing",
        "paid", "parade", "part", "pass", "passable", "pen", "permitted", "places", "plan",
        "position", "positions", "precedence", "price", "prices", "project", "promised", "raft",
        "ranger", "re", "reason", "repair", "repairs", "required", "restricted", "restriction",
        "restrictions", "resurface", "resurfaced", "resurfacing", "roadworks", "roofed", "route",
        "routes", "rucksack", "rule", "rules", "run", "section", "set", "shortest", "shut",
        "signed", "so", "split", "sponsor", "stages", "starting", "stations", "step", "steps",
        "storm", "street", "subject", "substations", "task", "tasks", "team", "temporarily",
        "thing", "think", "today", "together", "towns", "track", "trail", "trailer", "trains",
        "truck", "until", "use", "used", "van", "vertices", "villages", "volunteers", "wants",
        "warns", "weather", "weigh", "weighs", "weight", "whatever", "without", "work", "works",
    ];
    let wrong = re!(r"\bboth be\b|\bdone with\b|\bnot\b|\bnever\b|\bif\b");
    // "Prices in thousands:" heads the list, and "70 kg" is all there is.
    let heads = re!([
        r"\b(?:costs?|prices?|priced|costed)\b[^#]*#\)?(?:,? are(?: as follows)?)?:$",
        r"^~? ?(?:empty )?#(?: [a-z]+)?(?:, (?:empty|to be paid exactly))?:?$",
        r"^(?:from )?# to #,? (?:or|and) (?:from )?# to #$",
    ]);
    heads.is_match(statement)
        || cue.is_match(statement)
            && !wrong.is_match(statement)
            && words(statement, 0)
                .iter()
                .all(|(_, word)| TALK.contains(word) || neutral(page, word))
}

/// The clauses after the first of a statement that hold none of its data
/// and are more than a phrase that carries the clause before them on. In a
/// question the first one counts too: "without the smallest coin, how many".
fn clauses(page: &Page, span: &Range<usize>, asking: bool) -> Vec<String> {
    let joint = re!(r"[,:;()]| - | (?:and|but|while) ");
    let text = page.low.get(span.clone()).unwrap_or("");
    let seen = page.seen_in(span.clone());
    let leads = !re!([
        concat!(
            r"^\s*(?:please|then|now|so|and|also|kindly)?,? ?(?:what|how|which|whose|~ things|can|could",
            r"|tell|find|choose|give|determine|work out|pick|select|state|report|compute|calculate|list",
            r"|subject to that|during that time|counting from the moment work starts)\b",
        ),
    ]).is_match(&shorten(text));
    // A clause that only carries on: how much, in what unit, of what.
    let carries = re!([concat!(
        r"^(?:at (?:the )?(?:very )?least|at (?:the )?(?:minimum|least|lowest|smallest)(?: possible)?",
        r"(?: total)? (?:cost|price|length)|as many of each as (?:you|we|i|they|he|she) (?:like|want",
        r"|need|please)|(?:in|as) (?:how many )?(?:(?:whole|nautical) )?(?:(?:tens|hundreds|thousands)",
        r" of )?(?:kilometres|kilometers|km|miles|metres|meters|minutes|hours|days|weeks|months|litres",
        r"|liters|pints|gallons|kg|kilos|grams|tonnes|cm|mm|pounds|crowns|dollars|euros|cents|pence|#",
        r"|~)|in which (?:the |all |every )*[a-z-]+(?: [a-z]+)? can be (?:finished|completed|done)|",
        r"(?:or |to )(?:fill|empty) (?:a|one|either|any) [a-z]+(?: completely| up| to the brim)?|or",
        r" make one [a-z]+ empty|or pour (?:from )?one [a-z]+ into the ~|with one (?:number|entry) ",
        r"(?:for each|for every|per) coin|at the (?:cost|price)s? shown(?: in #)?|or ~ (?:north|east",
        r"|up|right)|with each item's (?:weight|value)|with (?:the |their )?(?:lengths?|costs?|prices?",
        r"|times?|durations?|weights?|values?|distances?)(?: of each(?: [a-z]+)?)? in (?:nautical )?",
        r"(?:kilometres|kilometers|km|miles|metres|meters|minutes|hours|days|weeks|litres|kg|crowns",
        r"|pounds|dollars|euros|#|~))$",
    ),]);
    let mut out = Vec::new();
    let mut from = None;
    // The comma and brackets of a point are no joints.
    let inside = |m: &regex::Match| {
        let before = seen
            .get(..m.start())
            .unwrap_or("")
            .ends_with(|c: char| c.is_ascii_digit());
        let after = seen
            .get(m.end()..)
            .unwrap_or("")
            .trim_start()
            .starts_with(|c: char| c.is_ascii_digit());
        match m.as_str() {
            "," => before && after,
            "(" => after,
            ")" => before,
            _ => false,
        }
    };
    let ends = joint
        .find_iter(seen)
        .filter(|m| !inside(m))
        .map(|m| (m.start(), m.end()))
        .chain([(seen.len(), seen.len())]);
    for (end, next) in ends {
        let at = match from.replace(next) {
            Some(at) => at,
            None if asking && end < seen.len() && leads => 0,
            None => continue,
        };
        let part = shorten(text.get(at..end).unwrap_or(""));
        let part = part.trim();
        let part = part.strip_prefix("so ").unwrap_or(part);
        // A word crossed out with the data is not data itself.
        let data = part.contains('#')
            && page
                .raw
                .get(span.start + at..span.start + end)
                .is_some_and(|raw| {
                    raw.bytes()
                        .any(|b| b.is_ascii_digit() || b.is_ascii_uppercase() || b == b'"')
                });
        let brief = part.split(' ').count() < 3
            && words(part, 0).iter().all(|(_, word)| {
                FORMAL.contains(word)
                    || about_reply().is_match(word)
                    || neutral(page, word) && !shifting().is_match(word)
            })
            || re!(r"^(?:not? more|in brackets|lasting|at best|at most|~ questions|questions)$")
                .is_match(part);
        if !data && !part.is_empty() && !brief && !carries.is_match(part) {
            out.push(part.to_string());
        }
    }
    out
}

/// Plain words that can still move a figure: "for the day after".
pub(super) fn shifting() -> &'static Regex {
    re!([concat!(
        r"^(?:within|without|days?|after|before|until|if|once|when|end|ends|over|up|down|back|half",
        r"|other|out|own|then|than|same|less|more|largest|smallest)$",
    ),])
}

/// Words about the figures that go into a reply.
fn about_reply() -> &'static Regex {
    re!([concat!(
        r"^(?:keys?|values?|numbers|entry|entries|per|coins?|appears?|times|used|sorted|selected",
        r"|chosen|names|holding|listing|order|ordered|quotes|chosen|selected|packed|present|presents?",
        r"|figures?|real|pattern|bare|written|write|giving|eg|combination|shillings|and|under|with",
        r"|having|like|but|both|handed|over|out)$",
    ),])
}

/// Words that put no condition on anything.
#[rustfmt::skip]
pub(super) const NEUTRAL: [&str; 429] = [
    "'s", "a", "about", "above", "accepted", "activities", "after", "algorithm", "all", "along",
    "also", "an", "and", "any", "anyone", "anything", "are", "as", "asks", "at", "available",
    "away", "back", "be", "because", "been", "before", "beforehand", "begin", "begun", "behind",
    "being", "below", "between", "bike", "block", "blocks", "boat", "both", "brim", "brings",
    "brought", "builder", "buildings", "by", "cable", "cables", "can", "care", "carried",
    "carries", "carry", "carrying", "certain", "chambers", "changes", "client", "club", "comes",
    "complete", "completed", "completely", "completes", "condition", "connected", "connector",
    "consisting", "contents", "continuing", "continuously", "coordinates", "counts", "covered",
    "crawled", "customer", "date", "day", "days", "deals", "debt", "delay", "destination",
    "direct", "directly", "do", "does", "dollars", "done", "down", "drain", "drivable", "drive",
    "dry", "each", "east", "either", "empties", "empty", "emptying", "end", "enough", "entire",
    "entirely", "entry", "event", "ever", "every", "everything", "exact", "excess", "experiment",
    "farms", "ferry", "fibre", "fill", "filling", "fills", "find", "fine", "finish", "finished",
    "fit", "fixed", "follow", "follows", "footpath", "footpaths", "for", "freely", "friend",
    "friends", "from", "full", "fully", "game", "get", "getting", "given", "go", "goes", "going",
    "got", "graduations", "graph", "grass", "grid", "ground", "had", "hand", "handed", "handled",
    "handles", "happens", "has", "hate", "have", "he", "heat", "helpers", "helping", "her",
    "here", "hiked", "him", "his", "hold", "holding", "holds", "home", "hook", "hour", "house",
    "how", "i", "i'd", "i'm", "i've", "if", "in", "independent", "indirectly", "inside",
    "integer", "intermediate", "interrupted", "interruptions", "into", "is", "it", "it's", "item",
    "items", "its", "itself", "joined", "just", "keep", "keeps", "kept", "kilometres", "km",
    "know", "known", "laid", "least", "length", "lengths", "like", "likes", "limit", "list",
    "listed", "little", "long", "lots", "made", "make", "many", "market", "may", "maybe",
    "mentioned", "miles", "minimum", "money", "move", "moves", "moving", "much", "my",
    "necessary", "need", "needed", "neither", "network", "never", "no", "nobody", "non", "north",
    "not", "nothing", "number", "numbers", "obviously", "occupies", "of", "office", "on", "one",
    "onto", "open", "operate", "or", "other", "our", "out", "over", "own", "pack", "packed",
    "packet", "paid", "pair", "pairs", "parallel", "part", "passages", "path", "paths", "payer",
    "people", "performed", "performs", "perhaps", "piece", "pieces", "pipe", "pipes", "planning",
    "player", "plentiful", "plenty", "possible", "possibly", "pour", "poured", "pouring", "pours",
    "preemption", "preemptive", "prepare", "prepared", "price", "product", "progress", "pump",
    "pumping", "reachable", "ready", "receiving", "recorded", "refit", "rely", "renovation",
    "resort", "returned", "ride", "rideable", "rides", "right", "river", "road", "roads",
    "routes", "run", "s", "sail", "same", "scheduling", "sees", "sell", "servers", "set",
    "settle", "several", "she", "shown", "since", "single", "sink", "sister", "skiers", "slide",
    "slides", "so", "somehow", "soon", "source", "south", "spring", "start", "started", "state",
    "station", "staying", "step", "steps", "stop", "stopped", "stopping", "store", "stream",
    "such", "sum", "supply", "swim", "system", "table", "taken", "tap", "team", "than", "that",
    "the", "their", "them", "then", "there", "these", "they", "those", "through", "time", "tip",
    "tipping", "to", "total", "track", "travel", "travels", "tunnels", "undersea", "until", "up",
    "usable", "use", "useful", "uses", "using", "value", "very", "volunteers", "waiting",
    "walkable", "walked", "walker", "walks", "want", "wants", "was", "waste", "water", "way",
    "we", "we've", "weighted", "weights", "well", "west", "what", "when", "where", "which",
    "whichever", "while", "who", "whole", "whose", "will", "with", "work", "workers", "works",
    "would", "writing", "written", "yard", "you",
];

/// Whether a word is harmless: a plain one, a name for people at work, or
/// one the problem uses elsewhere too.
pub(super) fn neutral(page: &Page, word: &str) -> bool {
    let word = word.strip_suffix("'s").unwrap_or(word);
    NEUTRAL.contains(&word)
        || super::jobs::WORKERS.contains(&word)
        || words(page.seen(), 0)
            .iter()
            .filter(|(_, other)| super::same_noun(other.strip_suffix("'s").unwrap_or(other), word))
            .count()
            > 1
}

/// Whether a statement is a rule or a remark known here. What the phrases
/// leave of it must be words that carry no condition, or words the problem
/// uses elsewhere too: "each worker does one task at a time and rests".
fn recognised(page: &Page, statement: &str, rules: &Rules) -> bool {
    let mut left = statement.as_bytes().to_vec();
    let mut known = false;
    for pattern in [rules.plain, rules.known, remarks()] {
        let mut from = 0;
        while let Some(found) = pattern.find_at(statement, from) {
            known = true;
            // A phrase may end inside a word, as in "marking(s)".
            let rest = statement.get(found.end()..).unwrap_or("");
            let end = found.end()
                + rest
                    .find(|c: char| !c.is_ascii_alphanumeric())
                    .unwrap_or(rest.len());
            left.get_mut(found.start()..end)
                .into_iter()
                .flatten()
                .for_each(|byte| *byte = b' ');
            let Some(gap) = statement
                .get(found.start()..)
                .and_then(|rest| rest.find(' '))
            else {
                break;
            };
            from = found.start() + gap + 1;
        }
    }
    let left = String::from_utf8_lossy(&left);
    // A word in a gap of a phrase: "can be walked in one direction" fits
    // "can be packed in one box" but for the nouns and the verb.
    let spelt = |word: &str| {
        [rules.plain, rules.known, remarks()].iter().any(|pattern| {
            let source = pattern.as_str();
            source.match_indices(word).any(|(at, _)| {
                let before = source.get(..at).unwrap_or("");
                let opens =
                    before.ends_with("\\b") || !before.ends_with(|c: char| c.is_ascii_alphabetic());
                let after = source.get(at + word.len()..).unwrap_or("");
                let closes = after.starts_with("s?")
                    || !after.starts_with(|c: char| c.is_ascii_alphabetic());
                opens && closes
            })
        })
    };
    // Whoever acts may be somebody new: "the bank keeps any excess".
    let actor = re!(r"^(?:(?:an?|the|our|my|that|neither|either|~) )+([a-z]+)|^i'm (?:[a-z]+ (?:an? )?(?:little )?)?([a-z]+)|^([a-z]+s) (?:can|may) ").captures(statement).and_then(|found| found.iter().skip(1).flatten().next()).map(|m| m.start());
    let gaps = words(statement, 0).iter().all(|(at, word)| {
        let word = word.strip_suffix("'s").unwrap_or(word);
        Some(*at) == actor || neutral(page, word) || spelt(word)
    });
    known
        && words(&left, 0).iter().all(|(at, word)| {
            let word = word.strip_suffix("'s").unwrap_or(word);
            Some(*at) == actor || neutral(page, word)
        })
        && gaps
}

/// The check of the leftovers, after a tool has crossed out all it read.
pub(super) fn sound(page: &Page, rules: &Rules) -> bool {
    // "Must not not start" was read, and says nothing sure.
    let doubled = re!([
        r"\b(?:not|never|cannot) (?:be )?(?:not|never|cannot)\b",
        r"\b(?:until|before|after|from|the|a|by) (?:not|never|cannot)\b",
    ]);
    // "Except U requires Q" and "22 half ducats" were read past, too.
    let changed = re!([
        r"\b(?:twice|thrice|double)\b|\bhalf [a-z]+s\b",
        r"\bexcept [a-z] (?:needs|requires|depends|follows|comes|after|must|waits)\b",
    ]);
    if doubled.is_match(&page.seen)
        || changed.is_match(&page.seen)
        || hard().is_match(&page.low)
        || rules.deny.is_match(&page.low)
    {
        return false;
    }
    let mut started = false;
    for (span, question) in page.sentences() {
        let unread = page.low.get(span.clone()).unwrap_or("");
        let left = words(unread, span.start);
        let all = words(page.seen_in(span.clone()), span.start);
        for (at, word) in &left {
            if word.bytes().any(|b| b.is_ascii_digit()) {
                return false;
            }
            if count(word).is_some_and(|value| value != 1) {
                return false;
            }
            let spelt = page.original(*at..*at + word.len());
            let lone = spelt.len() == 1 && spelt.bytes().all(|b| b.is_ascii_uppercase());
            if rules.names.iter().any(|name| name == spelt)
                && !(lone && is_plain_letter(page, *at, rules.names))
            {
                return false;
            }
            let risky = RISKY.contains(word) || word.ends_with("n't");
            if !risky || rules.free.contains(word) {
                continue;
            }
            // The words around it must hold one of the tool's own rules.
            let Some(here) = all.iter().position(|(other, _)| other == at) else {
                return false;
            };
            let from = all
                .get(here.saturating_sub(6))
                .map_or(span.start, |(at, _)| *at);
            let to = all
                .get(here + 10)
                .map_or(span.end, |(at, word)| at + word.len());
            if !rules.licence.is_match(page.seen_in(from..to)) {
                return false;
            }
        }
        // A question or an order that nothing recognised may ask anything.
        let text = page.seen_in(span.clone());
        let first = all.iter().map(|(_, word)| *word).find(|word| {
            ![
                "please", "then", "now", "also", "and", "so", "kindly", "next", "finally",
            ]
            .contains(word)
        });
        // "Leave out the last one" changes the task and asks for nothing.
        let changing = first.is_some_and(|word| CHANGES.contains(&word));
        let asking = question || first.is_some_and(|word| ORDERS.contains(&word)) && !changing;
        if singles_out().is_match(unread) {
            return false;
        }
        // "I want the shortest walk" is a goal put as a statement.
        let goal = re!([concat!(
            r"\b(?:largest|biggest|smallest|longest|shortest|cheapest|highest|lowest|greatest)(?: possible",
            r"| total| overall| combined| project| whole)* (?:durations?|slack|routes?|ways?|paths?|walks?",
            r"|rides?|drives?|hikes?|trips?|journeys?|distances?|lengths?|times?|costs?|prices?|sums?",
            r"|totals?|numbers?|values?|worths?|scores?|counts?|plans?|networks?)\b",
        ),]);
        let aside = goal.replace_all(unread, " ");
        if !asking && extremes().is_match(&aside) {
            return false;
        }
        // "Write nothing else" stands by itself after a semicolon.
        let replied = page.replies(&span)
            || re!([
                concat!(
                    r"^\s*(?:and |but |please )*(?:write|reply|respond|answer|return|output|print|include|add|send",
                    r"|say) (?:nothing|no|only|just)\b",
                ),
            ]).is_match(text);
        let unread = left.len() > 1 || left.iter().any(|(_, word)| word.len() > 3);
        // "Can you check my plan?" asks for nothing of its own.
        let courtesy = re!([concat!(
            r"^[\s,]*(?:(?:hi|hello|hey|ok|okay|so|please)[\s,!]+)*(?:can|could|would|will) (?:you|someone",
            r"|anyone)(?: please| kindly)? (?:help|check|sanity-check|solve|look|work|figure|do|crack",
            r"|verify|confirm|settle)(?: (?:me|us|this|it|that|my|our|the|out|over|with|for|a|at|one|plan",
            r"|puzzle|problem|question|maths?|sums|numbers|working|schedule|homework|please|here|through",
            r"|something|on|up|thing)){0,7}\s*$",
        ),]);
        let statement = page.low.get(span.clone()).unwrap_or("");
        // Nothing in it was data: it must be a rule or a remark known here.
        let settled = asking || replied || !unread || courtesy.is_match(text);
        // "Pretend the smallest is gone" is no question.
        let asked = re!([
            r"\b(?:what|how|which|whose)\b",
            r"\bnumber of (?:different |distinct )?(?:routes|paths|ways|walks)\b",
            concat!(
                r"(?:est|least|most|fewest|minimum|maximum|minimal|#|~)(?: [a-z]+)? (?:number|makespan|total",
                r"|worth|value|cost|time|set|selection|combination|sum|length|distance|route|way|figure|count",
                r"|duration|price)\b",
            ),
        ]);
        // What follows a colon or a semicolon is a statement of its own.
        for (at, part) in shorten(statement).split_inclusive([':', ';']).enumerate() {
            let bare = !part.contains('#') && !part.bytes().any(|b| b.is_ascii_digit());
            let part = part.trim_end_matches(';').trim();
            let short = words(part, 0).len() < 3;
            let read = if at == 0 {
                settled || (!started && !changing && opens(part.trim_end_matches(':')))
            } else {
                short && words(part, 0).iter().all(|(_, word)| neutral(page, word))
                    || settled && (asked.is_match(part) || part.contains('~'))
            };
            if bare && !read && !titled(part) && !recognised(page, part, rules) {
                return false;
            }
        }
        // Data named again: what is said of it must be known as well. What
        // stands after a colon is taken by itself.
        let mut from = span.start;
        for piece in statement.split_inclusive(':') {
            let here = from..from + piece.len();
            from = here.end;
            let again = shorten(piece);
            let again = again.trim();
            // "Reply with: after 8 everything stops" is no form of reply.
            if replied
                && here.start > span.start
                && !words(again, 0).iter().all(|(_, word)| {
                    FORMAL.contains(word) || neutral(page, word) || about_reply().is_match(word)
                })
            {
                return false;
            }
            if again.contains('#')
                && !settled
                && !introduces(page, here)
                && !recognised(page, again, rules)
                && !renews(page, again)
            {
                return false;
            }
        }
        if replied && !fits_reply(page, &span, statement, rules) {
            return false;
        }
        if !replied && !super::edges::ends_known(page, &span, !started && !asking) {
            return false;
        }
        let first = !started;
        started = true;
        // So is a clause hung on with a comma, a dash, brackets or "and".
        for part in &clauses(page, &span, asking && !replied) {
            // "Two are never used": what is meant is anybody's guess.
            let pointing = re!(r"^~ (?:is|are|was|were|has|have) ").is_match(part);
            if (pointing || !recognised(page, part, rules))
                && !(first && counts_things(part))
                && !restating().is_match(part)
                && !(settled && rules.asks.is_match(part) && asked.is_match(part))
            {
                return false;
            }
        }
        let rule = if asking { turning() } else { setting() };
        if !replied && !courtesy.is_match(text) && !explained(statement, rule, rules.known) {
            return false;
        }
        if asking && unread && !replied && !rules.asks.is_match(text) && !courtesy.is_match(text) {
            return false;
        }
        if question
            && !replied
            && !text.contains('#')
            && !courtesy.is_match(text)
            && !asked.is_match(&shorten(statement))
            && !asked.is_match(text)
        {
            return false;
        }
    }
    true
}

/// What a reply instruction asks for.
#[derive(Clone)]
pub(super) enum Form {
    Digits,
    /// A JSON object with these keys, in the order the question gives them.
    Keys(Vec<String>),
    /// A JSON array; the tool reads what goes into it from this sentence.
    Array(Range<usize>),
}

/// Words that can only be about the form of the reply. A sentence made of
/// nothing else is an instruction read in full.
#[rustfmt::skip]
const FORMAL: &[&str] = &[
    "reply", "respond", "response", "answer", "answers", "give", "write", "return", "output", "send", "state",
    "provide", "report", "print", "type", "just", "only", "simply", "merely", "please", "kindly",
    "in", "as", "with", "using", "by", "the", "a", "an", "one", "single", "plain", "bare", "whole",
    "final", "number", "integer", "integers", "digit", "digits", "numeral", "numerals", "figures",
    "alone", "nothing", "else", "besides", "around", "it", "itself", "your", "my", "me", "should", "must",
    "be", "is", "are", "needs", "to", "and", "that", "form", "format", "result", "value", "required",
    "wanted", "needed", "json", "array", "object", "list", "of", "itself", "do", "will", "consist",
    "want",
];

fn spans_of(pattern: &Regex, text: &str, base: usize) -> Vec<Range<usize>> {
    pattern
        .find_iter(text)
        .map(|m| base + m.start()..base + m.end())
        .collect()
}

/// Finds the reply instruction and crosses out its own words.
pub(super) fn reply(page: &mut Page) -> Option<Form> {
    let bare = re!([
        concat!(
            r"(?:,|;| and| -| but| with)? ?\b(?:no|without|with no|nothing but|and no|not any|(?:do not",
            r"|don't) (?:include|add|write|give) any)(?: any| other| extra| further| more| additional)* ",
            r"(?:units?|words?|text|explanations?|punctuation|commentary|comments?|spaces|working|labels?",
            r"|prose|output|else)\b",
        ),
        concat!(
            r"\b(?:and |with |, )?nothing (?:else|more|besides|around it|(?:but|except)(?: for)?(?: the| a",
            r"| an)?)\b",
        ),
        r"\bno other (?:text|output|words)\b",
    ]);
    let sentences: Vec<Range<usize>> = page.sentences().into_iter().map(|(span, _)| span).collect();
    for span in &sentences {
        let text = page.seen_in(span.clone()).to_string();
        // Only words of form, once "no units" and the like are set aside.
        let kept = bare.replace_all(&text, " ");
        let formal = words(&kept, 0)
            .iter()
            .all(|(_, word)| FORMAL.contains(word));
        if formal && re!(r"[a-z]").is_match(&text) {
            page.reply_at.push(span.start);
            page.cross(span.clone());
        }
    }
    let json: Vec<Range<usize>> = sentences
        .iter()
        .filter(|span| {
            re!(r#"\bjson\b|\bkeys?\b[^.]*["']"#).is_match(page.seen_in((*span).clone()))
        })
        .cloned()
        .collect();
    if let (Some(first), Some(last)) = (json.first(), json.last()) {
        let mut all = String::new();
        let mut keys: Vec<String> = Vec::new();
        for span in &json {
            let text = page.seen_in(span.clone()).to_string();
            page.reply_at.push(span.start);
            all.push_str(&text);
            all.push('\n');
            let mut read = Vec::new();
            // An example of the form, and what the values are.
            for pattern in [
                re!(
                    r#"\{(?:[\s\d,:.]|["'][^"']*["']|<[a-z]+>|null|int|integer|number)*\}|\[[\s\d,]*\]|<[a-z]+>"#
                ),
                re!([concat!(
                    r"\b(?:two|three) (?:whole[- ]number |integer |numeric )?(?:entries|fields|keys|values|members",
                    r"|numbers|integers)\b",
                ),]),
                re!(r"\(answer \d\)|\banswer \d\b|\(integers?\)"),
                re!(
                    r"\bjson\b|\b(?:whole[- ]numbers?|integers?)\b|\b(?:an? )?(?:array|object|list)\b"
                ),
                re!(r"^\s*(?:please )?(?:return|report|list)\b"),
                bare,
            ] {
                read.extend(spans_of(pattern, &text, span.start));
            }
            for found in re!(r#"["']([A-Za-z_][A-Za-z0-9_]{0,23})["']"#).captures_iter(&text) {
                let (Some(quoted), Some(key)) = (found.get(0), found.get(1)) else {
                    continue;
                };
                let key = page.original(span.start + key.start()..span.start + key.end());
                if !keys.iter().any(|known| known == key) {
                    keys.push(key.to_string());
                }
                read.push(span.start + quoted.start()..span.start + quoted.end());
            }
            for found in read {
                page.cross(found);
            }
        }
        let array = re!(r"\b(?:array|list)\b|\[").is_match(&all);
        let object = re!(r"\bobject\b|\bkeys?\b|\{|\bfields?\b").is_match(&all);
        return match (array, object, keys.len()) {
            (false, true, 2..=6) => Some(Form::Keys(keys)),
            (true, false, 0) => Some(Form::Array(first.start..last.end)),
            _ => None,
        };
    }
    let digits = re!([
        r"\b(?:in |as |with |using )?(?:just |only )?(?:digits?|numerals?)(?: only| alone)?\b",
        r"\bin figures\b",
        concat!(
            r"\b(?:just|only|simply|merely)(?: give| write| send| state| report| tell)?(?: me| us)?(?:",
            r" with)? (?:the |a |one |that )?(?:final |plain |bare |single |whole )?(?:number|integer)(?:",
            r" only| alone)?\b",
        ),
        r"\b(?:the |an? |one )?(?:number|integer)s?(?: of [a-z]+)? (?:only|alone)\b",
        concat!(
            r"\b(?:an? |one |the |as an? |as one )(?:single|bare|plain|whole|lone)[- ](?:number|integer)",
            r"(?: only| alone)?\b",
        ),
        concat!(
            r"\b(?:reply|respond|answer|return|output) (?:only |just )?(?:with |in )?(?:a|the|one) ",
            r"(?:number|integer)\b",
        ),
    ]);
    let mut found = false;
    for span in &sentences {
        let text = page.seen_in(span.clone()).to_string();
        let formal = page.reply_at.contains(&span.start)
            && re!(r"\b(?:number|integer|digits?|numerals?|figures)\b").is_match(&text)
            && !re!(r"\b(?:array|object|list)\b").is_match(&text);
        let spans = spans_of(digits, &text, span.start);
        if spans.is_empty() && !formal {
            continue;
        }
        found = true;
        page.reply_at.push(span.start);
        for read in spans.into_iter().chain(spans_of(bare, &text, span.start)) {
            page.cross(read);
        }
    }
    found.then_some(Form::Digits)
}

/// Decide which of two asked quantities each reply key names: by a role
/// word in the key, then by a word of the clause that asks for the
/// quantity, and failing both by the order they were asked in when the
/// tool is sure of that order.
pub(super) fn order_keys(
    keys: &[String],
    roles: [&[&str]; 2],
    clauses: [&str; 2],
    in_order: bool,
) -> Option<[usize; 2]> {
    let [first, second] = keys else {
        return None;
    };
    let part_of = |key: &str| {
        let key = key.to_ascii_lowercase();
        let parts: Vec<&str> = key.split('_').collect();
        let named = |words: &[&str]| parts.iter().any(|word| words.contains(word));
        let by_role = roles.map(named);
        let told = |clause: &str| {
            parts.iter().any(|part| {
                part.len() >= 4
                    && clause
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|word| word == *part)
            })
        };
        let by_text = clauses.map(told);
        match (by_role, by_text) {
            ([true, false], _) | ([false, false], [true, false]) => Some(Some(0)),
            ([false, true], _) | ([false, false], [false, true]) => Some(Some(1)),
            ([false, false], _) => Some(None),
            _ => None,
        }
    };
    match (part_of(first)?, part_of(second)?) {
        (Some(a), Some(b)) if a != b => Some([a, b]),
        (Some(a), None) => Some([a, 1 - a]),
        (None, Some(b)) => Some([1 - b, b]),
        (None, None) => in_order.then_some([0, 1]),
        _ => None,
    }
}

/// Measures of one kind must be stated in one unit throughout: a tool
/// converts nothing. Scales such as "thousands of crowns" are read here
/// too and crossed out.
pub(super) fn one_unit(page: &mut Page) -> bool {
    const KINDS: [(&str, &[&str]); 5] = [
        (
            "long",
            &[
                "km",
                "kilometre",
                "kilometer",
                "mile",
                "metre",
                "meter",
                "cm",
                "centimetre",
                "mm",
                "league",
                "furlong",
                "yard",
                "feet",
                "foot",
            ],
        ),
        (
            "heavy",
            &["kg", "kilogram", "kilo", "gram", "tonne", "ton", "lb"],
        ),
        ("data", &["gb", "gigabyte", "mb", "megabyte", "tb", "kb"]),
        (
            "time",
            &[
                "seconds", "minutes", "hours", "days", "weeks", "months", "years",
            ],
        ),
        (
            "volume",
            &[
                "litre",
                "liter",
                "ml",
                "millilitre",
                "gallon",
                "pint",
                "decilitre",
                "dl",
            ],
        ),
    ];
    let same = |a: &str, b: &str| {
        let short = |unit: &str| match unit {
            "kilometre" | "kilometer" => "km",
            "metre" | "meter" => "m",
            "kilogram" | "kilo" => "kg",
            "gigabyte" => "gb",
            "megabyte" => "mb",
            "liter" => "litre",
            "feet" => "foot",
            "centimetre" => "cm",
            "millilitre" => "ml",
            "decilitre" => "dl",
            _ => "",
        };
        let (a, b) = (a.to_string(), b.to_string());
        let (short_a, short_b) = (short(&a), short(&b));
        a == b
            || (!short_a.is_empty() && short_a == b)
            || (!short_b.is_empty() && short_b == a)
            || (!short_a.is_empty() && short_a == short_b)
    };
    let mut used: [Option<&str>; 5] = [None; 5];
    let text = page.seen.clone();
    for (_, word) in words(&text, 0) {
        for (slot, (kind, units)) in used.iter_mut().zip(KINDS) {
            let unit = units.iter().find(|unit| {
                if kind == "time" {
                    word == **unit
                } else {
                    word == **unit || word.strip_suffix('s') == Some(**unit)
                }
            });
            let Some(unit) = unit else {
                continue;
            };
            if slot.is_some_and(|known| !same(known, unit)) {
                return false;
            }
            *slot = Some(unit);
        }
    }
    // "in thousands of crowns": one scale, and the bare unit nowhere else.
    let scale =
        re!(r"\b(tens of thousands|tens|dozens|thousands?|hundreds?|millions?)(?: of)? ([a-z]+)\b");
    let mut stated: Option<(String, String)> = None;
    let mut spans = Vec::new();
    for found in scale.captures_iter(&text) {
        let (Some(all), Some(size), Some(noun)) = (found.get(0), found.get(1), found.get(2)) else {
            continue;
        };
        let size = size.as_str().trim_end_matches('s').to_string();
        let noun = noun.as_str().trim_end_matches('s').to_string();
        if stated
            .as_ref()
            .is_some_and(|known| *known != (size.clone(), noun.clone()))
        {
            return false;
        }
        stated = Some((size, noun));
        spans.push(all.range());
    }
    if let Some((size, noun)) = stated {
        for (at, word) in words(&text, 0) {
            let inside = spans.iter().any(|span| span.contains(&at));
            let stem = word.trim_end_matches('s');
            if !inside
                && (stem == noun
                    || (stem == size
                        && !re!(r"number of $").is_match(text.get(..at).unwrap_or(""))))
            {
                return false;
            }
        }
        for span in spans {
            page.cross(span);
        }
        page.eat(re!(r"\b(?:plain |bare )?number of (?:thousands|hundreds|millions)\b|\b(?:thousands|hundreds|millions)\b"));
    }
    true
}
