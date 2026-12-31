use super::genuine::python as exact;
use super::vm::Output;
use super::Form;

// Monty lacks a few stdlib functions. Bind only the referenced subset inside
// the same guest. These helpers get no access to the host Python installation.
const HEAP: &str = r#"def heappushpop(heap, item):
    if not heap or not heap[0] < item:
        return item
    removed = heap[0]
    pos = 0
    while pos * 2 + 1 < len(heap):
        child = pos * 2 + 1
        if child + 1 < len(heap) and not heap[child] < heap[child+1]:
            child += 1
        heap[pos] = heap[child]
        pos = child
    while pos > 0:
        parent = (pos - 1) // 2
        if not item < heap[parent]:
            break
        heap[pos] = heap[parent]
        pos = parent
    heap[pos] = item
    return removed
"#;

const SUB: &str = r#"def __sb_sub(pattern, fn, text, count=0):
    parts = []
    start = 0
    for match in re.finditer(pattern, text):
        if count and len(parts) >= 2 * count:
            break
        parts.append(text[start:match.start()])
        parts.append(fn(match))
        start = match.end()
    parts.append(text[start:])
    return ''.join(parts)
"#;

fn compatible(code: &str) -> Option<String> {
    // Restrict rewrites to complete, single-line statements. No edits to
    // strings, debug interpolation, multiline literals or attribute chains.
    if code.contains("'''") || code.contains("\"\"\"") || code.contains("\\\n") {
        return None;
    }
    let mut source = String::new();
    if code.starts_with("from heapq import heappushpop\n") {
        source.push_str(HEAP);
        source.push_str(code.split_once('\n')?.1);
    } else if code.starts_with("import re\n") {
        let (body, expr) = code.rsplit_once('\n')?;
        let args = expr.strip_prefix("print(re.sub(")?.strip_suffix("))")?;
        let [func] =
            re!(r#"^r?(?:'[^']*'|\"[^\"]*\")\s*,\s*([A-Za-z_]\w*)\s*,\s*\w+(?:\s*,\s*\d+)?$"#)
                .captures(args)?
                .extract()
                .1;
        if !body.lines().any(|l| l.starts_with(&format!("def {func}("))) {
            return None;
        }
        source = format!("{body}\n{SUB}print(__sb_sub({args}))");
    } else {
        // A generator sharing an iterator with other consumers must stay
        // lazy. Identity projections with a scalar predicate need only filter.
        let generator = re!(
            r"^([a-zA-Z_]\w*)\s*=\s*\(\s*(\w+)\s+for\s+(\w+)\s+in\s+(\w+)\s+if\s+(\w+)\s*([<>!=]=?|==)\s*(-?\d+)\s*\)$"
        );
        let mut edited = false;
        for line in code.lines() {
            if let Some(c) = generator.captures(line) {
                let (_, [dest, output, item, iter, pred, op, value]) = c.extract();
                if output != item
                    || item != pred
                    || !code.lines().any(|l| {
                        l.split_once('=')
                            .is_some_and(|(a, b)| a.trim() == iter && b.trim().starts_with("iter("))
                    })
                    || code.contains("filter =")
                {
                    return None;
                }
                source += &format!("{dest} = filter(lambda {item}: {item} {op} {value}, {iter})");
                edited = true;
            } else {
                source += line;
            }
            source.push('\n');
        }
        if !edited {
            return None;
        }
    }
    Some(source)
}

/// A question about what the program works out, where its single closing
/// print statement is that result: "According to this program, how many
/// ...", "How many ... does this script count".
fn narrated(f: &str, code: &str) -> bool {
    re!(r"(?x)
          \baccording\s+to\s+(?:this|the|that)\s+(?:python\s+(?:3\s+)?)?
          (?:program|script|code|snippet|function|simulation)\b
        | \b(?:this|the|that)\s+(?:python\s+(?:3\s+)?)?
          (?:program|script|code|snippet|simulation)(?:\s+below)?\s+
          (?:report|count|find|compute|calculate|give|produce|determine|work\s+out|come\s+up\s+with
            |arrive\s+at|end\s+up\s+with)\b")
    .is_match(f)
        && code.matches("print(").count() == 1
        && code.lines().last().is_some_and(|l| l.starts_with("print("))
}

/// Every variable the program assigns at the top level, also in a chain
/// such as `a = b = 0`.
pub(super) fn assigned(code: &str) -> Vec<&str> {
    let target = re!(
        r"^\s*([A-Za-z_]\w*(?:\s*,\s*[A-Za-z_]\w*)*)\s*(?::[^=\n]+)?(?:[-+*/%|&^]|//|<<|>>)?(=)(?:[^=]|$)"
    );
    let mut names = Vec::new();
    for line in code.lines().filter(|l| !l.starts_with([' ', '\t'])) {
        let mut rest = line;
        while let Some(c) = target.captures(rest) {
            names.extend(
                c.get(1)
                    .into_iter()
                    .flat_map(|m| m.as_str().split(','))
                    .map(str::trim),
            );
            rest = &rest[c.get(2).map_or(rest.len(), |m| m.end())..];
        }
    }
    names
}

/// Whether an expression only changes a list or a dictionary.
pub(super) fn changes(expr: &str) -> bool {
    re!(r"\.(?:append|appendleft|extend|insert|sort|reverse|update|add|remove|discard|clear|rotate)\(")
        .is_match(expr)
}

/// The functions the program defines at the top level.
pub(super) fn defined(code: &str) -> Vec<&str> {
    re!(r"(?m)^def\s+([A-Za-z_]\w*)\s*\(")
        .captures_iter(code)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect()
}

/// The value of an expression once the program has run, in the stated form.
fn valued(code: &str, expr: &str, form: Form, f: &str) -> Option<String> {
    let adapted = compatible(code);
    let code = adapted.as_deref().unwrap_or(code);
    let literal = || exact(&format!("{code}\n{expr}"), Output::Literal);
    match form {
        Form::Array | Form::Object | Form::Json => {
            // As a value it stands apart from anything the program prints.
            let source = format!("{code}\nimport json\njson.dumps({expr})");
            let text = exact(&source, Output::Value)?;
            let value: serde_json::Value = serde_json::from_str(&text).ok()?;
            form.holds(f, &value).then_some(text)
        }
        Form::Integer => literal().filter(|v| v.parse::<i128>().is_ok()),
        Form::Number => {
            literal().filter(|v| v.parse::<i128>().is_ok() || re!(r"^-?\d+\.\d+$").is_match(v))
        }
        Form::Truth => literal().filter(|v| matches!(v.as_str(), "True" | "False")),
        // A string is given as its text, never in its quoted form.
        Form::Text if re!(r"\b(?:string|text|word)\b").is_match(f) => {
            literal().filter(|v| v.starts_with(['\'', '"']))?;
            let text = exact(&format!("{code}\n{expr}"), Output::Value)?;
            form.shows(f, &text).then_some(text)
        }
        _ => None,
    }
}

pub(super) fn solve(ask: &super::Ask) -> Option<String> {
    let (header, code) = (ask.prose, ask.code);
    let lower = header.to_ascii_lowercase();
    let h = lower.as_str();
    if h.contains("chunk") && h.contains("fill in") && h.contains("no short") {
        let c = re!(r"(?i)\b(?:exactly|length|size)\s+(\d+)\s+(?:bytes|items|elements|characters)")
            .captures(h)?;
        let size = c[1].parse::<i64>().ok()?;
        let target = re!(r"(?i)\bfill in\s+(\w+)\b").captures(header)?;
        let (_, [data,i,j,n,k,collection,offset,sign,step])=re!(r"(?x)^\w+\s*=\s*\[\s*(\w+)\[(\w+)\s*:\s*(\w+)\s*\+\s*(\d+)\]\s+for\s+(\w+)\s+in\s+range\(\s*0\s*,\s*len\((\w+)\)\s*([+-])\s*(\w+)\s*,\s*(\d+)\s*\)\s*\]$").captures(code)?.extract();
        if data != collection
            || i != j
            || i != k
            || sign != &target[1]
            || size != n.parse::<i64>().ok()?
            || size == 0
            || step.parse::<u64>().ok()? == 0
        {
            return None;
        }
        // Start + width <= len, and the stop argument of range is exclusive.
        return Some((if offset == "+" { 1 - size } else { size - 1 }).to_string());
    }
    if let Some(c)=re!(r"(?i)how many times does `?(\w+)`? (?:increase|increment) (?:when this runs|during execution)\?").captures(header){
        let name=&c[1];
        let mut updates=0;
        let mut init=0;
        for line in code.lines(){
            let compact=line.split_whitespace().collect::<String>();
            if compact==format!("{name}=0"){init+=1;}
            else if compact==format!("{name}+=1"){updates+=1;}
            else if compact.starts_with(name) && compact.contains('='){return None;}
        }
        if init!=1 || updates==0 || !h.contains("integer"){return None;}
        let value=exact(&format!("{code}\n{name}"),Output::Value)?;
        return Some(value.parse::<u64>().ok()?.to_string());
    }
    // Only the request says what is asked. The story describes the
    // program in words that can mislead.
    let names = assigned(code);
    let prints = code.contains("print(");
    let named =
        super::asked(ask.request, &names).or_else(|| super::sole(ask.request, &names, prints));
    let ask = &ask.about(named);
    let f = ask.f.as_str();
    if ask.altered()
        || f.contains("last line")
        // A program with its own `print` or `json` is not what these sources assume.
        || re!(r"(?m)^\s*(?:def\s+print\b|(?:print|json)\s*=[^=])").is_match(code)
    {
        return None;
    }
    let form = Form::read(&ask.form);
    let shows = ask.shows(false);
    if let Some(expression) = super::composed(ask.request, &names) {
        return (!(shows && prints)).then(|| valued(code, expression, form, &ask.form))?;
    }
    // A question about one variable the program leaves behind.
    if let Some(name) = named {
        // The same words could ask for the variable or for the output.
        if shows && prints {
            return None;
        }
        return valued(code, name, form, &ask.form);
    }
    // A question that writes out one call of a function the program defines.
    let defined = defined(code);
    // "f(3) returns a list. Which one?" names the call before it asks.
    let story =
        re!(r"\)\s+(?:returns|gives|produces|yields)\s+(?:an?|one|some)\s").is_match(ask.story);
    let source = if story && ask.whole && !prints && super::calls(ask.request, &defined).is_empty()
    {
        ask.story
    } else {
        ask.request
    };
    let quoted = super::calls(source, &defined);
    if !quoted.is_empty() {
        let call = super::written(source, &defined)?;
        // The call is answered on its own only where the program does
        // nothing but define things, so that no earlier call changes it.
        let idle = code.lines().all(|line| {
            line.is_empty()
                || line.starts_with([' ', '\t', '#', '@', ')', ']', '}'])
                || ["def ", "import ", "from ", "class "]
                    .iter()
                    .any(|start| line.starts_with(start))
                || re!(r"^[A-Za-z_]\w*\s*=[^=]").is_match(line)
                    && super::calls(line, &defined).is_empty()
        });
        if !idle || prints {
            return None;
        }
        return re!(r"\b(?:returns?|returned|evaluates?|gives?|produces?|yields?|value\s+of|result\s+of|hands?\s+back|what\s+is|what's|comes?\s+(?:back|out)|comput\w+|calculat\w+)\b|\)\s*(?:->|=>?|==|:)?\s*\?")
            .is_match(&source.to_ascii_lowercase())
            .then(|| valued(code, call, form, &ask.form))?;
    }
    if !prints {
        // A program that ends in a bare expression, where the words say so.
        // A last call that only changes a list or a dictionary has no value.
        let closing = super::locate::closing(code, false).filter(|(_, last)| !changes(last));
        if let Some((before, last)) = closing {
            return (super::closes(ask.prose) || ask.whole)
                .then(|| valued(before, last, form, &ask.form))?;
        }
        // "sample is built from ... Evaluate it": the one variable the
        // story introduces.
        let name =
            super::introduced(ask.story, &names).filter(|_| ask.points_back() || ask.whole)?;
        return valued(code, name, form, &ask.form);
    }
    if !(shows || narrated(f, code) || ask.whole) {
        return None;
    }
    // Programs that need no adaptation run as they are.
    let source = compatible(code).unwrap_or_else(|| code.to_owned());
    let value = exact(&source, Output::Printed)?;
    form.shows(&ask.form, &value).then_some(value)
}
