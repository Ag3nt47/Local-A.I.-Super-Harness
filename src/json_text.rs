//! Whether a text follows the JSON grammar (RFC 8259), and where it stops
//! doing so. A parser that builds values has limits of its own, on nesting,
//! on the size of a number and on what a string can hold. The grammar has
//! none, so such a limit must never be reported as an error in the text.

/// The line and column, both from 1, of the first character after which the
/// text can no longer become valid. A text that ends too early is reported
/// one place behind its last character. Columns count characters.
pub(super) fn error(text: &str) -> Option<(u32, u32)> {
    let mut reader = Reader {
        bytes: text.as_bytes(),
        at: 0,
    };
    if reader.document().is_some() {
        return None;
    }
    // Every byte the grammar asks for is ASCII, so the reader stops only at
    // the first byte of a character.
    let read = &text[..reader.at];
    let start = read.rfind('\n').map_or(0, |i| i + 1);
    let line = read.matches('\n').count() + 1;
    let column = read[start..].chars().count() + 1;
    Some((u32::try_from(line).ok()?, u32::try_from(column).ok()?))
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn next(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn eat(&mut self, byte: u8) -> Option<()> {
        (self.next()? == byte).then(|| self.at += 1)
    }

    fn space(&mut self) {
        while matches!(self.next(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    /// The open brackets are kept in a list, so that depth costs no stack.
    fn document(&mut self) -> Option<()> {
        let mut open = Vec::new();
        self.space();
        loop {
            // A value starts here.
            match self.next()? {
                bracket @ (b'[' | b'{') => {
                    self.at += 1;
                    self.space();
                    let close = bracket + 2;
                    if self.eat(close).is_none() {
                        open.push(close);
                        if close == b'}' {
                            self.key()?;
                        }
                        continue;
                    }
                }
                b'"' => self.string()?,
                b'-' | b'0'..=b'9' => self.number()?,
                b't' => self.word(b"true")?,
                b'f' => self.word(b"false")?,
                b'n' => self.word(b"null")?,
                _ => return None,
            }
            // A value ends here, and with it perhaps what holds it.
            loop {
                self.space();
                let Some(&close) = open.last() else {
                    return (self.at == self.bytes.len()).then_some(());
                };
                if self.eat(close).is_some() {
                    open.pop();
                    continue;
                }
                self.eat(b',')?;
                self.space();
                if close == b'}' {
                    self.key()?;
                }
                break;
            }
        }
    }

    fn key(&mut self) -> Option<()> {
        self.string()?;
        self.space();
        self.eat(b':')?;
        self.space();
        Some(())
    }

    fn word(&mut self, word: &[u8]) -> Option<()> {
        word.iter().try_for_each(|&byte| self.eat(byte))
    }

    fn digits(&mut self) -> Option<()> {
        self.next().filter(u8::is_ascii_digit)?;
        while self.next().is_some_and(|b| b.is_ascii_digit()) {
            self.at += 1;
        }
        Some(())
    }

    fn number(&mut self) -> Option<()> {
        let _ = self.eat(b'-');
        if self.eat(b'0').is_none() {
            self.digits()?;
        }
        if self.eat(b'.').is_some() {
            self.digits()?;
        }
        if matches!(self.next(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.next(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        Some(())
    }

    fn string(&mut self) -> Option<()> {
        self.eat(b'"')?;
        loop {
            match self.next()? {
                b'"' => {
                    self.at += 1;
                    return Some(());
                }
                b'\\' => {
                    self.at += 1;
                    match self.next()? {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => self.at += 1,
                        b'u' => {
                            self.at += 1;
                            for _ in 0..4 {
                                self.next().filter(u8::is_ascii_hexdigit)?;
                                self.at += 1;
                            }
                        }
                        _ => return None,
                    }
                }
                0..=0x1f => return None,
                _ => self.at += 1,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::error;

    #[test]
    fn what_the_grammar_allows_is_valid_without_limits() {
        for depth in [1, 127, 128, 200, 30_000] {
            let list = "[".repeat(depth) + &"]".repeat(depth);
            assert_eq!(error(&list), None, "{depth}");
            let object = r#"{"k":"#.repeat(depth) + "0" + &"}".repeat(depth);
            assert_eq!(error(&object), None, "{depth}");
        }
        for text in [
            "1e999",
            "-1E+400",
            "[2.5e-9999, 123456789012345678901234567890]",
            r#""\ud800""#,
            r#"{"a":"\uDFFF x"}"#,
            r#"{"a":1,"a":2}"#,
            " [ ] ",
            "{ }",
            "\t{\r\n\"\u{e9}\" : [ null , true,false , -0 , 0.0 ] }",
            r#""\"\\\/\b\f\n\r\t\u00e9""#,
        ] {
            assert_eq!(error(text), None, "{text}");
        }
    }

    #[test]
    fn the_first_character_that_cannot_stand_is_named() {
        for (text, place) in [
            ("{bad}", (1, 2)),
            ("{\"a\": 1,\n\"b\": \"x\ny\"}", (2, 8)),
            ("[\"tab\there\"]", (1, 6)),
            ("{\"\u{e9}\":1 x}", (1, 8)),
            ("[\"\u{1f600}\u{e9}\", 01]", (1, 9)),
            ("[1,]", (1, 4)),
            ("{\"a\":1,}", (1, 8)),
            ("[1 2]", (1, 4)),
            ("[1\n,\n  tru]", (3, 6)),
            ("nul", (1, 4)),
            ("[1.]", (1, 4)),
            ("+1", (1, 1)),
            ("[1e]", (1, 4)),
            (r#""\q""#, (1, 3)),
            (r#""\u12G4""#, (1, 6)),
            ("{\"a\"}", (1, 5)),
            ("[1}", (1, 3)),
            ("1 1", (1, 3)),
            ("", (1, 1)),
            ("[[1]", (1, 5)),
            ("'a'", (1, 1)),
            ("[NaN]", (1, 2)),
        ] {
            assert_eq!(error(text), Some(place), "{text}");
        }
        let short = "[".repeat(300) + &"]".repeat(299);
        assert_eq!(error(&short), Some((1, 600)));
    }
}
