//! What the tools know about single words: numbers, words that change
//! a puzzle, measures, and the forms one word can take.

/// A stated count, as a word up to twelve or as digits.
pub(super) fn count(word: &str) -> Option<usize> {
    const WORDS: [&str; 13] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    if let Some(n) = WORDS.iter().position(|w| *w == word) {
        return Some(n);
    }
    let digits = (1..=3).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_digit());
    word.parse().ok().filter(|_| digits)
}

/// A place in an order, counted from one.
pub(super) fn ordinal(word: &str) -> Option<usize> {
    const WORDS: [&str; 8] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth",
    ];
    const SHORT: [&str; 8] = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th"];
    let at = |list: &[&str]| list.iter().position(|w| *w == word);
    at(&WORDS).or_else(|| at(&SHORT)).map(|n| n + 1)
}

// Ordinary words that often open a sentence and are never somebody's name.
pub(super) const OPENERS: &str =
    "the an each every all both either neither none no nobody someone somebody everyone everybody \
    anyone exactly only just at in on of from to by for with without after before between during \
    there here this that these those it its he she they we you his her their our who whose whom \
    which what when where why how give reply answer respond return state write list provide \
    output name tell find work determine use using starting beginning going moving reading if \
    suppose assume imagine also then now next finally last first yesterday today tonight once \
    some any many most is are was were do does did has have had can could will would please note \
    remember given assuming and but or so yet however meanwhile later whoever whichever nothing \
    everything something as not never always one two three four five six seven eight nine ten \
    eleven twelve what's let show report say decide identify among around round according based \
    people another several instead unless since because although though counting express format \
    present ignore likewise similarly additionally moreover furthermore besides lastly firstly \
    secondly thirdly therefore thus hence scoring standings results clues puzzle question task \
    rules hint clockwise anticlockwise overall altogether together afterwards still even again \
    thereafter your my me us them him anybody anything whenever wherever amongst within across \
    behind beside above below under over somewhere immediately directly precisely working \
    looking taking judging listing knowing seated sitting standing arrange order rank sort \
    submit print supply indicate specify establish deduce figure keep make put send type enter \
    whichever mapping map";

// Words that change what the other sentences mean. A sentence a tool
// cannot read is never passed over when it holds one of them.
pub(super) const DANGER: &str =
    "not no never none neither nor without cannot nobody if unless except excluding only suppose \
    supposing assume assuming imagine pretend instead otherwise would could should might may \
    swap swapped swaps switch switched switches then afterwards later twice thrice half double \
    either some most least exactly more fewer less than but however although though false lie \
    lies lied lying wrong mistaken mistake error tie tied ties joint jointly equal \
    same again another extra additional removed absent missing empty vacant unoccupied apart \
    besides reverse reversed backwards ignore disregard forget change changed changes actually \
    really before after until odd even true untrue incorrect correct also too any every all \
    always sometimes often usually rarely maybe perhaps possibly probably must can moved moves \
    move former previous next other others else different second third back backward counted \
    counting count counts rule rules opposite inverse inverted worst best lowest highest minus \
    plus bonus penalty penalised penalized disqualified deducted doubled halved leg legs return \
    replay replayed abandoned cancelled void forfeit forfeited random randomly alternate \
    alternates alternately whenever when while during exception excepting aside descending \
    ascending ending wrap wraps neighbour neighbor together halfway midway partial provisional \
    interim current currently far yet remaining";

/// A counted thing that is a measure, not a member of the group.
pub(super) fn measure(word: &str) -> bool {
    const UNITS: [&str; 24] = [
        "second", "minute", "hour", "metre", "meter", "yard", "mile", "km", "lap", "length",
        "point", "inch", "foot", "feet", "cm", "mm", "time", "day", "year", "step", "pace", "goal",
        "week", "month",
    ];
    UNITS.contains(&word.strip_suffix('s').unwrap_or(word)) || UNITS.contains(&word)
}

/// Whether a word can stand for a member of the group a puzzle is
/// about: one of the nouns its opening used, or a general word.
pub(super) fn member(word: &str, nouns: &[String]) -> bool {
    const GENERAL: [&str; 8] = [
        "person",
        "people",
        "one",
        "individual",
        "member",
        "competitor",
        "contestant",
        "player",
    ];
    GENERAL.contains(&word) || nouns.iter().any(|noun| same_noun(noun, word))
}

/// Whether an unknown word is free of any sense that changes a puzzle.
pub(super) fn harmless(word: &str) -> bool {
    !among(DANGER, word) && !measure(word)
}

/// The forms a word of the opening may take later on: "brings", "bring",
/// "brought", "bringing"; "sells", "sell", "selling".
pub(super) fn forms(word: &str) -> Vec<String> {
    const IRREGULAR: [&[&str]; 25] = [
        &["bring", "brings", "brought", "bringing"],
        &["choose", "chooses", "chose", "chosen", "choosing"],
        &["get", "gets", "got", "getting"],
        &["take", "takes", "took", "taken", "taking"],
        &["have", "has", "had", "having"],
        &["win", "wins", "won", "winning"],
        &["drink", "drinks", "drank", "drunk", "drinking"],
        &["eat", "eats", "ate", "eaten", "eating"],
        &["wear", "wears", "wore", "worn", "wearing"],
        &["keep", "keeps", "kept", "keeping"],
        &["ride", "rides", "rode", "ridden", "riding"],
        &["drive", "drives", "drove", "driven", "driving"],
        &["make", "makes", "made", "making"],
        &["buy", "buys", "bought", "buying"],
        &["hold", "holds", "held", "holding"],
        &["grow", "grows", "grew", "grown", "growing"],
        &["read", "reads", "reading"],
        &["speak", "speaks", "spoke", "spoken", "speaking"],
        &["teach", "teaches", "taught", "teaching"],
        &["go", "goes", "went", "gone", "going"],
        &["break", "breaks", "broke", "broken", "breaking"],
        &["steal", "steals", "stole", "stolen", "stealing"],
        &["leave", "leaves", "left", "leaving"],
        &["sell", "sells", "sold", "selling"],
        &["give", "gives", "gave", "given", "giving"],
    ];
    if let Some(row) = IRREGULAR.iter().find(|row| row.contains(&word)) {
        return row.iter().map(|w| w.to_string()).collect();
    }
    let stems: Vec<&str> = match (
        word.strip_suffix("ing"),
        word.strip_suffix("ed"),
        word.strip_suffix("es"),
        word.strip_suffix('s'),
    ) {
        (Some(stem), ..) | (_, Some(stem), ..) => vec![stem],
        (_, _, Some(stem), Some(other)) => vec![stem, other],
        (_, _, _, Some(stem)) => vec![stem],
        _ => vec![word, word.strip_suffix('e').unwrap_or(word)],
    };
    let mut out = vec![word.to_string()];
    for stem in stems.into_iter().filter(|stem| stem.len() >= 3) {
        let ends = ["", "s", "es", "e", "d", "ed", "ing"];
        out.extend(ends.iter().map(|end| format!("{stem}{end}")));
    }
    out
}

/// A noun and what it may have been before a plural ending was added:
/// "elves" gives "elf", "fairies" gives "fairy", "knaves" gives "knave".
pub(super) fn singulars(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string()];
    let cut = |end: &str| word.strip_suffix(end);
    out.extend(cut("ies").map(|stem| format!("{stem}y")));
    out.extend(cut("ves").map(|stem| format!("{stem}f")));
    out.extend(cut("es").map(str::to_string));
    out.extend(cut("s").map(str::to_string));
    out.retain(|form| form.len() >= 3 && form.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
    out
}

/// Whether two words are forms of one noun.
pub(super) fn same_noun(a: &str, b: &str) -> bool {
    let forms = singulars(b);
    singulars(a).iter().any(|form| forms.contains(form))
}

/// Whether `word` is one of the words of a space-separated list.
pub(super) fn among(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|entry| entry == word)
}

/// A written list of values, and whether they are ways of travelling,
/// introduced with "by" or "on".
pub(super) struct Listing {
    pub(super) values: Vec<String>,
    pub(super) travel: bool,
}

// Finds each run "x, y or z" of exactly `n` plain words. Gives the line
// with every run replaced by a mark, and the runs as categories.
pub(super) fn lists(words: &[String], n: usize) -> (Vec<String>, Vec<Listing>) {
    const LEADS: [&str; 6] = ["a", "an", "the", "some", "by", "on"];
    let plain = |word: &str| {
        (2..=16).contains(&word.len())
            && word.bytes().all(|b| b.is_ascii_lowercase())
            && !LEADS.contains(&word)
            && !["and", "or"].contains(&word)
            && count(word).is_none()
            && ordinal(word).is_none()
    };
    let word = |at: usize| words.get(at).map_or("", String::as_str);
    // A run starting at `at`: its end, its items and whether any is led by "by" or "on".
    let run = |mut at: usize| -> Option<(usize, Listing)> {
        let mut cat = Listing {
            values: Vec::new(),
            travel: false,
        };
        let mut last = false;
        loop {
            // "One by ferry, one by bus": up to two words lead an item.
            let led = |at: usize| LEADS.contains(&word(at)) || word(at) == "one";
            let lead = usize::from(led(at)) + usize::from(led(at) && led(at + 1));
            cat.travel |= (at..at + lead).any(|at| ["by", "on"].contains(&word(at)));
            if !plain(word(at + lead)) {
                return None;
            }
            cat.values.push(word(at + lead).to_string());
            at += lead + 1;
            if last {
                return (cat.values.len() == n).then_some((at, cat));
            }
            if word(at) == "," {
                at += 1;
            }
            if ["or", "and"].contains(&word(at)) {
                (at, last) = (at + 1, true);
            } else if word(at - 1) != "," {
                return None;
            }
        }
    };
    let (mut shape, mut cats) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < words.len() {
        // A run is taken whole: it does not start in the middle of a
        // longer list, and a pair needs a mark in front to be a list at all.
        let before = word(at.wrapping_sub(1));
        match run(at).filter(|_| before != ",") {
            Some((end, cat)) if n > 2 || ["(", "-", ":"].contains(&before) => {
                shape.push("%list".to_string());
                cats.push(cat);
                at = end;
            }
            _ => {
                shape.push(word(at).to_string());
                at += 1;
            }
        }
    }
    (shape, cats)
}
