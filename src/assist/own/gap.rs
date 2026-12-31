//! A program with a gap and lettered options. The results that the question
//! states rule some options out before the model picks a letter.
use super::super::{form::Form, Ask, Outcome, Text};
use super::edit::enclosed;
use crate::harness::{
    programs::Held,
    vm::{together, Language, Output, EXACT},
};

/// The most options and the most examples that are tried.
const MOST: usize = 8;

/// `None` when the examples do not separate the options.
pub(super) fn offer(task: &str, held: &Held, letters: &[char], form: &Form) -> Option<Ask> {
    let listed = |label: char| letters.iter().any(|l| l.eq_ignore_ascii_case(&label));
    if held.options.len() < 2 || !held.options.iter().all(|(label, _)| listed(*label)) {
        return None;
    }
    let left = fitting(held)?;
    let form = form.clone();
    Some(Ask {
        lane: "gap",
        text: Text::Whole(format!("{task}{}", suffix(&left)?)),
        stop: &[],
        tokens: None,
        finish: Box::new(move |reply| {
            let letter = (!reply.cut).then(|| form.bare(reply.text)).flatten();
            chosen(letter, &left)
        }),
    })
}

/// What goes below the question.
fn suffix(left: &[char]) -> Option<String> {
    let (last, others) = left.split_last()?;
    let said = if others.is_empty() {
        format!("Only {last} gives")
    } else {
        let others = others.iter().map(char::to_string).collect::<Vec<_>>();
        format!("Of the options only {} and {last} give", others.join(", "))
    };
    Some(format!(
        "\n\n\n{said} the results stated in the question. Reply with one letter only."
    ))
}

/// The outcome for the letter that the model picked.
fn chosen(letter: Option<String>, left: &[char]) -> Outcome {
    match (letter, left) {
        (Some(letter), [one]) if letter.eq_ignore_ascii_case(&one.to_string()) => {
            Outcome::Computed(letter)
        }
        (Some(letter), _) => Outcome::Shaped(letter),
        (None, _) => Outcome::Kept,
    }
}

/// The options that meet every stated example or stopped without a verdict.
/// `None` unless one of them met the examples and another option did not.
fn fitting(held: &Held) -> Option<Vec<char>> {
    let language = match held.lang {
        "python" => Language::Python,
        "javascript" => Language::JavaScript,
        _ => return None,
    };
    let examples = examples(&held.prose, &held.code);
    if examples.is_empty() || held.options.len() > MOST {
        return None;
    }
    let check = verdict(held.lang, &examples);
    let mode = match held.lang {
        "python" => Output::Value as i32 | EXACT,
        _ => 0,
    };
    let jobs = held
        .options
        .iter()
        .map(|(_, option)| {
            let option = option.trim().trim_end_matches(';');
            let ticked = option.strip_prefix('`').and_then(|o| o.strip_suffix('`'));
            let option = ticked.filter(|o| !o.contains('`')).unwrap_or(option);
            let program = held.code.replace("___", option);
            (language, format!("{program}\n{check}"), mode)
        })
        .collect::<Vec<_>>();
    // Two at a time, and no more once two of them gave no verdict: such
    // options all stay in, so little could be said for the time they take.
    let mut said = Vec::with_capacity(jobs.len());
    for pair in jobs.chunks(2) {
        said.extend(together(pair)?);
        if said.iter().filter(|s| s.is_none()).count() > 1 {
            return None;
        }
    }
    let met = |said: &Option<String>, word: &str| {
        said.as_ref().is_some_and(|s| s.trim_matches('"') == word)
    };
    if !said.iter().any(|s| met(s, "yes")) || !said.iter().any(|s| met(s, "no")) {
        return None;
    }
    let left = held.options.iter().zip(&said);
    Some(
        left.filter(|(_, said)| !met(said, "no"))
            .map(|((label, _), _)| *label)
            .collect(),
    )
}

/// The lines below a program that say `yes` or `no` to all examples. An
/// error that plain data causes is a `no`; any other error is no verdict,
/// because the sandbox may lack something that the language has.
fn verdict(lang: &str, examples: &[(String, String)]) -> String {
    let python = lang == "python";
    let tests = examples
        .iter()
        .map(|(call, value)| match value.split_once('.') {
            // A stated decimal may be rounded.
            Some((_, places)) if value.parse::<f64>().is_ok() => {
                let abs = if python { "abs" } else { "Math.abs" };
                format!("{abs}({call} - ({value})) <= 0.50001e-{}", places.len())
            }
            _ if python => format!("{call} == {value}"),
            _ => format!("__sbSame({call}, {value})"),
        })
        .collect::<Vec<_>>();
    if python {
        return format!(
            "def __sb_fits():\n    try:\n        return 'yes' if {} else 'no'\n    except (KeyError, IndexError, ZeroDivisionError, ValueError, OverflowError):\n        return 'no'\n__sb_fits()",
            tests.join(" and ")
        );
    }
    format!(
        ";const __sbSame = (a, b) => Object.is(a, b) || a === b || !!a && !!b && typeof a === 'object' && typeof b === 'object' && Array.isArray(a) === Array.isArray(b) && a.length === b.length && Object.keys(a).length === Object.keys(b).length && Object.keys(b).every(k => k in a && __sbSame(a[k], b[k]));\n(() => {{ try {{ return {} ? 'yes' : 'no'; }} catch (e) {{ if (e instanceof RangeError || /^cannot read property/.test(e.message)) return 'no'; throw e; }} }})()",
        tests.join(" && ")
    )
}

/// The calls of the program's own functions whose results the question
/// states, with those results. None at all when the words leave a doubt
/// whether one of the results is the wanted one.
fn examples(prose: &str, code: &str) -> Vec<(String, String)> {
    let defined = re!(
        r"(?m)^(?:async\s+)?(?:def|function)\s+([A-Za-z_$][\w$]*)\s*\(|^(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:function\b|\([^)]*\)\s*=>|[A-Za-z_$][\w$]*\s*=>)|^([A-Za-z_]\w*)\s*=\s*lambda\b"
    )
    .captures_iter(code)
    .filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3)))
    .map(|name| name.as_str())
    .collect::<Vec<_>>();
    let mut found = Vec::<(&str, &str)>::new();
    // The words, with a mark where an example stood.
    let (mut words, mut told) = (String::new(), 0);
    for c in re!(r"([A-Za-z_$][\w$]*)\(").captures_iter(prose) {
        let Some(name) = c.get(1).filter(|name| name.start() >= told) else {
            continue;
        };
        // A call inside a longer expression has no result of its own here.
        let before = &prose[..name.start()];
        let inner = re!(r"[\w$.\])]$|[\w$]\($|[-+*/%=<>\[,{]\s*$").is_match(before);
        if inner || !defined.contains(&name.as_str()) {
            continue;
        }
        let Some((length, _)) = enclosed(&prose[name.end()..]) else {
            continue;
        };
        let end = name.end() + length;
        let Some((from, value)) = result(&prose[end..]) else {
            continue;
        };
        if literal(&prose[name.end()..end]) && literal(value) {
            found.push((&prose[name.start()..end], value));
            words.push_str(&prose[told..name.start()]);
            words.push(MARK);
            told = end + from + value.len();
        }
    }
    words.push_str(&prose[told..]);
    let agree = |(call, value): &(&str, &str)| {
        let mut same = found.iter().filter(|(other, _)| other == call);
        same.all(|(_, other)| other == value)
    };
    if !wanted(&words) || !found.iter().all(agree) {
        return Vec::new();
    }
    found
        .into_iter()
        .take(MOST)
        .map(|(call, value)| (call.to_owned(), value.to_owned()))
        .collect()
}

/// Stands for an example in the words around it.
const MARK: char = '\u{1}';

/// Whether the words say that the results are the ones wanted, and ask for an
/// option that gives them.
fn wanted(words: &str) -> bool {
    // How to reply says nothing about the results.
    let words = re!(
        r"(?ix)\b(?:do\s+not|don't|without|no|not)\s+(?:any\s+|an?\s+|further\s+)*(?:expla\w+|describ\w+|comment\w*|reason\w*|words?\b|prose\b|punctuation\b|quot\w+|brackets?\b|code\b|(?:other|extra|more)\s+(?:text|words?)\b)
            | \b(?:nothing|anything)\s+(?:else|more)\b"
    )
    .replace_all(words, " ");
    // Something is wrong, or another result is the right one.
    let doubted = re!(
        r#"(?ix)\b(?:mistak\w*|bugs?|buggy|wrong\w*|incorrect\w*|erroneous\w*|faulty|broken|flawed|claim\w*|alleg\w*
              |current|currently|previous|previously|formerly|instead|unfortunately
              |at\s+the\s+moment|right\s+now|no\s+longer|used\s+to|all\s+but\s+one)\b
            | \b(?:that|this|it|which)\s*(?:is|was|'s)\s+(?:false|untrue|the\s+problem)\b
            | \bnot\s+[`]?[\[({"'\d-]
            | \b(?:should|must|ought|supposed|expected|has|have|needs?)\s+(?:to\s+)?(?:have\s+)?
              (?:be|been|give|given|return|returned|yield|produce|equal)\s+[`]?(?:[\[({"'\d-]|(?:true|false|none|null)\b)
            | \b(?:correct|right|expected|wanted|desired|proper)\s+(?:\w+\s+)?(?:is\s+|would\s+be\s+)?[`]?[\[({"'\d-]"#
    );
    // The options that fit are not the ones asked for.
    let request = re!(
        r"(?i)\b(?:which|what|pick|choose|select|find|name|identify|mark|one\s+of|options?|choices?|candidates?|letter)\b"
    );
    let against = re!(
        r"(?ix)\b(?:not|never|no|cannot|neither|nor|none|fail\w*|breaks?|violat\w*|contradict\w*|conflict\w*|except\w*|exclud\w*
              |rul\w+\s+out|invalid\w*|unlike|different\w*|differs?|other\s+than|opposite|else|least|worst|disagree\w*|mismatch\w*)\b | n't\b"
    );
    !doubted.is_match(&words)
        && re!(r"[.?!](?:\s+|$)|\n").split(&words).all(|sentence| {
            !(request.is_match(sentence) && against.is_match(sentence))
                && (!sentence.contains(MARK) || presented(sentence))
        })
}

/// Whether a sentence states its examples without a condition, a contrast or
/// somebody else's word for it.
fn presented(sentence: &str) -> bool {
    let bound = re!(
        r"(?ix)\b(?:if|when\w*|unless|until|but|although|though|however|with|using|under|before|after|would|could|might|may|suppose\w*|assum\w*
            |says?|said|thinks?|thought|believes?|reports?|reported|attempt|draft|version|colleague|yet)\b
            | (?-i:\b(?i:option|choice|answer|candidate|letter)\s+\(?[A-Z]\b)"
    );
    // The words between the last pause and an example.
    let pause = re!(
        r"(?i)[,;:]|\b(?:so\s+that|such\s+that|given\s+that|note\s+that|so|and|where|which|makes?|making)\b"
    );
    let plain = re!(
        r"(?ix)^(?:for|examples?|instance|e|g|eg|note|see|here|so|thus|hence|then|therefore|also|and|the|an?|its?|this|that
            |calls?|calling|functions?|expressions?|results?|outputs?|values?|of|we|you|i|want|need|expect|know|must|have|has|to|get
            |while|whereas|both|all|like|check|checks|tests?|cases?|ensures?|as|because|since|given|such|in|particular|first|second|last|example|gives?)$"
    );
    let mut parts = sentence.split(MARK).collect::<Vec<_>>();
    // What follows the last example leads to nothing.
    parts.pop();
    !bound.is_match(sentence)
        && parts.iter().all(|lead| {
            let lead = pause
                .find_iter(lead)
                .last()
                .map_or(*lead, |m| &lead[m.end()..]);
            lead.split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .all(|word| plain.is_match(word))
        })
}

/// The value that the words after a call state, and where it starts.
fn result(after: &str) -> Option<(usize, &str)> {
    let said = re!(r"(?x)^`?\s*
        (?: (?:(?:should|must|will|has\s+to|needs\s+to|ought\s+to)\s+)?
            (?:be|is|returns?|gives?|equals?|yields?|produces?|evaluates?\s+to)
            (?:\s+(?:the\s+)?(?:list|array|string|text|number|value))?\s
          | ->|=>|={1,3} )\s*`?")
    .find(after)?;
    let rest = &after[said.end()..];
    let end = if rest.starts_with(['[', '(', '{']) {
        enclosed(rest)?.0
    } else {
        re!(r#"^(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|(?:True|False|None|true|false|null|undefined)\b)"#)
            .find(rest)?
            .end()
    };
    // Words that go on could turn the value into part of a longer one.
    re!(r"^`?(?:\s*$|[.,;)!?]+(?:\s|$)|\s+(?:and|but|while|whereas|since|because)\b|\s+\()")
        .is_match(&rest[end..])
        .then(|| (said.end(), &rest[..end]))
}

/// Whether a text holds nothing but written values.
fn literal(text: &str) -> bool {
    let bare = re!(r#""(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'"#).replace_all(text, "0");
    re!(r"^(?:[\s\[\](){},:.+-]|\d[\w.]*|(?:True|False|None|true|false|null|undefined)\b|[A-Za-z_]\w*\s*[:=])*$")
        .is_match(&bare)
}

#[cfg(test)]
#[path = "gap/tests.rs"]
mod tests;
