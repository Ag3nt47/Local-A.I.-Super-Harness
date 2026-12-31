//! Reads which form of reply a question asks for. Only sentences that speak
//! of the reply count: "Reply with ...", "Give only ...", "Digits only." A
//! sentence that describes the data or a program names shapes as well, and
//! taking it for an instruction is the usual way to be wrong. So whatever is
//! unclear has no form.
use super::Form;

/// What one sentence says of the reply.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Said {
    Form(Form),
    /// Several values, or one with an alternative, on one line.
    Joined,
    /// "Send the array only": the JSON named before it, or one line.
    Back,
    /// Something that a short reply would spoil: code, prose, a table.
    Free,
}

impl Said {
    fn is_json(&self) -> bool {
        matches!(self, Self::Form(form) if form.is_json())
    }
}

/// The form a question names. `None` when unsure or when it names two.
pub fn read(task: &str) -> Option<Form> {
    let sentences = sentences(task);
    let lower: Vec<_> = sentences.iter().map(|s| s.to_ascii_lowercase()).collect();
    if lower
        .iter()
        .any(|s| wants_reasons(s) || wants_code(s) || holds_material(s))
    {
        return None;
    }
    let rounded = lower.iter().any(|s| speaks_of_decimals(s));
    let labels = labels(task);
    // What the sentences that surely ask agree on, and the last of the rest.
    let mut firm: Option<(Said, bool)> = None;
    let mut loose = None;
    for (sentence, lower) in sentences.iter().zip(&lower) {
        let Some(asked) = request(sentence, lower) else {
            continue;
        };
        let Some(said) = said(&asked, &labels, rounded) else {
            continue;
        };
        if asked.sure || asked.alone {
            firm = Some(match firm {
                Some(before) => agreed(before, (said, asked.sure))?,
                None => (said, asked.sure),
            });
        } else {
            // "I only need the first rows. Return them as a JSON array."
            if said.is_json()
                && matches!(
                    firm,
                    Some((Said::Joined | Said::Back | Said::Form(Form::Line), false))
                )
            {
                firm = None;
            }
            loose = Some(said);
        }
    }
    let curious = lower
        .iter()
        .any(|s| re!(r"\A(?:and |but |so )?why\b").is_match(s));
    let said = match firm {
        Some((Said::Back, _)) => loose.filter(Said::is_json).unwrap_or(Said::Joined),
        Some((said, _)) => said,
        None if curious => return None,
        None => loose?,
    };
    match said {
        Said::Form(form) => Some(form),
        Said::Joined | Said::Back => Some(Form::Line),
        Said::Free => None,
    }
}

/// Two instructions in one question, each with whether it names the reply
/// outright: the closer one, when both can hold.
fn agreed(one: (Said, bool), two: (Said, bool)) -> Option<(Said, bool)> {
    use Form::{Array, Decimal, Integer, Json, Line, Number, Object};
    let sure = one.1 || two.1;
    if one.0 == two.0 {
        return Some((one.0, sure));
    }
    let pair = |a: &(Said, bool), b: &(Said, bool)| match (&a.0, &b.0) {
        (Said::Form(Line) | Said::Back, _)
        | (Said::Form(Json), Said::Form(Array | Object))
        | (Said::Form(Number), Said::Form(Integer | Decimal(_))) => Some(b.0.clone()),
        (Said::Joined, Said::Form(form)) if !form.is_json() => Some(Said::Joined),
        // "Write dates as YYYY-MM-DD only. Reply with a JSON array.": the
        // first speaks of a part.
        (_, Said::Form(form)) if !a.1 && b.1 && form.is_json() && !a.0.is_json() => {
            (a.0 != Said::Free).then(|| b.0.clone())
        }
        _ => None,
    };
    let said = pair(&one, &two).or_else(|| pair(&two, &one))?;
    Some((said, sure))
}

/// The sentences of the question without its code, tables, option lists and
/// quoted speech.
fn sentences(task: &str) -> Vec<String> {
    let mut passages: Vec<String> = Vec::new();
    let mut open = false;
    let mut fence = false;
    for line in task.lines() {
        let text = line.trim();
        if text.starts_with("```") || text.starts_with("~~~") {
            fence = !fence;
            open = false;
            continue;
        }
        if fence || text.is_empty() || is_data(line) {
            open = false;
            continue;
        }
        // A sentence may be wrapped over several lines.
        match passages.last_mut() {
            Some(last)
                if open
                    && !last.ends_with(['.', '?', '!', ':', ';'])
                    && (last.len() > 60 || text.starts_with(|c: char| c.is_ascii_lowercase())) =>
            {
                last.push(' ');
                last.push_str(text);
            }
            _ => passages.push(text.to_owned()),
        }
        open = true;
    }
    let mut out = Vec::new();
    for passage in passages {
        let plain = passage
            .replace(['\u{2018}', '\u{2019}'], "'")
            .replace(['\u{201c}', '\u{201d}'], "\"")
            .replace(['\u{2013}', '\u{2014}'], "-");
        let plain = re!(r#""[^"\s]+(?:\s+[^"\s]+){3,}""#).replace_all(&plain, "\"...\"");
        let mut from = 0;
        for end in re!(r#"[.?!]["')]*\s+|;\s+"#).find_iter(&plain) {
            let next = plain[end.end()..].chars().next();
            let short = re!(r"\b(?:e\.g|i\.e|vs|approx)\.\s\z").is_match(&plain[from..end.end()]);
            let goes_on = !end.as_str().starts_with(';') && next.is_some_and(|c| c.is_lowercase());
            if !short && !goes_on {
                out.push(plain[from..end.end()].trim().to_owned());
                from = end.end();
            }
        }
        if !plain[from..].trim().is_empty() {
            out.push(plain[from..].trim().to_owned());
        }
    }
    out
}

/// A line of a program, a table or a list of options.
fn is_data(line: &str) -> bool {
    if re!(r"\A(?:\t| {2,})").is_match(line)
        || re!(r"\A\s*\(?[A-H]\s?[).:](?:\s|\z)").is_match(line)
    {
        return true;
    }
    let line = line.trim();
    if line.starts_with('|')
        || line.matches(" | ").count() > 1
        || re!(r"\A[^\s,]+(?:,[^\s,]+){2,}\z").is_match(line)
    {
        return true;
    }
    let code = re!(
        r"\A(?:#|//|--|/\*|\d+\s?\||>>>|\$ |@\w|",
        r"(?:SELECT|FROM|LEFT|JOIN|WHERE|GROUP BY|ORDER BY|HAVING|WITH|UNION|INSERT|CREATE|VALUES)\b|",
        r"(?:def|class|import|const|let|var|function|async|elif|try|except|fn|public|private)\b[^.]*[:;({=]|",
        r"(?:return|for|if|while|print|else)\b.*[:;)\]}]\z)|",
        r"[;{}]\z|\w\([^()]*\)\z|\A[\w.\[\]]+\s*(?:[-+*/|&]?=)\s*\S|=>|\):\z"
    );
    code.is_match(line) && !re!(r"(?i)\b(?:reply|answer|respond|json)\b").is_match(line)
}

/// The options that stand on lines of their own, each with its text.
pub(super) fn options(task: &str) -> Vec<(char, String)> {
    re!(r"(?m)^[ \t]*(?:[-*] )?\(?([A-H])[ ]?[).:](?:[ \t]+(.*))?$")
        .captures_iter(task)
        .filter_map(|c| {
            let text = c.get(2).map_or("", |m| m.as_str().trim());
            Some((c[1].chars().next()?, text.to_owned()))
        })
        .collect()
}

/// The labels of an option list: consecutive letters from A.
fn labels(task: &str) -> Vec<char> {
    let run = |found: Vec<char>| {
        let from_a = found.iter().zip('A'..).all(|(have, want)| *have == want);
        (found.len() > 1 && from_a).then_some(found)
    };
    let inline = re!(r"\(([A-H])\)").captures_iter(task);
    run(options(task).into_iter().map(|(label, _)| label).collect())
        .or_else(|| run(inline.filter_map(|c| c[1].chars().next()).collect()))
        .unwrap_or_default()
}

/// The question wants to know why, or wants to see the way to the answer.
fn wants_reasons(sentence: &str) -> bool {
    if !re!(r"expla|\bwhy\b|step|show|justif|reason|describe|walk me").is_match(sentence) {
        return false;
    }
    let left = re!(
        r"\b(?:no|not|without|never|don't|skip|omit|nor|needn't)\b(?:[ ,/]+(?:\w+)){0,3}?[ ,/]+",
        r"(?:expla\w+|reason\w*|steps?|working|work|justif\w+)|\bexplain nothing\b"
    )
    .replace_all(sentence, "");
    re!(
        r"\bexplain\b|\b(?:an?|your|the|brief|short|with|and) explanation|\bjustify\b|\byour reasoning\b|",
        r"\bstep[- ]by[- ]step\b|\bshow (?:me )?(?:your|the|all|each|every) (?:work\w*|reasoning|steps?)\b|",
        r"\band (?:say |tell me )?why\b|\A(?:please )?describe\b|\bwalk me through\b"
    )
    .is_match(&left)
}

/// The question asks for a program. What follows then says what the program
/// has to return, not how to reply.
fn wants_code(sentence: &str) -> bool {
    let order = re!(
        r"(?:\A|[,;:(]\s*|- |\b(?:please|just|then|and|now|can you|could you|would you|will you|help me|",
        r"(?:how|want|need|trying|like|have|you) to|(?:do|can|would|should|could) (?:i|you|we)|i'm|i am|we're|we are)\s+)",
        r"(?:(implement(?:ing)?|code up)\b|(?:write|writing|build|building|create|creating|design|designing|develop|developing|code|coding|make|making|",
        r"generate|add|adding|extend|refactor|rewrite|port|finish|complete|provide)\b|(?:i|we) (?:need|want)\b|(?:set up|(?:give|show|send) me (?:an?|some))\b)"
    );
    let thing = re!(
        r"\A(?: (?:me|us|up|out))*(?: (?:an?|the|some|this|that|my|our|one|two|three|\d+))?",
        r"((?: [\w.+#/-]+){0,4}?) (?:code|functions?|methods?|scripts?|programs?|class(?:es)?|modules?|librar(?:y|ies)|",
        r"endpoints?|handlers?|apis?|servers?|web services?|apps?|applications?|websites?|",
        r"quer(?:y|ies)|regex(?:es)?|parsers?|tools?|cli|bots?|plugins?|macros?|algorithms?|decorators?|",
        r"(?:unit|integration|regression) tests?|one-liners?|(?:express|flask|http|web|api|rest) routes?|migrations?|schemas?|subroutines?)",
        r"(?:\s*\z|\s*[.,:;?!(`]|\s+(?:\w+\(|(?:that|which|to|in|for|from|of|on|with|using|and|called|named|where|so|over|against|as)\b))"
    );
    // "Write the output of the program" asks for something else.
    let inner = re!(r"\b(?:of|from|in|by|for|to|that|which|on|with)\b");
    macro_rules! language {
        () => {
            r"(?:python|javascript|typescript|java|kotlin|swift|ruby|rust|go|golang|php|perl|bash|sql|haskell|scala|lua|c|c\+\+|c#)"
        };
    }
    // "A haiku generator in JavaScript", "how to parse dates in Go".
    let written = re!(
        r"\A(?: (?:me|us|up))* (?:an?|some|two|three) [^,;:]*\b(?:in|using|with) ",
        language!(),
        r"(?:\s*\z|\s*[.,:;?!(])"
    );
    let how = re!(
        r"\bhow (?:to|do i|can i|do you|would you|would i)\b.*\b(?:in|using|with) ",
        language!(),
        r"(?:\s*\z|\s*[.,:;?!(])"
    );
    // A bare title, and what a service does rather than a reply.
    let title = re!(
        r"\A(?:an? )?",
        language!(),
        r" (?:function|method|script|program|class|one-liner|snippet)s? (?:to|that|which|for)\b|",
        r"\b(?:on|upon|for every|for each|for all) (?:errors?|failures?|success|routes?|requests?|endpoints?)\b"
    );
    if how.is_match(sentence) || title.is_match(sentence) {
        return true;
    }
    order.captures_iter(sentence).any(|found| {
        let end = found.get(0).map_or(0, |m| m.end());
        found.get(1).is_some()
            || written.is_match(&sentence[end..])
            || thing
                .captures(&sentence[end..])
                .is_some_and(|object| !inner.is_match(&object[1]))
    })
}

/// The question hands over a text to work on: "Rewrite this: ...". Whatever
/// that text asks for is not meant for the reply.
fn holds_material(sentence: &str) -> bool {
    re!(
        r"\A(?:please |can you |could you )*(?:rewrite|rephrase|reword|paraphrase|translate|proofread|",
        r"polish|summari[sz]e|shorten)\b[^:]*:(?:\s|\z)"
    )
    .is_match(sentence)
}

fn speaks_of_decimals(sentence: &str) -> bool {
    let text = re!(r"\bdecimal (?:digits?|integers?|notation)\b").replace_all(sentence, "");
    re!(
        r"\bdecimals?\b|\bround(?:ed|ing)? (?:to|your|the|it|off|up|down)\b|",
        r"\bnearest (?:cent|penny|tenth|hundredth)|\bcents?\b"
    )
    .is_match(&text)
}

/// The part of a sentence that says how to reply.
struct Request<'a> {
    /// As written, from the word that asks.
    text: &'a str,
    /// The same in lower case.
    lower: String,
    /// It names the reply outright: "Reply with ...".
    sure: bool,
    /// It says that nothing else is wanted, or limits something: "only".
    alone: bool,
    /// It rules out all other text: "nothing else".
    closed: bool,
    /// The whole sentence in lower case.
    sentence: &'a str,
    /// It holds in one case only: "If nobody won, ...".
    partly: bool,
}

fn request<'a>(sentence: &'a str, lower: &'a str) -> Option<Request<'a>> {
    let closed = re!(
        r"\b(?:one word|one line|(?:nothing|not anything) (?:else|more|other)|",
        r"as your (?:whole|entire|full|complete) (?:answer|reply)|",
        r"(?:no|without) (?:\w+ )?(?:explanations?|explaining|commentary|comments?|words|prose|text)|",
        r"and nothing (?:besides|except) (?:it|that|this)|(?:do not|don't) (?:explain|add))\b"
    )
    .is_match(lower);
    let alone = closed
        || re!(
            r"\b(?:only|just|alone|solely|exactly (?:that|the|as)|by itself|on its own|enough|",
            r"(?:reply|answer|respond) with (?:an? )?(?:one|single)|nothing (?:but|besides|except)|",
            r"(?:no|without) (?:\w+ )?(?:other|extra|further|additional|surrounding))\b"
        )
        .is_match(lower);
    let partly = re!(r"\A(?:if|when|unless|otherwise|but if|and if)\b").is_match(lower);
    let (from, sure) = asks(lower, alone)?;
    // "As a JSON array, give ..." names the form before it asks.
    let back = lower[..from].contains("json") && points_back(&lower[from..]);
    let from = if back || re!(r"\A(?:as|in|using|with)\b").is_match(lower) {
        0
    } else {
        from
    };
    Some(Request {
        text: &sentence[from..],
        lower: lower[from..].to_owned(),
        sure,
        alone,
        closed,
        sentence: lower,
        partly,
    })
}

/// "Reply with that object only."
fn points_back(text: &str) -> bool {
    re!(r"\b(?:the|that|this) (?:array|object|list)\b").is_match(text)
}

/// Where a sentence begins to ask for the reply, and whether it names the
/// reply outright.
fn asks(lower: &str, alone: bool) -> Option<(usize, bool)> {
    let reply = re!(
        r"(?:\A|[,;:(]\s*|- |\b(?:please|just|only|and|then|to|you|should|must|can|could|now|simply|finally|kindly|otherwise)\s+)",
        r"((?:reply|answer|respond)\b(?: \w+)?(?: only| just)?(?: with| as| in| using| by|:| only| yes| no| true|\s+[a-h]\b))"
    );
    let about = re!(
        r"\b(?:your|the) (?:\w+ )?(?:reply|answer|response) (?:should|must|is to|has to|needs to|may|can)\b"
    );
    // "He will only give it to her" tells a story.
    let told_of = |m: &regex::Match| {
        re!(
            r"\b(?:he|she|it|they|we|i|who|which|that)(?: \w+)? (?:only|just|simply|finally|now) \z"
        )
        .is_match(&lower[..m.start()])
    };
    if let Some(m) = reply
        .captures(lower)
        .and_then(|c| c.get(1))
        .filter(|m| !told_of(m))
        .or_else(|| about.find(lower))
    {
        return Some((m.start(), true));
    }
    let order = re!(
        r"(?:\A|[,;:(]\s*|- |\b(?:please|just|only|and|then|now|simply|finally|kindly|can you|could you)\s+)",
        r"((?:give|write|return|send|report|state|tell|list|express|provide|output|print|enter|name|quote|",
        r"show|supply|submit|copy|produce|format|present|set out|use|say|type|spell|convert|turn|put|hand)\b)"
    );
    let ordered = order.captures(lower).and_then(|c| c.get(1));
    if let Some(m) = ordered.filter(|m| !told_of(m)) {
        return Some((m.start(), false));
    }
    let wish = re!(
        r"\bi(?:'d| would)? (?:only |just |really )?(?:want|need|like)\b|",
        r"\A.*\b(?:is|are) (?:enough|all i (?:need|want))\b|\A.*\bwill do\b|",
        r"\A.*\bis (?:the only|the reply|the answer|what)\b.*\bi(?:'m| am| want| need)\b"
    );
    if lower.ends_with('?') {
        return None;
    }
    if let Some(m) = wish.find(lower) {
        return Some((m.start(), false));
    }
    // "Digits only." or "JSON array, please."
    let start = re!(
        r"\A(?:(?:wanted|expected|output|answer|reply|result|format)\s*:\s*)?(?:and |so |then )?(?:please,? )?(?:just|only|nothing but|the|its|an?|one|two|three|four|five|six|",
        r"seven|eight|nine|ten|\d+|json|digits?|decimal|integers?|numbers?|letters?|yes or no|yes/no|hh:mm|",
        r"yyyy-mm-dd|as|in|valid|plain|compact|bare|whole|final|single)\b"
    );
    let told = re!(
        r"\b(?:is|are|was|were|be|been|has|have|had|can|cannot|could|will|would|may|might|must|should|need|needs|",
        r"do|does|did|gets?|goes|go|costs?|takes?|runs?|holds?|makes?|works?|counts?|moves?|starts?|ends?|uses?|",
        r"wants?|contains?|says?|gives?|returns?|prints?|pays?|\w{3,}ed)\b"
    );
    let told = |text: &str| {
        told.is_match(
            &re!(r"\([^()]*\)|\b(?:separated|joined|rounded|reduced|sorted|ordered|printed)\b")
                .replace_all(text, ""),
        )
    };
    // "JSON array of three: ..." goes on to say what the three are.
    let shape =
        re!(r"\A(?:\w+: )?(?:an? |one )?json (?:array|list|object)(?: of\b| with\b| \[| \(|,|\.)")
            .is_match(lower);
    let words = lower.split_whitespace().count();
    let named = alone
        || lower.contains("please")
        || shape
        || re!(r"\A(?:as|in)\b|\bas (?:an?|one) json\b").is_match(lower);
    let data = lower.ends_with(':') && !alone;
    let short = shape || words <= 18 && !told(lower);
    (start.is_match(lower) && short && named && !data).then_some((0, false))
}

/// The form that one request names.
fn said(asked: &Request, labels: &[char], rounded: bool) -> Option<Said> {
    let lower = re!(r#"\byes"? ?(?:or|/) ?"?no\b"#).replace_all(&asked.lower, "yesno");
    let text =
        re!(r"\bnothing (?:but|except(?: for)?|besides|other than)\b").replace_all(&lower, "only");
    // The data may be JSON, or stand in a table, whatever the reply is.
    let text = re!(
        r"\b(?:this|following|given|attached|input|above|that) (?:json|csv|xml|yaml|html|markdown|table)\b|",
        r"\b(?:json|csv|xml|yaml|html|table) (?:below|above|document|file|input|data|shown|response|record|payload|log|keys?|fields?|path)\b|",
        r"\b(?:in|from|of|under|by) the (?:json|csv|xml|yaml|html|table)\b"
    )
    .replace_all(&text, "data");
    let kept_quotes = text.contains("quot")
        && !re!(r"\b(?:no|without|not|omit|drop)\b[^.;]*\bquot").is_match(&text);
    let stated =
        text.contains("json") && !re!(r"\b(?:no|not|without) (?:\w+ )?json\b").is_match(&text);
    let whole = text.clone();
    // What must not be in the reply is not its form: "no units, words or signs".
    let text = re!(
        r"[,(]?\s*(?:\b(?:and|but|or|with|say|write|add|put|there should be) )*",
        r"\b(?:no|without|nothing|not|don't|never|omit|leave out|drop|skip)\b[^,.;:()]*",
        r"(?:,? (?:and |or |nor )*(?:no |any )?(?:extra |other |currency |percent )?",
        r"(?:units?|words?|texts?|symbols?|signs?|punctuation|spaces?|commas?|labels?|names?|quotes?|explanations?|prose))*"
    )
    .replace_all(&text, " ");
    let text = text.as_ref();
    if kept_quotes || is_layout(text) {
        return Some(Said::Free);
    }
    if stated {
        return Some(json(&whole));
    }
    if is_free(text) {
        return Some(Said::Free);
    }
    if asked.alone && points_back(text) {
        return Some(Said::Back);
    }
    let named = named_letters(asked.text);
    if let Some(set) = named {
        let from_a = set.iter().zip('A'..).all(|(have, want)| *have == want);
        return Some(Said::Form(if from_a {
            Form::Letter(set)
        } else {
            Form::Line
        }));
    }
    let single = !re!(
        r"\b(?:then|followed by|separated|slash|commas?|spaces?|hyphens?|colons?|semicolons?|pairs?|both|",
        r"all|every|each|several|as well as|plus|times|dates|range|start and end|integers|numbers|figures|",
        r"values|results|counts|totals|amounts|letters|names|weekday|names? and)\b|\band (?:then )?(?:the|its|their|a|an|how|which|what)\b"
    )
    .is_match(text);
    let other = asked.partly || re!(r"\bor\b").is_match(text);
    let one = |form: Form| {
        Some(if single && !other {
            Said::Form(form)
        } else {
            Said::Joined
        })
    };
    if text.contains("yesno") {
        return Some(if single && !asked.partly {
            Said::Form(Form::YesNo)
        } else {
            Said::Joined
        });
    }
    if labels.len() > 1 && re!(r"\b(?:letter|label)\b").is_match(text) {
        return one(Form::Letter(labels.to_vec()));
    }
    if let Some(form) = placeholder(text) {
        return match form {
            Some(form) => one(form),
            None => Some(Said::Joined),
        };
    }
    if re!(r"\bfraction\b|\ba/b\b").is_match(text) {
        let plain = !re!(r"\b(?:mixed|decimals?|percent\w*)\b").is_match(text);
        return if plain {
            one(Form::Fraction)
        } else {
            Some(Said::Joined)
        };
    }
    if let Some(form) = number(text, rounded, asked.sure || asked.alone) {
        return one(form);
    }
    let laid_out = re!(
        r"\b(?:separated by|slash|between (?:them|each)|in the (?:form|format|style)|like this)\b|\bas \w+/\w+"
    );
    if !single && laid_out.is_match(text) || laid_out.is_match(text) && asked.sure {
        return Some(Said::Joined);
    }
    if asked.alone && takes_object(text) && (asked.sure || asked.closed || is_short(asked.sentence))
    {
        return Some(if single && !other {
            Said::Form(Form::Line)
        } else {
            Said::Joined
        });
    }
    None
}

/// "A, B or C" as the replies to choose from.
fn named_letters(text: &str) -> Option<Vec<char>> {
    let found = re!(r"\b([A-H](?:, ?[A-H])*,? or [A-H])\b").captures(text)?;
    let letters = re!(r"\b[A-H]\b").find_iter(found.get(1)?.as_str());
    Some(letters.filter_map(|m| m.as_str().chars().next()).collect())
}

/// Layouts other than JSON and one line.
fn is_layout(text: &str) -> bool {
    re!(
        r"\b(?:csv|xml|yaml|toml|html|markdown|latex|bullets?|bulleted|jsonl)\b|",
        r"\b(?:as|in) (?:an? )?(?:\w+ )?table\b|\ba (?:\w+ )?table\b|\b(?:one|each) per line\b|\bown line\b"
    )
    .is_match(text)
}

/// Prose and code, which no short reminder fits.
fn is_free(text: &str) -> bool {
    re!(
        r"\b(?:paragraphs?|sentences|essays?|poems?|haikus?|stor(?:y|ies)|summary|gist|overview|steps|lines|tone|detail|briefly|",
        r"ideas?|tips?|facts?|advice|suggestions?|examples? of|body|outline|code only)\b|\Awrite (?:me )?an? (?:\w+ )*?(?:function|program|script|query|class|test|message|email|letter to)\b|",
        r"\bin (?:plain |simple )?(?:english|french|german|spanish|italian|dutch|portuguese)\b|",
        r"\b(?:the|a|an|your|only|just|with|one) (?:(?:corrected|fixed|full|complete|completed|final|updated|revised|new|",
        r"rewritten|working|finished|short|modified|improved|whole|entire|python|javascript|sql|rust) )*",
        r"(?:code|file|function|query|statement|script|program|class|patch|diff|regex|snippet|email|message|translation)",
        r"(?: only| alone| itself| please|,? and\b|[.,:;!]|\s*\z)"
    )
    .is_match(text)
}

fn json(text: &str) -> Said {
    let two = re!(
        r"\bexamples? of (?:an? )?(?:\w+ )?json\b|\bjson (?:arrays|lists|objects|lines|values|strings|numbers)\b|\bjson or\b|\bor (?:as |in |a )?(?:\w+ )?json\b|\bnot json\b"
    );
    if two.is_match(text) {
        return Said::Free;
    }
    let shape = re!(
        r"\bjson[ -](array|list|object|dictionary|dict|map|mapping)\b|",
        r"\b(array|list|object|dictionary|dict|map|mapping) (?:in|as) (?:\w+ )?json\b|",
        r"\bjson\b[ ,(]*(?:as |just |only )*(?:an?|the) (array|list|object|dictionary|dict|map|mapping)\b"
    );
    let named = shape
        .captures(text)
        .and_then(|c| c.get(1).or(c.get(2)).or(c.get(3)))
        .map(|m| m.as_str());
    Said::Form(match named {
        Some("array" | "list") => Form::Array,
        Some(_) => Form::Object,
        None => Form::Json,
    })
}

/// A clock time or a date in letters. The inner `None` is one that is only a
/// part of the reply, or that is written in a way of its own.
fn placeholder(text: &str) -> Option<Option<Form>> {
    let spots: Vec<_> =
        re!(r"\b(?:hh?:mm(?::ss)?|mm:ss|yyyy[-/.]mm[-/.]dd|dd[-/.]mm[-/.]yyyy|mm/dd/yyyy)\b")
            .find_iter(text)
            .collect();
    let first = spots.first()?;
    let form = match first.as_str() {
        "hh:mm" => Form::Clock,
        "hh:mm:ss" => Form::ClockSeconds,
        "yyyy-mm-dd" => Form::Date,
        _ => return Some(None),
    };
    let before = &text[..first.start()];
    let after = &text[first.end()..];
    let joined = spots.len() > 1
        || re!(r"[^\s\x22'`(:,]\z").is_match(before)
        || re!(r"\A(?:[-/_+|<\[]|[\x22'`]?\s?[$<#\d]|\s?[ap]\.?m\b)").is_match(after)
        // "as DAY HH:MM": a word that the sentence does not need.
        || !re!(
            r"(?:\A|[:,(]|\b(?:as|in|using|use|only|just|format|form|the|like|written|a|with|style|pattern|by|of|24-hour|",
            r"clock|time|date|hours?|say|write|answer|reply|respond|please|is|be|and|json|iso|exactly|alone|notation))[\s\x22'`(]*\z"
        )
        .is_match(before);
    Some((!joined).then_some(form))
}

/// A single number, or `None` when the request names none.
/// `limited`: the request surely speaks of the reply, which "I need a number
/// of ideas" does not.
fn number(text: &str, rounded: bool, limited: bool) -> Option<Form> {
    let count = re!(
        r"\b(no|zero|one|two|three|four|[0-4]) (?:decimals?|decimal places?|decimal digits?|digits? after the (?:decimal )?(?:point|decimal))\b"
    );
    if let Some(found) = count.captures(text) {
        let loose = re!(r"\b(?:up to|at most|at least|or fewer|or more)\b").is_match(text);
        return Some(match &found[1] {
            _ if loose => Form::Number,
            "one" | "1" => Form::Decimal(1),
            "two" | "2" => Form::Decimal(2),
            "three" | "3" => Form::Decimal(3),
            "four" | "4" => Form::Decimal(4),
            _ => Form::Number,
        });
    }
    // A number that carries a sign or a unit is a line of text.
    if re!(r"\b(?:units?|(?:dollar|currency|percent|euro|pound|plus) (?:sign|symbol)|hex\w*|binary|octal|roman|words?|prefix)\b|[$%\u{20ac}\u{a3}]")
        .is_match(text)
    {
        return None;
    }
    if re!(r"\b(?:integer|whole[- ]number|digits?|in whole \w+)\b").is_match(text) {
        let plain = !rounded && !speaks_of_decimals(text);
        return Some(if plain { Form::Integer } else { Form::Number });
    }
    // "Give only the total", but not "the name of the total's owner".
    let named = re!(
        r"\A(?:\w+[ :]+)??(?:(?:only|just|with|as|me|back|by|please|want|need|like|'d|the|that|this|its|an?|one|single|",
        r"plain|bare|final|resulting|missing|correct|numeric|grand|overall|exact|in|is|be|must|should|your|answer|reply) )*",
        r"(?:number|(?:\w+ )?(?:figure|total|amount|count|percentage))\b"
    );
    (limited && named.is_match(text)).then_some(Form::Number)
}

/// The request keeps the reply to one short thing. In "a recipe that uses
/// only eggs" the word belongs to the subject, and "just the basics" is a
/// long reply all the same.
fn is_short(lower: &str) -> bool {
    macro_rules! thing {
        () => {
            concat!(
                r"(?:(?:the|that|this|its|his|her|their|an?|one|your) (?:[\w'/-]+ ){0,2}?)?",
                r"(?:(?:sur)?name|word|line|value|answer|result|output|number|code|key|letter|label|title|id|identifier|",
                r"city|town|village|country|colou?r|price|cost|amount|total|sum|time|hour|minute|date|day|weekday|month|",
                r"year|age|winner|item|option|choice|string|character|symbol|expression|type|size|unit|status|position|",
                r"maximum|minimum|average|difference|rank|score|path|url|address|field|column|row|version|command|initial|abbreviation)s?"
            )
        };
    }
    macro_rules! verb {
        () => {
            concat!(
                r"(?:give|write|return|send|report|state|tell|list|provide|output|print|enter|name|quote|show|",
                r"supply|submit|copy|say|type|spell|put)(?: (?:me|us|back|down|out))*"
            )
        };
    }
    let before = re!(
        r"(?:\A|[,;:(]\s*|- |\b(?:please|and|then|i|i'd|like|want|need|you|know|",
        verb!(),
        r")\s+)(?:only|just|solely)\s+(?:(?:need|want|like|to|know|",
        verb!(),
        r")\s+)*",
        thing!(),
        r"(?:\s*[.,;:!)]|\s*\z|\s+(?:of|and|or|in|as|that|which|who|with|without|please|for|from|by|on|at|you|it|after|before|no)\b)"
    );
    let after = re!(
        r"(?:\A|\b",
        verb!(),
        r"\s+)",
        thing!(),
        r"\b[^.;:]*\b(?:only|alone|by itself|on its own|is enough|will do|all i (?:need|want))(?:,? (?:please|thanks))?(?:\s*[.,;:!)]|\s*\z)"
    );
    // "Return just the corrected line", "Say only left, right or neither".
    let told = re!(
        r"(?:\A|[,;:(]\s*|- |\b(?:please|and|then|you)\s+)",
        verb!(),
        r"\s+(?:only|just|solely)\s+(?:(?:the|that|its|this|those|his|her|their)\b|\w+(?:, \w+)*,? or \w+\b)"
    );
    let vague = re!(
        r"\b(?:few|several|some|couple|handful|basics|highlights|essentials|fundamentals|the (?:best|top|main|most)|",
        r"(?:important|interesting|general|broad|rough|key) \w+s)\b"
    );
    !vague.is_match(lower)
        && (before.is_match(lower) || after.is_match(lower) || told.is_match(lower))
}

/// The request names the thing to reply with: "just the colour". "Only
/// answer when you are sure" does not.
fn takes_object(text: &str) -> bool {
    !re!(r"\A(?:use|format|put|turn|convert)\b|\b(?:only (?:reply|answer|respond) (?:if|when|once|after)\b)").is_match(text)
        && re!(r"\b(?:the|that|this|those|these|its|his|her|their|it|them|one|an?|single|final|with|as|or)\b").is_match(text)
}
