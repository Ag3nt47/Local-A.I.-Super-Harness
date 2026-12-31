//! A second way of reading a puzzle, tried when the first declines. The
//! prompt is cut into statements whatever its layout, each statement is
//! read for the names, numbers and relation words it holds, and words
//! that carry no risk may stay unread. What keeps this sound: a word
//! from the risk lists is never passed over, every statement must find
//! a role, every name and number must be used, and the puzzle must have
//! exactly one solution.

use super::text::{self, among, Reader, Table};
use super::words::OPENERS;
use std::collections::HashSet;

/// One sentence, list item or table row of the prompt.
#[derive(Clone)]
pub(super) struct Stmt {
    pub(super) words: Vec<String>,
    pub(super) quote: Option<Vec<String>>,
    pub(super) ask: bool,
    /// Whether this is the first statement of the prompt.
    pub(super) opens: bool,
    /// Whether this stands before the first clue.
    pub(super) early: bool,
    /// Whether this is talk before anybody is named, which says nothing.
    pub(super) chat: bool,
}

/// Cuts a prompt into statements. Line breaks, full stops, question
/// marks and semicolons end a statement; list markers and headings such
/// as "Clue 3:" are dropped.
pub(super) fn layout(task: &str) -> Option<Vec<Stmt>> {
    let task = unmarked(task)?;
    let mut plain = String::with_capacity(task.len() + 16);
    for letter in task.chars() {
        match letter {
            '\u{2014}' | '\u{2013}' => plain.push_str(" - "),
            '\u{201c}' | '\u{201d}' => plain.push('"'),
            '\u{2018}' | '\u{2019}' => plain.push('\''),
            '\u{2022}' | '\u{00b7}' => plain.push_str("- "),
            '\u{2192}' => plain.push_str(" to "),
            '{' | '[' => plain.push('('),
            '}' | ']' => plain.push(')'),
            '=' => plain.push_str(" is "),
            '+' => plain.push_str(" plus "),
            '\t' | '\r' => plain.push(' '),
            '@' | '#' | '\\' | '<' | '&' | '%' | '~' | '$' | '^' | '`' | '_' => return None,
            '>' => plain.push('>'),
            _ if letter.is_ascii() => plain.push(letter),
            _ => return None,
        }
    }
    let plain = plain.replace("->", " to ").replace(" is >", " to ");
    if plain.contains('>') {
        return None;
    }
    // "Day 12." opens a diary, and "(5 marks)" is what a question is worth.
    let plain = re!(r"^\s*(?:Day|Entry|Chapter|Week|Lesson) \d{1,3}\s*[.:]\s+").replace(&plain, "");
    let plain = re!(r"\((?:\d{1,2}|one|two|three|four|five|six) marks?\)").replace_all(&plain, "");
    let plain = untitled(&plain);
    let marker = re!(r"^\s*(?:(?:[-*+]+|\(?(?:\d{1,2}|[A-Za-z]|[ivx]{1,4})[.)])\s+)+");
    let label = re!(
        r"^(?i:(?:section|part|question|problem|exercise|puzzle|item|task|q|clue|fact|rule|statement|condition|hint|constraint|note)s?\s*(?:[a-z]\b|\d{1,3}[a-z]?)?\s*(?:\([a-z ]+\))?\s*[,.:)-]\s*)+"
    );
    let inline = re!(r"\((?:\d{1,2}|[a-z]|[ivx]{1,4})\)\s");
    let mut out = Vec::new();
    for line in plain.split('\n') {
        // "Memorandum. Re: the missing file." names the subject.
        let subject = re!(
            r"^\s*(?i:(?:(?:memorandum|memo|notice|report|message|note|email)[.:]?\s+)?(?:re|subject|topic|title|regarding)):\s*([^.!?]+)(?:[.!]\s+|$)"
        );
        let line = &subject.replace(line, |c: &regex::Captures| {
            let whole = c.get(0).map_or("", |m| m.as_str());
            if topic(c.get(1).map_or("", |m| m.as_str())) {
                String::new()
            } else {
                whole.to_string()
            }
        });
        // A table row is read as its cells, and its rulings are dropped.
        let row = line.trim().trim_matches('|').replace('|', " : ");
        if line.contains('|') && row.bytes().all(|b| b"-: ".contains(&b)) {
            continue;
        }
        let line = if line.contains('|') {
            row.as_str()
        } else {
            line
        };
        // A heading only names what comes under it.
        let line = match line.trim_start().strip_prefix(HEADING) {
            Some(title) if heads(title) => continue,
            Some(title) => title,
            None => line,
        };
        let line = marker.replace(line, "");
        // "Worksheet 7: Things in a line."
        let sheet = re!(
            r"^\s*(?i:worksheet|exercise|question|problem|puzzle|task|sheet|lesson|quiz|activity|challenge|page|number|no\.?) ?#?\d{1,3}\s*[.:)-]\s*(?:([A-Za-z' -]+)([.!])(?: |$))?"
        );
        let line = sheet.replace(&line, |c: &regex::Captures| {
            let title = c.get(1).map_or("", |m| m.as_str());
            // A title after the number is weighed like any other sentence.
            if title.is_empty() {
                String::new()
            } else {
                format!("{title}. ")
            }
        });
        let line = label.replace(&line, "");
        let line = inline.replace_all(&line, "; ");
        // "PEOPLE Ann, Bo, Cy": a heading in capitals.
        let line = re!(r"^\s*([A-Z]{4,}(?: [A-Z]{2,})*)(?:\s*:)?(?:\s+|$)").replace(
            &line,
            |c: &regex::Captures| {
                format!("{}: ", c.get(1).map_or("", |m| m.as_str()).to_lowercase())
            },
        );
        let line = label.replace(&line, "");
        // "In 1932," is a date, and "nothing at all" is nothing.
        let line = re!(r"\b(?:[Ii]n|[Oo]f|[Ss]ince) (?:the year |the summer of |the winter of )?(?:1[5-9]|20)\d\d\b,?").replace_all(&line, "");
        let line = line
            .replace(" at all", "")
            .replace(" without us", "")
            .replace(" without me", "")
            .replace("5-a-side", "football");
        let line = re!(r"(?i)\b(?:at last|in the end)([.!,])").replace_all(&line, "$1");
        // "A 1500 metres final": how far they ran is not in question.
        let line = re!(r"(?i)\b(?:a|the) \d{2,5}[- ]?(?:m|km|k|metres?|meters?|miles?|yards?|kilometres?|kilometers?) (final|race|sprint|run|heat|event|swim)\b")
            .replace(&line, "the $1");
        let line = re!(
            r"(?i)(^|[.!?] )(?:i )?bet you (?:can't|cannot|can not) (?:solve (?:it|this)|get (?:it|this)|work (?:it|this) out|work out the (?:full |whole |right )?(?:order|answer))\s*[.!?]+"
        )
        .replace_all(&line, "$1");
        // What cannot be so is not so, and a duty is a habit here.
        let line = re!(r"\b(?:cannot|can't|can not) be\b").replace_all(&line, "is not");
        let line = line
            .replace(" must always ", " always ")
            .replace(" some time before", " before")
            .replace(" some time after", " after");
        let line = re!(r"(?i)\b(?:pls|plz)\b").replace_all(&line, "please");
        let line = re!(r"\b([Tt]here|[Tt]hat|[Ii]t)'s\b").replace_all(&line, "$1 is");
        // "The results sheet has not survived, but ...": why there is a puzzle.
        let line = re!(
            r"(?i)(^|[.!?] )(?:the |our |all )?(?:[a-z-]+ ){0,2}(?:sheet|scoresheet|scorecard|records?|results|list|plan|card|paper|page) (?:(?:has|have|had) (?:been )?(?:not survived|lost|mislaid|destroyed|torn|deleted)|(?:was|were|is|are) (?:not kept|lost|missing|destroyed|torn|deleted))(?:, but|, and| but|\.|,)"
        )
        .replace_all(&line, "$1");
        // "No. 3" is a number, and "the first Sunday of May" only a date.
        let line = re!(r"\b[Nn]o\. ?(\d)").replace_all(&line, "number $1");
        let line = re!(
            r"(?i)\b(?:on |by )?(?:the |one )?(?:first|second|third|fourth|last) (?:mon|tues|wednes|thurs|fri|satur|sun)day (?:of|in) (?:january|february|march|april|may|june|july|august|september|october|november|december)\b,?"
        )
        .replace_all(&line, "");
        let line = re!(
            r"(?i)^\s*(?:hi|hello|hey|dear|good|morning|afternoon|evening|greetings)(?: (?:morning|afternoon|evening|there|all|everyone|everybody|team|friends|folks))*\s*(?:[,!:]|\s-)+\s*"
        )
        .replace(&line, "");
        // "I'm", "I've", "we'd": the asker speaking, written out.
        let line = re!(r"\b(I|[Ww]e|[Yy]ou|[Tt]hey)'(m|ve|d|re|ll)\b").replace_all(
            &line,
            |c: &regex::Captures| {
                let verb = match c.get(2).map_or("", |m| m.as_str()) {
                    "m" => "am",
                    "ve" => "have",
                    "d" => "would",
                    "re" => "are",
                    _ => "will",
                };
                format!("{} {verb}", c.get(1).map_or("", |m| m.as_str()))
            },
        );
        let line = re!(r"(?i)\ba pair of (shears|scissors|gloves|boots|shoes|socks|pliers|binoculars|glasses|trousers|skates|skis|tongs|headphones)\b")
            .replace_all(&line, "$1");
        // "Got that?", "Pencils ready?"
        let line = re!(
            r"(^|[.!?] )(?i:got (?:that|it|all that)|(?:pencils|pens|everyone|all)? ?ready|all set|listen (?:carefully|closely|up)|here we go|off we go|pay attention|good luck|have fun|enjoy|many thanks|thanks|thank you|cheers)(?: (?:then|now|everyone|folks))?[.?!]"
        )
        .replace_all(&line, "$1");
        // A single quoted word is a word being mentioned, not speech.
        let line = re!(r#"(^|[^:, ] )"([A-Za-z]+)[.,]?""#).replace_all(&line, "$1$2");
        let line = line
            .replace(" he or she ", " they ")
            .replace(" his or her ", " their ")
            .replace(" more than once", " twice")
            .replace("five-a-side", "football")
            .replace(" vs. ", " vs ")
            .replace(" v. ", " v ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let bytes = line.as_bytes();
        let (mut start, mut quoted) = (0, false);
        let mut cut = |from: usize, to: usize, ask: bool| -> Option<()> {
            let piece = line.get(from..to)?.trim();
            let piece = marker.replace(piece, "");
            let piece = piece.trim_matches([' ', ';', '.', ',']);
            let joint = ["and ", "while ", "but "]
                .iter()
                .find_map(|word| piece.strip_prefix(word));
            let piece = joint.filter(|_| piece.contains('"')).unwrap_or(piece);
            // A bare list number left over from "1. ... 2. ..." says nothing.
            if piece.len() <= 2 && piece.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Some(());
            }
            let mut parts = piece.split('"');
            let (before, inside, after) = (parts.next()?, parts.next(), parts.next());
            if parts.next().is_some() || inside.is_some() != after.is_some() {
                return None;
            }
            // "Their statements: Ada says: ..." is a heading and then a speaker.
            let mut before = before.trim();
            if let (Some(_), Some(at)) = (inside, before.trim_end_matches(':').rfind(": ")) {
                out.push(Stmt {
                    words: text::words(before.get(..=at)?),
                    quote: None,
                    ask: false,
                    opens: false,
                    early: false,
                    chat: false,
                });
                before = before.get(at + 1..)?.trim();
            }
            let outside = format!("{before} {}", after.unwrap_or(""));
            let words = unpadded(&text::words(outside.trim()));
            if words.is_empty() && inside.is_none() {
                return Some(());
            }
            out.push(Stmt {
                words,
                quote: inside.map(|said| text::words(said.trim())),
                ask,
                opens: false,
                early: false,
                chat: false,
            });
            Some(())
        };
        for (at, byte) in bytes.iter().enumerate() {
            let last = bytes.get(at + 1).is_none_or(|next| *next == b' ');
            let stop = |b: Option<&u8>| matches!(b, Some(b'.' | b'?' | b'!'));
            let end = match byte {
                b'"' => {
                    quoted = !quoted;
                    let closes = !quoted && last && at > 0 && stop(bytes.get(at - 1));
                    // "A said "...", B said "..." and C ...": one speaker each.
                    let rest = line.get(at + 1..)?;
                    let more = rest.find('"').is_some_and(|next| {
                        rest.get(..next)
                            .is_some_and(|gap| !gap.contains(['.', '?', '!', ';']))
                    });
                    (closes || !quoted && more).then_some(at + 1)
                }
                b'.' | b'?' | b'!' | b';' => (!quoted && last).then_some(at + 1),
                _ => None,
            };
            if let Some(end) = end {
                let ask = *byte == b'?' || line.get(start..end)?.trim().ends_with("?\"");
                cut(start, end, ask && inline_quote_free(line.get(start..end)?))?;
                start = end;
            }
        }
        if quoted {
            return None;
        }
        cut(start, line.len(), false)?;
    }
    out.first_mut()?.opens = true;
    (2..=60).contains(&out.len()).then_some(out)
}

// Stands for the hash signs of a heading until the line is read.
const HEADING: char = '\u{1}';

// Takes off the marks of a formatted text: hash signs, stars for bold or
// slanted words, backticks. An accent goes too, but not from a name,
// which must be given back as it is written.
fn unmarked(task: &str) -> Option<String> {
    if task.contains([HEADING, '\u{2}']) || task.contains("```") {
        return None;
    }
    let text = re!(r"(?m)^[ \t]*#{1,6}[ \t]+").replace_all(task, "\u{1}");
    let text = text.replace("**", "");
    let text = re!(r"(^|[\s(])\*([A-Za-z][^*\n]*)\*").replace_all(&text, "$1$2");
    let text = re!(r"`([^`\n]{1,60})`").replace_all(&text, "$1");
    if text.is_ascii() {
        return Some(text.into_owned());
    }
    const ACCENTS: &[(&str, &str)] = &[
        ("àáâãäå", "a"),
        ("ç", "c"),
        ("èéêë", "e"),
        ("ìíîï", "i"),
        ("ñ", "n"),
        ("òóôõö", "o"),
        ("ùúûü", "u"),
    ];
    let mut out = String::with_capacity(text.len());
    let mut capital = false;
    let mut within = false;
    for letter in text.chars() {
        if letter.is_alphabetic() {
            capital = if within {
                capital
            } else {
                letter.is_uppercase()
            };
            within = true;
        } else {
            within = false;
        }
        match ACCENTS.iter().find(|(from, _)| from.contains(letter)) {
            Some(_) if capital => return None,
            Some((_, to)) => out.push_str(to),
            None => out.push(letter),
        }
    }
    Some(out)
}

// The prompt without a title in capitals at its head: "The Case of the
// Vanished Teapot." A list of names is no title: its words come again.
fn untitled(text: &str) -> String {
    let head = re!(
        r"^\s*((?:(?:The|A|An) )?(?:[A-Z][a-z']+|of|the|and|in|at|a|for|to|,)(?:,? (?:[A-Z][a-z']+|of|the|and|in|at|a|for|to))*)[.!:]\s+"
    );
    let Some(caps) = head.captures(text) else {
        return text.to_string();
    };
    let title = caps.get(1).map_or("", |m| m.as_str());
    let rest = caps.get(0).and_then(|m| text.get(m.end()..)).unwrap_or("");
    let words = text::words(title);
    let capital = |w: &&String| w.bytes().next().is_some_and(|b| b.is_ascii_uppercase());
    let later = text::words(rest);
    let again = |w: &&String| {
        capital(w)
            && later.contains(w)
            && !among(OPENERS, &w.to_ascii_lowercase())
            && text::count(&w.to_ascii_lowercase()).is_none()
    };
    let bears = |w: &String| {
        let w = w.to_ascii_lowercase();
        [HARD, DENY, FORMAT, CHANGES, BACK]
            .iter()
            .any(|list| among(list, &w))
    };
    let title = words.iter().filter(capital).count() >= 2
        && words.len() <= 9
        && !words.iter().any(bears)
        && !words.iter().any(|w| again(&w));
    if title {
        rest.to_string()
    } else {
        text.to_string()
    }
}

// "My daughter's homework": the asker's own family is not in the puzzle.
fn unkin(lower: &[String]) -> Vec<String> {
    const FAMILY: &str =
        "daughter son sister brother mother father mum dad wife husband cousin uncle aunt \
        nephew niece boss friend teacher neighbour neighbor sister-in-law brother-in-law";
    let mut out: Vec<String> = Vec::new();
    for word in lower {
        let whose = |list: &'static str| out.last().is_some_and(|w| among(list, w));
        let notes = among("notes notebook", word) && whose("his her my");
        if !(among(FAMILY, word) && whose("my our") || notes) {
            out.push(word.clone());
        }
    }
    out
}

/// Whether the prompt says something of its clues or its people that no
/// tool takes into account: "my notes are upside down", "the culprit
/// spoke last", "the oldest is a liar".
pub(super) fn upset(task: &str) -> bool {
    let text = task.to_ascii_lowercase();
    let told = re!(
        r"\bupside down\b|\bother way (?:round|around)\b|\bturned (?:round|around|upside)\b",
        r"|\bseen from (?:below|underneath|under|behind|outside)\b|\b(?:shuffled|exchanged|misheard|misprint|misprinted|jumbled)\b",
        r"|\b(?:somebody|someone|two of them|some of them) shares?\b|\b(?:honest|guilty|truthful|lying) one (?:is|was)\b",
        r"|\bthe (?:two |three )?(?:sisters|brothers|twins|girls|boys|women|men|cousins|couple) (?:are|were|is|was|sat|sit|came|finished|chose|have|had)\b",
        r"|\bhad (?:some )?help\b|\bhelped by\b|\bwith (?:some )?help from\b|\baccomplices?\b|\bgoals? counts?\b|\bwritten by a liar\b",
        r"|\b(?:culprit|guilty one|guilty person|thief) (?:spoke|lied|told|had)\b",
        r"|\b(?:scoreboard|notes|list|clues|memory|record|records|table) (?:is|are|was|were) (?:unreliable|faulty|wrong|incomplete|inaccurate)\b",
        r"|\b(?:he|she|they) (?:did|do) it together\b|\bwere (?:all )?drunk\b",
        r"|\b(?:one|person|woman|man) (?:by|near|beside) the (?:door|window|wall)\b|\bthe (?:redhead|blonde)\b|\b(?:woman|man) in red\b"
    );
    // The superlatives of places and numbers belong to the puzzles.
    const USUAL: &str = "fastest slowest quickest latest earliest lowest highest nearest closest best west largest \
        smallest greatest longest easiest simplest hardest finest newest furthest farthest";
    let picked = re!(r"\bthe (?:two |three )?([a-z]+est)\b")
        .captures_iter(&text)
        .filter_map(|caps| caps.get(1))
        .any(|m| superlative(m.as_str()) && !among(USUAL, m.as_str()));
    told.is_match(&text) || picked || re!(r"\bthe (?:oldest|eldest|youngest)\b").is_match(&text)
}

// "Tallest", which picks out one of the group.
pub(super) fn superlative(word: &str) -> bool {
    const OTHERS: &str =
        "rest guest interest test request honest dishonest forest harvest nest west chest \
        contest latest best quest pest protest suggest modest";
    word.len() > 4 && word.ends_with("est") && !among(OTHERS, word)
}

// Whether a subject line can be passed over: it names what is told below.
fn topic(title: &str) -> bool {
    text::words(title.trim()).iter().all(|w| {
        let w = w.to_ascii_lowercase();
        among("missing lost order between", &w)
            || ![
                HARD,
                DENY,
                TURNS,
                FORMAT,
                CHANGES,
                "first last top bottom loser alphabetical",
            ]
            .iter()
            .any(|list| among(list, &w))
    })
}

// Words for a puzzle.
pub(super) const PUZZLE: &str =
    "puzzle puzzles teaser brain-teaser brain riddle quiz whodunnit homework question";

// What people say on the way to a puzzle.
const TALK: &str = "final struggling escape room one crew hi hello hey ok okay so well now today tonight morning afternoon evening week time \
    got get stuck help mad crack solve solved solving work working try trying like love enjoy need \
    want wanted hand go please thanks really quite bit little quick small nice good fun fresh \
    classic logic logical tricky hard tough easy favourite favorite long app book magazine newspaper paper \
    website podcast radio show column corner page friend mate teacher music class school pub office lunch break \
    colleague anyone out about come comes grab pencil pen pencils ready settle driving beats remember reconstruct \
    tent weather foul rain rainy wind day sunday saturday friday monday tuesday wednesday thursday listeners readers \
    listener reader welcome sheet worksheet emergency seating plan mystery sports party dinner supper farewell board \
    game night things hoping gave set doing arguing old result results local league football knights-and-knaves \
    liars whodunnit made up around";

// Said of the puzzle itself these are harmless; of its people they may not be.
const LOOSE: &str = "another more back keep getting not cannot can't out up over about set old result results things time around made";

/// Whether two sentences ran together for want of a full stop: a small
/// word with a capital in the middle of one ("names please Then swap").
pub(super) fn run_on(stmts: &[Stmt]) -> bool {
    let joined = |words: &[String]| {
        words.windows(2).enumerate().any(|(at, pair)| {
            let [before, word] = pair else { return false };
            let lower = word.to_ascii_lowercase();
            // "Sorted A to Z", "on Puzzle Corner".
            let letter = word == "A" && words.get(at + 2).is_some_and(|w| w == "to");
            word != "I"
                && !letter
                && !among(PUZZLE, &lower)
                && word.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
                && word.bytes().skip(1).all(|b| b.is_ascii_lowercase())
                && before.bytes().any(|b| b.is_ascii_lowercase())
                && [CLOSED, CHANGES, BACK]
                    .iter()
                    .any(|list| among(list, &lower))
        })
    };
    stmts.iter().any(|stmt| joined(&stmt.words))
}

/// Whether every sentence has a hold in the puzzle: it names somebody or
/// something that is told of elsewhere, asks for the reply, or is made of
/// words that can do no harm. "Start from the end" and "a few of them
/// left early" have none, and might change anything.
pub(super) fn grounded(task: &str) -> bool {
    let Some(stmts) = layout(task) else {
        return false;
    };
    if run_on(&stmts) {
        return false;
    }
    let names = names(&stmts);
    let mark = |w: &String| !w.bytes().any(|b| b.is_ascii_alphanumeric());
    stmts.iter().all(|stmt| {
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        let changes = |w: &String| among(CHANGES, w) || among(BACK, w);
        let held = |w: &String| {
            w.len() > 2 && ![CLOSED, CHANGES, BACK, PUZZLE].iter().any(|list| among(list, w))
                && !among("someone somebody anyone anybody", w) && text::count(w).is_none() && told(&stmts, stmt, w)
        };
        // "Somebody ate the last slice of cake", when the question asks who ate it.
        let asked = |w: &String| {
            w.len() > 2 && ![CLOSED, CHANGES, BACK, PUZZLE, REPLY].iter().any(|list| among(list, w))
                && text::count(w).is_none()
                && stmts.iter().any(|other| {
                    other.ask && !std::ptr::eq(other, stmt)
                        && other.words.iter().any(|o| kin(&o.to_ascii_lowercase(), w))
                })
        };
        let has = |list: &'static str| lower.iter().any(|w| among(list, w));
        // "The colours differ too": the only one of those words a clue is likely to hold.
        let upset = |w: &String| among(CHANGES, w) && w != "too" || among("over then before next previous", w);
        let still = !lower.iter().any(upset);
        let counts = lower.iter().any(|w| text::count(w).is_some());
        let form = has("json array object name names word number integer digit digits order who which winner result");
        // "The rest are false", "who never lie", "a defeat earned nothing".
        let tally = has("true false truth lie lies honest liar liars lying truthful")
            && (counts || has("none all rest others always never every whose only"));
        let scoring = has("win wins defeat defeats loss draw draws lose loses losing winning")
            && (counts || has("nothing nil zero none point points"));
        // "Five islanders speak."
        let group = lower.iter().any(|w| text::count(w) == Some(names.len())) && !lower.iter().any(changes);
        let asks = requests(stmt);
        stmt.quote.is_some()
            || stmt.words.iter().any(|w| names.contains(w))
            || stmt.ask && !lower.iter().any(|w| among(CHANGES, w) && !told(&stmts, stmt, w))
            || asks && (form || still && lower.iter().any(held))
            || !asks && (still || counts) && lower.iter().any(|w| held(w) || asked(w))
            || tally
            || re!(r"^the (?:other [a-z]+|rest|others) (?:are|is) (?:not|false|untrue)$").is_match(&lower.join(" "))
            || scoring
            || group
            || ruled(&lower)
            || lower.iter().all(|w| mark(w) || among(CLOSED, w) && !changes(w))
    })
}

/// Marks the talk before anybody is named ("Stuck on a puzzle from
/// an app, anyone want a go?"): it speaks of the puzzle or of the asker,
/// or is no full sentence, and holds nothing that bears on the rules.
pub(super) fn chatter(stmts: &mut [Stmt], names: &[String]) {
    let chat = |stmt: &Stmt| {
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        // "A classic liars puzzle" only names its kind.
        let lower: Vec<String> = re!(r"\b(?:liars?|truth|logic|order|race|seating) (?:puzzle|riddle|teaser|problem)\b|\b(?:last|first|next) question\b|\b(?:hard|tricky|tough|easy) one\b|\bquestion about [a-z]*? ?points\b|\bno (?:use|good)\b")
            .replace_all(&unkin(&lower).join(" "), "puzzle")
            .split(' ')
            .map(str::to_string)
            .collect();
        let any = |list: &'static str| lower.iter().any(|w| among(list, w));
        stmt.quote.is_none()
            && !stmt.words.iter().any(|w| names.contains(w))
            && (any(PUZZLE)
                || !any(LOOSE)
                    && !any("each every all everyone everybody both that those they them it")
                    && !lower.windows(2).any(|p| p == ["one", "of"]))
            && lower.iter().all(|w| {
                !w.bytes().any(|b| b.is_ascii_alphanumeric())
                    || w == "'s"
                    || among(PUZZLE, w)
                    || among(TALK, w)
                    || among(CLOSED, w)
                    || any(PUZZLE) && among(LOOSE, w)
            })
            && !stmt.words.last().is_some_and(|w| w == ":")
    };
    let named = |stmt: &Stmt| stmt.quote.is_some() || stmt.words.iter().any(|w| names.contains(w));
    let until = stmts.iter().position(named).unwrap_or(0);
    let trying = re!(
        r"(?i)^(?:i am|we are) (?:just |still )?(?:trying|hoping|struggling|arguing) (?:to|with) "
    );
    for (at, stmt) in stmts.iter_mut().enumerate() {
        stmt.chat = (at < until || trying.is_match(&stmt.words.join(" "))) && chat(stmt);
    }
}

// Whether a heading can be passed over: a few words, with no number, no
// denial, nothing about order or reply, and nothing that changes a puzzle.
fn heads(title: &str) -> bool {
    const BEARS: &str =
        "first last top bottom winner loser alphabetical alphabetically truth true \
        everyone everybody all each every only both same different before after left right \
        clockwise anticlockwise points";
    let words = text::words(title.trim());
    words.len() <= 7
        && !title.contains(['?', '"'])
        && words.iter().skip(1).all(|w| !name(w))
        && words.iter().all(|w| {
            let w = w.to_ascii_lowercase();
            // What is gone is the answer, in a heading.
            among("lost missing", &w)
                || ![
                    CHANGES,
                    BACK,
                    "is are was were be has have had can will do does did must should may",
                ]
                .iter()
                .any(|list| among(list, &w))
                    && ![HARD, DENY, TURNS, FORMAT, BEARS]
                        .iter()
                        .any(|list| among(list, &w))
                    && text::count(&w).is_none()
                    && text::ordinal(&w).is_none()
        })
}

// A question mark inside quoted speech does not make the statement a question.
fn inline_quote_free(piece: &str) -> bool {
    !piece.trim().ends_with("?\"")
}

/// Marks the statements in front of the first clue: the first that
/// quotes somebody or names one or two of the people.
pub(super) fn mark(stmts: &mut [Stmt], names: &[String]) {
    for stmt in stmts {
        let named = names
            .iter()
            .filter(|name| stmt.words.contains(name))
            .count();
        if stmt.quote.is_some() || [1, 2].contains(&named) && !stmt.ask {
            break;
        }
        stmt.early = true;
    }
}

/// Whether the prompt speaks of somebody only through one of its people:
/// "Bo's flatmate", "the coach of Ana". What it says of them is not said
/// of the people themselves.
pub(super) fn related(stmts: &[Stmt], names: &[String]) -> bool {
    const KIN: &str =
        "friend friends brother brothers sister sisters mother father mum dad parents \
        coach trainer colleague colleagues flatmate flatmates roommate housemate partner wife \
        husband son daughter child children cousin uncle aunt nephew niece boss assistant \
        teammate team-mate classmate rival rivals teacher pupil twin guest guests mate mates \
        captain family parent grandmother grandfather";
    let person = |word: &String| names.contains(word);
    let other = |word: &String| among(KIN, &word.to_ascii_lowercase());
    stmts
        .iter()
        .flat_map(|stmt| [Some(&stmt.words), stmt.quote.as_ref()])
        .flatten()
        .any(|words| {
            let owned = words.windows(3).any(
                |w| matches!(w, [who, mark, noun] if person(who) && mark == "'s" && other(noun)),
            );
            let of = words
                .windows(3)
                .any(|w| matches!(w, [noun, of, who] if person(who) && of == "of" && other(noun)));
            owned || of
        })
}

fn name(word: &str) -> bool {
    let mut letters = word.bytes();
    (2..=12).contains(&word.len())
        && letters.next().is_some_and(|b| b.is_ascii_uppercase())
        && letters.all(|b| b.is_ascii_lowercase())
}

/// The capitalised words that name somebody or something, in order of
/// first appearance. A word seen only at the start of statements counts
/// only when it stands in a list of names or speaks.
pub(super) fn names(stmts: &[Stmt]) -> Vec<String> {
    let runs = || {
        stmts
            .iter()
            .flat_map(|stmt| [Some(&stmt.words), stmt.quote.as_ref()])
            .flatten()
    };
    let lower: HashSet<&str> = runs()
        .flatten()
        .map(String::as_str)
        .filter(|w| w.bytes().all(|b| b.is_ascii_lowercase()))
        .collect();
    let ordinary = |word: &str| {
        let word = word.to_ascii_lowercase();
        lower.contains(word.as_str())
            || among(OPENERS, &word)
            || among(MORE_OPENERS, &word)
            || text::count(&word).is_some()
            || text::ordinal(&word).is_some()
    };
    // "A Knight" is a kind of person, not somebody's name.
    let titles: HashSet<&str> = runs()
        .flat_map(|run| run.windows(2))
        .filter(|pair| {
            matches!(
                pair.first().map(String::as_str),
                Some("a" | "an" | "A" | "An")
            )
        })
        .filter_map(|pair| pair.get(1).map(String::as_str))
        .collect();
    let titled = |word: &str| {
        titles.contains(word) || titles.iter().any(|title| format!("{title}s") == word)
    };
    // Where the prompt lists its names, a word that only opens a
    // statement and is in no list is an ordinary word.
    let joined = |pair: &[String]| matches!(pair, [a, join, b] if name(a) && name(b) && matches!(join.as_str(), "," | "and" | "or" | "&"));
    let listing = runs().any(|run| run.windows(3).filter(|w| joined(w)).count() >= 2);
    const DAYS: &str = "Monday Tuesday Wednesday Thursday Friday Saturday Sunday";
    const MONTHS: &str = "January February March April May June July August September October \
        November December";
    let mut out: Vec<String> = Vec::new();
    for stmt in stmts {
        for (run, head) in [(Some(&stmt.words), true), (stmt.quote.as_ref(), false)] {
            let Some(run) = run else { continue };
            for (at, word) in run.iter().enumerate() {
                if !name(word) || titled(word) || out.contains(word) {
                    continue;
                }
                let word_at = |i: Option<usize>| i.and_then(|i| run.get(i)).map(String::as_str);
                let joins = |w: Option<&str>| matches!(w, Some("," | "and" | "or" | "&"));
                let dated = matches!(
                    word_at(at.checked_sub(1)),
                    Some("in" | "of" | "since" | "last" | "this")
                );
                // "Mrs Hale's class": somebody outside the puzzle.
                const FORMS: &str = "Mr Mrs Ms Miss Dr Sir Madam Professor Aunt Uncle Coach";
                let addressed = among(FORMS, word)
                    || word_at(at.checked_sub(1)).is_some_and(|w| among(FORMS, w));
                if among(DAYS, word) || among(MONTHS, word) && dated || addressed {
                    continue;
                }
                let after = joins(word_at(Some(at + 1)))
                    && (word_at(Some(at + 2)).is_some_and(name)
                        || (joins(word_at(Some(at + 2)))
                            && word_at(Some(at + 3)).is_some_and(name)));
                let before = joins(word_at(at.checked_sub(1)))
                    && word_at(at.checked_sub(2)).is_some_and(name);
                let speaks =
                    head && stmt.quote.is_some() && run.iter().filter(|w| name(w)).count() == 1;
                let opens = at == 0 || word_at(at.checked_sub(1)) == Some("(");
                let led = word_at(at.checked_sub(1)) == Some(":");
                // A word that opens a statement is a name when no ordinary
                // word could stand there: "Quin is in the seat ...".
                let next = word_at(Some(at + 1)).map(str::to_ascii_lowercase);
                let subject = at == 0
                    && !listing
                    && run.len() >= 3
                    && !ordinary(word)
                    && next.is_some_and(|next| {
                        !among(AFTER_OPENER, &next) && text::count(&next).is_none()
                    });
                // A row of a table: "Hornets : 6".
                let marked = usize::from(matches!(word_at(Some(1)), Some(":" | "-")));
                let row = at == 0
                    && !ordinary(word)
                    && word_at(Some(1 + marked)).and_then(text::count).is_some()
                    && (marked == 1 || run.len() == 2);
                let sure = after
                    || row
                    || before
                    || speaks
                    || subject
                    || (!opens && !led && !among(OPENERS, &word.to_ascii_lowercase()))
                    || (led
                        && !ordinary(word)
                        && (!stmt.opens || runs().flatten().filter(|w| *w == word).count() > 1));
                if sure {
                    out.push(word.clone());
                }
            }
        }
    }
    // The longest list of names is the cast. Another capitalised word
    // that is in no list and stands only where the scene is set ("Mill
    // Lane") names a place.
    let lists = |stmt: &Stmt| -> Vec<Vec<String>> {
        let inside = stmt
            .words
            .split(|w| w == ":" || w == "(" || w == ")" || w == "-");
        inside
            .flat_map(|run| (3..=9).rev().find_map(|n| lists(run, n).into_iter().next()))
            .map(|(_, _, list)| list)
            .filter(|list| list.iter().all(|w| name(w)))
            .collect()
    };
    let all: Vec<Vec<String>> = stmts.iter().flat_map(lists).collect();
    let cast = all
        .iter()
        .max_by_key(|list| list.len())
        .cloned()
        .unwrap_or_default();
    let set = |stmt: &Stmt| {
        stmt.quote.is_none()
            && (stmt.opens || cast.iter().all(|person| stmt.words.contains(person)))
    };
    if !cast.is_empty() {
        out.retain(|word| {
            all.iter().flatten().any(|w| w == word)
                || !stmts.iter().all(|stmt| {
                    let quoted = stmt.quote.as_ref().is_some_and(|said| said.contains(word));
                    !quoted && (set(stmt) || !stmt.words.contains(word))
                })
        });
    }
    out
}

// More ordinary words that open statements, beyond the shared list.
const MORE_OPENERS: &str = "final data scoring statements persons teams format points required \
    output constraints facts conditions problem exercise item section input table contents \
    owners players names set match solve rebuild reconstruct quick help precisely somebody ok \
    okay well hi hello thanks thank asked contestants competitors guests seating seats scores \
    totals standings league objective goal wanted needed nobody everybody anybody whoever \
    please kindly reply respond send write state present express return pick print put \
    arrange consider suppose known unknown remember recall background context setup scenario \
    morning afternoon evening greetings dear cheers info information details summary rules clues hints notes people participants members \
    amongst somewhere sometime meanwhile hence next lastly overall evidently apparently \
    curiously interestingly importantly crucially additionally separately elsewhere";

// A word after an opener that shows the opener was not somebody's name.
const AFTER_OPENER: &str = "the a an of one me you us for with in on at it this that these those \
    i my your out to as only just all each every up down from by about what who which how if \
    when there here some any no their his her its our them him please : - ( ) , ; table";

// Words that are never passed over unread, wherever they stand.
const HARD: &str = "skip skips skipped skipping omit omits omitted omitting mostly mainly largely nearly almost quite wrongly if unless suppose supposing assume assuming imagine pretend instead otherwise \
    would could should might may swap swapped swaps switch switched switches twice thrice half \
    double false lie lies lied lying liar liars wrong mistaken mistake error untrue incorrect \
    extra additional removed absent missing empty vacant unoccupied reverse reversed backwards \
    backward ignore disregard forget change changed changes except excepting exception excluding \
    sometimes often usually rarely maybe perhaps possibly probably inverse inverted minus plus \
    bonus penalty penalised penalized disqualified deducted doubled halved leg legs replay \
    replayed abandoned cancelled void forfeit forfeited random randomly alternate alternates \
    alternately partial provisional interim however although unlike contrary failed fails fail \
    almost nearly hardly barely scarcely refuse refused refuses unable deny denies denied doubt \
    doubts hypothetically hypothetical alternatively second-last penultimate swapping trick away outward \
    outwards \
    tricky misleading mislead herring deliberately";

// Words that deny something.
const DENY: &str = "not no never none nobody without neither nor cannot nothing nowhere";

// With a denial these say that nothing is shared; alone they change the puzzle.
const SHARE: &str = "tie ties tied joint jointly level equal same shared share shares sharing \
    together twice repeat repeated repeats draw draws duplicate duplicates duplicated common simultaneously two both \
    dead heat dead-heat dead-heated deadheat drew alike identical else another other others";

// Changes the puzzle unless a denial stands with it.
const TIES: &str = "tie ties tied joint jointly level dead heat dead-heat dead-heated deadheat \
    simultaneously";

// Words about the wanted reply that this reader does not carry out.
const FORMAT: &str = "uppercase lowercase capital capitals capitalised capitalized caps comma \
    commas separated string sentence sentences quote quotes quoted backtick backticks fence \
    fenced code markdown field fields prefix prefixed suffix suffixed followed preceded lines \
    newline newlines bullet bullets bulleted reverse reversed descending backwards initials \
    initial letter letters abbreviation abbreviated abbreviate hyphen hyphens dash dashes slash \
    slashes semicolon semicolons space spaces tab tabs xml yaml csv html nested wrap wrapped \
    wrapping tuple tuples index indices indexed zero-based numbered surname surnames title titled \
    spelled spelt per plus count counts total explain explanation reasoning steps step show \
    showing justify why percentage fraction decimal rounded sum";

// Words that turn a statement round and are not in the lists above.
const TURNS: &str = "dislike dislikes disliked unlike unable unwilling unlikely uncertain unknown \
    unsure unrelated unseated disagree disagrees disagreed displaced misses missed lacks lack \
    lacking avoids avoid avoided avoiding refuses rejects rejected hates hate hated envies envy \
    older younger taller shorter richer poorer bigger smaller heavier lighter longer earlier \
    later sooner faster slower quicker higher lower further farther nearer closer better worse \
    brother sister mother father son daughter cousin wife husband married friend neighbour \
    neighbor neighbours neighbors boss opposite facing adjacent beside between above below \
    left right north south east west ahead behind front rear top bottom middle centre center \
    end ends first last winner won win wins lost lose loses beat beats beaten defeated";

/// Whether a word is one that is never passed over unread.
pub(super) fn hard(word: &str) -> bool {
    among(HARD, word)
}

/// Words before the colon at `lead` only introduce what follows it:
/// "What I remember:", "Clue three:".
fn introduces(words: &[String], lead: usize) -> bool {
    lead <= 12
        && words.iter().take(lead).all(|w| {
            let w = w.to_ascii_lowercase();
            among(FRAME, &w) || among(LEADS, &w)
        })
}

/// A clue without the words that only lead up to it, and without an
/// aside that adds nothing: "though I don't know which way round".
pub(super) fn bare(words: &[String]) -> Vec<String> {
    let lead = words
        .iter()
        .position(|w| w == ":")
        .filter(|at| introduces(words, *at));
    let aside = re!(
        r"(?i) ,? ?(?:though|but|and) (?:i|we) (?:do|can|could|did) not (?:know|remember|recall|say|tell|see) (?:which way round|(?:in )?(?:which|what) order|who was (?:first|ahead)|which (?:one )?(?:was|came) first)$"
    );
    let rest = words
        .get(lead.map_or(0, |at| at + 1)..)
        .unwrap_or(words)
        .join(" ");
    aside
        .replace(&rest, "")
        .split(' ')
        .map(str::to_string)
        .collect()
}

/// Whether a word denies something.
pub(super) fn denies(word: &str) -> bool {
    among(DENY, word)
}

/// Whether every denial among the words is the asker's own ("I can't recall").
pub(super) fn undenied(words: &[String]) -> bool {
    let lower: Vec<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();
    lower.iter().enumerate().all(|(at, word)| {
        let mine = (1..=3).any(|back| {
            at.checked_sub(back)
                .and_then(|i| lower.get(i))
                .is_some_and(|w| ["i", "we"].contains(&w.as_str()))
        });
        !among(DENY, word) || mine
    })
}

/// Whether an unread word may be passed over inside a clue or a request.
pub(super) fn risky(word: &str) -> bool {
    among(HARD, word)
        || among(DENY, word)
        || among(text::DANGER, word)
        || among(TURNS, word)
        || text::measure(word)
}

/// A statement read into symbols, with the unread words taken out.
pub(super) struct Read {
    pub(super) line: String,
    pub(super) unread: Vec<String>,
}

/// Reads words into symbols and takes out the words that have none.
/// Nothing is given when a word fits nowhere at all.
pub(super) fn read(reader: &Reader, words: &[String]) -> Option<Read> {
    let all = reader.read(words);
    let mut unread = Vec::new();
    let mut kept: Vec<&str> = Vec::new();
    for token in all.split(' ').filter(|t| !t.is_empty()) {
        if token == "!" {
            return None;
        }
        match token.strip_prefix('?') {
            Some(word) => unread.push(word.to_string()),
            None => kept.push(token),
        }
    }
    Some(Read {
        line: kept.join(" "),
        unread,
    })
}

// Words that lead into a clue without adding to it.
pub(super) const FRAME: &str =
    "recorded known noted remember recall know knows established determined \
    confirmed given first secondly thirdly additionally moreover furthermore finally lastly \
    apparently certainly definitely sure certain indeed besides clue fact condition conditions \
    facts clues hint found learned learnt observed told heard following been";

const LEADS: &str =
    "what i we you do is are the here this these my our so far number still can one \
    to have had able piece together managed gather from messages emails notes memory witnesses \
    two three four five six seven eight nine ten";

/// The symbols of a clue that is read whole: nothing in it may stay
/// unread but the words of a lead-in ("It is recorded that").
pub(super) fn careful(reader: &Reader, words: &[String]) -> Option<String> {
    let read = read(reader, &bare(words))?;
    read.unread
        .iter()
        .all(|word| among(FRAME, word))
        .then_some(read.line)
}

/// The symbols of quoted speech, all of which must be understood.
pub(super) fn whole(reader: &Reader, words: &[String]) -> Option<String> {
    let read = read(reader, words)?;
    read.unread.is_empty().then_some(read.line)
}

/// Whether two words are forms of one word: "broke" and "broken",
/// "seat" and "seated", "took" and "taken".
pub(super) fn kin(a: &str, b: &str) -> bool {
    const CHANGED: [&str; 18] = [
        "take takes took taken taking",
        "eat eats ate eaten eating",
        "steal steals stole stolen stealing",
        "leave leaves left leaving",
        "break breaks broke broken breaking",
        "drink drinks drank drunk drinking",
        "hide hides hid hidden hiding",
        "forget forgets forgot forgotten",
        "throw throws threw thrown",
        "run runs ran running runner runners",
        "sit sits sat sitting seat seats seated",
        "wear wears wore worn wearing",
        "ring rings rang rung",
        "do does did done",
        "man men",
        "woman women",
        "child children",
        "person people persons",
    ];
    // Forms of one word begin alike, but for these; most pairs end here.
    if a.bytes().next() != b.bytes().next() {
        return ["eat eats ate eaten eating", "go goes went gone going"]
            .iter()
            .any(|row| among(row, a) && among(row, b));
    }
    a == b
        || text::same_noun(a, b)
        || text::forms(a).iter().any(|form| form == b)
        || text::forms(b).iter().any(|form| form == a)
        || CHANGED.iter().any(|row| among(row, a) && among(row, b))
}

/// Whether a word stands in another statement of the setting, so that
/// it names something the prompt has already told of.
pub(super) fn told(stmts: &[Stmt], not_in: &Stmt, word: &str) -> bool {
    // A statement does not vouch for itself, nor does a copy of it.
    let itself = |stmt: &Stmt| not_in.words.iter().all(|w| stmt.words.contains(w));
    stmts
        .iter()
        .filter(|stmt| stmt.quote.is_none())
        .any(|stmt| {
            stmt.words
                .iter()
                .any(|other| kin(&other.to_ascii_lowercase(), word))
                && !itself(stmt)
                && (stmt.opens || !requests(stmt))
        })
}

/// What a tool takes to be part of the setting of its puzzle.
#[derive(Clone, Copy)]
pub(super) struct Scene<'a> {
    pub(super) n: usize,
    /// Symbols that may stand in a setting.
    pub(super) allowed: &'a [&'a str],
    /// Numbers besides one and the size of the group.
    pub(super) numbers: &'a [usize],
    /// Whether places and sides mean nothing to the puzzle.
    pub(super) story: bool,
    /// Whether the statement may tell of a deed ("removed the file").
    pub(super) deed: bool,
}

// Whether every "same" is said of something other than a kind.
fn same_place(lower: &[String]) -> bool {
    lower.iter().enumerate().filter(|(_, w)| *w == "same").all(|(at, _)| {
        lower.get(at + 1).is_some_and(|next| {
            among("floor street town village team office building school class company road club ship \
                family department island", next)
        })
    })
}

impl Scene<'_> {
    /// Whether a statement only sets the scene. A word from the risk
    /// lists declines it, as does a denial that is not about nothing
    /// being shared ("no ties", "no two alike") or about the asker ("I
    /// can't see"). The only numbers are one, the size of the group and
    /// the stated ones; people appear all together or not at all. A
    /// statement with unread words must also have a reason to be there:
    /// it opens the prompt, speaks of the whole group or of the asker, or
    /// announces what follows, or (`lists`) spells out the things of the
    /// puzzle. Any other could be a clue in words this
    /// reader does not know. Gives whether everybody is listed.
    pub(super) fn admits(
        &self,
        reader: &Reader,
        stmts: &[Stmt],
        stmt: &Stmt,
        lists: bool,
    ) -> Option<bool> {
        if stmt.chat {
            return Some(false);
        }
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        let denied = lower.iter().any(|word| among(DENY, word));
        let shares = lower.iter().any(|word| among(SHARE, word));
        // "No product twice" denies a repeat; it does not ask for one.
        // "Missing cake." may head a story of a theft.
        let title = self.story && stmt.opens && lower.len() <= 4;
        // A thing that "lies on" a place is not somebody lying.
        let lain = |word: &String| {
            let pair = |p: &[String]| matches!(p, [verb, next] if verb == word && among("a an the on in to at next beside between", next));
            !self.story
                && among("lie lies", word)
                && lower.windows(2).any(pair)
                && !lower.iter().any(|w| {
                    among(
                        "clue clues statement statements truth fact facts tells told liar",
                        w,
                    )
                })
        };
        let hard = |word: &String| {
            !lain(word)
                && among(HARD, word)
                && !(denied && among(SHARE, word))
                && !((title || self.deed) && among("missing removed", word))
        };
        let ties = |word: &String| among(TIES, word) && !denied;
        if lower.len() > 90 || lower.iter().any(|w| hard(w) || ties(w)) {
            return None;
        }
        if !shares && !undenied(&stmt.words) {
            return None;
        }
        // "By one point" measures something; "one of them" does not.
        let measured = lower.windows(2).any(|pair| {
            matches!(pair, [k, unit] if text::count(k).is_some() && text::measure(unit) && !["time", "times"].contains(&unit.as_str()))
        });
        let read = read(reader, &stmt.words)?;
        let own = unkin(&lower);
        if measured
            || !self.story
                && read
                    .unread
                    .iter()
                    .any(|w| among(TURNS, w) && own.contains(w))
        {
            return None;
        }
        let mut seen: Vec<&str> = Vec::new();
        // "Round three, contestants!" is a title and counts nothing.
        let headline = stmt.opens
            && lower.len() <= 5
            && !lower
                .iter()
                .any(|w| among("is are was were has have had do does did", w))
            && !read.line.contains('@');
        let tokens: Vec<&str> = read.line.split(' ').filter(|t| !t.is_empty()).collect();
        let whole = tokens.iter().filter(|t| t.starts_with('@')).count() == self.n;
        for (at, token) in tokens.iter().enumerate() {
            if token.starts_with('@') {
                if seen.contains(token) {
                    return None;
                }
                seen.push(token);
            } else if let Ok(number) = token.parse::<usize>() {
                // "No two of them tied" counts nobody.
                let pair = number == 2 && shares && denied;
                if ![1, self.n].contains(&number)
                    && !self.numbers.contains(&number)
                    && !pair
                    && !headline
                {
                    return None;
                }
            } else if *token == "same" && same_place(&lower) {
                // "They work on the same floor."
            } else if *token == "top"
                && whole
                && tokens
                    .get(at + 1)
                    .is_none_or(|t| t.parse::<usize>().is_err())
            {
                // "They walked to the chapel at the top: ..."
            } else {
                const PLAIN: &str =
                    "when , ; : ( ) - & or 's not no neither nor = either who which";
                // "Ranked 1st to 7th" spans all the places.
                let span = [String::from("o1"), format!("o{}", self.n)];
                let spans = span.iter().any(|end| end == token)
                    && span.iter().all(|end| tokens.contains(&end.as_str()));
                if !among(PLAIN, token) && !self.allowed.contains(token) && !spans {
                    return None;
                }
            }
        }
        let told_word = |word: &String| !risky(word) && told(stmts, stmt, word);
        let speaks = |list: &'static str| own.iter().any(|word| among(list, word));
        let mark = |word: &String| word == "'s" || !word.bytes().any(|b| b.is_ascii_alphanumeric());
        // Words that neither add to the puzzle nor change it.
        let plain = |word: &String| {
            mark(word)
                || among(CLOSED, word)
                || told_word(word)
                || text::count(word).is_some_and(|k| k == 1 || k == self.n)
                || denied && among(SHARE, word)
        };
        // Phrases that only seem to single something out: dates, "took part",
        // "the last slice of the cake", "and no one else was involved".
        let phrase = re!(
            r"\b(?:last|this|one|that|the other) (?:night|day|week|weekend|month|year|summer|winter|autumn|spring|morning|evening|afternoon|sunday|monday|tuesday|wednesday|thursday|friday|saturday)\b",
            r"|\b(?:took|take|takes|taking|taken) part\b|\b(?:and )?(?:no one|nobody) else(?: was involved| did it| helped)?$",
            r"|\b(?:noted|written|wrote|taken|took) down\b|\band (?:only one|one and only one|only one of them) did it$|\band only one of them did it$",
            r"|\blast (?:piece|slice|tin|bit|bottle|packet|box|jar)\b|\b(?:no|and no) [a-z]+ twice\b"
        );
        let text = own.join(" ");
        let words: Vec<String> = phrase
            .replace_all(&text, "")
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let asked = |word: &String| {
            word.len() > 2
                && !among(CLOSED, word)
                && !among(REPLY, word)
                && (!among(BACK, word) || among("left leave leaves take takes took taken", word))
                && text::count(word).is_none()
                && stmts.iter().any(|other| {
                    !std::ptr::eq(other, stmt)
                        && requests(other)
                        && other
                            .words
                            .iter()
                            .any(|w| kin(&w.to_ascii_lowercase(), word))
                })
        };
        let unread = |word: &String| read.unread.contains(word);
        // What a sentence about the people or the things may not hold: a
        // change to them, or a second look at some of them.
        let picks = |w: &String| superlative(w) || among("oldest eldest youngest", w);
        // "The cake is missing", of the thing the question is about.
        let lost = words.iter().any(|w| !among(CHANGES, w) && asked(w));
        let changed =
            re!(r"\b(?:left|leave|leaves|take|takes|taken|took)(?: [a-z]+)? (?:out|off|away)\b")
                .is_match(&text)
                || words.iter().any(|w| {
                    (among(CHANGES, w) || picks(w))
                        && unread(w)
                        && !(self.deed && (asked(w) || w == "missing" && lost || w == "culprit"))
                });
        // Any other sentence may not even look back.
        let touched = words
            .iter()
            .any(|w| (among(CHANGES, w) || among(BACK, w) || picks(w)) && !among(CLOSED, w));
        let numbering = !self.numbers.is_empty()
            && tokens.iter().any(|t| t.parse::<usize>().is_ok())
            && !speaks("other others opposite far far-off back same")
            && lower
                .iter()
                .any(|w| among("numbered labelled labeled number numbers go run", w));
        // "Five benches", "all six of us": the size of the group with its noun.
        let counted = lower.iter().enumerate().any(|(at, w)| {
            let next = lower.get(at + 1).map_or("", String::as_str);
            let noun = if next == "of" {
                lower.get(at + 2).map_or("", String::as_str)
            } else {
                next
            };
            text::count(w) == Some(self.n)
                && (among("us them friends people", noun)
                    || noun.len() > 2
                        && !among(CLOSED, noun)
                        && !risky(noun)
                        && (stmt.opens || told(stmts, stmt, noun)))
        });
        let rule = {
            let known = |word: &String| plain(word) || among(RULE, word);
            read.unread.iter().all(known)
                && words.iter().all(|w| !unread(w) || known(w))
                && ruled(&words)
        };
        // "Each locker holds one book": every "one" with a thing of the puzzle after it.
        let one_each = speaks("each every everyone everybody per") && {
            let ones = lower.iter().enumerate().filter(|(_, w)| *w == "one");
            let some = lower.iter().any(|w| w == "one");
            let mut nouns = ones.map(|(at, _)| {
                lower.get(at + 1).is_some_and(|w| {
                    among("statement claim sentence remark thing", w)
                        || !among(CLOSED, w)
                            && told_word(w)
                            && !among(CHANGES, w)
                            && !among(BACK, w)
                })
            });
            some && nouns.all(|good| good)
                && read.unread.iter().all(|w| {
                    plain(w)
                        || among(
                            "thing assigned contains contain holds hold gets get exactly",
                            w,
                        )
                })
        };
        let story = !words.iter().take(2).any(|w| among("they he she it", w)) && !changed;
        // "The one who broke it had a brother", "a woman broke it": clues.
        let described = speaks(
            "whoever who whose man woman boy girl men women lady gentleman tall short old young",
        );
        // Nothing in the story of the deed may look back at the clues.
        let looks = words
            .iter()
            .any(|w| among("those these above below following", w) || among(BACK, w) && !asked(w));
        // "Left" or "took" alone may be another matter ("read left as right").
        let deed = own.iter().any(|w| asked(w) && !among(BACK, w));
        // "Only one pupil did it."
        let doer = self.deed
            && re!(r"^(?:it was (?:only|just|exactly) (?:one|1) (?:person|[a-z]+)|(?:only|just|exactly) (?:one|1)(?: [a-z]+| of (?:them|us))? (?:did it|was (?:guilty|involved|to blame)))$")
                .is_match(&lower.join(" "));
        let kind = rule
            || doer
            || if whole || lists || numbering {
                // The people, the things or the places of the puzzle, spelt out.
                !changed
            } else if self.deed && !stmt.ask && (deed || counted && lower.len() <= 8) {
                // The deed that the question asks about.
                story
                    && !described
                    && !looks
                    && !speaks("they he she them few several most many some")
            } else if counted && stmt.early {
                story
            } else {
                // Anything else must be made of words that can do no harm.
                !touched && (one_each || words.iter().all(plain) && !tokens.contains(&"1"))
            };
        let reason = kind;
        (reason && (seen.is_empty() || whole)).then_some(whole)
    }
}

// Words that can do no harm: small words, the words for the clues and for
// telling them, for the puzzle and for having or being.
pub(super) const CLOSED: &str = "using come comes about a an the of to in on at for from with by as and or that this these those here there it \
    its i we me us my our you your they them their he she his her who which what how \
    is are was were be been being am has have had having do does did can could may will would \
    each every all everyone everybody own per apiece so far still just also \
    clue clues fact facts hint hints statement statements information info note notes rule rules \
    condition conditions constraint constraints claim claims sentence sentences \
    follow follows following below above given give gives gave provided supplied reproduced printed shown listed \
    written recorded noted known know tell tells told say says said asked questioned interviewed \
    replied remember recall sure certain established confirmed found learned learnt gathered collected \
    puzzle puzzles riddle riddles teaser brain-teaser problem data setup carefully closely afterwards later answer answers reply replies much make makes made \
    record records log logs interview interviews reads read group chat call \
    people person persons different distinct separate appear appears yes ok okay when";

// Words for the reply itself.
pub(super) const REPLY: &str =
    "json array object name names word words number integer digit digits answer reply order list";

// Words that change what is told or add to it.
pub(super) const CHANGES: &str = "too along again once twice thrice more less fewer extra additional another \
    remaining rest half third quarter double doubled doubles triple tripled halve halved instead except apart \
    backward backwards reverse reversed reverses reversing opposite wrong wrongly mistake mistakes mistaken \
    error errors false untrue ignore ignored ignoring disregard forget count counts counted add added adds \
    adding remove removed removes removing drop dropped drops cancel cancelled canceled cancels void \
    disqualified withdrawn withdrew swap swapped swaps switch switched exchange exchanged replace replaced \
    replaces change changed changes move moved moves missing omit omitted skip skipped repeat repeated \
    repeats restart nearly almost partly upside treat pretend suppose if unless until \
    accomplice accomplices culprit thief guilty partner couple trio twin twins unreliable faulty forged \
    invented misremembered misheard misprint joke joked joking rumour shuffled mixed drunk spy";

// Words that look back at what is told or at a part of it.
pub(super) const BACK: &str = "old new former original previously same other others else then after before without back start starts started over begin \
    begins next previous last first middle nobody none nothing neither only few some several most many any \
    part up down round around off away out left take takes taken took leave leaves both";

// The words of the rules that every such puzzle has.
const RULE: &str = "duplicate duplicates never draws within category categories differ no not nobody none two three four five six seven eight same twice repeat repeats tie ties tied \
    dead heat heats level finish finished finishes came come arrive arrived reached cross crossed line together \
    time times moment once other others against one anyone else play plays played met meet meets single robin \
    round pair pairs side sides team teams match matches exactly occur occurs without share shares shared used \
    distance distances apart equal equally seat seats chair chairs city colour kinds sorts types clans tribes \
    camps classes island village town live lives lived";

// Whether a sentence states one of those rules: no ties or repeats,
// everybody plays everybody once, even spacing, two kinds of people.
fn ruled(words: &[String]) -> bool {
    let has = |list: &'static str| words.iter().any(|w| among(list, w));
    let denied = has("no not never nobody none without");
    denied
        && has("two ties tie tied heat heats level repeats draws city colour")
        && has(
            "draws ties tie tied heat heats level repeats same twice together share shares shared",
        )
        || denied
            && has("twice repeats duplicate duplicates")
            && !has("play plays played met meet meets")
        || has("play plays played met meet meets")
            && has("once time")
            && has("other pair robin")
            && !denied
        || has("differ") && has("each every all") && has("category categories") && !denied
        || has("distance distances") && has("same equal") && has("apart") && !denied
        || !denied
            && {
                // "The two sorts trade places at noon" says more than that there are two.
                let text = words.join(" ");
                let kinds =
                    re!(r"\btwo (?:kinds|sorts|types|clans|tribes|camps|classes)(?: of [a-z]+)?\b");
                kinds.is_match(&text)
                && kinds.replace_all(&text, "").split_whitespace().all(|w| {
                    !w.bytes().any(|b| b.is_ascii_alphanumeric())
                        || among(CLOSED, w)
                        || among("one island village town clan tribe live lives lived inhabited inhabitants populated home exactly only", w)
                })
            }
}

/// Whether a statement asks for something or says how to reply.
pub(super) fn requests(stmt: &Stmt) -> bool {
    const MARKS: &str =
        "json array reply respond output format key keys alphabetical alphabetically";
    const VERBS: &str = "give list name identify tell find determine deduce work reconstruct \
        set state match write provide present report send show figure establish solve rebuild \
        indicate specify pick say print submit return express put arrange rank sort answer \
        required task goal please help can could wanted needed objective what which who how \
        whose where begin start use";
    let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
    // "So just tell me ...", "And which ...".
    let first = lower
        .iter()
        .map(String::as_str)
        .find(|w| !among("just so then now and also ok , please kindly", w))
        .unwrap_or("");
    let opener = lower.first().map_or("", String::as_str);
    let wish = re!(
        r"\b(?:i would like|i (?:only |just |really )?(?:want|need)|what i (?:want|need|am after)|(?:your|the) (?:answer|reply|response)|(?:is|are) to be (?:given|written|stated|listed|named|sent|reported|returned)|(?:invited|asked|required|supposed|has|have|needs?|wants?|got) to (?:work out|say|name|write|find|give|put|reconstruct|identify|determine|decide|list|state|tell|solve|figure)|if .* (?:write|say|reply|give|answer|put|state|respond))\b"
    );
    // "Just the name, please."
    let terse = among("just only simply", opener)
        && lower
            .iter()
            .any(|w| among("name names word number digits", w));
    stmt.quote.is_none()
        && (stmt.ask
            || lower.iter().any(|word| among(MARKS, word))
            || among(VERBS, first)
            || terse
            || wish.is_match(&lower.join(" ")))
}

/// The asker speaking of themselves: nothing that changes the puzzle.
pub(super) const ASKER: Table = &[
    (
        "last night|last week|last weekend|last month|last year|last season|last summer|last winter|yesterday",
        "when",
    ),
    ("not only|not just|not merely|not simply|not even", "!"),
    (
        "in those days|those days|you will find|you will see|you can find|you can see|you find|between them they|one by one|i have lost|i lost|we have lost|we lost|named after|look after|looks after",
        "",
    ),
    (
    "i can not|i could not|i do not|i did not|i have not|i am not|i can|i could|i would|i will|i must|i should|i may|i might|we can not|we do not|you can|can you|could you|would you|will you|if i start|if we start|if you start|if i begin|if we begin|if you begin|i|we|you|my|our|your|me|us",
        "",
    ),
];

/// Words of a request, read the same way by every tool.
pub(super) const REQUEST: Table = &[
    ("json", "json"),
    ("array|list|sequence", "arr"),
    ("object|map|dictionary|mapping|dict", "obj"),
    ("name|names", "names"),
    ("key|keys|keyed", "keys"),
    ("value|values", "vals"),
    (
        "alphabetical|alphabetically|alphabetic|a to z|a-to-z|a-z|alphabet|abc",
        "alpha",
    ),
    ("order|ordered|sorted|arranged|sort|ordering", "order"),
    ("digits|digit|number|integer|numeral|whole number", "num"),
    ("word|words", "word"),
    ("how many", "howmany"),
    ("who|whom|whose", "who"),
    ("which|what", "which"),
    ("where", "where"),
    ("sort it|then sort|then reverse|then swap", "!"),
    ("and|then|plus", "&"),
];

// Stock phrases that only say "and nothing else".
pub(super) fn unpadded(words: &[String]) -> Vec<String> {
    let bare = re!(
        r"(?i)\b(?:and |with |but )?(?:(?:no|without|without any|not any|omit|omitting|skip) (?:(?:other|further|extra|additional|accompanying|more|any|surrounding|added) )*(?:text|words?|output|explanations?|commentary|working|prose|preamble|comments?|remarks|justification|notes?|padding|workings|elaboration|discussion)|nothing (?:else|more|further|besides)|no more$|no spoilers(?: in .*)?$|no need (?:for|of) (?:any |an |a )?(?:explanations?|working|commentary|comments?|reasoning|other text)|no (?:explanation|commentary|working|comments?) (?:is )?(?:needed|required|necessary)|if you (?:please|can|could|would|do not mind)|if possible|add(?:ing)? nothing(?: (?:else|more|to it|to that|further))?|not (?:a|one) (?:single )?word (?:more|besides|else)|leav(?:e|ing) (?:everything|anything|all) else out|leav(?:e|ing) out (?:everything|anything|all) else|(?:do not|don't|no need to) (?:add|include|explain|give|write|show) (?:any(?:thing)? )?(?:else|more|other text|explanation|commentary|working|your working))\b"
    );
    let only = re!(r"(?i)\bnothing (?:but|except|other than|apart from|beyond)\b");
    only.replace_all(&bare.replace_all(&words.join(" "), " "), "only")
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

// Words of a request that ask for nothing by themselves.
pub(super) const ASKING: &str = "mapping arrangement sleeps sleep a an the of to in on at as for from with by into out up down back it its \
    this that these those their his her them they he she him i me my we us our you your is are \
    was were be am do does did has have had will would could can should may might must \
    please kindly thanks thank just only simply alone solely strictly bare exactly arrival arrivals reader readers \
    answer answers reply respond response output return give send write provide state report \
    present express print put set show tell list name say hand supply submit state format \
    form result results outcome happened happen finished finish ended end went go turned turn \
    decided come came required wanted want need needed like know find determine deduce identify \
    establish work reconstruct rebuild recover figure match help solve settle sort question \
    task final finally complete full whole entire single correct starting starts start expected desired nicely fine well nice visitors invited has post grateful appreciated means get got tonight today solution maps map mapped draw plan believe trust \
    beginning beginning begin begins first containing contains holding listing listed consisting \
    entries entry elements element items ascending written read reading each every all \
    everybody everyone people person persons what how so then now ones one other text quick \
    together straight lost responsible culprit guilty person victor side back also here there \
    order wondering wonder ideally accepted accept given named called individual occupant occupants \
    owner owners holder holders keeper keepers tenant tenants";

// What a culprit does; asking for the doer asks for the culprit.
pub(super) const DEEDS: &str =
    "took take taken stole stolen broke broken ate eaten did done let left leave \
    hid hidden spilled spilt dropped damaged smashed cracked finished drank deleted lost moved \
    opened unlocked emptied knocked scratched tore torn burned burnt disabled unplugged \
    responsible culprit guilty thief blame fault forgot";

/// The request statements read as one line of symbols, or nothing when
/// they hold a word that is neither understood, nor one that merely
/// asks, nor one the setting has used: "which of the women" must not be
/// answered as "which of them".
pub(super) fn request(reader: &Reader, stmts: &[Stmt], asks: &[&Stmt]) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    // Whether the prompt asks for a doer, whose deed may be to take or to leave.
    let deeds = asks.iter().any(|stmt| {
        stmt.words
            .iter()
            .any(|w| among("who whom", &w.to_ascii_lowercase()))
    });
    for stmt in asks.iter().filter(|stmt| !stmt.chat) {
        if stmt.quote.is_some() || !undenied(&stmt.words) {
            return None;
        }
        let read = read(reader, &stmt.words)?;
        // "I need help with a seating puzzle" opens a prompt and asks for nothing yet.
        let courtesy = stmt.opens && {
            let empty = [
                "when", ",", "-", "order", "word", "&", ":", "'s", "arr", "seat", "ppl", "ring",
                "match", "upto",
            ];
            read.line
                .split(' ')
                .all(|t| t.is_empty() || empty.contains(&t) || !stmt.ask && t == "which")
        };
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        if courtesy
            && unkin(&lower).iter().all(|w| {
                !w.bytes().any(|b| b.is_ascii_alphanumeric())
                    || [CLOSED, TALK, PUZZLE].iter().any(|list| among(list, w))
                    || w == "out"
                    || !among(CHANGES, w) && !among(BACK, w) && told(stmts, stmt, w)
            })
        {
            continue;
        }
        // "Start from the end", "give the one after that": beyond the usual
        // ways to name a direction, a request that looks back changes the task.
        let usual = re!(
            r"\b(?:from|with|the)? ?(?:first|last)(?: place)? to (?:the )?(?:first|last)\b",
            r"|\b(?:who|which [a-z]+|what [a-z]+|person|one) (?:came|finished|was|is|in|got|arrived|crossed)(?: in| home)?(?: the line)? (?:first|last)\b",
            r"|\bwho (?:has |had |have )?[a-z]+(?: the [a-z]+)?(?: out| up| down| open)?\b|\blet (?:the )?[a-z]+ out\b",
            r"|\b(?:first|last) place at the (?:beginning|start|front|end)\b|\bset [a-z ]*down in\b",
            r"|\bthen (?:list|give|write|say|reply|answer|return|tell|name|put|state|respond)\b|\bdown to\b|\bfirst (?:to|through) (?:last|[a-z]+th)\b|\b(?:from )?(?:first|last)(?: [a-z]+)? home to (?:first|last)(?: home)?\b",
            r"|\bnothing (?:before|after)(?: (?:it|that))?(?: (?:or|nor|and) (?:before|after)(?: (?:it|that))?)?\b|\b(?:first|last)(?: placed?| position| name| one)?(?:$| first$)|\bfirst (?:name|person|place|position|finisher|home|across)\b",
            r"|\b(?:the )?(?:winner|[a-z]+ \d|leftmost|left|top|[a-z]+) first\b",
            r"|\b(?:start|starts|started|begin|begins|starting|beginning)(?: off)? (?:with|from|at)\b",
            r"|\b(?:work|works|worked|sort|figure|figured|write|written|set|lay|laid|turn|turned|turns|come|came|draw|drawn|fill|spell|find|puzzle|straighten|put|made|make|let|help|help me|help us)(?: (?:it|this|them|me|us|that))? (?:out|down|up)\b",
            r"|\b(?:and )?(?:nothing|no one|nobody|not anything) else\b|\b(?:no|any) other [a-z]+\b|\bnot(?:hing)? (?:other|more) than\b",
            r"|\bonly\b|\bleft to right\b|\bright to left\b|\b(?:round|around) the (?:table|circle|ring)\b|\b(?:go|going|all the way|way) (?:round|around)\b|\b(?:which|what) (?:side|team|one) (?:took|takes)\b"
        );
        let said = lower.join(" ");
        // An order to begin elsewhere, or to turn things round with no word
        // of what to write, is no reply form.
        let writes = ["arr", "names", "obj", "order", "json", "word"]
            .iter()
            .any(|t| has(&read.line, t));
        let elsewhere = re!(
            r"\b(?:start|begin)\w* (?:off )?(?:with|from|at) (?:the )?(?:end|back|bottom|other|second|middle)\b|\bstart (?:from|at) the last\b"
        );
        // "Start with whoever is left" names no place to start from.
        let adrift = !writes
            && re!(r"^(?:please |then |and |now )*(?:start|begin)\b").is_match(&said)
            && !read.line.contains('@')
            && !re!(r"\b(?:winner|first|leftmost|left hand|left to right|left-hand|top|\d)\b")
                .is_match(&said);
        // "The pet they wanted" is not the pet they have.
        let wished = re!(
            r"\b(?:they|he|she|it|each|everyone|everybody|person|who|one|people|child|names?)(?: [a-z]+)? (?:want|wants|wanted|need|needs|needed|like|likes|liked|expected|desired|expect|expects|required|believed|trusted|lost|get rid|accepted|asked|hoped|deserved|settled)\b"
        );
        if wished.is_match(&said)
            || adrift
            || elsewhere.is_match(&said)
            || !writes && re!(r"\b(?:first|last)\b.* (?:first|last)\b").is_match(&said)
        {
            return None;
        }
        let rest = usual.replace_all(&said, " ");
        let kinds = |w: &str| among("faulty unreliable", w) && !read.unread.iter().any(|u| u == w);
        if !ruled(&lower)
            && rest.split_whitespace().any(|w| {
                (among(CHANGES, w)
                    || among(BACK, w)
                    || superlative(w) && !among("earliest latest fastest slowest quickest", w))
                    && !(deeds && among(DEEDS, w) || kinds(w) || among("culprit thief guilty", w))
            })
        {
            return None;
        }
        // "Could you", "it should be": courtesy, not a supposition.
        let polite = |word: &str| among("would could should may might can", word);
        // "Who let the dog out?" at the start tells of the deed itself.
        let deed = stmt.ask
            && stmt.opens
            && read.unread.iter().any(|word| among(DEEDS, word))
            && !read
                .unread
                .iter()
                .any(|word| risky(word) && !among(DEEDS, word));
        let asks = |word: &str| {
            among(ASKING, word) || text::forms(word).iter().any(|form| among(ASKING, form))
        };
        let known = |word: &String| {
            // "The order they started in" is not the finishing order.
            let barred = among("started began entered registered joined", word)
                || among(FORMAT, word)
                || (among(HARD, word)
                    && !polite(word)
                    && !(among("removed switched swapped", word) && told(stmts, stmt, word)));
            !barred && (asks(word) || deed || among(DEEDS, word) || told(stmts, stmt, word))
        };
        if read.unread.len() > 40 || !read.unread.iter().all(known) {
            return None;
        }
        if !out.is_empty() {
            out.push(";".to_string());
        }
        out.push(read.line);
    }
    Some(out.join(" "))
}

/// Whether a line of symbols holds the given one.
pub(super) fn has(line: &str, symbol: &str) -> bool {
    line.split(' ').any(|token| token == symbol)
}

/// The reply forms a request can name.
#[derive(PartialEq, Clone, Copy, Debug)]
pub(super) enum Form {
    Array,
    Object,
    Name,
    Digits,
}

/// The one reply form a request names.
pub(super) fn form(request: &str) -> Option<Form> {
    let (arr, obj) = (has(request, "arr"), has(request, "obj"));
    let json = has(request, "json");
    match (arr, obj) {
        (true, true) => None,
        (true, false) => Some(Form::Array),
        (false, true) => Some(Form::Object),
        (false, false) if json => None,
        _ if has(request, "names") || (has(request, "who") && has(request, "word")) => {
            Some(Form::Name)
        }
        _ if has(request, "num") => Some(Form::Digits),
        _ => None,
    }
}

/// The nouns a prompt uses for the members of its group: the word after
/// the stated size ("six paddlers") in a statement that is not a clue.
pub(super) fn group_nouns(stmts: &[Stmt], n: usize, known: &text::Lexicon) -> Vec<String> {
    let mut nouns: Vec<String> = Vec::new();
    for stmt in stmts
        .iter()
        .filter(|stmt| stmt.quote.is_none() && !requests(stmt))
    {
        let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        for pair in lower.windows(2) {
            if let [size, noun] = pair {
                let plain = noun.len() > 2 && noun.bytes().all(|b| b.is_ascii_lowercase());
                let free = !text::measure(noun)
                    && (!risky(noun) || among("neighbours neighbors", noun))
                    && !known.knows(noun);
                if text::count(size) == Some(n) && plain && free {
                    nouns.push(noun.clone());
                }
            }
        }
    }
    nouns
}

/// What the people are called where they are listed: "the tenants are
/// Ann, Bo and Cy", "couriers: ...".
pub(super) fn called(stmts: &[Stmt], names: &[String]) -> Vec<String> {
    let mut nouns = Vec::new();
    for stmt in stmts.iter().filter(|stmt| stmt.quote.is_none()) {
        if !names.iter().all(|name| stmt.words.contains(name)) {
            continue;
        }
        let at = stmt
            .words
            .iter()
            .position(|w| names.contains(w))
            .unwrap_or(0);
        let before = stmt
            .words
            .iter()
            .take(at)
            .rev()
            .find(|w| !among("are were : - , namely ( called named", w));
        nouns.extend(
            before
                .filter(|w| w.len() > 3 && w.ends_with('s') && !risky(w) && !text::measure(w))
                .cloned(),
        );
    }
    nouns
}

/// Every form of the group's nouns, each with the given symbol.
pub(super) fn noun_forms(nouns: &[String], symbol: &str) -> Vec<(String, String)> {
    const PLURALS: [[&str; 2]; 4] = [
        ["child", "children"],
        ["man", "men"],
        ["woman", "women"],
        ["person", "people"],
    ];
    let irregular = |noun: &String| {
        PLURALS
            .iter()
            .filter(|pair| pair.contains(&noun.as_str()))
            .flatten()
            .map(|w| w.to_string())
            .collect::<Vec<_>>()
    };
    nouns
        .iter()
        .flat_map(|noun| text::singulars(noun).into_iter().chain(irregular(noun)))
        .flat_map(|form| [format!("{form}s"), form])
        .map(|form| (form, symbol.to_string()))
        .collect()
}

/// Drops a noun symbol that only names what is being talked about ("the
/// seat immediately after"), keeping it where a number counts it.
pub(super) fn uncounted(line: &str, nouns: &[&str]) -> String {
    let tokens: Vec<&str> = line.split(' ').filter(|t| !t.is_empty()).collect();
    let mut out: Vec<&str> = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let counted = at
            .checked_sub(1)
            .and_then(|i| tokens.get(i))
            .is_some_and(|before| before.parse::<usize>().is_ok());
        if !nouns.contains(token) || counted {
            out.push(token);
        }
    }
    out.join(" ")
}

/// Written lists of exactly `n` single words, each perhaps led by an
/// article: "a helmet, ropes, a lantern, a compass or a flask", or the
/// same with commas alone. Gives where each list starts and ends, and
/// its words.
pub(super) fn lists(words: &[String], n: usize) -> Vec<(usize, usize, Vec<String>)> {
    const LEADS: [&str; 4] = ["a", "an", "the", "some"];
    const STOPS: &str = "and or the a an of to in is are was were each one all both with by on at \
        from for it its as so then also but not no nor either neither who which that this these \
        those their his her them they he she we you i";
    let word = |at: usize| words.get(at).map_or("", String::as_str);
    // Every item after the first follows a comma or a joining word.
    let joints = words
        .iter()
        .filter(|w| matches!(w.as_str(), "," | "and" | "or"))
        .count();
    if joints + 1 < n {
        return Vec::new();
    }
    let judge = |w: &str| {
        let lower = w.to_ascii_lowercase();
        let shaped = (2..=16).contains(&w.len())
            && w.bytes().all(|b| b.is_ascii_alphabetic())
            && w.bytes().skip(1).all(|b| b.is_ascii_lowercase());
        shaped
            && !among(STOPS, &lower)
            && text::count(&lower).is_none()
            && text::ordinal(&lower).is_none()
    };
    let fit: Vec<bool> = words.iter().map(|w| judge(w)).collect();
    let item = |at: usize| fit.get(at).is_some_and(|fit| *fit);
    let upper = |w: &str| w.starts_with(|c: char| c.is_ascii_uppercase());
    let mut out = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let lead = usize::from(LEADS.contains(&word(at).to_ascii_lowercase().as_str()));
        let case = upper(word(at + lead));
        // A list does not start in the middle of another; names after
        // a plain word are a list of their own: "five pupils, Al, Bo and Cy".
        let joined = at > 0
            && [",", "and", "or"].contains(&word(at - 1))
            && at
                .checked_sub(2)
                .is_some_and(|i| item(i) && upper(word(i)) == case);
        let mut items: Vec<String> = Vec::new();
        let mut end = at;
        let mut closed = false;
        loop {
            let lead = usize::from(LEADS.contains(&word(end).to_ascii_lowercase().as_str()));
            if !item(end + lead) || upper(word(end + lead)) != case {
                break;
            }
            items.push(word(end + lead).to_string());
            end += lead + 1;
            if closed {
                break;
            }
            let comma = usize::from(word(end) == ",");
            if ["and", "or"].contains(&word(end + comma)) {
                closed = true;
                end += comma + 1;
            } else if comma == 1 {
                end += 1;
            } else {
                break;
            }
        }
        if items.len() == n && !joined && text::distinct(&items) {
            out.push((at, end, items));
            at = end.max(at + 1);
        } else {
            at += 1;
        }
    }
    out
}

/// "A and B are not adjacent, and neither are C and D": the second
/// pair is given the words said of the first.
pub(super) fn echoed(line: &str) -> String {
    // "Pell: two places ahead of Dina", "Al and Bo: not neighbours".
    let line = &re!(r"^((?:[@%]\d(?: (?:&|,) )?)+) :").replace(line, "$1");
    // "A is not next to B either."
    let line = line
        .strip_suffix(" either")
        .filter(|rest| has(rest, "not"))
        .unwrap_or(line);
    re!(r"^([@%]\d & [@%]\d) (not [a-z]+(?: them)?) , & neither ([@%]\d & [@%]\d)$")
        .replace(line, "$1 $2 , & $3 $2")
        .into_owned()
}
