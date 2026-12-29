//! What the readers by role share: the request for a JSON reply and the
//! closing words that only forbid extra text.

use super::read::Page;

/// The shape of a JSON reply.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Shape {
    Object,
    Array,
    /// An object whose values are arrays of objects.
    Nested,
}

/// Words a request for a reply uses whatever is asked for.
#[rustfmt::skip]
pub(super) const REPLY_NOISE: &[&str] = &[
    "reply", "answer", "respond", "give", "return", "output", "provide", "print", "report",
    "write", "produce", "show", "state", "send", "present", "express", "supply", "want", "need",
    "like", "only", "just", "bare", "itself", "alone", "single", "valid", "plain", "raw",
    "simply", "key", "value", "keyed", "mapping", "map", "mapped", "back", "result", "form",
    "format", "whose", "should", "must", "one", "entry", "per", "each", "consist", "would",
    "could", "can", "may", "exactly", "final", "list", "whole", "integer", "number", "numeric",
    "figure",
];

/// Reads the request for a JSON reply of one shape. The sentences that
/// name JSON may speak of keys and values and of sending nothing else.
pub(super) fn json_reply(page: &mut Page, shape: Shape) -> bool {
    let places = page.places(re!(r"\bJSON\b"));
    if places.is_empty() {
        return false;
    }
    // A nested shape is described over several sentences.
    let said = |page: &Page, pattern: &crate::harness::pattern::Regex| {
        if shape == Shape::Nested {
            !page.places(pattern).is_empty()
        } else {
            places.iter().any(|at| pattern.is_match(page.text(*at)))
        }
    };
    let object = said(
        page,
        re!(r"(?i)\b(?:objects?|dictionary|dict|mapping|map)\b|\bJSON[:,] [^.]* (?:to|->|=>) "),
    );
    let array = said(page, re!(r"(?i)\b(?:arrays?|list)\b"));
    let fits = match shape {
        Shape::Object => object && !array,
        Shape::Array => array && !object,
        Shape::Nested => object && array,
    };
    if !fits {
        return false;
    }
    // Before the word JSON is read: a phrase is vouched for as a whole.
    closing_words(page);
    for at in places {
        page.all_in(
            at,
            re!(r"\bJSON\b|->|=>|(?i)\b(?:objects?|arrays?|dictionary|dict)\b"),
        );
        page.excuse(at, REPLY_NOISE);
        page.asks(at);
    }
    true
}

/// Turns of phrase that carry no rule in a question whose rules are
/// all read from fixed phrases.
pub(super) const TURNS: &[&str] = &[
    "had", "were", "would", "could", "should", "may", "might", "whether", "when", "where", "same",
];

/// What the reply as a whole may be called.
macro_rules! reply_noun {
    () => {
        r"(?:json(?: object| array)?|array|object|note|notice|message|text|letter|reminder|names?|answer|result)"
    };
}

/// Reads the words that only forbid text around the reply.
pub(super) fn closing_words(page: &mut Page) {
    page.excuse_phrases(re!(
        r"(?i)^nothing (?:except|but|other than) the json (?:is|should|must|shall)(?: to)? be (?:returned|given|sent|written)$|\bnothing but the json$|\(one line,? (?:and )?nothing else\)|\b(?:(?:and|with|but|plus) )?(?:nothing|no|without)(?: any)?(?: other| extra| additional| further| more)? (?:else|more|text|output|content|commentary|comments?|explanations?|prose|words|preamble|notes?|remarks?|working)\b(?:(?: is| are)? (?:permitted|allowed|wanted|needed|required)\b)?"
    ));
    // "Write only the finished note", "Output the name only".
    page.excuse_phrases(re!(concat!(
        r"(?i)^(?:please |just )?(?:write|output|return|give|send|print|reply|answer|respond|provide|show|state)(?: me| back)?(?: with)? (?:only|just|nothing (?:but|except|other than)) ",
        r"(?:(?:the|that|this|an?) )?(?:champion's |winner's )?(?:finished |completed? |filled-in |final |resulting )?",
        reply_noun!(),
        r"$|^(?:please |just )?(?:write|output|return|give|send|print|provide|show) (?:the|that|this) ",
        reply_noun!(),
        r" (?:only|alone)$|^just (?:the )?",
        reply_noun!(),
        r"(?:,? please)?\b|\b(?:do not|don't) (?:write|output|return|give|send|print|include|add) anything (?:other than|except|but|besides) (?:the |that )?",
        reply_noun!(),
        r"$|\bthat's (?:it|all)$|^(?:just|only|nothing but) the (?:json|array|object|text|message|names?),? please$|\bif you sent the json object and nothing else$|\b(?:and )?(?:skip|leave out|without) the (?:explanations?|commentary)$|\bnumbers only$|\bwith nothing added$"
    )));
    page.excuse_phrases(re!(
        r"(?i)^(?:please )?(?:do not|don't) (?:include|add|write|give|send|provide) (?:anything (?:else|more)|any (?:(?:other|extra|further|additional) )?(?:text|explanations?|commentary|comments?|words|notes?))$|\b(?:and )?(?:add nothing|nothing (?:besides|before or after it|around it))$|\bwith nothing before or after it$|^(?:write|add|send|give|say|output|return|print) nothing (?:else|more)$"
    ));
}

/// The text of a sentence in lower case with single spaces and without
/// what stands between double quotes.
pub(super) fn unquoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quoted = false;
    for c in text.chars() {
        if c == '"' {
            quoted = !quoted;
            out.push(' ');
        } else if !quoted {
            out.push(c.to_ascii_lowercase());
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a phrase of whole words stands in a text.
pub(super) fn holds_phrase(text: &str, phrase: &str) -> bool {
    !phrase.is_empty()
        && text.match_indices(phrase).any(|(i, _)| {
            let edge = |b: Option<&u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
            let before = i.checked_sub(1).and_then(|j| text.as_bytes().get(j));
            edge(before) && edge(text.as_bytes().get(i + phrase.len()))
        })
}

/// Reads quoted words that only repeat what the rules say elsewhere
/// without quotes: a reference back, not a new name or value.
pub(super) fn echoes(page: &mut Page) {
    for hit in page.find(re!(r#""([^"]{2,40})""#)) {
        let Some(said) = hit.get(1) else {
            continue;
        };
        let said = said.to_ascii_lowercase();
        let repeated = (0..page.len()).any(|at| holds_phrase(&unquoted(page.text(at)), &said));
        if repeated {
            page.mark(hit.at, hit.start(), hit.end());
        }
    }
}

/// The days of the week a text names, group by group: a range such as
/// "Monday to Friday", a list such as "Saturday and Sunday", or one day.
/// Each group comes with the span of text that names it.
pub(super) fn day_groups(text: &str) -> Vec<([bool; 7], usize, usize)> {
    let mut out: Vec<([bool; 7], usize, usize)> = Vec::new();
    let mut last: Option<usize> = None;
    for m in re!(
        r"\b(Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday|Mon|Tues|Tue|Wed|Thurs|Thur|Thu|Fri|Sat|Sun)s?\b"
    )
    .find_iter(text)
    {
        let Some(day) = super::weekday_index(m.as_str().trim_end_matches('s')) else {
            continue;
        };
        let gap = out
            .last()
            .and_then(|(_, _, end)| text.get(*end..m.start()))
            .unwrap_or("");
        let ranged = re!(r"^ ?(?:to|through|thru|until|till|-|up to|up until|to and including) ?$").is_match(gap);
        let listed = re!(r"^(?:,|,? and|,? or| &)(?: on)? $").is_match(gap);
        match (out.last_mut(), last) {
            (Some((set, _, end)), Some(from)) if ranged => {
                let mut at = from;
                while at != day {
                    at = (at + 1) % 7;
                    if let Some(slot) = set.get_mut(at) {
                        *slot = true;
                    }
                }
                *end = m.end();
            }
            (Some((set, _, end)), Some(_)) if listed => {
                if let Some(slot) = set.get_mut(day) {
                    *slot = true;
                }
                *end = m.end();
            }
            _ => {
                let mut set = [false; 7];
                if let Some(slot) = set.get_mut(day) {
                    *slot = true;
                }
                out.push((set, m.start(), m.end()));
            }
        }
        last = Some(day);
    }
    out
}

/// Reads quoted words that are column names of the table.
pub(super) fn quoted_names(page: &mut Page, header: &[&str]) {
    for hit in page.find(re!(r#""([^"]{1,30})""#)) {
        let known = hit
            .get(1)
            .is_some_and(|said| header.iter().any(|h| h.eq_ignore_ascii_case(said)));
        if known {
            page.mark(hit.at, hit.start(), hit.end());
        }
    }
}

/// Reads a reply shape such as "{name: total}" whose key is the column the
/// reply is keyed by.
pub(super) fn keyed_shape(page: &mut Page, key: &str) {
    let key = super::plain(key);
    for hit in page.find(re!(r#"\{"?([A-Za-z_ ]+?)"?: ?"?([A-Za-z_ ]+?)"?\}"#)) {
        if hit.get(1).map(super::plain).as_deref() == Some(key.as_str()) {
            page.mark(hit.at, hit.start(), hit.end());
        }
    }
}

/// Vouches for turns of phrase whose words would be loaded anywhere else: a
/// polite request, a remark about help, last week as a time.
pub(super) fn idioms(page: &mut Page) {
    page.denials(re!(
        r"(?i)\b(?:with|and|in) no others\b|\b(?:with|and|in) no (?:other|further|additional|extra) (?:text|keys?|words?|output|fields?|remarks?|comments?|explanation)\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)^(?:a |just a )?quick (?:one|question|favou?r)(?: for you)?\b|^take the\b|^hey\b|\b(?:we(?:re| are) off|fyi)\b|^(?:how (?:the|to|it|pay)(?: [a-z-]+)? (?:works|runs|goes|is scored)|how to read the [a-z]+|things to know|notes on the [a-z]+|what the [a-z-]+ (?:expects|needs)|the [a-z-]+ works like this)$|^(?:for|do the following to|(?:please )?follow these (?:rules|steps) for|apply (?:these|the) (?:steps|rules) (?:to|in order)) ?(?:(?:each|every)(?: one)?(?: [a-z]+){0,2})?$|^just the (?:array|object|json|names?|message|answer)$|^i only need the [a-z]+(?: itself)?$|^(?:all )?(?:the )?(?:amounts?|sums?|costs?|prices?) (?:are|is) in (?:us )?dollars$|^here (?:it is|they are)$|^(?:so )?(?:this is|these are)\b|\bthanks(?: a lot)?$|\bas follows\b|\b(?:work|worked|working|find|finding|figure|paid|pay|pays|write|fill|filled|made) (?:it |this )?out\b|^use the [a-z]+ given for the round being [a-z]+ed$|\bin the following way\b|\blast weekend\b|\bcan't be bothered counting\b|\bi'm after\b|^one line\b|\b(?:what|which) came in\b|\bcould use a hand\b|\brather than as a (?:table|list)\b|\bis obtained from an? old [a-z]+ as follows$|\bwould be perfect\b|\bis the exception: |\bhas become (?:rather |very |quite )?(?:untidy|messy)\b|\byou will (?:see|find)\b|\bsquare up\b|\bsummer jobs\b|\bthat (?:are|live|grow|stand|belong) there\b|^the (?:layout|format) is\b|\bfill in the gaps\b|\bin some cases\b|\bbetween (?:them|the two)\b|\bfront desk\b|\b(?:tidy|tidying) (?:it |them )?up\b|\bas a precaution\b|\bone of our\b|\bonce every (?:spring|summer|autumn|winter|year|season)\b|\b(?:each|every) (?:file|name|one|entry|line) (?:listed |given |shown )?below\b|\bapply the following (?:changes|rules|steps) to\b|\byou may use the fact that\b|\bfor (?:orientation|reference|information)\b|\b(?:by )?applying the following rules\b|\b(?:one [a-z]+|one|two) per (?:line|row)\b|\b(?:works?|worked|working|find|sort(?:ed)?|carry) out\b|\bsettl(?:e|ed|ing) up\b|\b(?:draw|drawn|write|written) up\b|\b(?:wrote|write|written|writing|scribbled|noted|typed|jotted) (?:it |them |[a-z]+ [a-z]+ )?(?:down|up)\b|\bcan't be bothered\b|\bat the (?:end|bottom|top) of (?:the|this) (?:week|month|question|page|message)\b|\bat the bottom\b|\bso that (?:she|he|we|they|i|you) can [a-z]+ (?:it|them) (?:in|into|to|on)\b|\bon its own\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\b(?:(?:could|can|would|will) (?:you|someone|somebody)(?: please| kindly| also)?|would (?:like|love|prefer|be (?:grateful|glad|happy))|if (?:possible|necessary|need be|(?:you|we) (?:can|could|like|would|don't mind|need it)|(?:that|it|this) (?:helps|is any help|is useful|is easier))|in case (?:it|this|that|you)(?: [a-z']+){1,6}|(?:it )?(?:may|might|could|should) (?:help|be useful|be helpful)(?: you)?(?: to know)?|first of all|each other|one another|at first|not (?:to worry|a problem)|no (?:rush|hurry|problem|worries)|must have|(?:last|this|next|every|each|one) (?:week|month|year|spring|summer|autumn|winter|season|term|morning|afternoon|evening|night)(?:'s)?|for (?:many|several|a few|some|two|three|four|five|six|ten|twelve|fifteen|twenty|thirty|forty|fifty) (?:years|decades)|no two [a-z ]{0,24}(?:alike|the same)|as usual|as always|by hand|at (?:the )?(?:last|least) minute)\b"
    ));
}

/// Vouches for the words that say for whom or for what the asked thing is
/// wanted, in a sentence that opens as a question or a request and names
/// the thing asked for.
pub(super) fn goal_talk(page: &mut Page, asked: &crate::harness::pattern::Regex) {
    let opens = re!(
        r"(?i)^(?:(?:from|using) the [a-z-]+(?: [a-z]+)?, )?(?:(?:so|now|then|please|goal|task|question)[,:]? )*(?:(?:can|could|would) (?:you|someone) |i(?:'d| would)? (?:need|want|like)|need to|calculate|compute|find|work out|determine|count|what|how (?:much|many)|which|whose|who|when|give|tell|compile|construct|clean up|fix|review|goal|settle|state|got|i(?:'ve| have) got|build|draw up|add up|tally|sum|total|gross|net|balance|convert|rewrite|nest|turn|make|bring|rename|tidy|normali[sz]e|export|complete|fill|draft|write|produce|prepare|for (?:each|every))\b|\b(?:is|are|be) to be (?:calculated|determined|found|given)\b|\b(?:wants?|needs?) (?:to know|a|an|the|one)\b|\bi (?:need the|want every)\b|\b(?:is|are) (?:working out|counting|wanted|tidying|standardi[sz]ing|to be [a-z]+ed)\b|\bneed new names\b|\bhave to be renamed\b|\bbe (?:stated|calculated|determined|issued|used|brought)\b"
    );
    // A condition or a second rule is more than a request.
    let more = re!(
        r"(?i)\b(?:if|unless|except|not|no|never|only|when(?:ever)? (?:a|an|the)|instead|ignore|skip|drop|exclude|leave|remove|twice|double|half|again|must|should|(?:there |are )in the (?:list|table|sheet|file)|(?:name|one|line|word|letter) comes first|(?:how many|number of|total of|sum of|average(?: of)?|count) (?:all )?(?:the )?(?:lines|rows|entries|records|columns|words|letters|numbers|amounts))\b|n't\b"
    );
    for at in 0..page.len() {
        let text = page.text(at);
        // The words that close the request forbid only what is around it.
        let core = re!(r"(?i)(?:,? (?:and |but )?(?:nothing (?:else|more|but [a-z ]+)|only|alone)(?:, by name)?$|\b(?:only|nothing but) (?:the|this)\b)").replace_all(text, " the");
        if opens.is_match(text) && asked.is_match(text) && !more.is_match(&core) {
            page.asks(at);
            page.gloss(
                at,
                &[
                    "each", "every", "per", "up", "all", "one", "everyone", "them", "add", "tally",
                    "build", "got", "back",
                ],
            );
        }
    }
}

/// Vouches for a head count that is the number of people in the records.
pub(super) fn head_count(page: &mut Page, size: usize) {
    let hits = page.find(re!(
        r"(?i)\b(two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|\d{1,2})(?: [a-z-]+)? ([a-z]+(?:s|people|men|women|children|crew|staff))\b"
    ));
    for hit in hits {
        // A count under a condition is a rule, not a head count.
        if re!(r"(?i)\b(?:if|when|whenever|any|least|most|more|fewer|less|exactly|only|per|after|over|under|every|first|last|each)\b")
            .is_match(re!(r"(?i)\b(?:last|this|next) (?:week|month)(?:'s)?\b").replace_all(page.text(hit.at).get(..hit.end()).unwrap_or(""), "").as_ref())
        {
            continue;
        }
        let stated = hit
            .get(1)
            .and_then(super::count)
            .and_then(|n| usize::try_from(n).ok());
        let unit = re!(
            r"(?i)\b(?:hours?|minutes?|days?|weeks?|months|years|times|and|or|dollars|cents|shifts?|breaks?|rates?|percent|to|decimals?|places|goals|points|digits|columns|fields|parts|rows|lines|lists|tables|answers|objects|arrays|is|was|has)\b"
        );
        let shape = hit
            .get(2)
            .is_none_or(|noun| super::idle::shapes(&noun.to_ascii_lowercase()));
        if stated == Some(size) && !shape && !hit.get(0).is_some_and(|said| unit.is_match(said)) {
            page.excuse_span(hit.at, hit.start(), hit.end());
        }
    }
}

/// Vouches for a reply in bare numbers, without the money sign.
pub(super) fn bare_sums(page: &mut Page) {
    page.excuse_phrases(re!(
        r"(?i)(?:\bno|\bwithout(?: the| a| any)?) (?:\$(?: signs?| symbols?)?|dollar signs?|currency (?:signs?|symbols?))"
    ));
}

/// Reads the header row where the rules repeat it as the line layout.
pub(super) fn echo_header(page: &mut Page, doc: &super::Doc) {
    if let Some(header) = doc.rows.first() {
        page.take_literal(header);
        let spaced = header.replace([',', '|', ';'], " ");
        let spaced = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
        for joint in [", ", " | ", ","] {
            page.take_literal(&spaced.replace(' ', joint));
        }
    }
}

/// Vouches for the words that say how the records are laid out: which
/// field comes first, what parts them, what stands on each line.
pub(super) fn layout_talk(page: &mut Page) {
    let about = re!(
        r"(?i)\b(?:lines?|rows?|entry|entries|records?|columns?|fields?|table|sheet|log|list|listed|input|format|layout|notebook|below)\b"
    );
    // A condition, a denial or a number is about more than the layout.
    let more = re!(
        r"(?i)\d|\b(?:if|unless|except|not|no|never|only|when|whenever|instead|ignore|skip|drop|count|counts|counted|exclude|leave|remove|twice|double|wrong|mistake|duplicate|error|must|should)\b|n't\b"
    );
    for at in 0..page.len() {
        let text = page.text(at);
        if !about.is_match(text) || more.is_match(text) {
            continue;
        }
        // "The last line" is one record, not a place on every line.
        if re!(r"(?i)\b(?:first|second|third|last|other|next) (?:few |two |three )?(?:lines?|rows?|entry|entries|records?)\b").is_match(text) {
            continue;
        }
        page.excuse_phrases(re!(
            r"(?i)\b(?:two|three|four|five|six|seven) (?:[a-z]+ )?(?:fields?|columns?|parts?|items|values|things|pieces|entries)\b"
        ));
        page.gloss(
            at,
            &[
                "first",
                "second",
                "third",
                "fourth",
                "then",
                "followed",
                "each",
                "every",
                "all",
                "one",
                "separated",
                "between",
                "lastly",
                "finally",
                "with",
                "sometimes",
            ],
        );
        page.excuse(
            at,
            &[
                "first",
                "second",
                "third",
                "fourth",
                "last",
                "then",
                "after",
                "next",
                "before",
                "order",
                "followed",
                "each",
                "every",
                "all",
                "one",
                "per",
                "separated",
                "between",
                "sometimes",
                "another",
                "lastly",
                "finally",
                "both",
                "where",
                "with",
                "divided",
                "single",
                "more",
                "different",
                "same",
                "times",
                "time",
            ],
        );
    }
}
