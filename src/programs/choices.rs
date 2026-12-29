//! Check proposed replacements against the stated behavior. Each candidate
//! executes in its own guest memory, at the same time as the others. A trap
//! or an inconclusive result is not a vote for another candidate. No
//! generated program is executed on the host.
use super::*;
use vm::{Language, Output};

/// A program for one candidate and the output that accepts or rejects it.
struct Check {
    lang: Language,
    source: String,
    mode: i32,
    verdict: Verdict,
}

/// Whether a candidate's output meets the check, if the output decides it.
type Verdict = Box<dyn Fn(&str) -> Option<bool>>;

pub(super) fn select(lang: &str, header: &str, code: &str) -> Option<String> {
    let h = header.to_ascii_lowercase();
    let matcher = re!(r"(?m)^([A-Z])[.)]\s+([^\r\n]+)$");
    let first = matcher.find(code)?.start();
    let template = code[..first].trim_end();
    let suffix = &code[first..];
    let mut seen = BTreeSet::new();
    let mut labels = Vec::new();
    let mut options = Vec::new();
    let mut cursor = 0;
    for c in matcher.captures_iter(suffix) {
        let span = c.get(0)?;
        let label = c.get(1)?.as_str();
        let option = c.get(2)?.as_str().trim();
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
    let mut checks = match family {
        Some(checks) => checks,
        None => {
            let examples = examples(lang, header, template)?;
            options
                .iter()
                .map(|option| by_example(lang, &examples, template, option))
                .collect::<Option<Vec<_>>>()?
        }
    };
    // Every candidate must reach a verdict before any of them is trusted.
    let jobs = checks
        .iter_mut()
        .map(|c| (c.lang, std::mem::take(&mut c.source), c.mode))
        .collect::<Vec<_>>();
    let mut valid = Vec::new();
    for ((label, check), output) in labels.into_iter().zip(&checks).zip(vm::together(&jobs)?) {
        if (check.verdict)(&output?)? {
            valid.push(label);
        }
    }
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
    if stated && !re!(r"(?i)\b(?:which|what|pick|choose|select|only one)\b").is_match(header) {
        return None;
    }
    Some(valid[0].into())
}

/// What a question says the finished code must do.
enum Examples {
    /// Calls with the value each must produce, in the program's language.
    Calls(Vec<(String, String)>),
    /// The rows a query must return, in order.
    Rows(Vec<String>),
}

/// A complete value at the start of `text`: a bracketed value with balanced
/// brackets, a quoted string, a number or a keyword.
fn literal(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    match *bytes.first()? {
        b'[' | b'(' | b'{' | b'\'' | b'"' => {
            let (mut depth, mut quote, mut i) = (0usize, None, 0);
            while let Some(&b) = bytes.get(i) {
                match quote {
                    Some(_) if b == b'\\' => i += 1,
                    Some(q) if b == q => quote = None,
                    Some(_) => (),
                    None => match b {
                        b'\'' | b'"' => quote = Some(b),
                        b'[' | b'(' | b'{' => depth += 1,
                        b']' | b')' | b'}' => depth = depth.checked_sub(1)?,
                        _ => (),
                    },
                }
                if depth == 0 && quote.is_none() {
                    return text.get(..=i);
                }
                i += 1;
            }
            None
        }
        _ => re!(r"^(?:-?\d+(?:\.\d+)?|True|False|None|true|false|null)\b")
            .find(text)
            .map(|m| m.as_str()),
    }
}

/// Read the examples a question states for its one function or query.
fn examples(lang: &str, header: &str, template: &str) -> Option<Examples> {
    if template.matches("___").count() != 1 {
        return None;
    }
    if lang == "sqlite" {
        let c =
            re!(r"(?i)\b(?:must|should)\s+return\s+(?:exactly\s+)?(.+?),?\s+in\s+that\s+order\b")
                .captures(header)?;
        let rows = re!(r",\s*(?:and\s+)?|\s+and\s+")
            .split(&c[1])
            .map(|item| item.trim_matches(['\'', '"', '`', ' ']).to_owned())
            .collect::<Vec<_>>();
        let plain = rows
            .iter()
            .all(|row| !row.is_empty() && re!(r"^[\w.-]+$").is_match(row));
        return (plain && rows.len() <= 32).then_some(Examples::Rows(rows));
    }
    let definition = if lang == "python" {
        re!(r"(?m)^def\s+([A-Za-z_]\w*)\s*\(([^)]*)\)\s*:")
    } else {
        re!(r"(?m)^(?:async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\(([^)]*)\)")
    };
    let mut definitions = definition.captures_iter(template);
    let first = definitions.next()?;
    if definitions.next().is_some() {
        return None;
    }
    let (name, parameters) = (&first[1], first[2].trim());
    let mut found = Vec::new();
    // "name(arguments) must be VALUE"
    let verb =
        re!(r"^\s+(?:(?:must|should)\s+(?:be|equal|return|give|yield)|is|returns|gives|equals)\s+");
    let needle = format!("{name}(");
    let mut at = 0;
    while let Some(offset) = header.get(at..).and_then(|rest| rest.find(&needle)) {
        let start = at + offset;
        at = start + needle.len();
        let joined = header[..start]
            .bytes()
            .last()
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'$'));
        let Some(arguments) = literal(&header[start + name.len()..]).filter(|_| !joined) else {
            continue;
        };
        let rest = &header[start + name.len() + arguments.len()..];
        // A description in words, such as "must equal the true quotient", is
        // no example.
        if let Some(value) = verb.find(rest).and_then(|v| literal(&rest[v.end()..])) {
            found.push((format!("{name}{arguments}"), value.to_owned()));
        }
    }
    if !parameters.is_empty() && !parameters.contains(',') {
        // "For INPUT it must return VALUE"
        let follows = re!(r"^,?\s+it\s+(?:must|should)\s+(?:return|give|be|yield)\s+");
        for lead in re!(r"(?i)\bfor\s+").find_iter(header) {
            let Some(input) = literal(&header[lead.end()..]) else {
                continue;
            };
            let rest = &header[lead.end() + input.len()..];
            if let Some(value) = follows.find(rest).and_then(|v| literal(&rest[v.end()..])) {
                found.push((format!("{name}({input})"), value.to_owned()));
            }
        }
        // "INPUT must become VALUE"
        for v in re!(r"\s+(?:must|should)\s+(?:become|turn\s+into)\s+").find_iter(header) {
            let before = &header[..v.start()];
            let input = (0..before.len())
                .rev()
                .filter(|i| before.is_char_boundary(*i))
                .find(|i| literal(&before[*i..]).is_some_and(|l| l.len() == before.len() - i))
                .map(|i| &before[i..])?;
            let value = literal(&header[v.end()..])?;
            found.push((format!("{name}({input})"), value.to_owned()));
        }
    }
    (!found.is_empty() && found.len() <= 8).then_some(Examples::Calls(found))
}

/// A check that one candidate meets every stated example. A candidate that
/// stops with an error reaches no verdict, so the question stays undecided.
fn by_example(lang: &str, examples: &Examples, template: &str, option: &str) -> Option<Check> {
    let patched = template.replace("___", option);
    match (lang, examples) {
        ("python", Examples::Calls(calls)) => {
            let tests = calls
                .iter()
                .map(|(call, value)| format!("({call}) == ({value})"))
                .collect::<Vec<_>>();
            check_python(format!("{patched}\n{}", tests.join(" and ")))
        }
        ("javascript", Examples::Calls(calls)) => {
            let (got, want): (Vec<_>, Vec<_>) = calls
                .iter()
                .map(|(call, value)| (call.as_str(), format!("({value})")))
                .unzip();
            check_js(
                format!(
                    "{patched}\n;JSON.stringify([{}]) === JSON.stringify([{}])",
                    got.join(","),
                    want.join(",")
                ),
                0,
            )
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

fn python(h: &str, code: &str, opt: &str) -> Option<Check> {
    if h.contains("window")
        && h.contains("every")
        && (h.contains("maximum") != h.contains("minimum"))
        && code.matches("___").count() == 1
    {
        // The largest or smallest value of each run of `k` neighbours, checked
        // against the definition on lists with ties, runs and negatives.
        let [name, items, _] = re!(r"(?m)^def\s+(\w+)\s*\(\s*(\w+)\s*,\s*(\w+)\s*\)\s*:")
            .captures(code)?
            .extract()
            .1;
        if !h.contains(&format!("{}([", name.to_ascii_lowercase())) || items.starts_with("__sb") {
            return None;
        }
        let pick = if h.contains("maximum") { "max" } else { "min" };
        let body = code.replace("___", opt);
        return check_python(format!(
            r#"{body}
def __sb_same(a, k):
    try:
        return {name}(list(a), k) == [{pick}(a[i:i + k]) for i in range(len(a) - k + 1)]
    except Exception:
        return False
all([__sb_same(a, k) for a in ([4, 2, 2, 5, 1, 3], [1, 2, 3, 4, 5], [5, 4, 3, 2, 1], [2, 2, 2], [7], [3, -1, -4, 1, -5, 9, 2, -6], [0, 5, 0, 5, 0], [9, 1, 9, 1, 1, 9]) for k in range(1, len(a) + 1)])"#
        ));
    }
    if h.contains("merge")
        && h.contains("overlapping")
        && h.contains("sorted")
        && h.contains("integer")
        && code.matches("___").count() == 2
    {
        let adjacent = h.contains("adjacent") && !h.contains("not adjacent");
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
    if h.contains("callback") && h.contains("index") {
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
    let src = if h.contains("copies") && h.contains("object") && h.contains("preserv") {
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
    } else if h.contains("comparator") && h.contains("tie") && code.contains(".sort(") {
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
    if !h.contains("anti-join") || !h.contains("non-null") {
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
