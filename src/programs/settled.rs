//! In which order a program finishes its variables, read from its text.

/// The program with the inside of its strings, comments and regular
/// expressions blanked out. Every byte keeps its place. What a template or a
/// comment says can then not be taken for a statement.
pub(super) fn bare(code: &str, js: bool) -> String {
    let bytes = code.as_bytes();
    let mut out = bytes.to_vec();
    let mut blank = |from: usize, to: usize| {
        for b in &mut out[from..to] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    };
    // For each open `${`, the braces open inside it.
    let mut holes: Vec<usize> = Vec::new();
    // The last byte that is neither blank nor comment, and where it stands.
    let mut before = None;
    let mut i = 0;
    while i < bytes.len() {
        let (b, rest) = (bytes[i], &bytes[i..]);
        let line = || {
            rest.iter()
                .position(|b| *b == b'\n')
                .map_or(bytes.len(), |n| i + n)
        };
        let comment = if js && rest.starts_with(b"/*") {
            Some(code[i + 2..].find("*/").map_or(bytes.len(), |n| i + n + 4))
        } else if js && rest.starts_with(b"//") || !js && b == b'#' {
            Some(line())
        } else {
            None
        };
        if let Some(end) = comment {
            blank(i, end);
            i = end;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        if js && (b == b'`' || b == b'}' && holes.last() == Some(&0)) {
            if b == b'}' {
                holes.pop();
            }
            while end < bytes.len() && bytes[end] != b'`' && !bytes[end..].starts_with(b"${") {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            end = end.min(bytes.len());
            blank(i + 1, end);
            if bytes.get(end) == Some(&b'$') {
                holes.push(0);
                end += 1;
            }
            end = (end + 1).min(bytes.len());
        } else if matches!(b, b'\'' | b'"') {
            let long = !js && (rest.starts_with(b"'''") || rest.starts_with(b"\"\"\""));
            let close = &rest[..if long { 3 } else { 1 }];
            end = i + close.len();
            while end < bytes.len()
                && !bytes[end..].starts_with(close)
                && (long || bytes[end] != b'\n')
            {
                end += if bytes[end] == b'\\' { 2 } else { 1 };
            }
            end = end.min(bytes.len());
            blank(i + close.len(), end);
            end = (end + close.len()).min(bytes.len());
        } else if js && b == b'/' && !operand(code, before) {
            if let Some(m) = re!(r"^/(?:[^/\\\[\n]|\\.|\[(?:[^\]\\\n]|\\.)*\])+/").find(&code[i..])
            {
                end = i + m.end();
                blank(i + 1, end - 1);
            }
        } else if let Some(open) = holes.last_mut() {
            match b {
                b'{' => *open += 1,
                b'}' => *open -= 1,
                _ => (),
            }
        }
        before = Some(end - 1);
        i = end;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether a value ends at `at`, so that a slash after it divides.
fn operand(code: &str, at: Option<usize>) -> bool {
    let Some(at) = at else { return false };
    match code.as_bytes()[at] {
        b')' | b']' | b'}' | b'"' | b'\'' | b'`' => true,
        b if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$') || b >= 0x80 => {
            !re!(r"\b(?:return|typeof|case|in|of|do|else|void|delete|throw|await|yield)$")
                .is_match(code.get(..=at).unwrap_or(""))
        }
        _ => false,
    }
}

/// The same text with everything inside brackets blanked out, line breaks
/// included, so that each statement stands on one line.
fn flat(bare: &str) -> String {
    let mut depth = 0usize;
    let mut out = bare.as_bytes().to_vec();
    for b in &mut out {
        match b {
            b'(' | b'[' | b'{' => {
                depth += 1;
                if depth == 1 {
                    continue;
                }
            }
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => (),
        }
        if depth > 0 {
            *b = b' ';
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The variables a program sets outside its functions, the one whose last
/// change comes last in the text first. A change is an assignment, also
/// inside a loop, or a call such as `append` that stands as a statement.
pub(super) fn settled(code: &str, js: bool) -> Vec<&str> {
    let bare = bare(code, js);
    // Names and their changes by place in the text.
    let (names, mut changes) = if js { javascript(&bare) } else { python(&bare) };
    changes.sort_unstable();
    let mut last = Vec::new();
    for (start, end) in changes.into_iter().rev() {
        let Some(name) = code.get(start..end) else {
            continue;
        };
        if names.iter().any(|(s, e)| code.get(*s..*e) == Some(name)) && !last.contains(&name) {
            last.push(name);
        }
    }
    last
}

type Places = Vec<(usize, usize)>;

fn python(bare: &str) -> (Places, Places) {
    let flat = flat(bare);
    let (mut names, mut edits) = (Places::new(), Places::new());
    // The indent of the function or class whose body this is.
    let mut body: Option<usize> = None;
    let mut at = 0;
    for line in flat.split('\n') {
        let start = at;
        at += line.len() + 1;
        let text = line.trim_start();
        let indent = line.len() - text.len();
        if text.is_empty() || body.is_some_and(|outer| indent > outer) {
            continue;
        }
        body = re!(r"^(?:async\s+def|def|class)\b")
            .is_match(text)
            .then_some(indent);
        if body.is_some() {
            continue;
        }
        let place =
            |base: usize, m: regex::Match| (start + base + m.start(), start + base + m.end());
        // `else: n = 1` is no annotation.
        let mut base = re!(r"^\s*(?:else|try|finally)\s*:")
            .find(line)
            .map_or(0, |m| m.end());
        let word = re!(r"[A-Za-z_]\w*");
        if let Some(c) = re!(r"^\s*(?:async\s+)?for\s+(.+?)\s+in\b").captures(line) {
            let targets = c.get(1).into_iter();
            names.extend(
                targets.flat_map(|m| word.find_iter(m.as_str()).map(move |w| place(m.start(), w))),
            );
        }
        for c in re!(
            r"(?:^|[;:])\s*([A-Za-z_]\w*)(?:\.\w+|\[\s*\])*(?:\.(?:append|appendleft|extend|insert|sort|reverse|update|add|remove|discard|clear|rotate)\(|(?:\.\w+|\[\s*\])\s*(?:[-+*/%|&^@]{1,2}|<<|>>)?=(?:[^=]|$))"
        )
        .captures_iter(&line[base..])
        {
            edits.extend(c.get(1).map(|m| place(base, m)));
        }
        while let Some(c) = re!(
            r"(?:^|[;:])\s*(\*?[A-Za-z_]\w*(?:\s*,\s*\*?[A-Za-z_]\w*)*)\s*,?\s*(?::[^=:]+)?(?:[-+*/%|&^@]{1,2}|<<|>>)?(=)(?:[^=]|$)"
        )
        .captures(&line[base..])
        {
            let (Some(targets), Some(sign)) = (c.get(1), c.get(2)) else {
                break;
            };
            names.extend(
                word.find_iter(targets.as_str())
                    .map(|w| place(base + targets.start(), w)),
            );
            // What follows may be the next target of a chain.
            base += sign.end();
        }
    }
    edits.extend(&names);
    (names, edits)
}

fn javascript(bare: &str) -> (Places, Places) {
    let flat = flat(bare);
    let mut names = Places::new();
    for c in re!(r"(?m)^(?:const|let|var)\s+((?:,[ \t]*\n|[^;\n])*)").captures_iter(&flat) {
        let Some(list) = c.get(1) else { continue };
        let mut at = list.start();
        for part in list.as_str().split(',') {
            if let Some(m) = re!(r"^\s*([A-Za-z_$][\w$]*)\s*(?:=|$)")
                .captures(part)
                .and_then(|c| c.get(1))
            {
                names.push((at + m.start(), at + m.end()));
            }
            at += part.len() + 1;
        }
    }
    let kept = kept(bare);
    let mut edits = names.clone();
    for change in [
        re!(
            r"(?m)(?:^|[^\w$.])([A-Za-z_$][\w$]*)(?:\.[\w$]+|\[[^\]\n]*\])*\s*(?:\+\+|--|(?:[-+*/%&|^]|\*\*|<<|>>>?|&&|\|\||\?\?)?=(?:[^=>]|$))"
        ),
        re!(r"(?:\+\+|--)\s*([A-Za-z_$][\w$]*)"),
        // Only as a statement: `flock = geese.sort()` finishes `flock`.
        re!(
            r"(?m)(?:^|[;{})]|=>)\s*([A-Za-z_$][\w$]*)(?:\.[\w$]+|\[[^\]\n]*\])*\.(?:push|unshift|splice|sort|reverse|fill|set|add|delete|clear)\("
        ),
    ] {
        edits.extend(
            change
                .captures_iter(bare)
                .filter_map(|c| c.get(1))
                .map(|m| (m.start(), m.end()))
                .filter(|(at, _)| !kept.iter().any(|(from, to)| from < at && at < to)),
        );
    }
    (names, edits)
}

/// The bodies of functions and classes that a JavaScript program keeps for
/// later. A function handed to a call, as in `forEach`, runs at once.
fn kept(bare: &str) -> Places {
    // Each open bracket, and whether it begins a body.
    let mut open: Vec<(usize, bool)> = Vec::new();
    let mut bodies = Places::new();
    // The start of the last pair of round brackets that closed.
    let mut round = 0;
    for (i, b) in bare.bytes().enumerate() {
        match b {
            b'(' | b'[' => open.push((i, false)),
            b'{' => {
                let before = bare[..i].trim_end();
                let body = before.ends_with("=>")
                    || re!(r"\bclass\b[^{};()]*$").is_match(before)
                    || before.ends_with(')')
                        && !re!(r"\b(?:if|for|while|switch|catch|with|await)\s*$")
                            .is_match(&bare[..round]);
                let handed = open.iter().any(|(at, _)| bare.as_bytes()[*at] == b'(');
                open.push((i, body && !handed));
            }
            b')' | b']' | b'}' => {
                if let Some((at, body)) = open.pop() {
                    if b == b')' {
                        round = at;
                    }
                    if body {
                        bodies.push((at, i));
                    }
                }
            }
            _ => (),
        }
    }
    bodies
}
