//! Reading by parts: a tool takes the pieces of a sentence it understands, and
//! the sentence counts as read only when nothing left over could change the answer.

use super::exact::count;
use super::text::{same_word, Sentence, Table};
use regex::Regex;

pub(super) struct Sent<'a> {
    raw: &'a str,
    low: String,
    used: Vec<bool>,
    /// Spans of the words: runs of letters, digits and apostrophes.
    words: Vec<(usize, usize)>,
    pub ask: bool,
    pub rule: Option<u32>,
}

/// One match of a pattern: the whole span and the spans of its groups.
pub(super) struct Hit {
    pub from: usize,
    pub to: usize,
    groups: Vec<Option<(usize, usize)>>,
}

/// A column named in a sentence, as a range of words.
#[derive(Clone, Copy)]
pub(super) struct Named {
    pub col: usize,
    pub first: usize,
    pub end: usize,
}

impl<'a> Sent<'a> {
    pub(super) fn new(sentence: &'a Sentence) -> Sent<'a> {
        let raw = sentence.text.as_str();
        let low = raw.to_ascii_lowercase();
        let mut words = Vec::new();
        let mut start = None;
        for (i, b) in low.bytes().chain(std::iter::once(b' ')).enumerate() {
            let inside = b.is_ascii_alphanumeric() || b == b'\'';
            match (inside, start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    words.push((s, i));
                    start = None;
                }
                _ => {}
            }
        }
        Sent {
            raw,
            used: vec![false; low.len()],
            low,
            words,
            ask: sentence.ask,
            rule: sentence.rule,
        }
    }

    /// A fresh copy of the same sentence with nothing taken.
    pub(super) fn new_like(other: &Sent<'a>) -> Sent<'a> {
        Sent {
            raw: other.raw,
            low: other.low.clone(),
            used: vec![false; other.low.len()],
            words: other.words.clone(),
            ask: other.ask,
            rule: other.rule,
        }
    }

    pub(super) fn text(&self) -> &str {
        &self.low
    }

    fn taken(&self, from: usize, to: usize) -> bool {
        self.used.get(from..to).is_none_or(|u| u.contains(&true))
    }

    pub(super) fn mark(&mut self, from: usize, to: usize) {
        if let Some(span) = self.used.get_mut(from..to) {
            span.fill(true);
        }
    }

    /// Every match that touches nothing already taken.
    pub(super) fn spots(&self, pattern: &Regex) -> Vec<Hit> {
        pattern
            .captures_iter(&self.low)
            .filter_map(|c| {
                let all = c.get(0)?;
                if self.taken(all.start(), all.end()) {
                    return None;
                }
                let groups = (0..c.len())
                    .map(|i| c.get(i).map(|m| (m.start(), m.end())))
                    .collect();
                Some(Hit {
                    from: all.start(),
                    to: all.end(),
                    groups,
                })
            })
            .collect()
    }

    pub(super) fn spot(&self, pattern: &Regex) -> Option<Hit> {
        self.spots(pattern).into_iter().next()
    }

    pub(super) fn has(&self, pattern: &Regex) -> bool {
        self.spot(pattern).is_some()
    }

    pub(super) fn takes(&mut self, pattern: &Regex) -> Vec<Hit> {
        let hits = self.spots(pattern);
        for hit in &hits {
            self.mark(hit.from, hit.to);
        }
        hits
    }

    pub(super) fn take(&mut self, pattern: &Regex) -> Option<Hit> {
        let hit = self.spot(pattern)?;
        self.mark(hit.from, hit.to);
        Some(hit)
    }

    /// A group's text in lower case; empty when the group took no part.
    pub(super) fn low(&self, hit: &Hit, group: usize) -> &str {
        match hit.groups.get(group) {
            Some(Some((from, to))) => self.low.get(*from..*to).unwrap_or(""),
            _ => "",
        }
    }

    /// A group's text as written.
    pub(super) fn raw(&self, hit: &Hit, group: usize) -> &'a str {
        match hit.groups.get(group) {
            Some(Some((from, to))) => self.raw.get(*from..*to).unwrap_or(""),
            _ => "",
        }
    }

    pub(super) fn len(&self) -> usize {
        self.words.len()
    }

    /// A word in lower case, without a possessive ending.
    pub(super) fn word(&self, i: usize) -> &str {
        let word = self
            .words
            .get(i)
            .and_then(|(from, to)| self.low.get(*from..*to))
            .unwrap_or("");
        let word = word.strip_suffix("'s").unwrap_or(word);
        word.trim_matches('\'')
    }

    pub(super) fn raw_word(&self, i: usize) -> &'a str {
        self.words
            .get(i)
            .and_then(|(from, to)| self.raw.get(*from..*to))
            .unwrap_or("")
    }

    /// The text between a word and the one before it.
    pub(super) fn gap(&self, i: usize) -> &str {
        match (
            i.checked_sub(1).and_then(|p| self.words.get(p)),
            self.words.get(i),
        ) {
            (Some(before), Some(here)) => self.low.get(before.1..here.0).unwrap_or(""),
            _ => "",
        }
    }

    /// Where a word starts in the text.
    pub(super) fn at(&self, i: usize) -> usize {
        self.words.get(i).map_or(self.low.len(), |w| w.0)
    }

    /// The index of the first word that starts at or after a place in the text.
    pub(super) fn word_from(&self, place: usize) -> usize {
        self.words
            .iter()
            .position(|w| w.0 >= place)
            .unwrap_or(self.words.len())
    }

    pub(super) fn free(&self, i: usize) -> bool {
        self.words
            .get(i)
            .is_some_and(|(from, to)| !self.taken(*from, *to))
    }

    pub(super) fn mark_words(&mut self, first: usize, end: usize) {
        for i in first..end {
            if let Some((from, to)) = self.words.get(i).copied() {
                self.mark(from, to);
            }
        }
    }

    /// Untaken words that are one of the listed ones.
    pub(super) fn find(&self, list: &[&str]) -> Vec<usize> {
        (0..self.words.len())
            .filter(|&i| self.free(i) && list.contains(&self.word(i)))
            .collect()
    }

    /// Untaken words written exactly like a value from the data.
    pub(super) fn value(&self, value: &str) -> Vec<usize> {
        (0..self.words.len())
            .filter(|&i| self.free(i) && self.raw_word(i) == value)
            .collect()
    }

    /// Places where a header is named, word for word; the last word may be plural.
    fn phrase(&self, phrase: &str) -> Vec<(usize, usize)> {
        let parts: Vec<&str> = phrase.split(' ').filter(|p| !p.is_empty()).collect();
        let mut out = Vec::new();
        if parts.is_empty() {
            return out;
        }
        for i in 0..self.words.len() {
            let fits = parts.iter().enumerate().all(|(k, part)| {
                self.free(i + k)
                    && if k + 1 == parts.len() {
                        same_word(part, self.word(i + k))
                    } else {
                        *part == self.word(i + k)
                    }
            });
            if fits {
                out.push((i, i + parts.len()));
            }
        }
        out
    }

    /// The columns a sentence names, in reading order. A longer header wins
    /// over a shorter one at the same place.
    pub(super) fn columns(&self, table: &Table) -> Vec<Named> {
        let heads: Vec<(usize, &str)> = table
            .head
            .iter()
            .enumerate()
            .map(|(col, head)| (col, head.as_str()))
            .collect();
        self.named(&heads)
    }

    /// The same for any list of (column, name) pairs.
    pub(super) fn named(&self, heads: &[(usize, &str)]) -> Vec<Named> {
        let mut all: Vec<(bool, Named)> = Vec::new();
        for (col, head) in heads {
            for (first, end) in self.phrase(head) {
                // "kits" is the header "kits" before it is the header "kit".
                let loose = !head.ends_with(self.word(end.saturating_sub(1)));
                all.push((
                    loose,
                    Named {
                        col: *col,
                        first,
                        end,
                    },
                ));
            }
        }
        all.sort_by_key(|(loose, n)| (n.first, std::cmp::Reverse(n.end), *loose));
        let mut out: Vec<Named> = Vec::new();
        for (_, named) in all {
            if out.last().is_none_or(|last| last.end <= named.first) {
                out.push(named);
            }
        }
        out
    }

    /// True when the word before a column name could not be describing a
    /// different quantity, as "verified" would in "a verified score".
    pub(super) fn plainly(&self, named: &Named) -> bool {
        const PLAIN: &str = "a an the their its his her our your of with by on in have has \
            having had hold holds holding who that which is are was were be been whose and or to for at \
            number total overall recorded listed own no not without any each every more fewer \
            higher lower less greater better worse larger smaller bigger most least fewest highest \
            lowest largest smallest best than then if only when where equal same both either finally \
            lastly by";
        named.first == 0
            || !self.free(named.first - 1)
            || PLAIN
                .split_whitespace()
                .any(|w| w == self.word(named.first - 1))
            || self
                .words
                .get(named.first - 1)
                .zip(self.words.get(named.first))
                .is_some_and(|(before, here)| {
                    // Punctuation between the two words ends the earlier phrase.
                    self.low
                        .get(before.1..here.0)
                        .is_some_and(|gap| gap.contains([',', ':', '(', ';']))
                })
    }

    pub(super) fn mark_named(&mut self, named: &Named) {
        self.mark_words(named.first, named.end);
    }

    /// Takes a phrase that only says when, as in "last week", or a polite
    /// "would like".
    pub(super) fn period(&mut self) {
        self.takes(re!(
            r"(?-u)\b(?:last|this|next|the past|the coming) (?:week|weekend|month|year|quarter|term|season|night|evening|morning)\b|\bwould (?:like|love)\b|\b(?:like|want|need|love|trying|hoping|have) to (?:know|see|find out|find|learn|check|work out)(?: where| which| whether| if| how| what)?\b|\bmore than once\b"
        ));
    }

    /// Takes a phrase that only says the reply holds nothing besides the answer.
    pub(super) fn bare(&mut self) {
        self.takes(re!(
            r"(?-u)\b(?:and |with |but )?(?:nothing|no (?:other |extra |additional |further |surrounding )?(?:text|words|prose|commentary|comment|explanation|notes?|preamble|working|workings)) ?(?:else|more|further|besides|added|around it|at all)?\b"
        ));
        self.takes(re!(
            r"(?-u)\b(?:only|just|solely|simply|alone|by itself|on its own)\b"
        ));
    }

    /// Takes a count that the data bears out, as in "all ten households" or
    /// "the three lists below": so many rows, so many different values in the
    /// column named, or so many tables.
    pub(super) fn tally(&mut self, tables: &[&Table]) {
        for i in 0..self.len().saturating_sub(1) {
            let Some(stated) = count(self.word(i)) else {
                continue;
            };
            let noun = self.word(i + 1);
            let lists = matches!(noun, "tables" | "lists" | "sheets" | "blocks");
            let holds = lists && usize::try_from(stated) == Ok(tables.len())
                || tables.iter().any(|t| {
                    t.head.iter().enumerate().any(|(c, head)| {
                        let mut seen: Vec<&str> = Vec::new();
                        for v in t.cells(c) {
                            if !seen.contains(&v) {
                                seen.push(v);
                            }
                        }
                        same_word(head, noun) && usize::try_from(stated) == Ok(seen.len())
                    })
                });
            if holds && self.free(i) {
                self.mark_words(i, i + 1);
            }
        }
    }

    /// True when what is left holds no figure, no word that could state a rule
    /// beyond the ones allowed here, and none of the data's own names.
    pub(super) fn clean(&self, allow: &[&str], names: &[&str]) -> bool {
        let stray = self
            .low
            .bytes()
            .zip(&self.used)
            .any(|(b, used)| !used && (b.is_ascii_digit() || matches!(b, b'$' | b'%' | b'=')));
        !stray
            && (0..self.words.len()).all(|i| {
                let word = self.word(i);
                !self.free(i)
                    || (allow.contains(&word) || !risky(word))
                        && !names.iter().any(|n| same_word(n, word))
            })
    }

    /// True when the sentence asks for the reply to be given in some form.
    pub(super) fn replies(&self) -> bool {
        re!(
            r"(?-u)^(?:please )?(?:reply|answer|respond|return|give|output|provide|report|state|write|print|show|express|format|present|submit)\b|\b(?:reply|answer|respond|response|output) (?:with|as|in|using|should|must|is|only)\b|\bjson\b"
        )
        .is_match(&self.low)
    }
}

/// Words that can state a rule, a condition, a comparison or a count.
const RISKY: &str = "not no never none neither nor nothing nobody without cannot if unless \
    except excepting when whenever where wherever provided providing only but however although \
    though while whereas otherwise instead else until once after before since because suppose \
    supposing assume assuming imagine pretend would could should might hypothetical \
    hypothetically half double twice triple treble thrice times plus minus less more \
    fewer greater higher lower larger smaller bigger most least fewest highest lowest largest \
    smallest biggest best worst better worse top bottom max min maximum minimum ceiling \
    free first last next previous prior different unequal differ differs differing \
    mismatch mismatched other average mean median mode \
    beyond between within outside inside past two three four five six \
    seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen \
    nineteen twenty thirty forty fifty sixty hundred thousand dozen second third fourth fifth \
    sixth seventh eighth ninth tenth eleventh twelfth alphabetical alphabetically ascending \
    descending reverse reversed latest earliest newest oldest longest shortest dearest cheapest \
    rather unlike apart aside besides versus even regardless irrespective whether cap caps capped \
    capping round rounds rounded rounding \
    limit limits limited skip skips skipped omit omits omitted drop drops dropped \
    weighted unweighted nearest";

/// Word beginnings that do the same in any of their forms.
const STEMS: &str = "exclud exclus ignor disregard discard waiv discount exempt penal surcharg \
    refund deduct cancel doubl halv tripl truncat multipl divid divis subtract replac remov";

const ENDINGS: &str = "e es ed ing s y ies ied ion ions al als ment ments er ers ty ties ise \
    ises ised ize izes ized led ling lation lations ication able ation ations ement ements";

/// Words that state a rule only together with a figure, a denial or a
/// comparison, each of which is caught by itself. A reader that has understood
/// a sentence may leave them; a sentence nobody understood may not hold one.
const MILD: &str = "then also too again still already yet both either same equal another \
    count counts counted counting treat treats treated whole entire many much few several \
    multiple single per extra additional further bonus rank ranks ranked ranking sort sorts \
    sorted sorting swap swaps swapped";

pub(super) fn risky(word: &str) -> bool {
    word.ends_with("n't")
        || RISKY.split_whitespace().any(|w| w == word)
        || STEMS.split_whitespace().any(|stem| {
            // Only the usual endings: a name such as "Halvorsen" is not "halve".
            word.strip_prefix(stem)
                .is_some_and(|end| ENDINGS.split_whitespace().any(|e| e == end) || end.is_empty())
        })
}

fn mild(word: &str) -> bool {
    MILD.split_whitespace().any(|w| w == word)
}

/// A sentence that only sets the scene: no figure, no rule word, none of the
/// data's own names or words. The opening may name columns and use the words
/// of its subject. A later sentence may do neither and must point at the data
/// ("the list is below"): anything else left unread there is most likely a rule.
pub(super) fn idle(
    sent: &Sent,
    names: &[&str],
    tables: &[&Table],
    opening: bool,
    subject: &[&str],
) -> bool {
    if sent.ask || sent.rule.is_some() {
        return false;
    }
    let mut sent = Sent::new_like(sent);
    sent.tally(tables);
    sent.period();
    // A business's name may share a word with the data ("Car Park"), so the
    // opening is not held to that.
    if opening {
        let named = (0..sent.len()).any(|i| names.contains(&sent.raw_word(i)));
        return !named && sent.clean(subject, &[]);
    }
    // A sentence that only names the goal ("compute the fees per district")
    // may use the subject's words and name columns; the reply and the rules
    // are read elsewhere, and any rule word here still fails.
    let goal = sent.has(re!(
        r"(?-u)^(?:task: |the task is to |your task is to |the goal is to |the aim is to |we need to |you need to )?(?:compute|calculate|work out|figure out|determine|establish|find)\b"
    ));
    let loose = |word: &str| mild(word) && !(goal && matches!(word, "per" | "whole" | "entire"));
    if echoes(&sent, tables) || (0..sent.len()).any(|i| loose(sent.word(i))) {
        return false;
    }
    if goal {
        return sent.clean(subject, names);
    }
    sent.has(re!(
        r"(?-u)^(?:these|those|this|here)\b|\b(?:below|here|following|follows?|above|attached)\b"
    )) && sent.clean(&["below", "above"], names)
        && (0..sent.len()).all(|i| !subject.contains(&sent.word(i)))
        && tables.iter().all(|t| sent.columns(t).is_empty())
}

/// True when the sentence uses a word that is also written in a column of
/// text: a rule about "Fixed desks" or "the Islands" speaks of the data.
fn echoes(sent: &Sent, tables: &[&Table]) -> bool {
    let said = |word: &str| {
        (0..sent.len()).any(|i| {
            // One or two letters must match as written: zone "A" is not the article.
            if word.len() <= 2 {
                sent.raw_word(i) == word
            } else {
                sent.word(i).eq_ignore_ascii_case(word)
            }
        })
    };
    tables.iter().any(|t| {
        (0..t.head.len()).filter(|&c| !t.is_number(c)).any(|c| {
            t.cells(c).any(|cell| {
                cell.split(|ch: char| !ch.is_ascii_alphanumeric())
                    .filter(|w| w.bytes().any(|b| b.is_ascii_alphabetic()))
                    .any(said)
            })
        })
    })
}

/// Reads every sentence into the rules. One that no reader takes whole must
/// set the scene, or else fall into two clauses at a joining word, each of
/// which a reader takes. A failed reading leaves the rules as they were.
pub(super) fn each<R: Clone>(
    prose: &[Sentence],
    rules: &mut R,
    mut read: impl FnMut(&mut Sent, &mut R) -> Option<()>,
    idle: impl Fn(&Sent, bool) -> bool,
) -> Option<()> {
    let joint = re!(r"(?-u),? (?:and|but|while|so)(?: then| also)? ");
    for (i, sentence) in prose.iter().enumerate() {
        let saved = rules.clone();
        if read(&mut Sent::new(sentence), rules).is_some() {
            continue;
        }
        *rules = saved.clone();
        if idle(&Sent::new(sentence), i == 0) {
            continue;
        }
        let mut done = false;
        for cut in joint.find_iter(&sentence.text).take(6) {
            let part = |text: Option<&str>| {
                text.map(|t| Sentence {
                    text: t.to_string(),
                    rule: sentence.rule,
                    ask: sentence.ask,
                })
            };
            let (Some(a), Some(b)) = (
                part(sentence.text.get(..cut.start())),
                part(sentence.text.get(cut.end()..)),
            ) else {
                continue;
            };
            // A clause that opens with a condition belongs to the one before it:
            // "...if A, and if B" asks for both, which two rules would not.
            let hangs = b.text.split(' ').next().is_some_and(|w| {
                let w = w.to_ascii_lowercase();
                [
                    "if", "when", "whenever", "where", "unless", "provided", "once", "until",
                    "except", "which", "who", "that", "only", "not",
                ]
                .contains(&w.as_str())
            });
            if hangs {
                continue;
            }
            if read(&mut Sent::new(&a), rules).is_some()
                && read(&mut Sent::new(&b), rules).is_some()
            {
                done = true;
                break;
            }
            *rules = saved.clone();
        }
        if !done {
            return None;
        }
    }
    Some(())
}

/// True when the sentence gives the form of a money reply. Without a verb
/// such as "reply", it must give both halves of the form: "just the total,
/// two decimals, no currency sign".
pub(super) fn money_form(sent: &Sent) -> bool {
    sent.replies() || sent.has(decimals()) && sent.has(unsigned())
}

fn decimals() -> &'static Regex {
    re!(
        r"(?-u)\b(?:two|2)[ -](?:decimal places|decimal digits|decimals|decimal|dp|places|digits after the (?:decimal )?point)\b"
    )
}

fn unsigned() -> &'static Regex {
    re!(
        r"(?-u)\b(?:no|without|omit|omitting|drop|dropping|leave (?:off|out)|leaving (?:off|out)|skip|minus)(?: the| a| any)? (?:leading )?(?:currency|dollar|pound|euro|money) ?(?:sign|symbol|mark)s?\b"
    )
}

/// A money reply: the figure alone, two decimals, no currency sign.
pub(super) fn money_reply(sent: &mut Sent) -> Option<()> {
    if !money_form(sent) {
        return None;
    }
    sent.take(decimals())?;
    sent.take(unsigned());
    sent.bare();
    let shown = ["currency", "dollar", "dollars", "sign", "symbol", "cents"];
    if !sent.find(&shown).is_empty() || sent.has(re!(r"(?-u)[$]")) {
        return None;
    }
    const ALLOW: [&str; 11] = [
        "only", "just", "nothing", "else", "no", "other", "but", "alone", "solely", "rounded",
        "round",
    ];
    sent.clean(&ALLOW, &[]).then_some(())
}

/// True when the sentence asks for everything added together.
pub(super) fn totals(sent: &Sent) -> bool {
    re!(
        r"(?-u)\b(?:total|totals|totalled|totaled|sum|sums|summed|altogether|combined|overall|add(?:s|ed)? (?:\w+ ){0,3}?(?:up|together)|add up|adding up|add the results|in all|grand|(?:come|comes|amount|amounts) to)\b"
    )
    .is_match(sent.text())
}
