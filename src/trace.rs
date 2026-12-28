//! A closed expression grammar for short, output-only code questions.
//! Unsupported syntax, types or formatting requests fall through to the model.
use regex::Regex;
use std::sync::LazyLock;

const MAX_ITEMS: usize = 256;
const MAX_DEPTH: u8 = 24;

pub(super) fn solve(task: &str) -> Option<String> {
    if task.len() > 4096 || !task.is_ascii() {
        return None;
    }
    // A lone carriage return can terminate a statement in either language.
    if task.contains('\r') && task.replace("\r\n", "\n").contains('\r') {
        return None;
    }
    static QUESTION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?ix-u) ^what\s+(?:does|will|is\s+the\s+output\s+of)\s+
        (?:this|the(?:\s+following)?)\s+
        (?:(python3?|javascript|js)\s+)?
        (?:(?:code|snippet|program|function)\b\s*)?
        (?:(print|log|output)|return\s+for\s+([a-z_]\w*)\s*\(([-0-9,\x20]*)\))?$",
        )
        .unwrap()
    });
    static ONLY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?ix-u) (?:^|\s+)(?:(?:reply|answer|respond|return|give|provide|output)(?:\s+with)?\s+)?
        (?:(?:just|only)\s+(?:with\s+)?(?:the\s+|a\s+)?(?:output|result|answer|value|number|integer)|
           (?:the\s+)?(?:output|result|answer|value|number|integer)\s+only)
        (?:[.!:](?:\s+|$)|\n|$)",
        )
        .unwrap()
    });
    static INLINE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"(?is)^what\s+(?:does|will|is\s+the\s+output\s+of)\s+(`?(?:print\s*\(|console\.log\s*\().*\);?`?)(?:\s+(print|output|log))?\?$"
    ).unwrap()
    });
    let instruction = ONLY.find(task)?;
    let format = instruction.as_str().to_ascii_lowercase();
    let head = task[..instruction.start()].trim();
    let tail = task[instruction.end()..].trim();
    let request = if head.is_empty() {
        tail.to_owned()
    } else if tail.is_empty() {
        head.to_owned()
    } else if head.ends_with('?') || head.ends_with(':') {
        format!("{head}\n{tail}")
    } else {
        return None;
    };
    let question = request.split_once('?').and_then(|(text, code)| {
        let q = QUESTION.captures(text.trim())?;
        (q.get(3).is_some()
            || q.get(2).is_some()
            || text.to_ascii_lowercase().contains("output of"))
        .then_some((q, code))
    });
    let (lang, verb, call, code) = if let Some((q, code)) = question {
        (q.get(1), q.get(2), q.get(3).zip(q.get(4)), code.trim())
    } else if let Some(q) = INLINE.captures(&request) {
        if q.get(2).is_none()
            && !request
                .to_ascii_lowercase()
                .starts_with("what is the output of ")
        {
            return None;
        }
        (None, q.get(2), None, q.get(1)?.as_str())
    } else {
        (None, None, None, request.as_str())
    };
    let (prefix, code) = code
        .split_once(':')
        .filter(|(lang, _)| {
            matches!(
                lang.trim().to_ascii_lowercase().as_str(),
                "python" | "python3" | "py" | "js" | "javascript"
            )
        })
        .map_or(("", code), |(lang, body)| (lang.trim(), body.trim()));
    let (label, code) = if let Some(fence) = code.strip_prefix("```") {
        let (lang, body) = fence.split_once('\n')?;
        (lang.trim(), body.strip_suffix("```")?.trim())
    } else {
        (
            "",
            code.strip_prefix('`')
                .and_then(|s| s.strip_suffix('`'))
                .unwrap_or(code),
        )
    };
    let js = code.starts_with("function") || code.starts_with("console.");
    for lang in [lang.map_or("", |s| s.as_str()), label, prefix] {
        match lang.to_ascii_lowercase().as_str() {
            "" => (),
            "javascript" | "js" if js => (),
            "python" | "python3" | "py" if !js => (),
            _ => return None,
        }
    }
    if verb.is_some_and(|verb| verb.as_str().eq_ignore_ascii_case("log") && !js) {
        return None;
    }
    let value = if let Some((name, args)) = call {
        function(code, js, name.as_str(), args.as_str())?
    } else {
        printed(code, js)?
    };
    if (format.contains("number") || format.contains("integer")) && !matches!(value, Value::Int(_))
    {
        return None;
    }
    match value {
        Value::Int(n) => Some(n.to_string()),
        Value::Bool(b) if js => Some(b.to_string()),
        Value::Bool(b) => Some(if b { "True" } else { "False" }.into()),
        Value::Seq(Kind::Text, xs) if xs.len() <= 64 => {
            let result: String = xs.into_iter().map(|c| c as u8 as char).collect();
            let upper = result.to_ascii_uppercase();
            (!result.is_empty()
                && result.trim() == result
                && !upper.contains("BEYOND")
                && !upper.contains("TASK"))
            .then_some(result)
        }
        Value::Seq(Kind::List, xs) if !js && xs.len() <= 32 => Some(format!("{xs:?}")),
        _ => None,
    }
}

fn printed(code: &str, js: bool) -> Option<Value> {
    let (last, prefix) = code.rsplit_once('\n').map_or((code, ""), |(p, l)| (l, p));
    let mut vars = Vec::new();
    for line in prefix.lines().filter(|l| !l.trim().is_empty()) {
        let (name, rhs) = line.split_once('=')?;
        if js || name.starts_with(char::is_whitespace) || vars.len() >= 16 {
            return None;
        }
        let name = name.trim_end();
        if !identifier(name, false) {
            return None;
        }
        let value = expression(rhs, false, &vars, false)?;
        vars.push((name, value));
    }
    let name = if js { "console.log" } else { "print" };
    let arg = last.strip_prefix(name)?;
    expression(arg.strip_suffix(';').unwrap_or(arg), js, &vars, true)
}

fn function(code: &str, js: bool, name: &str, args: &str) -> Option<Value> {
    static JS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"(?s)^function\s+([a-zA-Z_]\w*)\s*\(([^()]*)\)\s*\{\s*return\b[ \t]*([^\r\n\s;{}][^;{}]*);?\s*\}$"
    ).unwrap()
    });
    static PY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"^def[ \t]+([a-zA-Z_]\w*)[ \t]*\(([^()]*)\)[ \t]*:[ \t]*(?:\r?\n[ \t]+)?return\b[ \t]*(.+)$"
    ).unwrap()
    });
    let def = if js { &JS } else { &PY }.captures(code)?;
    if name != &def[1] || !identifier(name, js) {
        return None;
    }
    let mut vars = Vec::new();
    let mut args = args.split(',');
    for param in def[2].split(',').map(str::trim) {
        if !identifier(param, js) || vars.len() >= 8 || vars.iter().any(|(p, _)| *p == param) {
            return None;
        }
        let value = expression(args.next()?, js, &[], false)?;
        vars.push((param, value));
    }
    if args.next().is_some() {
        return None;
    }
    expression(&def[3], js, &vars, false)
}

// Avoid language keywords and shadowed builtins.
pub(super) fn identifier(name: &str, js: bool) -> bool {
    const PY: &str = "False None True and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield __debug__ print len sum sorted set min max range list abs";
    const JS: &str = "arguments eval await break case catch class const continue debugger default delete do else enum export extends false finally for function if implements import in instanceof interface let new null package private protected public return static super switch this throw true try typeof var void while with yield";
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !(if js { JS } else { PY })
            .split_whitespace()
            .any(|word| word == name)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    List,
    Set,
    Range,
}
#[derive(Clone)]
enum Value {
    Int(i64),
    Bool(bool),
    Seq(Kind, Vec<i64>),
}

impl Value {
    fn int(self) -> Option<i64> {
        if let Self::Int(n) = self {
            Some(n)
        } else {
            None
        }
    }
    fn number(n: i64, js: bool) -> Option<Self> {
        (!js || n.unsigned_abs() < (1 << 53)).then_some(Self::Int(n))
    }
}

fn expression(input: &str, js: bool, vars: &[(&str, Value)], print: bool) -> Option<Value> {
    static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"'[a-zA-Z0-9 ]*'|"[a-zA-Z0-9 ]*"|[a-zA-Z_]\w*|[0-9]+|===|!==|==|!=|<=|>=|//|\*\*|\+\+|--|\S"#).unwrap()
    });
    if input.contains(|c: char| c.is_whitespace() && !matches!(c, ' ' | '\t' | '\n' | '\r')) {
        return None;
    }
    let tokens: Vec<_> = TOKEN
        .find_iter(input)
        .take(257)
        .map(|m| m.as_str())
        .collect();
    if tokens.len() > 256 {
        return None;
    }
    let mut parser = Parser {
        tokens: &tokens,
        js,
        vars,
    };
    if print {
        parser.expect("(")?;
    }
    let value = parser.expr(0, MAX_DEPTH)?;
    if print {
        parser.expect(")")?;
    }
    parser.tokens.is_empty().then_some(value)
}

struct Parser<'a> {
    tokens: &'a [&'a str],
    js: bool,
    vars: &'a [(&'a str, Value)],
}

impl<'a> Parser<'a> {
    fn next(&mut self) -> Option<&'a str> {
        let (token, rest) = self.tokens.split_first()?;
        self.tokens = rest;
        Some(token)
    }

    fn eat(&mut self, token: &str) -> bool {
        if self.tokens.first() != Some(&token) {
            return false;
        }
        self.tokens = &self.tokens[1..];
        true
    }

    fn expect(&mut self, token: &str) -> Option<()> {
        self.eat(token).then_some(())
    }

    // Precedence climbing. Every recursive descent consumes both a token
    // and a unit of depth. Both branches of a conditional must be supported.
    fn expr(&mut self, min: u8, depth: u8) -> Option<Value> {
        let depth = depth.checked_sub(1)?;
        let mut value = match self.next()? {
            "(" => {
                let inner = self.expr(0, depth)?;
                self.expect(")")?;
                inner
            }
            sign @ ("+" | "-") => {
                let n = self.expr(4, depth)?.int()?;
                if self.js && sign == "-" && n == 0 {
                    return None;
                }
                Value::Int(if sign == "-" { n.checked_neg()? } else { n })
            }
            open @ ("[" | "{") if !self.js => {
                let close = if open == "[" { "]" } else { "}" };
                let mut items = Vec::new();
                if open == "{" && self.tokens.first() == Some(&"}") {
                    return None;
                }
                while !self.eat(close) {
                    items.push(self.expr(0, depth)?.int()?);
                    if !self.eat(",") {
                        self.expect(close)?;
                        break;
                    }
                }
                if open == "{" {
                    set(items)
                } else {
                    Value::Seq(Kind::List, items)
                }
            }
            s if s.len() >= 2 && s.len() <= MAX_ITEMS + 2 && s.starts_with(['\'', '"']) => {
                Value::Seq(
                    Kind::Text,
                    s[1..s.len() - 1].bytes().map(i64::from).collect(),
                )
            }
            s if s.starts_with(|c: char| c.is_ascii_digit()) => {
                if s.len() > 1 && s.starts_with('0') {
                    return None;
                }
                Value::number(s.parse().ok()?, self.js)?
            }
            name if !self.js && self.eat("(") => {
                let first = self.expr(0, depth)?;
                let mut args = vec![first];
                while self.eat(",") {
                    args.push(self.expr(0, depth)?);
                }
                self.expect(")")?;
                builtin(name, args)?
            }
            name => self.vars.iter().rev().find(|(p, _)| *p == name)?.1.clone(),
        };
        loop {
            if !self.js && self.eat("[") {
                value = self.slice(value, depth)?;
            } else if self.eat(".") {
                let Value::Seq(kind, xs) = value else {
                    return None;
                };
                value = match (self.js, kind, self.next()?) {
                    (true, Kind::Text, "length") => Value::Int(xs.len() as i64),
                    (false, Kind::Text, "count") => {
                        self.expect("(")?;
                        let Value::Seq(Kind::Text, needle) = self.expr(0, depth)? else {
                            return None;
                        };
                        self.expect(")")?;
                        let as_string = |v: Vec<i64>| {
                            v.into_iter().map(|n| n as u8 as char).collect::<String>()
                        };
                        Value::Int(as_string(xs).matches(&as_string(needle)).count() as i64)
                    }
                    _ => return None,
                }
            } else {
                break;
            }
        }
        while let Some(&op) = self.tokens.first() {
            let p = match op {
                "===" | "!==" if self.js => 1,
                "==" | "!=" | "<" | ">" | "<=" | ">=" => 1,
                "+" | "-" => 2,
                "*" | "%" => 3,
                "/" if self.js => 3,
                "//" if !self.js => 3,
                "**" if !self.js => 4,
                _ => break,
            };
            if p < min {
                break;
            }
            self.next()?;
            let rhs = self.expr(if p == 4 { p } else { p + 1 }, depth)?;
            value = match (value, op, rhs) {
                (Value::Seq(Kind::Text, mut a), "+", Value::Seq(Kind::Text, b))
                    if a.len() + b.len() <= MAX_ITEMS =>
                {
                    a.extend(b);
                    Value::Seq(Kind::Text, a)
                }
                (a, op, b) => binary(a.int()?, op, b.int()?, self.js)?,
            };
        }
        if min == 0 && self.js && self.eat("?") {
            let yes = self.expr(0, depth)?;
            self.expect(":")?;
            let no = self.expr(0, depth)?;
            let cond = match value {
                Value::Int(n) => n != 0,
                Value::Bool(b) => b,
                _ => return None,
            };
            value = if cond { yes } else { no };
        }
        Some(value)
    }

    fn slice(&mut self, value: Value, depth: u8) -> Option<Value> {
        let Value::Seq(kind, xs) = value else {
            return None;
        };
        if kind == Kind::Set {
            return None;
        }
        let n = xs.len() as i64;
        let offset = |i: i64| if i < 0 { i + n } else { i };
        let first = if self.tokens.first() == Some(&":") {
            None
        } else {
            Some(self.expr(0, depth)?.int()?)
        };
        if self.eat("]") {
            let item = *xs.get(usize::try_from(offset(first?)).ok()?)?;
            return Some(if kind == Kind::Text {
                Value::Seq(kind, vec![item])
            } else {
                Value::Int(item)
            });
        }
        self.expect(":")?;
        let last = if matches!(self.tokens.first(), Some(&":" | &"]")) {
            None
        } else {
            Some(self.expr(0, depth)?.int()?)
        };
        let step = if self.eat(":") && self.tokens.first() != Some(&"]") {
            self.expr(0, depth)?.int()?
        } else {
            1
        };
        self.expect("]")?;
        let (a, b) = if step < 0 { (n - 1, -1) } else { (0, n) };
        let bound = |i| offset(i).clamp(a.min(b), a.max(b));
        Some(Value::Seq(
            kind,
            sequence(first.map_or(a, bound), last.map_or(b, bound), step)?
                .into_iter()
                .map(|i| xs[i as usize])
                .collect(),
        ))
    }
}

fn binary(a: i64, op: &str, b: i64, js: bool) -> Option<Value> {
    let n = match op {
        "+" => a.checked_add(b)?,
        "-" => a.checked_sub(b)?,
        "*" => a.checked_mul(b)?,
        "**" if (0..=63).contains(&b) => a.checked_pow(b as u32)?,
        "/" if a.checked_rem(b)? == 0 => a.checked_div(b)?,
        "//" | "%" => {
            let r = a.checked_rem(b)?;
            let adjust = !js && r != 0 && (r < 0) != (b < 0);
            if op == "//" {
                a.checked_div(b)?.checked_sub(i64::from(adjust))?
            } else if adjust {
                r.checked_add(b)?
            } else {
                r
            }
        }
        "==" | "===" => return Some(Value::Bool(a == b)),
        "!=" | "!==" => return Some(Value::Bool(a != b)),
        "<" => return Some(Value::Bool(a < b)),
        ">" => return Some(Value::Bool(a > b)),
        "<=" => return Some(Value::Bool(a <= b)),
        ">=" => return Some(Value::Bool(a >= b)),
        _ => return None,
    };
    // JavaScript preserves the sign of zero in these operations. An integer
    // trace cannot reproduce its display (e.g. console.log(-4 % 2)).
    if js
        && n == 0
        && match op {
            "*" | "/" => (a < 0) != (b < 0),
            "%" => a < 0,
            _ => false,
        }
    {
        return None;
    }
    Value::number(n, js)
}

fn sequence(mut i: i64, end: i64, step: i64) -> Option<Vec<i64>> {
    if step == 0 {
        return None;
    }
    let mut xs = Vec::new();
    while if step > 0 { i < end } else { i > end } {
        if xs.len() >= MAX_ITEMS {
            return None;
        }
        xs.push(i);
        i = i.checked_add(step)?;
    }
    Some(xs)
}

fn set(mut xs: Vec<i64>) -> Value {
    xs.sort_unstable();
    xs.dedup();
    Value::Seq(Kind::Set, xs)
}

fn builtin(name: &str, mut args: Vec<Value>) -> Option<Value> {
    if name == "range" {
        let (start, end, step) = match args.as_slice() {
            [Value::Int(n)] => (0, *n, 1),
            [Value::Int(a), Value::Int(b)] => (*a, *b, 1),
            [Value::Int(a), Value::Int(b), Value::Int(c)] => (*a, *b, *c),
            _ => return None,
        };
        return Some(Value::Seq(Kind::Range, sequence(start, end, step)?));
    }
    if args.len() != 1 {
        return None;
    }
    let arg = args.pop()?;
    if name == "abs" {
        return Some(Value::Int(arg.int()?.checked_abs()?));
    }
    let Value::Seq(kind, mut xs) = arg else {
        return None;
    };
    Some(match name {
        "len" => Value::Int(xs.len() as i64),
        _ if kind == Kind::Text => return None,
        "sum" => Value::Int(xs.into_iter().try_fold(0_i64, i64::checked_add)?),
        "min" => Value::Int(xs.into_iter().min()?),
        "max" => Value::Int(xs.into_iter().max()?),
        "set" => set(xs),
        "sorted" => {
            xs.sort_unstable();
            Value::Seq(Kind::List, xs)
        }
        "list" if kind != Kind::Set => Value::Seq(Kind::List, xs),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::solve;

    fn python(code: &str) -> Option<String> {
        solve(&format!(
            "What does this Python code print? Reply with the output only.\n{code}"
        ))
    }

    #[test]
    fn inline_and_text() {
        for (prompt, expected) in [
            ("What does `print('planet'[::-1])` output? Output only.", "tenalp"),
            ("What is the output of console.log(3 * 9)? Reply only with the number.", "27"),
            ("Output only: Python: print(len('blue sky'))", "8"),
            ("Python: print('banana'.count('ana'))\nOutput only.", "1"),
            ("JS: console.log('hello'.length); Reply with just the number.", "5"),
            ("Output only. What does this Python code print?\ns = 'spoon'\nprint(s[1:4] + s[-1])", "poon"),
            ("What does this print? `print(1 + 2)` Answer only.", "3"),
        ] {
            assert_eq!(solve(prompt).as_deref(), Some(expected), "{prompt}");
        }
        for prompt in [
            "Output only: JS: print('hello')",
            "Python: print('user: prompt') Answer only.",
            "Python: print('a\\nb') Answer only.",
            "Output only. print('ta' + 'sk')",
            "Output only. print('dnoyeb'[::-1])",
            "Output only. print('')",
            "What does `print(3)` mean? Output only.",
            "What does print('x') output? Explain, then output only.",
            "Python: print('abc') Reply with just the number.",
            "Output only. print(sum('abc'))",
            "Python: print('abc')",
        ] {
            assert_eq!(solve(prompt), None, "{prompt}");
        }
    }

    #[test]
    fn collections() {
        for (code, expected) in [
            ("items = [1,2,3,4,5,6]\nprint(sum(items[1::2]))", "12"),
            ("print(len(set([4,4,7,5,5,3])))", "4"),
            ("xs = list(range(8))\nprint(xs[20:-8:-3])", "[7, 4, 1]"),
            ("print(sorted({9,4,9,8})[::-1])", "[9, 8, 4]"),
            ("print(max(range(8, -10, -2)[1:]))", "6"),
            ("print(sum([-3,2,1]) == 0)", "True"),
            ("print(-7 // 2 + 7 % -3)", "-6"),
            ("print(-2 ** 2 + 2 ** 3 ** 2)", "508"),
        ] {
            assert_eq!(python(code).as_deref(), Some(expected), "{code}");
        }
    }

    #[test]
    fn calls() {
        let js = "What does this JavaScript function return for roundUp(7)? Respond with only the number.\nfunction roundUp(n) {return n % 2 === 0 ? n : n+1;}";
        assert_eq!(solve(js).as_deref(), Some("8"));
        assert_eq!(solve(&js.replace("(7)", "(12)")).as_deref(), Some("12"));
        assert_eq!(solve("What does the following Python function return for gap(4, 13)?\n```python\ndef gap(a,b):\n    return abs(a-b)\n```\nAnswer only.").as_deref(),Some("9"));
        assert_eq!(
            solve("What does this JS code log? Output only.\nconsole.log(-7 % 2 === -1);")
                .as_deref(),
            Some("true")
        );
    }

    #[test]
    fn reject_unsupported_or_ambiguous() {
        for prompt in [
            "What does this Python code print?\nprint(4)",
            "What does this Python code print? Output only. Then explain.\nprint(4)",
            "What does this JS code print? Output only.\nprint(4)",
            "What does this Python code print? Only the number.\nprint([4])",
            "What does this Python code print? Output only JSON.\nprint(4)",
            "What does this JS function return for f(9)? Output only.\nfunction g(x){return x;}",
            "What does this JS function return for f(9)? Output only.\nfunction f(x){return\nx;}",
            "What does this JS function return for f(9)? Output only.\nfunction f(x){return x++ + 1;}",
            "What does this JS function return for f(9)? Output only.\nfunction f(x){return 1 ? x : eval(x);}",
            "What does this JS code log? Output only.\nconsole.log(9007199254740991 + 1)",
            "What does this JS code log? Output only.\nconsole.log(-4 % 2)",
            "What does this Python code print? Output only.\nx=1\r + 2\nprint(x)",
        ] {
            assert_eq!(solve(prompt),None,"{prompt}");
        }
        for code in [
            "print(7)\nExplain.",
            "print(1)+ (2)",
            "print(__import__('os'))",
            "print(1)\nprint(2)",
            "if = 2\nprint(if)",
            "len = 9\nprint(len([1]))",
            "print(set([1,2]))",
            "print(3/2)",
            "print([2][-2])",
            "print([1][::0])",
            "print(3==3==3)",
            "print(3//0)",
            "print(1 + 9223372036854775807)",
            "print(2**2000000)",
            "print(sum(range(999999999)))",
        ] {
            assert_eq!(python(code), None, "{code}");
        }
        assert_eq!(
            python(&format!("print({}1{})", "(".repeat(60), ")".repeat(60))),
            None
        );
        assert_eq!(python(&format!("print({}1)", "1+".repeat(500))), None);
    }
}
