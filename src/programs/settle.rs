//! Decide between candidates that all meet the examples a question states.
//! The requirement in words names a well-known task, which is written out
//! here once in its plainest form. That form has to meet the examples
//! itself, and it settles the question only when exactly one candidate
//! agrees with it on every generated input.
use super::super::pick;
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
    /// A list of integers and the length of a window that fits in it.
    Window,
}

struct Task {
    shape: Shape,
    python: &'static str,
    js: &'static str,
}

const NONE: &str = "";

/// The values of a list, as in "every value in a list of integers".
const EACH: &str = r"exactly\s+one\s+of|(?:(?:each|every|all|the|any|those|only|of)\s+)*(?:values?|numbers?|items?|elements?|entries|integers?|ones?)(?:\s+(?:in|of|from)\s+(?:a|an|the|xs)(?:\s+(?:given|sorted|sorted\s+python))?(?:\s+lists?|\s+arrays?)?(?:\s+of\s+(?:integers|numbers|values))?)?";

const EARLIER: &str = r"(?:(?:all|each|every\s+one|any)\s+)?(?:of\s+)?(?:the\s+)?(?:values|numbers|items|elements|ones|integers)?\s*(?:before|preceding|that\s+(?:come|came)\s+before|coming\s+before)\s+it";

/// Phrases that go with any task and leave it as it is.
const BESIDE: &str = r"|(?:the\s+)?function(?:\s+(?:should|must|has\s+to|needs\s+to))?(?:\s+(?:returns?|gives?|behaves?\s+properly|works?|takes?|is\s+meant\s+to))*|(?:must|should|has\s+to|needs\s+to|will|to)\s+(?:behave\s+properly|work|return|give|be\s+(?:right|correct))|(?:on|for|with|any|every)\s+(?:any|every|all)\s+lists?(?:\s+of\s+(?:integers|numbers))?|including\s+(?:an|the)\s+empty\s+(?:one|list)|(?:the\s+)?empty\s+list\s+included|(?:should|must|has\s+to|will|ought\s+to|needs\s+to)\s+(?:be|return|give)|that\s+(?:is|are)|must|should|which|returns?|gives?|(?:our|my|the|this)\s+[a-z]+\s+(?:code|team|app|report)\s+(?:needs|wants|uses)|test\s+values|(?:in|keeping|preserving)\s+(?:the\s+)?(?:order|original\s+order|input\s+order)|left\s+to\s+right|is\s+meant\s+to|(?:helper|function)\s+that|that|tells?\s+(?:me|us|you)|but|X\s+is\s+X|X\s+(?:is|must\s+be|should\s+be)\s+(?:true|false)|(?:can|to|and)";

/// The task the words describe. Every word has to belong to the phrases
/// that name one task, so "the last occurrence" or "ties are left out" is
/// never taken for the usual thing.
fn task(h: &str) -> Option<Task> {
    let mut found = Vec::new();
    macro_rules! read {
        ($shape:expr, [$($must:expr),+ $(,)?], $more:expr, $python:expr, $js:expr) => {
            if $(form!(r"\b(?:", $must, r")(?:\b|\z)").is_match(h))&&+
                && pick::covered(h, Some(form!(r"\b(?:", $($must, "|",)+ $more, BESIDE, r")(?:\b|\z)")))
            {
                found.push(Task { shape: $shape, python: $python, js: $js });
            }
        };
    }
    const QUOTIENT: &str = r"(?:divid(?:es?|ing)\s+a\s+by\s+b\s+and|(?:(?:the\s+)?(?:exact\s+|true\s+)?quotient\s+)?(?:of\s+)?a\s*/\s*b|the\s+(?:exact\s+|true\s+)?quotient\s+of\s+a\s+(?:and|by)\s+b|(?:a\s+)?rounding\s+division)";
    const DIVISION: &str = r"(?:any|every|all)\s+(?:non-zero\s+|positive\s+|negative\s+)?integers?(?:\s+[ab]\b)?|(?:the\s+)?(?:result|quotient)|however\s+large|of\s+either\s+sign|whatever\s+their\s+signs?|(?:that\s+)?stays\s+in\s+(?:exact\s+)?integer\s+arithmetic|(?:in|with|using)\s+(?:exact\s+)?integer\s+arithmetic(?:\s+only)?|(?:without|with\s+no)\s+floats|with|divid(?:es?|ing)\s+a\s+by\s+b|exact|integer\s+division|ceiling\s+division|floor\s+division|a|b|must\s+equal";
    const NEAREST: &str = r"round(?:s|ed|ing)?\s+(?:it\s+|the\s+(?:result|quotient)\s+)?to\s+the\s+nearest\s+(?:integer|whole\s+number)";
    const TIES: &str = r"(?:with\s+)?(?:an?\s+|the\s+)?(?:exact\s+)?(?:ties|halves|halfway\s+cases|midpoints|quotient\s+(?:that\s+is\s+)?exactly\s+(?:halfway|midway)\s+between\s+two\s+integers)\s+(?:(?:always|are|being)\s+)?(?:go|goes|going|round|rounds|rounded|rounding)\s+";
    macro_rules! ties {
        ($to:literal, $python:literal) => {
            read!(
                Shape::Pair,
                [QUOTIENT, NEAREST, &[TIES, $to].concat()],
                DIVISION,
                $python,
                NONE
            )
        };
    }
    ties!(
        r"(?:up|upwards?|to\s+the\s+(?:larger|higher|greater|upper)(?:\s+(?:one|integer|number|neighbour))?|towards?\s+(?:positive|plus)\s+infinity)",
        "return (2 * a + b) // (2 * b)"
    );
    ties!(
        r"(?:down|downwards?|to\s+the\s+(?:smaller|lower)(?:\s+(?:one|integer|number|neighbour))?|towards?\s+(?:negative|minus)\s+infinity)",
        "return -((b - 2 * a) // (2 * b))"
    );
    ties!(r"away\s+from\s+zero", "s = 1 if (a < 0) == (b < 0) else -1\n    return s * ((2 * abs(a) + abs(b)) // (2 * abs(b)))");
    ties!(r"to\s+(?:the\s+)?(?:nearest\s+)?even(?:\s+(?:one|integer|number|neighbour))?", "q, r = divmod(a, b)\n    d = 2 * abs(r) - abs(b)\n    return q + 1 if d > 0 or d == 0 and q % 2 else q");
    read!(
        Shape::Pair,
        [
            QUOTIENT,
            r"round(?:s|ed|ing)?\s+(?:it\s+|the\s+(?:result|quotient)\s+)?(?:up(?:\s+to\s+the\s+next\s+(?:integer|whole\s+number))?|towards?\s+(?:positive|plus)\s+infinity)"
        ],
        DIVISION,
        "return -(-a // b)",
        NONE
    );
    read!(
        Shape::Pair,
        [
            QUOTIENT,
            r"round(?:s|ed|ing)?\s+(?:it\s+|the\s+(?:result|quotient)\s+)?(?:down|towards?\s+(?:negative|minus)\s+infinity)"
        ],
        DIVISION,
        "return a // b",
        NONE
    );
    read!(
        Shape::Pair,
        [
            QUOTIENT,
            r"round(?:s|ed|ing)?\s+(?:it\s+|the\s+(?:result|quotient)\s+)?towards?\s+zero|with\s+(?:any|the)\s+fractional\s+part\s+(?:dropped|cut\s+off|discarded|removed)"
        ],
        DIVISION,
        "q = abs(a) // abs(b)\n    return q if (a < 0) == (b < 0) else -q",
        NONE
    );
    read!(
        Shape::Mixed,
        [
            r"whether\s+b\s+(?:occurs|appears|is|is\s+contained)\s+in\s+(?:a|an|the)(?:\s+javascript)?(?:\s+(?:array|list))?",
            r"(?:and\s+|but\s+)?(?:treating|treats|counting|counts)\s+nan\s+as\s+equal\s+to\s+(?:nan|itself)"
        ],
        r"comparing\s+without\s+(?:any\s+)?type\s+conversion|with\s+strict\s+equality|a|b",
        NONE,
        "return a.some(v => v === b || (v !== v && b !== b));"
    );
    // "Every value that is strictly larger than all the values before it".
    const KEEPS: &str = r"(?:keeps?|picks?\s+out|lists?|collects?|selects?|returns?|gives?)";
    const LARGER: &str = r"(?:strictly\s+)?(?:larger|greater|bigger|higher)\s+than\s+";
    const TIED: &str = r"(?:at\s+least\s+as\s+(?:large|big|high|great)\s+as|(?:larger|greater|bigger|higher)\s+than\s+or\s+equal\s+to)\s+";
    const FIRST: &str =
        r"|the\s+first\s+value\s+always\s+(?:qualifies|counts|stays|is\s+kept)|a|in\s+order";
    read!(Shape::List, [KEEPS, &[LARGER, EARLIER].concat()], &[EACH, FIRST].concat(), "out = []\n    for x in a:\n        if not out or x > out[-1]:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.length || x > out[out.length - 1]) out.push(x); return out;");
    read!(Shape::List, [KEEPS, &[TIED, EARLIER].concat()], &[EACH, FIRST].concat(), "out = []\n    for x in a:\n        if not out or x >= out[-1]:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.length || x >= out[out.length - 1]) out.push(x); return out;");
    // Neighbours are a different task from repeats anywhere.
    read!(Shape::List, [r"(?:collapses?|squeezes?|reduces?|shrinks?|merges?|squashes)\s+(?:each|every|all)\s+runs?\s+of\s+(?:equal|identical|the\s+same|repeated)\s+(?:values?|numbers?|items?|elements?|integers?)\s+(?:down\s+)?(?:in)?to\s+(?:a\s+single|one|a|a\s+single\s+copy\s+of\s+the)\s*(?:value|number|item|element|integer|copy|one)?"], "a", "out = []\n    for x in a:\n        if not out or out[-1] != x:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.length || out[out.length - 1] !== x) out.push(x); return out;");
    read!(Shape::List, [r"(?:drops?|removes?|deletes?)\s+(?:the\s+|all\s+|any\s+)?(?:duplicates|repeats|duplicate\s+(?:values|items)|repeated\s+(?:values|items))", r"(?:and\s+|but\s+)?(?:keeps?|keeping)\s+(?:only\s+)?the\s+first\s+(?:occurrence|copy|appearance)(?:\s+of\s+(?:each|every)(?:\s+(?:value|item|one))?)?"], "from\\s+(?:a|the)\\s+list|a", "out = []\n    for x in a:\n        if x not in out:\n            out.append(x)\n    return out", "const out = []; for (const x of a) if (!out.includes(x)) out.push(x); return out;");
    // Counting in a sorted list, and the place of the first value that fits.
    const COUNT: &str = r"(?:reports?|returns?|gives?|counts?|tells?|says?)\s+how\s+many\s+(?:values|numbers|items|elements|integers)\s+(?:of|in)\s+(?:a|an|the)(?:\s+sorted)?(?:\s+(?:list|array))?(?:\s+of\s+(?:integers|numbers))?\s+(?:are|is)\s+";
    const PLACE: &str = r"(?:returns?|gives?|finds?|reports?)\s+the\s+(?:index|position)\s+of\s+the\s+first\s+(?:value|number|item|element|integer)\s+(?:(?:of|in)\s+(?:a|an|the)(?:\s+sorted)?(?:\s+(?:list|array))?(?:\s+of\s+(?:integers|numbers))?\s+)?(?:(?:that|which)\s+is\s+)?";
    const LEAST: &str = r"(?:at\s+least|(?:greater|larger)\s+than\s+or\s+equal\s+to|not\s+(?:less|smaller)\s+than)\s+b";
    const ABOVE: &str = r"(?:strictly\s+)?(?:greater|larger|bigger|more)\s+than\s+b|above\s+b";
    const BELOW: &str = r"(?:strictly\s+)?(?:less|smaller|lower)\s+than\s+b|below\s+b";
    const MOST: &str = r"at\s+most\s+b|(?:less|smaller)\s+than\s+or\s+equal\s+to\s+b";
    macro_rules! sorted {
        ($what:expr, $than:expr, $python:literal, $js:literal) => {
            read!(
                Shape::Sorted,
                [&[$what, "(?:", $than, ")"].concat()],
                r"in\s+a\s+sorted\s+(?:list|array)|a|b",
                $python,
                $js
            )
        };
    }
    sorted!(
        COUNT,
        LEAST,
        "return sum(1 for x in a if x >= b)",
        "return a.filter(x => x >= b).length;"
    );
    sorted!(
        COUNT,
        ABOVE,
        "return sum(1 for x in a if x > b)",
        "return a.filter(x => x > b).length;"
    );
    sorted!(
        COUNT,
        BELOW,
        "return sum(1 for x in a if x < b)",
        "return a.filter(x => x < b).length;"
    );
    sorted!(
        COUNT,
        MOST,
        "return sum(1 for x in a if x <= b)",
        "return a.filter(x => x <= b).length;"
    );
    sorted!(
        PLACE,
        LEAST,
        "return sum(1 for x in a if x < b)",
        "return a.filter(x => x < b).length;"
    );
    sorted!(
        PLACE,
        ABOVE,
        "return sum(1 for x in a if x <= b)",
        "return a.filter(x => x <= b).length;"
    );
    // The extreme of each run of `b` neighbours.
    const WINDOW: &str = r"\s+(?:value\s+)?(?:of|in)\s+(?:each|every)\s+(?:length-b\s+window|window\s+of\s+(?:length\s+|size\s+)?b(?:\s+(?:items|values|numbers|elements|neighbours))?)(?:\s+(?:of|in)\s+(?:a\s+list|the\s+list|a\b))?";
    const SPAN: &str =
        r"any\s+X\s*<=\s*b\s*<=\s*X|any\s+list\s+of\s+integers|a|and|gives?|returns?";
    read!(
        Shape::Window,
        [&[r"the\s+(?:maximum|largest|highest|greatest)", WINDOW].concat()],
        SPAN,
        "return [max(a[i:i + b]) for i in range(len(a) - b + 1)]",
        NONE
    );
    read!(
        Shape::Window,
        [&[r"the\s+(?:minimum|smallest|lowest|least)", WINDOW].concat()],
        SPAN,
        "return [min(a[i:i + b]) for i in range(len(a) - b + 1)]",
        NONE
    );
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
        Shape::Window => [
            "[7]",
            "[2, 2, 2]",
            "[1, 2, 3, 4, 5]",
            "[5, 4, 3, 2, 1]",
            "[4, 2, 2, 5, 1, 3]",
            "[0, 5, 0, 5, 0]",
            "[9, 1, 9, 1, 1, 9]",
            "[3, -1, -4, 1, -5, 9, 2, -6]",
        ]
        .iter()
        .flat_map(|l| (1..=l.split(',').count()).map(move |k| format!("({l}, {k})")))
        .collect(),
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

/// The one function a program defines, with its parameters.
fn single(lang: &str, template: &str) -> Option<(String, Vec<String>)> {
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
    let params = c
        .get(2)
        .or(c.get(4))?
        .as_str()
        .split(',')
        .map(|p| p.split(':').next().unwrap_or(p).trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect();
    Some((name, params))
}

/// The position of the one candidate that does what the words ask.
pub(super) fn decide(
    lang: &str,
    header: &str,
    examples: &Examples,
    template: &str,
    options: &[&str],
) -> Option<usize> {
    let Examples::Values(values) = examples else {
        return None;
    };
    let (name, params) = single(lang, template)?;
    let checks = ordering(lang, header, values, template, &name, params.len(), options)
        .or_else(|| described(lang, header, values, template, &name, &params, options))?;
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
    header: &str,
    values: &[(String, String)],
    template: &str,
    name: &str,
    params: &[String],
    options: &[&str],
) -> Option<Vec<Check>> {
    let named = params.iter().map(String::as_str).collect::<Vec<_>>();
    let task = task(&pick::renamed(header, name, &named))?;
    let arity = params.len();
    let python = lang == "python";
    let body = if python { task.python } else { task.js };
    if body.is_empty() || arity != if task.shape == Shape::List { 1 } else { 2 } {
        return None;
    }
    let params = if arity == 1 { "a" } else { "a, b" };
    let inputs = inputs(task.shape, &header.to_ascii_lowercase()).join(", ");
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
    header: &str,
    values: &[(String, String)],
    template: &str,
    name: &str,
    arity: usize,
    options: &[&str],
) -> Option<Vec<Check>> {
    let h = &header.to_ascii_lowercase();
    // The words have to speak of the best that any order can reach, and not
    // of an order that is given.
    let any = re!(
        r"(?x)\b(?:smallest|lowest|least|minimum|minimal|fewest|cheapest|shortest|largest|highest|most|maximum|maximal|greatest|biggest|best)\b
          [^.;]*\b(?:any|every|choosing|choose|chosen|best|whatever|possible|all)\b[^.;]*\b(?:orders?|ordering|orderings|sequences?|arrangements?|permutations?)\b"
    );
    let given = re!(
        r"(?x)\b(?:first|last|second|third|next|earliest|latest|average|random\w*|median|except|unless|without|sorted|given\s+order|same\s+order|input\s+order|listed\s+order|order\s+given|order\s+listed|in\s+(?:the\s+)?order\s+of|by\s+(?:the\s+|their\s+|its\s+)?(?:\w+\s+)?(?:time|length|size|weight|value|due|deadline|name|price|cost|fee))\b"
    );
    if !any.is_match(h) || given.is_match(h) {
        return None;
    }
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
