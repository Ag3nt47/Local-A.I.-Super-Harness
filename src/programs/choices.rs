//! Check proposed replacements against the stated behavior. Each candidate
//! executes in its own guest memory, at the same time as the others. A trap
//! or an inconclusive result is not a vote for another candidate. No
//! generated program is executed on the host.
use super::*;
use vm::{Language, Output};

#[path = "settle.rs"]
mod settle;

/// Errors that plain data produces. A candidate that raises one on a stated
/// example does not meet it.
const DATA_ERRORS: &str = "(KeyError, IndexError, ZeroDivisionError, ValueError, OverflowError)";

/// A program for one candidate and the output that accepts or rejects it.
struct Check {
    lang: Language,
    source: String,
    mode: i32,
    verdict: Verdict,
}

/// Whether a candidate's output meets the check, if the output decides it.
type Verdict = Box<dyn Fn(&str) -> Option<bool>>;

fn option() -> &'static crate::harness::pattern::Regex {
    re!(r"(?m)^(?:\(([A-Za-z0-9])\)|([A-Za-z0-9])[.):])[ \t]+([^\r\n]+)$")
}

pub(super) fn select(lang: &str, header: &str, code: &str) -> Option<String> {
    let h = header.to_ascii_lowercase();
    // The reply is the letter of a candidate, so the question must ask for one.
    let last = code.lines().last()?.trim_start_matches('(');
    let asked = if last.starts_with(|c: char| c.is_ascii_digit()) {
        re!(r"\bnumber\b|\bdigit\b|\b[1-4],?\s+(?:or\s+)?[2-5]\b").is_match(&h)
    } else {
        re!(r"\bletters?\b|\b[a-d],?\s+(?:or\s+)?[b-e]\b").is_match(&h)
    };
    if !asked {
        return None;
    }
    let matcher = option();
    let first = matcher.find(code)?.start();
    let template = code[..first].trim_end();
    // A heading over the candidates is no code.
    let heading = re!(r"(?i)\n\s*(?:the\s+)?(?:options|choices|candidates|answers)\s*:?$");
    let template = &template[..heading.find(template).map_or(template.len(), |m| m.start())];
    let suffix = &code[first..];
    let mut seen = BTreeSet::new();
    let mut labels = Vec::new();
    let mut options = Vec::new();
    let mut cursor = 0;
    for c in matcher.captures_iter(suffix) {
        let span = c.get(0)?;
        let label = c.get(1).or(c.get(2))?.as_str();
        let option = c.get(3)?.as_str().trim().trim_end_matches(';').trim_end();
        if !suffix[cursor..span.start()].trim().is_empty()
            || !seen.insert(label)
            || seen.len() > 8
            || option.is_empty()
            || option.len() > 240
            || option.contains("___")
            || option.contains(';')
        {
            return None;
        }
        cursor = span.end();
        options.push(option);
        labels.push(label);
    }
    if !suffix[cursor..].trim().is_empty() || seen.len() < 2 {
        return None;
    }
    // Candidates may be written as code between backticks.
    if let Some(bare) = options.iter().map(|o| unticked(o)).collect() {
        options = bare;
    }
    // One kind of check judges every candidate. A known family has its own
    // generated cases. Otherwise the examples the question states decide.
    let family = options
        .iter()
        .map(|option| match lang {
            "python" => python(&h, template, option),
            "javascript" => js(&h, template, option),
            "sqlite" => anti_join(&h, template, option),
            _ => None,
        })
        .collect::<Option<Vec<_>>>();
    let stated = family.is_none();
    if stated && !pick::wanted(header) {
        return None;
    }
    let mut open = None;
    let checks = match family {
        Some(checks) => checks,
        None => {
            let examples = examples(lang, header, template)?;
            let integral = lang == "python" && integers_only(&h);
            let checks = options
                .iter()
                .map(|option| {
                    // A candidate that breaks a stated limit fails outright.
                    if integral && floating(option) || unusable(lang, template, option) {
                        check_python("False".into())
                    } else {
                        by_example(lang, &examples, template, option)
                    }
                })
                .collect::<Option<Vec<_>>>()?;
            open = Some(examples);
            checks
        }
    };
    let mut met = verdicts(checks)?;
    if let (Some(Examples::Values(values)), "python") = (&open, lang) {
        // One that stopped may have combined types that Python does not.
        let silent = (0..met.len())
            .filter(|i| met[*i].is_none())
            .collect::<Vec<_>>();
        if !silent.is_empty() {
            let probes = silent
                .iter()
                .map(|i| mistyped(values, template, options[*i]));
            for (i, wrong) in silent.iter().zip(verdicts(probes.collect())?) {
                met[*i] = wrong.filter(|w| *w).map(|_| false);
            }
        }
    }
    // Every candidate must reach a verdict before any of them is trusted.
    let met = met.into_iter().collect::<Option<Vec<_>>>()?;
    let mut valid = (0..labels.len()).filter(|i| met[*i]).collect::<Vec<_>>();
    // Several candidates can meet the examples. The words may still tell
    // them apart.
    if let (Some(examples), true) = (&open, valid.len() > 1 && !h.contains("json")) {
        let left = valid.iter().map(|i| options[*i]).collect::<Vec<_>>();
        valid = vec![valid[settle::decide(lang, header, examples, template, &left)?]];
    }
    let mut valid = valid.into_iter().map(|i| labels[i]).collect::<Vec<_>>();
    if valid.is_empty() {
        return None;
    }
    if h.contains("json array") && h.contains("letters") {
        if h.contains("alphabetical") {
            valid.sort_unstable();
        }
        return serde_json::to_string(&valid).ok();
    }
    if valid.len() != 1 || h.contains("json") {
        return None;
    }
    // Stated examples single out a candidate only when the others fail them.
    if stated && !re!(r"(?x)\b(?:which|what|pick|choose|select|identify|name\s+it|(?:only|exactly|just)\s+one|one\s+of
          |fill|complete|blank|gap|hole|missing|replaces?|(?:correct|right)\s+(?:letter|option|choice|answer))\b").is_match(&h) {
        return None;
    }
    // A question after the candidate that does not work.
    if stated && re!(r"(?x)\b(?:which|what|one|options?|choices?|candidates?|letter|expressions?|replacements?)\b[^.?!:]{0,60}
          (?:\b(?:not|wrong\w*|incorrect\w*|fail\w*|break\w*|broken|bug\w*|invalid|faulty|worst|odd)\b|n't\b)
        | \b(?:which|what)\s+(?:is\s+)?(?:the\s+)?(?:option|choice|candidate|letter|one|slowest|fastest)\b[^.?!:]{0,30}\b(?:never|option|caus\w+)\b
        | \ball\s+but\s+one\b | \bexcept(?:ion)?\b | \bodd\s+one\s+out\b | \bletter\s+(?:after|before|next)\b").is_match(&h) {
        return None;
    }
    Some(valid[0].into())
}

/// Run the checks side by side. `None` for one that decides nothing.
fn verdicts(mut checks: Vec<Check>) -> Option<Vec<Option<bool>>> {
    let jobs = checks
        .iter_mut()
        .map(|c| (c.lang, std::mem::take(&mut c.source), c.mode))
        .collect::<Vec<_>>();
    let outputs = vm::together(&jobs)?;
    let judged = checks.iter().zip(outputs);
    Some(
        judged
            .map(|(check, output)| (check.verdict)(&output?))
            .collect(),
    )
}

/// Whether a candidate cannot work in any implementation of its language:
/// it reads a name nothing defines, puts an SQL clause where none may be,
/// or sorts by true and false.
fn unusable(lang: &str, template: &str, option: &str) -> bool {
    if lang == "sqlite" {
        let patched = template.replace("___", option);
        return re!(r"(?i)\bNATURAL\s[^;()]*?\bJOIN\s+\w+(?:\s+(?:AS\s+)?\w+)?\s+(?:ON|USING)\b")
            .is_match(&patched)
            // An aggregate has no place in WHERE, nor WHERE after GROUP BY.
            || re!(r"(?i)\bWHERE\s+(?:COUNT|SUM|AVG|TOTAL)\s*\(").is_match(&patched)
            || re!(r"(?i)\bGROUP\s+BY\s+[\w.,\s]*\bWHERE\b").is_match(&patched);
    }
    if lang == "javascript"
        && re!(r"\.sort\(\s*\(\s*\w+\s*,\s*\w+\s*\)\s*=>\s*___").is_match(template)
        && re!(r"^[^?:&|]*[^=<>?:&|][<>]=?[^=<>?:&|][^?:&|]*$").is_match(option)
    {
        return true;
    }
    // Text in quotes is no name, and neither is an attribute or a letter
    // of a pattern between slashes.
    if option.contains(['`', '{'])
        || lang == "javascript" && option.contains('/')
        || re!(r#"\b[fF]['"]"#).is_match(option)
    {
        return false;
    }
    let bare = re!(r#"'(?:[^'\\]|\\.)*'|"(?:[^"\\]|\\.)*"|\.\s*[A-Za-z_$][\w$]*"#)
        .replace_all(option, " ");
    let known = |name: &str| {
        // Bound by the candidate itself, or anywhere in the program.
        let used = crate::harness::pattern::Regex::new(&format!(r"\b{}\b", regex::escape(name)));
        used.is_ok_and(|r| r.is_match(template) || r.find_iter(&bare).count() > 1)
            || ["if", "in", "is", "or", "do", "of", "as"].contains(&name)
    };
    // Only a name of a letter or two, such as a loop index the program does
    // not have. A longer one could be a function that is missing here.
    re!(r"\b[A-Za-z_][\w$]*")
        .find_iter(&bare)
        .any(|name| name.len() <= 2 && !known(name.as_str()))
}

/// Stop a loop that no longer gets anywhere. The stated examples are small,
/// so a candidate that goes round thousands of times never ends.
fn bounded(lang: &str, program: &str) -> String {
    if !re!(r"\bwhile\b").is_match(program) || re!(r"\d{4}").is_match(program) {
        return program.to_owned();
    }
    if lang != "python" {
        let counted =
            re!(r"(?m)^(\s*while\s*\(.*\)\s*\{)[ \t]*$").replace_all(program, "$1 __sbTick();");
        return format!("let __sbTicks = 0;\nconst __sbTick = () => {{ if (++__sbTicks > 3000) throw new RangeError('loop'); }};\n{counted}");
    }
    let mut text = String::from(
        "__sb_n = [0]\ndef __sb_tick():\n    __sb_n[0] += 1\n    if __sb_n[0] > 3000:\n        raise OverflowError('loop')\n",
    );
    let mut lines = program.lines().peekable();
    while let Some(line) = lines.next() {
        text.push_str(line);
        text.push('\n');
        if !re!(r"^\s*while\b[^#]*:\s*(?:#.*)?$").is_match(line) {
            continue;
        }
        if let Some(next) = lines.peek().filter(|l| !l.trim().is_empty()) {
            let indent = &next[..next.len() - next.trim_start().len()];
            text.push_str(&format!("{indent}__sb_tick()\n"));
        }
    }
    text
}

/// Whether a candidate stops on a stated example because it combines types
/// that Python does not combine, such as `None + 1`. The interpreter's own
/// words say which types those were.
fn mistyped(values: &[(String, String)], template: &str, option: &str) -> Check {
    let calls = values
        .iter()
        .map(|(got, _)| got.as_str())
        .collect::<Vec<_>>();
    Check {
        lang: Language::Python,
        source: format!(
            "{}\ndef __sb_why():\n    try:\n        [{}]\n    except TypeError as e:\n        return str(e)\n    return ''\n__sb_why()",
            bounded("python", &template.replace("___", option)),
            calls.join(", ")
        ),
        mode: Output::Value as i32,
        verdict: Box::new(|said| {
            let genuine = re!(r"(?x)^(?:
                  unsupported\ operand\ type\(s\)\ for\ .*(?:'NoneType'|'(?:int|str|list)'\ and\ '(?:int|str|list)')
                | '(?:NoneType|int)'\ object\ is\ not\ (?:subscriptable|iterable|callable)
                | '[<>]=?'\ not\ supported\ between\ instances\ of\ '(?:int|float|str|list|tuple|dict|NoneType)'
                  \ and\ '(?:int|float|str|list|tuple|dict|NoneType)'
                | can\ only\ concatenate\ )");
            Some(genuine.is_match(said))
        }),
    }
}

/// A requirement that the result is exact for integers of any size, or
/// that no floating-point value is used on the way.
fn integers_only(h: &str) -> bool {
    // "never returns a float" is about the kind of the result, which a
    // candidate may well reach through one.
    re!(r"(?x)
          \b(?:without|no|avoid\w*|never)\b([^.;:?!]{0,40})\bfloat(?:s|ing)?\b
        | \binteger(?:-only|\s+only)?\s+arithmetic\b | \b(?:hundreds|thousands)\s+of\s+digits\b
        | \barbitrary[\s-]+precision\b
        | \b(?:arbitrarily|extremely|very)\s+(?:large|big|long)\s+(?:integers|ints)\b
        | \b(?:huge|enormous|big|giant)\s+integers\b")
    .captures_iter(h)
    .any(|c| {
        c.get(1)
            .is_none_or(|gap| !re!(r"return|giv|produc|result|output|yield").is_match(gap.as_str()))
    })
}

/// Whether an expression computes with floating-point values.
fn floating(option: &str) -> bool {
    // Text inside quotes is data, not arithmetic.
    let code = re!(r#"'[^']*'|"[^"]*""#).replace_all(option, "''");
    let code = code.replace("//", " ");
    code.contains('/')
        || re!(r"\bfloat\b|\d\.\d|\d\.(?:\D|$)|(?:^|[^\w.])\.\d|\d[eE][-+]?\d|\*\*\s*-|\bmath\.(?:floor|ceil|sqrt|log\w*|pow|exp|trunc|fmod)\b|\bround\(|\bdivmod\b.*\.")
            .is_match(&code)
}

/// What a question says the finished code must do.
enum Examples {
    /// Expressions with the value each must have, in the program's language.
    Values(Vec<(String, String)>),
    /// The one line the finished program must print.
    Prints(String),
    /// The rows a query must return, in order.
    Rows(Vec<String>),
}

/// "must return", "has to give", "is", "->": the words between a call and
/// the value it is stated to have. `firm` leaves out the plain present
/// tense, which can also describe what the faulty code does now.
fn verb(text: &str, firm: bool) -> Option<&str> {
    let stated = re!(r"(?x)^(?:
          \s+(?:must|should|has\s+to|have\s+to|needs?\s+to|ought\s+to|is\s+to|will|shall
              |is\s+(?:expected|supposed|meant|required)\s+to)\s+
            (?:then\s+|always\s+|still\s+|correctly\s+|now\s+|in\s+turn\s+)?
            (?:be|equal|return|give|yield|produce|output|evaluate\s+to|come\s+out\s+as|come\s+back\s+as
              |come\s+to|result\s+in|make|deliver|get|see|hand\s+back|give\s+back|work\s+out\s+to)\s+
        | \s*(?:===?|->|=>|-->)\s*
        )");
    let plain = re!(r"(?x)^(?:
          \s+(?:is|returns|gives|equals|yields|produces|outputs|evaluates\s+to|comes\s+out\s+as
              |comes\s+back\s+as|comes\s+to|results\s+in|makes|delivers|hands\s+back|gives\s+back
              |works\s+out\s+to)\s+
        | \s*=\s*
        )");
    let rest = match stated.find(text) {
        Some(m) => &text[m.end()..],
        None if !firm => &text[plain.find(text)?.end()..],
        None => return None,
    };
    // "must return the list [1, 2]", "is exactly 4".
    let filler = re!(
        r"^(?:(?:exactly|precisely|just|only)\s+)?(?:the\s+(?:value|list|string|number|array|tuple|object|dict|dictionary|result|integer|text|word)\s+)?"
    );
    Some(&rest[filler.find(rest).map_or(0, |m| m.end())..])
}

/// A stated value: a bracketed or quoted one, or a bare number or keyword
/// that ends its clause. "4 times the input" is no value.
fn stated(text: &str) -> Option<&str> {
    let value = literal(text)?;
    let bare = !value.starts_with(['[', '(', '{', '\'', '"']);
    let ends = re!(
        r"(?x)^\s*(?:$|[.,;:!?)]|(?:and|but|while|whereas|so|because|since|not|rather|when
        |whatever|which|though|although|then|after|once)\b)"
    );
    (!bare || ends.is_match(&text[value.len()..])).then_some(value)
}

/// Read the examples a question states for the code it shows.
fn examples(lang: &str, header: &str, template: &str) -> Option<Examples> {
    if template.matches("___").count() != 1 {
        return None;
    }
    if lang == "sqlite" {
        return rows(header).map(Examples::Rows);
    }
    let definition = if lang == "python" {
        re!(r"(?m)^def\s+([A-Za-z_]\w*)\s*\(([^)]*)\)\s*:")
    } else {
        re!(
            r"(?m)^(?:async\s+)?(?:function\s+([A-Za-z_$][\w$]*)\s*\(([^)]*)\)|(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s+)?\(([^)]*)\)\s*=>)"
        )
    };
    let functions = definition
        .captures_iter(template)
        .filter_map(|c| {
            let name = c.get(1).or(c.get(3))?.as_str();
            let parameters = c.get(2).or(c.get(4))?.as_str().trim();
            Some((name, parameters))
        })
        .collect::<Vec<_>>();
    // Words that describe what the code does now, before the repair. With
    // them present only a requirement counts as an example.
    let strong = re!(
        r"(?xi)\b(?:currently|right\s+now|at\s+the\s+moment|at\s+present|presently|today|for\s+now
          |so\s+far|wrong\w*|incorrect\w*|mistak\w*|bug\w*|broken|breaks?|fail\w*|instead|actually
          |unfortunately|as\s+written|as\s+it\s+stands|as\s+is|fix\w*|repair\w*|problem|issue
          |rather\s+than|used\s+to|(?:makes?|making|gets?|getting)\s+(?:it|this|that|the\s+\w+)\s+
          |so\s+(?:that\s+)?(?:it|this|that)\s+)\b"
    )
    .is_match(header);
    // A contrast matters only where an example is given.
    let marked = strong
        || super::read::sentences(header).into_iter().any(|sentence| {
            re!(r"(?i)\b(?:still|but|yet|although|though|whereas|keeps?)\b").is_match(sentence)
                && functions
                    .iter()
                    .any(|(name, _)| sentence.contains(&format!("{name}(")))
        });
    let mut found = Vec::new();
    // "name(arguments) must be VALUE"
    let names = functions.iter().map(|f| f.0).collect::<Vec<_>>();
    let quoted = calls(header, &names);
    // A requirement that is not about a quoted call may be the repair that
    // is wanted, with a quoted call showing the fault.
    let firm = marked
        || re!(r"(?i)\b(?:must|should|has\s+to|have\s+to|needs?\s+to|ought\s+to)\s+(?:\w+\s+)?(?:return|give|be|equal|produce|yield|output|print|come)\b")
            .find_iter(header)
            .any(|m| {
                !quoted.iter().any(|(start, call)| {
                    header
                        .get(start + call.len()..m.start())
                        .is_some_and(|gap| gap.trim().is_empty())
                })
            });
    // Calls that share the value stated after the last of them.
    let mut alike = Vec::new();
    for (start, call) in quoted {
        let rest = &header[start + call.len()..];
        // "leap(2024) and leap(2000) should be True": one value for both.
        if re!(r"^(?:,\s*(?:and\s+)?|\s+and\s+)[A-Za-z_$][\w$]*\(").is_match(rest) {
            alike.push(call);
            continue;
        }
        let alike = std::mem::take(&mut alike);
        // "f(125) has to be 2 and f(100) as 1": the verb is not repeated.
        if !found.is_empty() && re!(r"\band\s+$").is_match(&header[..start]) {
            if let Some(m) = re!(r"^\s+(?:as|to|into)\s+").find(rest) {
                if let Some(value) = stated(&rest[m.end()..]) {
                    found.push((call.to_owned(), value.to_owned()));
                    continue;
                }
            }
        }
        // "With f(3) the result has to be 9", "for f(3) you should get 9".
        let subject = re!(r"^,?\s+(?:the\s+(?:(?:right|correct|expected)\s+)?(?:result|answer|output|value)|it|you|we|one|i)\b")
            .find(rest)
            .map_or(0, |m| m.end());
        // "f(8) is 2" sets the value straight unless a fault is spoken of.
        let equals = !marked && re!(r"^\s+(?:is|equals)\s").is_match(rest);
        let Some(after) = verb(&rest[subject..], firm && !equals) else {
            continue;
        };
        // "must give the size values 2, 0 and 7": one field of each
        // item of the result.
        if let Some(c) = re!(r"^the\s+([A-Za-z_]\w*)\s+values\s+").captures(after) {
            let (field, mut rest) = (&c[1], &after[c[0].len()..]);
            let mut values = Vec::new();
            while let Some(value) = literal(rest) {
                values.push(value);
                rest = &rest[value.len()..];
                match re!(r"^(?:,\s*(?:and\s+)?|\s+and\s+)").find(rest) {
                    Some(gap) => rest = &rest[gap.end()..],
                    None => break,
                }
            }
            if values.len() < 2 {
                return None;
            }
            let projected = if lang == "python" {
                format!("[__sb_i['{field}'] for __sb_i in {call}]")
            } else {
                format!("{call}.map(__sb_i => __sb_i.{field})")
            };
            found.push((projected, format!("[{}]", values.join(", "))));
        } else if let Some(value) = stated(after) {
            found.push((call.to_owned(), value.to_owned()));
            let shared = alike.into_iter().map(|c| (c.to_owned(), value.to_owned()));
            found.extend(shared);
        }
    }
    // "must return VALUE for name(arguments)", or for the one argument.
    let single = match functions.as_slice() {
        [(name, parameters)]
            if !parameters.is_empty() && !parameters.contains([',', '=', '*', '{', '[', '.']) =>
        {
            Some(*name)
        }
        _ => None,
    };
    let required = re!(
        r"(?x)\b(?:must|should|has\s+to|have\s+to|needs?\s+to|ought\s+to|is\s+to|will|shall
          |is\s+(?:expected|supposed|meant|required)\s+to)\s+(?:then\s+|always\s+|still\s+|correctly\s+|now\s+)?
          (?:be|equal|return|give|yield|produce|output|evaluate\s+to|come\s+out\s+as|result\s+in)\s+
          (?:(?:exactly|precisely|just|only)\s+)?
          (?:the\s+(?:value|list|string|number|array|tuple|object|dict|dictionary|result|integer|text|word)\s+)?"
    );
    let link = re!(
        r"^\s+(?:for|when\s+given|when\s+called\s+(?:with|as|on)|when\s+passed|on|given)\s+(?:the\s+(?:input|call|list|string|array|argument)\s+)?"
    );
    for m in required.find_iter(header) {
        let rest = &header[m.end()..];
        let Some(value) = literal(rest) else {
            continue;
        };
        let Some(link) = link.find(&rest[value.len()..]) else {
            continue;
        };
        let target = &rest[value.len() + link.end()..];
        match (calls(target, &names).first(), single) {
            (Some((0, call)), _) => found.push(((*call).to_owned(), value.to_owned())),
            (_, Some(name)) => {
                if let Some(input) = stated(target) {
                    found.push((format!("{name}({input})"), value.to_owned()));
                }
            }
            _ => (),
        }
    }
    if let [(name, parameters)] = functions.as_slice() {
        if !parameters.is_empty() && !parameters.contains([',', '=', '*', '{', '[', '.']) {
            // "For INPUT it must return VALUE", "for INPUT that is VALUE"
            let lead = re!(
                r"(?i)\b(?:for|given|on|with|from|when\s+(?:given|passed|fed|called\s+(?:with|on)))\s+(?:(?:the|an?)\s+(?:input|list|string|array|value|argument|number|word|text)\s+)?"
            );
            // "that is 12" names the value just asked for, whatever else
            // the question requires. "it returns 12" can describe a fault.
            let subject = re!(
                r"^,?\s+(?:(it|this|the\s+(?:output|function))|(the\s+(?:result|value|total|count|sum))|that|the\s+(?:(?:right|correct|expected|desired|proper|wanted)\s+)?(?:answer|result|value|output|total|count|sum))\b"
            );
            for lead in lead.find_iter(header) {
                let Some(input) = literal(&header[lead.end()..]) else {
                    continue;
                };
                let rest = &header[lead.end() + input.len()..];
                let value = subject
                    .captures(rest)
                    .and_then(|s| {
                        let firm = if s.get(1).is_some() {
                            firm
                        } else {
                            s.get(2).is_some() && marked
                        };
                        verb(&rest[s[0].len()..], firm)
                    })
                    .and_then(stated);
                if let Some(value) = value {
                    found.push((format!("{name}({input})"), value.to_owned()));
                }
            }
            // "INPUT must become VALUE", "INPUT -> VALUE"
            let turns = re!(r"(?x)\s+(?:
                  (?:must|should|has\s+to|needs?\s+to|ought\s+to|will|is\s+(?:expected|supposed|meant)\s+to)\s+
                  (?:become|turn\s+into|give|yield|produce|map\s+to|come\s+out\s+as|result\s+in)
                | (?:->|=>|-->)
                )\s+");
            for v in turns.find_iter(header) {
                let before = &header[..v.start()];
                let input = (0..before.len())
                    .rev()
                    .filter(|i| before.is_char_boundary(*i))
                    .find(|i| literal(&before[*i..]).is_some_and(|l| l.len() == before.len() - i))
                    .map(|i| &before[i..]);
                // A call before the verb was read above.
                let Some(input) = input.filter(|i| !i.starts_with('(')) else {
                    continue;
                };
                if let Some(value) = stated(&header[v.end()..]) {
                    found.push((format!("{name}({input})"), value.to_owned()));
                }
            }
        }
    }
    // "must print VALUE", for a program that writes its result out.
    let writes = template.contains(if lang == "python" {
        "print("
    } else {
        "console.log("
    });
    let shown = re!(r"(?x)\b(?:must|should|has\s+to|have\s+to|needs?\s+to|ought\s+to|will|shall
          |is\s+(?:expected|supposed|meant|required)\s+to|so\s+(?:that\s+)?it|makes?\s+it
          |makes?\s+the\s+(?:program|script|code|snippet))\s+
          (?:then\s+|correctly\s+|finally\s+)?(?:prints?|outputs?|displays?|logs?|shows?|writes?)\s+
          (?:out\s+)?(?:exactly\s+|just\s+|only\s+)?(?:the\s+(?:line|text|string|number|value|output)\s+)?")
    .find_iter(header)
    .filter_map(|m| {
        let rest = &header[m.end()..];
        if let Some(quoted) = literal(rest).filter(|v| v.starts_with(['\'', '"'])) {
            return Some(quoted[1..quoted.len() - 1].to_owned());
        }
        if let Some(bracketed) = literal(rest).filter(|v| v.starts_with(['[', '(', '{'])) {
            return Some(bracketed.to_owned());
        }
        let run = re!(r"^-?\d+(?:\.\d+)?(?: -?\d+(?:\.\d+)?)*").find(rest)?;
        stated(&rest[run.as_str().rfind(' ').map_or(0, |i| i + 1)..])?;
        Some(run.as_str().to_owned())
    })
    .collect::<Vec<_>>();
    match (found.len(), shown.as_slice()) {
        (1..=8, []) => Some(Examples::Values(found)),
        (0, [line]) if writes => Some(Examples::Prints(line.clone())),
        _ => None,
    }
}

/// "has to give north, east and west, in that order": the rows a query has
/// to produce, read from the words before a statement of their order.
fn rows(header: &str) -> Option<Vec<String>> {
    let said = re!(
        r"(?xi)\b(?:(?:must|should|has\s+to|have\s+to|needs?\s+to|ought\s+to|will|shall
          |is\s+(?:expected|supposed|meant|required)\s+to)\s+(?:then\s+|always\s+)?
          (?:return|be|give|produce|yield|output|list|show|contain|read|come\s+out\s+as|come\s+back\s+as)
        | (?:makes?|making|lets?|letting|gets?|has|have)\s+(?:it|(?:the|this|that)\s+(?:\w+\s+)?(?:query|statement|select|report))\s+
          (?:to\s+)?(?:return|give|produce|yield|output|list|show)
        | returns|gives|produces|yields|outputs|lists)\s+"
    );
    let filler = re!(
        r"(?i)^(?:(?:exactly|precisely|just|only)\s+)?(?:the\s+(?:rows?|values?|names?|lines?|results?|strings?|numbers?)\s+)?"
    );
    let ordered = re!(
        r"(?i),?\s+in\s+(?:exactly\s+|precisely\s+)?(?:that|this|the\s+same|the\s+given|the\s+stated|the\s+listed)\s+(?:order|sequence)\b"
    );
    // "For the data below that is just Oslo": one row, given as a word.
    let word = re!(
        r"(?i)\b(?:for|with|on)\s+(?:the|this|these)\s+(?:\w+\s+)?(?:data|rows|table|sample|values)(?:\s+(?:below|above|here|shown))?,?\s+(?:that|this|it|the\s+(?:answer|result))\s+(?:is|means|gives)\s+(?:just\s+|only\s+|exactly\s+)?([\w-]+)\s*(?:[.;:!?]|$)"
    );
    if let (Some(c), None) = (word.captures(header), ordered.find(header)) {
        return Some(vec![c[1].to_owned()]);
    }
    let list = match ordered.find(header) {
        Some(order) => {
            let before = &header[..order.start()];
            &before[said.find_iter(before).last()?.end()..]
        }
        // One value needs no order.
        None => {
            let mut single = said.find_iter(header).filter_map(|m| {
                let rest = &header[m.end()..];
                let rest = &rest[filler.find(rest).map_or(0, |f| f.end())..];
                let value = stated(rest).filter(|v| !v.starts_with(['[', '(', '{']))?;
                // A list of values without a stated order is not read.
                re!(r"^\s*(?:$|[.;:!?]|(?:for|when|but|while|whereas|because|since|so)\b)")
                    .is_match(&rest[value.len()..])
                    .then_some(value)
            });
            let value = single.next()?;
            if single.next().is_some() {
                return None;
            }
            value
        }
    };
    let list = &list[filler.find(list).map_or(0, |f| f.end())..];
    let mut rows = Vec::new();
    for item in re!(r",\s*(?:and\s+|then\s+)?|\s+(?:and|then)\s+").split(list) {
        let item = item.trim();
        let bare = item
            .strip_prefix(['\'', '"', '`'])
            .and_then(|i| i.strip_suffix(['\'', '"', '`']));
        // An unquoted row is one word. Anything else is a sentence.
        if item.is_empty() || bare.is_none() && item.contains(char::is_whitespace) {
            return None;
        }
        rows.push(bare.unwrap_or(item).to_owned());
    }
    (rows.len() <= 32).then_some(rows)
}

/// A check that one candidate meets every stated example. A candidate that
/// fails on plain data, by a missing key, a bad index or a division by
/// zero, does not meet them. One that stops in any other way reaches no
/// verdict, so the question stays undecided.
fn by_example(lang: &str, examples: &Examples, template: &str, option: &str) -> Option<Check> {
    let patched = bounded(lang, &template.replace("___", option));
    match (lang, examples) {
        ("python", Examples::Values(values)) => {
            let tests = values
                .iter()
                .map(|(got, want)| format!("({got}) == ({want})"))
                .collect::<Vec<_>>();
            let mut check = check_python(format!(
                "{patched}\ndef __sb_met():\n    try:\n        return bool({})\n    except {DATA_ERRORS}:\n        return False\n__sb_met()",
                tests.join(" and ")
            ))?;
            // The answer rests on what the candidates return, so each must
            // run as it would under CPython.
            check.mode |= vm::EXACT;
            Some(check)
        }
        ("javascript", Examples::Values(values)) => {
            if re!(r"\b(?:Date|random|Intl|setTimeout|setInterval|fetch|document|window|navigator|process|require|import|eval)\b").is_match(&patched) {
                return None;
            }
            let (got, want): (Vec<_>, Vec<_>) = values
                .iter()
                .map(|(got, want)| (got.as_str(), format!("({want})")))
                .unzip();
            // A name the guest lacks is no fault of the candidate.
            check_js(
                format!(
                    "{patched}\n;(() => {{ try {{ return JSON.stringify([{}]) === JSON.stringify([{}]); }} catch (e) {{ if (e instanceof ReferenceError) throw e; return false; }} }})()",
                    got.join(","),
                    want.join(",")
                ),
                0,
            )
        }
        ("python", Examples::Prints(line)) => Some(printed(
            Language::Python,
            patched,
            Output::Printed as i32 | vm::EXACT,
            line,
        )),
        ("javascript", Examples::Prints(line)) => {
            Some(printed(Language::JavaScript, patched, 1, line))
        }
        ("sqlite", Examples::Rows(rows)) => {
            let rows = rows.clone();
            Some(Check {
                lang: Language::Sqlite,
                source: patched,
                mode: 0,
                verdict: Box::new(move |output| {
                    let found: Vec<Value> = serde_json::from_str(output).ok()?;
                    let found = found
                        .iter()
                        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                        .collect::<Vec<_>>();
                    Some(found == rows)
                }),
            })
        }
        _ => None,
    }
}

/// A check that a program prints one stated line.
fn printed(lang: Language, source: String, mode: i32, line: &str) -> Check {
    let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = squeeze(line);
    Check {
        lang,
        source,
        mode,
        verdict: Box::new(move |output| Some(squeeze(output) == line)),
    }
}

fn split_pair(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            b',' if depth == 0 => return Some((&text[..i], text[i + 1..].trim())),
            _ => (),
        }
    }
    None
}

fn check_python(source: String) -> Option<Check> {
    Some(Check {
        lang: Language::Python,
        source,
        mode: Output::Literal as i32,
        verdict: Box::new(|value| match value {
            "True" => Some(true),
            "False" => Some(false),
            _ => None,
        }),
    })
}

fn check_js(source: String, mode: i32) -> Option<Check> {
    Some(Check {
        lang: Language::JavaScript,
        source,
        mode,
        verdict: Box::new(|value| match value {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }),
    })
}

/// Whether the known phrases of a family cover the whole header. A family
/// is a fixed task, so a word it does not know may ask for another one.
fn told(h: &str, phrases: &crate::harness::pattern::Regex) -> bool {
    pick::covered(&pick::plain(h), Some(phrases))
}

fn python(h: &str, code: &str, opt: &str) -> Option<Check> {
    if h.contains("merge")
        && h.contains("overlapping")
        && h.contains("sorted")
        && h.contains("integer")
        && code.matches("___").count() == 2
        && told(
            h,
            re!(r"(?x)\b(?:(?:should\s+|must\s+)?merges?|merging
              |(?:sorted\s+)?(?:adjacent\s+or\s+overlapping|overlapping\s+or\s+adjacent|overlapping)\s+(?:closed\s+)?integer\s+(?:ranges|intervals|spans)
              |including\s+nested\s+(?:ones|ranges|intervals) | (?:the\s+)?inputs?\s+(?:is|are)\s+sorted\s+by\s+(?:their\s+)?start)\b"),
        )
    {
        let adjacent = h.contains("adjacent");
        let [target] = re!(r"(?m)^(\w+)\s*=\s*\[\s*\]\s*$")
            .captures(code)?
            .extract()
            .1;
        let [input] = re!(r"(?m)^for\s+\w+\s*,\s*\w+\s+in\s+(\w+):")
            .captures(code)?
            .extract()
            .1;
        let (a, b) = split_pair(opt)?;
        let body = code.replacen("___", a, 1).replacen("___", b, 1);
        let mut program = format!("def __sb_merge({input}):\n");
        for line in body.lines() {
            program += &format!("    {line}\n");
        }
        program += &format!("    return {target}\n");
        // Compare on nested, adjacent, equal, crossing and separated endpoints.
        let spans = [
            (-6, -2),
            (-4, -3),
            (-1, 1),
            (0, 4),
            (6, 7),
            (7, 9),
            (12, 12),
            (12, 12),
        ];
        let mut merged: Vec<[i32; 2]> = Vec::new();
        for (left, right) in spans {
            if let Some(end) = merged
                .last_mut()
                .filter(|r| left <= r[1] + i32::from(adjacent))
            {
                end[1] = end[1].max(right);
            } else {
                merged.push([left, right]);
            }
        }
        return check_python(format!(
            "{program}__sb_merge({spans:?}) == {merged:?} and __sb_merge([]) == []"
        ));
    }
    if code.matches("___").count() != 1 {
        return None;
    }
    let patch = code.replace("___", opt);
    if h.contains("list")
        && (h.contains("independent") || h.contains("leave the other") || h.contains("separate"))
        && h.contains("empty")
        && told(
            h,
            re!(
                r"(?x)\b(?:(?:one|an)\s+(?:independent\s+)?(?:empty\s+)?list\s+per\s+\w+ | independent\s+(?:and\s+)?empty(?:\s+lists)? | (?:separate|independent)\s+empty\s+lists
              |(?:makes?|gives?)\s+every\s+inner\s+list\s+independent\s+and\s+empty | n\s+=\s+X
              |changing\s+X\s+must\s+leave\s+the\s+others?(?:\s+(?:two|three|lists))*\s+empty)\b"
            ),
        )
    {
        let [name] = re!(r"^def\s+(\w+)\(\w+\):\s+return\s+___$")
            .captures(code)?
            .extract()
            .1;
        return check_python(format!(
            r#"{patch}
def __sb_unique(n):
    parts={name}(n)
    if parts != [[] for i in range(n)]:
        return False
    for i in range(n):
        parts[i].append(i)
    return parts == [[i] for i in range(n)]
__sb_unique(1) and __sb_unique(3) and __sb_unique(6)"#
        ));
    }
    if h.contains("comment")
        && h.contains("blank key")
        && h.contains("missing")
        && h.contains("preserve")
        && told(
            h,
            re!(
                r"(?x)\bparser\b | \bmust\s+skip\s+[\#;%!X]+\s+comments,\s+missing\s+X\s+and\s+blank\s+keys,?\s+but\s+preserve\s+X\s+inside\s+values\b | \bfor\s+X\s+i\s+want\s+X"
            ),
        )
    {
        let marker = re!(r#"['"]?([#;%!])['"]? comments"#)
            .captures(h)?
            .get(1)?
            .as_str();
        let sep = re!(r#"\.partition\(['"]([^\w\s'"]+)['"]\)"#)
            .captures(code)?
            .get(1)?
            .as_str();
        let target = &re!(r"(?m)^(\w+)\s*=\s*\{\}").captures(code)?[1];
        let input = &re!(r"(?m)^for\s+\w+\s+in\s+(\w+):").captures(code)?[1];
        let data = format!(
            "['  {marker}no{sep}val', 'bare', '   {sep}test', ' x {sep}y{sep}z', 'q{sep}']"
        );
        return check_python(format!(
            "{input} = {data}\n{patch}\n{target} == {{'x':'y{sep}z','q':''}}"
        ));
    }
    if h.contains("callback")
        && h.contains("index")
        && told(
            h,
            re!(
                r"\bmakes?\s+(?:each|every)\s+callback\s+(?:double|triple)\s+(?:the|its)\s+argument\s+and\s+add\s+its(?:\s+own)?\s+index\b"
            ),
        )
    {
        let [name] = re!(r"(?m)^\s*(\w+)\.append\(___\)")
            .captures(code)?
            .extract()
            .1;
        let mut tests = Vec::new();
        for item in
            re!(r"(\w+)\[(\d+)\]\((-?\d+)\)\s+(?:must |should )?return\s+(-?\d+)").captures_iter(h)
        {
            if !name.eq_ignore_ascii_case(&item[1]) {
                return None;
            }
            tests.push(format!(
                "{}[{}]({})=={}",
                name, &item[2], &item[3], &item[4]
            ));
        }
        let scale = if h.contains("double") {
            2
        } else if h.contains("triple") {
            3
        } else {
            return None;
        };
        if !h.contains("add") {
            return None;
        }
        tests.push(format!(
            "all({name}[j](x)=={scale}*x+j for j in range(len({name})) for x in [-1,3])"
        ));
        return check_python(format!("{patch}\n{}", tests.join(" and ")));
    }
    None
}

fn js(h: &str, code: &str, opt: &str) -> Option<Check> {
    if code.matches("___").count() != 1 {
        return None;
    }
    let patch = code.replace("___", opt);
    let src = if h.contains("copies")
        && h.contains("object")
        && h.contains("preserv")
        && told(
            h,
            re!(
                r"(?x)\bupdate\s+is\s+changing\s+an\s+old\s+snapshot\b | \bfor\s+plain\s+data\s+objects\b
              | \bcopies\s+both\s+the\s+outer\s+object\s+and\s+its\s+\w+\s+object\s+while\s+preserving\s+all\s+(?:existing\s+)?fields\b
              | \bcopies\s+the\s+(?:outer\s+)?object\s+while\s+preserving\s+its\s+\w+\s+nested\s+object\b"
            ),
        ) {
        let [attr] = re!(r"\bits (\w+) (?:nested )?object")
            .captures(h)?
            .extract()
            .1;
        let [original] = re!(r"(?m)^(?:let|var|const)\s+(\w+)\s*=\s*\{")
            .captures(code)?
            .extract()
            .1;
        let c = re!(r"(?m)^(?:let|var|const)\s+(\w+)\s*=\s*___;?").captures(code)?;
        let dst = &c[1];
        let before = &code[..c.get(0)?.start()];
        // Compare all fields before any later mutation and verify identity
        // separately. Add a sentinel field to catch partial reconstructions.
        format!(
            r#"{before}
{original}.{attr}.__sbExtra=1;
const {dst}={opt};
{dst}!=={original} && {dst}.{attr}!=={original}.{attr}
 && JSON.stringify({dst})===JSON.stringify({original})"#
        )
    } else if h.contains("comparator")
        && h.contains("tie")
        && code.contains(".sort(")
        && told(
            h,
            re!(
                r"(?x)\b(?:(?:needs|puts|want|wants)\s+)?(?:higher|lower|larger|smaller|longer|shorter)\s+\w+\s+first,?\s+(?:and\s+)?then\s+(?:higher|lower|larger|smaller|longer|shorter)\s+\w+\s+first\b
              | \b(?:while\s+)?preserving\s+(?:ties|(?:the\s+)?input\s+order(?:\s+(?:when\s+both\s+tie|for\s+ties|of\s+ties))?)\b
              | \bfor\s+all\s+finite\s+(?:numeric\s+)?\w+(?:\s+and\s+\w+)?\b | \bunder\s+es\d+\b | \bleaderboard\b"
            ),
        )
    {
        let criteria = re!(r"\b(higher|lower|larger|smaller|longer|shorter)\s+(\w+)\s+first")
            .captures_iter(h)
            .collect::<Vec<_>>();
        let [one, two] = criteria.as_slice() else {
            return None;
        };
        let field = |key: &str| -> Option<String> {
            let words = opt.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            words
                .into_iter()
                .find(|w| *w == key || key.strip_suffix('s') == Some(*w))
                .map(str::to_string)
        };
        let (k1, k2) = (field(&one[2])?, field(&two[2])?);
        let sign = |d: &str| {
            if matches!(d, "higher" | "larger" | "longer") {
                -1
            } else {
                1
            }
        };
        let (d1, d2) = (sign(&one[1]), sign(&two[1]));
        let comparator = patch
            .split_once(".sort(")?
            .1
            .trim_end_matches(';')
            .strip_suffix(')')?;
        format!(
            r#"const __sbCompare=({comparator});
let __sbOK=true;
for(let a of [-2,0,3])for(let b of [-7,0,1]){{
 let x={{{k1}:a,{k2}:b}},y={{{k1}:0,{k2}:0}};
 let s=Math.sign({d1}*a||{d2}*b);
 if(Math.sign(__sbCompare(x,y))!==s || Math.sign(__sbCompare(y,x))!==-s) __sbOK=false;
}}
__sbOK"#
        )
    } else if h.contains("parallel")
        && h.contains("promise")
        && h.contains("input order")
        && h.contains("all succeed")
        && told(
            h,
            re!(
                r"(?x)\basync\b(?:\s+(?:javascript|js))?\s+function\s+sometimes\s+returns\s+before\s+\w+\s+(?:finishes|completes)\b
              | \bi\s+need\s+\w+\s+(?:to\s+run\s+)?in\s+parallel\b | \b(?:and\s+)?in\s+input\s+order\s+(?:when|after|once)\s+all\s+succeed\b
              | \bwith\s+the\s+returned\s+promise\s+fulfilling\s+with\s+the\s+(?:\w+\s+){1,2}in\s+input\s+order\s+after\s+all\s+succeed\b
              | \b\w+\s+returns\s+a\s+promise(?:\s*<\s*\w+\s*>)?"
            ),
        )
    {
        let [batch] = re!(r"async\s+function\s+(\w+)\(\w+\)")
            .captures(code)?
            .extract()
            .1;
        let [called] = re!(r"\b(\w+) returns a promise").captures(h)?.extract().1;
        // Settle in reverse order and require every invocation to have
        // started before the first settles.
        let src = format!(
            r#"const __sbJobs=[];
function {called}(x){{return new Promise(resolve=>__sbJobs.push(()=>resolve(x)))}}
{patch}
const __sbResult={batch}([9,2,5]);
const __sbParallel=__sbJobs.length===3;
__sbResult.then(values=>console.log(__sbParallel && JSON.stringify(values)==='[9,2,5]'));
__sbJobs.reverse().forEach(f=>f())"#
        );
        return check_js(src, 1);
    } else {
        return None;
    };
    check_js(src, 0)
}

fn anti_join(h: &str, code: &str, opt: &str) -> Option<Check> {
    if !h.contains("anti-join")
        || !h.contains("non-null")
        || !told(
            h,
            re!(
                r"(?x)\bi\s+need\s+(?:(?:every|all|the)\s+)?\w+\s+with\s+no\s+\w+\s+\w+ | \bincluding\s+those\s+with\s+only\s+un\w+\s+\w+
              | \b(?:both\s+id\s+columns|keys)\s+are\s+non-null\b | \b(?:and\s+)?\w+\s+is\s+[X01]\s+for\s+\w+\s+or\s+[X01]\s+for\s+\w+
              | \bfinish(?:es)?\s+this\s+anti-join\s+correctly\s+for\s+any\s+\w+\s+table\b | \bfor\s+an?\s+sqlite\s+anti-join\b"
            ),
        )
    {
        return None;
    }
    let [flag] = re!(r"\bno\s+(\w+)\s+\w+").captures(h)?.extract().1;
    let [column, yes, no] = re!(r"\b(\w+) is ([01]) for \w+ or ([01]) for \w+")
        .captures(h)?
        .extract()
        .1;
    if column != flag || yes == no {
        return None;
    }
    let [a,id,parents,alias,children,b,x,fk,y,key]=re!(r"(?i)^select\s+(\w+)\.(\w+)\s+from\s+(\w+)\s+(\w+)\s+left\s+join\s+(\w+)\s+(\w+)\s+on\s+(\w+)\.(\w+)\s*=\s*(\w+)\.(\w+)\s+___;?$").captures(code)?.extract().1;
    if a != alias || a != y || b != x || id != key {
        return None;
    }
    // Parent keys with no child, only nonmatches, both kinds, and only matches.
    let query=format!("WITH {parents}({id}) AS (VALUES(1),(2),(3),(4)), {children}({id},{fk},{column}) AS (VALUES (7,2,{no}),(8,3,{no}),(9,3,{yes}),(10,4,{yes})) {} ORDER BY 1",code.trim_end_matches(';').replace("___",opt));
    Some(Check {
        lang: Language::Sqlite,
        source: query,
        mode: 0,
        verdict: Box::new(|rows| Some(rows == "[1,2]")),
    })
}
