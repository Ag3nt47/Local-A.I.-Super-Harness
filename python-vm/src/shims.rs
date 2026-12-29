//! Source rewrites for two gaps in the interpreter's generators.
//!
//! A generator expression consumed whole by one call behaves like a list
//! there. The interpreter charges each nested generator heavily against its
//! recursion limit, so a recursive function written that way stops early
//! unless the expression is built as a list.
//!
//! Generators have no `close`. Closing is `GeneratorExit` raised at the
//! paused `yield`, which a sentinel passed through `send` can reproduce.
//! Anything the rewrite cannot reproduce asks for a missing name, so the
//! run fails and never returns a different answer.
use ruff_python_ast::{
    visitor::source_order::{SourceOrderVisitor, TraversalSignal},
    AnyNodeRef, Expr, ExprContext, Identifier,
};
use ruff_python_parser::parse_module;
use ruff_text_size::{Ranged, TextRange, TextSize};

const WHOLE: [&str; 8] = [
    "sum",
    "max",
    "min",
    "sorted",
    "list",
    "tuple",
    "set",
    "frozenset",
];

// The interpreter cannot define an exception outside `Exception`, so an
// existing one that no ordinary handler catches stands in. A program that
// names either exception is left alone.
const CLOSE: &str = r#"_sb_closing = ['close']
def _sb_y(_sb_v):
    if _sb_v is _sb_closing:
        raise KeyboardInterrupt()
    return _sb_v
def _sb_close(_sb_g):
    if type(_sb_g).__name__ != 'generator':
        return _sb_close_unavailable
    try:
        _sb_g.send(_sb_closing)
    except (KeyboardInterrupt, StopIteration):
        return None
    return _sb_close_unavailable
"#;

pub fn apply(source: String) -> String {
    let closing = source.contains(".close()")
        && source.contains("yield")
        && !source.contains("GeneratorExit")
        && !source.contains("KeyboardInterrupt");
    if !closing && !source.contains(" for ") {
        return source;
    }
    let Ok(module) = parse_module(&source) else {
        return source;
    };
    let mut pass = Pass {
        closing,
        ..Pass::default()
    };
    pass.visit_body(&module.syntax().body);
    if pass.conflict || pass.edits.is_empty() {
        return source;
    }
    pass.edits
        .sort_by_key(|(range, _)| (range.start(), range.end()));
    // Two edits at one place have no safe order.
    if pass.edits.windows(2).any(|pair| {
        pair[1].0.start() <= pair[0].0.end() && pair[1].0.start() == pair[0].0.start()
            || pair[1].0.start() < pair[0].0.end()
    }) {
        return source;
    }
    let mut text = source;
    for (range, replacement) in pass.edits.into_iter().rev() {
        text.replace_range(range.to_std_range(), replacement);
    }
    if closing {
        text.insert_str(0, CLOSE);
    }
    text
}

#[derive(Default)]
struct Pass {
    closing: bool,
    conflict: bool,
    edits: Vec<(TextRange, &'static str)>,
}

impl Pass {
    fn binding(&mut self, name: &str) {
        self.conflict |=
            WHOLE.contains(&name) || name.starts_with("_sb_y") || name.starts_with("_sb_clos");
    }
    fn insert(&mut self, at: TextSize, text: &'static str) {
        self.edits.push((TextRange::empty(at), text));
    }
}

impl SourceOrderVisitor<'_> for Pass {
    fn enter_node(&mut self, node: AnyNodeRef<'_>) -> TraversalSignal {
        match node {
            AnyNodeRef::ExprName(name) if name.ctx != ExprContext::Load => self.binding(&name.id),
            AnyNodeRef::ExprCall(call) => {
                let whole = match &*call.func {
                    Expr::Name(name) => WHOLE.contains(&name.id.as_str()),
                    Expr::Attribute(attr) => attr.attr.as_str() == "join",
                    _ => false,
                };
                if let ([Expr::Generator(generator)], true) = (&*call.arguments.args, whole) {
                    if generator.parenthesized {
                        let one = TextSize::from(1);
                        self.edits.push((
                            TextRange::new(generator.start(), generator.start() + one),
                            "[",
                        ));
                        self.edits
                            .push((TextRange::new(generator.end() - one, generator.end()), "]"));
                    } else {
                        self.insert(generator.start(), "[");
                        self.insert(generator.end(), "]");
                    }
                }
                if let (true, Expr::Attribute(attr)) = (self.closing, &*call.func) {
                    if attr.attr.as_str() == "close" && call.arguments.is_empty() {
                        self.insert(call.start(), "_sb_close(");
                        self.edits
                            .push((TextRange::new(attr.value.end(), call.end()), ")"));
                    }
                }
            }
            AnyNodeRef::ExprYield(expr) if self.closing => {
                self.insert(expr.start(), "_sb_y((");
                self.insert(expr.end(), "))");
            }
            // A sentinel sent through a delegating generator or an awaited
            // value is outside what the rewrite reproduces.
            AnyNodeRef::ExprYieldFrom(_) | AnyNodeRef::ExprAwait(_) if self.closing => {
                self.conflict = true;
            }
            _ => (),
        }
        TraversalSignal::Traverse
    }
    fn visit_identifier(&mut self, id: &Identifier) {
        self.binding(id.as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::super::evaluate;

    #[test]
    fn whole_consumers_build_lists_and_keep_results() {
        for (body, expected) in [
            // Deep recursion through a generator expression.
            (
                "def ways(n, last):\n    if n == 0:\n        return 1\n    return sum(ways(n - k, k) for k in (1, 2) if k != last and k <= n)\nprint(ways(40, 0))",
                Some("1"),
            ),
            (
                "rows = [[3, 1], [4, 1, 5]]\nprint(max(sum(v * v for v in r) for r in rows), '-'.join(str(len(r)) for r in rows), sorted((v for r in rows for v in r), reverse=True))",
                Some("42 2-3 [5, 4, 3, 1, 1]"),
            ),
            // A generator kept as a value stays lazy.
            (
                "it = iter(range(6))\ng = (v * 2 for v in it)\nprint(next(g), next(it), list(g))",
                Some("0 1 [4, 6, 8, 10]"),
            ),
            // A rebound name is left alone.
            ("def sum(g):\n    return next(g)\nprint(sum(v for v in [7, 8]))", Some("7")),
        ] {
            assert_eq!(evaluate(body, 0).as_deref(), expected, "{body}");
        }
    }

    #[test]
    fn closing_a_generator_runs_its_cleanup() {
        for (body, expected) in [
            (
                "log = []\ndef g():\n    try:\n        yield 1\n        yield 2\n    except ValueError:\n        log.append('no')\n    finally:\n        log.append('end')\nx = g()\nlog.append(next(x))\nx.close()\nx.close()\nprint(log, next(x, 'done'))",
                Some("[1, 'end'] done"),
            ),
            // A value sent in still arrives, and a finished generator closes quietly.
            (
                "def echo():\n    got = yield 'ready'\n    while True:\n        got = yield got * 2\ne = echo()\nprint(next(e), e.send(4), e.send(5))\ne.close()\nprint(next(e, None))",
                Some("ready 8 10\nNone"),
            ),
            // A generator that swallows the request cannot be reproduced.
            (
                "def g():\n    while True:\n        try:\n            yield 1\n        except BaseException:\n            pass\nx = g()\nnext(x)\nx.close()\nprint('closed')",
                None,
            ),
            // Closing before the first step cannot be reproduced either.
            ("def g():\n    yield 1\nx = g()\nx.close()\nprint(list(x))", None),
        ] {
            assert_eq!(evaluate(body, 0).as_deref(), expected, "{body}");
        }
    }
}
