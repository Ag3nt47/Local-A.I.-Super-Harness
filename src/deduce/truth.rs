//! People who always tell the truth or always lie, sorted out from what
//! they say about each other.

use super::claim::{joined, speaker, Claim};
use super::text::{self, group, Doc, Lexicon, Reader, Table};
use super::vet;
use std::sync::LazyLock;

// How the two kinds are introduced: what each kind's statements are like.
const KINDS: Table = &[
    ("true|truth|truthful|truthfully|honest|honestly", "T"),
    (
        "false|lie|lies|lying|falsely|untrue|falsehood|falsehoods|untruths",
        "F",
    ),
    (
        "always|every|all|only|ever|only ever|everything|invariably|any|anything|whatever|nothing but|each|each one|every one|each of|everyone|everybody|each of them",
        "U",
    ),
    ("never|not|cannot|no", "N"),
    ("either", "either"),
    ("or", "or"),
    ("and|while|whereas|but", "&"),
    ("one or the other|or the other|some|the rest|the others|rest|others", ""),
    ("one of two|one of the two|one of these two|either of two", "either"),
    (
        "two sorts of|two kinds of|two types of|two sorts|two kinds|two types|two tribes|two clans|two groups|two classes|two castes",
        "either",
    ),
    (
        "who|whose|that|which|statement|statements|says|say|said|tells|tell|speaks|speak|makes|make|utters|utter|thing|things|sentence|sentences|is|are|the|a|an|they|he|she|of|can",
        "",
    ),
];

const WORDS: Table = &[
    ("i|me|myself", "me"),
    ("same|alike", "same"),
    ("different|differ|opposite|unlike", "diff"),
    ("us|we|them|here|present", "us"),
    ("both", "both"),
    ("all|everyone|everybody", "all"),
    ("none|nobody|no one", "none"),
    ("only", "="),
    (
        "lying|lies|lie|always lies|always lie|lied|liar|liars|a liar|dishonest|untruthful",
        "F",
    ),
    (
        "telling the truth|tells the truth|tell the truth|truthful|honest|always tells the truth|always tell the truth|truth-teller|truth-tellers",
        "T",
    ),
    ("statement|statements|claim", "stmt"),
    (
        "is|are|am|of|kind|kinds|type|types|sort|sorts|as|from|to|than|each other|one another|there|among|tribe|tribes|clan|clans|group|groups|class|classes|side|sides|camp|camps",
        "",
    ),
];

static SETUP: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[KINDS]));
static CLAIMS: LazyLock<Lexicon> = LazyLock::new(|| Lexicon::new(&[WORDS, text::BASE]));
static REPLIES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[text::REPLY, WORDS, text::BASE]));

pub(super) fn kinds(sentences: &[text::Sentence]) -> Option<String> {
    let doc = Doc::new(sentences, &CLAIMS)?;
    let n = doc.people.len();
    if !(2..=8).contains(&n) {
        return None;
    }
    // The opening names the two kinds and says which one tells the truth.
    let setup = Reader {
        people: &doc.people,
        values: &[],
        extra: &[],
        lexicon: &SETUP,
    };
    let opening = doc.body.iter().take_while(|line| line.quote.is_none());
    // Each kind found: whether it is truthful, the word in front of its noun, its noun.
    let mut found: Vec<(bool, String, String)> = Vec::new();
    let mut nouns: Vec<String> = Vec::new();
    let mut setting: Vec<&[String]> = Vec::new();
    for line in opening {
        let before = found.len();
        let said = setup.read(&line.words);
        if !text::speaks(&said, &[]) {
            return None;
        }
        // "The Truthful, who always speak the truth" names a kind with
        // no noun at all. These are taken out first, so that the word
        // before them is not mistaken for a kind.
        let bare = re!(r"\b(T|F)()( ,| \(| -| :| &) ((?:[UN] )+[TF](?: [TFUN])*)(?: \))?");
        // Otherwise a kind is a noun, perhaps with a describing word in
        // front, followed by what its statements are like. "Truthful
        // folk" is looked for first: in "two sorts of people: truthful
        // folk, who ..." the word belongs to the noun after it.
        // "A knave's statements are all false" has the noun own them.
        let fronted =
            re!(r"(T|F) \?([a-z-]+)( ,| \(| -| :| 's| &)? ((?:[UN] )*[TF](?: [TFUN])*)(?: \))?");
        let kind = re!(
            r"(?:(\?[a-z-]+) )?\?([a-z-]+)( ,| \(| -| :| 's| &)? ((?:[UN] )*[TF](?: [TFUN])*)(?: \))?"
        );
        let said = {
            let mut left = said;
            for pattern in [bare, fronted, kind] {
                for caps in pattern.captures_iter(&left) {
                    let has =
                        |mark: &str| group(&caps, 4).split(' ').filter(|t| *t == mark).count();
                    let honest = match (has("T"), has("F")) {
                        (1.., 0) => has("N") % 2 == 0,
                        (0, 1..) => has("N") % 2 == 1,
                        _ => return None,
                    };
                    found.push((
                        honest,
                        group(&caps, 1).to_string(),
                        group(&caps, 2).to_string(),
                    ));
                }
                left = pattern.replace_all(&left, "").into_owned();
            }
            left
        };
        // Only the sentence that describes a kind may hold other words.
        let rest = if found.len() > before {
            format!("{n} , {said}")
        } else if vet::verdict(&line.words, &doc.people) {
            return None;
        } else {
            setting.push(&line.words);
            said
        };
        text::scene(&rest, n, &["U", "either"])?;
        nouns.extend(text::unknown(&rest).map(str::to_string));
    }
    let [(first, ..), (second, ..)] = found.as_slice() else {
        return None;
    };
    if first == second || nouns.len() > 8 {
        return None;
    }
    found.sort_by_key(|(honest, ..)| !*honest);
    // Role words become `#0.0` for the truthful kind and `#0.1` for the
    // lying kind. Two kinds that share a noun ("honest robots" and "faulty
    // robots") are told apart by the word in front, and the noun is dropped.
    let shared = text::same_noun(&found.first()?.2, &found.last()?.2);
    let mut values = vec![Vec::new()];
    let mut extra: Vec<(String, String)> = Vec::new();
    for (honest, front, noun) in &found {
        let word = front.strip_prefix('?');
        // A kind called "truthful" must be the one that tells the truth.
        let misnamed = word.is_none() && !front.is_empty() && (front == "T") != *honest;
        let named = [Some(noun.as_str()), word]
            .into_iter()
            .flatten()
            .all(text::harmless);
        if misnamed || !named || (shared && front.is_empty()) {
            return None;
        }
        let role = if shared {
            word.unwrap_or("")
        } else {
            noun.as_str()
        };
        values.first_mut()?.push(role.to_string());
        if shared {
            // Every form of the shared noun the prompt uses is dropped.
            let used = doc
                .body
                .iter()
                .flat_map(|line| line.quote.iter().flatten().chain(&line.words));
            let asked = doc.question.iter().flatten().chain(&doc.reply);
            let forms = used.chain(asked).map(|word| word.to_ascii_lowercase());
            let forms = forms.filter(|word| text::same_noun(word, noun));
            extra.extend(forms.map(|form| (form, "kin".to_string())));
        } else {
            nouns.extend(word.map(str::to_string));
        }
    }
    // The opening's other words ("monks", "belong", "order") say nothing
    // in a claim.
    for noun in &nouns {
        let role = |(_, front, kind): &(bool, String, String)| {
            text::same_noun(noun, kind) || front.strip_prefix('?') == Some(noun.as_str())
        };
        if found.iter().any(role) {
            continue;
        }
        extra.extend(
            text::forms(noun)
                .into_iter()
                .map(|form| (form, "kin".to_string())),
        );
    }
    let both = values.first()?;
    // "All three are knaves" is a fact; the setting names both kinds or neither.
    let one_sided = setting.iter().any(|words| {
        let names = |kind: &&String| {
            words
                .iter()
                .any(|w| text::same_noun(&w.to_ascii_lowercase(), kind))
        };
        both.iter().filter(names).count() == 1
    });
    if one_sided {
        return None;
    }
    if both.first() == both.last() && !shared {
        return None;
    }
    let reader = |lexicon| Reader {
        people: &doc.people,
        values: &values,
        extra: &extra,
        lexicon,
    };

    let talk = doc.body.iter().skip_while(|line| line.quote.is_none());
    let mut rules = Vec::new();
    for line in talk {
        let me = speaker(line, &doc.people)?;
        let said = reader(&CLAIMS).read(line.quote.as_ref()?);
        // "A is a robot" says nothing; it must not lend A to what follows.
        if re!(r"(?:^| )(?:@\d|me|us) kin(?: (?:&|,|;|or|nor) |$)").is_match(&said) {
            return None;
        }
        let said = unkinned(&said);
        rules.push((me, joined(&said, &|said| kind_claim(said, me, n))?));
    }
    if rules.is_empty() {
        return None;
    }
    // Exactly one way of sorting the people may fit, under either reading of "or".
    let sorted = |strict: bool| {
        let fits = |bits: &u32| {
            rules
                .iter()
                .all(|(me, claim)| claim.holds(*bits, 0, strict) == (bits >> me & 1 == 1))
        };
        let mut all = (0..1u32 << n).filter(fits);
        all.next().filter(|_| all.next().is_none())
    };
    let bits = sorted(false).filter(|bits| sorted(true) == Some(*bits))?;

    let reply = unkinned(&reader(&REPLIES).read(&doc.reply));
    let question = match &doc.question {
        Some(question) => unkinned(&reader(&CLAIMS).read(question)),
        // "List the knaves": the instruction itself names one kind.
        None => {
            let kinds = ["#0.0", "#0.1", "T", "F"];
            // It may name the kind again: "the knaves' names".
            let mut named = reply.split(' ').filter(|t| kinds.contains(t));
            let kind = named
                .next()
                .filter(|kind| named.all(|other| other == *kind))?;
            format!("who {kind}")
        }
    };
    let caps = re!(
        r"^(who|which|howmany)(?: (\d))?(?: \?([a-z]+))?(?: us)? (?:#0\.(\d)|(T)|(F))(?: us)?$"
    )
    .captures(&question)?;
    let counted = caps
        .get(2)
        .is_none_or(|m| text::count(m.as_str()) == Some(n));
    if !counted || !text::harmless(group(&caps, 3)) {
        return None;
    }
    let lying = match (caps.get(4), caps.get(5)) {
        (Some(role), _) => text::digit(role.as_str()).filter(|k| *k < 2)? == 1,
        (None, honest) => honest.is_none(),
    };
    let mut chosen: Vec<&str> = (0..n)
        .filter(|who| (bits >> who & 1 == 0) == lying)
        .filter_map(|who| doc.people.get(who).map(String::as_str))
        .collect();
    let asked_kind = if lying { "#0.1" } else { "#0.0" };
    if group(&caps, 1) == "howmany" {
        // The instruction may name the kind being counted once more.
        let plain = reply.replace(&format!(" {asked_kind}"), "");
        return text::digits_only(&plain).then(|| chosen.len().to_string());
    }
    // The names as an array in alphabetical order; a kind named in the
    // instruction must be the kind asked about.
    let (mut array, mut names, mut sorted) = (false, false, false);
    for token in reply.split(' ') {
        match token {
            "arr" => array = true,
            "names" => names = true,
            "alpha" => sorted = true,
            "order" | "," | "'s" | "us" | "who" | "that" | "all" => {}
            _ if token == asked_kind => {}
            "T" if !lying => {}
            "F" if lying => {}
            _ if token
                .strip_prefix('?')
                .is_some_and(|word| text::member(word, &nouns)) => {}
            _ => return None,
        }
    }
    let kind_named = reply
        .split(' ')
        .any(|t| ["#0.0", "#0.1", "T", "F"].contains(&t));
    if !(array && sorted && (names || kind_named)) {
        return None;
    }
    chosen.sort_unstable();
    text::json_array(&chosen)
}

// One statement about kinds, said by `me` among `n` people.
// The line without the noun both kinds share.
fn unkinned(line: &str) -> String {
    let kept: Vec<&str> = line.split(' ').filter(|token| *token != "kin").collect();
    kept.join(" ")
}

fn kind_claim(said: &str, me: usize, n: usize) -> Option<Claim> {
    // "Alike: both knights or both knaves" says "alike" twice over.
    let twice = re!(
        r" same (?::|,|-) both (?:T|#0\.0) or both (?:F|#0\.1)$",
        r"| same (?::|,|-) both (?:F|#0\.1) or both (?:T|#0\.0)$"
    )
    .replace(said, " same");
    let said = twice.as_ref();
    let person = |token: &str| match token {
        "me" => Some(me),
        _ => token
            .strip_prefix('@')
            .and_then(text::digit)
            .filter(|p| *p < n),
    };
    let people = |list: &str| -> Option<Vec<usize>> {
        let all: Option<Vec<usize>> = list
            .split(' ')
            .filter(|t| !["&", ",", "nor", "or"].contains(t))
            .map(person)
            .collect();
        all.filter(|list| text::distinct(list))
    };
    let honest = |caps: &regex::Captures, role: usize, truth: usize| match caps.get(role) {
        Some(role) => Some(role.as_str() == "0"),
        None => Some(caps.get(truth)?.as_str() == "T"),
    };
    if let Some(caps) = re!(r"^(@\d|me)(?: 's stmt)? (not )?(?:#0\.([01])|(T|F))$").captures(said) {
        let claim = Claim::Kind(person(group(&caps, 1))?, honest(&caps, 3, 4)?);
        return Some(claim.when(caps.get(2).is_some()));
    }
    if let Some(caps) = re!(
        r"^(neither |both )?((?:@\d|me)(?: (?:, |& |, & |nor )(?:@\d|me))+) (not )?(both |all )?(?:#0\.([01])|(T|F))$"
    )
    .captures(said)
    {
        // "A and B are not knights" could deny both or just one of them.
        if caps.get(3).is_some() && caps.get(4).is_none() {
            return None;
        }
        let side = honest(&caps, 5, 6)?;
        let list = group(&caps, 2);
        let each = |side: bool| -> Option<Vec<Claim>> {
            Some(people(list)?.into_iter().map(|p| Claim::Kind(p, side)).collect())
        };
        return match (group(&caps, 1), list.contains("nor"), caps.get(3)) {
            ("neither ", true, None) if !list.contains('&') => Some(Claim::All(each(!side)?)),
            ("" | "both ", false, negated) => Some(Claim::All(each(side)?).when(negated.is_some())),
            _ => None,
        };
    }
    let alike = |a: usize, b: usize, differ: bool| {
        let same = Claim::Any(vec![
            Claim::All(vec![Claim::Kind(a, true), Claim::Kind(b, true)]),
            Claim::All(vec![Claim::Kind(a, false), Claim::Kind(b, false)]),
        ]);
        (a != b).then(|| same.when(differ))
    };
    if let Some(caps) = re!(r"^(@\d|me) & (@\d|me) (not )?(?:both )?(same|diff)$")
        .captures(said)
        .or_else(|| re!(r"^(@\d|me) ()(not )?(same|diff) (@\d|me)$").captures(said))
    {
        let (a, b) = match group(&caps, 2) {
            "" => (group(&caps, 1), group(&caps, 5)),
            b => (group(&caps, 1), b),
        };
        let differ = caps.get(3).is_some() != (group(&caps, 4) == "diff");
        return alike(person(a)?, person(b)?, differ);
    }
    // "A and B are both knights or both knaves."
    if let Some(caps) =
        re!(r"^(@\d|me) & (@\d|me) (?:either )?both #0\.([01]) or both #0\.([01])$").captures(said)
    {
        let two_kinds = group(&caps, 3) != group(&caps, 4);
        return alike(person(group(&caps, 1))?, person(group(&caps, 2))?, false)
            .filter(|_| two_kinds);
    }
    let everyone: Vec<usize> = (0..n).collect();
    // "Among the five of us there are exactly two ..." names the group first.
    let group_first = re!(r"^(\d us|us)(?: ,)? (=|>=|<=) (\d) (\S+)$").replace(said, "$2 $3 $1 $4");
    // "There are exactly two ... among the five of us" names it last.
    let group_last =
        re!(r"^(=|>=|<=) (\d) (\S+) (\d us|us \d)$").replace(&group_first, "$1 $2 $4 $3");
    let said = group_last.as_ref();
    // "Exactly two of us five are ...", "at least one of A and B is ...".
    if let Some(caps) = re!(
        r"^(=|>=|<=) (\d) (?:(\d) us|us(?: (\d))?|((?:@\d|me)(?: (?:, |& |, & )(?:@\d|me))+)) (?:#0\.([01])|(T|F))$"
    )
    .captures(said)
    .or_else(|| re!(r"^(=|>=|<=) (\d) ()()()#0\.([01])() us$").captures(said))
    {
        let counts_honest = honest(&caps, 6, 7)?;
        let k = text::count(group(&caps, 2))?;
        let stated = caps.get(3).or(caps.get(4)).filter(|m| !m.as_str().is_empty());
        if stated.is_some_and(|m| text::count(m.as_str()) != Some(n)) {
            return None;
        }
        let among = match group(&caps, 5) {
            "" => everyone,
            list => people(list)?,
        };
        let size = among.len();
        if k > size {
            return None;
        }
        // The count is of truthful people, so a count of liars is turned round.
        let (lo, hi) = match group(&caps, 1) {
            "=" => (k, k),
            ">=" => (k, size),
            _ => (0, k),
        };
        let (lo, hi) = if counts_honest {
            (lo, hi)
        } else {
            (size - hi, size - lo)
        };
        return Some(Claim::Count(among, lo, hi));
    }
    // "I am the only knight."
    if let Some(caps) = re!(r"^me = #0\.([01])$").captures(said) {
        let side = group(&caps, 1) == "0";
        let wanted = if side { 1 } else { n - 1 };
        return Some(Claim::All(vec![
            Claim::Kind(me, side),
            Claim::Count(everyone, wanted, wanted),
        ]));
    }
    let caps = re!(r"^(?:(all|none|both)(?: (\d))?(?: us)?|us (all|both)) (?:#0\.([01])|(T|F))$")
        .captures(said)?;
    let side = honest(&caps, 4, 5)?;
    let word = caps.get(1).or(caps.get(3))?.as_str();
    let stated = caps
        .get(2)
        .is_none_or(|m| text::count(m.as_str()) == Some(n));
    if (word == "both" && n != 2) || !stated {
        return None;
    }
    let wanted = if (word == "none") != side { n } else { 0 };
    Some(Claim::Count(everyone, wanted, wanted))
}
