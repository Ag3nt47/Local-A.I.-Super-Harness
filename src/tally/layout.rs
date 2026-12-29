//! The page folded into running text: bullets, numbered lines, tables,
//! labels and headings.
use super::scan::risky;
use super::text::words;

/// Fold layout into running text: a bullet or a numbered line becomes a
/// sentence of its own, labels such as "Rule 2:" and marks for the examiner
/// are dropped.
pub(super) fn flat(task: &str) -> String {
    let mut out = String::with_capacity(task.len() + 16);
    for line in task.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let item = re!(r"^(?:[-*]+|\(?\d{1,2}[.)]|\(?[a-z]\)|\(?[ivx]{1,4}\))\s+");
        let listed = item.is_match(line);
        let line = item.replace(line, "");
        if !out.is_empty() {
            // A wrapped line goes on in lower case; anything else opens a
            // clause of its own.
            // A row of a table never does.
            let row = line.contains('|')
                || out
                    .rsplit(". ")
                    .next()
                    .is_some_and(|last| last.contains('|'));
            let goes_on = !listed && !row && line.starts_with(|c: char| c.is_ascii_lowercase());
            if goes_on || out.ends_with(['.', '?', '!', ':', ';', ',']) {
                out.push(' ');
            } else {
                out.push_str(". ");
            }
        }
        out.push_str(&line);
    }
    let out = re!(
        r"(?i)^(?:question|problem|exercise|task|puzzle|riddle|(?:worked )?example|round|item|q)\s*",
        r"(?:\d+|one|two|three|four|five|six|seven|eight|nine|ten)\s*(?:\([a-z ,]+\))?\s*[.:),]?\s+"
    )
    .replace(&out, "");
    let out = re!(r"(?i)^for (?:\d+|[a-z]+) points[:,] ").replace(&out, "");
    let out = title(&out);
    let out = dated(out);
    let out = re!(r"(?i)\[\d+\s*(?:marks?|points?|pts)\]").replace_all(out, " ");
    let out = re!(
        r"(?i)\b(?:rule|constraint|condition|clue|fact|hint|step|test|requirement)\s+\d+\s*[:.)]"
    )
    .replace_all(&out, " ; ");
    let out = re!(r"\((?:[a-z]|[ivx]{2,4}|\d)\)").replace_all(&out, " ; ");
    let out = re!(r"\bP\(").replace_all(&out, "probability of (");
    out.replace('|', " : ").replace("->", " : ")
}

/// The text without a title in capitals, unless the title says something
/// the text does not.
fn title(text: &str) -> &str {
    let Some(found) = re!(r"^([A-Z][A-Z' -]{3,50})[.:!] ").captures(text) else {
        return text;
    };
    let (Some(whole), Some(title)) = (found.get(0), found.get(1)) else {
        return text;
    };
    let rest = text.get(whole.end()..).unwrap_or("");
    let below = rest.to_ascii_lowercase();
    let idle = title
        .as_str()
        .to_ascii_lowercase()
        .split([' ', '-'])
        .all(|word| !risky(word) || words(&below).any(|other| other == word));
    if idle {
        rest
    } else {
        text
    }
}

/// The text without a heading that only numbers it: "Diary, page 12."
fn dated(text: &str) -> &str {
    let heading = re!(
        r"^([A-Z][A-Za-z', -]{0,40})?\b(?i:day|page|entry|part|section|chapter|lesson|week|stage|level",
        r"|card|sheet|note|station)\s\d{1,4}[.:]\s"
    );
    let Some(found) = heading.captures(text) else {
        return text;
    };
    let lead = found
        .get(1)
        .map_or("", |lead| lead.as_str())
        .to_ascii_lowercase();
    let idle = !lead.split(|c: char| !c.is_ascii_alphabetic()).any(risky);
    let rest = found.get(0).and_then(|whole| text.get(whole.end()..));
    rest.filter(|_| idle).unwrap_or(text)
}
