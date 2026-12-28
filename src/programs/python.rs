use super::vm::{evaluate, Output};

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

// The standard heapq algorithms, statement for statement. Programs can
// print the list itself, so the layout must match and not just the order
// in which items leave.
const HEAPQ: &str = r#"def __sb_siftdown(heap, startpos, pos):
    newitem = heap[pos]
    while pos > startpos:
        parentpos = (pos - 1) >> 1
        parent = heap[parentpos]
        if newitem < parent:
            heap[pos] = parent
            pos = parentpos
            continue
        break
    heap[pos] = newitem
def __sb_siftup(heap, pos):
    endpos = len(heap)
    startpos = pos
    newitem = heap[pos]
    childpos = 2 * pos + 1
    while childpos < endpos:
        rightpos = childpos + 1
        if rightpos < endpos and not heap[childpos] < heap[rightpos]:
            childpos = rightpos
        heap[pos] = heap[childpos]
        pos = childpos
        childpos = 2 * pos + 1
    heap[pos] = newitem
    __sb_siftdown(heap, startpos, pos)
def __sb_heappush(heap, item):
    heap.append(item)
    __sb_siftdown(heap, 0, len(heap) - 1)
def __sb_heappop(heap):
    lastelt = heap.pop()
    if heap:
        returnitem = heap[0]
        heap[0] = lastelt
        __sb_siftup(heap, 0)
        return returnitem
    return lastelt
def __sb_heapreplace(heap, item):
    returnitem = heap[0]
    heap[0] = item
    __sb_siftup(heap, 0)
    return returnitem
def __sb_heappushpop(heap, item):
    if heap and heap[0] < item:
        item, heap[0] = heap[0], item
        __sb_siftup(heap, 0)
    return item
def __sb_heapify(x):
    for i in reversed(range(len(x) // 2)):
        __sb_siftup(x, i)
def __sb_nlargest(n, iterable, key=None):
    return sorted(iterable, key=key, reverse=True)[:n]
def __sb_nsmallest(n, iterable, key=None):
    return sorted(iterable, key=key)[:n]
"#;

/// Bind the heapq functions a program imports to the definitions above.
/// Every mention of the module must be an import or a call that is rewritten.
fn heap(code: &str) -> Option<String> {
    const NAMES: [&str; 7] = [
        "heappush",
        "heappop",
        "heapify",
        "heapreplace",
        "heappushpop",
        "nlargest",
        "nsmallest",
    ];
    let call =
        re!(r"\bheapq\.(heappush|heappop|heapify|heapreplace|heappushpop|nlargest|nsmallest)\(");
    let mut source = String::from(HEAPQ);
    let mut imports = 0;
    for line in code.lines() {
        if line == "import heapq" {
            imports += 1;
        } else if let Some(list) = line.strip_prefix("from heapq import ") {
            for name in list.split(',').map(str::trim) {
                if !NAMES.contains(&name) {
                    return None;
                }
                source += &format!("{name} = __sb_{name}\n");
            }
            imports += 1;
        } else {
            source += &call.replace_all(line, "__sb_$1(");
            source.push('\n');
        }
    }
    (imports > 0 && code.matches("heapq").count() == imports + call.find_iter(code).count())
        .then_some(source)
}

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
    } else if code.contains("heapq") {
        source = heap(code)?;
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

pub(super) fn solve(header: &str, h: &str, code: &str) -> Option<String> {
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
        let value=evaluate(&format!("{code}\n{name}"),Output::Value)?;
        return Some(value.parse::<u64>().ok()?.to_string());
    }
    let hypothetical = h.contains(" if ")
        || [
            "last line",
            "first line",
            "before ",
            "would ",
            "skip ",
            "without ",
        ]
        .iter()
        .any(|x| h.contains(x));
    let printing = ["print", "report", "output", "display"]
        .iter()
        .any(|x| h.contains(x));
    // A question about one variable the program leaves behind.
    let names = re!(r"(?m)^([A-Za-z_]\w*)(?:\s*,\s*[A-Za-z_]\w*)*\s*(?:[-+*/%|&^]|//|<<|>>)?=[^=]")
        .captures_iter(code)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect::<Vec<_>>();
    if let (Some(name), false, false) = (super::asked(header, &names), printing, hypothetical) {
        let adapted = compatible(code);
        let code = adapted.as_deref().unwrap_or(code);
        if h.contains("json") {
            let source = format!("{code}\nimport json\nprint(json.dumps({name}))");
            let text = evaluate(&source, Output::Printed)?;
            let value: serde_json::Value = serde_json::from_str(&text).ok()?;
            let fits = match &value {
                serde_json::Value::Array(items) => {
                    !h.contains("json object")
                        && (!h.contains("integers") || items.iter().all(|v| v.is_i64()))
                }
                serde_json::Value::Object(_) => !h.contains("json array"),
                _ => false,
            };
            return fits.then_some(text);
        }
        if h.contains("integer") || h.contains("digits") {
            let value = evaluate(&format!("{code}\n{name}"), Output::Literal)?;
            return value.parse::<i128>().is_ok().then_some(value);
        }
        return None;
    }
    if !printing || !code.contains("print(") || hypothetical {
        return None;
    }
    // Programs that need no adaptation run as they are.
    let source = compatible(code).unwrap_or_else(|| code.to_owned());
    let value = evaluate(&source, Output::Printed)?;
    if value.trim() != value || value.contains('\n') || value.is_empty() {
        return None;
    }
    let integers = || value.split(' ').all(|v| v.parse::<i128>().is_ok());
    if h.contains("json") {
        let parsed: serde_json::Value = serde_json::from_str(&value).ok()?;
        if h.contains("json array") && !parsed.is_array()
            || h.contains("json object") && !parsed.is_object()
        {
            return None;
        }
    } else if h.contains("integers") || h.contains("numbers") {
        let count = ["two", "three", "four", "five", "six"]
            .iter()
            .position(|n| {
                h.contains(&format!("{n} integers"))
                    || h.contains(&format!("{n} numbers"))
                    || h.contains(&format!("{n} printed integers"))
            })
            .map(|i| i + 2);
        if !integers() || count.is_some_and(|n| value.split(' ').count() != n) {
            return None;
        }
    } else if h.contains("integer") || h.contains("digits") || h.contains("number") {
        if value.parse::<i128>().is_err() {
            return None;
        }
    } else if !["line", "output", "string", "exactly", "text"]
        .iter()
        .any(|x| h.contains(x))
    {
        return None;
    }
    Some(value)
}
