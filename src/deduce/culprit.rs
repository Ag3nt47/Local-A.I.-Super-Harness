//! A single culprit behind a set of statements of which a known number
//! are true: every suspect is tried against every way the statements
//! could be true or false.

use super::claim::{joined, speaker, Claim};
use super::gist;
use super::text::{self, group, Doc, Lexicon, Reader, Table};
use super::vet;
use std::sync::LazyLock;

// The opening, and the sentence that says how many statements are true.
const COUNTS: Table = &[
    ("statement|statements|claim|claims|remarks", "stmt"),
    (
        "true|correct|truthful|telling the truth|tells the truth|told the truth|tell the truth|honest",
        "T",
    ),
    (
        "false|untrue|lying|lies|lied|a lie|incorrect|wrong|lie",
        "F",
    ),
    ("other|others|rest|remaining|remainder", "other"),
    ("all but", "allbut"),
    // Said of the one who did it: nothing more than "one of them".
    (
        "nobody else was involved|no one else was involved|nobody else took part|no one else took part|acted alone|acting alone|worked alone|working alone",
        "",
    ),
    ("all", "all"),
    ("only|just", "="),
    ("someone|somebody|one person|a single person", "1"),
    ("these|those|them|of|is|are|was|were|it|among|been|has|have|had", ""),
];

// What a suspect says about who did it.
const WORDS: Table = &[
    ("i|me|myself", "me"),
    ("innocent|blameless", "inn"),
    ("telling the truth|tells the truth|told the truth|truthful|honest", "T"),
    ("lying|lies|lied|a liar", "F"),
    ("true|correct", "T"),
    ("false|untrue|wrong|incorrect", "F"),
    ("statement|claim", "stmt"),
    ("one of|either of", "either"),
    ("or else", "or"),
    (
        "it|was|is|am|did|do|does|done|one|culprit|guilty|responsible|to blame|that|both|person|guilty party|guilty one|else",
        "",
    ),
];

// Words that change other puzzles but only tell the story here.
const STORY: &str = "stmt ?missing ?removed ?empty ?moved ?changed ?before ?after ?later ?then \
    ?afterwards ?next ?again ?back ?during ?when ?while ?until ?previous ?second ?third ?half \
    ?also ?too ?every ?all ?any ?always ?best ?worst ?highest ?lowest ?yet ?far ?current ?share ?shared ?shares ?sharing ?together";

static OPENING: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[COUNTS, text::BASE]));
static CLAIMS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[WORDS, text::BASE]));
static REPLIES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[&[("culprit|guilty|person", "")], text::REPLY, text::BASE]));

pub(super) fn solve(sentences: &[text::Sentence]) -> Option<String> {
    let doc = Doc::new(sentences, &OPENING)?;
    let n = doc.people.len();
    if !(2..=8).contains(&n) {
        return None;
    }
    let reader = |lexicon| Reader {
        people: &doc.people,
        values: &[],
        extra: &[],
        lexicon,
    };
    let mut talk: Vec<(usize, Vec<String>)> = Vec::new();
    let mut tally = None;
    let mut deed: Vec<String> = Vec::new();
    let mut nouns: Vec<String> = Vec::new();
    // What the group is called: "the five pupils".
    let mut group: Vec<String> = Vec::new();
    let mut counters: Vec<String> = Vec::new();
    let (mut single, mut listed) = (false, false);
    for line in &doc.body {
        if let Some(quote) = &line.quote {
            // The deed's own words ("ate", "biscuit") carry nothing in a claim.
            let told: Vec<(String, String)> = nouns
                .iter()
                .flat_map(|noun| text::forms(noun))
                .map(|form| (form, String::new()))
                .collect();
            let claims = Reader {
                people: &doc.people,
                values: &[],
                extra: &told,
                lexicon: &CLAIMS,
            };
            let said = vet::clauses(quote)?;
            let said = said.iter().map(|part| claims.read(part)).collect();
            talk.push((speaker(line, &doc.people)?, said));
            continue;
        }
        let said = reader(&OPENING).read(&line.words);
        if !text::speaks(&said, &[]) {
            return None;
        }
        if let Some(counted) = counted(&said) {
            if tally.replace(counted).is_some() {
                return None;
            }
            counters.extend(text::unknown(&said).map(str::to_string));
            continue;
        }
        // The opening: one of the listed people did something. It comes
        // before anybody speaks.
        let one = re!(r"(?:^| )(?:= )?1\b");
        let rest = one.replace_all(&said, "");
        // "The boss's cake" is one thing of the story.
        let rest = re!(r"(\?[a-z-]+) 's").replace_all(&rest, "$1");
        // "One of them did it" is the only use the opening has for a
        // "one"; "moved up one place" is something else. "Each made one
        // statement" is not what says one of them did it either.
        let lower: Vec<String> = line.words.iter().map(|w| w.to_ascii_lowercase()).collect();
        let ones = lower.iter().filter(|w| ["one", "1"].contains(&w.as_str()));
        let of_them = lower.windows(2).filter(
            |pair| matches!(pair, [one, of] if ["one", "1"].contains(&one.as_str()) && of == "of"),
        );
        // "One of them, and only one": the second repeats the first.
        let word = |at: usize| lower.get(at).map_or("", String::as_str);
        let again = (1..lower.len()).filter(|at| {
            ["only", "just", "exactly"].contains(&word(at - 1))
                && ["one", "1"].contains(&word(*at))
                && word(at + 1) != "of"
        });
        let (ones, of_them) = (ones.count(), of_them.count());
        let again = again.count().min(of_them);
        if ones > of_them + again && !said.contains("stmt") {
            return None;
        }
        // Once it is known who they are and that one of them did it,
        // the only thing left to say is who spoke.
        let told = single && listed && !said.contains("stmt");
        if !talk.is_empty() || told {
            return None;
        }
        // Words of the story that matter in other puzzles but not here.
        let story: Vec<&str> = STORY.split(' ').collect();
        for pair in said.split(' ').collect::<Vec<_>>().windows(2) {
            if let [size, noun] = pair {
                let noun = noun
                    .strip_prefix('?')
                    .filter(|_| text::count(size) == Some(n));
                group.extend(noun.map(str::to_string));
            }
        }
        // The deed the question asks about ("somebody ate the cake") is a story.
        let asked = doc.question.iter().flatten().any(|w| {
            let w = w.to_ascii_lowercase();
            w.len() > 2
                && !text::among(gist::CLOSED, &w)
                && text::unknown(&rest).any(|word| gist::kin(word, &w))
        });
        let rest = if asked {
            format!("{n} , {rest}")
        } else {
            rest.into_owned()
        };
        listed |= text::scene(&rest, n, &story)?;
        single |= of_them > 0 && !said.contains("stmt");
        deed.extend(line.words.iter().map(|w| w.to_ascii_lowercase()));
        nouns.extend(text::unknown(&rest).map(str::to_string));
    }
    let total = talk.len();
    let tally = tally?;
    // What the count is of must be the people of the opening, by any
    // word used for them there.
    let speakers = ["suspect", "suspects", "speaker", "speakers"];
    let counts_them = counters
        .iter()
        .all(|word| text::member(word, &group) || speakers.contains(&word.as_str()));
    if !(2..=8).contains(&total) || !single || !listed || !counts_them {
        return None;
    }
    // Counting speakers instead of statements needs one statement each.
    let once = (0..n).all(|p| talk.iter().filter(|(me, _)| *me == p).count() == 1);
    let fits = tally.k <= total
        && tally.total.is_none_or(|t| t == total)
        && tally
            .others
            .is_none_or(|o| Some(o) == total.checked_sub(tally.k))
        && (tally.statements || once);
    if !fits {
        return None;
    }
    let wanted = if tally.truth {
        tally.k
    } else {
        total - tally.k
    };

    let index = |who: usize| {
        let mut own = talk.iter().enumerate().filter(|(_, (me, _))| *me == who);
        own.next()
            .filter(|_| own.next().is_none())
            .map(|(at, _)| at)
    };
    let mut claims = Vec::new();
    for (me, said) in &talk {
        let read = |said: &String| joined(said, &|said| deed_claim(said, *me, n, &index));
        claims.push(Claim::All(said.iter().map(read).collect::<Option<_>>()?));
    }
    // One person must be the only fit, under either reading of "or".
    let guilty = |strict: bool| {
        let fits = |who: &usize| {
            (0..1u32 << total).any(|bits| {
                bits.count_ones() as usize == wanted
                    && claims
                        .iter()
                        .enumerate()
                        .all(|(at, c)| c.holds(bits, *who, strict) == (bits >> at & 1 == 1))
            })
        };
        let mut all = (0..n).filter(fits);
        all.next().filter(|_| all.next().is_none())
    };
    let who = guilty(false).filter(|who| guilty(true) == Some(*who))?;

    // The question asks who did the deed, in the opening's own words or
    // in stock ones such as "Who did it?".
    let question = doc.question.as_ref()?;
    let stock = reader(&CLAIMS).read(question) == "who";
    let (asker, asked) = question.split_first()?;
    let same =
        |a: &str, b: &str| a.strip_suffix('s').unwrap_or(a) == b.strip_suffix('s').unwrap_or(b);
    let told = |word: &String| {
        let word = word.to_ascii_lowercase();
        let small = [
            "a", "an", "the", "of", "them", "it", "was", "is", "that", "did", "has", "had",
        ];
        small.contains(&word.as_str()) || deed.iter().any(|t| same(t, &word))
    };
    let same_deed = asked.len() >= 2 && asked.iter().all(told);
    let asks = ["Who", "Which"].contains(&asker.as_str()) && (stock || same_deed);
    let reply = reader(&REPLIES).read(&doc.reply);
    if !asks || !text::name_only(&reply, &nouns) {
        return None;
    }
    doc.people.get(who).cloned()
}

/// How many statements are true or false, as the puzzle states it.
struct Tally {
    k: usize,
    truth: bool,
    total: Option<usize>,
    others: Option<usize>,
    /// The count is of statements, not of the people who made them.
    statements: bool,
}

// "Exactly one of these five statements is true and the other four are false."
fn counted(said: &str) -> Option<Tally> {
    // "Of these five statements, exactly one is true" puts the total first.
    let total_first = re!(r"^(\d) (stmt) , ((?:= )?\d) (T|F)\b").replace(said, "$3 $1 $2 $4");
    // "One is true; the other five are not."
    let rest_denied = re!(r"\b(T|F)( (?:&|;|,|, &) (?:all )?other(?: \d)?(?: stmt)?) not$");
    let opposite = |caps: &regex::Captures| {
        let other = if group(caps, 1) == "T" { "F" } else { "T" };
        format!("{}{} {other}", group(caps, 1), group(caps, 2))
    };
    let said = rest_denied.replace(&total_first, opposite);
    let said = said.as_ref();
    let caps = re!(
        r"^(?:(?:=|(allbut)) )?(\d)(?: (\d))?(?: (stmt)| \?([a-z]+))? (T|F)",
        r"(?: (?:&|;|,|, &) (?:(?:all )?other(?: (\d))?|()(?:= )?(\d))(?: stmt| \?[a-z]+)?(?: all)? (T|F))?$"
    )
    .captures(said)?;
    let number = |at: usize| caps.get(at).map(|m| text::count(m.as_str()));
    let truth = group(&caps, 6) == "T";
    // "The other four are false", or just "four are false".
    let rest = if caps.get(9).is_some() { 9 } else { 7 };
    let (k, total, others) = (number(2)??, number(3), number(rest));
    let rest_fits = caps.get(10).is_none_or(|m| (m.as_str() == "T") != truth);
    if total == Some(None) || others == Some(None) || !rest_fits || !text::harmless(group(&caps, 5))
    {
        return None;
    }
    let (total, others) = (total.flatten(), others.flatten());
    // "All but one are false" says how many are true.
    let (k, truth, others) = match (caps.get(1), total) {
        (None, _) => (k, truth, others),
        (Some(_), None) if others.is_none() => (k, !truth, None),
        _ => return None,
    };
    Some(Tally {
        k,
        truth,
        total,
        others,
        statements: caps.get(4).is_some(),
    })
}

// One statement about who did it, said by `me`.
fn deed_claim(
    said: &str,
    me: usize,
    n: usize,
    index: &dyn Fn(usize) -> Option<usize>,
) -> Option<Claim> {
    let person = |token: &str| match token {
        "me" => Some(me),
        _ => token
            .strip_prefix('@')
            .and_then(text::digit)
            .filter(|p| *p < n),
    };
    // What somebody else said is true or false.
    if let Some(caps) = re!(r"^(@\d)(?: 's stmt)? (not )?(T|F)$").captures(said) {
        let lying = caps.get(2).is_some() != (group(&caps, 3) == "F");
        return Some(Claim::True(index(person(group(&caps, 1))?)?).when(lying));
    }
    // One or more people named as guilty, or cleared.
    let caps = re!(
        r"^(not |neither |nor |either )?((?:@\d|me)(?: (?:, |or |, or |nor |& |, & )(?:@\d|me))*)(?: who)?( not)?(?: who)?( inn)?(?: either)?$"
    )
    .captures(said)?;
    let list = group(&caps, 2);
    let joins = |word: &str| list.split(' ').filter(|t| *t == word).count();
    // "Neither A nor B, C" does not say what C has to do with it.
    if re!(r"(?:or|nor|&) (?:@\d|me) , (?:@\d|me)").is_match(list) {
        return None;
    }
    let names: Option<Vec<usize>> = list
        .split(' ')
        .filter(|t| ![",", "or", "nor", "&"].contains(t))
        .map(person)
        .collect();
    let names = names.filter(|names| text::distinct(names))?;
    let lead = group(&caps, 1);
    let denials = usize::from(matches!(lead, "not " | "neither " | "nor "))
        + usize::from(caps.get(3).is_some())
        + usize::from(caps.get(4).is_some());
    let several = names.len() > 1;
    let (ors, nors, ands) = (joins("or"), joins("nor"), joins("&"));
    let fine = match (lead, several) {
        // "Neither did B" carries on from a denial before it.
        (_, false) => lead != "either " && denials <= 2,
        // "It was A, B or C", "It was not A or B".
        ("" | "not " | "either ", true) if ors == 1 && nors + ands == 0 => {
            caps.get(3).is_none() && caps.get(4).is_none()
        }
        // "It was one of A and B."
        ("either ", true) if ands == 1 && ors + nors == 0 => {
            caps.get(3).is_none() && caps.get(4).is_none()
        }
        // "It was neither A nor B".
        ("neither ", true) => nors >= 1 && ors + ands == 0 && denials == 1,
        // "A and B are innocent", "A and B did not do it".
        ("", true) => ands == 1 && ors + nors == 0 && denials == 1,
        _ => false,
    };
    let did = Claim::Any(names.into_iter().map(Claim::Did).collect());
    fine.then(|| did.when(denials % 2 == 1))
}
