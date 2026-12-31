//! The conditions on a row: which kinds stand together, apart or at the
//! ends, read one after another from a stretch of text.
use super::rows::{Rule, Shelf};
use super::text::{cap, eat};

/// Ways of saying that things form one unbroken run.
macro_rules! joined {
    () => {
        concat!(
            r"(?:(?:next to|beside|adjacent to|alongside) (?:one another|each other)|side by side",
            r"|together|adjacent|consecutive|contiguous|neighbours|neighbors|touching",
            r"|in (?:consecutive|adjacent|neighbouring|neighboring) (?:places|positions|spots|slots))",
            r"(?:,? (?:as|in|forming|to form|making) (?:an? |one )?",
            r"(?:unbroken |single |solid |continuous |contiguous |uninterrupted )*",
            r"(?:block|group|unit|run|cluster|bunch|stretch))?",
            r"|(?:as|in) (?:an? |one )?",
            r"(?:unbroken |single |solid |continuous |contiguous |uninterrupted )*",
            r"(?:block|group|unit|run|cluster|bunch|stretch)"
        )
    };
}

/// "the three novels", "all the novels", "both atlases".
macro_rules! group {
    () => {
        concat!(
            r"(?:the |all (?:of )?the |all |both (?:of the )?)?(?:(",
            num!(),
            r") )?([a-z]+)"
        )
    };
}

/// What may stand between the things and where they stand: "must hang",
/// "are all kept", "have to be". One group: a verb this tool does not
/// know, which the caller checks is not a word that changes the meaning.
macro_rules! stand {
    () => {
        concat!(
            r"(?:(?:must|have to|has to|should|need to|are to|is to|will|shall|always|all) )*",
            r"(?:(?:be|are|is|stay|remain|get|end up) )?(?:([a-z]+) )??"
        )
    };
}

/// A verb the patterns let through unread must be one of standing or
/// placing: any other ("hate", "stop") may turn the rule round.
fn plain(verb: &str) -> bool {
    #[rustfmt::skip]
    const STANDS: &[&str] = &[
        "", "stand", "stands", "standing", "sit", "sits", "sitting", "hang", "hangs", "hanging",
        "hung", "lie", "lies", "lying", "go", "come", "appear", "stay", "remain", "kept", "keep",
        "put", "placed", "set", "seated", "arranged", "positioned", "located", "displayed", "shown",
        "stored", "shelved", "planted", "parked", "lined", "grouped", "played", "performed", "run",
        "all", "both", "end", "found", "written", "laid", "left", "sung", "presented", "scheduled",
    ];
    STANDS.contains(&verb)
}

fn rules<'a>(text: &'a str, shelf: &Shelf) -> Option<(Vec<Rule>, &'a str)> {
    // A denial comes first so that "are not together" is never read as
    // "are ... together" with an unknown word in between.
    if let Some((found, rest)) = eat(
        rule!(
            group!(),
            r" (?:(?:are|is|do|does|must|can|may|should|will|could|shall) (?:not|never)",
            r"|cannot|never|mustn't|can't|don't|aren't|shouldn't)",
            r"(?: (?:allowed|permitted) to)?( all)?(?: (?:be|get|end up))?(?: ([a-z]+))??( all)? ",
            r"(?:",
            joined!(),
            ")"
        ),
        text,
    ) {
        let (kind, size) = shelf.group(cap(&found, 1), cap(&found, 2))?;
        let all = found.get(3).or(found.get(5)).is_some();
        // For three or more, "not together" could mean no two touch or just
        // not all in one run; "not all together" is the only clear wording.
        if size < 2 || (size > 2 && !all) || !plain(cap(&found, 4)) {
            return None;
        }
        return Some((vec![Rule::Split(kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            group!(),
            " ",
            stand!(),
            r"(?:apart|separated|separate|split up|non-adjacent)",
            r"(?: from (?:each other|one another))?",
            r"|no two(?: of the)? ([a-z]+) ",
            stand!(),
            "(?:",
            joined!(),
            ")"
        ),
        text,
    ) {
        if !plain(cap(&found, 3)) || !plain(cap(&found, 5)) {
            return None;
        }
        let kind = if found.get(4).is_some() {
            shelf.plural(cap(&found, 4))?
        } else {
            let (kind, size) = shelf.group(cap(&found, 1), cap(&found, 2))?;
            if size < 2 {
                return None;
            }
            kind
        };
        return Some((vec![Rule::Apart(kind, kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(group!(), " ", stand!(), r"(?:all )?(?:", joined!(), ")"),
        text,
    ) {
        if !plain(cap(&found, 3)) {
            return None;
        }
        let (kind, _) = shelf.group(cap(&found, 1), cap(&found, 2))?;
        return Some((vec![Rule::Block(kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            group!(),
            r" (?:(?:must|have to|should|always|all|are to|will) )*",
            r"(?:forms?|makes?|make up|stand as|sit as|hang as|are|be) ",
            r"(?:an? |one )(?:unbroken |single |solid |continuous |contiguous |uninterrupted )*",
            r"(?:block|group|unit|run|cluster|bunch|stretch)"
        ),
        text,
    ) {
        let (kind, _) = shelf.group(cap(&found, 1), cap(&found, 2))?;
        return Some((vec![Rule::Block(kind)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"no ([a-z]+) (?:stands|is|sits|hangs|lies|may stand|may be|can be|can stand|ends up",
            r"|may hang|can hang|must be|must stand) ",
            r"(?:next to|beside|adjacent to|alongside) (?:an?|any|the|(another)) ([a-z]+)"
        ),
        text,
    ) {
        let (a, b) = (shelf.one(cap(&found, 1))?, shelf.one(cap(&found, 3))?);
        // "another" needs the same kind twice, "a" two different kinds.
        if (a == b) != found.get(2).is_some() {
            return None;
        }
        return Some((vec![Rule::Apart(a, b)], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(
            r"(?:there is )?(?:(an?|the)|no) ([a-z]+) (?:stands|is|sits|hangs|must be|must stand)? ?",
            r"(?:at|on) (each end|both ends|(the left end|the left-hand end|the start|the beginning)",
            r"|(the right end|the right-hand end|the end)|either end|an end)",
            r"(?: of the (?:row|line|shelf))?"
        ),
        text,
    ) {
        let kind = shelf.one(cap(&found, 2))?;
        // "The dictionary" only names a kind of one.
        if cap(&found, 1) == "the" && shelf.kinds.get(kind)?.1 != 1 {
            return None;
        }
        let rule = match (found.get(1).is_some(), cap(&found, 3)) {
            (true, "each end" | "both ends") => Rule::Ends(kind, true, true),
            (false, "either end" | "an end" | "each end" | "both ends") => Rule::Inside(kind),
            (true, _) if found.get(4).is_some() => Rule::Ends(kind, true, false),
            (true, _) if found.get(5).is_some() => Rule::Ends(kind, false, true),
            // "A novel at either end" may mean one end or both.
            _ => return None,
        };
        return Some((vec![rule], rest));
    }
    if let Some((found, rest)) = eat(
        rule!(r"the (?:row|line|shelf) (?:(begins|starts)( and ends)?|ends) with an? ([a-z]+)"),
        text,
    ) {
        let kind = shelf.one(cap(&found, 3))?;
        let left = found.get(1).is_some();
        let right = !left || found.get(2).is_some();
        return Some((vec![Rule::Ends(kind, left, right)], rest));
    }
    let (found, rest) = eat(
        rule!(
            r"(?:all )?(?:the )?([a-z]+) of (?:the same|each) (?:kind|type|sort|category|subject|genre) ",
            r"(?:stand|are|stay|must be|are kept|must stay|remain|sit)(?: all)? (?:",
            joined!(),
            ")"
        ),
        text,
    )?;
    if !shelf.items.is_empty() && cap(&found, 1) != shelf.items {
        return None;
    }
    Some(((0..shelf.kinds.len()).map(Rule::Block).collect(), rest))
}

/// Every rule of a stretch of text, joined by commas, "and", "but" and the
/// like.
pub(super) fn every(text: &str, shelf: &Shelf, all: &mut Vec<Rule>) -> Option<()> {
    let text = re!(r",? (?:while|whereas|yet|though)\b").replace_all(text, " but");
    let text = re!(r"\b(and|but) (?:also |that )+").replace_all(&text, "$1 ");
    let mut rest = text.trim().trim_start_matches("that ");
    for _ in 0..16 {
        // "... but keep the two atlases apart": the verb only links.
        let clause = ["keep ", "keeps ", "have ", "put ", "place ", "leave "]
            .iter()
            .find_map(|verb| rest.strip_prefix(verb))
            .unwrap_or(rest);
        let (more, after) = rules(clause, shelf)?;
        all.extend(more);
        if after.is_empty() {
            return Some(());
        }
        if all.len() > 12 {
            return None;
        }
        rest = [", and ", ", but ", "; and ", ", ", "; ", " and ", " but "]
            .iter()
            .find_map(|joiner| after.strip_prefix(joiner))?;
    }
    None
}
