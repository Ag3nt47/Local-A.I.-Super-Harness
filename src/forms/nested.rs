//! A flat table regrouped into one JSON object of sorted arrays.

use super::read::{record_words, Page};
use super::sift::{aged_way, harmless, loose_filter, INTRO_WORDS, ORDER_WORDS, VALUE_WORDS};
use super::{count, plain, table, Doc, ASKING};
use serde_json::{Map, Value};

pub(super) fn fits(doc: &Doc) -> bool {
    doc.rows.len() >= 2
        && doc
            .prose
            .iter()
            .flatten()
            .any(|line| line.contains('"') && line.contains("JSON") || line.contains('"'))
        && doc.prose.iter().flatten().any(|line| line.contains("JSON"))
}

struct Rules<'a> {
    group: usize,
    /// Output keys in order: name, column and whether it is a number.
    keys: Vec<(&'a str, usize, bool)>,
    /// Sort column and whether it descends.
    sort: Option<(usize, bool)>,
    /// Filter column, value, and whether rows with that value are kept.
    filter: Option<(usize, &'a str, bool)>,
    drop_empty: bool,
}

/// The header column named at the start of a phrase, with the length of
/// the words that name it. Longer header names are tried first.
fn column_at(header: &[&str], text: &str) -> Option<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let lead = ["the ", "each ", "every ", "their ", "its ", "a ", "an "]
        .iter()
        .find(|l| lower.starts_with(**l))
        .map_or(0, |l| l.len());
    let rest = lower.get(lead..)?;
    let mut order: Vec<usize> = (0..header.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(header.get(*i).map_or(0, |h| h.len())));
    for at in order {
        let name = header.get(at)?.to_ascii_lowercase();
        for form in [name.clone(), format!("{name}s"), name.replace('_', " ")] {
            let Some(after) = rest.strip_prefix(form.as_str()) else {
                continue;
            };
            let tail = [
                "'s name", " names", " name", " numbers", " number", " values", " value",
            ]
            .iter()
            .find(|t| after.starts_with(**t))
            .map_or(0, |t| t.len());
            let end = lead + form.len() + tail;
            let cut = lower.as_bytes().get(end);
            if cut.is_none_or(|b| !b.is_ascii_alphanumeric()) {
                return Some((at, end));
            }
        }
    }
    None
}

fn read_rules<'a>(doc: &Doc<'a>, header: &[&'a str], body: &[Vec<&'a str>]) -> Option<Rules<'a>> {
    let sentences = doc.sentences();
    let rows = doc.rows.get(1..)?;
    let mut page = Page::new(&sentences, record_words(rows), ORDER_WORDS);
    // The keys of the inner objects, each with its type.
    let mut keys = Vec::new();
    let mut key_place = None;
    for hit in page.all(re!(
        r#"(?i)"([a-z_][a-z0-9_ -]*)",? ?(?:\(|- |: |as |is |= )?(?:an? |the )?(string|number|integer|text|numeric|int|str|num)\b\)?"#
    )) {
        let name = hit.get(1)?;
        let at = (0..header.len()).find(|i| header.get(*i).is_some_and(|h| h.eq_ignore_ascii_case(name)))?;
        let number = !matches!(
            hit.get(2)?.to_ascii_lowercase().as_str(),
            "string" | "text" | "str"
        );
        if keys.iter().any(|(k, _, _)| *k == name) {
            return None;
        }
        keys.push((name, at, number));
        key_place = Some(hit.at);
    }
    if let Some(hit) = page.take(re!(concat!(
        r"(?i)\b(?:exactly |just |only |precisely )?(?:the |these )?",
        num!(),
        r" (?:keys|fields|properties|members)\b"
    ))) {
        if count(hit.get(1)?) != i64::try_from(keys.len()).ok() {
            return None;
        }
    }
    if keys.is_empty() {
        return None;
    }
    // A type left standing without its key means a key went unread.
    if page
        .find(re!(r"(?i)\b(?:string|number|integer|text|numeric)\b"))
        .iter()
        .any(|hit| Some(hit.at) == key_place)
    {
        return None;
    }
    // What the outer object is keyed by.
    let lead = page
        .find(re!(r"(?i)\b(?:whose keys are|keyed by|keyed on|with keys (?:that are|being|for|of|taken from)|(?:with |has |having )?(?:one|an?) (?:key|entry|property|member) (?:per|for each|for every)|grouped by|grouping by|group(?:ed)? (?:them |the [a-z]+ )?by|indexed by|organi[sz]ed by|broken down by|split (?:up )?by|bucketed by|(?:the|its|each|every|where the|where each|in which the|in which each) (?:top-level |outer )?keys? (?:is|are|being)) "))
        .into_iter()
        .next()?;
    let (group, used) = column_at(header, page.text(lead.at).get(lead.end()..)?)?;
    page.mark(lead.at, lead.start(), lead.end() + used);
    // The order inside each array.
    let mut sort = None;
    let sorting = page
        .find(re!(r"(?i)\b(?:(?:within|in|inside|for) (?:each|every) (?:array|list|group),? )?(?:sort|order|arrange|rank|list)(?:ed)? (?:(?:each|every|the|those|these|its|their) )?(?:(?:array|list|group)(?:'s)? )?(?:(?:objects|entries|members|items|elements|rows|people) )?(?:by|on|according to) "))
        .into_iter()
        .next();
    if let Some(hit) = sorting {
        let text = page.text(hit.at);
        let (at, used) = column_at(header, text.get(hit.end()..)?)?;
        let from = hit.end() + used;
        let way = re!(r"(?i)^,? ?(?:in )?(?:(smallest first|lowest first|ascending|from (?:the )?(?:lowest|smallest) to (?:the )?(?:highest|largest|biggest)|low to high|increasing|smallest to largest|lowest to highest|a to z|alphabetically|in alphabetical order)|(largest first|highest first|biggest first|descending|from (?:the )?(?:highest|largest|biggest) to (?:the )?(?:lowest|smallest)|high to low|decreasing|largest to smallest|highest to lowest|z to a))(?: order)?").captures(text.get(from..)?);
        let (down, end) = match way {
            Some(c) => (c.get(2).is_some(), from + c.get(0)?.end()),
            None => match aged_way(header.get(at)?, text.get(from..)?) {
                Some((down, used)) => (down, from + used),
                None => (false, from),
            },
        };
        page.mark(hit.at, hit.start(), end);
        // What else the sentence says can only place the sort in the arrays.
        let placing = [
            "within", "inside", "array", "list", "group", "object", "entry", "member", "item",
            "element", "row", "sorted", "ordered", "arranged", "order", "appear", "should", "must",
            "be", "go", "come", "kept", "keep",
        ];
        page.bag_in(hit.at, &[], &placing, &[], 1);
        sort = Some((at, down));
    }
    // The order said as a range: "from the highest qty to the lowest".
    let ranged = page
        .find(re!(r"(?i)\bfrom (?:the )?(?:(highest|largest|biggest|greatest|most)|(lowest|smallest|least|fewest)) "))
        .into_iter()
        .next();
    if let (None, Some(hit)) = (&sort, ranged) {
        let text = page.text(hit.at);
        let (at, used) = column_at(header, text.get(hit.end()..)?)?;
        let from = hit.end() + used;
        let other = re!(r"(?i)^ to (?:the )?(?:(highest|largest|biggest|greatest|most)|(lowest|smallest|least|fewest))\b").captures(text.get(from..)?)?;
        let down = hit.has(1);
        if down != other.get(2).is_some() {
            return None;
        }
        page.mark(hit.at, hit.start(), from + other.get(0)?.end());
        let going = [
            VALUE_WORDS,
            &[
                "go", "run", "listed", "ordered", "arranged", "sorted", "appear",
            ],
        ]
        .concat();
        page.bag_in(hit.at, &[], &going, &[], 1);
        sort = Some((at, down));
    }
    // Which rows are kept: a verb before the condition, or one after it.
    let mut verb_drops = false;
    let mut filter = None;
    let leads = page.find(re!(r"(?i)\b(?:(leave out|omit|drop|exclude|skip|ignore|remove|discard|disregard|filter out)|(keep only|include only|list only|use only|show only|only keep|only include|only list|only show|only use|only)|any|every|all|each|the|[a-z]+)((?: [a-z]+){0,3}?) (?:whose|where(?: the)?|with(?: an?| the)?|that ha(?:s|ve)(?: an?| the)?|having(?: an?| the)?) "));
    for hit in leads {
        let stated = hit.has(1) || hit.has(2);
        let text = page.text(hit.at);
        let parsed = (|| {
            // The noun before the condition is not a place for an order word.
            let lead = hit.get(0)?.to_ascii_lowercase();
            if !harmless(hit.get(3)) || lead.split(' ').any(|w| ORDER_WORDS.contains(&w)) {
                return None;
            }
            let (at, used) = column_at(header, text.get(hit.end()..)?)?;
            let from = hit.end() + used;
            let link = re!(r"(?i)^ (?:is |are |reads |says |equals |of |= |being |shows )?(isn't |is not |not |anything other than |anything but |other than |not equal to |different from |anything except |something other than )?").captures(text.get(from..)?)?;
            let negated = link.get(1).is_some();
            let value_from = from + link.get(0)?.end();
            let rest = text.get(value_from..)?;
            // The value is one this column holds, and the clause ends after it.
            let mut values: Vec<&str> =
                body.iter().filter_map(|row| row.get(at).copied()).collect();
            values.sort_by_key(|v| std::cmp::Reverse(v.len()));
            let value = *values.iter().find(|v| rest.starts_with(**v))?;
            let after = rest.get(value.len()..)?;
            let tail = re!(r"(?i)^ (?:is|are|gets?|should be|must be|will be|is to be|are to be|stays?|remains?) (?:(kept|included|listed|retained|shown|used|wanted|in)|(left out|omitted|dropped|excluded|removed|skipped|ignored|discarded|out|filtered out|taken out))\b").captures(after);
            // "Do not belong in the output" drops them too.
            let barred = re!(r"(?i)^ (?:(?:do|does|should|must|will|shall) not (?:belong|appear|go|count|feature|show up)|(?:are|is) not (?:to be )?(?:included|listed|shown|kept|wanted|output))(?: (?:in|into) (?:the )?(?:output|result|json|object|answer|list|array)s?)?\b").find(after);
            let (dropping, end) = match (&tail, hit.has(1), hit.has(2)) {
                (None, false, false) if barred.is_some() => (true, barred?.end()),
                (Some(c), false, _) => (c.get(2).is_some(), c.get(0)?.end()),
                (None, true, false) => (true, 0),
                (None, false, true) => (false, 0),
                _ => return None,
            };
            let after = after.get(end..)?;
            if !(after.is_empty() || after.starts_with(", ") || after.starts_with(" and ")) {
                return None;
            }
            Some((
                at,
                value,
                dropping == negated,
                value_from + value.len() + end,
                dropping,
            ))
        })();
        match parsed {
            Some((at, value, keep, end, dropped)) => {
                if filter.is_some() {
                    return None;
                }
                page.mark(hit.at, hit.start(), end);
                verb_drops = dropped;
                filter = Some((at, value, keep));
            }
            None if stated => return None,
            None => {}
        }
    }
    if filter.is_none() {
        if let Some((at, value, keep, dropped)) = loose_filter(&mut page, header, body)? {
            verb_drops = dropped;
            filter = Some((at, value, keep));
        }
    }
    // Whether a group left with no rows is listed.
    let mut drop_empty = false;
    let emptied = page
        .take(re!(r"(?i)(?:,? and )?\b(?:leave out|omit|drop|exclude|skip|remove|discard|do not (?:include|list|output|show)|don't (?:include|list|output|show)) (?:(?:any|every|each|all|the) )?([a-z_]+(?: [a-z_]+){0,2}?) (?:(?:that|which|who) )?(?:ends? up|is left|are left|left|winds? up|would be|becomes?|is|are|has|have|having|with|turns? out|comes? out|finish(?:es)?)(?: with| having| being)? (?:nobody|no one|no [a-z]+|empty|nothing|an empty (?:array|list))(?: at all| left| in it| remaining| as a result)?"))
        .or_else(|| {
            page.take(re!(r"(?i)(?:,? and )?\b(?:leave out|omit|drop|exclude|skip|remove|discard) (?:any |all |every )?empty ([a-z_]+(?: [a-z_]+){0,2})"))
        })
        .or_else(|| {
            page.take(re!(r"(?i)(?:,? and )?\b(?:any|an?|every|each) ([a-z_]+(?: [a-z_]+){0,2}?) (?:(?:that|which) )?(?:with|having|left with|has|ends up with|ending up with|is left with) (?:nobody|no one|nothing|no [a-z]+)(?: at all| left| remaining| in it)? (?:(?:is|are|should be|must be|gets|is to be) (?:omitted|left out|dropped|excluded|skipped|removed|discarded|not listed|not included|not shown)|(?:should not|must not|does not|doesn't|is not to|will not|shouldn't|mustn't|is not|isn't|never) (?:appear|be listed|be included|be shown|be output|show up|be present|listed|included|shown|output)(?: at all| in the output| in the result)?)\b"))
        })
        .or_else(|| {
            page.take(re!(r"(?i)(?:,? and )?\b(?:(?:any|an?|every|each|all) )?([a-z_]+) (?:without|lacking|with no|having no|that (?:has|have) no|left with no|with zero)(?: any)?(?: (?:remaining|surviving|other))? [a-z]+(?: left| remaining| at all)? (?:is|are|should be|must be|gets?|is to be|are to be) (?:omitted|left out|dropped|excluded|skipped|removed|discarded|not listed|not included|not shown)\b"))
        });
    // "... are dropped, and so is any group with nothing left."
    let likewise = if emptied.is_none() && verb_drops {
        page.take(re!(r"(?i)(?:,? and )?\b(?:so (?:is|are|too is|too are)|likewise|as (?:is|are)) (?:any|every|each|an?) ([a-z_]+(?: [a-z_]+){0,2}?) (?:(?:that|which) )?(?:has|have|is left with|ends up with|with|having|left with) (?:nobody|no one|nothing|no [a-z]+)(?: at all| left| remaining| in it)?"))
    } else {
        None
    };
    let emptied = emptied.or(likewise);
    // Said any other way, it is still "empty" plus a word for leaving out.
    if emptied.is_none() {
        let name = plain(header.get(group)?);
        let allow = [
            "end", "up", "out", "too", "also", "well", "that", "are", "is", "any", "group", "key",
            "array", "list", "with", "turn", "become", "which", "as", "at", "all", "it", "in",
        ];
        drop_empty = page
            .bag(
                &[
                    "empty|nothing|nobody|no",
                    "leave|left|omit|drop|skip|exclude|remove|discard|omitted",
                ],
                &allow,
                &[&name],
                0,
            )
            .is_some();
    }
    if let Some(hit) = emptied {
        let noun = plain(hit.get(1)?);
        let name = plain(header.get(group)?);
        let generic = [
            "group", "groups", "key", "keys", "array", "arrays", "list", "lists",
        ];
        if noun != name && noun != format!("{name}s") && !generic.contains(&noun.as_str()) {
            return None;
        }
        drop_empty = true;
    }
    // The shape of each value, the task and the reply.
    let shape = [VALUE_WORDS, ASKING].concat();
    // The arrays of objects may be named with the keys or with the grouping.
    let keyed = key_place?;
    if !page.bag_in(keyed, &["array|list", "object"], &shape, &[], 2)
        && !(lead.at != keyed
            && page.bag_in(keyed, &["object"], &shape, &[], 2)
            && page.bag_in(lead.at, &["array|list", "object"], &shape, &[], 2))
    {
        return None;
    }
    if lead.at != keyed {
        page.bag_in(lead.at, &["object"], &shape, &[], 2);
    }
    let task = page
        .bag(
            &[
                "json",
                "turn|convert|reformat|rewrite|change|transform|restructure|express|represent|reshape|translate|make",
            ],
            &[INTRO_WORDS, ASKING].concat(),
            &[],
            4,
        )
        .is_some();
    let reply = page.bag(&["json"], ASKING, &[], 0).is_some();
    ((task || reply) && page.settled()).then_some(Rules {
        group,
        keys,
        sort,
        filter,
        drop_empty,
    })
}

/// A plain whole number, so that it means the same as text and as a number.
fn whole(text: &str) -> Option<i64> {
    let plain = text.len() <= 15 && !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    (plain && (text == "0" || !text.starts_with('0'))).then(|| text.parse().ok())?
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum SortKey {
    Number(i64),
    Text(String),
}

pub(super) fn solve(doc: &Doc) -> Option<String> {
    let (header, body) = table(&doc.rows)?;
    let r = read_rules(doc, &header, &body)?;
    // A column sorts as numbers when it is declared a number or holds only
    // whole numbers, and as text otherwise.
    let numeric = |at: usize| {
        r.keys.iter().find(|(_, k, _)| *k == at).map_or_else(
            || {
                body.iter()
                    .all(|row| row.get(at).is_some_and(|c| whole(c).is_some()))
            },
            |(_, _, number)| *number,
        )
    };
    // Each group keeps (sort key, object) in the order its rows appear.
    let mut groups: Vec<(&str, Vec<(SortKey, Value)>)> = Vec::new();
    let mut emptied = false;
    let mut seen: Vec<&str> = Vec::new();
    for cells in &body {
        let name = *cells.get(r.group)?;
        if !seen.contains(&name) {
            // Names differing only in case may or may not be one group.
            if seen.iter().any(|g| g.eq_ignore_ascii_case(name)) {
                return None;
            }
            seen.push(name);
        }
        if let Some((at, value, keep)) = r.filter {
            let cell = *cells.get(at)?;
            if cell != value && cell.eq_ignore_ascii_case(value) {
                return None;
            }
            if (cell == value) != keep {
                continue;
            }
        }
        let mut object = Map::new();
        for (key, at, number) in &r.keys {
            let cell = *cells.get(*at)?;
            let value = if *number {
                Value::from(whole(cell)?)
            } else {
                Value::from(cell)
            };
            object.insert((*key).to_string(), value);
        }
        let sort_key = match r.sort {
            Some((at, _)) if numeric(at) => SortKey::Number(whole(cells.get(at)?)?),
            Some((at, _)) => SortKey::Text(cells.get(at)?.to_ascii_lowercase()),
            None => SortKey::Number(0),
        };
        let slot = match groups.iter().position(|(g, _)| *g == name) {
            Some(i) => i,
            None => {
                groups.push((name, Vec::new()));
                groups.len() - 1
            }
        };
        groups
            .get_mut(slot)?
            .1
            .push((sort_key, Value::Object(object)));
    }
    emptied |= groups.len() != seen.len();
    // Whether an empty group is listed must have been stated.
    if emptied && !r.drop_empty {
        return None;
    }
    let mut out = Map::new();
    for (name, mut members) in groups {
        if let Some((_, down)) = r.sort {
            members.sort_by(|a, b| a.0.cmp(&b.0));
            if members
                .windows(2)
                .any(|pair| matches!(pair, [a, b] if a.0 == b.0))
            {
                return None;
            }
            if down {
                members.reverse();
            }
        }
        out.insert(
            name.to_string(),
            Value::Array(members.into_iter().map(|(_, v)| v).collect()),
        );
    }
    if out.is_empty() {
        return None;
    }
    serde_json::to_string(&out).ok()
}
