//! Narrow source adaptations for syntax unsupported by Monty 1.7.
use ruff_python_ast::{
    visitor::source_order::{SourceOrderVisitor, TraversalSignal},
    AnyNodeRef, Expr, ExprCall, ExprContext, Identifier, StmtDelete,
};
use ruff_python_parser::parse_module;
use ruff_text_size::{Ranged, TextRange};

pub fn lower(source: &str) -> Option<String> {
    if !(source.contains("del") || source.contains("str") && source.contains('.')) {
        return Some(source.into());
    }
    let module = parse_module(source).ok()?;
    let mut pass = Lower::default();
    pass.visit_body(&module.syntax().body);
    let mut result = source.to_owned();
    if !pass.ambiguous {
        // A delete can itself contain calls, so apply disjoint edits right to left.
        pass.edits.sort_unstable_by_key(|(range, _)| range.start());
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
    }
    Some(result)
}

#[derive(Default)]
struct Lower {
    edits: Vec<(TextRange, String)>,
    ambiguous: bool,
}

impl SourceOrderVisitor<'_> for Lower {
    fn enter_node(&mut self, node: AnyNodeRef<'_>) -> TraversalSignal {
        match node {
            AnyNodeRef::StmtDelete(stmt) => self.delete(stmt),
            AnyNodeRef::ExprCall(call) => self.call(call),
            AnyNodeRef::ExprName(name) if name.ctx != ExprContext::Load => self.binding(&name.id),
            AnyNodeRef::ExprName(name) => {
                self.ambiguous |= matches!(
                    name.id.as_str(),
                    "globals" | "locals" | "vars" | "exec" | "eval"
                );
            }
            // Debug interpolation displays the original source verbatim.
            AnyNodeRef::InterpolatedElement(e) if e.debug_text.is_some() => self.ambiguous = true,
            _ => {}
        }
        TraversalSignal::Traverse
    }

    fn visit_identifier(&mut self, id: &Identifier) {
        // Includes function names, parameters, exception targets and import aliases.
        self.binding(id.as_str());
    }
}

impl Lower {
    fn binding(&mut self, name: &str) {
        // Be conservative across scopes, including wildcard imports.
        self.ambiguous |= matches!(
            name.split('.').next(),
            Some("str" | "dict" | "list" | "type" | "*")
        );
    }

    fn delete(&mut self, stmt: &StmtDelete) {
        let [Expr::Subscript(item)] = stmt.targets.as_slice() else {
            return;
        };
        if item.slice.is_slice_expr()
            || matches!(&*item.slice,
            Expr::Tuple(t) if t.elts.iter().any(|e| matches!(e, Expr::Slice(_) | Expr::Starred(_))))
        {
            return;
        }
        // Evaluate both operands in the caller, once, before looking up pop.
        // Discard its result, even when this is the final statement. Calling
        // type without arguments raises TypeError on unsupported receivers.
        self.edits.push((
            TextRange::new(stmt.start(), item.value.start()),
            "(lambda c,k: (c.pop(k),None)[1] if type(c) is dict or type(c) is list else type())(("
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
        let Some(attr) = call.func.as_attribute_expr() else {
            return;
        };
        if !matches!(&*attr.value, Expr::Name(name) if name.id == "str")
            || call.arguments.args.is_empty()
            || !call.arguments.keywords.is_empty()
            || call.arguments.args.iter().any(Expr::is_starred_expr)
        {
            return;
        }
        // Only ordinary instance methods, never descriptors or static methods.
        let method = attr.attr.as_str();
        const METHODS: &str = concat!(
            "capitalize casefold center count encode endswith expandtabs find format index ",
            "isalnum isalpha isascii isdecimal isdigit isidentifier islower isnumeric ",
            "isprintable isspace istitle isupper join ljust lower lstrip partition ",
            "removeprefix removesuffix replace rfind rindex rjust rpartition rsplit ",
            "rstrip split splitlines startswith strip swapcase title upper zfill"
        );
        if METHODS.split_ascii_whitespace().any(|name| name == method) {
            self.edits.push((
                attr.range(),
                format!("(lambda s,*a: s.{method}(*a) if type(s) is str else type())"),
            ));
        }
    }
}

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
    fn leave_unsupported_or_ambiguous_code_alone() {
        for code in [
            "'del d[k]' # str.isascii(x)",
            "def f(str): return str.upper(x)",
            "str = obj; str.upper(x)",
            "import m as type; del xs[i]",
            "del xs[1:]",
            "del xs[1:,2]",
            "del d[k], d[j]",
            "str.maketrans(x, y)",
        ] {
            assert_eq!(lower(code).as_deref(), Some(code));
        }
        assert!(lower("del d[").is_none());
    }
}
