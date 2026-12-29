//! What may stand in the rules without being read as one. A sentence that
//! no role was read from, and every word left over beside one, must be made
//! of words known to say nothing about the records: how they are laid out,
//! what is asked for, who is asking. Any other word may change the task,
//! however ordinary it is, and the question is deferred.

use super::read::same;

/// Function words that cannot point at a record or a rule by themselves.
/// Words such as "them", "then", "one" or "some" are left out on purpose.
#[rustfmt::skip]
const GLUE: &[&str] = &[
    "kindly", "am", "the", "a", "an", "of", "to", "in", "on", "at", "by", "for", "from", "with",
    "as", "is", "are", "be", "been", "being", "was", "it", "its", "this", "these", "their",
    "they", "he", "she", "his", "her", "you", "your", "we", "our", "and", "or", "so", "there",
    "here", "which", "who", "whom", "what", "how", "each", "every", "do", "does", "did", "has",
    "have", "having", "can", "please", "into", "about", "i", "me", "my", "us", "i'm", "i've",
    "i'd", "we'd", "we've", "we're", "here's", "it's", "what's", "that's", "you'll", "whose",
    "because", "while", "during", "per", "just", "now", "nb", "ok", "together", "everyone",
    "following", "according", "also", "too",
];

/// How the records are laid out and where they stand.
#[rustfmt::skip]
const LAYOUT: &[&str] = &[
    "id", "underneath", "list", "table", "log", "sheet", "file", "record", "recorded", "entry",
    "row", "line", "column", "field", "data", "result", "note", "notes", "detail", "register",
    "extract", "format", "form", "input", "layout", "comma", "semicolon", "colon", "slash",
    "bar", "pipe", "dash", "space", "header", "heading", "title", "below", "above", "following",
    "given", "listed", "shown", "name", "names", "written", "statement", "chronological",
    "document", "text", "message", "template", "letter", "reminder", "notice", "wording",
    "history", "report", "schedule", "timetable", "timesheet", "roster", "rota", "inventory",
    "code", "key", "value", "word", "object", "array", "description", "kind", "type", "item",
    "thing",
];

/// What is asked for, whichever tool the question needs.
#[rustfmt::skip]
const TASK: &[&str] = &[
    "consider", "trying", "finish", "build", "give", "gives", "show", "read", "contain", "hold",
    "consist", "follow", "stand", "typed", "pasted", "review", "clean", "restructure", "export",
    "count", "compute", "calculate", "calculation", "compile", "work", "find", "total",
    "convert", "turn", "produce", "prepare", "write", "make", "draw", "construct", "determine",
    "identify", "state", "get", "tell", "see", "need", "want", "know", "like", "help", "ask",
    "look", "fill", "complete", "completed", "filled-in", "finished", "goal", "task",
    "question", "purpose", "rule", "rules", "policy", "step", "steps", "specification",
    "definition", "explain", "use", "using", "wish", "amount", "number", "figure", "many",
    "much", "result", "final", "overall", "check", "send", "provide", "supply", "problem",
    "example", "reply", "answer", "return", "output", "grouped", "group",
];

/// Verbs that open a wish as readily as they tell a story.
#[rustfmt::skip]
const DOING: &[&str] = &[
    "run", "keep", "sell", "buy", "play", "meet", "visit", "hire", "loan", "lend", "borrow",
    "rent", "collect", "deliver", "manage", "organise", "organize", "archive", "print", "scan",
    "enter", "receive", "arrive", "tidy", "remember", "teach", "order", "bill", "book",
    "report",
];

/// Who is asking, where, and on what occasion.
#[rustfmt::skip]
const SCENE: &[&str] = &[
    "tool", "trouble", "monthly", "training", "promised", "sample", "newsletter", "moving",
    "chemical", "spelling", "trivia", "playoff", "irrigation", "vendor", "payroll", "vacation",
    "payment", "instrument", "booking", "book", "magazine", "magazines", "licence", "permit",
    "locker", "teach", "saving", "remember", "lesson", "course", "piece", "tin", "jar", "bag",
    "box", "crate", "bottle", "sack", "barrel", "roll", "carton", "pallet", "conference",
    "doing", "deliveries", "donation", "netball", "hockey", "handball", "futsal", "football",
    "foosball", "tennis", "volleyball", "badminton", "rugby", "cricket", "basketball", "darts",
    "chess", "curling", "karting", "baking", "sailing", "walking", "camping", "cycling",
    "swimming", "rowing", "bowling", "archery", "quiz", "cooking", "skiing", "fishing",
    "singing", "dancing", "painting", "mini-league", "centre", "cottage", "cabin", "allotment",
    "bookshop", "storeroom", "stall", "website", "dashboard", "software", "sensor", "terminal",
    "equipment", "housemate", "flatmate", "roommate", "syndicate", "guild", "van", "truck",
    "boat", "bike", "bunch", "cleaning", "inspection", "safe", "lunch", "untidy", "aunt",
    "uncle", "friend", "family", "neighbour", "neighbor", "colleague", "manager", "owner",
    "boss", "client", "customer", "member", "visitor", "guest", "student", "pupil", "teacher",
    "trainer", "coach", "librarian", "treasurer", "secretary", "clerk", "porter", "assistant",
    "apprentice", "helper", "volunteer", "driver", "nurse", "doctor", "cook", "chef", "baker",
    "farmer", "gardener", "cleaner", "waiter", "judge", "captain", "player", "team", "crew",
    "staff", "people", "person", "children", "worker", "employee", "tenant", "borrower",
    "renter", "reader", "supplier", "buyer", "organiser", "organizer", "colleagues", "somebody",
    "someone", "committee", "board", "group", "class", "company", "society", "club", "office",
    "department", "branch", "charity", "council", "party", "shop", "store", "stockroom",
    "warehouse", "workshop", "studio", "school", "library", "museum", "gallery", "theatre",
    "theater", "gym", "pool", "cafe", "restaurant", "bar", "pub", "hotel", "kitchen", "bakery",
    "brewery", "farm", "garden", "nursery", "greenhouse", "yard", "harbour", "harbor", "port",
    "boathouse", "station", "depot", "garage", "factory", "plant", "site", "laboratory", "lab",
    "clinic", "hospital", "ward", "church", "parish", "village", "town", "city", "street",
    "house", "flat", "building", "hall", "room", "desk", "door", "gate", "camp", "lake",
    "beach", "park", "market", "fair", "bank", "archive", "drive", "computer", "folder",
    "server", "system", "app", "machine", "notebook", "calendar", "week", "month", "year",
    "season", "summer", "autumn", "winter", "spring", "morning", "afternoon", "evening",
    "night", "yesterday", "today", "tonight", "time", "date", "day", "period", "trip",
    "weekend", "event", "festival", "contest", "competition", "tournament", "league", "cup",
    "knockout", "match", "game", "race", "delivery", "shipment", "stocktake", "order", "sale",
    "project", "programme", "program", "run", "ran", "keep", "kept", "keeps", "sell", "sold",
    "buy", "bought", "work", "worked", "play", "played", "meet", "met", "visit", "visited",
    "made", "went", "came", "arrive", "arrived", "receive", "received", "receives", "hire",
    "hired", "loan", "loaned", "lend", "lends", "lent", "borrow", "rent", "rented", "measured",
    "weighed", "scribbled", "wrote", "collect", "collected", "deliver", "delivered", "manage",
    "organise", "organize", "print", "scan", "scanned", "photo", "photograph", "drawing",
    "recording", "report", "invoice", "bill", "wage", "wages", "bookkeeping", "stock",
    "supplies", "tidy", "mess", "hurry", "agreed", "decided", "enter", "entered", "took",
    "part",
];

/// Words that say how a rule holds together. They are harmless beside a
/// rule that was read and may be a rule of their own anywhere else.
#[rustfmt::skip]
const BESIDE: &[&str] = &[
    "whichever", "mean", "meaning", "refer", "denote", "define", "defined", "stand", "start",
    "starting", "begin", "beginning", "open", "opening", "end", "ending", "closing", "carry",
    "carries", "bear", "bearing", "earn", "worth", "award", "take", "taking", "taken", "put",
    "become", "becomes", "join", "go", "going", "come", "coming", "bring", "say", "saying",
    "call", "require", "supply", "supplied", "arrange", "appear", "place", "placed",
    "belonging", "belong", "moment", "instant", "soon", "sequence", "series", "streak",
    "happen", "happened", "effect", "matter", "treat", "everything", "reference", "instance",
    "among", "between", "through", "than", "then", "therefore", "thus", "hence", "well",
    "straight", "regard", "together", "along", "somebody", "whoever", "anyone", "whatever",
    "sum", "set", "found", "find", "decide", "settled", "leaves", "leave", "remain", "gets",
    "got", "present", "express", "convert", "expressed", "let", "matters", "way", "manner",
    "pick", "form", "marked", "mark", "ends", "ordinary", "normal", "base", "required",
];

/// Words that stand for something named before.
const POINTING: &[&str] = &["it", "he", "she", "they", "this", "these", "that", "those"];

/// Words that open a noun phrase.
#[rustfmt::skip]
const OPENING: &[&str] = &[
    "whose", "the", "a", "an", "our", "my", "your", "their", "his", "her", "its", "this",
    "these", "for", "in", "at", "of", "from", "with", "on", "and", "each", "every",
];

/// Describing words that say nothing about the thing described.
#[rustfmt::skip]
const MILD: &[&str] = &[
    "full", "awful", "several", "three-team", "four-team", "five-team", "six-team", "old",
    "new", "small", "little", "local", "own", "busy", "shared", "tidy", "annual", "electronic",
    "musical",
];

/// Describing words that question the thing described or pick a part of it.
#[rustfmt::skip]
const TELLING: &[&str] = &[
    "last", "left", "mistake", "typo", "fault", "lie", "joke", "guess", "rumour", "exception",
    "order", "total", "sum", "double", "twice", "once", "inverse", "wrong", "false", "true",
    "fake", "real", "right", "previous", "former", "next", "rest", "spare", "half", "whole",
    "part", "main", "bad", "good", "late", "early", "sample", "test", "dummy", "draft",
    "duplicate", "reverse", "mirror", "opposite", "top", "bottom", "middle", "front", "odd",
    "even", "blank", "void", "old-style", "error", "average", "minus", "net", "gross", "square",
    "big", "large", "high", "low", "long", "short", "few", "many",
];

fn on(list: &[&str], word: &str) -> bool {
    list.iter().any(|entry| same(word, entry))
}

pub(super) fn harmless(word: &str) -> bool {
    GLUE.contains(&word) || on(LAYOUT, word) || on(TASK, word) || on(SCENE, word)
}

/// Words a request for the reply may hold beside what it is about: the
/// asking itself and the records it is made from.
#[rustfmt::skip]
const REQUEST: &[&str] = &[
    "give", "given", "write", "written", "turn", "turned", "build", "built", "restructure",
    "rewrite", "convert", "make", "want", "ask", "state", "contain", "run", "go", "went",
    "name", "example", "below", "underneath", "above", "list", "table", "sheet", "roster",
    "register", "goal", "task", "please", "summary",
];

pub(super) fn requests(word: &str) -> bool {
    GLUE.contains(&word) || on(REQUEST, word)
}

pub(super) fn glue(word: &str) -> bool {
    GLUE.contains(&word)
}

/// Whether a word may stand around a vouched phrase in a sentence that is
/// otherwise unread. "Do last week too" is a wish of its own.
pub(super) fn framing(word: &str) -> bool {
    glue(word)
        && ![
            "do", "does", "did", "too", "also", "each", "every", "per", "together", "everyone",
            "have", "has", "having", "can", "i", "we", "you", "they",
        ]
        .contains(&word)
}

pub(super) fn beside(word: &str) -> bool {
    on(BESIDE, word)
}

fn plain(word: &str) -> String {
    let lower = word.to_ascii_lowercase();
    lower
        .strip_suffix("'s")
        .unwrap_or(&lower)
        .trim_end_matches('\'')
        .to_string()
}

/// Whether the word at a place stands for something outside its sentence:
/// "it" is harmless only once the same sentence has named a thing.
pub(super) fn points_back(all: &[String], at: usize, known: impl Fn(&str) -> bool) -> bool {
    let word = all.get(at).map(|w| plain(w)).unwrap_or_default();
    if !POINTING.contains(&word.as_str()) {
        return false;
    }
    // "This list" names its thing itself.
    if ["this", "these", "that", "those"].contains(&word.as_str())
        && all.get(at + 1).is_some_and(|next| {
            let next = plain(next);
            known(&next) && !GLUE.contains(&next.as_str())
        })
    {
        return false;
    }
    !all.iter().take(at).any(|w| {
        let w = plain(w);
        known(&w) && !GLUE.contains(&w.as_str())
    })
}

/// Short words that place, count or repeat; none of them names a thing.
#[rustfmt::skip]
const WEIGHTY: &[&str] = &[
    "one", "before", "after", "again", "instead", "else", "back", "away", "ahead", "only",
    "same", "other", "first", "last", "second", "third", "then", "them", "over", "under",
    "than", "more", "less", "most", "least", "not", "never", "without", "until", "since",
    "there", "all", "both", "none", "ever", "once", "off", "down",
];

/// Whether a word has the look of a noun and does not judge or pick.
fn noun(word: &str) -> bool {
    let w = plain(word);
    MILD.contains(&w.as_str())
        || (w.len() > 2
            && w.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
            && !WEIGHTY.contains(&w.as_str())
            && ![TELLING, GLUE, BESIDE]
                .iter()
                .any(|list| list.contains(&w.as_str()))
            && ![
                "ed", "ing", "est", "ly", "ful", "less", "ous", "ive", "al", "able", "ible", "ic",
                "ary", "ent", "ant", "ect",
            ]
            .iter()
            .any(|end| w.ends_with(end)))
}

/// Whether a word is what the records are about: a noun that some other
/// sentence speaks of as well.
pub(super) fn topic(texts: &[Vec<String>], here: usize, word: &str) -> bool {
    let single = |w: &str| {
        let w = plain(w);
        w.strip_suffix('s').map(str::to_string).unwrap_or(w)
    };
    let wanted = single(word);
    let spoken = |text: &Vec<String>| {
        text.iter().enumerate().any(|(at, w)| {
            // It must open or close a noun phrase there.
            single(w) == wanted
                && at
                    .checked_sub(1)
                    .and_then(|before| text.get(before))
                    .is_some_and(|before| {
                        let before = plain(before);
                        before != "to"
                            && (OPENING.contains(&before.as_str())
                                || ["other", "one", "any", "which", "same"]
                                    .contains(&before.as_str()))
                    })
        })
    };
    let times = texts
        .iter()
        .enumerate()
        .filter(|(i, text)| *i != here && spoken(text))
        .count();
    let barred = [TELLING, GLUE, BESIDE]
        .iter()
        .any(|list| list.contains(&wanted.as_str()));
    // A word without the look of a noun must be spoken of twice.
    wanted.len() > 2 && !barred && (times > 1 || (times == 1 && noun(word)))
}

/// Whether the word at a place only names the kind of a known thing, as in
/// "the pottery studio" or "a berth list".
pub(super) fn modifies(all: &[String], at: usize, known: impl Fn(&str) -> bool) -> bool {
    let is_known = |w: &String| {
        let w = plain(w);
        known(&w) && !GLUE.contains(&w.as_str())
    };
    // Back to the word that opens the phrase, on to the thing it names.
    let mut from = at;
    while from > 0 && all.get(from).is_some_and(|w| noun(w)) {
        from -= 1;
    }
    let opened = all
        .get(from)
        .is_some_and(|w| OPENING.contains(&plain(w).as_str()))
        || (from == 0 && at < 3);
    let mut to = at;
    while all.get(to).is_some_and(|w| noun(w) && !is_known(w)) {
        to += 1;
    }
    opened && to > at && to - at < 4 && all.get(to).is_some_and(is_known)
}

/// Whether a sentence tells who is asking and on what occasion: someone
/// does something somewhere, in more than a few words.
pub(super) fn tells_scene(text: &str, all: &[String]) -> bool {
    re!(r"(?i)^(?:i|we) (?:work|run|help|volunteer|manage) (?:in|at|for|out|a|an|the|our|my)\b|^i do the [a-z]+ for our\b").is_match(text)
        || all.len() >= 7
        && re!(
            r"(?i)^(?:(?:when|at|in|on|after|yesterday|today|(?:last|this) (?:week|month|year|morning|afternoon|evening|night|spring|summer|autumn|winter|season|term|weekend))\b[^,]*,? )?(?:i|i'm|we|our|my|the|a|an|one of our|some|two|three|four|five|six|seven|eight)\b.*\b(?:run|ran|runs|keeps?|kept|sells?|lends?|visited|went|made|rented|hires?|measured|weighed|scribbled|wrote|writes?|collects?|organises?|arrived|meets?|met|needs? to|wants? to|works? out|tidying|doing|plays?|played|asked|came|saving|records)\b"
        )
        .is_match(text)
        // "Records the evening as the morning" is a rule about reading.
        && !re!(r"(?i)\bas (?:a|an|the)\b|\border of\b|\bin (?:the|this|that) (?:form|format) of\b").is_match(text)
}

/// Whether the word at a place is a thing named in passing: a plain noun
/// right after the word that opens its phrase.
pub(super) fn names_thing(all: &[String], at: usize, known: impl Fn(&str) -> bool) -> bool {
    all.get(at).is_some_and(|w| noun(w))
        && at
            .checked_sub(1)
            .and_then(|i| all.get(i))
            .is_some_and(|before| {
                let before = plain(before);
                OPENING.contains(&before.as_str()) || (at > 1 && (noun(&before) || known(&before)))
            })
}

/// What an unread sentence does, told by how it is built.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Form {
    /// Points at the records: "Here is the log".
    Points,
    /// Says what stands on a line of the records.
    Layout,
    /// A few nouns that head what follows.
    Heading,
    /// Tells who is asking and on what occasion.
    Scene,
}

/// Words of layout and request that a scene may use without saying
/// anything about the reply or how the records are to be read.
#[rustfmt::skip]
const TOLD: &[&str] = &[
    "say", "kind", "check", "log", "list", "sheet", "table", "file", "record", "recorded",
    "note", "notes", "register", "roster", "rota", "need", "want", "know", "like", "help",
    "ask", "keep", "make", "work", "get", "see", "tell", "names", "name", "typed", "wish",
    "timesheet", "schedule", "report", "try", "trying", "finish", "written", "code", "figure",
];

/// How a line of the records is spoken of. What stands on the line must
/// be named in the header or elsewhere in the rules.
#[rustfmt::skip]
const LINES: &[&str] = &[
    "line", "row", "record", "entry", "table", "sheet", "list", "log", "input", "column",
    "field", "format", "form", "notebook", "comma", "semicolon", "colon", "slash", "bar",
    "pipe", "dash", "space", "give", "show", "hold", "contain", "consist", "read", "say",
    "state", "tell", "see", "written", "listed", "given", "shown", "above", "below",
    "underneath", "following", "example", "many", "much", "name", "amount",
];

/// Whether a word speaks of the reply or of how the records are read.
/// "The office needs the array in the order of the list" is no scene.
pub(super) fn shapes(word: &str) -> bool {
    !GLUE.contains(&word) && !on(TOLD, word) && (on(LAYOUT, word) || on(TASK, word))
}

/// Whether a word is harmless in a sentence of one form.
pub(super) fn suits(form: Form, word: &str) -> bool {
    let shape = on(LAYOUT, word) || on(TASK, word);
    GLUE.contains(&word)
        || match form {
            Form::Scene => on(TOLD, word) || (on(SCENE, word) && !shape),
            Form::Layout => on(LINES, word),
            Form::Points => word != "example" && (shape || on(SCENE, word)),
            Form::Heading => shape || on(SCENE, word),
        }
}

/// Whether a sentence no rule was read from has the form of one that only
/// points at the records, heads them, says what stands on each line or
/// tells who is asking. Harmless words alone are not enough: "give the
/// name and the date" is made of nothing else.
pub(super) fn form(text: &str, all: &[String]) -> Option<Form> {
    let points = re!(
        r"(?i)^(?:(?:so|ok|now|and) )*(?:here(?:'s| is| are)|below (?:is|are)|this is (?:the|our|my|a|what's)|these are (?:all )?(?:the|our|my)|you are given|i've (?:got|pasted|put|listed)|(?:listed|shown|given) (?:below|here) )|\b(?:below|underneath|here|at the bottom|at the end of this question)(?:$|[,:(]| (?:is|are|shows?|lists?|gives?|has|have|into|to|as|for|in|with|by|and)\b)|\bthe following(?: [a-z]+){1,2}(?:$|:)|^consider the following\b|\bthe following (?:template|notice|text|message|letter)\b|^the following (?:is|are|(?:table|list|log|sheet|lines?|rows?) (?:shows?|lists?|gives?|holds?|records?|contains?))\b|^(?:i|we) have a (?:list|table|log|sheet) of\b|^the value (?:for|of) (?:each|every|a) [a-z]+ is (?:an? |the )?(?:list|array)\b"
    );
    let lays_out = re!(concat!(
        r"(?i)^(?:in |on )?(?:(?:each|every|a|one|the) )?(?:line|row|record|entry|table|sheet|list|log|input|columns?|fields?|format|notebook)\b[^.]*?(?:",
        r"(?:\b(?:gives?|shows?|lists?|holds?|has|have|records?|contains?|consists?|says?|reads?|states?|tells?|you see)\b|: )[^.]*(?:,|\band\b|\bfollowed by\b|\bper\b|\beach\b|\bevery\b|\bof\b|[|;/])",
        r"|\b(?:stands?|is|are)\b[^.]*(?:,|\band\b|\bfollowed by\b|\bper\b|\beach\b|\bevery\b|[|;/]))",
        r"|\bone [a-z]+ per line\b"
    ));
    let keyed = re!(
        r"(?i)^(?:the |its )?keys?(?: are|:) .*\bvalues?(?: are|:)|^in the table you will see\b"
    );
    if keyed.is_match(text) {
        return Some(Form::Layout);
    }
    // "This is the old list" speaks of another one.
    let version = re!(r"(?i)\b(?:old|new|older|newer|last|previous|other)\b|\b(?:lines|rows|names|entries|records|items|files|ones|things) to\b|\b(?:who|whom|whose|that|which) (?:have |had |has |did |do |are |were )?(?:not |never )?(?:left|stayed|missed|gone|lost|failed|late|away|missing|out|wrong|came|come)$").is_match(text);
    if points.is_match(text) {
        return (!version && !follow_on(text)).then_some(Form::Points);
    }
    if lays_out.is_match(text) {
        return Some(Form::Layout);
    }
    // "The login log (time, user, result)".
    if re!(r"^(?i)the [a-z -]+ (?:log|list|table|sheet|register|data)(?: \([a-z, ]+\))?$")
        .is_match(text)
        && all.len() <= 8
    {
        return Some(Form::Points);
    }
    // Only nouns: a verb would make it a statement.
    let heads = all.len() <= 6
        && !version
        && !all.iter().any(|w| {
            let w = plain(w);
            !["gross", "net", "total"].contains(&w.as_str())
                && [DOING, TELLING, WEIGHTY]
                    .iter()
                    .any(|list| list.contains(&w.as_str()))
        })
        && all.iter().all(|w| {
            let w = plain(w);
            ["of", "for", "and"].contains(&w.as_str())
                || [
                    "calculation",
                    "specification",
                    "rules",
                    "rule",
                    "policy",
                    "definition",
                ]
                .contains(&w.as_str())
                || !(GLUE.contains(&w.as_str())
                    || TASK.contains(&w.as_str())
                    || BESIDE.contains(&w.as_str())
                    || ["paid", "sold", "kept", "met", "went", "came", "made", "ran"]
                        .contains(&w.as_str()))
        });
    if heads {
        Some(Form::Heading)
    } else {
        (tells_scene(text, all) && !follow_on(text)).then_some(Form::Scene)
    }
}

/// Whether a second clause follows with a subject and a verb of its own.
fn follow_on(text: &str) -> bool {
    re!(r"(?i)\b(?:and|but|while|though) (?:the|it|they|you|he|she|our|my|each|every|an?|this|that|these|those)\b(?: [a-z'-]+){0,4}? (?:is|are|was|were|has|have|had|needs?|wants?|follows?|comes?|goes|counts?|holds?|means?|does|do|did)\b").is_match(text)
}
