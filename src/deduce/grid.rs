//! Logic grids: a few people each take one different value from each of
//! one to three categories, with clues that tie people and values together.
//! Since nobody shares a value, every clue comes down to "this one is (or
//! is not) the same person as that one", whatever verb it uses.

use super::text::{self, group, Doc, Lexicon, Reader, Table};
use super::vet;
use super::world::{self, Clue, Who};
use std::sync::LazyLock;

// Verbs of having, choosing and using only link somebody to a value. They
// are kept apart from "is", because "A likes the dog owner" does not say
// that A is the dog owner.
pub(super) const LINKS: Table = &[
    (
        "has|have|had|having|owns|own|owned|took up|take up|takes up|taken up|taking up|practises|practise|practised|practices|practice|practiced|likes|like|liked|prefers|prefer|preferred|loves|love|loved|enjoys|enjoy|favours|favour|favors|favor|chooses|choose|chose|chosen|picks|pick|picked|selects|select|selected|takes|take|took|gets|get|got|uses|use|used|keeps|keep|kept|holds|hold|held|goes|go|went|travels|travel|travelled|traveled|comes|come|came|commutes|commute|rides|ride|rode|catches|catch|brings|bring|brought|carries|carry|orders|order|ordered|makes|make|made|buys|buy|bought|belongs|look after|looks after|looked after|looking after|care for|cares for|cared for|caring for|tend|tends|tended|tending|play|plays|played|playing|drink|drinks|drank|drinking|wear|wears|wore|wearing|eat|eats|ate|eating|drive|drives|drove|driving|read|reads|reading|study|studies|studied|studying|speak|speaks|spoke|speaking|grow|grows|grew|growing|cook|cooks|cooked|cooking|bake|bakes|baked|baking|paint|paints|painted|painting|support|supports|supported|supporting|visit|visits|visited|visiting|collect|collects|collected|collecting|teach|teaches|taught|teaching|practise|practises|practised|practising|practice|practices|practiced|practicing|write|writes|wrote|writing|sing|sings|sang|singing|watch|watches|watched|watching|plant|plants|planted|planting|raise|raises|raised|raising|breed|breeds|bred|breeding|fly|flies|flew|flying|sail|sails|sailed|sailing|learn|learns|learned|learnt|learning|work|works|worked|working|live|lives|lived|living|owning|using|choosing|picking|taking|getting|keeping|holding|bringing|carrying|ordering|making|buying|riding|travelling|traveling|going|coming|liking|enjoying|loving|preferring|receive|receives|received|receiving|adopt|adopts|adopted|adopting|attend|attends|attended|attending|join|joins|joined|joining|serve|serves|served|serving|sell|sells|sold|selling|feed|feeds|fed|feeding|walk|walks|walked|walking|train|trains|trained|training|coach|coaches|coached|coaching|follow|follows|followed|following|want|wants|wanted|wanting|pack|packs|packed|packing|bear|bears|bore|sip|sips|sipped|eaten|worn|drunk|taken|given|give|gives|gave|giving",
        "v",
    ),
    ("with", "w"),
    (
        "is|are|was|were|be|does|do|did|by|on|to|of|in|for|favourite|favorite|as|'s|her|his|their|its|she|he|they|them|it|also|too|there",
        "",
    ),
];

// Verbs that do not say that somebody has the thing ("feeds the cat",
// "sold the piano") unless the setting itself uses them for having it.
pub(super) const LOOSE: Table = &[
    ("used to|would like|like to|likes to", "!"),
    ("follow|follows|followed|following", "?follow"),
    ("want|wants|wanted|wanting", "?want"),
    ("feed|feeds|fed|feeding", "?feed"),
    ("sell|sells|sold|selling", "?sell"),
    ("visit|visits|visited|visiting", "?visit"),
    ("train|trains|trained|training", "?train"),
    ("coach|coaches|coached|coaching", "?coach"),
    ("walk|walks|walked|walking", "?walk"),
    ("watch|watches|watched|watching", "?watch"),
    ("give|gives|gave|given|giving", "?give"),
    ("favourite|favorite", "?favourite"),
];

const WORDS: Table = &[
    (
        "one|person|people|someone|owner|holder|user|fan|lover|rider|driver|taker|commuter|traveller|passenger|drinker|player|eater|wearer|keeper|reader|buyer|maker|grower|member|whoever|that|whose",
        "one",
    ),
    ("mapping|maps|mapped", ""),
    ("no two of them|no two", "no2"),
    ("same|identical", "same"),
    ("each|every|all", "each"),
    ("how", "how"),
    ("different|distinct|unique|differently", "diff"),
    ("%list", "list"),
];

static CLUES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[text::TURN, LOOSE, WORDS, LINKS, text::BASE]));
static REPLIES: LazyLock<Lexicon> =
    LazyLock::new(|| Lexicon::new(&[text::REPLY, LOOSE, WORDS, LINKS, text::BASE]));

pub(super) fn solve(sentences: &[text::Sentence]) -> Option<String> {
    let doc = Doc::new(sentences, &CLUES)?;
    let n = doc.people.len();
    if !(2..=8).contains(&n) || doc.body.iter().any(|line| line.quote.is_some()) {
        return None;
    }
    // The opening holds the lists of values; the clues follow it.
    let mut cats: Vec<text::Listing> = Vec::new();
    let mut shapes: Vec<Vec<String>> = Vec::new();
    let mut opening = 0;
    for (at, line) in doc.body.iter().enumerate() {
        let (shape, found) = text::lists(&line.words, n);
        if !found.is_empty() {
            opening = at + 1;
            cats.extend(found);
        }
        shapes.push(shape);
    }
    let all: Vec<&String> = cats.iter().flat_map(|cat| &cat.values).collect();
    if !(1..=3).contains(&cats.len()) || !text::distinct(&all) {
        return None;
    }
    let plain = Reader {
        people: &doc.people,
        values: &[],
        extra: &[],
        lexicon: &CLUES,
    };
    // Around the lists the opening only says that everybody takes a
    // different one. Its other words name the categories and the group.
    let mut labels: Vec<(String, usize)> = Vec::new();
    let mut nouns: Vec<String> = Vec::new();
    // Each "different" announces one list, in the same sentence or later.
    let (mut listed, mut cat, mut differs) = (false, 0, 0);
    for shape in shapes.iter().take(opening) {
        // "The oboe player drinks mint" is a clue wherever it stands.
        let held = |w: &String| {
            all.iter()
                .any(|value| text::same_noun(value, &w.to_ascii_lowercase()))
        };
        if shape.iter().any(held) || vet::lavish(shape, n) {
            return None;
        }
        // "No two of them have the same pet": each has a different one.
        let said = re!(r"\bno2 ((?:[^ ,;&]+ )*?)same\b")
            .replace(&plain.read(shape), "each ${1}diff")
            .into_owned();
        if !text::speaks(&said, &["v", "w", "one"]) {
            return None;
        }
        let names = text::scene(&said, n, &["each", "diff", "list", "one", "v", "w"])?;
        if names && listed {
            return None;
        }
        listed |= names;
        let labelled = names || said.split(' ').any(|t| t == "list" || t == "diff");
        let (mut named, mut counted) = (false, false);
        for token in said.split(' ') {
            match token {
                "diff" => differs += 1,
                "list" if differs > 0 => (cat, differs) = (cat + 1, differs - 1),
                "list" => return None,
                _ if token.starts_with('@') => named = true,
                _ => {}
            }
            // "Five pupils": the word after the head count names the group.
            match token.strip_prefix('?') {
                Some(word) if counted || (names && !named) => nouns.push(word.to_string()),
                Some(word) if labelled => labels.push((word.to_string(), cat)),
                _ => {}
            }
            counted = text::count(token) == Some(n);
        }
    }
    if !listed || cat != cats.len() || differs != 0 {
        return None;
    }
    // The opening's words name their category in the clues, in any of
    // their forms; a word used for two categories names neither.
    let mut extra: Vec<(String, String)> = Vec::new();
    for (word, cat) in &labels {
        let shared = labels.iter().any(|(other, c)| other == word && c != cat);
        let mark = if shared {
            String::new()
        } else {
            format!("~{cat}")
        };
        for form in text::forms(word) {
            extra.extend(["er", "r"].map(|end| (format!("{form}{end}"), "one".to_string())));
            extra.push((form, mark.clone()));
        }
    }
    for noun in &nouns {
        let single = noun.strip_suffix('s').unwrap_or(noun);
        extra.extend([single.to_string(), format!("{single}s")].map(|w| (w, "one".to_string())));
    }
    let values: Vec<Vec<String>> = cats.iter().map(|cat| cat.values.clone()).collect();
    extra.extend(aliases(&values));
    let reader = |lexicon| Reader {
        people: &doc.people,
        values: &values,
        extra: &extra,
        lexicon,
    };
    let grid = Grid { n };
    let read = |clause: &str, subject: Option<Subject>| grid.clause(clause, subject);
    let mut clues = Vec::new();
    for line in doc.body.iter().skip(opening) {
        let said = settled(&reader(&CLUES).read(&line.words))?.0;
        clues.push(text::compound(&said, None, 4, &read)?);
    }
    if clues.is_empty() {
        return None;
    }
    let (question, named) = settled(&reader(&CLUES).read(doc.question.as_ref()?))?;
    let reply = reader(&REPLIES).read(&doc.reply);
    // The category the question names, if it names one.
    let asked = named.first().copied();
    if named.iter().any(|cat| Some(*cat) != asked) {
        return None;
    }
    let size = cats.len();
    // The linking verb of a question carries nothing.
    let question = question
        .split(' ')
        .filter(|t| *t != "v")
        .collect::<Vec<_>>()
        .join(" ");
    if text::name_only(&reply.replace("one ", ""), &nouns) {
        let caps = re!(r"^(?:who|which) [#$](\d)\.(\d)$").captures(&question)?;
        let (cat, value) = (text::digit(group(&caps, 1))?, text::digit(group(&caps, 2))?);
        let who = world::decide(n, size, &clues, |w| w.holder(cat, value))?;
        return doc.people.get(who).cloned();
    }
    if reply.split(' ').any(|t| t == "obj") {
        let cat = object(&reply, n, asked)?;
        if !re!("^(?:(?:how|which) each(?: one)?|who which)$").is_match(&question) {
            return None;
        }
        let chosen = world::decide(n, size, &clues, |w| {
            (0..n).map(|p| w.value(cat, p)).collect::<Option<Vec<_>>>()
        })?;
        let mut object = crate::harness::ordered::Object::new();
        for (person, value) in doc.people.iter().zip(chosen) {
            object.insert(
                person.clone(),
                cats.get(cat)?.values.get(value)?.clone().into(),
            );
        }
        return Some(object.to_string());
    }
    // "Which pet does Dana own?" answered with the value itself.
    let caps = re!(r"^(?:which|how) @(\d)$").captures(&question)?;
    let (who, cat) = (text::digit(group(&caps, 1))?, asked?);
    let (wanted, label) = settled(&reply)?;
    let fine = ["", "word", "1 word"].contains(&wanted.as_str())
        && label.iter().all(|named| *named == cat)
        && !(wanted.is_empty() && label.is_empty());
    if cats.get(cat)?.travel || !fine {
        return None;
    }
    let value = world::decide(n, size, &clues, |w| w.value(cat, who))?;
    cats.get(cat)?.values.get(value).cloned()
}

// Other words for a value: the person named after it ("drummer" for
// drums, "cellist" for cello) and the verb of a way of travelling.
pub(super) fn aliases(values: &[Vec<String>]) -> Vec<(String, String)> {
    const MOVES: [(&[&str], &[&str]); 3] = [
        (
            &["bike", "bicycle", "cycle"],
            &[
                "cycle", "cycles", "cycled", "cycling", "cyclist", "bikes", "biked",
            ],
        ),
        (&["car"], &["drive", "drives", "drove", "driving", "driver"]),
        (&["foot"], &["walk", "walks", "walked", "walking", "walker"]),
    ];
    let mut out: Vec<(String, String)> = Vec::new();
    for (c, list) in values.iter().enumerate() {
        for (v, value) in list.iter().enumerate() {
            let mark = format!("#{c}.{v}");
            // A word for the person, not the thing: "cellist", "driver".
            let person = format!("one #{c}.{v}");
            let stem = value.strip_suffix('s').unwrap_or(value);
            let cut = stem.strip_suffix(['e', 'o', 'a']).unwrap_or(stem);
            let twin = stem.chars().last().map(|last| format!("{stem}{last}"));
            let mut bases = vec![stem.to_string(), cut.to_string()];
            bases.extend(twin);
            for base in bases.iter().filter(|base| base.len() >= 3) {
                out.extend(["er", "ist"].map(|end| (format!("{base}{end}"), person.clone())));
            }
            // "Fencer" for fencing, "rower" for rowing, "cyclist" for cycling.
            if let Some(doing) = value.strip_suffix("ing").filter(|doing| doing.len() >= 3) {
                out.extend(["er", "ist"].map(|end| (format!("{doing}{end}"), person.clone())));
            }
            for (_, verbs) in MOVES
                .iter()
                .filter(|(nouns, _)| nouns.contains(&value.as_str()))
            {
                out.extend(verbs.iter().map(|verb| {
                    let agent = verb.ends_with("er") || verb.ends_with("ist");
                    (
                        verb.to_string(),
                        if agent { &person } else { &mark }.clone(),
                    )
                }));
            }
        }
    }
    // A word that could stand for two values stands for neither.
    let clear = |word: &str| {
        let mut marks = out.iter().filter(|(w, _)| w == word).map(|(_, mark)| mark);
        let first = marks.next();
        marks.all(|other| Some(other) == first)
            && !values.iter().flatten().any(|value| value == word)
    };
    out.iter()
        .filter(|(word, _)| clear(word))
        .cloned()
        .collect()
}

// Checks that every category word stands with a value of its own
// category, then takes those words out and marks the values that describe
// a person. Also gives the categories named.
fn settled(line: &str) -> Option<(String, Vec<usize>)> {
    let mut out: Vec<&str> = Vec::new();
    let mut named = Vec::new();
    let mut label = None;
    // The categories of the values the clause has had so far.
    let mut had: Vec<usize> = Vec::new();
    let category = |token: &str| {
        let caps = re!(r"^#(\d)\.\d$").captures(token)?;
        text::digit(group(&caps, 1))
    };
    for (at, token) in line.split(' ').enumerate() {
        if let Some(cat) = token.strip_prefix('~') {
            let cat = text::digit(cat)?;
            named.push(cat);
            // "The green apron": the word may follow its value. Otherwise
            // it reaches forward, as far as the next verb or joining word.
            // "The cruise was not booked for May": the word has its
            // value already.
            if !had.contains(&cat) {
                label = Some(cat);
            }
            continue;
        }
        // Only an opening "who" asks; elsewhere it is "the one who".
        let token = if at > 0 && token == "who" {
            "one"
        } else {
            token
        };
        if ["&", ",", ";", "v", "w"].contains(&token) {
            label = None;
        }
        if ["&", ",", ";"].contains(&token) {
            had.clear();
        }
        had.extend(category(token));
        if let (Some(cat), Some(wanted)) = (category(token), label) {
            if cat != wanted {
                return None;
            }
        }
        out.push(token);
    }
    // "The dog owner", then "the one who owns the dog" and "the person
    // with the dog", describe a person: the value is marked `$`, not `#`.
    let joined = out.join(" ");
    let after = re!(r"#(\d\.\d)(?: one)+").replace_all(&joined, "$$$1");
    let told = re!(r"(?:one )+(?:v |w )?#(\d\.\d)").replace_all(&after, "$$$1");
    let stray = told.split(' ').any(|t| t == "w");
    (!stray).then(|| (told.trim().to_string(), named))
}

// The category a JSON object's values are to come from: the one whose
// values the instruction lists, or else the one it or the question names.
// The names must be the keys, not the values.
fn object(reply: &str, n: usize, asked: Option<usize>) -> Option<usize> {
    let mut seen: Vec<(usize, usize)> = Vec::new();
    let mut named = asked;
    // The order in which keys, values, names and the category appear.
    let mut roles = String::new();
    for token in reply.split(' ') {
        let role = match token {
            "obj" | "1" | "word" | "that" | "&" | "," | "or" | "each" | "one" | ":" | "-" | "("
            | ")" | "which" | "diff" | "v" | "w" => continue,
            "keys" => 'K',
            "vals" => 'V',
            "names" => 'N',
            _ => {
                if let Some(cat) = token.strip_prefix('~') {
                    if named
                        .replace(text::digit(cat)?)
                        .is_some_and(|before| Some(before) != named)
                    {
                        return None;
                    }
                } else if let Some(caps) = re!(r"^#(\d)\.(\d)$").captures(token) {
                    seen.push((text::digit(group(&caps, 1))?, text::digit(group(&caps, 2))?));
                } else if text::count(token) == Some(n) {
                    continue;
                } else {
                    return None;
                }
                'L'
            }
        };
        if !roles.ends_with(role) {
            roles.push(role);
        }
    }
    let fine = [
        "KNVL", "NKLV", "KNLV", "NKVL", "NL", "KNL", "NKL", "KN", "NK",
    ];
    if !fine.contains(&roles.as_str()) {
        return None;
    }
    let Some((cat, _)) = seen.first() else {
        return named;
    };
    // A list of values must hold every value of one category once.
    let whole = seen.len() == n && text::distinct(&seen) && seen.iter().all(|(c, _)| c == cat);
    (whole && named.is_none_or(|k| k == *cat)).then_some(*cat)
}

/// Who a clause is about, and whether the words describe a person ("A",
/// "the dog owner") and not a thing ("the dog").
type Subject = (Who, bool);

struct Grid {
    n: usize,
}

impl Grid {
    fn who(&self, token: &str) -> Option<Subject> {
        if let Some(person) = token.strip_prefix('@') {
            let who = text::digit(person)
                .filter(|p| *p < self.n)
                .map(Who::Person)?;
            return Some((who, true));
        }
        let (cat, value) = self.value(token)?;
        Some((Who::Holder(cat, value), token.starts_with('$')))
    }

    fn value(&self, token: &str) -> Option<(usize, usize)> {
        let caps = re!(r"^[#$](\d)\.(\d)$").captures(token)?;
        Some((text::digit(group(&caps, 1))?, text::digit(group(&caps, 2))?))
    }

    // "@1 not #0.2", "#0.1 neither #1.0 nor #1.2", "neither @0 nor @1 #0.0".
    fn clause(&self, clause: &str, subject: Option<Subject>) -> Option<(Clue, Option<Subject>)> {
        if let Some(caps) =
            re!(r"^(neither|either) (@\d|[#$]\d\.\d) (?:nor|or) (@\d|[#$]\d\.\d) (.+)$")
                .captures(clause)
        {
            let said = group(&caps, 4);
            let denied = group(&caps, 1) == "neither";
            let plain = !said.contains("not") && !said.contains("neither");
            let fits = denied == clause.contains(" nor ") && denied != clause.contains(" or ");
            let both = [2, 3].map(|at| self.pred(self.who(group(&caps, at))?, said));
            let [Some(a), Some(b)] = both else {
                return None;
            };
            let clue = if denied {
                Clue::All(vec![a.not(), b.not()])
            } else {
                Clue::Any(vec![a, b])
            };
            return (plain && fits).then_some((clue, None));
        }
        // "The dog belongs to A", "the dog owner is not A".
        if let Some(caps) = re!(r"^([#$]\d\.\d) (not )?(v )?(not )?@(\d)$").captures(clause) {
            let (holder, told) = self.who(group(&caps, 1))?;
            let (person, _) = self.who(&format!("@{}", group(&caps, 5)))?;
            let Who::Holder(cat, value) = holder else {
                return None;
            };
            let twice = caps.get(2).is_some() && caps.get(4).is_some();
            if twice || (told && caps.get(3).is_some()) {
                return None;
            }
            let negated = caps.get(2).is_some() || caps.get(4).is_some();
            return Some((
                Clue::Has(person, cat, value).when(negated),
                Some((holder, told)),
            ));
        }
        let (who, said) = match re!(r"^(@\d|[#$]\d\.\d) (.+)$").captures(clause) {
            // "Nor" only carries on from a denial before it.
            Some(caps) if re!(r"^(?:v )?nor ").is_match(group(&caps, 2)) => return None,
            Some(caps) => (self.who(group(&caps, 1))?, caps.get(2)?.as_str()),
            None => (subject?, clause),
        };
        Some((self.pred(who, said)?, Some(who)))
    }

    fn pred(&self, (who, person): Subject, said: &str) -> Option<Clue> {
        // A verb between two people is not "is": it ties nobody to a value.
        let acts = said.split(' ').any(|t| t == "v");
        let said = said
            .split(' ')
            .filter(|t| *t != "v")
            .collect::<Vec<_>>()
            .join(" ");
        if person && acts && said.contains('$') {
            return None;
        }
        let caps = re!(
            r"^(not |neither |nor )?(?:either )?([#$]\d\.\d(?: (?:, |or |, or |nor |, nor )[#$]\d\.\d)*)$"
        )
        .captures(&said)?;
        let list = group(&caps, 2);
        let joins = |word: &str| list.split(' ').any(|t| t == word);
        let values: Option<Vec<(usize, usize)>> = list
            .split(' ')
            .filter(|t| t.starts_with(['#', '$']))
            .map(|t| self.value(t))
            .collect();
        let values = values.filter(|values| text::distinct(values))?;
        let (first, _) = values.first()?;
        // Somebody known by a value cannot take another of its category,
        // and "A or B" is only clear-cut when both cannot hold at once.
        let own = matches!(who, Who::Holder(cat, _) if values.iter().any(|(c, _)| *c == cat));
        let mixed = values.iter().any(|(c, _)| c != first);
        let fine = match group(&caps, 1) {
            "neither " => joins("nor") && !joins("or"),
            _ => !joins("nor"),
        };
        if own || !fine || (mixed && values.len() > 1 && caps.get(1).is_none()) {
            return None;
        }
        let has: Vec<Clue> = values
            .into_iter()
            .map(|(cat, value)| Clue::Has(who, cat, value))
            .collect();
        Some(Clue::Any(has).when(caps.get(1).is_some()))
    }
}
