//! Words that turn or multiply a rule: "not", "nobody", "unless", "twice".
//! A reader sees the words around such a word, so one that stands where no
//! known wording puts it could turn the rule unnoticed. Every one of them in
//! a sentence that was read must therefore stand in a wording known whole.

use super::{Prose, Sent};
use crate::harness::pattern::Regex;

pub(super) fn turning() -> &'static Regex {
    re!(
        r"(?-u)\b(?:same again|not|no|never|none|neither|nor|nothing|nobody|noone|without|cannot|except|excepting|unless|barring|[a-z]+n't|dont|doesnt|didnt|isnt|arent|wasnt|werent|wont|cant|couldnt|shouldnt|wouldnt|hasnt|havent|theres no|half|halves?|halved|twice|double[ds]?|triple[ds]?|treble[ds]?|thrice)\b"
    )
}

/// Wordings that mean the same in every kind of problem: the look of the reply
/// and talk about the data.
fn common() -> [&'static Regex; 3] {
    [
        re!(
            r"(?-u)\b(?:no|without|theres no)(?: (?:an?|any|the|other|extra|more|further|covering|accompanying|additional|added|currency|dollar|pound|euro))*(?: (?:signs?|symbols?|words?|wording|text|matter|comment\w*|commentary|explanations?|units|prose|notes?|remarks?|chat|chatter|output|punctuation)\b| ?\$)|\bnothing (?:else|further|besides|more|extra|except an? json)\b|\b(?:don't|dont|do not|never) (?:write|add|say|include|give|send|put|print|return)(?: me)? (?:anything|any other \w+|any more \w+)\b"
        ),
        re!(
            r"(?-u)\b(?:not|isn't|aren't|isnt|arent) (?:listed |sorted |written |given )?in (?:any |time |date |chronological |the right |a |no )?(?:particular |special )?order\b|\bin no (?:particular|special) order\b|\b(?:makes?|made) no difference\b|\b(?:doesn't|doesnt|does not|don't|dont|do not) matter\b|\bnot (?:always|necessarily) with\b|\bnot (?:sorted|case-sensitive|important|be right|come right)\b|\bwhether or not\b|\b(?:not|don't|dont) need (?:anything|any other \w+)\b|\brather not\b|\b(?:doesn't|don't|won't) (?:tie|come|work) (?:up|out)\b|\bnot worth (?:sending|billing|posting)\b|\bso that (?:nobody|no one) can say\b"
        ),
        re!(
            r"(?-u)^nobody in the [a-z]+ can agree\b|^i have checked the (?:numbers|figures|sums) twice$|\bno trick (?:here|to it)\b|\bif anything (?:is not|isn't) clear\b|^i am not good (?:with|at) \w+$|\b(?:do not|don't) need to show how you\b"
        ),
    ]
}

impl Prose {
    /// Whether every turning word in the sentences read stands in a wording
    /// that is common to all problems, belongs to this kind, or was taken by
    /// a reader with what it turns.
    pub(super) fn denials(&self, own: &Regex) -> bool {
        // "Names, not in order" is no remark on the data.
        let reply = re!(r"(?-u)\bjson\b");
        let unordered = re!(r"(?-u)\bnot in (?:any |a |the right )?order\b");
        self.sents.iter().all(|s| {
            if s.has(reply) && s.has(unordered) {
                return false;
            }
            // Two denials in one wording are too fine to read.
            let inside = |frames: &Regex, from: usize, to: usize| {
                frames.find_iter(&s.low).any(|f| {
                    let once = turning().find_iter(f.as_str()).count() < 2
                        || re!(r"(?-u)^nothing except\b|^not without\b|^(?:not|never|do not|don't) halved?\b|\bwant [a-z ]+ twice$")
                            .is_match(f.as_str());
                    f.start() <= from && to <= f.end() && once
                })
            };
            turning().find_iter(&s.low).all(|m| {
                let (from, to) = (m.start(), m.end());
                let turned = s.turned.borrow().iter().any(|(a, b)| *a <= from && to <= *b);
                turned || inside(own, from, to) || common().iter().any(|c| inside(c, from, to))
            })
        })
    }
}

impl Prose {
    /// Whether a sentence says the contrary of what this kind of problem
    /// takes for granted: "minus $3.80", "days before the due date". The
    /// reader works from the cues it knows, so it would not see it.
    pub(super) fn against(&self, own: &Regex) -> bool {
        let all = re!(
            r"(?-u)\beverything (?:else|further|besides)\b|\bunequal\b|\bmore or less\b|\bat cost\b|\bin part\b|\bback again$|\bnow and then\b|\band then some\b|\bone way or another\b|\bone more$|\bone after that$|\bminus the (?:tip|rest|others?|extras?)\b|\btimes the (?:number|count)\b|\band (?:subtract|deduct) (?:it|one|two|that|half)\b|\b(?:halve|double) (?:it|them|one|two|that|this|half|again)\b|\bused to (?:be|pay|cost|have|get|charge|count as|go)\b|\bmostly\b|\bthe other day\b|\b(?:about|around|roughly|nearly|almost|circa|approximately) (?:\$ ?)?\d|\b(?:for|of) (?:each|every) other\b|\bper other\b|\b(?:each|every) (?:second|third|fourth|fifth)\b"
        );
        // Small sums made on the way, a part of the lines, days of another
        // kind: a reader that took such words says so by marking them.
        let slight = re!(
            r"(?-u)\b(?:plus|minus) (?:an?|some|any|one|two) [a-z]+\b|\bwhenever\b|\b(?:take|takes|taking|knock|knocks|shave|add|adds|adding|put|puts|deduct|subtract|lop|leave) (?:one|two|three|four|five|ten|an? (?:point|half|mark|star|day|unit|kilo|dollar|bit|little)) (?:off|on|onto|to|from|out)\b|\b(?:all|every|each|any|only) (?:of )?(?:the )?(?:large|small|big|little|heavy|light|older|younger|long|short)\b|\b(?:from|until|since|after|before) (?:january|february|march|april|may|june|july|august|september|october|november|december)\b|\b(?:working|business|week|school|trading|banking|bank)[- ]?days?\b"
        );
        let some = re!(
            r"(?-u)\b(?:best|worst|top|bottom|highest|lowest|biggest|smallest|largest|first|last|middle|latest|earliest|closest) (one|two|three|four|five|six|ten|half|few|couple)\b|\b(two|three|four|five|half) (?:best|worst|highest|lowest|biggest|smallest|largest)\b|\b(?:each|every|per|further|extra|additional) (two|three|four|five|ten|half)\b|\b(two|three|four|five|six|half) of (?:the|these|those|them|our|my)\b"
        );
        self.sents.iter().any(|s| {
            let part = some
                .captures_iter(&s.low)
                .filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3)).or(c.get(4)))
                .any(|m| s.free(m.start(), m.end()));
            part || s.has(all)
                || s.has(own)
                || slight.find_iter(&s.low).any(|m| s.free(m.start(), m.end()))
        })
    }
}

impl Sent {
    /// Notes the denial that turns the name at a place: "not going abroad",
    /// "unless it is urgent". The reader of the name has to heed it.
    pub(super) fn turned_before(&self, at: usize) -> bool {
        let text = self.before(at, 48);
        let pattern = re!(
            r"(?-u)\b(?:not|never|no|without|except|unless|barring|nor|isn't|aren't|isnt|arent|hasn't|haven't)(?: (?:if|an?|any|the|they|theyre|they're|it|its|it's|is|are|be|being|been|going|to|for|on|in|bound|destined|sent|from|passed|got|had|held|hold|holding|yet|marked|(?:the|those|these|if the) [a-z]+ (?:is|are)))* ?$"
        );
        let found = pattern.find(text);
        if let Some(m) = found {
            let base = at - text.len();
            self.turned.borrow_mut().push((base + m.start(), at));
        }
        found.is_some()
    }
}
