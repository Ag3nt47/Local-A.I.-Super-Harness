//! Whether every sentence of a question is accounted for. The readers take
//! numbers and names out of a text and pass over the words between them,
//! so a plain sentence that changes the question could slip by. Here the
//! burden is turned round: a sentence stands only if it carries data for a
//! reader, puts the question, makes one of a few statements known by their
//! whole wording, or merely sets the scene before the data begins.
use super::page::{clauses, numbers, words, Number, Page, Sentence};
use super::singular;

/// Words that point back at something, single something out or measure it.
/// Outside a wording known as a whole, what they do is not understood.
const POINTERS: &[&str] = &[
    "it",
    "its",
    "itself",
    "that",
    "this",
    "these",
    "those",
    "them",
    "they",
    "themselves",
    "one",
    "ones",
    "all",
    "both",
    "either",
    "neither",
    "each",
    "every",
    "any",
    "some",
    "none",
    "no",
    "not",
    "rest",
    "remainder",
    "remaining",
    "other",
    "others",
    "another",
    "else",
    "same",
    "such",
    "everything",
    "anything",
    "something",
    "nothing",
    "whatever",
    "whole",
    "part",
    "half",
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "last",
    "final",
    "former",
    "latter",
    "next",
    "previous",
    "again",
    "once",
    "twice",
    "more",
    "less",
    "fewer",
    "most",
    "least",
    "few",
    "several",
    "many",
    "much",
    "only",
    "also",
    "too",
    "so",
    "then",
    "there",
    "here",
    "above",
    "below",
];

/// Words that open a noun.
const OPENERS: &[&str] = &[
    "a", "an", "the", "my", "our", "your", "his", "her", "their", "some",
];

/// Everyday words of an opening line: who asks, about what, and why.
const SCENE: &[&str] = &[
    "a",
    "an",
    "the",
    "my",
    "our",
    "your",
    "his",
    "her",
    "their",
    "i",
    "we",
    "you",
    "me",
    "us",
    "and",
    "or",
    "of",
    "for",
    "from",
    "to",
    "in",
    "on",
    "at",
    "with",
    "by",
    "about",
    "out",
    "up",
    "am",
    "i'm",
    "we're",
    "i've",
    "hi",
    "hello",
    "hey",
    "dear",
    "team",
    "please",
    "thanks",
    "help",
    "need",
    "want",
    "know",
    "trying",
    "working",
    "quick",
    "question",
    "questions",
    "query",
    "facts",
    "data",
    "details",
    "figures",
    "numbers",
    "number",
    "figure",
    "list",
    "record",
    "records",
    "report",
    "summary",
    "sheet",
    "note",
    "notes",
    "memo",
    "log",
    "ledger",
    "ticket",
    "inventory",
    "reconciliation",
    "calculation",
    "problem",
    "puzzle",
    "exercise",
    "homework",
    "invoice",
    "receipt",
    "rules",
    "rule",
    "price",
    "prices",
    "pricing",
    "charges",
    "costing",
    "sales",
    "type",
    "kind",
    "subject",
    "re",
    "following",
    "given",
    "check",
    "unknown",
    "yesterday",
    "today",
    "tomorrow",
    "night",
    "curious",
    "asking",
    "paid",
    "what",
    "how",
    "originally",
    "reverse",
    "generated",
    "built",
    "described",
    "stuck",
    "verify",
    "reconstruct",
    "office",
    "store",
    "job",
    "trip",
    "party",
    "game",
    "sequence",
    "value",
    "values",
    "row",
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "quote",
    "request",
    "update",
    "shop",
    "school",
    "delivery",
    "transport",
    "costs",
    "cost",
    "test",
    "spec",
    "dispatch",
    "costings",
    "teacher",
    "bar",
    "load",
    "leg",
    "haulage",
    "generator",
    "finance",
    "margin",
    "as",
    "follows",
    "built",
    "play",
    "summary",
    "shelf",
    "farm",
];

/// What people and places do in an opening line before anything happens.
const DOING: &[&str] = &[
    "sell", "sells", "stock", "stocks", "keep", "keeps", "hold", "holds", "have", "has", "had",
    "run", "runs", "ran", "own", "owns", "work", "drive", "drives", "buy", "buys", "bought",
    "make", "making", "made", "mixing", "is", "are", "write", "writes", "carves", "gave",
];

/// A text cut down to what the checks here need.
struct Known {
    /// Every word of the text, singular.
    seen: Vec<String>,
    /// Whether the text speaks of percentages, as a mixture does.
    mixed: bool,
    /// Whether it has a rule on even and odd sums, or the like.
    tested: bool,
    /// How often the text tells what makes up a rest.
    filled: usize,
}

impl Known {
    /// Whether a word is used more than once in the text.
    fn echoes(&self, word: &str) -> bool {
        let own = singular(word);
        self.seen.iter().filter(|w| **w == own).count() > 1
    }

    /// Whether a number is a quantity a reader has to use. "One", "the two"
    /// and the like only point at things.
    fn weighs(&self, text: &str, n: &Number) -> bool {
        if n.percent || n.money || n.ordinal || n.glued || n.value.whole().is_none_or(|v| v > 3) {
            return true;
        }
        let before = text.get(..n.at).unwrap_or("").trim_end();
        let after = text.get(n.end..).unwrap_or("").trim_start();
        let measured = re!(r"^[a-z]+").find(after).is_some_and(|m| {
            re!(r"^(?:km|mile|kg|l|g|lb|oz|gal|ml|litre|hour|tonne|ton)$")
                .is_match(&super::unit(m.as_str()))
        });
        // "3 more bronze books than gold books", "3 times the ...".
        let compared = re!(
            r"^(?:(?:more|fewer|less|above|below|greater|higher|lower)\b.*\bthan\b|times\b|(?:above|below|more than|less than) \d)"
        )
        .is_match(after);
        let rate =
            re!(r"^[a-z]+ (?:per|a|an|the|each|every|for (?:1|one|each|every)) ").is_match(after);
        measured
            || rate
            || compared
            || after.starts_with([':', '='])
            || re!(r"(?:[:=+*/-]|\b(?:is|are|was|were|equals?|with|plus|minus|less|add|adding|by|begins?|starts?|opens?|and|than|times|terms|numbers))$")
                .is_match(before)
                && re!(r"^(?:$|[,;:.)]|and\b|to\b|when\b|if\b|for\b|in\b|on\b)").is_match(after)
    }

    /// Whether a text gives a reader something to reckon with.
    fn weighty(&self, text: &str) -> bool {
        numbers(text).iter().any(|n| self.weighs(text, n))
            || re!(r"^(?:and |then )?(?:the same|an equal) (?:amount|volume|quantity) of (?:pure |plain |fresh |clean )?[a-z]+ (?:goes in|is (?:added|poured in|put in))$")
                .is_match(text)
    }

    /// "Three kinds of sack", "the two terms": a count of things the text
    /// speaks of, which says something only with known words around it.
    fn counts(&self, text: &str) -> bool {
        numbers(text).iter().any(|n| {
            matches!(
                n.unit.as_str(),
                "term"
                    | "number"
                    | "value"
                    | "weight"
                    | "kind"
                    | "size"
                    | "type"
                    | "class"
                    | "sort"
            ) || n.unit.len() > 3 && !POINTERS.contains(&n.unit.as_str()) && self.echoes(&n.unit)
        })
    }

    /// Whether each word is one of `plain`, met elsewhere, or a noun that
    /// its article introduces. A verb never met stays a stranger.
    fn familiar(&self, text: &str, plain: &[&[&str]], strict: bool) -> bool {
        let list: Vec<&str> = words(text).collect();
        // How many more words may belong to a noun an article has opened.
        let mut open = 0_u8;
        list.iter().enumerate().all(|(i, &w)| {
            let listed = plain.iter().any(|p| p.contains(&w));
            // An article opens a noun, never what is done.
            let acts = matches!(
                w,
                "was"
                    | "were"
                    | "is"
                    | "are"
                    | "be"
                    | "been"
                    | "can"
                    | "will"
                    | "did"
                    | "does"
                    | "do"
                    | "has"
                    | "had"
                    | "went"
                    | "sold"
                    | "came"
                    | "just"
            );
            let fine = listed || !acts && (self.echoes(w) || open > 0 && !w.ends_with("ed"));
            let sells = !strict
                && matches!(
                    w,
                    "sell" | "sells" | "stock" | "stocks" | "making" | "mixing"
                )
                && !i
                    .checked_sub(1)
                    .and_then(|b| list.get(b))
                    .is_some_and(|b| OPENERS.contains(b));
            open = if OPENERS.contains(&w) || sells {
                // At the head of a clause the next but one word is its verb.
                // "Take the opposite": what it is done to is not known.
                let before = i.checked_sub(1).and_then(|b| list.get(b));
                match before {
                    _ if !strict => 2,
                    None => 1,
                    Some(b) if plain.iter().any(|p| p.contains(b)) => 2,
                    Some(_) => 0,
                }
            } else if (listed || self.echoes(w))
                && (strict
                    || w.len() < 4
                    || DOING.contains(&w)
                    || matches!(w, "from" | "with" | "about" | "want" | "trying"))
            {
                0
            } else {
                open.saturating_sub(1)
            };
            fine && !POINTERS.contains(&w)
                && !POINTERS.contains(&singular(w).as_str())
                && !w.bytes().any(|b| b.is_ascii_digit())
        })
    }

    /// An opening line: a heading, an appeal, or who keeps what.
    fn scene(&self, text: &str) -> bool {
        let text = text
            .replace("last night", "yesterday")
            .replace("stuck on this", "stuck");
        // "One phone" is a phone.
        if re!(r"\b(?:the|that|this|last|next) (?:1|one)\b").is_match(&text) {
            return false;
        }
        let text = re!(r"\b(?:1|one) ([a-z]{4,})\b").replace_all(&text, "a $1");
        let text = re!(r"\b\d (kinds|types|sorts|sizes|classes|grades)\b").replace_all(&text, "$1");
        let text = re!(r"\b(?:is|are|am|i'm|we're) ([a-z]+ing)\b").replace_all(&text, "$1");
        let text = re!(r"\b(paid|pay|pays) for it\b").replace_all(&text, "$1");
        let text = re!(r"\bby these rules\b|\bquick one\b").replace_all(&text, "quick rules");
        let text = re!(r"\bwork(?:ing)? backwards\b").replace_all(&text, "work");
        let text = re!(r"^you are given (?:that |the following )?").replace(&text, "facts ");
        let text =
            re!(r"^there (?:is|are) | there (?:is|are) | here$").replace_all(&text, " we have ");
        let text = re!(r"^(?:here is|here are|here's|this is) (?:the |a |an |my |our )?")
            .replace(&text, "");
        // "The fuel had run out": one thing is done, to something.
        let done = words(&text)
            .filter(|w| DOING.contains(w) && !w.starts_with("stock"))
            .count();
        let aimless = re!(r"\b(?:run|runs|ran|drive|drives|own|owns|buy|buys|bought)(?: (?:out|up|on|off|down|in|at|for|from|about|as|and|yesterday|today)\b|$)")
            .is_match(&text);
        if done > 1 || aimless {
            return false;
        }
        // An order to do something is no scene.
        if re!(r"^(?:just|only|make|write|keep|hold|sell|buy|run|drive|work|check)\b|\b(?:just|only|instead)\b").is_match(&text) {
            return false;
        }
        // A bare heading.
        if words(&text).count() == 1 && words(&text).all(|w| !w.ends_with("ed") && self.echoes(w)) {
            return true;
        }
        if !self.familiar(&text, &[SCENE, DOING], false) {
            return false;
        }
        // "The tank has a leak": what is had must matter elsewhere.
        if re!(r"\b(?:is|are|was|were) ").is_match(&text)
            && !re!(r"\b(?:is|are) (?:built|generated)\b").is_match(&text)
        {
            return false;
        }
        let had = re!(r"\b(?:has|have|had|holds?|keeps?)\b(.*)$")
            .captures(&text)
            .and_then(|c| c.get(1))
            .map_or("", |m| m.as_str());
        let known = words(had).filter(|w| w.len() > 3).all(|w| {
            self.echoes(w)
                || matches!(
                    w,
                    "from"
                        | "list"
                        | "sequence"
                        | "number"
                        | "numbers"
                        | "question"
                        | "problem"
                        | "puzzle"
                )
        });
        // "A thief steals": someone is brought in and does what is not known.
        let does = words(&text).any(|w| DOING.contains(&w));
        let brought = re!(r"^(?:in )?(?:a|an|the|my|our|his|her|their) ").is_match(&text);
        let headed = words(&text).any(|w| SCENE.contains(&w) && w.len() > 3);
        known && (does || headed && !brought || !brought && words(&text).count() <= 2)
    }
}

impl Known {
    /// "The tank is stirred well after each swap", in any person.
    fn mixes(&self, text: &str) -> bool {
        // "The names are mixed up": what is mixed is a vessel of the text.
        let named = re!(r"^(?:[a-z]+ )*?the ([a-z]+) (?:is|was|are|were|gets?) ")
            .captures(text)
            .and_then(|c| c.get(1))
            .is_none_or(|m| {
                self.echoes(m.as_str())
                    || matches!(
                        m.as_str(),
                        "contents"
                            | "mixture"
                            | "mix"
                            | "whole"
                            | "lot"
                            | "liquid"
                            | "result"
                            | "solution"
                    )
            });
        named && !text.ends_with("mixed up") && (    re!(
        r"^(?:(?:and|then|next|after (?:each|every|this|that|the) ?[a-z]*|once that had been|followed by|to) )*",
        r"(?:(?:the|its|their|his|her) [a-z]+ |everything |(?:the )?(?:whole|lot|contents|result) |all |it |he |she |they |we |i |you )?",
        r"(?:(?:is|are|was|were|gets?|has been|had been|being) )?(?:then |again |very |well |thoroughly |fully |evenly |properly |completely |complete |good |give it a good )*",
        r"(?:stir(?:s|red|ring)?|mix(?:es|ed|ing)?|shak(?:e|es|en|ing)|shook|blend(?:s|ed|ing)?|whisk(?:s|ed|ing)?|circulates?)",
        r"(?: (?:it|them|all|through|up|in|the [a-z]+|everything))?",
        r"(?: (?:very|well|thoroughly|fully|evenly|properly|completely|again|together|up|through|until|is|are|uniform|even|mixed|combined|everything|the [a-z]+|each time|every time|after (?:each|every) [a-z]+))*$"
    )
    .is_match(text)
        || re!(r"^(?:the [a-z]+ (?:is|was|gets?) given|(?:he|she|they|we|i) gives? (?:it|the [a-z]+)|give it) a (?:good|thorough) (?:stir|mix|shake)$")
            .is_match(text))
    }

    /// "The rest is water": the other part of a mixture, water or a part
    /// the text also names elsewhere.
    fn fills(&self, text: &str) -> bool {
        let Some(c) = re!(
            r"^(?:(?:and|with) )?(?:(?:the |all the )?(?:rest|remainder|balance|other|other part|remaining (?:volume|part|liquid))|everything else(?: in it)?)(?: of (?:it|the [a-z]+))?(?: is| was| being| are)?(?: all| just| plain| pure| only)? ([a-z]+(?: [a-z]+)?)$",
            r"|^with ([a-z]+) (?:making up|as) the (?:rest|remainder|balance)$|^([a-z]+(?: [a-z]+)?) (?:is |was |being )?the (?:rest|remainder|balance)$"
        )
        .captures(text) else {
            return false;
        };
        let other = c
            .get(1)
            .or(c.get(2))
            .or(c.get(3))
            .map_or("", |m| m.as_str());
        // "The rest is gone": only a name met elsewhere is a liquid for sure.
        let said = c.get(3).is_some() || re!(r"\b(?:is|was|are|being)\b").is_match(text);
        self.mixed
            && words(other).all(|w| {
                !POINTERS.contains(&w)
                    && !w.ends_with("ed")
                    && !FRAME.contains(&w)
                    && (w == "water" || self.echoes(w) || !said && self.filled < 2)
            })
    }

    /// "There is at least one sack of each weight", "no weight is missing".
    fn present(&self, text: &str) -> bool {
        const PRESENT: &[&str] = &[
            "a",
            "an",
            "the",
            "of",
            "in",
            "on",
            "at",
            "is",
            "are",
            "was",
            "were",
            "has",
            "have",
            "had",
            "there",
            "here",
            "we",
            "i",
            "he",
            "she",
            "they",
            "it",
            "every",
            "each",
            "all",
            "1",
            "2",
            "3",
            "4",
            "least",
            "minimum",
            "from",
            "with",
            "these",
            "those",
            "this",
            "and",
            "among",
            "them",
            "weight",
            "weights",
            "kind",
            "kinds",
            "size",
            "sizes",
            "mass",
            "masses",
            "type",
            "types",
            "value",
            "values",
            "sort",
            "once",
            "present",
            "represented",
            "included",
            "found",
            "occurs",
            "occur",
            "no",
            "none",
            "missing",
            "absent",
            "out",
            "left",
            "definitely",
            "some",
            "packed",
            "i've",
            "load",
            "shipment",
            "do",
            "that",
            "so",
            "bag",
            "bags",
            "appears",
            "appear",
            "appearing",
            "aboard",
            "board",
            "shelf",
        ];
        let text = &re!(r"\bone\b").replace_all(text, "1").into_owned();
        let has = |list: &[&str]| words(text).any(|w| list.contains(&w));
        let spread = has(&["each", "every", "all", "these", "those", "none", "no"]);
        let denies = has(&["no", "none"]);
        let lacks = has(&["missing", "absent"]) || text.contains("left out");
        let left = has(&["left", "out"]) && !text.contains("left out");
        let shows = lacks
            || has(&[
                "present",
                "represented",
                "included",
                "found",
                "occurs",
                "occur",
                "are",
                "is",
                "with",
            ])
            || text.contains("at least 1")
            || text.contains("at least once")
            || text.contains("minimum")
            || text.contains("some of");
        // "All the weights are in pounds" is another matter.
        let units = words(text).any(|w| {
            matches!(
                super::unit(w).as_str(),
                "kg" | "g" | "lb" | "oz" | "l" | "ml" | "gal" | "$" | "km" | "mile" | "cent"
            )
        });
        spread
            && !units
            && shows
            && denies == lacks
            && !left
            && words(text).all(|w| PRESENT.contains(&w) || self.echoes(w))
    }
}

/// A rule on even and odd sums, or the step that forms the sum.
fn ruled(text: &str, beside: bool) -> bool {
    const RULE: &[&str] = &[
        "a",
        "an",
        "the",
        "if",
        "when",
        "whenever",
        "where",
        "should",
        "is",
        "be",
        "it",
        "its",
        "it's",
        "that",
        "this",
        "their",
        "sum",
        "total",
        "result",
        "answer",
        "number",
        "term",
        "terms",
        "numbers",
        "value",
        "entry",
        "cell",
        "even",
        "odd",
        "otherwise",
        "halve",
        "halved",
        "halves",
        "half",
        "write",
        "of",
        "to",
        "make",
        "makes",
        "give",
        "gives",
        "get",
        "obtained",
        "new",
        "next",
        "following",
        "later",
        "equals",
        "write",
        "writes",
        "down",
        "carves",
        "say",
        "shows",
        "output",
        "append",
        "appended",
        "then",
        "you",
        "i",
        "we",
        "he",
        "she",
        "take",
        "cut",
        "in",
        "and",
        "becomes",
        "as",
        "s",
        "list",
        "each",
        "any",
        "worked",
        "out",
        "from",
        "pair",
        "before",
        "find",
        "for",
        "every",
        "are",
        "added",
        "add",
        "them",
        "adjusting",
        "adding",
        "2",
        "taken",
        "has",
        "gives",
        "by",
        "together",
        "up",
        "they",
        "equal",
    ];
    let has = |w: &str| words(text).any(|x| x == w);
    let closed = words(text).all(|w| RULE.contains(&w));
    // "Every term is built from the two before it."
    const LOOKS: &[&str] = &[
        "a",
        "an",
        "the",
        "every",
        "each",
        "any",
        "new",
        "next",
        "following",
        "later",
        "subsequent",
        "further",
        "term",
        "terms",
        "number",
        "numbers",
        "value",
        "values",
        "after",
        "that",
        "those",
        "these",
        "for",
        "from",
        "third",
        "second",
        "on",
        "onward",
        "onwards",
        "is",
        "are",
        "built",
        "made",
        "formed",
        "found",
        "obtained",
        "produced",
        "computed",
        "worked",
        "out",
        "derived",
        "determined",
        "depends",
        "by",
        "of",
        "adding",
        "add",
        "adds",
        "added",
        "sum",
        "sums",
        "take",
        "taking",
        "to",
        "get",
        "together",
        "up",
        "2",
        "3",
        "pair",
        "before",
        "preceding",
        "previous",
        "last",
        "latest",
        "most",
        "recent",
        "immediately",
        "just",
        "come",
        "comes",
        "consecutive",
        "it",
        "as",
        "follows",
        "you",
        "i",
        "we",
        "he",
        "she",
        "carved",
        "above",
        "below",
        "born",
        "beneath",
        "entry",
        "entries",
        "cell",
        "cells",
        "precede",
        "precedes",
        "multiply",
        "multiplied",
        "compute",
        "look",
        "at",
        "list",
        "totals",
        "recently",
        "called",
        "calculated",
        "make",
        "if",
        "even",
        "odd",
        "an",
        "them",
        "wrote",
        "written",
        "beyond",
        "got",
        "its",
        "predecessors",
        "where",
        "let",
        "denote",
        "be",
        "s",
        "then",
        "and",
        "them",
        "said",
    ];
    let looks = words(text).all(|w| LOOKS.contains(&w))
        && (words(text).any(|w| matches!(w, "2" | "3" | "pair"))
            || re!(r"\bfrom the (?:term|number) (?:immediately |just |directly )?before it$")
                .is_match(text))
        && (re!(r"\b(?:the|those|these) 2 (?:terms|numbers|values|entries|cells)\b")
            .is_match(text)
            || words(text).any(|w| {
                matches!(
                    w,
                    "above"
                        | "precede"
                        | "precedes"
                        | "recently"
                        | "predecessors"
                        | "before"
                        | "preceding"
                        | "previous"
                        | "last"
                        | "latest"
                        | "recent"
                        | "consecutive"
                )
            }));
    // A test and what follows from it: a test alone does nothing.
    let half = has("half") || has("halve") || has("halved");
    let parity = half && (has("even") || has("odd"));
    let sum = re!(
        r"^(?:then |you |i |we )*(?:add|take the sum of|sum|adding) (?:them|the pair|these|the 2|both)(?: (?:together|up))?$|^their sum is taken$|^take (?:their|the) sum$|^they are added(?: together| up)?$|^(?:to|for) (?:find |get |each |every |any |the )*(?:new|later|next) (?:term|number|entry|value)$|^each (?:following|later|new) term is worked out from the pair of terms before it$|^(?:the )?half is appended$|^if (?:not|so)$"
    );
    // Beside a number the operation may be told without its test.
    const STEPS: &[&str] = &[
        "plus",
        "added",
        "increased",
        "adds",
        "multiple",
        "divisible",
        "divided",
        "third",
        "not",
        "product",
        "times",
        "minus",
        "append",
        "and",
        "more",
        "than",
    ];
    let shown = re!(r"\b(?:one|\d+)\b").replace_all(text, " ");
    let step = beside
        && !(half && re!(r"\b(?:every|each|again|them)\b").is_match(text))
        && words(&shown).all(|w| RULE.contains(&w) || STEPS.contains(&w))
        && words(&shown).any(|w| {
            matches!(
                w,
                "sum" | "total" | "result" | "half" | "halve" | "it" | "number" | "even" | "odd"
            )
        });
    step || looks || closed && (parity || sum.is_match(text))
}

/// Words that may stand in a clause without a number of its own beside one
/// that has it: when, where, of what.
const FRAME: &[&str] = &[
    "a",
    "an",
    "the",
    "of",
    "in",
    "on",
    "at",
    "to",
    "by",
    "for",
    "from",
    "with",
    "and",
    "or",
    "as",
    "is",
    "are",
    "was",
    "were",
    "has",
    "have",
    "had",
    "i",
    "we",
    "he",
    "she",
    "you",
    "my",
    "our",
    "his",
    "her",
    "their",
    "your",
    "beginning",
    "start",
    "end",
    "total",
    "revenue",
    "takings",
    "income",
    "money",
    "taken",
    "receipts",
    "price",
    "prices",
    "list",
    "discount",
    "reduction",
    "tax",
    "sale",
    "markup",
    "mark-up",
    "cost",
    "amount",
    "paid",
    "payment",
    "charged",
    "ratio",
    "proportion",
    "weight",
    "volume",
    "stocks",
    "stock",
    "stores",
    "store",
    "reserves",
    "amounts",
    "quantities",
    "lengths",
    "numbers",
    "volumes",
    "holds",
    "hold",
    "keeps",
    "keep",
    "kept",
    "stocks",
    "sold",
    "delivered",
    "received",
    "withdrawn",
    "used",
    "fuel",
    "consumption",
    "conversion",
    "distance",
    "speed",
    "driver",
    "vehicle",
    "constant",
    "rate",
    "rates",
    "exact",
    "note",
    "data",
    "question",
    "facts",
    "now",
    "today",
    "week",
    "month",
    "day",
    "morning",
    "evening",
    "night",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "spring",
    "summer",
    "autumn",
    "winter",
    "initial",
    "contents",
    "strength",
    "sequence",
    "rule",
    "given",
    "after",
    "before",
    "during",
    "till",
    "while",
    "when",
    "stand",
    "head",
    "top",
    "bottom",
    "come",
    "comes",
    "sells",
    "sort",
    "sorts",
    "kinds",
    "sizes",
    "types",
    "classes",
    "weights",
    "equals",
    "number",
];

/// Turns of phrase that lead into a clause and point at nothing new.
fn led(text: &str) -> String {
    let text = re!(
        r"^(?:(?:and|but|so|then|next|now|first|second|finally|lastly|to begin with|to start(?: with)?|at first|(?:just )?after (?:this|that|which|it|(?:each|these|those) [a-z]+)|after(?:wards)?|this left|it is (?:given|known) that|you are (?:given|told)(?: that)?|let us play|funny thing|all in|what i know|as a check|hi|when the [a-z]+ (?:closed|opened|began|ended)|from then on|from the third [a-z]+ on(?:wards?)?|(?:for|at) (?:each|every) (?:[a-z]+ )?[a-z]+|for one [a-z]+|its|their|there (?:is|are|was|were)|at the (?:start|beginning|end)|each (?:worth|weighing|costing))\b,? ?)+"
    )
    .replace(text, "");
    re!(
        r"\b(?:in all|all told|in total|at the last count|the first (?:term|number)|between them)\b"
    )
    .replace_all(&text, "")
    .into_owned()
}

impl Known {
    fn statement(&self, text: &str, beside: bool) -> bool {
        self.mixed && self.mixes(text)
            || self.fills(text)
            || self.present(text)
            || self.compares(text)
            || self.offers(text)
            || self.tested && ruled(text, beside)
    }

    /// "A zoo offers three kinds of ticket."
    fn offers(&self, text: &str) -> bool {
        re!(
            r"^(?:(?:a|an|the|our|my) (?:[a-z-]+ ){1,2}|we |i |he |she |they |it )(?:sells?|sold|offers?|offered|keeps?|kept|stocks?|has|have|had|makes?) \d (?:kinds|types|sorts|sizes|classes|grades) of [a-z]+(?: [a-z]+)?(?: (?:on|in|at) (?:(?:the|a|my|our|his|her) )?[a-z]+)?$"
        )
        .is_match(text)
            && words(text).all(|w| !POINTERS.contains(&w))
    }

    /// "It sold more coffee drinks than cocoa drinks."
    fn compares(&self, text: &str) -> bool {
        // "The number of fancy mugs was half the number of plain mugs", every
        // word of it known and both kinds named elsewhere.
        const SAID: &[&str] = &[
            "the", "a", "of", "was", "were", "is", "are", "there", "it", "sold", "number", "count",
            "twice", "double", "half", "as", "many", "for", "each", "every", "times", "equal",
            "equals", "equalled", "exactly", "to", "2", "3", "numbered",
        ];
        let known = |t: &str| words(t).filter(|w| !SAID.contains(w)).count();
        let scaled = re!(
            r"^(.+?) (?:was|were|is|are|equals|equalled|numbered) (?:exactly )?(?:twice|double|half) (?:as many as )?(.+)$|^(?:there were )?(?:twice|half|[23] times) as many (.+?) as (.+?)$|^[23] (.+?) (?:was|were) sold for (?:each|every) (.+)$"
        );
        if let Some(c) = scaled.captures(text) {
            let sides: Vec<&str> = c.iter().skip(1).flatten().map(|m| m.as_str()).collect();
            if sides.iter().all(|t| known(t) > 0)
                && words(text)
                    .all(|w| SAID.contains(&w) || !POINTERS.contains(&w) && self.echoes(w))
            {
                return true;
            }
        }
        let Some(c) = re!(
            r"^(.*?)\b(?:more|fewer|twice as many|half as many) ([a-z -]+?) (?:than|as) ([a-z -]+)$"
        )
        .captures(text) else {
            return false;
        };
        let part = |i: usize| c.get(i).map_or("", |m| m.as_str());
        let named = |t: &str| {
            words(t).count() > 0
                && words(t).all(|w| {
                    !POINTERS.contains(&w)
                        && (self.echoes(w) || matches!(w, "were" | "sold" | "the" | "of"))
                })
        };
        named(part(2)) && named(part(3)) && {
            let lead = re!(r"^(?:there|it) ").replace(part(1), "");
            self.familiar(&lead, &[FRAME], true)
        }
    }

    /// A clause beside the data of its sentence, or one that leads into it:
    /// `leads` when it opens the sentence, `next` for the mark after it.
    fn beside(&self, text: &str, leads: bool, next: &str, joined: bool) -> bool {
        let text = text.trim();
        // What to do with a sum follows from a test on it, in the same breath.
        let step = joined || re!(r"\b(?:even|odd|multiple|divisible)\b").is_match(text);
        if self.weighty(text) || self.statement(text, step) {
            return true;
        }
        let rest = led(text);
        let rest = rest.trim();
        let count = words(rest).count();
        let points = words(rest).any(|w| POINTERS.contains(&w));
        // "Final payment: $5", "rye ($4 each)", "$6 (annual)".
        let room = match next.bytes().next() {
            _ if leads && !next.starts_with(')') => 12,
            Some(b':' | b'(') => 3,
            _ => 1,
        };
        let labels = next.starts_with([':', '(', ')'])
            && count <= room
            && !words(rest).any(|w| {
                matches!(
                    w,
                    "it" | "that" | "these" | "those" | "them" | "one" | "not" | "no"
                )
            });
        let alone = re!(r"^(?:1|one) ([a-z]+)$")
            .captures(rest)
            .and_then(|c| c.get(1))
            .is_some_and(|m| self.echoes(m.as_str()));
        // "The tax was paid by the shop", at the end of a sentence, is told
        // for its own sake; "a depot holds petrol, ..." leads on to data.
        let ends = !next.starts_with([',', ':']);
        let acts = re!(r"^(?:he|she|we|they|i|you) ").is_match(rest)
            || words(rest).any(|w| {
                matches!(
                    w,
                    "is" | "are"
                        | "was"
                        | "were"
                        | "has"
                        | "have"
                        | "had"
                        | "paid"
                        | "sold"
                        | "sells"
                        | "holds"
                        | "hold"
                        | "keeps"
                        | "keep"
                        | "kept"
                        | "used"
                        | "come"
                        | "comes"
                        | "received"
                        | "delivered"
                        | "taken"
                        | "withdrawn"
                )
            });
        let bare = re!(r"\b\d+\b").replace_all(rest, " ");
        // "There was a mistake" brings in what the text knows nothing of.
        if re!(r"^(?:[a-z]+ )?there (?:is|are|was|were)\b").is_match(text)
            && !words(&bare).all(|w| FRAME.contains(&w) || self.echoes(w))
        {
            return false;
        }
        labels
            || alone
            || leads && !points && count <= 12
            || self.statement(rest, step)
            || !(ends && acts) && self.familiar(&bare, &[FRAME], true)
    }

    /// Every clause of a statement that carries data.
    fn stands(&self, text: &str) -> bool {
        // Only data that follow give a clause something to lead into.
        let leads = self.weighty(text);
        let text = text.replace(" : ", ":").replace(" - ", "-");
        clauses(&text).iter().all(|(at, c)| {
            let next = text.get(at + c.len()..).unwrap_or("").trim_start();
            let last = text.get(..*at).unwrap_or("").trim_end();
            self.beside(
                c,
                leads && *at == 0,
                next,
                last.ends_with([',', ':']) || last.ends_with(" and"),
            )
        })
    }

    /// A part of a question between marks: "in dollars", "did the dealer
    /// pay for the rug", "fuel and driver together".
    fn within(&self, text: &str) -> bool {
        const ASKED: &[&str] = &[
            "cost",
            "costs",
            "pay",
            "pays",
            "paid",
            "did",
            "do",
            "does",
            "will",
            "charge",
            "together",
            "altogether",
            "combined",
            "initially",
            "originally",
            "amount",
            "book",
            "books",
            "sold",
            "admitted",
            "plus",
            "us",
            "me",
            "wages",
            "earnings",
            "come",
            "add",
            "up",
            "held",
            "spent",
            "all",
        ];
        let opened = re!(
            r"^(?:in (?:whole |us )?[a-z]+$|(?:did|do|does|was|were|will|had|of|for|before|at|on|plus|counting|with|that) )"
        );
        let points = words(&led(text)).any(|w| POINTERS.contains(&w) && w != "all");
        // "The stock was sold at the end" stands for itself.
        if re!(r"^(?:the|a|an|my|our) .*\b(?:was|were|paid|sold)\b").is_match(text) {
            return false;
        }
        !points
            && (opened.is_match(text)
                || self.familiar(&text.replace("all ", ""), &[FRAME, ASKED], true)
                    && (re!(r"\b(?:did|do|does)\b").is_match(text)
                        || !words(text).any(|w| {
                            matches!(
                                w,
                                "has"
                                    | "have"
                                    | "had"
                                    | "is"
                                    | "are"
                                    | "keeps"
                                    | "sells"
                                    | "kept"
                                    | "held"
                            )
                        })
                        || re!(r"^[a-z]+(?: and [a-z]+)? [a-z]+ (?:a|the) [a-z]+ held\b")
                            .is_match(text)))
    }

    /// A question may name what it likes; a clause of it that asks nothing
    /// must not point at things.
    fn asked(&self, text: &str) -> bool {
        let text = re!(r"\bthat is, |\b(?:for|of|on|to|at|after|before|in|with|from|by) (?:this|these) [a-z]+\b|\ball (?:the )?\d [a-z]+(?: together)?")
            .replace_all(text, "");
        // One clause puts the question; "the first number is wrong" beside
        // it does not.
        let mut put = false;
        clauses(&text).iter().all(|(at, c)| {
            let next = text.get(at + c.len()..).unwrap_or("").trim_start();
            // "What percentage" may take up "how strong" again.
            if re!(r"\b(?:how|what|what's|which)\b|^(?:and |then )*(?:find|determine|calculate|compute|state)\b").is_match(c) {
                let first = !put;
                put = true;
                return first || re!(r"^what (?:percent|percentage|share|fraction)\b").is_match(c);
            }
            !put && re!(r"\b(?:number|total|percentage|percent)\b").is_match(c)
                || self.beside(c, *at == 0, next, false)
                || self.within(c.trim())
        })
    }
}

/// "Answer in dollars."
fn replies(text: &str) -> bool {
    re!(r"^(?:please )?(?:reply|answer|respond|answers?) (?:is )?in (?:whole )?[a-z]+$")
        .is_match(text)
}

pub(super) fn told(page: &Page) -> bool {
    let known = Known {
        seen: page
            .sentences
            .iter()
            .flat_map(|s| words(&s.text).map(singular))
            .collect(),
        tested: page.sentences.iter().any(|s| {
            re!(r"\b(?:even|odd|multiple|divisible|predecessors|previous|before)\b")
                .is_match(&s.text)
        }),
        mixed: page.sentences.iter().any(|s| s.text.contains('%')),
        filled: page
            .sentences
            .iter()
            .map(|s| {
                re!(r"\b(?:rest|remainder|remaining|balance|everything else|other)\b")
                    .find_iter(&s.text)
                    .count()
            })
            .sum(),
    };
    let mut begun = false;
    page.sentences.iter().all(|Sentence { text, asks }| {
        let text = &re!(r"\bone (more|less) than\b")
            .replace_all(text, "1 $1 than")
            .into_owned();
        if *asks {
            return known.asked(text);
        }
        if known.weighty(text) || known.counts(text) && known.stands(text) {
            begun = true;
            return known.stands(text);
        }
        // "An odd total has 3 added to it."
        let tested = numbers(text).len() == 1
            && words(text).any(|w| matches!(w, "even" | "odd"))
            && known.stands(text);
        tested || known.statement(text, false) || replies(text) || !begun && known.scene(text)
    }) && page.sentences.iter().filter(|s| s.asks).count() == 1
}
