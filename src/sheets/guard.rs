//! The closing check of every reader: which unread words are harmless.
//! Every figure must be used; a sentence nobody read must be plain talk, a
//! request, a pointer to the data or wording that is known word by word.

use super::guard_words::{
    dated, denial, hard, hard_phrases, in_list, occasion, risky_spots, shortened_not, DEALINGS,
    ORDERS, PLAIN, RISKY, SOFT, TIMES,
};
use super::talk::Kind;
use super::{names, same, spots, Prose, Sent, COMMON};
use crate::harness::pattern::Regex;

/// Marks of a sentence that asks for the result or sends the reader to the
/// data: whatever else it says is talk.
fn asks_or_points(s: &Sent) -> bool {
    s.ask
        || s.heading && s.words.len() <= 8
        || re!(
            r"(?-u)^(?:(?:from|using|with) the [a-z]+,? )?(?:find|select|choose|pick|identify|establish|look at|look up) (?:the|our|which|who|out|each|a|an|[a-z]+s)\b|^where the data (?:is|lives)\b"
        )
        .is_match(&s.low)
        || re!(
            r"(?-u)\bi(?:'m|'ve|'d| am| have| run| must| keep| look| do)\b|(?:^|[,:;(] ?|\b(?:and|know|knows|see|say|tell|me|us|out|is|asked|asks|asking|wonder\w*|about|check|find|exactly|so) )(?:what|how)\b|\b(?:need(?:s|ed)?|want(?:s|ed)?|require[sd]?|required|would like|would love|trying|calculate|compute|work(?:ed|ing)? (?:\w+ )?out|determined?|decide|add(?:ed)? up|total(?:led)? up|tell me|give me|look up|compared?|reconcile|balance|appl(?:y|ied) (?:to |these|the|them|all|each|every|crate|parcel|in)|help|please|thanks|goal|task|job|subject|input|inputs|spec\w*|worksheet)\b|(?:^|[:,;(] ?|\b(?:and|know|see|say|tell|find|choose|out|wonder\w*) )(?:which|who|whose)\b|\bthere (?:are|is) (?:quite|a lot|too many|many|lots|plenty)\b|\b(?:waiting|asking) for (?:this|it|the (?:answer|result))\b"
        )
        .is_match(&s.low)
        || re!(
            r"(?-u)\b(?:below|above|underneath|beneath|following|follows|listed|(?:the|these|those|three|my|our|this|a) (?:\w+ )?(?:lists?|tables?|sheets?|rosters?|log) (?:is|are|shows?|gives?|has|holds?|contains?|covers?|of|for|with)|^(?:the |my |our )?(?:list|table|sheet|roster|log|columns)|each (?:line|row|entry)(?: of the table| in the table)? is (?:one|an?)|pasted|attached|enclosed|set out|laid out|here|here's|these are|this is|this means|that is|those are|that was|columns (?:are|show|give)|like this|you are given|(?:either|any|one|both|all) of (?:these|the following|two)|has been|recorded|contains? these)\b"
        )
        .is_match(&s.low)
}

impl Prose {
    /// The closing check. Every figure was used. No sentence keeps an unread
    /// word that asks for something else. A sentence some reader took holds
    /// no rule word beyond the ones that reader allowed. Any other sentence
    /// holds no rule word at all and no value from the data; when it speaks
    /// of the data it must be a request, a pointer or known word by word.
    pub(super) fn settled(&self, base: &[&str], refs: &[&str], values: &[&str]) -> bool {
        self.sents.iter().enumerate().all(|(i, s)| {
            // Words the problem uses outside this sentence.
            let said = |w: &str| {
                let elsewhere = self
                    .sents
                    .iter()
                    .enumerate()
                    .any(|(k, t)| k != i && (0..t.words.len()).any(|j| same(t.word(j), w)));
                elsewhere || values.iter().any(|v| v.eq_ignore_ascii_case(w))
            };
            s.settled(base, refs, values, i == 0, &said).is_some()
        })
    }
}

impl Sent {
    fn settled(
        &self,
        base: &[&str],
        refs: &[&str],
        values: &[&str],
        opening: bool,
        said: &dyn Fn(&str) -> bool,
    ) -> Option<()> {
        let s = self;
        let allow = s.allow.borrow();
        // A header's own words are names here, whatever else they can mean.
        let headed = |w: &str| refs.iter().any(|r| same(r, w)) && !COMMON.contains(&w);
        let allowed = |w: &str| {
            base.contains(&w)
                || allow.contains(&w)
                // Whoever allows "not" allows it written short.
                || shortened_not(w) && allow.contains(&"not")
                || headed(w)
        };
        let loose: Vec<&str> = (0..s.words.len())
            .filter(|&i| s.words.get(i).is_some_and(|(from, to)| s.free(*from, *to)))
            .map(|i| s.word(i))
            .collect();
        if s.nums.iter().any(|n| !s.covered(n.from, n.to)) {
            return None;
        }
        // A reader that took one word of a risky phrase has not read the phrase.
        let known = |from: usize, to: usize| {
            let text = s.text(from, to);
            allowed(text) || headed_phrase(refs, text)
        };
        let phrase = |pattern: &Regex| {
            pattern
                .find_iter(&s.low)
                .any(|m| s.free(m.start(), m.end()) && !known(m.start(), m.end()))
        };
        let risky = risky_spots(&s.low).any(|(from, to)| !s.taken(from, to) && !known(from, to));
        if risky || phrase(hard_phrases()) {
            return None;
        }
        let own = loose.iter().any(|w| in_list(TIMES, w) && headed(w));
        if occasion(&s.low, |from, to| !s.free(from, to))
            && !own
            && !values
                .iter()
                .any(|v| in_list(TIMES, &v.to_ascii_lowercase()))
        {
            return None;
        }
        if loose.iter().any(|w| in_list(RISKY, w) && !allowed(w)) {
            return None;
        }
        // "I am new here and nobody has shown me": no rule hangs on it.
        let own_story = !s.touched.get()
            && s.has(re!(r"(?-u)^(?:(?:and|so|but|anyway|now),? )?(?:i|i've|i'm)\b"))
            && !s.has(re!(
                r"(?-u)\b(?:want|need|like|expect|count|includ\w+|use|pay|take|charge|allow|accept|let|skip|treat|consider)\b"
            ))
            && !loose
                .iter()
                .any(|w| in_list(DEALINGS, w) || refs.iter().chain(COMMON.iter()).any(|r| same(r, w)));
        let denied = (0..s.words.len()).any(|i| {
            let w = s.word(i);
            s.words.get(i).is_some_and(|(from, to)| s.free(*from, *to))
                && !allowed(w)
                && (hard(w) || denial(w) && !own_story && !aside(s, i, base, refs, values))
        });
        if denied {
            return None;
        }
        let lesser = loose.iter().any(|w| in_list(SOFT, w) && !allowed(w));
        // One row, group or item singled out is a rule of its own.
        if values
            .iter()
            .any(|v| spots(s, v).iter().any(|(from, to)| s.free(*from, *to)))
        {
            return None;
        }
        let known = |w: &str| {
            ["ones", "still", "also"].contains(&w)
                || in_list(PLAIN, w)
                || in_list(SOFT, w)
                || allowed(w)
                || headed(w)
                || COMMON.iter().any(|r| same(r, w))
        };
        // "How much did each recent member pay": a question may pick too.
        if (s.ask || !opening && in_list(ORDERS, s.word(0)))
            && !s.touched.get()
            && (self.stray(&known, said, &headed, opening)
                || self.narrowed(&headed, &|w| allow.contains(&w)))
        {
            return None;
        }
        // "20% off for some": the reader took the rule and not its tail.
        if self.trails() || (!opening || s.low.contains(['$', '%'])) && self.bends(&headed, said) {
            return None;
        }
        // Where a rule was read, every rule word must belong to it.
        if s.touched.get() {
            // One word read among strangers is no reading: "the smallest is a
            // gift from us".
            let strange = loose.iter().filter(|w| !known(w)).count();
            // What was read, the headers, the figures and the words of this
            // kind of problem all show that the sentence is about it.
            let own = |w: &str| base.contains(&w) && !in_list(PLAIN, w) && !in_list(SOFT, w);
            let grasped = (0..s.words.len())
                .filter(|&i| {
                    let taken = s.words.get(i).is_some_and(|(from, to)| !s.free(*from, *to));
                    taken || headed(s.word(i)) || own(s.word(i))
                })
                .count()
                + s.nums.len();
            // Words used nowhere else ask for more: the reader may have caught
            // one word of a sentence about another matter.
            let new = loose
                .iter()
                .filter(|w| !known(w) && !super::talk::plain(w) && !said(w))
                .count();
            // A figure or a formula that was read ties the sentence down.
            let tied = !s.nums.is_empty()
                || s.has(re!("="))
                || (0..s.words.len()).filter(|&i| headed(s.word(i))).count() > 2
                || s.has(re!(r"(?-u)\b(?:less|minus|subtract\w*|take away|difference between|times|multiplied by|divided by)\b"));
            if self.stray(&known, said, &headed, opening)
                && (s.ask || !opening || !self.spare(refs, opening, said))
            {
                return None;
            }
            // "For the winners only": a limit set in words not met before.
            let limits = s.any(&["only", "just", "except", "unless", "without", "apart"])
                && new > 0
                && grasped < 4
                && !(opening && s.words.len() > 8);
            if (strange > 0 && grasped < 2
                || !tied && limits
                || !opening && !tied && new > 1 && (grasped < 3 || new > grasped))
                && !s.vouched.get()
                && !self.spare(refs, opening, said)
            {
                return None;
            }
            if self.narrowed(&headed, &|w| allow.contains(&w)) {
                return None;
            }
            let turned = loose
                .iter()
                .any(|w| super::talk::turns(w) && !allowed(w) && !said(w));
            if turned
                && !tied
                && !s.vouched.get()
                && grasped < 4
                && !self.spare(refs, opening, said)
            {
                return None;
            }
            if loose
                .iter()
                .any(|w| super::talk::sends_back(w) && !allowed(w))
            {
                return None;
            }
            let timed = loose
                .iter()
                .any(|w| !opening && in_list(TIMES, w) && !allowed(w));
            if phrase(dated()) && !asks_or_points(s) {
                return None;
            }
            return (!lesser && !timed).then_some(());
        }
        let of_data = |w: &str| refs.iter().chain(COMMON.iter()).any(|r| same(r, w));
        let about = loose.iter().any(|w| of_data(w));
        // Someone telling how they came to ask may use any small word.
        let told = re!(r"(?-u)^(?:(?:and|so|but|anyway|now),? )?(?:i|i've|i'm|my \w+ (?:is|has|says|wants|runs|keeps))\b").is_match(&s.low);
        if about && lesser && !told {
            return None;
        }
        if super::talk::trivial(&loose) {
            return Some(());
        }
        // "I want the answer upside down" is an order too.
        let wanted = s.has(re!(
            r"(?-u)\b(?:i|we) (?:want|need|expect|would like|'d like) (?:the|your|my) (?:answer|result|reply|output)\b"
        ));
        if ordered(s) || wanted {
            return None;
        }
        if !self.spare(refs, opening, said) {
            return None;
        }
        Some(())
    }

    /// Whether the sentence is one that asks nothing of the sums.
    fn spare(&self, refs: &[&str], opening: bool, said: &dyn Fn(&str) -> bool) -> bool {
        let read = |from: usize, to: usize| !self.free(from, to);
        let data =
            |w: &str| refs.iter().chain(COMMON.iter()).any(|r| same(r, w)) || in_list(DEALINGS, w);
        let kind = match (self.ask, self.heading && self.words.len() <= 8, opening) {
            (true, _, _) => Kind::Question,
            (_, true, _) => Kind::Title,
            (_, _, true) => Kind::Opening,
            _ => Kind::Later,
        };
        super::talk::harmless(&self.low, kind, &read, &data, said)
    }
}

/// True when every word of a phrase stands in the tables' headers.
fn headed_phrase(refs: &[&str], phrase: &str) -> bool {
    phrase
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() > 1)
        .all(|w| refs.iter().any(|r| same(r, w)))
}

/// True when the sentence opens by telling the reader to do something other
/// than work out the total.
fn ordered(s: &Sent) -> bool {
    let polite = [
        "please", "then", "also", "and", "so", "now", "finally", "just", "but", "do", "always",
        "lastly",
    ];
    let first = (0..s.words.len()).find(|&i| !polite.contains(&s.word(i)));
    let read = |i: usize| s.words.get(i).is_some_and(|(from, to)| !s.free(*from, *to));
    first.is_some_and(|i| in_list(ORDERS, s.word(i)) && !read(i))
        && !re!(
            r"(?-u)\b(?:add(?: \w+){0,2} up|work(?: \w+){0,3} out|tell me (?:what|which|who|how|the (?:\w+ )?(?:total|cost|sum|amount))|(?:let us|let's|lets) (?:find|see|work out|look|choose|pick|select)|give me the (?:overall |grand )?total|(?:start|work) (?:from|with|at|through) (?:the |our |my )?(?:opening|start\w*|roster|table|list|log|numbers|figures|data|rows)|take (?:the |our |my )?(?:opening|starting)|use (?:the|these) (?:\w+ )?(?:tables?|lists?|data|figures|sheets?|rules)|list$)\b"
        )
        .is_match(&s.low)
}

/// True when the denial at word `at` stands in a part of the sentence that
/// is plain talk: no figure, no word for the data or the result, no rule
/// word, no verb a rule could hang on. "...so that nobody can say I played
/// favourites."
fn aside(s: &Sent, at: usize, base: &[&str], refs: &[&str], values: &[&str]) -> bool {
    const TURNS: [&str; 9] = [
        "and", "but", "so", "because", "although", "though", "since", "while", "or",
    ];
    const VERBS: [&str; 44] = [
        "apply",
        "applies",
        "applied",
        "count",
        "counts",
        "counted",
        "include",
        "includes",
        "included",
        "charge",
        "charged",
        "pay",
        "pays",
        "paid",
        "use",
        "used",
        "get",
        "gets",
        "need",
        "needs",
        "match",
        "matches",
        "matched",
        "add",
        "added",
        "take",
        "taken",
        "keep",
        "kept",
        "list",
        "listed",
        "show",
        "shown",
        "appear",
        "appears",
        "qualify",
        "qualifies",
        "covered",
        "open",
        "free",
        "late",
        "due",
        "more",
        "less",
    ];
    let cut = |i: usize, j: usize| {
        // Punctuation between two neighbouring words ends the part.
        match (s.words.get(i), s.words.get(j)) {
            (Some(a), Some(b)) => s.text(a.1, b.0).contains([',', ';', ':', '(', ')', '-']),
            _ => true,
        }
    };
    let mut from = at;
    while from > 0 && !cut(from - 1, from) && !TURNS.contains(&s.word(from - 1)) {
        from -= 1;
    }
    let mut to = at;
    while to + 1 < s.words.len() && !cut(to, to + 1) && !TURNS.contains(&s.word(to + 1)) {
        to += 1;
    }
    let (Some(first), Some(last)) = (s.words.get(from), s.words.get(to)) else {
        return false;
    };
    if s.nums.iter().any(|n| n.from >= first.0 && n.to <= last.1)
        || values.iter().any(|v| names(s, v))
    {
        return false;
    }
    (from..=to).filter(|&i| i != at).all(|i| {
        let w = s.word(i);
        !(hard(w)
            || in_list(SOFT, w) && !base.contains(&w)
            || VERBS.contains(&w)
            || refs.iter().chain(COMMON.iter()).any(|r| same(r, w)))
    })
}
