//! The renaming rules read by role and held against the worked example:
//! the two date layouts, the numbered tag that goes, the letter case,
//! the characters swapped inside the title, the joiner and the order.

use super::read::Page;
use super::rename::{apply, Layout, Rules, Tag};
use super::roles::{goal_talk, idioms, json_reply, layout_talk, Shape, TURNS};
use super::Doc;

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "old", "new", "extension", "copy", "counter", "version", "revision", "marker", "tag",
    "mark", "brackets", "parentheses", "braces", "dot", "hyphen", "underscore", "rename",
    "renamed", "names", "naming", "clean-up", "scheme", "standard", "standardise",
    "standardizing", "photos", "scans", "documents",
];

/// Words for something done to a name. Each must belong to a step that
/// was read, so that no further step goes unnoticed.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "remove", "delete", "drop", "strip", "trim", "truncate", "shorten", "pad", "prefix",
    "suffix", "append", "prepend", "add", "insert", "replace", "swap", "change", "convert",
    "turn", "keep", "move", "abbreviate", "collapse", "squeeze", "renumber", "capitalise",
    "capitalize", "translate", "expand", "discard", "erase", "cut", "rewrite", "transform",
    "substitute", "exchange", "switch", "throw", "lose", "put", "place", "attach", "tack",
    "stick", "set",
];

/// Openings that tell the reader to carry out what follows.
const LEAD_NOISE: &[&str] = &[
    "apply",
    "every",
    "each",
    "all",
    "following",
    "follow",
    "order",
];

#[rustfmt::skip]
const DATE_NOISE: &[&str] = &[
    "sometimes", "rewritten", "rest", "portion", "front", "start", "mon", "abbreviation",
    "first", "last", "rewrite", "change", "convert", "turn", "transform", "replace", "switch",
    "where", "must", "should", "always", "every", "each", "when", "put", "make", "instead",
];

#[rustfmt::skip]
const TAG_NOISE: &[&str] = &[
    "bracketed", "present", "square", "curly", "round", "v", "inside", "end", "draft", "burst",
    "remove", "delete", "drop", "strip", "discard", "erase", "cut", "throw", "lose", "any",
    "where", "when", "if", "whenever", "must", "should", "together", "along", "too", "both",
    "sometimes", "also", "duplicate", "copy", "put", "placed", "set",
];

#[rustfmt::skip]
const CASE_NOISE: &[&str] = &[
    "entire", "finally", "extension", "case", "all", "every", "everything", "whole",
    "including", "included", "includes", "include", "too", "also", "well", "both", "change",
    "convert", "turn", "must", "should", "switch", "applies", "put", "set",
];

#[rustfmt::skip]
const SWAP_NOISE: &[&str] = &[
    "after", "before", "portion", "bit", "lies", "part", "rest", "replace", "swap", "turn",
    "change", "convert", "substitute", "exchange", "switch", "every", "each", "all", "any",
    "both", "between", "inside", "within", "where", "must", "should", "single", "one", "only",
];

#[rustfmt::skip]
const JOIN_NOISE: &[&str] = &[
    "connect", "link", "linked", "joining", "rest", "remainder", "glue", "joined", "separator",
    "single", "one", "exactly", "two", "double", "between", "put", "add", "insert", "must",
    "should", "then", "together", "other", "where", "stick", "attach", "tack", "place", "use",
    "leave", "have",
];

#[rustfmt::skip]
const ORDER_NOISE: &[&str] = &[
    "front", "down", "first", "last", "oldest", "newest", "earliest", "latest", "recent",
    "most", "ascending", "descending", "sorted", "ordered", "order", "must", "should", "where",
];

/// One punctuation mark by name.
macro_rules! mark_word {
    () => {
        r"(?i)\b(spaces?|underscores?|hyphens?|dash(?:es)?|dots?|periods?|full stops?|commas?)\b"
    };
}

fn mark_byte(word: &str) -> Option<u8> {
    let word = word.to_ascii_lowercase();
    match word.strip_suffix('s').unwrap_or(&word) {
        "space" => Some(b' '),
        "underscore" => Some(b'_'),
        "hyphen" | "dash" | "dashe" => Some(b'-'),
        "dot" | "period" | "full stop" => Some(b'.'),
        "comma" => Some(b','),
        _ => None,
    }
}

/// Whether the newest name comes first, when every ordering phrase of a
/// sentence agrees.
fn newest_first(text: &str) -> Option<bool> {
    let new = |w: &str| {
        ["newest", "latest", "most recent", "recent", "last"]
            .iter()
            .any(|n| w.eq_ignore_ascii_case(n))
    };
    let mut found: Option<bool> = None;
    let mut see = |down: bool| -> bool {
        let agrees = found.is_none_or(|known| known == down);
        found = Some(down);
        agrees
    };
    for c in re!(r"(?i)\b(reverse[- ]chronological|chronological|ascending|descending)\b")
        .captures_iter(text)
    {
        let word = c.get(1)?.as_str().to_ascii_lowercase();
        if !see(word.starts_with("reverse") || word == "descending") {
            return None;
        }
    }
    for c in re!(
        r"(?i)\b(oldest|earliest|newest|latest|most recent)(?: [a-z]+){0,3}? (?:(?:is |comes |goes |must be |should be )?(first|last)|at the (top|bottom|front|start|end))\b"
    )
    .captures_iter(text)
    {
        let place = c.get(2).or(c.get(3))?.as_str().to_ascii_lowercase();
        let first = !matches!(place.as_str(), "last" | "bottom" | "end");
        if !see(new(c.get(1)?.as_str()) == first) {
            return None;
        }
    }
    for c in re!(
        r"(?i)\b(oldest|earliest|newest|latest|most recent)(?: [a-z]+){0,3}? (?:down |up |through )?to (?:the )?(oldest|earliest|newest|latest|most recent)\b"
    )
    .captures_iter(text)
    {
        let (from, to) = (new(c.get(1)?.as_str()), new(c.get(2)?.as_str()));
        if from == to || !see(from) {
            return None;
        }
    }
    for c in re!(
        r"(?i)\b(starting|beginning|starts?|begins?|opening|ending|ends?|finishing|closing) (?:with|from|at|on) (?:the )?(oldest|earliest|newest|latest|most recent)\b"
    )
    .captures_iter(text)
    {
        let verb = c.get(1)?.as_str().to_ascii_lowercase();
        let first = ["st", "be", "op"].iter().any(|lead| verb.starts_with(lead));
        if !see(new(c.get(2)?.as_str()) == first) {
            return None;
        }
    }
    found
}

pub(super) fn read_rules(doc: &Doc) -> Option<Rules> {
    let statements = doc.statements();
    // The worked example: an old name, a verb, the new name.
    let mut example: Option<(usize, &str, &str)> = None;
    for (at, text) in statements.iter().enumerate() {
        let Some(c) = re!(
            r"^(.*?) (?:becomes|turns into|(?:should|would|will|must) (?:become|end up as|be|turn into)|is renamed(?: to| as)?|ends up as|changes to|goes to|gives|yields|->|=>) (\S.*)$"
        )
        .captures(text) else {
            continue;
        };
        let left: &str = c.get(1)?.as_str();
        // A rule may use the same verb: "every space becomes a hyphen".
        let Some(digit) = left.find(|ch: char| ch.is_ascii_digit()) else {
            continue;
        };
        if !c.get(2)?.as_str().contains('.') || c.get(2)?.as_str().contains(' ') {
            continue;
        }
        let lead = left.get(..digit)?;
        let idle = lead
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .filter(|w| !w.is_empty())
            .all(|w| {
                [
                    "example",
                    "for",
                    "so",
                    "by",
                    "way",
                    "of",
                    "here",
                    "is",
                    "one",
                    "an",
                    "worked",
                    "instance",
                    "thus",
                    "say",
                    "the",
                    "a",
                    "sample",
                    "as",
                    "e",
                    "g",
                    "illustration",
                    "that",
                    "these",
                    "rules",
                    "steps",
                    "means",
                    "file",
                    "name",
                    "called",
                    "then",
                ]
                .contains(&w.to_ascii_lowercase().as_str())
            });
        if !idle || example.is_some() {
            return None;
        }
        let old = left.get(digit..)?;
        let old = re!(r"(?i)^(.*?),? ?(?:\(?(?:for (?:instance|example)|say)\)?)?,?$")
            .captures(old)
            .and_then(|c| c.get(1))
            .map_or(old, |m| m.as_str());
        example = Some((at, old, c.get(2)?.as_str()));
    }
    let mut page = Page::new(&statements, Vec::new(), RISK);
    page.knows(SUBJECT.iter().copied());
    // No record is spoken of by name here, so a capital names nothing.
    page.capitals_name_nothing();
    // Without a worked example the rows and the steps must say it all.
    let example_at = example.map_or(usize::MAX, |(at, _, _)| at);
    let end = page.text(example_at).len();
    page.mark(example_at, 0, end);
    // Two date layouts: the one the old name fits is where it starts.
    let layouts = page.all(re!(
        r"\b(?:DD|MM|YYYY|Mon)(?:[-/._ ]?(?:DD|MM|YYYY|Mon)){2}\b"
    ));
    let mut found: Vec<Layout> = Vec::new();
    for hit in &layouts {
        let layout = Layout::read(hit.get(0)?)?;
        if !found.contains(&layout) {
            found.push(layout);
        }
        page.excuse(hit.at, DATE_NOISE);
    }
    let [a, b] = found.as_slice() else {
        return None;
    };
    let fits = |from: Layout, to: Layout| {
        example.is_none_or(|(_, before, after)| {
            from.take(before)
                .is_some_and(|(date, _)| after.starts_with(&to.write(date)))
        }) && doc.rows.iter().all(|row| from.take(row).is_some())
    };
    let (from, to) = match (fits(*a, *b), fits(*b, *a)) {
        (true, false) => (*a, *b),
        (false, true) => (*b, *a),
        _ => return None,
    };
    page.all(re!(
        r"(?i)\b(?:eight|8)[ -]digits?\b|\b(?:two|four|2|4)[- ]digit\b|\bthree-letter\b|\b(?:after|following|behind) the (?:last|final) (?:dot|period|full stop)\b"
    ));
    // The joiner stands in the example between the new date and the title.
    let mut joiner: Option<String> = None;
    if let Some((_, before, after)) = example {
        let (date, _) = from.take(before)?;
        let tail = after.strip_prefix(to.write(date).as_str())?;
        let shown: String = tail
            .chars()
            .take_while(|c| !c.is_ascii_alphanumeric())
            .collect();
        let mark = shown.chars().next()?;
        if !shown.chars().all(|c| c == mark) || shown.len() > 3 {
            return None;
        }
        joiner = Some(shown);
    }
    // The tag: a sample of it, in a sentence that takes it away.
    let mut marker: Option<Tag> = None;
    let mut tag_places = Vec::new();
    for at in 0..page.len() {
        if at == example_at {
            continue;
        }
        let text = page.text(at);
        let mut seen = false;
        for c in re!(r"(?:^|[ (])([(\[{<]\d{1,3}[)\]}>]|#\d{1,3}|[a-z]\d{1,3})(?:[ ,.;:)]|$)")
            .captures_iter(text)
        {
            let sample = c.get(1)?;
            let word = sample.as_str();
            let digits = word.find(|ch: char| ch.is_ascii_digit())?;
            let close = word.trim_start_matches(|ch: char| !ch.is_ascii_digit());
            let close = close.trim_start_matches(|ch: char| ch.is_ascii_digit());
            let tag = Tag {
                open: word.get(..digits)?.to_string(),
                close: close.to_string(),
            };
            let paired = matches!(
                (tag.open.as_str(), tag.close.as_str()),
                ("(", ")") | ("[", "]") | ("{", "}") | ("<", ">") | ("#", "")
            ) || (tag.close.is_empty()
                && tag.open.bytes().all(|b| b.is_ascii_lowercase()));
            if !paired || marker.as_ref().is_some_and(|known| *known != tag) {
                return None;
            }
            marker = Some(tag);
            page.mark(at, sample.start(), sample.end());
            seen = true;
        }
        if seen {
            tag_places.push(at);
        }
    }
    // The tag goes, with the space before it; said beside the sample or
    // in the sentence after it.
    let tag_at = tag_places.first().copied().unwrap_or(0);
    for at in tag_places {
        let mut gone = false;
        let mut spaced = false;
        for near in [at, at + 1] {
            let went = page.take_in(near, re!(
                r"(?i)\b(?:remov(?:e|ed|es|ing)|delet(?:e|ed|es|ing)|drop(?:s|ped|ping)?|strip(?:s|ped|ping)?|discard(?:s|ed|ing)?|eras(?:e|ed|es|ing)|cut(?:s|ting)?|omit(?:s|ted)?|(?:get|got|getting) rid of|(?:thrown?|threw|take[ns]?|took) (?:it |them )?(?:away|out)|take out|goes|gone|(?:has|have) to go|must go|should go|los(?:e|es|t))\b"
            ));
            let space = page.take_in(near, re!(
                r"(?i)\bspaces? (?:(?:just |right |immediately |directly |that comes |that is |standing )?(?:before|in front of|preceding|ahead of)|that precedes)\b|\bpreceding space\b"
            ));
            if went.is_some() || space.is_some() {
                page.excuse(near, TAG_NOISE);
            }
            gone |= went.is_some();
            spaced |= space.is_some();
        }
        if !gone || !spaced {
            return None;
        }
        page.all_in(at, re!(r"(?i)(?:^| )#(?: |$)"));
        page.excuse(at, TAG_NOISE);
    }
    // Letter case, for the whole name.
    let mut case: Option<bool> = None;
    for at in 0..page.len() {
        for hit in page.all_in(at, re!(
            r"(?i)\b(lower|upper)[- ]?cased?\b|\b(small|capital|big) letters\b|\b(capitals)\b|\bletters (?:are |be |become |to be )?(?:made |turned |set )?(small|capital|big)\b"
        )) {
            let said = (1..=4).find_map(|group| hit.get(group))?.to_ascii_lowercase();
            let upper = said != "lower" && said != "small";
            // "All capitals to small letters": the first is where it starts.
            let rest = page.text(at).get(hit.end()..).unwrap_or("");
            let turned = if upper {
                re!(r"(?i)^(?: letters?)? (?:to|into|become|with|by) (?:lower|small)\b")
            } else {
                re!(r"(?i)^(?: letters?)? (?:to|into|become|with|by) (?:upper|capital|big)")
            };
            if turned.is_match(rest) {
                page.excuse(at, CASE_NOISE);
                continue;
            }
            if case.is_some_and(|known| known != upper) {
                return None;
            }
            case = Some(upper);
            page.excuse(at, CASE_NOISE);
        }
    }
    // The swap: marks named before a "with" or "into" give way to the
    // one named after it.
    let mut swap: Option<(Vec<u8>, u8)> = None;
    let mut swap_at = usize::MAX;
    let mut joined = false;
    for at in 0..page.len() {
        if at == example_at {
            continue;
        }
        let text = page.text(at);
        // One sentence may hold a swap and the joining after it.
        let second = re!(r"(?i),? (?:and|then|and then|before) (?:to )?(?:put|putting|stick|sticking|use|using|have|leave|join|joining|place|insert|add|use|glue|link|connect|separate)\b")
            .find(text)
            .map_or(text.len(), |m| m.start());
        for (lo, hi) in [(0, second), (second, text.len())] {
            let clause = text.get(lo..hi)?;
            let marks: Vec<(usize, usize, u8)> = re!(mark_word!())
                .find_iter(text)
                .filter(|m| lo <= m.start() && m.start() < hi)
                .filter(|m| page.is_unread(at, m.start(), m.end()))
                .filter_map(|m| Some((m.start(), m.end(), mark_byte(m.as_str())?)))
                .collect();
            if marks.is_empty() {
                continue;
            }
            let target = |start: usize| {
                text.get(..start).is_some_and(|lead| {
                re!(r"(?i)(?:\b(?:into|with|by|for|to|becomes?|as)|->|=>) (?:an? |one |a single |the )?$")
                    .is_match(lead)
            })
            };
            let swapping = re!(
            r"(?i)\b(?:replac(?:e|ed|es|ing)|swap(?:s|ped|ping)?|turn(?:s|ed|ing)?|chang(?:e|ed|es|ing)|convert(?:s|ed|ing)?|substitut(?:e|ed|es|ing)|exchang(?:e|ed|es|ing)|switch(?:es|ed|ing)?|becomes?)\b|->|=>"
        )
        .is_match(clause);
            let targets: Vec<&(usize, usize, u8)> = marks.iter().filter(|m| target(m.0)).collect();
            if swapping && marks.len() >= 2 && targets.len() == 1 {
                let to_byte = targets.first()?.2;
                let sources: Vec<u8> = marks.iter().filter(|m| !target(m.0)).map(|m| m.2).collect();
                // Marks that give way are listed one by one, not run together.
                let listed = marks.windows(2).all(|pair| match pair {
                    [a, b] => target(b.0) || text.get(a.1..b.0).is_some_and(|gap| {
                        re!(r"(?i)^(?:,|,? and|,? or|/)(?: each| every| any| all| an?| the)?\s*$")
                            .is_match(gap)
                    }),
                    _ => true,
                });
                if !listed {
                    return None;
                }
                if swap.is_some() || sources.contains(&to_byte) {
                    return None;
                }
                swap = Some((sources, to_byte));
                swap_at = at;
                for (start, end, _) in &marks {
                    page.mark(at, *start, *end);
                }
                page.excuse(at, SWAP_NOISE);
                continue;
            }
            // The joiner, named where date and title are brought together.
            let joining = re!(
            r"(?i)\b(?:join(?:s|ed|ing|er)?|glue[ds]?|between|separators?|connect(?:s|ed)?|link(?:s|ed)?|separat(?:e|ed|es|ing)|attach(?:ed|es)?|follow(?:s|ed)?)\b| \+ "
        )
        .is_match(clause);
            for (start, end, byte) in &marks {
                let shown = joiner.as_ref().and_then(|j| j.bytes().next());
                if !joining || shown.is_some_and(|known| known != *byte) {
                    continue;
                }
                let lead = text.get(..*start)?.to_ascii_lowercase();
                let many = if lead.ends_with("two ") || lead.ends_with("double ") {
                    2
                } else if lead.ends_with("three ") || lead.ends_with("triple ") {
                    3
                } else {
                    1
                };
                let said = String::from(char::from(*byte)).repeat(many);
                if joiner.as_ref().is_some_and(|known| *known != said) {
                    return None;
                }
                joiner = Some(said);
                joined = true;
                page.mark(at, *start, *end);
                page.all_in(at, re!(r" \+ | = "));
                page.excuse(at, JOIN_NOISE);
            }
        }
    }
    if !joined {
        return None;
    }
    // Swapped first, the space before a tag would no longer be a space:
    // steps in that order may mean something else.
    let listed = doc.listed_statements().iter().any(|(_, listed)| *listed);
    let shown = example.is_some_and(|(_, before, _)| {
        marker
            .as_ref()
            .is_some_and(|tag| tag.strip(before) != before)
    });
    if marker.is_some() && tag_at > swap_at && (listed || !shown) {
        return None;
    }
    // The order of the reply.
    let mut newest: Option<bool> = None;
    for at in 0..page.len() {
        if at == example_at {
            continue;
        }
        if let Some(down) = newest_first(page.text(at)) {
            if newest.is_some_and(|known| known != down) {
                return None;
            }
            newest = Some(down);
            page.all_in(at, re!(
                r"(?i)\b(?:reverse[- ]chronological|chronological|ascending|descending|oldest|earliest|newest|latest|most recent|first|last|sorted|ordered|order)\b"
            ));
            page.excuse(at, ORDER_NOISE);
        }
    }
    let rules = Rules {
        date: (from, to),
        marker,
        upper: case,
        swap,
        join: joiner?,
        newest_first: newest,
    };
    // The rules as read must turn the example's old name into its new one.
    if let Some((_, before, after)) = example {
        if apply(&rules, before)?.1 != after {
            return None;
        }
    }
    page.excuse_phrases(re!(
        r"(?i)^(?:the|these) (?:rules|steps)(?: for [a-z ]{0,24})? (?:are|is) as follows$|\bbefore (?:they|it) go(?:es)? (?:in|into|to|on|onto)\b|\brenamed the same way\b|\bshould (?:these|the|my|our) [a-z ]{0,24}be called\b|\bafter the (?:clean-up|tidy-up|change)\b|\bbrought into the standard form\b"
    ));
    goal_talk(
        &mut page,
        re!(
            r"(?i)\b(?:standardi[sz]ing|bring the file names|fix [a-z ]*file names|rename|renamed|new names?|tidy(?:ing)?|clean(?:ing)? up|normali[sz]e|be called|brought into the)\b"
        ),
    );
    page.excuse_phrases(re!(
        r"(?i)\b(?:these|those) (?:[a-z]+ )?(?:files|names|photos|documents|scans) need new names\b|\b(?:each|every) (?:file|name|one|photo) is to be renamed in these steps$|^steps$|\bneed new names\b"
    ));
    page.excuse_phrases(re!(r"(?i),? in the order (?:given|listed|shown)$"));
    idioms(&mut page);
    layout_talk(&mut page);
    // "This applies to the extension as well", of the letters before it.
    for hit in page.find(re!(
        r"(?i)^(?:this|that|it) (?:also )?applies to the extension(?: as well| too)?$"
    )) {
        if hit.at > 0 && re!(r"(?i)\b(?:lower|small|letters)\b").is_match(page.text(hit.at - 1)) {
            page.excuse_span(hit.at, hit.start(), hit.end());
        }
    }
    page.excuse_where(
        re!(r"(?i)\b(?:apply|do|follow|use|carry out|work through|go through) (?:all |each |every )?(?:(?:of )?(?:the|these|this|those) )?(?:following|steps?|rules?|changes|instructions)\b"),
        LEAD_NOISE,
    );
    page.excuse_phrases(re!(
        r"(?i)\b(?:each|every) one\b|\b(?:date|file) (?:prefix|names?)\b"
    ));
    for at in 0..page.len() {
        page.excuse(at, TURNS);
    }
    // Every item of a list of steps must have been read as a step.
    let unread_step = doc
        .listed_statements()
        .iter()
        .enumerate()
        .any(|(at, (_, listed))| *listed && !page.touched(at));
    (!unread_step && json_reply(&mut page, Shape::Array) && page.rest_is_idle()).then_some(rules)
}
