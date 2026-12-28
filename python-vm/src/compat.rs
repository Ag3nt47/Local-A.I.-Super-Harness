//! Narrow source adaptations for syntax unsupported by Monty 1.7.
use ruff_python_ast::{
    visitor::source_order::{SourceOrderVisitor, TraversalSignal},
    AnyNodeRef, Expr, ExprAttribute, ExprCall, ExprContext, Identifier, StmtDelete, UnaryOp,
};
use ruff_python_parser::parse_module;
use ruff_text_size::{Ranged, TextRange};

pub fn lower(source: &str) -> Option<String> {
    if !source.contains("del")
        && !(source.contains('.')
            && ["str", "dict", "translate", "maketrans", "get", "not"]
                .iter()
                .any(|word| source.contains(word)))
    {
        return Some(source.into());
    }
    let module = parse_module(source).ok()?;
    let mut pass = Lower::default();
    pass.visit_body(&module.syntax().body);
    let mut result = source.to_owned();
    if !pass.ambiguous && !pass.bindings.iter().any(|id| pass.required.contains(id)) {
        // A delete can itself contain calls, so apply disjoint edits right to left.
        // Outer receiver wrappers must precede inner edits at the same offset.
        pass.edits.sort_by_key(|(range, _)| range.start());
        for (range, text) in pass.edits.into_iter().rev() {
            // A parenthesized target can have comments between its tokens.
            if module
                .tokens()
                .in_range(range)
                .iter()
                .any(|t| t.kind().is_comment())
            {
                return None;
            }
            result.replace_range(range.to_std_range(), &text);
        }
        for helper in pass.helpers {
            result.insert_str(0, helper);
        }
    }
    Some(result)
}

fn helper_name(name: &str) -> bool {
    matches!(
        name,
        "_sb_clear"
            | "_sb_maketrans"
            | "_sb_table"
            | "_sb_translate"
            | "_sb_apply"
            | "_sb_unavailable"
    )
}

#[derive(Default)]
struct Lower<'a> {
    bindings: Vec<&'a str>,
    required: Vec<&'static str>,
    helpers: Vec<&'static str>,
    edits: Vec<(TextRange, String)>,
    ambiguous: bool,
}

impl<'a> SourceOrderVisitor<'a> for Lower<'a> {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        match node {
            AnyNodeRef::StmtDelete(stmt) => self.delete(stmt),
            AnyNodeRef::ExprCall(call) => self.call(call),
            AnyNodeRef::ExprUnaryOp(expr) if expr.op == UnaryOp::Not => {
                if let Some(attr) = expr.operand.as_attribute_expr() {
                    // A bound method object is truthy without calling it.
                    let method = attr.attr.as_str();
                    if STR.split_ascii_whitespace().any(|m| m == method) {
                        self.wrap(
                            attr,
                            format!("(lambda s: True if type(s) is type('') else s.{method})(("),
                        );
                    }
                }
            }
            AnyNodeRef::ExprName(name) if name.ctx != ExprContext::Load => self.binding(&name.id),
            AnyNodeRef::ExprName(name) => {
                self.ambiguous |= helper_name(&name.id);
                self.ambiguous |= matches!(
                    name.id.as_str(),
                    "globals" | "locals" | "vars" | "exec" | "eval" | "dir" | "__doc__"
                );
            }
            // Debug interpolation displays the original source verbatim.
            AnyNodeRef::InterpolatedElement(e) if e.debug_text.is_some() => self.ambiguous = true,
            _ => {}
        }
        TraversalSignal::Traverse
    }

    fn visit_identifier(&mut self, id: &'a Identifier) {
        // Includes function names, parameters, exception targets and import aliases.
        self.binding(id.as_str());
    }
}

const STR: &str = concat!(
    "capitalize casefold center count encode endswith expandtabs find format index ",
    "isalnum isalpha isascii isdecimal isdigit isidentifier islower isnumeric ",
    "isprintable isspace istitle isupper join ljust lower lstrip partition ",
    "removeprefix removesuffix replace rfind rindex rjust rpartition rsplit ",
    "rstrip split splitlines startswith strip swapcase title upper zfill"
);

impl<'a> Lower<'a> {
    fn binding(&mut self, name: &'a str) {
        // Conservatively reject shadowing in any scope and helper collisions.
        let id = name.split('.').next().unwrap_or_default();
        self.ambiguous |= matches!(id, "type" | "*" | "__future__") || helper_name(id);
        self.bindings.push(id);
    }

    fn delete(&mut self, stmt: &StmtDelete) {
        let [Expr::Subscript(item)] = stmt.targets.as_slice() else {
            return;
        };
        if let Expr::Slice(slice) = &*item.slice {
            if slice.step.is_some() {
                return;
            }
            // Contiguous del is equivalent to replacing a list slice with [].
            // Pass the bounds separately so the caller evaluates them before
            // the type check, including when the target is invalid.
            if !self.helpers.contains(&CLEAR) {
                self.helpers.push(CLEAR);
            }
            self.edits.push((
                TextRange::new(stmt.start(), item.value.start()),
                "_sb_clear((".into(),
            ));
            let mut end = item.value.end();
            let mut gap = String::from(")");
            for bound in [&slice.lower, &slice.upper] {
                if let Some(expr) = bound {
                    self.edits
                        .push((TextRange::new(end, expr.start()), gap + ",("));
                    end = expr.end();
                    gap = ")".into();
                } else {
                    gap.push_str(",None");
                }
            }
            self.edits
                .push((TextRange::new(end, stmt.end()), gap + ")"));
            return;
        }
        if matches!(&*item.slice, Expr::Tuple(t) if t.elts.iter().any(|e| matches!(e, Expr::Slice(_) | Expr::Starred(_))))
        {
            return;
        }
        // Evaluate both operands in the caller, once, before looking up pop.
        // Discard its result, even when this is the final statement.
        self.edits.push((
            TextRange::new(stmt.start(), item.value.start()),
            "(lambda c,k: (c.pop(k),None)[1] if type(c) is type({}) or type(c) is type([]) else _sb_unavailable)(("
                .into(),
        ));
        self.edits.push((
            TextRange::new(item.value.end(), item.slice.start()),
            "),(".into(),
        ));
        self.edits
            .push((TextRange::new(item.slice.end(), stmt.end()), "))".into()));
    }

    fn call(&mut self, call: &ExprCall) {
        if matches!(&*call.func, Expr::Attribute(a) if a.attr.as_str() == "sort")
            || matches!(&*call.func, Expr::Name(n) if matches!(n.id.as_str(), "sorted" | "min" | "max"))
        {
            if call.func.is_name_expr() {
                self.required.extend(["sorted", "min", "max"]);
            }
            for kw in &call.arguments.keywords {
                if kw.arg.as_ref().map(Identifier::as_str) == Some("key") {
                    if let Some(key) = kw.value.as_attribute_expr() {
                        if key.attr.as_str() == "get" {
                            // Capture the receiver once, when the callback is created.
                            self.wrap(key, "(lambda d: (lambda *a: d.get(*a)) if type(d) is type({}) else d.get)((".into());
                        } else {
                            self.unbound(key);
                        }
                    }
                }
            }
        }
        let args = &call.arguments.args;
        if args.is_empty() || args.iter().any(Expr::is_starred_expr) {
            return;
        }
        if let Some(name) = call.func.as_name_expr() {
            if matches!(name.id.as_str(), "map" | "filter")
                && args.len() >= 2
                && call.arguments.keywords.is_empty()
            {
                if let Some(callback) = args[0].as_attribute_expr() {
                    self.required.extend(["map", "filter"]);
                    self.unbound(callback);
                }
            }
            return;
        }
        let Some(attr) = call.func.as_attribute_expr() else {
            return;
        };
        if !call.arguments.keywords.is_empty() {
            return;
        }
        let helper = match attr.attr.as_str() {
            "maketrans" if args.len() <= 3 => MAKETRANS,
            "translate" if args.len() <= 2 => TRANSLATE,
            _ => return self.unbound(attr),
        };
        if !self.helpers.contains(&helper) {
            self.helpers.push(helper);
            self.required.extend(["str", "ord", "len", "zip", "chr"]);
        }
        // Resolve the method before its arguments. Leave the receiver itself
        // intact, including any calls nested inside it.
        self.wrap(attr, format!("_sb_{}((", attr.attr.as_str()));
    }

    fn wrap(&mut self, attr: &ExprAttribute, prefix: String) {
        self.edits
            .push((TextRange::new(attr.start(), attr.value.start()), prefix));
        self.edits
            .push((TextRange::new(attr.value.end(), attr.end()), "))".into()));
    }

    fn unbound(&mut self, attr: &ExprAttribute) {
        let Some(owner) = attr.value.as_name_expr() else {
            return;
        };
        let method = attr.attr.as_str();
        let (class, methods) = match owner.id.as_str() {
            "str" => ("str", STR),
            "dict" => (
                "dict",
                "clear copy get items keys pop popitem setdefault update values",
            ),
            _ => return,
        };
        if methods.split_ascii_whitespace().any(|name| name == method) {
            self.required.push(class);
            self.edits.push((
                attr.range(),
                format!("(lambda s,*a: s.{method}(*a) if type(s) is {class} else type())"),
            ));
        }
    }
}

// Unsupported objects request a host lookup so the guest defers even if
// Python code catches all exceptions.
const CLEAR: &str = r#"def _sb_clear(items, start, stop):
    if type(items) is not type([]):
        return _sb_unavailable
    items[start:stop] = []
"#;

// The guest reparses only the helpers needed by this source. The original
// bytes APIs still run in Monty, as do methods on user-defined classes.
const MAKETRANS: &str = r#"def _sb_maketrans(receiver):
    if receiver is str or type(receiver) is str:
        return _sb_table
    if receiver is type(b'') or type(receiver) is type(b''):
        return lambda *a: receiver.maketrans(*a)
    return receiver.maketrans
def _sb_table(*a):
    if len(a) == 1:
        if type(a[0]) is not type({}):
            return _sb_unavailable
        table = {}
        for key, value in a[0].items():
            if type(key) is str:
                if len(key) != 1:
                    return _sb_unavailable
                key = ord(key)
            elif type(key) is not type(0) and type(key) is not type(True):
                return _sb_unavailable
            table[key] = value
        return table
    x, y = a[0], a[1]
    z = a[2] if len(a) == 3 else ''
    if type(x) is not str or type(y) is not str or type(z) is not str:
        return _sb_unavailable
    if len(x) != len(y):
        return _sb_unavailable
    table = {ord(k): ord(v) for k, v in zip(x, y)}
    for k in z:
        table[ord(k)] = None
    return table
"#;

const TRANSLATE: &str = r#"def _sb_translate(receiver):
    if receiver is str:
        return _sb_apply
    if type(receiver) is str:
        return lambda table: _sb_apply(receiver, table)
    if type(receiver) is type(b''):
        return lambda *a: receiver.translate(*a)
    return receiver.translate
def _sb_apply(text, table):
    if type(text) is not str or type(table) is not type({}):
        return _sb_unavailable
    out = []
    for c in text:
        value = table.get(ord(c), c)
        if value is None:
            continue
        if type(value) is type(0) or type(value) is type(True):
            if not (0 <= value <= 1114111) or 55296 <= value <= 57343:
                return _sb_unavailable
            value = chr(value)
        elif type(value) is not str:
            return _sb_unavailable
        out.append(value)
    return ''.join(out)
"#;

#[cfg(test)]
mod tests {
    use super::{super::evaluate, lower};

    #[test]
    fn delete_orders_operands_and_discards_the_result() {
        let code = r#"log = []
d = {'A': 12, 'B': 23}
def step(name, value):
    log.append(name)
    return value
del step('container', d)[str.upper(step('key', 'a'))]
print(log, d)"#;
        assert_eq!(
            evaluate(code, 0).as_deref(),
            Some("['container', 'key'] {'B': 23}")
        );
        assert_eq!(
            evaluate("xs = [1, 2]; del xs[-1]; xs", 2).as_deref(),
            Some("[1]")
        );
        assert_eq!(evaluate("xs = [1]; del xs[0]", 2).as_deref(), Some("None"));
        assert_eq!(evaluate("d = {}; del d['missing']", 2), None);
        assert_eq!(evaluate("del (1, 2)[0]", 2), None);
    }

    #[test]
    fn string_methods_check_the_receiver() {
        let code = "s = 'Éabc'; str.isascii(s[1:]), str.replace(str.lower(s), 'b', 'x')";
        assert_eq!(evaluate(code, 2).as_deref(), Some("(True, 'éaxc')"));
        assert_eq!(evaluate("str.upper(b'abc')", 2), None);
    }

    #[test]
    fn character_translation_is_simultaneous_and_unicode_aware() {
        for (code, expected) in [
            ("str.maketrans('aba','xyb','c')", "{97: 98, 98: 121, 99: None}"),
            ("'áab!'.translate(str.maketrans({'á':'oo', 'a':98, 98:'a', '!':None}))", "'ooba'"),
            ("s='aa🙂z'; s.translate(s.maketrans('a🙂', '🙂x', 'z'))", "'🙂🙂x'"),
            ("str.translate('a', {97:'b'}).translate({98:'c'})", "'c'"),
            ("b'ab'.translate(bytes.maketrans(b'a',b'x')) == b'xb'", "True"),
            ("events=[]\ndef record(x):\n    events.append(x)\n    return x\nrecord('s').translate(record('x').maketrans(record('a'),record('b')))\nevents", "['s', 'x', 'a', 'b']"),
        ] {
            assert_eq!(evaluate(code, 2).as_deref(), Some(expected), "{code}");
        }
        for code in [
            "str.maketrans('ab','x')",
            "str.maketrans({'ab':'x'})",
            "str.maketrans({3.5:1})",
            "'x'.translate({120:[]})",
            "'x'.translate({120:1114112})",
            "str.translate(b'abc', {})",
            "try:\n    'x'.translate([])\nexcept:\n    pass\n42",
        ] {
            assert_eq!(evaluate(code, 2), None, "{code}");
        }
    }

    #[test]
    fn method_callbacks_and_container_shadowing() {
        for (code, expected) in [
            ("list(map(str.strip, [' hi ', ' yo']))", "['hi', 'yo']"),
            ("''.join(filter(str.isalpha, 'a9-b!'))", "'ab'"),
            ("list(map(str.replace, ['abc'], ['b'], ['!']))", "['a!c']"),
            ("dict.popitem({'red':9})", "('red', 9)"),
            ("s='abc'; not s.isdigit, not s.isdigit()", "(False, True)"),
            ("sorted(['bar', 'Zoo'], key=str.lower)", "['bar', 'Zoo']"),
            ("d={'x':1,'y':2}; a=['x','y']; a.sort(key=d.get, reverse=True); a", "['y', 'x']"),
            ("xs=[1,2,3,4]; del xs[:2:]; xs", "[3, 4]"),
            ("xs=[1,2,3,4]; del xs[1:3]; xs", "[1, 4]"),
            ("xs=[1,2,3,4]; del xs[1:]; xs", "[1]"),
            ("xs=[1,2,3,4]; del xs[:]; xs", "[]"),
            ("def take(dict, list):\n    del dict[1]\n    del list[0]\n    return dict, list\ntake({1:7}, [3,4])", "({}, [4])"),
        ] {
            assert_eq!(evaluate(code, 2).as_deref(), Some(expected), "{code}");
        }
        assert!(evaluate("list(map(str.upper, [b'abc']))", 2).is_none());
    }

    #[test]
    fn leave_unsupported_or_ambiguous_code_alone() {
        for code in [
            "'del d[k]' # str.isascii(x)",
            "def f(str): return str.upper(x)",
            "str = obj; str.upper(x)",
            "import m as type; del xs[i]",
            "del xs[1::2]",
            "del xs[1:,2]",
            "del d[k], d[j]",
            "str.maketrans(x, y, z, w)",
            "_sb_table = 13; str.maketrans(x, y)",
            "ord = f; s.translate(table)",
            "map = f; map(str.lower, values)",
            "dict = x; dict.popitem(y)",
            "'str.maketrans(x, y)' # s.translate(t)",
        ] {
            assert_eq!(lower(code).as_deref(), Some(code));
        }
        assert!(lower("del d[").is_none());
    }
}
