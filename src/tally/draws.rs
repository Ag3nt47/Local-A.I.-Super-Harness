//! Reading a draw from a collection of counted kinds: the contents, how
//! many are drawn and how, and what is asked about them.
use super::chance::{canon, contents, drawing, event, manner, singular, walk, Event, Urn, WALKS};
use super::plain::{aside, people, settled};
use super::text::{cap, cut, fraction, idle, loaded, named, number, opens, small, words, Reply};
use super::{luck, scan, Question};

pub(super) fn solve(question: &Question) -> Option<String> {
    let (ask, setup) = question.low.split_last()?;
    if question.reply != Some(Reply::Fraction) || setup.len() > 4 {
        return None;
    }
    let found = re!(
        r"^(?:(?P<pre>.+), )?(?:then )?(?:what is|what's|find|calculate|determine|compute",
        r"|work out|give|state|write down) the (?:probability|chance|likelihood) ",
        r"(?:that (?P<e>.+?)(?:,? given that (?P<g>.+))?",
        r"|of (?:drawing|getting|picking|obtaining|selecting|seeing|having|taking) (?P<of>.+))$"
    )
    .captures(ask)?;
    // What comes before the question in its sentence is either a condition
    // ("given that ...") or one more statement about the draw ("if ...").
    let mut parts: Vec<String> = setup.to_vec();
    let mut given = found.name("g").map(|m| m.as_str());
    if let Some(pre) = found.name("pre").map(|m| m.as_str()) {
        if let Some(known) = pre.strip_prefix("given that ") {
            if given.replace(known).is_some() {
                return None;
            }
        } else {
            let fact = ["if ", "when ", "suppose ", "once ", "after "]
                .iter()
                .find_map(|lead| pre.strip_prefix(lead))?;
            parts.push(fact.to_string());
        }
    }
    // The contents: a list of counted kinds, found wherever it stands.
    // The noun follows every entry ("4 red marbles and 5 blue marbles") or
    // only the last one ("4 red and 5 blue marbles"), or the list reads
    // "4 are red and 5 are blue" after a stated total.
    let shared = re!(
        "(?:(?P<total>",
        num!(),
        r") (?P<all>[a-z]+)(?: in total| in all| altogether)?",
        r"(?::|[,;]? of which|[,;]? including|[,;]? namely) )?(?P<list>",
        num!(),
        r" (?:(?:are|is) )?[a-z]+(?:(?:, and |, | and )",
        num!(),
        r" (?:(?:are|is) )?[a-z]+)+(?: [a-z]+s\b)?)"
    );
    let repeated = re!(
        "(?P<list>",
        num!(),
        r" [a-z]+ [a-z]+(?:(?:, and |, | and )",
        num!(),
        r" [a-z]+ [a-z]+)+)"
    );
    let mut held = None;
    let mut beyond = String::new();
    for part in parts.iter_mut() {
        let read = |found: &regex::Captures| {
            let at = |group: &str| named(found, group).to_string();
            Some((at("list"), at("total"), at("all")))
        };
        let found = cut(part, shared, read).or_else(|| {
            // The pattern cannot tell where such a list stops, so it is cut
            // after the last entry that ends in the same noun as the first.
            let found = repeated.captures(part)?.name("list")?;
            let noun = found
                .as_str()
                .split([',', ' '])
                .filter(|w| !w.is_empty())
                .nth(2)?;
            let mut end = 0;
            for entry in re!(r"[^,]+?(?:, and |, | and |$)").find_iter(found.as_str()) {
                let entry = entry.as_str().trim_end_matches([',', ' ']);
                let entry = entry
                    .strip_suffix(" and")
                    .unwrap_or(entry)
                    .trim_end_matches(',');
                if entry.rsplit(' ').next() != Some(noun) {
                    break;
                }
                end = found.as_str().find(entry)? + entry.len();
            }
            let list = found.as_str().get(..end)?.to_string();
            let range = found.start()..found.start() + end;
            part.replace_range(range, " ~ ");
            Some((list, String::new(), String::new()))
        });
        if found.is_some() && held.is_some() {
            return None;
        }
        // A list that goes on before what was read has an entry without a
        // count ("an amber, 2 violet and 7 teal beads").
        if found.is_some() {
            let (before, after) = part.split_once('~')?;
            if !opens(before) {
                return None;
            }
            let more = re!(r"^,? ?(?:and|or|plus|with|as well as|along with) (.*)$");
            if let Some(more) = more.captures(after.trim_start()) {
                beyond = cap(&more, 1).to_string();
            }
        }
        held = held.or(found);
    }
    let (list, total, all) = held?;
    let (kinds, counts, noun) = contents(&list)?;
    let noun = if noun.is_empty() { all.as_str() } else { noun };
    let sum: u64 = counts.iter().sum();
    // A list of bare kinds takes its noun from the total stated elsewhere:
    // "there are 15 beads in a pouch: 6 amber, 2 violet and 7 teal".
    let mut stated = String::new();
    if noun.is_empty() {
        let whole = re!(r"\b(", num!(), r") ([a-z]+s)\b");
        for part in parts.iter_mut() {
            let read = |found: &regex::Captures| {
                let fits = number(cap(found, 1)) == Some(sum) && !loaded(cap(found, 2));
                fits.then(|| cap(found, 2).to_string())
            };
            if let Some(found) = cut(part, whole, read) {
                stated = found;
                break;
            }
        }
    }
    let noun = if noun.is_empty() {
        stated.as_str()
    } else {
        noun
    };
    if !noun.ends_with('s')
        || !(all.is_empty() || singular(&all) == singular(noun))
        || !(total.is_empty() || small(&total).and_then(|n| u64::try_from(n).ok()) == Some(sum))
    {
        return None;
    }
    // Nor may it go on after it ("... and teal beads"): the words that
    // follow up to the first number must not name the things again.
    let again = words(&beyond)
        .take(4)
        .take_while(|word| !loaded(word))
        .any(|word| singular(word) == singular(noun));
    if again {
        return None;
    }
    let mut urn = Urn {
        kinds,
        counts,
        noun,
        drawn: 0,
        replaced: false,
        together: false,
    };
    // The draw: how many are taken, said actively or passively.
    let draw = re!(
        r"\b(?:(?:draws?|takes?|picks?|pulls?|selects?|removes?|chooses?|grabs?|withdraws?",
        r"|drew|took|picked|pulled|selected|removed|chose|grabbed|withdrew)",
        r"(?: out)? (?P<a>",
        num!(),
        r")(?: of (?:the|these|them)\b)?|(?P<b>",
        num!(),
        r") (?:of (?:the|these|them) ?)?(?:(?P<noun>[a-z]+) )?(?:are|is|will be|were|was|get|gets) ",
        r"(?:then |to be )?(?:drawn|taken|picked|chosen|selected|removed|pulled|withdrawn)",
        r"(?: out)?)"
    );
    let mut drawn = None;
    for part in parts.iter_mut() {
        let read = |found: &regex::Captures| {
            let said = named(found, "noun");
            if !(said.is_empty() || singular(said) == singular(urn.noun)) {
                return None;
            }
            small(found.name("a").or(found.name("b"))?.as_str())
        };
        if let Some(count) = cut(part, draw, read) {
            if drawn.replace(count).is_some() {
                return None;
            }
        }
    }
    urn.drawn = drawn.filter(|count| (1..=6).contains(count))?;
    let mut joined = parts.join(" ; ");
    manner(&mut joined, &mut urn)?;
    // A remark that the things differ in nothing but their kind is harmless.
    let alike = re!(
        r"\b(?:all )?(?:the )?[a-z]+ are (?:identical|alike|the same)(?: in every way)?,? ",
        r"(?:apart from|except for|except in|other than|but for) (?:their |its )?",
        r"(?:colou?r|type|flavou?r|kind)s?"
    );
    cut(&mut joined, alike, |_| Some(()));
    // A sentence nothing was read from may only be said in passing.
    if joined
        .split(" ; ")
        .any(|part| !part.contains('~') && !aside(part))
    {
        return None;
    }
    // Nothing else in the setting may carry a rule or name one of the kinds.
    let joiners = [
        "if", "then", "and", "there", "suppose", "when", "only", "nothing",
    ];
    // Nor may it speak of one more of the things ("and an amber bead").
    let one = singular(urn.noun);
    // Names of people, which only the text as written tells from verbs.
    let mut known = people(&question.raw);
    known.push(urn.noun.to_string());
    known.extend(joiners.map(str::to_string));
    let known: Vec<&str> = known.iter().map(String::as_str).collect();
    let whole = scan::split(&question.low.join(". "))?;
    // "By a magnet": not every thing is as likely.
    if luck::chosen(&whole)
        || words(&joined).any(|word| word == "by")
        || !joined.split(" ; ").all(|part| settled(part, &known))
        || !idle(&joined, &joiners)
        || words(&joined).any(|word| urn.kinds.contains(&word) || (word == one && word != urn.noun))
    {
        return None;
    }
    let total: u64 = urn.counts.iter().sum();
    let walks = u64::try_from(urn.kinds.len())
        .ok()?
        .checked_pow(u32::try_from(urn.drawn).ok()?)?;
    if walks > WALKS || (!urn.replaced && u64::try_from(urn.drawn).ok()? > total) {
        return None;
    }
    let wanted = match found.name("of") {
        Some(of) => event(&drawing(&canon(of.as_str(), urn.noun))?, &urn)?,
        None => event(named(&found, "e"), &urn)?,
    };
    let given = match given {
        Some(text) => Some(event(text, &urn)?),
        None => None,
    };
    let ordered = wanted.ordered() || given.as_ref().is_some_and(Event::ordered);
    if ordered && urn.together {
        return None;
    }
    let (mut hits, mut base) = (0u128, 0u128);
    let kinds = urn.kinds.len();
    let mut left = urn.counts.clone();
    walk(&urn, &mut left, &mut Vec::new(), 1, &mut |draw, weight| {
        if given.as_ref().is_none_or(|g| g.holds(draw, kinds)) {
            base = base.checked_add(weight)?;
            if wanted.holds(draw, kinds) {
                hits = hits.checked_add(weight)?;
            }
        }
        Some(())
    })?;
    fraction(hits, base)
}
