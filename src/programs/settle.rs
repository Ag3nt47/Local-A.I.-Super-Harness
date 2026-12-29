//! Decide between candidates that all meet the examples a question states.
//! The requirement in words names a well-known task, which is written out
//! here once in its plainest form. That form has to meet the examples
//! itself, and it settles the question only when exactly one candidate
//! agrees with it on every generated input.
use super::{check_js, check_python, verdicts, vm, Check, Examples};

/// What the generated arguments look like.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// Two integers, the second not zero.
    Pair,
    /// One list of integers.
    List,
    /// A sorted list of integers and a value to look for.
    Sorted,
    /// A list of mixed plain values and a value to look for.
    Mixed,
}

struct Task {
    shape: Shape,
    python: &'static str,
    js: &'static str,
}

const NONE: &str = "";

/// The task the words describe. Two readings leave it open.
fn task(h: &str) -> Option<Task> {
    let has = |pattern: &crate::harness::pattern::Regex| pattern.is_match(h);
    let mut found = Vec::new();
    let mut add = |shape, python, js| found.push(Task { shape, python, js });
    if has(re!(r"\bnearest\b|\bround")) && has(re!(r"\bhalf|\btie|\bmid(?:way|point)|\.5\b")) {
        // Where a quotient exactly between two integers goes.
        if has(re!(r"\baway\s+from\s+zero\b")) {
            add(Shape::Pair, "s = 1 if (a < 0) == (b < 0) else -1\n    return s * ((2 * abs(a) + abs(b)) // (2 * abs(b)))", NONE);
        } else if has(re!(r"\beven\b")) {
            add(Shape::Pair, "q, r = divmod(a, b)\n    d = 2 * abs(r) - abs(b)\n    return q + 1 if d > 0 or d == 0 and q % 2 else q", NONE);
        } else if has(re!(
            r"\b(?:larger|greater|higher|bigger|upper|upwards?|up)\b|\btowards?\s+(?:positive|plus)\s+infinity\b"
        )) && !has(re!(r"\b(?:smaller|lower|downwards?|down)\b"))
        {
            add(Shape::Pair, "return (2 * a + b) // (2 * b)", NONE);
        }
    } else if has(re!(r"\bquotient\b|\bdivi(?:de|sion)|\ba\s*/\s*b\b|\bround")) {
        let up = has(re!(
            r"\bround\w*\s+up\b|\bceil\w*|\btowards?\s+(?:positive|plus)\s+infinity\b"
        ));
        let down = has(re!(
            r"\bround\w*\s+down\b|\bfloor|\btowards?\s+(?:negative|minus)\s+infinity\b"
        ));
        let cut = has(re!(
            r"\btowards?\s+zero\b|\btruncat|\bfraction\w*\s+(?:part\s+)?(?:is\s+)?(?:dropped|discarded|cut|removed|thrown)"
        ));
        match (up, down, cut) {
            (true, false, false) => add(Shape::Pair, "return -(-a // b)", NONE),
            (false, true, false) => add(Shape::Pair, "return a // b", NONE),
            (false, false, true) => add(
                Shape::Pair,
                "q = abs(a) // abs(b)\n    return q if (a < 0) == (b < 0) else -q",
                NONE,
            ),
            _ => (),
        }
    }
    if has(re!(r"\bnan\b"))
        && has(re!(
            r"\b(?:occurs?|contains?|includes?|membership|present|appears?|is\s+in|in\s+the\s+(?:array|list))\b"
        ))
    {
        add(
            Shape::Mixed,
            NONE,
            "return a.some(v => v === b || (v !== v && b !== b));",
        );
    }
    // "larger than all the values before it", "a new maximum".
    if has(re!(
        r"\b(?:larger|greater|bigger|higher)\s+than\s+(?:all|every\w*|each|any\w*)\b[^.;]{0,40}\b(?:before|earlier|preced\w+|previous|so\s+far)\b|\bnew\s+(?:maximum|record|high)"
    )) {
        if has(re!(
            r"\bat\s+least\s+as\b|\bor\s+equal|\bequals?\s+(?:it|to)\b|\bties?\b"
        )) {
            add(Shape::List, "out = []\n    for x in a:\n        if not out or x >= out[-1]:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.length || x >= out[out.length - 1]) out.push(x); return out;");
        } else {
            add(Shape::List, "out = []\n    for x in a:\n        if not out or x > out[-1]:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.length || x > out[out.length - 1]) out.push(x); return out;");
        }
    }
    // Neighbours are a different task from repeats anywhere.
    if has(re!(
        r"\bruns?\b|\bconsecutive\b|\badjacent\b|\bneighbou?r\w*|\bin\s+a\s+row\b|\bback[\s-]to[\s-]back\b"
    )) {
        if has(re!(
            r"\b(?:collaps|squash|squeez|compress|reduc|shrink|merg|dedup|drop|remov|keep)\w*"
        )) && has(re!(r"\b(?:equal|same|identical|repeat\w*|duplicate\w*)\b"))
        {
            add(Shape::List, "out = []\n    for x in a:\n        if not out or out[-1] != x:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.length || out[out.length - 1] !== x) out.push(x); return out;");
        }
    } else if has(re!(
        r"\bduplicate|\brepeat|\bdistinct\b|\bunique\b|\bonly\s+once\b|\bfirst\s+(?:occurrence|appearance|copy)\b"
    )) {
        add(Shape::List, "out = []\n    for x in a:\n        if x not in out:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.includes(x)) out.push(x); return out;");
    }
    if has(re!(r"\bsorted\b|\bascending\b|\bbinary\s+search\b"))
        && has(re!(
            r"\bfirst\b|\bleftmost\b|\bindex\b|\bposition\b|\bhow\s+many\b|\binsert"
        ))
    {
        let least = has(re!(
            r">=|\bat\s+least\b|\bnot?\s+(?:less|smaller|lower|below)\b|\bgreater\s+than\s+or\s+equal|\bor\s+(?:more|above)\b"
        ));
        let above = has(re!(
            r"(?:^|[^-=>])>\s*[a-z]|\bstrictly\s+(?:greater|larger|bigger|above)\b|\b(?:greater|larger|bigger)\s+than\b|\bexceed"
        )) && !has(re!(r"\bthan\s+or\s+equal"));
        match (least, above) {
            (true, false) => add(
                Shape::Sorted,
                "return sum(1 for x in a if x < b)",
                "return a.filter(x => x < b).length;",
            ),
            (false, true) => add(
                Shape::Sorted,
                "return sum(1 for x in a if x <= b)",
                "return a.filter(x => x <= b).length;",
            ),
            _ => (),
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

/// Arguments of the given shape, within what the words allow.
fn inputs(shape: Shape, h: &str) -> Vec<String> {
    let every = re!(r"\b(?:any|every|all|whatever|always|no\s+matter|however|arbitrary|general)\b")
        .is_match(h);
    let empty = every || h.contains("empty");
    let positive = re!(r"\bpositive\s+(?:int|num|val|whole)|\bpositive\s+[a-z]\b").is_match(h);
    let signed = !positive
        && !re!(r"\bnon-?negative\b|\bnatural\b").is_match(h)
        && (every || re!(r"\bnegative\b|\bsign|\(-\d|,\s*-\d").is_match(h));
    match shape {
        Shape::Pair => {
            let mut pairs = Vec::new();
            let start = i32::from(positive);
            for a in start..=8 {
                for b in 1..=4 {
                    pairs.push(format!("({a}, {b})"));
                }
            }
            if signed {
                for a in 1..=6 {
                    for b in 1..=4 {
                        pairs.push(format!("(-{a}, {b})"));
                        pairs.push(format!("({a}, -{b})"));
                        pairs.push(format!("(-{a}, -{b})"));
                    }
                }
            }
            if every {
                pairs.push("(10 ** 30 + 1, 3)".into());
                pairs.push("(10 ** 30 + 5, 10)".into());
            }
            pairs
        }
        Shape::List => {
            let mut lists = vec![
                "[1]",
                "[2, 2]",
                "[1, 2, 3, 4]",
                "[4, 3, 2, 1]",
                "[3, 1, 4, 4, 2, 6, 5]",
                "[1, 1, 2, 2, 1, 1]",
                "[5, 5, 5]",
                "[2, 1, 2, 1, 3, 3]",
                "[7, 1, 7, 3, 9, 9, 10, 2]",
            ];
            if empty {
                lists.push("[]");
            }
            if !positive {
                lists.push("[0, 0, 1, 0]");
            }
            if signed {
                lists.push("[-3, -5, -1, -1, 0, -2]");
            }
            lists.into_iter().map(|l| format!("({l},)")).collect()
        }
        Shape::Sorted => {
            let mut lists = vec![
                "[4]",
                "[2, 4]",
                "[1, 3, 5]",
                "[2, 2, 2]",
                "[1, 3, 3, 3, 7, 9, 9]",
            ];
            if empty {
                lists.push("[]");
            }
            lists
                .iter()
                .flat_map(|l| (0..=10).map(move |t| format!("({l}, {t})")))
                .collect()
        }
        Shape::Mixed => [
            "[]",
            "[0]",
            "[NaN]",
            "[1, NaN, 'a']",
            "['1', 2, null]",
            "[undefined, false, '']",
        ]
        .iter()
        .flat_map(|l| {
            [
                "0",
                "1",
                "NaN",
                "'1'",
                "null",
                "undefined",
                "false",
                "''",
                "'a'",
                "2",
            ]
            .map(|x| format!("({l}, {x})"))
        })
        .collect(),
    }
}

/// The one function a program defines, with its number of parameters.
fn single(lang: &str, template: &str) -> Option<(String, usize)> {
    let definition = if lang == "python" {
        re!(r"(?m)^def\s+([A-Za-z_]\w*)\s*\(([^)=*]*)\)\s*(?:->[^:\n]+)?:")
    } else {
        re!(
            r"(?m)^(?:function\s+([A-Za-z_$][\w$]*)\s*\(([^)={]*)\)|(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*\(([^)={]*)\)\s*=>)"
        )
    };
    let mut all = definition.captures_iter(template);
    let c = all.next()?;
    if all.next().is_some() {
        return None;
    }
    let name = c.get(1).or(c.get(3))?.as_str().to_owned();
    let count = c
        .get(2)
        .or(c.get(4))?
        .as_str()
        .split(',')
        .filter(|p| !p.trim().is_empty())
        .count();
    Some((name, count))
}

/// The position of the one candidate that does what the words ask.
pub(super) fn decide(
    lang: &str,
    h: &str,
    examples: &Examples,
    template: &str,
    options: &[&str],
) -> Option<usize> {
    let Examples::Values(values) = examples else {
        return None;
    };
    let (name, arity) = single(lang, template)?;
    let checks = ordering(lang, h, values, template, &name, arity, options)
        .or_else(|| described(lang, h, values, template, &name, arity, options))?;
    let mut found = None;
    for (i, met) in verdicts(checks)?.into_iter().enumerate() {
        match met? {
            true if found.is_some() => return None,
            true => found = Some(i),
            false => (),
        }
    }
    found
}

/// Checks of each candidate against the plain form of the task. The form
/// has to meet the stated examples first.
fn described(
    lang: &str,
    h: &str,
    values: &[(String, String)],
    template: &str,
    name: &str,
    arity: usize,
    options: &[&str],
) -> Option<Vec<Check>> {
    let task = task(h)?;
    let python = lang == "python";
    let body = if python { task.python } else { task.js };
    if body.is_empty() || arity != if task.shape == Shape::List { 1 } else { 2 } {
        return None;
    }
    let params = if arity == 1 { "a" } else { "a, b" };
    let inputs = inputs(task.shape, h).join(", ");
    let equal = |(got, want): &(String, String)| {
        if python {
            format!("({got}) == ({want})")
        } else {
            format!("JSON.stringify({got}) === JSON.stringify({want})")
        }
    };
    let met = values
        .iter()
        .map(equal)
        .collect::<Vec<_>>()
        .join(if python { " and " } else { " && " });
    if python {
        let reference = format!("def __sb_ref({params}):\n    {body}\n");
        let own = check_python(format!("{reference}{name} = __sb_ref\nbool({met})"))?;
        if verdicts(vec![own])? != [Some(true)] {
            return None;
        }
        options
            .iter()
            .map(|option| {
                let patched = super::bounded(lang, &template.replace("___", option));
                let mut check = check_python(format!(
                    "{patched}\n{reference}def __sb_met():\n    try:\n        for p in [{inputs}]:\n            if {name}(*p) != __sb_ref(*p):\n                return False\n        return True\n    except {}:\n        return False\n__sb_met()",
                    super::DATA_ERRORS
                ))?;
                check.mode |= vm::EXACT;
                Some(check)
            })
            .collect()
    } else {
        let reference = format!("const __sbRef = ({params}) => {{ {body} }};\n");
        let own = check_js(format!("{reference}const {name} = __sbRef;\n({met})"), 0)?;
        if verdicts(vec![own])? != [Some(true)] {
            return None;
        }
        // Argument tuples are arrays here.
        let inputs = inputs
            .replace('(', "[")
            .replace(",)", "]")
            .replace(')', "]");
        options
            .iter()
            .map(|option| {
                let patched = super::bounded(lang, &template.replace("___", option));
                check_js(
                    format!("{patched}\n{reference};(() => {{ try {{ return [{inputs}].every(p => JSON.stringify({name}(...p)) === JSON.stringify(__sbRef(...p))); }} catch (e) {{ if (e instanceof ReferenceError) throw e; return false; }} }})()"),
                    0,
                )
            })
            .collect()
    }
}

/// A program that goes through its input in the order of a sort key, and
/// has to reach the best result any order gives. Checks of each candidate
/// against the best over every order of a few small inputs.
fn ordering(
    lang: &str,
    h: &str,
    values: &[(String, String)],
    template: &str,
    name: &str,
    arity: usize,
    options: &[&str],
) -> Option<Vec<Check>> {
    let sorted = re!(r"\bsorted\(\s*(\w+)\s*,\s*key\s*=\s*___\s*\)");
    let c = sorted.captures(template).filter(|_| lang == "python")?;
    let [(call, want)] = values else {
        return None;
    };
    let items = call
        .strip_prefix(name)?
        .strip_prefix("([")?
        .strip_suffix("])")?;
    // Items of two small whole numbers, as in the example.
    if arity != 1 || !re!(r"^(?:\(\d{1,2},\s*\d{1,2}\)(?:,\s*)?){2,5}$").is_match(items) {
        return None;
    }
    let free = sorted.replace(template, format!("list({})", &c[1]));
    let free = re!(r"(?m)^def\s+\w+").replace(&free, "def __sb_free");
    let all = format!("from itertools import permutations as __sb_all\n{free}\n");
    // The example shows whether the least or the most is wanted, and the
    // words have to agree.
    let best = |pick: &str| {
        check_python(format!(
            "{all}{pick}([__sb_free(o) for o in __sb_all([{items}])]) == ({want})"
        ))
    };
    let pick = match verdicts(vec![best("min")?, best("max")?])?[..] {
        [Some(true), Some(false)]
            if re!(r"\b(?:smallest|lowest|least|minimum|minimal|minimi[sz]\w*|fewest|cheapest|shortest)\b")
                .is_match(h) =>
        {
            "min"
        }
        [Some(false), Some(true)]
            if re!(r"\b(?:largest|highest|most|maximum|maximal|maximi[sz]\w*|greatest|biggest|best)\b")
                .is_match(h) =>
        {
            "max"
        }
        _ => return None,
    };
    // Where the second number always follows the first, it may be an end.
    let spans = re!(r"\((\d+),\s*(\d+)\)").captures_iter(items).all(|c| {
        let number = |i| {
            c.get(i)
                .and_then(|m: regex::Match| m.as_str().parse::<u32>().ok())
        };
        number(1) < number(2)
    });
    // Fixed small items, mixed so that every simple key is wrong somewhere.
    const FIRST: [u32; 32] = [
        3, 1, 4, 1, 5, 2, 6, 3, 2, 7, 1, 5, 4, 2, 3, 6, 1, 2, 8, 3, 5, 1, 4, 2, 7, 3, 1, 6, 2, 5,
        9, 4,
    ];
    const SECOND: [u32; 32] = [
        4, 9, 2, 7, 1, 8, 3, 5, 2, 6, 1, 9, 7, 3, 8, 2, 5, 4, 6, 1, 3, 7, 9, 5, 2, 8, 4, 1, 6, 3,
        7, 5,
    ];
    let cases = FIRST
        .chunks(4)
        .zip(SECOND.chunks(4))
        .map(|(a, b)| {
            let row = a
                .iter()
                .zip(b)
                .map(|(a, b)| format!("({a}, {})", if spans { a + b } else { *b }))
                .collect::<Vec<_>>();
            format!("[{}]", row.join(", "))
        })
        .collect::<Vec<_>>()
        .join(", ");
    options
        .iter()
        .map(|option| {
            let patched = template.replace("___", option);
            let mut check = check_python(format!(
                "{patched}\n{all}all([{name}(c) == {pick}([__sb_free(o) for o in __sb_all(c)]) for c in [{cases}]])"
            ))?;
            check.mode |= vm::EXACT;
            Some(check)
        })
        .collect()
}
