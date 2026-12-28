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

pub fn prepare(source: &str) -> Option<String> {
    let codecs = source.contains("encode") || source.contains("decode");
    if !codecs
        && !source
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|name| restricted(name) || name == "input")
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
    if pass.read_input {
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
}
