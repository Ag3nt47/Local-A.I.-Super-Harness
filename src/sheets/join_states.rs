//! Which states of a row count and which do not.

use super::{leaves_out, Prose, Sent};

/// The parts of a sentence that can each say something else: cut before
/// words that turn the sense.
pub(super) fn parts(s: &Sent) -> Vec<(usize, usize)> {
    let mut cuts: Vec<usize> = re!(
        r"(?-u); | \(|\) |, so\b|\b(?:but|while|whereas|however|though|except|excluding|apart from|other than|barring|unless|and not|and (?:ignore|skip|drop|exclude|omit|leave)|not counting)\b"
    )
    .find_iter(&s.low)
    .map(|m| m.start())
    .collect();
    cuts.insert(0, 0);
    cuts.push(s.low.len());
    cuts.windows(2)
        .filter_map(|w| Some((*w.first()?, *w.get(1)?)))
        .filter(|(a, b)| a < b)
        .collect()
}

/// What a stretch of text says of the states in it: that they are out, and
/// that they count. Counting is a verdict too: it has to be said, not presumed.
pub(super) fn verdict(bare: &str) -> (bool, bool) {
    let out = leaves_out().is_match(bare)
        || re!(
            r"(?-u)\b(?:not|never|no|nothing|nobody|none|neither|nor|without|cannot|\w+n't|except|apart from|other than|barring|unless|zero|forget|void|worthless|wasted|lost|(?:leave|leaves|leaving|left|keep|keeps|kept|take|takes|strike|cross|throw|throws|cut|rule|rules) (?:[\w~]+ ){1,3}out|stay\w* (?:[\w~]+ ){0,2}out|out of (?:it|the)|disallowed|ineligible)\b"
        )
        .is_match(bare);
    let counts = re!(
        r"(?-u)\b(?:count\w*|includ\w+|use|uses|used|only|worth|valid|both|earn\w*|pays?|add\w*|keep\w*|kept|matters?|good|stand|stands|real|bring\w*|scores?|scored|raise[sd]?|make|makes|contribute\w*|qualif\w+|consider\w*|take\w*|total\w*|sum\w*|go|goes|stays? in|do|does|charged|billed|in full|into account|toward\w*|income|all)\b"
    )
    .is_match(bare);
    (out, counts)
}

/// The same parts, cut also at a comma with a state and a verdict of its own
/// on either side: "leave the void ones out, paid and invoiced are good".
pub(super) fn stretches(s: &Sent, states: &[&str]) -> Vec<(usize, usize)> {
    let whole = |from: usize, to: usize| {
        let text = s.text(from, to);
        let named = states.iter().any(|state| {
            names_low(text, &state.to_ascii_lowercase())
                .next()
                .is_some()
        });
        let (out, counts) = verdict(text);
        // "... so leave them out" is a verdict on what went before.
        let them = re!(r"(?-u)\b(?:them|those)\b").is_match(text) && leaves_out().is_match(text);
        named && (out || counts) || them
    };
    let mut out = Vec::new();
    for (mut from, to) in parts(s) {
        let commas: Vec<usize> = re!(r"(?-u), | (?:and|but|while) ")
            .find_iter(s.text(from, to))
            .map(|m| from + m.start())
            .collect();
        for at in commas {
            if whole(from, at) && whole(at, to) {
                out.push((from, at));
                from = at;
            }
        }
        out.push((from, to));
    }
    out
}

/// Where a lower-case text holds a word or phrase whole.
pub(super) fn names_low<'t>(text: &'t str, low: &'t str) -> impl Iterator<Item = usize> + 't {
    let edge = |b: Option<&u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric());
    let bytes = text.as_bytes();
    // "Work it out", "comes in": the end of a verb, not the state "out".
    let tail = ["out", "in", "on", "off", "up"].contains(&low);
    let verb = re!(
        r"(?-u)\b(?:work|figure|com|tak|leav|find|sort|giv|cross|strik|left|point|turn|miss|carr|set|cut|rul|put|add|fill|sign|sent|send)\w*(?: \w+){0,3} $"
    );
    text.match_indices(low)
        .map(|(at, _)| at)
        .filter(move |&at| !tail || !verb.is_match(text.get(..at).unwrap_or("")))
        .filter(move |&at| {
            edge(at.checked_sub(1).and_then(|i| bytes.get(i))) && edge(bytes.get(at + low.len()))
        })
}

/// Which states count, from what is said of each where it is named.
pub(super) fn counted<'a>(prose: &Prose, states: &[&'a str]) -> Option<Vec<(&'a str, bool)>> {
    let mut said: Vec<(&str, bool)> = Vec::new();
    for (i, s) in prose.sents.iter().enumerate() {
        let mut here = false;
        for (from, to) in stretches(s, states) {
            let part = s.text(from, to);
            let mut named: Vec<&str> = Vec::new();
            for state in states {
                let low = state.to_ascii_lowercase();
                for at in names_low(part, &low) {
                    // A state's name is a name, whatever the word means elsewhere.
                    s.mark(from + at, from + at + low.len());
                    if !named.contains(state) {
                        named.push(state);
                    }
                }
            }
            if named.is_empty() {
                // "... were always charged, so skip them": the verdict is on
                // the states named just before.
                let them = re!(r"(?-u)\b(?:them|those|it|these)\b").is_match(part)
                    && leaves_out().is_match(part);
                // Unless they were named to be left out, it says who "they" are
                // in words that no state is known by.
                let clear = here && said.last().is_some_and(|(_, counts)| !counts);
                if them && !clear {
                    return None;
                }
                continue;
            }
            here = true;
            // "Except", "only" and the like belong to the states of their part.
            for m in re!(r"(?-u)\b(?:except|apart from|other than|barring|unless|only)\b")
                .find_iter(part)
            {
                s.mark(from + m.start(), from + m.end());
            }
            // What is said of the states, with their own names blanked out:
            // "refunded" or "void" as a name is no verdict.
            let mut bare = part.to_string();
            for state in &named {
                bare = bare.replace(&state.to_ascii_lowercase(), "~");
            }
            // "do not skip" would turn the sense twice: too fine to read.
            let twice = re!(r"(?-u)\b(?:not|never|\w+n't|cannot)(?: \w+)? $");
            if leaves_out()
                .find_iter(&bare)
                .any(|m| twice.is_match(bare.get(..m.start()).unwrap_or("")))
            {
                return None;
            }
            let (out, counts) = verdict(&bare);
            // One denial is the verdict itself; a second one turns it back.
            let mut denials = super::deny::turning().find_iter(&bare);
            let kept_out = re!(
                r"(?-u)\b(?:not|never|\w+n't|dont|doesnt|cannot) (?:be |to be |just |to )?(?:stay|stays|leave|left|leaving|omit\w*|skip\w*|exclud\w*|ignor\w*|drop\w*|remov\w*|disregard\w*|forget)\b"
            );
            if kept_out.is_match(&bare) {
                return None;
            }
            if let (Some(_), Some(_)) = (denials.next(), denials.next()) {
                return None;
            }
            if named.len() > 1
                && counts
                && re!(r"(?-u)\b(?:not|never) ~[ -~]* and\b").is_match(&bare)
            {
                return None;
            }
            if out {
                s.turned.borrow_mut().push((from, to));
            }
            // One verdict for several states must stand before or after them
            // all, or it is not plain whose it is.
            let verdict = re!(r"(?-u)\b(?:not|never|no|\w+n't)\b")
                .find(&bare)
                .map(|m| m.start());
            if let (true, Some(at)) = (named.len() > 1 && out, verdict) {
                let (first, last) = (bare.find('~'), bare.rfind('~'));
                if first.is_some_and(|f| f < at) && last.is_some_and(|l| l > at) {
                    return None;
                }
            }
            // The opening may use a state's word in passing: "the kit it hires out".
            let happened = re!(r"(?-u)\b(?:is|are|was|were|been|got|be) ~").is_match(&bare);
            if !out && !counts && i == 0 && !happened {
                continue;
            }
            if !out && !counts {
                return None;
            }
            for state in named {
                if said.iter().any(|(k, way)| *k == state && *way == out) {
                    return None;
                }
                if !said.iter().any(|(k, _)| *k == state) {
                    said.push((state, !out));
                }
            }
        }
        if here {
            s.takes(leaves_out());
            s.touch(&[
                "not", "no", "never", "nothing", "nobody", "none", "neither", "nor", "without",
                "cannot", "don't", "doesn't", "isn't", "aren't", "weren't", "wasn't", "didn't",
                "won't", "ones",
            ]);
        }
    }
    // States left unnamed go the other way from the ones named, which must agree.
    let mut out = Vec::new();
    for state in states {
        let way = match said.iter().find(|(k, _)| k == state) {
            Some((_, way)) => *way,
            None => {
                let mut ways = said.iter().map(|(_, w)| *w);
                let first = ways.next()?;
                if ways.any(|w| w != first) {
                    return None;
                }
                !first
            }
        };
        out.push((*state, way));
    }
    // A reading in which nothing counts is a misreading.
    out.iter().any(|(_, way)| *way).then_some(out)
}
