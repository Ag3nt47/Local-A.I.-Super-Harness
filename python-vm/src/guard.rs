//! Conservative checks inside the same bounded guest as the interpreter.
//! The sandbox is enforced by the host even if a name is constructed at run time.
use ruff_python_ast::{
    token::TokenKind,
    visitor::source_order::{SourceOrderVisitor, TraversalSignal},
    AnyNodeRef, Expr, ExprContext, Identifier,
};
use ruff_python_parser::parse_module;
use ruff_text_size::{Ranged, TextRange};

fn restricted(word: &str) -> bool {
    matches!(
        word,
        "random"
            | "uuid"
            | "time"
            | "datetime"
            | "secrets"
            | "os"
            | "sys"
            | "hash"
            | "id"
            | "open"
            | "exec"
            | "eval"
            | "__import__"
    )
}

/// Special names of which the interpreter does what Python does, or stops.
/// It passes over every other one without a word: a class with `__iadd__`
/// would get `__add__`, one with `__ne__` the opposite of `__eq__`.
const KNOWN: &str = " init new str repr hash eq lt le gt ge bool len contains call \
    iter next getitem setitem delitem enter exit get set set_name init_subclass \
    neg pos invert abs round int float index trunc floor ceil divmod rdivmod \
    add sub mul truediv floordiv mod pow matmul and or xor lshift rshift \
    radd rsub rmul rtruediv rfloordiv rmod rpow rmatmul rand ror rxor rlshift rrshift \
    copy deepcopy post_init match_args all doc version author ";

/// Whether a name is one that Python calls or reads by itself and the
/// interpreter does not.
fn passed_over(name: &str) -> bool {
    let core = name.strip_prefix("__").and_then(|n| n.strip_suffix("__"));
    core.is_some_and(|n| !n.is_empty() && !KNOWN.contains(&format!(" {n} ")))
}

pub fn prepare(source: &str) -> Option<String> {
    let codecs = source.contains("encode") || source.contains("decode");
    if !codecs
        && !source
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|name| restricted(name) || name == "input" || passed_over(name))
    {
        return Some(source.into());
    }
    let module = parse_module(source).ok()?;
    for t in module
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::Identifier)
    {
        if restricted(&source[t.range().to_std_range()]) {
            return None;
        }
    }
    let mut pass = Guard::default();
    pass.visit_body(&module.syntax().body);
    if pass.read_input || pass.passed_over {
        return None;
    }
    if pass.edits.is_empty() {
        return Some(source.into());
    }
    if pass.conflict || source.contains("_sb_codec") {
        return None;
    }
    // Wrap attribute lookup, leaving argument order and nesting intact.
    // Insert the outer wrapper before a nested attribute with the same start.
    let mut text = source.to_owned();
    pass.edits.sort_by_key(|(r, _)| r.start());
    for (range, replacement) in pass.edits.into_iter().rev() {
        text.replace_range(range.to_std_range(), replacement);
    }
    text.insert_str(0, CODECS);
    Some(text)
}

#[derive(Default)]
struct Guard {
    conflict: bool,
    read_input: bool,
    passed_over: bool,
    edits: Vec<(TextRange, &'static str)>,
}

impl Guard {
    fn binding(&mut self, name: &str) {
        self.conflict |=
            matches!(name, "type" | "str" | "bytes" | "*") || name.starts_with("_sb_codec");
    }
}

impl SourceOrderVisitor<'_> for Guard {
    fn enter_node(&mut self, node: AnyNodeRef<'_>) -> TraversalSignal {
        // Defined in a class or put on one later. Reading `__name__` is fine.
        self.passed_over |= match node {
            AnyNodeRef::StmtFunctionDef(def) => passed_over(&def.name),
            AnyNodeRef::ExprName(name) => name.ctx != ExprContext::Load && passed_over(&name.id),
            AnyNodeRef::ExprAttribute(a) => a.ctx != ExprContext::Load && passed_over(&a.attr),
            _ => false,
        };
        match node {
            AnyNodeRef::ExprName(name) if name.ctx != ExprContext::Load => self.binding(&name.id),
            AnyNodeRef::ExprCall(call) if matches!(&*call.func, Expr::Name(name) if name.id == "input") => {
                self.read_input = true
            }
            AnyNodeRef::InterpolatedElement(e) if e.debug_text.is_some() => self.conflict = true,
            AnyNodeRef::ExprAttribute(attr)
                if matches!(attr.attr.as_str(), "encode" | "decode") =>
            {
                let action = if attr.attr.as_str() == "encode" {
                    "),True)"
                } else {
                    "),False)"
                };
                self.edits.push((
                    TextRange::new(attr.start(), attr.value.start()),
                    "_sb_codec((",
                ));
                self.edits
                    .push((TextRange::new(attr.value.end(), attr.end()), action));
            }
            _ => (),
        }
        TraversalSignal::Traverse
    }
    fn visit_identifier(&mut self, id: &Identifier) {
        self.binding(id.as_str());
    }
}

// Monty implements a limited registry. For a known ASCII-compatible encoding,
// the ASCII subrange has exactly the same mapping in both directions. For all
// other unsupported inputs, deliberately request an unresolved name so that
// even a broad 'except' in the source cannot convert a VM limitation to data.
const CODECS: &str = r#"
def _sb_codec(value, writing):
    if (writing and value is str) or (not writing and value is bytes):
        return lambda s,*a,**kw: _sb_codec(s,writing)(*a,**kw)
    if type(value) is not (str if writing else bytes):
        return _sb_codec_unavailable
    def convert(encoding='utf-8', errors='strict'):
        if type(encoding) is not str or type(errors) is not str:
            return _sb_codec_unavailable
        key = encoding.lower().replace('-', '_')
        if key in ('latin_1','latin1','iso_8859_1','iso8859_1','cp1252','windows_1252',
                   'shift_jis','sjis','cp932','euc_jp','gbk','gb2312','big5','euc_kr'):
            if not value.isascii():
                return _sb_codec_unavailable
            encoding = 'ascii'
        elif key not in ('ascii','us_ascii','utf_8','utf8','utf_16','utf16','utf_16_le',
                          'utf_16_be','utf_32','utf32','utf_32_le','utf_32_be'):
            return _sb_codec_unavailable
        if writing:
            return value.encode(encoding, errors)
        return value.decode(encoding, errors)
    return convert
"#;

#[cfg(test)]
mod tests {
    use super::super::evaluate;

    #[test]
    fn codecs_preserve_bytes_and_defer_uncertain_answers() {
        for (body, expected) in [
            ("'abc'.encode('cp1252')", Some("b'abc'")),
            ("'café'.encode('utf-8').decode()", Some("'café'")),
            ("b'foo'.decode(encoding='gbk')", Some("'foo'")),
            ("str.encode('plain', 'euc-jp')", Some("b'plain'")),
            ("'€'.encode('cp1252')", None),
            (
                "try:\n    a='x'.encode('unknown')\nexcept:\n    a=12\na",
                None,
            ),
            (
                "try:\n    a='東京'.encode('shift-jis')\nexcept:\n    a=12\na",
                None,
            ),
        ] {
            assert_eq!(evaluate(body, 2).as_deref(), expected, "{body}");
        }
    }

    #[test]
    fn a_class_with_a_method_the_interpreter_passes_over_is_refused() {
        let class = |method: &str| {
            format!(
                "class A:\n    def __add__(s, o): return 'add'\n    {method}\na = A()\na += 1\na"
            )
        };
        assert_eq!(evaluate(&class("x = 1"), 2).as_deref(), Some("'add'"));
        for method in [
            "def __iadd__(s, o): return 'iadd'",
            "__iadd__ = __add__",
            "def __ne__(s, o): return 1",
            "def __del__(s): print('del')",
            "def __getattribute__(s, n): return 7",
            "__slots__ = ('x',)",
        ] {
            assert_eq!(evaluate(&class(method), 2), None, "{method}");
        }
        assert_eq!(evaluate("class A: pass\nA.__isub__ = 1\n2", 2), None);
        assert_eq!(evaluate("type(3).__name__", 2).as_deref(), Some("'int'"));
    }
}
