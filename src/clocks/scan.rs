//! Labelling the tokens of a sentence with the parts they play, and the
//! checks on whatever is left over.

use super::common::Q;
use super::read::{Kind, Line};
use super::words::{risky, EVERYDAY, STEADY};

/// What a labelled token stands for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Val {
    None,
    N(i128),
    Q(Q),
    List(Vec<i128>),
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub(super) kind: char,
    /// The first token it covers.
    pub(super) at: usize,
    pub(super) val: Val,
}

impl Item {
    pub(super) fn n(&self) -> Option<i128> {
        match &self.val {
            Val::N(n) => Some(*n),
            Val::Q(q) => q.whole(),
            _ => None,
        }
    }

    pub(super) fn q(&self) -> Option<Q> {
        match &self.val {
            Val::Q(q) => Some(*q),
            Val::N(n) => Q::int(*n),
            _ => None,
        }
    }

    /// The one thing the item names.
    pub(super) fn index(&self) -> Option<usize> {
        match self.list().as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    pub(super) fn list(&self) -> Vec<usize> {
        match &self.val {
            Val::List(all) => all
                .iter()
                .filter_map(|i| usize::try_from(*i).ok())
                .collect(),
            Val::N(n) => usize::try_from(*n).into_iter().collect(),
            _ => Vec::new(),
        }
    }
}

/// A sentence as the roles a tool found in it, plus the words left over.
pub(super) struct Scan {
    pub(super) items: Vec<Item>,
    /// One letter per item, in order.
    pub(super) shape: String,
    /// Tokens that play no part.
    pub(super) glue: Vec<usize>,
}

/// What a tool makes of the token at a position: a role, how many tokens
/// it covers and its value.
pub(super) type Found = Option<(char, usize, Val)>;

/// Labels a sentence. `own` is asked first at every token; then the phrase
/// table (longest phrase wins, a blank role marks harmless filler); numbers
/// and times always get a role so that none can be passed over.
pub(super) fn scan(
    line: &Line,
    table: &[(&str, char)],
    mut own: impl FnMut(usize) -> Found,
) -> Scan {
    let mut out = Scan {
        items: Vec::new(),
        shape: String::new(),
        glue: Vec::new(),
    };
    let mut at = 0;
    while let Some(tok) = line.toks.get(at) {
        // "The rates never change": only a rate can be said to stay as it is.
        let steady = || {
            let subject = matches!(
                line.before(at),
                "rate" | "rates" | "pace" | "paces" | "speeds" | "flows" | "they"
            );
            phrase(line, at, STEADY).filter(|_| subject)
        };
        let found = own(at)
            .or_else(|| phrase(line, at, table))
            .or_else(steady)
            .or_else(|| {
                let (kind, val) = match &tok.kind {
                    Kind::Word => return None,
                    Kind::Clock(m) => ('t', Val::N(*m)),
                    Kind::Span(q) => ('d', Val::Q(*q)),
                    Kind::Num(q) => ('#', Val::Q(*q)),
                    Kind::Ord(n) => ('o', Val::N(*n)),
                    Kind::Day(n) => ('w', Val::N(*n)),
                    Kind::Month(n) => ('m', Val::N(*n)),
                    Kind::Dist(q, _) => ('k', Val::Q(*q)),
                    Kind::Speed(q, _) => ('v', Val::Q(*q)),
                    Kind::Iso(n) => ('i', Val::N(*n)),
                    Kind::Past(all) => ('h', Val::List(all.clone())),
                };
                Some((kind, 1, val))
            });
        match found {
            Some((kind, len, val)) => {
                if kind != ' ' {
                    out.items.push(Item { kind, at, val });
                    out.shape.push(kind);
                }
                at += len.max(1);
            }
            None => {
                out.glue.push(at);
                at += 1;
            }
        }
    }
    out
}

fn phrase(line: &Line, at: usize, table: &[(&str, char)]) -> Found {
    let first = line.text(at);
    let mut best: Option<(char, usize)> = None;
    for (words, kind) in table {
        let mut parts = words.split(' ');
        if parts.next() != Some(first) {
            continue;
        }
        let mut len = 1;
        if parts.all(|part| {
            len += 1;
            line.text(at + len - 1) == part
        }) && best.is_none_or(|b| len > b.1)
        {
            best = Some((*kind, len));
        }
    }
    best.map(|(kind, len)| (kind, len, Val::None))
}

/// A clock time with the word that leads into it: `@` at, `<` from,
/// `>` until, `&` and. Other lead-ins leave the time bare.
pub(super) fn timed(line: &Line, at: usize) -> Found {
    let lead = match line.text(at) {
        "at" => '@',
        "from" | "between" => '<',
        "until" | "till" | "to" => '>',
        "and" => '&',
        _ => return None,
    };
    match line.toks.get(at + 1).map(|t| &t.kind) {
        Some(Kind::Clock(m)) => Some((lead, 2, Val::N(*m))),
        _ => None,
    }
}

/// Capitalised words inside sentences, taken as runs: the proper names of
/// a story, longest first. `skip` is a name that is not wanted.
pub(super) fn names(lines: &[Line], skip: Option<&str>) -> Vec<Vec<String>> {
    let mut found: Vec<Vec<String>> = Vec::new();
    for line in lines {
        let mut run: Vec<String> = Vec::new();
        for tok in &line.toks {
            let text = tok.text.strip_suffix("'s").unwrap_or(&tok.text);
            let named = tok.word() && tok.proper() && Some(text) != skip;
            if named {
                run.push(text.to_string());
            }
            if (!named || tok.stop || text != tok.text) && !run.is_empty() {
                if !found.contains(&run) {
                    found.push(run.clone());
                }
                run.clear();
            }
        }
        if !run.is_empty() && !found.contains(&run) {
            found.push(run);
        }
    }
    // A name that opens a sentence is seen without its first word.
    let whole = found.clone();
    found.retain(|name| {
        !whole
            .iter()
            .any(|other| other.len() > name.len() && other.ends_with(name))
    });
    found.sort_by_key(|name| std::cmp::Reverse(name.len()));
    found
}

/// The name that starts at a token, and how many tokens it covers.
pub(super) fn named(line: &Line, at: usize, names: &[Vec<String>]) -> Option<(usize, usize)> {
    names.iter().enumerate().find_map(|(index, name)| {
        let fits = name.iter().enumerate().all(|(k, w)| {
            let text = line.text(at + k);
            line.toks.get(at + k).is_some_and(|t| t.cap)
                && (text == w || (k + 1 == name.len() && text.strip_suffix("'s") == Some(w)))
        });
        fits.then_some((index, name.len()))
    })
}

impl Scan {
    /// Whether every left-over word is harmless: not risky (unless the tool
    /// vouches for it here) and not a name the tool does not know.
    pub(super) fn safe(&self, line: &Line, vouched: &[&str]) -> bool {
        self.glue.iter().all(|&i| {
            let Some(tok) = line.toks.get(i) else {
                return false;
            };
            let text = tok.text.as_str();
            // "A puzzle about a tank": a topic, not an estimate.
            let topic = text == "about" && line.toks.get(i + 1).is_some_and(|t| t.word());
            (topic || !risky(text) || vouched.contains(&text)) && !tok.proper()
        })
    }

    pub(super) fn get(&self, index: usize) -> Option<&Item> {
        self.items.get(index)
    }

    /// The left-over words.
    pub(super) fn rest<'a>(&'a self, line: &'a Line) -> impl Iterator<Item = &'a str> + 'a {
        self.glue.iter().map(|&i| line.text(i))
    }
}

/// Whether two words share a stem: "tile" and "tiling", "mow" and "mowing".
pub(super) fn akin(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    // The stem is what is left without a common ending.
    let stem = |w: &str| -> String {
        let w = w.strip_suffix("'s").unwrap_or(w);
        let cut = ["ing", "ed", "es", "s", "e"]
            .iter()
            .find_map(|end| w.strip_suffix(end));
        cut.filter(|s| s.len() >= 3).unwrap_or(w).to_string()
    };
    let (a, b) = (stem(a), stem(b));
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    short.len() >= 3 && long.starts_with(short.as_str()) && long.len() - short.len() <= 2
}

/// Whether each left-over word of a question is an everyday word, one the
/// tool vouches for, or one the earlier sentences already used; a question
/// about something new is not the question a tool answers.
pub(super) fn grounded(lines: &[Line], line: &Line, scan: &Scan, vouched: &[&str]) -> bool {
    scan.rest(line).all(|word| {
        EVERYDAY.contains(&word)
            || vouched.contains(&word)
            || lines
                .iter()
                .filter(|l| !std::ptr::eq(*l, line))
                .any(|l| l.toks.iter().any(|t| t.word() && akin(&t.text, word)))
    })
}
