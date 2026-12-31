//! Takes the wrapping off a model's reply: thinking aloud, a code fence,
//! marks around the value and a lead-in such as "The answer is". It never
//! changes the value and never chooses between two.
use super::Form;
use serde_json::Value;

/// The value in the reply, still to be checked against the form.
pub(super) fn value(form: &Form, reply: &str) -> Option<String> {
    let text = spoken(reply)?;
    if form.is_json() {
        return json(text);
    }
    let text = unmarked(form, text);
    if form.fits(text) {
        return Some(text.to_owned());
    }
    match form {
        Form::Letter(set) => letter(set, text),
        Form::Line => None,
        _ => {
            let lead = re!(r"(?i)\A(?:the )?(?:final |correct )?answer(?: is|:)\s+");
            let text = lead.find(text).map_or(text, |m| &text[m.end()..]);
            let text = unmarked(form, text);
            let text = unmarked(form, text.strip_suffix('.').unwrap_or(text));
            Some(match form {
                Form::Fraction => re!(r" */ *").replace(text, "/").into_owned(),
                _ => text.to_owned(),
            })
        }
    }
}

/// What the model said after thinking. `None` when it never stopped.
fn spoken(reply: &str) -> Option<&str> {
    let text = match reply.rfind("</think>") {
        Some(at) => &reply[at + "</think>".len()..],
        None => reply,
    };
    (!text.trim_start().starts_with("<think>")).then(|| text.trim())
}

/// The text without a fence and marks that go around all of it.
fn unmarked<'a>(form: &Form, text: &'a str) -> &'a str {
    let mut text = text.trim();
    if let Some(fence) = re!(r"\A```[\w+-]*[ \t]*\r?\n([\s\S]*?)\r?\n?[ \t]*```\z").captures(text) {
        let inside = fence.get(1).map_or("", |m| m.as_str());
        if !inside.contains("```") {
            text = inside.trim();
        }
    }
    // A line may be what a program printed, and then the marks are its own.
    let marks: &[&str] = match form {
        Form::Line => &[],
        _ => &["**", "`", "\"", "'"],
    };
    for mark in marks {
        let inside = text
            .strip_prefix(mark)
            .and_then(|rest| rest.strip_suffix(mark));
        if let Some(inside) = inside.filter(|i| !i.trim().is_empty() && !i.contains(mark)) {
            text = inside.trim();
        }
    }
    text
}

/// The letter a reply opens with, and what follows it.
fn chosen<'a>(set: &[char], text: &'a str) -> Option<(char, &'a str)> {
    let found = re!(
        r"\A(?:(?i:the )?(?i:correct |right |final )?(?i:answer|option|choice)(?i: is|:)?\s+)?",
        r"(?i:option )?[*`]{0,2}\(?([A-Za-z])(?:[*`]{0,2}\z|[).:]{1,2}[*`]{0,2}(?:\s|\z)|[*`]{0,2}\s*\n)"
    )
    .captures(text)?;
    let letter = found[1].chars().next()?.to_ascii_uppercase();
    let rest = text[found.get(0)?.end()..].trim();
    set.contains(&letter).then_some((letter, rest))
}

/// The one option the reply settles on, judged without the options at hand:
/// one line, which names no other letter and denies nothing.
fn letter(set: &[char], text: &str) -> Option<String> {
    let (letter, rest) = chosen(set, text)?;
    let named = re!(
        r"\b([A-Z])\b|(?i:\b(?:is|be|or|and|option|answer|choice|letter)\s+[*`(\x22']*([a-z])\b[^\sa-z]*(?:\z|\s))|(?:\A|[\s(])([a-z])[).:](?:\s|\z)"
    );
    let weighed = named
        .captures_iter(rest)
        .filter_map(|c| c.iter().skip(1).flatten().next()?.as_str().chars().next())
        .map(|c| c.to_ascii_uppercase())
        .any(|c| c != letter && set.contains(&c));
    let denies = re!(
        r"(?i)\b(?:no|not|nor|never|cannot|\w+n['\x{2019}]t|wrong|incorrect|false|untrue|mistaken?|",
        r"eliminated|excluded|rejected|ruled out|fails?|but|because|since|so it|actually|wait|instead|",
        r"correction|sorry|unsure|neither|none|unsafe|unlikely|invalid|(?:is|are|was) (?:out|less|too|weak\w*|worse))\b|",
        r"\A(?:is|was|has|does|would|will|can|could|may|might)\b"
    );
    let single = !rest.contains('\n') && !re!(r"[.!?;]\s+\S").is_match(rest);
    (single && !weighed && !denies.is_match(rest)).then(|| letter.to_string())
}

/// The letter of a reply that says nothing beside it, or repeats the text of
/// that very option. Anything more may be a reason against it.
pub(super) fn option(set: &[char], options: &[(char, String)], reply: &str) -> Option<String> {
    let text = unmarked(&Form::Letter(set.to_vec()), spoken(reply)?);
    let (letter, rest) = chosen(set, text)?;
    let plain = |text: &str| {
        let text = text.replace(['*', '`'], "").to_lowercase();
        let words: Vec<_> = text.split_whitespace().collect();
        words.join(" ").trim_end_matches('.').to_owned()
    };
    let rest = plain(rest);
    let own = |(name, text): &(char, String)| *name == letter && plain(text) == rest;
    (rest.is_empty() || options.iter().any(own)).then(|| letter.to_string())
}

/// The JSON value of a reply that holds nothing else but a lead-in, as it is
/// written there. Prose beside a value may say that it is only the input, an
/// example or a mistake, so any other text leaves the reply alone.
fn json(text: &str) -> Option<String> {
    if serde_json::from_str::<Value>(text).is_ok() {
        return Some(text.to_owned());
    }
    let start = text.find(['[', '{'])?;
    let mut values = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>();
    values.next()?.ok()?;
    let end = start + values.byte_offset();
    let lead = re!(
        r"(?i)\A(?:(?:sure|certainly|of course|okay|ok)[,.!]?\s+)?[*`]*",
        r"(?:(?:here(?: is|['\x{2019}]s)|this is)\s+)?(?:(?:the|your)\s+)?",
        r"(?:(?:final|correct|resulting|requested|complete|valid|json)\s+)*",
        r"(?:json|answer|result|output|array|list|object|response)?",
        r"((?:\s+of(?:\s+[\w-]+){1,3}?)?(?:,?\s+(?:sorted|(?:in|as)\s+(?:json|\w*\s*order))\b)?)(?:\s+is)?\s*:?[*`]*\s*",
        r"(?:```\w*\s*|`)?\z"
    )
    .captures(&text[..start])?;
    let other = re!(r"(?i)\b(?:not|but|inputs?|given|original|example|instead|wrong)\b");
    let closed = re!(r"\A[\s*`.]*\z").is_match(&text[end..]);
    (closed && !other.is_match(&lead[1])).then(|| text[start..end].to_owned())
}
