//! Choosing and packing whole items: fewest containers for a set of sizes,
//! fewest coins for an amount, and the most valuable load under a limit.
use super::{agree, count, denied, numbers, once, reply_form, same_noun, wants_digits, Sentence};

const MAX_PACKED: usize = 15;
const MAX_AMOUNT: usize = 10_000;
const MAX_COINS: usize = 12;
const MAX_GOODS: usize = 24;
const MAX_LIMIT: usize = 2_000;

fn last_word(phrase: &str) -> &str {
    phrase.rsplit(' ').next().unwrap_or(phrase)
}

// "A file cannot be split between cards", "No parcel may be divided" and
// "Each parcel is either taken whole or left behind": the noun kept whole.
fn kept_whole(sentence: &str) -> Option<&str> {
    let found = re!(
        r"(?i)^(?:(?:an?|each|any|one) ([a-z]+) (?:cannot|can not|can't|may not|must not|must never) be (?:split|divided|spread)(?: up)?|no ([a-z]+) (?:may|can|is to) be (?:split|divided|spread)(?: up)?|([a-z]+) (?:cannot|can not|can't|may not|must not|must never) be (?:split|divided|spread)(?: up)?)(?: (?:between|across|over|among) (?:two |several |different |more than one )?[a-z]+)?$"
    )
    .captures(sentence)
    .or_else(|| {
        re!(
            r"(?i)^each ([a-z]+) (?:(?:is|must be|can only be|may only be)(?: either)? taken (?:whole|entire|complete|in full) or (?:left behind|left|not at all|not taken)|(?:can|may) be (?:taken|chosen|packed|used|carried|picked) (?:at most once|only once|once at most|no more than once))$"
        )
        .captures(sentence)
    })?;
    let noun = [1, 2, 3].into_iter().find_map(|group| found.get(group))?;
    Some(noun.as_str())
}

struct Load<'a> {
    sizes: Vec<u64>,
    items: &'a str,
    containers: &'a str,
    room: u64,
}

// "Ten video files of 47, 43 and 12 GB must be copied onto memory cards
// that each hold exactly 80 GB", or the same with someone doing the packing.
fn load(sentence: &str) -> Option<Load<'_>> {
    let found = re!(
        r"(?i)^(?:(?P<n>[a-z]+|\d+) )?(?P<items>(?:[a-z]+ ){0,2}[a-z]+) (?:of|with sizes of|of sizes|sized|weighing|measuring|lasting) (?P<sizes>(?:\d+(?:, and | and |, ))+\d+) (?P<u>[a-z]+)(?: each)? (?:must|need to|have to|are to|should|will) be (?:copied|stored|packed|loaded|put|placed|saved|fitted|written|shipped|moved|carried|recorded) (?:onto|on|into|in|to) (?P<bins>(?:[a-z]+ ){0,2}[a-z]+) that (?:each )?(?:hold|can hold|take|can take|carry|can carry|have room for)(?: each)?(?: exactly| at most| up to| no more than| a maximum of)? (?P<room>\d{1,7}) (?P<v>[a-z]+)(?: each)?$"
    )
    .captures(sentence)
    .or_else(|| {
        re!(
            r"(?i)^(?:an? (?:[a-z]+ ){0,2}[a-z]+|we|you|i) (?:must|needs? to|has to|have to|wants? to|is to|are to) (?:pack|load|store|copy|put|fit|place|ship|record|save|move) (?:(?P<n>[a-z]+|\d+) )?(?P<items>(?:[a-z]+ ){0,2}[a-z]+) (?:of|with sizes of|of sizes|sized|weighing|measuring|lasting) (?P<sizes>(?:\d+(?:, and | and |, ))+\d+) (?P<u>[a-z]+)(?: each)? (?:onto|on|into|in|to) (?P<bins>(?:[a-z]+ ){0,2}[a-z]+) that (?:each )?(?:hold|can hold|take|can take|carry|can carry|have room for)(?: each)?(?: exactly| at most| up to| no more than| a maximum of)? (?P<room>\d{1,7}) (?P<v>[a-z]+)(?: each)?$"
        )
        .captures(sentence)
    })?;
    if denied(sentence) {
        return None;
    }
    let sizes = numbers(found.name("sizes")?.as_str())?;
    // A leading word that is not a count only describes the items.
    let stated = found.name("n").and_then(|word| count(word.as_str()));
    let same = same_noun(found.name("u")?.as_str(), found.name("v")?.as_str());
    (same && stated.is_none_or(|stated| stated == sizes.len())).then_some(Load {
        sizes,
        items: found.name("items")?.as_str(),
        containers: found.name("bins")?.as_str(),
        room: found.name("room")?.as_str().parse().ok()?,
    })
}

/// The container noun and, when given, the words naming what is held.
fn fewest_containers(sentence: &str) -> Option<(&str, Option<&str>)> {
    let found = re!(
        r"(?i)^(?:what is the (?:smallest|least|minimum|fewest|lowest) number of ([a-z]+)|how many ([a-z]+)(?: at (?:the )?(?:least|minimum))?) (?:(?:that (?:can|will|could) hold|(?:that are |are )?(?:needed|required)(?: at (?:the )?(?:least|minimum))? (?:to hold|for|to store|to take)) (?:all )?(?:of )?(?:the )?((?:[a-z0-9]+ ){0,3}[a-z]+)|(?:that are |are )?(?:needed|required)(?: at (?:the )?(?:least|minimum))?)$"
    )
    .captures(sentence)?;
    Some((
        found.get(1).or(found.get(2))?.as_str(),
        found.get(3).map(|held| held.as_str()),
    ))
}

/// Fewest containers by trying every subset of items: each set of items is
/// scored by containers used and, among equals, the room left in the last.
fn pack(sizes: &[u64], room: u64) -> Option<u64> {
    let total = sizes.len();
    if total == 0 || total > MAX_PACKED || sizes.iter().any(|size| *size == 0 || *size > room) {
        return None;
    }
    let mut best: Vec<Option<(u64, u64)>> = vec![None; 1 << total];
    *best.first_mut()? = Some((1, 0));
    for set in 0..best.len() {
        let Some((used, filled)) = best.get(set).copied().flatten() else {
            continue;
        };
        for (at, size) in sizes.iter().enumerate() {
            if set & (1 << at) != 0 {
                continue;
            }
            let fits = filled.checked_add(*size).filter(|sum| *sum <= room);
            let next = match fits {
                Some(sum) => (used, sum),
                None => (used + 1, *size),
            };
            let slot = best.get_mut(set | 1 << at)?;
            if slot.is_none_or(|old| next < old) {
                *slot = Some(next);
            }
        }
    }
    best.last().copied().flatten().map(|(used, _)| used)
}

pub(super) fn bins(sentences: &[Sentence]) -> Option<String> {
    let (mut cargo, mut whole, mut ask, mut digits) = (None, None, None, None);
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            once(&mut ask, fewest_containers(text)?)?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if let Some(noun) = kept_whole(text) {
            once(&mut whole, noun)?;
        } else {
            once(&mut cargo, load(text)?)?;
        }
    }
    let (cargo, (containers, held)) = (cargo?, ask?);
    digits?;
    let item = last_word(cargo.items);
    if whole.is_some_and(|whole| !same_noun(whole, item))
        || !same_noun(containers, last_word(cargo.containers))
    {
        return None;
    }
    if let Some(held) = held {
        // "all ten files": the item noun, perhaps with the count and the
        // describing words used before.
        let mut words = held.rsplit(' ');
        let known = |word: &str| {
            count(word) == Some(cargo.sizes.len())
                || cargo
                    .items
                    .split(' ')
                    .any(|own| own.eq_ignore_ascii_case(word))
        };
        if !same_noun(words.next()?, item) || !words.all(known) {
            return None;
        }
    }
    let fewest = pack(&cargo.sizes, cargo.room)?;
    if whole.is_none() {
        // Nothing says the items stay whole, so the answer must be the
        // same when they may be divided.
        let sum = cargo
            .sizes
            .iter()
            .try_fold(0u64, |sum, size| sum.checked_add(*size))?;
        if sum.div_ceil(cargo.room) != fewest {
            return None;
        }
    }
    Some(fewest.to_string())
}

// "The kingdom of Vell mints only coins worth 1, 9, 12 and 25 grots."
fn mint(sentence: &str) -> Option<(Vec<u64>, &str)> {
    let found = re!(
        r"(?i)^(?:(?:the )?(?:[a-z']+ ){0,4}?[a-z']+ (?:mints|issues|uses|makes|strikes|accepts)(?: only)? coins (?:worth|of|valued at|with values of|in denominations of)|(?:in (?:[a-z']+ ){0,3}?[a-z']+,? )?(?:the only coins|coins|the coins)(?: in use| available| in circulation)? (?:are worth|come(?: only)? in (?:values|denominations) of|have (?:values|denominations) of)) ((?:\d+(?:, and | and |, ))+\d+) ([a-z]+)(?: each)?$"
    )
    .captures(sentence)?;
    (!denied(sentence)).then_some((numbers(found.get(1)?.as_str())?, found.get(2)?.as_str()))
}

struct Due<'a> {
    amount: usize,
    unit: &'a str,
    exact: bool,
}

// "A toll of exactly 83 grots must be paid with the fewest coins possible,
// and no change is given."
fn due(sentence: &str) -> Option<Due<'_>> {
    let found = re!(
        r"(?i)^an? [a-z]+ of (exactly )?(\d{1,6}) ([a-z]+) (?:must|has to|is to|needs to|should) be paid( exactly)? (?:with|using|in) (?:the fewest(?: possible)? coins(?: possible)?|as few coins as possible|the smallest(?: possible)? number of coins)(,? (?:and|with|as|since|because) no change(?: is| can be| will be)? given)?$"
    )
    .captures(sentence)?;
    Some(Due {
        amount: found.get(2)?.as_str().parse().ok()?,
        unit: found.get(3)?.as_str(),
        exact: [1, 4, 5]
            .into_iter()
            .any(|group| found.get(group).is_some()),
    })
}

/// The fewest coins that make the amount, and that choice when no other
/// choice of as few coins exists.
fn change(values: &[u64], amount: usize) -> Option<(u32, Option<Vec<u64>>)> {
    if amount == 0 || amount > MAX_AMOUNT || values.is_empty() || values.len() > MAX_COINS {
        return None;
    }
    // fewest[a] is the least number of coins for a, with how many
    // different selections reach it (capped at two).
    let mut fewest: Vec<Option<(u32, u8)>> = vec![None; amount + 1];
    *fewest.first_mut()? = Some((0, 1));
    let mut took: Vec<Vec<bool>> = Vec::with_capacity(values.len());
    for (at, value) in values.iter().enumerate() {
        let value = usize::try_from(*value).ok().filter(|value| *value > 0)?;
        if values.iter().take(at).any(|other| *other as usize == value) {
            return None;
        }
        let mut used = vec![false; amount + 1];
        for sum in value..=amount {
            let Some((coins, ways)) = fewest.get(sum - value).copied().flatten() else {
                continue;
            };
            let with = (coins + 1, ways);
            let slot = fewest.get_mut(sum)?;
            match *slot {
                Some((old, _)) if old < with.0 => {}
                Some((old, other)) if old == with.0 => {
                    *slot = Some((old, other.saturating_add(ways).min(2)));
                }
                _ => {
                    *slot = Some(with);
                    *used.get_mut(sum)? = true;
                }
            }
        }
        took.push(used);
    }
    let (coins, ways) = fewest.last().copied().flatten()?;
    if ways != 1 {
        return Some((coins, None));
    }
    // With a single best selection there are no ties along the way back.
    let mut chosen = Vec::new();
    let mut left = amount;
    for (value, used) in values.iter().zip(&took).rev() {
        let value = *value as usize;
        while left >= value && *used.get(left)? {
            chosen.push(value as u64);
            left -= value;
        }
    }
    (left == 0 && chosen.len() == coins as usize).then_some((coins, Some(chosen)))
}

pub(super) fn coins(sentences: &[Sentence]) -> Option<String> {
    let (mut minted, mut owed, mut which, mut digits, mut largest_first) =
        (None, None, None, None, None);
    let mut exact = false;
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            if let Some(found) = re!(
                r"(?i)^(?:(which coins)|how many coins) (?:are|should be|must be|get|will be) (?:handed over|used|paid|given|needed)$"
            )
            .captures(text)
            {
                once(&mut which, found.get(1).is_some())?;
                continue;
            }
            // The question itself may name the amount.
            let found = re!(
                r"(?i)^what is the (?:fewest|smallest|least|minimum|lowest) number of coins (?:needed |required |that are needed |it takes )?(?:to|that) (?:(make|make up|total|add up to)|pay|give) (exactly )?(\d{1,6}) ([a-z]+)( exactly)?(,? (?:with|and) no change(?: given)?| without change)?$"
            )
            .captures(text)?;
            once(&mut which, false)?;
            once(
                &mut owed,
                Due {
                    amount: found.get(3)?.as_str().parse().ok()?,
                    unit: found.get(4)?.as_str(),
                    exact: [1, 2, 5, 6].into_iter().any(|group| found.get(group).is_some()),
                },
            )?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if let Some(found) = re!(
            r"(?i)^a json array of the coin values(?: as numbers)?,? (?:(largest|highest|biggest|greatest) first|in (descending|decreasing) order|(?:smallest|lowest|least) first|in (?:ascending|increasing) order),? (?:repeating a value once for each coin of that value|repeating each value once per coin|with one entry (?:for each|per) coin|with a value repeated once for each coin of that value)$"
        )
        .captures(reply_form(text).unwrap_or(text))
        {
            once(
                &mut largest_first,
                found.get(1).or(found.get(2)).is_some(),
            )?;
        } else if re!(r"(?i)^no change (?:is|can be|will be) given$").is_match(text) {
            if exact {
                return None;
            }
            exact = true;
        } else if let Some(found) = due(text) {
            once(&mut owed, found)?;
        } else {
            once(&mut minted, mint(text)?)?;
        }
    }
    let ((values, unit), owed) = (minted?, owed?);
    // Without "exactly" or "no change" overpaying might be meant.
    if !same_noun(unit, owed.unit) || !(owed.exact || exact) {
        return None;
    }
    let mut sorted = values;
    sorted.sort_unstable();
    let (fewest, chosen) = change(&sorted, owed.amount)?;
    if !which? {
        return (digits.is_some() && largest_first.is_none()).then(|| fewest.to_string());
    }
    if digits.is_some() {
        return None;
    }
    let mut chosen = chosen?;
    chosen.sort_unstable();
    if largest_first? {
        chosen.reverse();
    }
    serde_json::to_string(&chosen).ok()
}

struct Good<'a> {
    name: &'a str,
    weight: usize,
    /// The unit written after the weight.
    unit: &'a str,
    worth: u64,
}

// "Seven parcels are waiting: stove, 4 kg, worth 19 credits; tent, 7 kg,
// worth 31; ..." or "...: tent (4 kg, value 12), stove (3 kg, value 9)".
// Returns the item noun and the goods.
fn stock<'a>(sentence: &'a str) -> Option<(&'a str, Vec<Good<'a>>)> {
    let found = re!(
        r"(?i)^(?:(?P<n>[a-z]+|\d+) (?P<a>[a-z]+) are (?:waiting|available|on offer|ready|on hand|on the shelf|in the queue)(?: to be [a-z]+| for [a-z]+)?|the (?:available |possible |waiting )?(?P<b>[a-z]+)(?: available| on offer)? are): (?P<list>.+)$"
    )
    .captures(sentence)?;
    let list = found.name("list")?.as_str();
    let mut goods = Vec::new();
    let mut worths = Vec::new();
    let mut add = |item: regex::Captures<'a>| {
        goods.push(Good {
            name: item.get(1)?.as_str(),
            weight: item.get(2)?.as_str().parse().ok()?,
            unit: item.get(3)?.as_str(),
            worth: item.get(4)?.as_str().parse().ok()?,
        });
        worths.push(item.get(5).map(|unit| unit.as_str()));
        Some(())
    };
    if list.contains(';') {
        for entry in list.split(';') {
            let entry = entry.trim();
            let entry = entry.strip_prefix("and ").unwrap_or(entry);
            let item = re!(
                r"(?i)^(?:an? |the )?([a-z][a-z0-9' -]*?),? \(?(\d{1,6}) ?([a-z]+)\)?,? (?:and )?(?:worth|valued at|value) (\d{1,6})(?: ([a-z]+))?$"
            )
            .captures(entry)
            .or_else(|| {
                re!(
                    r"(?i)^(?:an? |the )?([a-z][a-z0-9' -]*?) \((\d{1,6}) ?([a-z]+), (?:worth|value|valued at) (\d{1,6})(?: ([a-z]+))?\)$"
                )
                .captures(entry)
            })?;
            add(item)?;
        }
    } else {
        // Without semicolons only bracketed entries can be told apart,
        // and they must follow one another without gaps.
        let mut end = 0;
        for item in re!(
            r"(?i)(?:^|, (?:and )?| and )(?:an? |the )?([a-z][a-z0-9' -]*?) \((\d{1,6}) ?([a-z]+), (?:worth|value|valued at) (\d{1,6})(?: ([a-z]+))?\)"
        )
        .captures_iter(list)
        {
            let all = item.get(0)?;
            if all.start() != end {
                return None;
            }
            end = all.end();
            add(item)?;
        }
        if end != list.len() {
            return None;
        }
    }
    let stated = found.name("n").map(|word| count(word.as_str()));
    if stated.is_some_and(|stated| stated != Some(goods.len()))
        || goods.len() > MAX_GOODS
        || !agree(&worths)
    {
        return None;
    }
    Some((found.name("a").or(found.name("b"))?.as_str(), goods))
}

/// The greatest total worth within the limit, and the goods that reach it
/// when exactly one selection does.
fn fill(goods: &[Good], limit: usize) -> Option<(u64, Option<Vec<usize>>)> {
    if limit == 0 || limit > MAX_LIMIT || goods.iter().any(|g| g.weight == 0 || g.worth == 0) {
        return None;
    }
    // rows[i][w]: best worth of a selection from the first i goods that
    // weighs exactly w, with how many selections reach it (capped at two).
    let mut rows: Vec<Vec<Option<(u64, u8)>>> = Vec::with_capacity(goods.len() + 1);
    let mut first = vec![None; limit + 1];
    *first.first_mut()? = Some((0, 1));
    rows.push(first);
    for good in goods {
        let before = rows.last()?;
        let mut row = before.clone();
        for weight in good.weight..=limit {
            let Some((worth, ways)) = before.get(weight - good.weight).copied().flatten() else {
                continue;
            };
            let with = (worth.checked_add(good.worth)?, ways);
            let slot = row.get_mut(weight)?;
            *slot = match *slot {
                Some((old, _)) if old > with.0 => continue,
                Some((old, other)) if old == with.0 => {
                    Some((old, other.saturating_add(ways).min(2)))
                }
                _ => Some(with),
            };
        }
        rows.push(row);
    }
    let last = rows.last()?;
    let best = last.iter().flatten().map(|(worth, _)| *worth).max()?;
    let mut tops = last.iter().enumerate().filter_map(|(weight, cell)| {
        cell.filter(|(worth, _)| *worth == best)
            .map(|c| (weight, c.1))
    });
    let (mut weight, ways) = tops.next()?;
    if ways != 1 || tops.next().is_some() {
        return Some((best, None));
    }
    // A single best selection leaves no ties when walking back.
    let mut chosen = Vec::new();
    for (at, good) in goods.iter().enumerate().rev() {
        let here = rows.get(at + 1)?.get(weight).copied().flatten()?;
        let without = rows.get(at)?.get(weight).copied().flatten();
        if without.is_none_or(|(worth, _)| worth != here.0) {
            chosen.push(at);
            weight = weight.checked_sub(good.weight)?;
        }
    }
    (weight == 0).then_some((best, Some(chosen)))
}

pub(super) fn knapsack(sentences: &[Sentence]) -> Option<String> {
    let (mut limit, mut shelf, mut whole, mut ask, mut digits, mut listed) =
        (None, None, None, None, None, None);
    for sentence in sentences {
        let text = sentence.text;
        if sentence.question {
            let found = re!(
                r"(?i)^(?:which (?:set|selection|choice|combination|group|collection|subset) of ([a-z]+) has|which ([a-z]+) (?:should be|must be|are) (?:taken|chosen|carried|loaded|picked) (?:to get|for|to reach|to achieve)|(what is)) the (?:greatest|highest|largest|maximum|most|biggest) total (?:worth|value)(?: that can be (?:taken|carried|lifted|loaded|packed)| (?:it|he|she|they|you|the [a-z ]+?) can (?:take|carry|lift|pack))?(?: without (?:exceeding|going over|breaking|passing) (?:the|that|its) (?:[a-z]+ )?limit)?$"
            )
            .captures(text)?;
            once(&mut ask, found.get(1).or(found.get(2)).map(|noun| noun.as_str()))?;
        } else if wants_digits(text) {
            once(&mut digits, ())?;
        } else if let Some(found) = re!(
            r"(?i)^a json array of the (?:(?:chosen |selected |taken )?(?:([a-z]+) )?names?|names of the (?:chosen |selected |taken )?([a-z]+)),? (?:in alphabetical order|sorted alphabetically|alphabetically)$"
        )
        .captures(reply_form(text).unwrap_or(text))
        {
            once(&mut listed, found.get(1).or(found.get(2)).map(|noun| noun.as_str()))?;
        } else if let Some(noun) = kept_whole(text) {
            once(&mut whole, noun)?;
        } else if let Some(found) = re!(
            r"(?i)^(?:(?:an?|the) (?:[a-z]+ ){0,2}[a-z]+ can (?:lift|carry|hold|take|haul|bear)(?: at most| up to| no more than| a maximum of)?|the (?:weight |load |size |volume |carrying )?limit is) (\d{1,6}) ?([a-z]+)(?: in total| at a time| at once)?$"
        )
        .captures(text)
        {
            if denied(text) {
                return None;
            }
            let size: usize = found.get(1)?.as_str().parse().ok()?;
            once(&mut limit, (size, found.get(2)?.as_str()))?;
        } else {
            once(&mut shelf, stock(text)?)?;
        }
    }
    let ((limit, unit), (noun, goods), whole) = (limit?, shelf?, whole?);
    let named_once = goods.iter().enumerate().all(|(at, good)| {
        goods
            .iter()
            .skip(at + 1)
            .all(|other| !other.name.eq_ignore_ascii_case(good.name))
    });
    // Every weight carries the unit of the limit.
    let weighed_alike = goods.iter().all(|good| same_noun(good.unit, unit));
    if !weighed_alike || !same_noun(whole, noun) || !named_once {
        return None;
    }
    let (best, chosen) = fill(&goods, limit)?;
    let Some(asked) = ask? else {
        return (digits.is_some() && listed.is_none()).then(|| best.to_string());
    };
    let listed = listed?;
    if digits.is_some() || !same_noun(asked, noun) || listed.is_some_and(|l| !same_noun(l, noun)) {
        return None;
    }
    let mut chosen: Vec<&str> = chosen?
        .into_iter()
        .filter_map(|at| goods.get(at).map(|good| good.name))
        .collect();
    if chosen.is_empty() {
        return None;
    }
    chosen.sort_by_key(|name| name.to_ascii_lowercase());
    serde_json::to_string(&chosen).ok()
}
