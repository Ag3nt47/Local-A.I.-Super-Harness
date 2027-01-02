//! Split the words around a program into the story and the request, and
//! tell a description of the program from an instruction to change it.

/// The words around a program, by what each sentence does.
pub(super) struct Reading {
    /// Sentences that describe the program or its setting.
    pub(super) story: String,
    /// Sentences that ask something or say how to reply.
    pub(super) request: String,
    /// Short remarks after the first request, which could belong to it.
    pub(super) remarks: String,
}

/// Sentences end at a question mark, an exclamation mark, a semicolon or a
/// full stop that is followed by a space. An abbreviation ends none.
pub(super) fn sentences(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        if matches!(bytes[i], b'.' | b'?' | b'!' | b';') {
            let mut next = i + 1;
            while matches!(bytes.get(next), Some(b'"' | b'\'' | b')' | b'`')) {
                next += 1;
            }
            let gap = next;
            while bytes.get(next) == Some(&b' ') {
                next += 1;
            }
            let word = text[start..i]
                .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
                .next()
                .unwrap_or("");
            let short = bytes[i] == b'.'
                && matches!(
                    word.to_ascii_lowercase().as_str(),
                    "e.g" | "i.e" | "vs" | "etc" | "approx" | "resp" | "cf" | "e" | "g" | "i"
                );
            if next == bytes.len() || next > gap && !short {
                found.push(text[start..next].trim());
                start = next;
                i = next;
                continue;
            }
        }
        i += 1;
    }
    if start < bytes.len() {
        found.push(text[start..].trim());
    }
    found.retain(|s| !s.is_empty());
    found
}

/// Several questions in one sentence set the scene for a request that wants
/// the line the program prints. No single result answers them.
fn scene(sentence: &str) -> bool {
    let s = sentence.to_ascii_lowercase();
    let asks = re!(r"\b(?:how\s+\w+|what|which|who)\b")
        .find_iter(&s)
        .count();
    asks >= 2 && re!(r"\band\s+(?:how|what|which|who)\b").is_match(&s) && s.ends_with('?')
}

/// A sentence that asks the reader for something or says how to reply:
/// a question, an instruction, a stated need, or a note on the reply.
fn asking(sentence: &str) -> bool {
    let s = sentence.to_ascii_lowercase();
    s.trim_end_matches(['"', '\'', ')', ' ']).ends_with('?')
        || re!(r"(?x)
          ^[(\s]*(?:(?:python|py|js|javascript|node|sql|sqlite)\s*[\d.]*\s*:\s*)?(?:(?:please|now|then|so|and|ok|okay|also|finally|kindly|hey|hi|right|well|next|quick\s+one)[,:\s-]+)*
          (?:tell|give|write|show|reply|respond|answer|report|send|state|list|name|pick|choose|select|type|copy
            |provide|supply|enter|return|output|put|format|express|present|separate|work\s+(?:out|through)|go\s+through|figure\s+out
            |find|compute|calculate|read|follow|study|determine|evaluate|trace|run|execute|predict|identify|hand|quote|say
            |keep\s+(?:it|the|your|to|this|that|an?|any|only|just|out)|include|use|add|leave|omit|do\s+not|don't|no|only|just|digits|nothing|a\s+single|a\s+json|value\s+of|contents\s+of|stdout
            |(?:bare|raw|single|integer|array|output|result)\s+(?:only|alone|please|back|integer|number|line|value|string|text)
            |json|reproduce|submit|quote|deliver|set\s+(?:it|them|that|this|those|these)\s+(?:down|out)|the\s+answer|your|what|what's|whats|which|how|where|who|need|want|looking\s+for|can\s+you
            |could\s+you|would\s+you|will\s+you|care\s+to|all\s+i|that's\s+all|letter|exactly|verbatim)\b
        | \bnothing\s+(?:else|more|but|besides)\b | \b(?:one|single)\s+letter\b | \bjson\b
        | \b(?:integer|number|letter|line|array|object|json|output|string|text|digits)\s+(?:only|alone)\b
        | \b(?:only|just)\s+(?:the|that|those|a|an|one)\s
        | \b(?:i|we)\s+(?:(?:only|just|really|simply|also)\s+)?(?:need|want|require|am\s+after|would\s+like|am\s+looking)\b
        | \bi'd\s+like\b | \bi'm\s+(?:after|looking)\b | \bwhat\s+i\s+(?:need|want)\b
        | \b(?:tell|give|send|show|hand|get)\s+me\b | \byour\s+(?:whole\s+|entire\s+|full\s+)?(?:answer|reply|response)\b
        | \b(?:result|output|answer|reply|value|number|text)\s+(?:must|should|has\s+to|needs\s+to|is\s+to|ought\s+to)\b
        | \bis\s+all\s+i\s+(?:need|want)\b | \bthe\s+only\s+thing\s+i\s+(?:want|need)\b | \bthe\s+reply\s+i\b
        | \bplease\b | \bpls\b | \bthanks\b")
        .is_match(&s)
}

/// Sort the sentences of `prose` into story and request.
pub(super) fn split(prose: &str) -> Reading {
    let mut reading = Reading {
        story: String::new(),
        request: String::new(),
        remarks: String::new(),
    };
    let add = |part: &mut String, sentence: &str| {
        if !part.is_empty() {
            part.push(' ');
        }
        part.push_str(sentence);
    };
    let all = sentences(prose);
    let line = all.iter().any(|s| {
        !scene(s) && asking(s) && re!(r"(?i)\b(?:that|the|its|those)\s+(?:\w+\s+)?(?:line|output|text|figures|numbers)\b|\bas\s+printed\b").is_match(s)
    });
    for sentence in all {
        if asking(sentence) && !(line && scene(sentence)) {
            add(&mut reading.request, sentence);
            continue;
        }
        if !reading.request.is_empty() && sentence.split_whitespace().count() <= 10 {
            add(&mut reading.remarks, sentence);
        }
        add(&mut reading.story, sentence);
    }
    reading
}

/// Polite turns of phrase hold words such as "if" and "should" that set no
/// condition. They become the plain request they stand for.
pub(super) fn plainly(prose: &str) -> String {
    let prose =
        re!(r"(?i)\s+(?:in\s+your\s+(?:head|mind)|mentally|by\s+hand)\b").replace_all(prose, "");
    let prose =
        re!(r"(?i)\b(thanks|thank\s+you|cheers)\s+in\s+advance\b").replace_all(&prose, "$1");
    let prose = re!(r"(?i)\bafter\s+(?:(?:executing|running)\s+)?the\s+(?:last|final)\s+(?:line|statement)\b(?:\s+(?:runs|has\s+run|is\s+run))?").replace_all(&prose, "at the end");
    // What the asker is about to do, and what may be taken for granted.
    let prose = re!(r"(?i),?\s*\bbefore\s+(?:i|we|my|our)\b(?:\s+\w+){0,2}|\bassum\w+\s+(?:nothing\s+(?:else|fancy|special|more|unusual)|(?:plain\s+|standard\s+)?(?:python|node|sqlite)(?:\.js)?\s*[\d.]*)")
        .replace_all(&prose, "");
    let prose =
        re!(r"(^|[.?!:]\s+)[Nn]ame\s+(that|the|this|it)\b").replace_all(&prose, "${1}Give $2");
    let prose = re!(r"\b([Ww])/(o\b)?\s*").replace_all(&prose, |c: &regex::Captures| {
        if c.get(2).is_some() {
            "without "
        } else {
            "with "
        }
    });
    // "Format: the raw line", "Answer = that line".
    let prose = re!(r"(?i)(^|[.?!;(]\s*)(?:expected\s+)?(?:(?:reply|answer|response|output)(?:\s+(?:format|form))?|format|form)\s*[:=]\s*(\w)")
        .replace_all(&prose, "${1}Reply with $2");
    // Running the program is what every question is about.
    let prose = re!(r"(?xi),?\s*\b(?:if|when|once|after|as\s+soon\s+as)\s+(?:i|you|we|one|someone|somebody|he|she|they)\s+(?:actually\s+|just\s+)?
          (?:run|runs|execute|executes|launch|launches|start|starts|paste|pastes)\s+(?:this|it|that|(?:this|the|that|my|his|her)\s+(?:program|script|code|snippet|file|thing))
          (?:\s+(?:with|in|under|using|on|through)\s+(?:an?\s+|the\s+)?(?:python|node|sqlite)(?:\.?js)?\s*[\d.]*\w*)?")
        .replace_all(&prose, "");
    let prose = re!(r"(?i)\b(?:(?:please\s+)?(?:don't|do\s+not)\s+(?:bother\s+(?:to\s+explain|explaining)|explain(?:\s+(?:it|anything|why|yourself|your\s+\w+))?)|no\s+need\s+to\s+explain|without\s+explaining)\b,?")
        .replace_all(&prose, "no explanation,");
    let polite = re!(r"(?xi)
          ,?\s*\b(?:if\s+(?:you\s+(?:please|can|could|would|will|like|wish|don't\s+mind|do\s+not\s+mind|wouldn't\s+mind|would\s+be\s+so\s+(?:kind|good)|have\s+a\s+(?:moment|minute|second))
              |possible|i\s+may|that's\s+(?:ok|okay|alright|all\s+right|fine)|it's\s+(?:ok|okay|no\s+trouble|not\s+too\s+much\s+trouble)))\b(?P<comma>,)?
        | (?P<want>\b(?:i|we)(?:\s+(?:should|would)|'d)\s+(?:(?:really|very\s+much|just|only|simply|also|dearly)\s+)*(?:like|love|appreciate|prefer|be\s+(?:glad|grateful|happy|pleased)\s+(?:to\s+(?:have|see|know|get)|for|of)|want|need)\b)
        | (?P<tell>\b(?:(?:would|could|can|will)\s+you(?:\s+(?:please|kindly|just|simply|perhaps|be\s+so\s+(?:kind|good)\s+as\s+to))*
              |would\s+you\s+mind|do(?:\s+please)?)\s+
            (?P<verb>tell|telling|give|giving|send|sending|reply|write|writing|let|answer|show|showing|set|state|report|list|copy|work|print|put|type|return|post|say))\b");
    polite
        .replace_all(&prose, |c: &regex::Captures| {
            if c.name("want").is_some() {
                "I want".to_owned()
            } else if let Some(verb) = c.name("verb") {
                match verb.as_str().to_ascii_lowercase().as_str() {
                    "telling" => "tell",
                    "giving" => "give",
                    "sending" => "send",
                    "writing" => "write",
                    "showing" => "show",
                    plain => plain,
                }
                .to_owned()
            } else {
                String::new()
            }
        })
        .into_owned()
}

/// Asides on the reply form are not part of the question: how to write a
/// sign, what to leave out, in which order to list. An aside about
/// anything else stays, since it may change the question.
pub(super) fn without_notes(prose: &str) -> String {
    let notes = re!(r"(?x)
          \s*\((?i:keep|include|with|without|no|omit|drop)\b[^()]*
          \b(?i:sign|quotes?|quotation|brackets?|commas?|spaces?|minus|explanation|commentary|punctuation
            |units?|labels?|prefix|period|full\s+stop|backticks|markdown|formatting|whitespace|padding)\b[^()]*\)
        | ,?\s+(?i:including|with|keeping|and\s+keep|and\s+include)\s+(?i:a|the|its|any)\s+(?i:leading\s+)?
          (?i:minus\s+|negative\s+)?sign\b
          (?:\s+if\s+(?i:it\s+has\s+one|there\s+is\s+one|present|negative|needed|it\s+is\s+negative))?
        | [;,]\s*(?i:and\s+)?(?i:if|when|where|in\s+case)\s+[^;,().?!]{0,40},\s*(?i:please\s+)?
          (?i:keep|include|show|write|give|retain|leave|put|add)\s+[^;,().?!]{0,30}\bsign\b
        | [;,]\s*(?i:and\s+)?(?i:keep|include|show|retain|leave|put)\s+(?i:the|its|a|any)\s+(?i:leading\s+)?
          (?i:minus\s+|negative\s+)?sign(?:\s+(?i:if|when)\s+[^;,().?!]{0,40})?
        | ,?\s+(?i:and\s+|with\s+|but\s+)?(?i:without|with\s+no|no|leave\s+out|leaving\s+out|omit|omitting)\s+
          (?i:any\s+|the\s+|surrounding\s+|extra\s+|other\s+|additional\s+|further\s+)*
          (?i:quotes|quotation\s+marks|explanation|commentary|comments?|text|prose|words|code\s+fences?|backticks
            |markdown|formatting|preamble|labels?|remarks?|additions?|extras?|further\s+words)\b
          (?:(?:\s+(?i:are|is))?\s+(?i:wanted|needed|necessary|required|expected|desired))?(?:\s+(?i:before\s+or\s+after|around|surrounding|besides|beside)(?:\s+(?i:it|them|that))?)?
        | ,?\s+(?i:without|with\s+nothing)\s+(?i:anything\s+|any\s+|adding\s+(?:anything|any\s+\w+)\s*)?
          (?i:added|adding|else|more|further|extra|additional|besides|around\s+it|in\s+front(?:\s+of\s+it)?|before\s+or\s+after(?:\s+it)?|ado|commentary)\b
          (?:\s+(?i:to\s+it|around\s+it|ado|text|words))?
        | ,?\s+(?i:and\s+)?(?:(?i:nothing)\s+(?i:besides|beside|beyond\s+(?:it|that))|(?i:without)\s+(?i:an?|one)\s+(?i:word|line)\s+(?i:more|extra)
            |(?i:skip|spare\s+me)\s+(?i:the)\s+(?i:small\s+talk|chatter|prose|commentary|explanations?)|(?i:stop|leave\s+it)\s+(?i:there|at\s+that))\b
        | ,?\s+(?:(?i:in)\s+)?(?:(?i:the)\s+)?(?i:same)\s+(?i:order)\s+(?i:as)\s+(?:(?i:in|by)\s+)?(?i:the|this)\s+(?i:query|program|output|code|result)\b(?:\s+(?i:gives?|returns?|prints?|has|lists)(?:\s+(?i:them|it))?)?
        | ,?\s+(?i:first|top)\s+(?i:row|line|one)\s+first\b
        | ,?\s+(?i:and)\s+(?i:in)\s+(?i:what|which)\s+(?i:order)\b
        | (?:\s*[-,;:(]|[.!?])\s+(?i:(?:the\s+)?(?:upper\s+and\s+lower\s+case|lower\s+and\s+upper\s+case|case|capitals|spacing|punctuation)(?:\s+and\s+(?:case|spacing|punctuation|capitals))?\s+(?:matters?|counts?|(?:is|are)\s+important))\)?(?P<end>[.!]?)
        | ,?\s+(?i:from\s+)(?i:the\s+)?(?i:first|top)\s+(?i:row\s+|line\s+)?to\s+(?i:the\s+)?(?i:last|bottom)(?:\s+(?i:row|line|one))?\b
        | ,?\s+(?i:from\s+)?top\s+to\s+bottom\b
        | (?P<place>\b(?i:expression|array|value)\s+(?i:on|in|at|across|over|spanning)\s+(?i:the\s+|its\s+)?
          (?i:last|final|closing)\s+(?:(?i:two|three|four|few|\d+)\s+)?lines?\b)");
    notes
        .replace_all(prose, |c: &regex::Captures| {
            // The words that say where an expression sits stand for it.
            if c.name("place").is_some() {
                " last expression".to_owned()
            } else {
                c.name("end").map_or("", |m| m.as_str()).to_owned()
            }
        })
        .into_owned()
}

/// Whether `text` writes out an assignment the program does not make.
/// "It starts with n = 5" describes a program that says so. For any other
/// program it sets a condition.
fn reassigns(text: &str, code: &str) -> bool {
    let squeezed = code.split_whitespace().collect::<String>();
    re!(r"([A-Za-z_][\w.\[\]]*)\s=\s([^\s,;]+)")
        .captures_iter(text)
        .any(|c| {
            let value = c[2].trim_end_matches(['.', ',', ';', ':', ')', '?']);
            !squeezed.contains(&format!("{}={value}", &c[1]))
        })
}

/// Whether a sentence gives data other than what the program holds: a list
/// or a text it does not contain, or a number that goes with one of its
/// variables or with "the list".
fn contradicts(sentence: &str, code: &str) -> bool {
    let squeezed = code.split_whitespace().collect::<String>();
    // The arguments of a call that is asked about are no data of the program.
    let spoken = super::account::unlabelled(sentence);
    let spoken = re!(r"\b[A-Za-z_]\w*\([^()]*\)").replace_all(&spoken, " ");
    let lists = re!(r#"\[[^\[\]]*\]|\{[^{}]*:[^{}]*\}"#)
        .find_iter(&spoken)
        .any(|m| !squeezed.contains(&m.as_str().split_whitespace().collect::<String>()));
    let named = || {
        re!(r"(?i)\b(?:the|this|its|that)\s+(?:list|array|dict|dictionary|object|string|variable|value|constant|counter|input|parameter|argument|table|data|loop|range|limit)\b|\b(?:pass(?:es)?|passed|hands?|calls?|caller|rows?|read)\b.{0,12}\s-?\d")
            .is_match(sentence)
            || re!(r"[A-Za-z_][\w$]*").find_iter(sentence).any(|w| {
                !["a", "i", "I", "A"].contains(&w.as_str())
                    && !super::ENGLISH.contains(&w.as_str())
                    && crate::harness::pattern::Regex::new(&format!(r"\b{}\s*(?:=[^=]|\+=|-=|,.*=[^=]|\bin\b)", regex::escape(w.as_str())))
                        .is_ok_and(|r| r.is_match(code))
            })
    };
    let counted = re!(r"(\d)[,_](\d{3})\b").replace_all(&spoken, "$1$2");
    let fresh = re!(r"(?:^|[\s(])(-?\d+(?:\.\d+)?)\b")
        .captures_iter(&counted)
        .any(|c| {
            let given = c[1].trim_start_matches('-');
            // A count may start at 0 or 1 without saying so in the code.
            let end = c.get(0).map_or(0, |m| m.end());
            if matches!(given, "0" | "1")
                && re!(r"^\s+(?:to|through|up\s+to)\s").is_match(&counted[end..])
            {
                return false;
            }
            // "Numbered 1 to 500" is range(1, 501).
            let bound = given.parse::<u64>().map_or(String::new(), |n| {
                format!(r"|\brange\([^)]*\b{}\)", n.saturating_add(1))
            });
            !crate::harness::pattern::Regex::new(&format!(r"\b{}\b{bound}", regex::escape(given)))
                .is_ok_and(|r| r.is_match(code))
        });
    // "total was already ten"
    let valued = re!(r"\b([A-Za-z_$][\w$]*)\s+(?:is|was|equals|holds)\s+(?:already\s+|now\s+|really\s+)?(?:zero|one|two|three|four|five|six|seven|eight|nine|ten|empty)\b")
        .captures_iter(sentence)
        .any(|c| {
            crate::harness::pattern::Regex::new(&format!(r"\b{}\s*=[^=]", regex::escape(&c[1])))
                .is_ok_and(|r| r.is_match(code))
        });
    let quoted = re!(r#""([^"\s]+)""#)
        .captures_iter(&spoken)
        .any(|c| !code.contains(c[1].trim_end_matches(['.', ',', '?', '!'])));
    lists || valued || quoted || fresh && named()
        // Words that speak of the program as other than it stands.
        || re!(r"(?i)\b(?:(?:is|are|was|were|has|have)\s+gone|typo|patched|taken\s+out|i\s+meant|(?:stops?|breaks?|halts?|starts?\s+out)\s+(?:at|after|before|on|as)\s+[\d']|skips?\s+the|rather\s+than|joins?\s+the|let\s+(?:the|\w+\s+(?:return|be|have|start|equal)))").is_match(sentence)
}

/// Whether the program has one loop that counts `n` rounds, so that
/// "after n rounds" says when the whole program is done.
fn rounds(n: &str, code: &str) -> bool {
    let Ok(n) = n.parse::<u64>() else {
        return false;
    };
    let counted = [
        format!(r"range\(\s*{n}\s*\)"),
        format!(r"range\(\s*0\s*,\s*{n}\s*\)"),
        format!(r"range\(\s*1\s*,\s*{}\s*\)", n + 1),
        format!(r"=\s*0\s*;[^;]*<\s*{n}\s*;"),
        format!(r"=\s*1\s*;[^;]*<=\s*{n}\s*;"),
    ];
    let loops = re!(r"\b(?:for|while)\b").find_iter(code).count();
    loops >= 1
        && re!(r"(?m)^(?:for|while)\b").find_iter(code).count() == 1
        && counted
            .iter()
            .filter_map(|p| crate::harness::pattern::Regex::new(p).ok())
            .any(|p| p.is_match(code))
}

/// An instruction to the reader to alter the program or its input, as
/// opposed to a recipe that tells what the program does.
fn edits(sentence: &str, code: &str) -> bool {
    let s = sentence.to_ascii_lowercase();
    let lead = re!(
        r"^[(\s]*(?:(?:now|then|first|next|finally|also|but|and|so|please)[,\s]+)*([a-z']+)(?:[^a-z'(]|$)"
    );
    let Some(verb) = lead.captures(&s).and_then(|c| c.get(1)) else {
        return false;
    };
    // Words that point at a part of the program, or at a second run.
    let about_code = || {
        re!(r"(?x)\b(?:line\s+\d+|argument|parameter|variable|condition|input|operator|literal|constant
            |comment|assignment|default|initial\s+value|instead|twice|again|rather\s+than|this\s+time
            |(?:the|each|every|a)\s+(?:line|statement|call|loop))\b | \s=\s | `")
        .is_match(&s)
            || re!(r"\bthe\s+\d+\b|\b[a-z_]\w*\(").is_match(&s)
            || binds(sentence, code)
    };
    match verb.as_str() {
        "remove" | "delete" | "comment" | "change" | "replace" | "swap" | "insert" | "edit"
        | "modify" | "alter" | "rewrite" | "rename" | "uncomment" | "drop" | "skip" | "call"
        | "pass" | "feed" => true,
        "run" | "execute" => {
            re!(r"\b(?:twice|again|instead|times|with|using|on\s+(?:an?|the)\s+input)\b")
                .is_match(&s)
        }
        "set" | "let" | "take" | "consider" | "say" | "use" | "treat" | "stop" | "add" | "put"
        | "make" | "apply" | "start" | "begin" | "initialise" | "initialize" | "double"
        | "halve" | "reverse" | "sort" | "increase" | "decrease" | "move" => about_code(),
        _ => false,
    }
}

/// Whether a sentence gives a variable of the program a value: "set n
/// to 7", "let limit be 12", "start total at 100".
fn binds(sentence: &str, code: &str) -> bool {
    re!(r"(?i)^[(\s]*(?:(?:now|then|first|next|finally|also|but|and|so|please)[,\s]+)*[a-z]+\s+(?:the\s+)?(?:(?:variable|value\s+of|constant|parameter|argument)\s+)?`?([A-Za-z_$][\w$]*)`?\s+(?:to|be|equal|equals|as|at|with|from|by|=)\s")
        .captures(sentence)
        .is_some_and(|c| {
            let name = regex::escape(&c[1]);
            crate::harness::pattern::Regex::new(&format!(r"(?m)(?:^|[^\w$.]){name}\s*(?:[-+*/%|&^]|//|<<|>>)?=[^=]|[(,]\s*{name}\s*[,)=]"))
                .is_ok_and(|p| p.is_match(code))
        })
}

/// A story that sets a condition for the run or edits the program. The
/// code as shown would then answer a different question.
pub(super) fn staged(story: &str, code: &str) -> bool {
    sentences(story).into_iter().any(|sentence| {
        let s = sentence.to_ascii_lowercase();
        edits(sentence, code)
            || reassigns(sentence, code)
            || contradicts(sentence, code)
            // "Each number is doubled first."
            || re!(r"(?i)\b(?:is|are|gets?|be)\s+\w+ed\s+(?:first|beforehand)\b").is_match(sentence)
            || re!(r"(?x)
              \b(?:suppose|supposing|assume|assuming|imagine|imagining|pretend|pretending|hypothetical\w*
                |what\s+if|were\s+to|had\s+been)\b
            | ^[(\s]*(?:but\s+|and\s+|now\s+|so\s+)?(?:if|unless)\b
            | \b(?:if|unless)\b[^.?!]*\b(?:would|were|could|had)\b
            | \b(?:would|could)\b[^.?!]*\b(?:if|unless)\b
            | \b(?:with|after|once|if|when|having|had|been|now)\b[^.?!]{0,60}
              \b(?:removed|deleted|commented\s+out|changed|replaced|edited|modified|altered|swapped|dropped
                |inserted|renamed|skipped)\b
            | \b(?:line|statement|call|print|loop|argument|code|program|script|function|snippet)\b[^.?!]{0,40}
              \b(?:removed|deleted|commented|edited|modified|altered)\b
            | \b(?:modified|edited|altered|changed|updated|new)\s+(?:version|code|program|script|function|snippet)\b
            | \b(?:instead|rather\s+than)\b[^.?!]*\b(?:line|statement|call|loop|argument|code|program|script|function|snippet)\b
            | \b(?:line|statement|call|loop|argument|code|program|script|function|snippet)\b[^.?!]*\b(?:instead|rather\s+than)\b")
            .is_match(&s)
    })
}

/// A question about a run that differs from the code as shown.
pub(super) fn conditional(f: &str, code: &str) -> bool {
    [
        " if ",
        "unless ",
        "suppose",
        "assum",
        "imagin",
        "instead",
        "rather than",
        "before ",
        "skip ",
        "without ",
        "first line",
        " were ",
        "had been",
        "at the point",
        "at that point",
        "partway",
        "midway",
        "halfway",
        "initially",
        "originally",
        "at the start",
        "at the beginning",
        "to begin with",
    ]
    .iter()
    .any(|v| f.contains(v))
        || f.starts_with("if ")
        || reassigns(f, code)
        || sentences(f).into_iter().any(|s| edits(s, code))
        // "Your reply should be an array" is about the reply. "What should
        // it print" may be about a repair.
        || re!(r"(\w+)\s+should\b|^should\b").captures_iter(f).any(|c| {
            !matches!(c.get(1).map(|m| m.as_str()), Some("answer" | "reply" | "response" | "else"))
        })
        // Another input than the one the program uses, or an edited program.
        || re!(r"(?x)\b(?:when|once|if)\s+(?:it\s+is\s+|it's\s+)?(?:called|given|passed|invoked|fed|applied|run\s+(?:with|on))\b
            | \b(?:for|with|on|given)\s+(?:an?\s+|the\s+)?(?:input|argument|parameter)s?\b
            | \b(?:replac\w+|chang\w+|remov\w+|delet\w+|swapp\w+|modif\w+|alter\w+|edit\w+|comment\w*\s+out
                |set\s+to|twice|again)\b")
        .is_match(f)
        // "when n is 7", but not "when it is run".
        || re!(r"\b(?:when|while|where|with|given)\s+`?([\w.\[\]]+)`?\s+(?:is|are|equals?|being|as|=)\s")
            .captures_iter(f)
            .any(|c| {
                !matches!(
                    &c[1],
                    "it" | "this" | "that" | "everything" | "all" | "there" | "execution" | "one"
                )
            })
        || re!(r"\b(?:i|we)\s+would\s+(?:like|love|want|appreciate|prefer)\b|\bi'd\s+like\b|\bwould\s+you\b")
            .replace_all(f, "")
            .contains("would ")
            && [
                " for ", " with ", " given ", " when ", " after ", "chang", "remov", "replac",
            ]
            .iter()
            .any(|v| f.contains(v))
}

/// A reply that is something worked out from the result: a part of it, a
/// count, another notation, or a judgement about it.
pub(super) fn derived(f: &str, code: &str) -> bool {
    re!(r"(?x)
          \b(?:first|last|second|third|middle|final|top|bottom)\s+(?:\w+\s+)?
          (?:number|integer|digit|character|letter|word|element|item|entry|row|token|part|half
            |two|three|four|five|column|one)s?\b
        | \b(?:first|second|third|middle|initial|starting|original|smallest|largest|biggest|highest|lowest
            |maximum|minimum|average|median|previous|missing)\s+(?:\w+\s+)?(?:value|key|entry|result|name)s?\b
        | \b(?:sum|total|product|average|mean|count|length|number|maximum|minimum|largest|smallest
            |biggest|type)\s+of\s+(?:the\s+|all\s+)?
          (?:printed|output|logged|returned|resulting|values|numbers|integers|digits|lines|rows|items
            |elements|characters|letters|words)
        | \bhow\s+many\s+(?:lines|rows|records|results|columns|entries|numbers|integers|items|elements
            |values|characters|times)\b
        | \bhow\s+(?:long|often|much)\b | \blength\b | \bline\s+\d+\b | \btype\s+of\b
        | \b(?:first|second|third|last|next|each|every)\s+time\b
        | \b(?:printed|logged|shown|comes?|appears?|output|returned)\s+(?:first|last|next)\b
        | \b(?:sorted|in\s+reverse|reversed|rounded|round\s+(?:it|them|to)|upper\s?case|lower\s?case
            |capitali[sz]ed|truncat\w+|decimal\s+places?|percentage|in\s+hex|in\s+binary|yes\s+or\s+no
            |one\s+per\s+line|separate\s+lines|each\s+on|newline|whether|why)\b")
    .is_match(f)
        // A point part of the way through the run, unless the program's
        // one loop counts exactly that many rounds.
        || re!(r"(?x)\b(?:after|at|during|in|on|by|until|through)\s+(?:the\s+|just\s+|only\s+)?
          (first|second|third|1st|2nd|3rd|next|previous|initial|single|one|two|three|four|five|\d+)\s+
          (?:loops?|iterations?|pass|passes|calls?|steps?|rounds?|swaps?|assignments?|appends?|push|pushes)\b")
            .captures_iter(f)
            .any(|c| !(c[0].starts_with("after") && rounds(&c[1], code)))
        || sentences(f).into_iter().any(|sentence| {
            // A yes-or-no question, unless it only asks politely.
            let mut words = sentence.split_whitespace();
            match (words.next(), words.next()) {
                (Some("can" | "could" | "will" | "would"), Some("you")) => false,
                // "Do not add anything" is an instruction.
                (Some("do"), Some("not" | "give" | "keep" | "leave" | "include")) => false,
                (Some(first), _) => matches!(
                    first,
                    "is" | "are" | "does" | "do" | "did" | "can" | "could" | "will" | "has"
                        | "have" | "was" | "were"
                ),
                _ => false,
            }
        })
}
