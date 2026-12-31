//! Read the words around a program with a gap. A choice between candidates
//! turns on single words: "the last occurrence", "ties are left out", "which
//! one misses that". So nothing is looked up by keyword here. A text counts
//! as read when known phrases cover all of it, and one unknown word leaves
//! the question open.
use super::{calls, literal, read};
use crate::harness::pattern::Regex;

/// Lower-case words with every written-out value, call and indexed name as X
/// and the gap as G.
pub(super) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let after_word = re!(r"[A-Za-z0-9]-?$").is_match(&text[..at]);
        if rest.starts_with("___") {
            out.push_str(" G ");
            at += rest.len() - rest.trim_start_matches('_').len();
            continue;
        }
        if !after_word {
            let name = re!(r"^[A-Za-z_$][\w$]*").find(rest).map_or(0, |m| m.end());
            let mut end = name;
            while rest[end..].starts_with(['(', '[']) && name > 0 {
                let Some(part) = literal(&rest[end..]) else {
                    break;
                };
                end += part.len();
            }
            // A remark in brackets is part of the text.
            let value = match c {
                _ if end > name => Some(end),
                '`' => rest[1..].find('`').map(|i| i + 2),
                '(' if !rest.starts_with(|c: char| c.is_ascii_digit())
                    && !re!(r"^\(\s*[-'\x22\d(\[]").is_match(rest) =>
                {
                    None
                }
                '-' if !re!(r"^-\d").is_match(rest) => None,
                _ => literal(rest).map(str::len),
            };
            if let Some(len) = value {
                out.push_str(" X ");
                at += len;
                continue;
            }
            if name > 0 {
                out.push_str(&rest[..name].to_ascii_lowercase());
                at += name;
                continue;
            }
        }
        out.push(if c.is_whitespace() {
            ' '
        } else {
            c.to_ascii_lowercase()
        });
        at += c.len_utf8();
    }
    re!(r"\s+").replace_all(out.trim(), " ").into_owned()
}

/// What is left of a text once the phrases are taken out holds no word and
/// no operator.
fn nothing_left(text: &str) -> bool {
    !text.contains(|c: char| c.is_alphanumeric() || matches!(c, '<' | '>' | '=' | '+' | '*' | '%'))
}

/// Words with which one asks for the candidate that works, and says how to
/// reply. None of them turns the question round or narrows it.
fn asking() -> &'static Regex {
    re!(r"(?x)\b(?:
          (?:which|what)(?:\s+of\s+(?:the|these|those))? | (?:the\s+)?only\s+(?:one|valid|correct|right|working)\b | (?:only|exactly|just)\s+one(?:\s+of)? | one\s+of
        | (?:letters?|digits?|numbers?|X|[a-h]|python|array)\s+(?:only|alone)\b | (?:only|just)\s+(?:the|a|its|that|one)\s+(?:single\s+)?(?:letter|number|digit)
        | (?:answer|reply|respond|return|give|write|state)\s+(?:(?:me|back|just|only|with|by|in|using|solely)\s+)* | only\s+(?:answer|reply|return|give|[a-h]\b)
        | (?:pick|choose|select|name|identify|find|tell\s+me|tell)
        | (?:just\s+)?(?:the\s+)?[a-h](?:\s*,\s*[a-h])*\s*,?\s*(?:or|and)\s+[a-h](?:\s+only)?
        | nothing\s+(?:else|more) | is\s+all\s+i\s+(?:need|want) | i\s+(?:only|just)\s+need | i\s+need | i\s+want | which\s+letter\s+it\s+is
        | X\s+(?:and\s+X\s+)?(?:must|should|has\s+to|have\s+to|needs?\s+to|ought\s+to)\s+(?:be|return|give|equal|become|produce)\s+(?:the\s+(?:list|value|number|string)\s+)?X | for\s+(?:example|instance)
        | (?:(?:belongs?|goes|go)\s+)?where\s+(?:the\s+)?(?:G|gap|blank)\s+is\b 
        | (?:should\s+|to\s+|must\s+)?(?:replaces?|stands?\s+in\s+for|goes\s+in|go\s+in|goes\s+into|belongs?\s+in|belongs|fits?\s+in|fits?|fills?(?:\s+in)?|completes?|finish(?:es)?|is\s+missing\s+(?:from|in)|put)\s+
            (?:(?:in\s+)?place\s+of\s+)?(?:the\s+)?(?:G|gap|blank|hole|placeholder|underscores|slot|it|this\s+(?:anti-join|function|query|code|program|script))\b
        | for\s+the\s+(?:two\s+)?blanks,\s+in\s+order | (?:for|in)\s+(?:the\s+)?(?:G|gap|blanks?|hole|placeholder|underscores)\b | in\s+place\s+of\s+(?:the\s+)?(?:G|gap|blank)
        | fill\s+(?:in\s+)?the\s+(?:gap|blank|hole) | the\s+(?:gap|blank|hole)\b
        | (?:does|do|makes\s+it\s+do|will\s+do|achieves|gives|satisfies|meets)\s+(?:exactly\s+|just\s+)?(?:that|this|so|it|the\s+(?:job|trick)|what\s+(?:i|we)\s+(?:need|want))\b
        | makes?\s+(?:it|this|that|them|the\s+(?:function|query|program|code|script)|this\s+(?:\w+\s+)?(?:function|query|program|code|script))\s+(?:so|work|right|correct|do\s+(?:that|this|so)|work\s+(?:correctly|properly|as\s+\w+))\b
        | gets?\s+(?:it|this|that)\s+right | works?(?:\s+(?:correctly|properly|here))? | makes?\s+this\s+(?:\w+\s+)?query\s+return\s+exactly\s.*,\s+in\s+(?:that|this)\s+(?:order|sequence)
        | (?:is|are|would\s+be|will\s+be)\s+(?:the\s+)?(?:only\s+)?(?:fully\s+)?(?:correct|right|valid|proper|suitable|appropriate|needed|required|wanted|it)(?:\s+(?:one|ones|choice|option|answer|replacement|way))?(?:\s+here)?
        | (?:the\s+)?(?:correct|right|valid|suitable|proper)\s+(?:one|choice|option|answer|replacement|expression|condition|letters?|body|patch) | correctly
        | should\s+(?:the|this)\s+function\s+(?:return|use) | (?:should|do|would|must)\s+(?:i|we|you)\s+(?:use|put|pick|choose|write|need)(?:\s+(?:here|there|in\s+the\s+(?:gap|blank)))? | should\s+be\s+used | belongs?\s+(?:here|there)
        | (?:for|with|on|in)\s+(?:all|any|every|each)\s+(?:such\s+|valid\s+|positive\s+|possible\s+)?(?:lists?|strings?|inputs?|lines|cases?|numbers?|integers?|values?|n|arrays?|calls?)(?:\s+of\s+(?:integers|numbers|strings|values))? | (?:always|every\s+time)
        | below\s+are | (?:listed|given|shown)?\s*(?:below|above|here|under|underneath) | put\s+where\s+the\s+G\s+is
        | (?:in|as)\s+(?:an?\s+)?(?:json\s+array|alphabetical\s+order) | json\s+array
        | (?:one|a|the|two|three|four|five|six|possible|following|single|capital|both|its|these|this|that|those|those|listed|which|please|now|then|and|or|so|of|for|in|with|by|from|to|a|an|the|bare|corresponding|my|our|is|are|it|as)
        | (?:replacements?|expressions?|conditions?|options?|choices?|candidates?|bod(?:y|ies)|patch(?:es)?|updates?|aggregates?|statements?|keys?|sort|sorting|window|comparators?|functions?|calls?|tests?|comparisons?|operators?|keywords?|clauses?|letters?|numbers?|digits?|answers?|lambdas?|lines?|slices?|return|snippets?|fragments?|code|quer(?:y|ies)|programs?|scripts?|helper|method|index|filter|predicate|formula|value|pair)
        | (?:python|py)(?:\s+X)?|javascript|js|node|sqlite|sql|es\d+
        )(?:\b|\z)")
}

/// Whether known phrases cover a text, with `more` for what the task at
/// hand may add.
pub(super) fn covered(text: &str, more: Option<&Regex>) -> bool {
    let rest = match more {
        Some(more) => more.replace_all(text, " , ").into_owned(),
        None => text.to_owned(),
    };
    let left = asking().replace_all(&rest, " , ").into_owned();
    // The values a task states are tried out, so they may stand anywhere.
    let left = if more.is_some() {
        left.replace('X', " ")
    } else {
        left
    };
    nothing_left(&left)
}

/// Whether the text asks for the candidate that works. Every sentence that
/// speaks of the candidates has to be understood to its last word, so a
/// predicate nobody thought of leaves the question open.
pub(super) fn wanted(header: &str) -> bool {
    let text = header.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut asked = false;
    for sentence in read::sentences(&text) {
        let said = plain(sentence);
        let speaks = said.ends_with('?')
            || re!(r"(?x)(?:^|[^,]\s)which\b | (?:^|[,:]\s+|\b(?:please|then|and|to|should|you)\s+)(?:pick|choose|select)\s+(?:the|a|an|one|which|only|from|between|among|G|[a-h])\b
                  | \b(?:G|gaps?|(?:the|a|this|each)\s+(?:blanks?|hole)|options?|candidates?|choices?|replacements?|one\s+of|only\s+one|exactly\s+one|the\s+one|(?:an?|one|some|each|every)\s+(?:expression|condition|body|patch|line|statement))\b
                  | \b(?:the|one|single|its|right|correct|wrong|which|what|with|bare|just)\s+letters?\b | \bletters?\s+(?:only|alone)\b")
                .is_match(&said);
        if !speaks {
            continue;
        }
        // A title or the requirement itself may stand before the question.
        let asks = re!(r"^.*[:,]\s+(?:then\s+|so\s+)?(which|what|pick|choose|select)\b")
            .captures(&said)
            .and_then(|c| c.get(1))
            .map_or(0, |m| m.start());
        let lead = &said[..asks];
        let known = covered(&said[asks..], None) && (asks == 0 || !turns(lead));
        if !known {
            return false;
        }
        // "My students must reject one. Which one?" leaves it to the words
        // before, which nobody has read.
        asked |= re!(r"(?x)\b(?:G|gap|blanks?|hole|placeholder|works?|working|correct|correctly|right|valid|proper|suitable|appropriate|needed|required|wanted|fits?|fills?|belongs?|completes?|finish(?:es)?
                  |should\s+(?:the|this)\s+function|(?:does|do|makes\s+it\s+do)\s+(?:exactly\s+|just\s+)?(?:that|this|so|it)|makes?\s+it\s+so|query\s+return
                  |(?:expression|condition|body|patch|statement|call|key)\s+is\s+it)\b")
            .is_match(&said);
    }
    asked
}

/// Whether the words before a question speak of the candidates themselves.
fn turns(lead: &str) -> bool {
    re!(r"\b(?:G|gap|blank|options?|candidates?|choices?|replacements?|letters?|ones?|two|three|four|five|all|every|each|not|never|except|but)\b|n't\b")
        .is_match(lead)
}

/// The header with the parameters of the one function as `a` and `b`, for
/// tasks that are known by their whole wording.
pub(super) fn renamed(header: &str, name: &str, params: &[&str]) -> String {
    let mut text = header.split_whitespace().collect::<Vec<_>>().join(" ");
    // A name written with its parameters, as in "near(a, b) takes", is a title.
    for call in calls(&text, &[name])
        .into_iter()
        .map(|(_, call)| call.to_owned())
        .filter(|call| {
            let inner = &call[name.len() + 1..call.len() - 1];
            inner.split(',').map(str::trim).eq(params.iter().copied())
        })
        .collect::<Vec<_>>()
    {
        text = text.replace(&call, "the function");
    }
    let said = plain(&text);
    re!(r"[a-z_][\w]*")
        .replace_all(&said, |c: &regex::Captures| {
            match params.iter().position(|p| p.eq_ignore_ascii_case(&c[0])) {
                Some(0) => "a".to_owned(),
                Some(_) => "b".to_owned(),
                None => c[0].to_owned(),
            }
        })
        .into_owned()
}
