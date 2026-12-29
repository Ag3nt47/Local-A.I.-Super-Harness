//! Words met nowhere else in a problem: which of them can be left alone.
//!
//! "The recent bills" and "the front desk" look the same to a program that
//! knows neither "recent" nor "front". The first picks some of the data, so an
//! unknown word is let through only where it cannot do that.

use super::cues::COMMON;
use super::guard_words::in_list;
use super::sent::{same, Sent};

/// Words that pick some of what the next word names.
const NARROWS: &str = "first last middle next average best worst top bottom half least most bigger smaller larger \
    longer shorter older newer own rounded working spare fewer several raw main usual normal true running recent other early good bad second third \
    large small big new old light heavy";

/// What a rule can be about, whatever the tables call it.
const PARTED: &str = "day days unit units charge charges price prices rate rates number numbers amount amounts total totals \
    letter letters score scores minute minutes count counts row rows line lines record records entry entries item items people person bill bills cost costs";

/// Words that change nothing where rules are told.
const HARMLESS: &str =
    "account accounts actual actually addition address addresses against ahead aim along also \
    among anything apiece appear appearing appears applies apply applying appoint apr arrival \
    arrive arrives asap asked attended attract attracts attributed aug award awards away b bang \
    based basis bear becomes been begin begins big billed billing bin binned bit board booked \
    bought bound bring brings broken brought btw c calculation calendar call called calls came \
    care careful carriage carried carries carry case certificate change character characters \
    charge charged choice choose choosing chose client clients collected come coming common \
    comparison compete completely concerned conditions congratulate connected considered consist \
    consists contact contacts contain containing contains cost costing courier cover covered \
    covering covers credited cubic customer customers d dashes date dates day dec deemed defined \
    delay delivered delivery depending depends desk destined didn't didnt differently digit \
    digits direct directly dispatched dollar dollars dots drawn drivers during e each earn \
    earned earns eg eligibility end ending ends equal equals even evidence exact example \
    expressed extend extends f failing fairly fall falls feb file filed files finally fine \
    finishes flag flagged form format forward freight full g gb giving goal goes gone good group \
    groups h had halfway handed happened has have having heavier heavily held hired holding \
    hourly hr i identical identified ie im include included includes including incur incurred \
    incurs info instance integer integers intermediate invoice invoices it's itself jan job jobs \
    joined json judged jul jun just k keep kept keyed kg kilo kilogram kilograms kilos kind km \
    kwh large lasting lastly lateness lead leads leave leaves leaving led left lets letter \
    letters level levels linked listed listing little lost m mailed mailing main manner mapped \
    mapping maps mar marked match matched matches matching meaning means meant meet meets member \
    members mention message messy method mid miscounted mislabelled moved moves n nevertheless \
    new non nov numeric observing obtained obvs occupation oct offer often oh ok old onwards \
    open opening ought owe owes p pack paid part partly parts past paste pay pays per person \
    persons place placed plain played plays pls possible post postage ppl precedence prefer \
    preference preferred present presented pretty priced printed product products promise \
    promises provided public puts quotes r rang rate rated real really receive received \
    reclassified recorded regarded regardless regional registered relabelled remember remind \
    reminder reported require requires resolved resort respond returned role room row rows s \
    said say says scheme score scores self sep separated separately sept sequence settle settled \
    shaped share ship shipping ships shop showing shown signup simply single site sizes sku skus \
    slash small smashed sold something spaces split started starts states stay stayed stays \
    stick sticks stop stops store strongest stuff style subsequent such summed supplied supposed \
    survive t takes taking tell tells text that's thereafter thereof theres they'd they're \
    they've theyre theyve tho though through throughout thrown told took towards transfers \
    transport treat treating trip turned type unfair unit units unused v valued volunteer w want \
    wants way we're weakest weeded weigh weighs weight weights well went whether whichever \
    whoever whole wholly whom whose wins word words worth x y yes you're z zero zilch";

/// Nouns and quantities that an unknown word in front could narrow.
const NARROWED: &str = "order way side half end rule rules sheet form one ones two three four five six seven eight \
    nine ten twelve highest lowest higher lower smallest largest fewer bigger smaller greater further extra \
    whole late single regional monthly fixed standing full invoice invoices member members customer customers \
    client clients orders person persons people sum sums result results list lists table tables column columns \
    name names first last next final overall same different most mean average weighted figure figures value \
    values fee fees kg kilo kilos kilogram kilograms period remaining other another";

/// Words behind which a noun comes.
const LEADS: &str = "a an the each every any one our my your their its his her this that these those which whose what \
    all some several many two three four five six seven eight nine ten n best worst";

/// Words that can only come behind a finished noun.
const ENDS: &str = "is are was were has have had and or of to in on at for from by with that who which will would can \
    may must should does do did as when if where while than then so but it they we you i s wants want needs need \
    asks asked keeps keep uses use runs run sells sell says said gives give gets get takes take makes make bills \
    lends lets hires buys sends sent wrote made ran kept gave took got used";

/// Words that are no owners with "'s" behind them.
const CLIPPED: &str = "it that what who there here he she let where how when";

/// Tails that say nothing about the sums.
fn known_tail() -> &'static crate::harness::pattern::Regex {
    re!(
        r"(?-u)^(?:(?:(?:and|so|but|then|when|if|which|what|that|where|the ones that|out the) )*(?:it|it's|they|we|i|you|that|that's|there|those|these|this|others|ones|one|two|three|four|five|is|are|was|were|has|must|should|come|comes|goes|does|do|both)(?: (?:should|now|be|is|are|was|were|have|had|has|need|done|come|comes|came|do|did|not|the|same|first|last|in|out|off|on|too|also|that|it|they|them|gone|up|it's|to|less|both|go|which|there))*|came in|to that part|to this part|as whole ones|of all that|on time|with what should be there|it down|them over|and no others|out of it|as the same|whatever their case|if the end of one is the start of the next|is a must|here is who was on|the two|next start time|still in|still out|up like this|since then|those times|of the points|(?:are|is) (?:in|at) the same time|who was on and when|they were here|points? to both|(?:for|of) all cases|there were|the same(?: too)?|when that is the same too|if that is the same too|(?:for|to|on|of|in|from|by|between|beyond|across|with|than|about|up|like|as) (?:it|them|those|that|this|these|each other|any other|others|all of them|those times|a|the others|may|the start|points|case|the same time)|of one|at all|at either end|as well|in all|of all|after that|before that|(?:all|each|both) of them|from start to end|from end to end|as a whole one|as if it were a whole one|those in between|one another|first to last|any case|every time|all else|them (?:up|out)|(?:put|pick|sort|add|work) (?:it|them) (?:up|out)|more in|some up|it again|and no|so a|then a|the till|like so|or later|or earlier|or more|or less|or fewer|or over|or under|or above|or below|or on)$"
    )
}

/// Words that hold a sentence together. A tail made of nothing else, "for
/// some", "all but one", "some of the time", bends what stands before it.
const JOINTS: &str = "a an the this that these those it its them they their he she his her him we us our you your me my \
    i who whom which what whose when where while if as of to in on at by for from with without into onto off out up \
    down over under about around between through before after until till since during within again once twice then \
    than now and or but nor so yet too also either neither both each every any some all none no not never always \
    ever only just even still already almost more most less least few fewer many much other others another else one \
    ones two three half first second third last next is are was were be been being am do does did done has have had \
    will would can could may might must shall should need like such same own whole part rest end start beginning \
    way ways time times rule point points case cases place moment thing things large general possible \
    least go goes went gone come comes came turn turns least here there whatever whoever whichever otherwise instead";

/// Words that tie what follows to what was said before, as a condition may be.
const BINDS: &str = "in on at by for with when while until under behind during within near inside outside through via";

/// Words that open the last phrase of a clause.
const OPENERS: &str = "in on at by for with when while until under behind during within near inside outside through \
    via as of or and before after from without if unless times to than against plus minus per because throughout";

/// Joints that count or place, and so pick something out.
const COUNTS: &str = "two three half second third last end start beginning";

/// Words such a closing phrase may hold besides the words of the data: they
/// speak of the reply, of the units, or of the plain course of the sums.
const TAILED: &str = "json integer number dollars usd covering word words text message character characters digit digits \
    non symbol sign comma form order preference paper listed list below above given following follows underneath inside \
    outside beyond past closing separate together altogether overall further subsequent thereafter full weighted equal \
    zero nothing contain matter distinct real same matching required calculated computed determined totalled call \
    kilogram kilo kg kwh month quarter season july august september october march april may june january february \
    november december monday tuesday wednesday thursday friday saturday sunday yesterday today average small \
    capitals begins starts arrives held stayed late early attendance overdue owed billed charged b c x y n multiplied \
    divided multiply divide add how know say work compute get tho though really actually well right sure please pls \
    yes reduction occupation period covers preferred selection shortlist choice \
    across address avg based everything anything exact exactly failing find happened identified overlap overlaps \
    paying per punctuation numeric relabelled mislabelled wrong report run runs schedule see single someone nobody \
    steps take use used term fixed standing insensitive booked date leaving extra qualify direct follow gave placed \
    roster sold works concerned decide delivery invoice drawn extend file prorate thrown tells switched \
    away comparison kept present punctuated fine old very nevertheless bit halfway signed \
    home class customer customers supplier suppliers \
    space slash example weights finish finishes discount matches comparing applied common shared make puts happen \
    opening reading data made question counted earned check needs took addresses deleted stated write overlapping they're differently";

impl Sent {
    /// Whether a clause ends in a phrase that says something nobody read:
    /// "for left-handed people", "and add a stamp".
    pub(super) fn bends(&self, headed: &dyn Fn(&str) -> bool, said: &dyn Fn(&str) -> bool) -> bool {
        let known = |w: &str| {
            in_list(TAILED, w)
                || in_list(JOINTS, w) && !in_list(COUNTS, w)
                || in_list(PARTED, w)
                || headed(w)
                || said(w) && !["two", "three", "last"].contains(&w)
                || COMMON.iter().any(|r| same(r, w))
                || w.bytes().all(|b| b.is_ascii_digit())
        };
        (0..self.words.len()).any(|i| {
            let next = self
                .words
                .get(i)
                .map_or("", |(_, to)| self.text(*to, self.low.len()));
            if !next.is_empty() && !next.starts_with([',', ';', ':', ')', '.']) {
                return false;
            }
            let mut from = i + 1;
            while from > 0 && self.loose(from - 1) && (from == i + 1 || self.near(from - 1)) {
                from -= 1;
            }
            // "From the second week on" is no phrase about "on".
            (from..i)
                .rev()
                .find(|&k| in_list(OPENERS, self.word(k)))
                .is_some_and(|k| {
                    let phrase = self.words.get(k).zip(self.words.get(i));
                    // "$2 per person": the noun must be one the data has.
                    let next = self.word(k + 1);
                    // "One per customer", "the lowest id per person".
                    let one = self.any(&["one", "lowest", "smallest"]);
                    let per = self.word(k) == "per" && !one && !headed(next) && !said(next);
                    // "In some places", though not "and some overlap".
                    let part = next == "some" && !["and", "or", "as"].contains(&self.word(k));
                    (per || part || (k..=i).any(|j| !known(self.word(j))))
                        && !phrase.is_some_and(|((a, _), (_, b))| {
                            re!(r"(?-u)^(?:from what is left|for the two together|of (?:the|these|those) two \w+|for paying late last (?:week|month|quarter|term|season|year))$")
                                .is_match(self.text(*a, *b))
                        })
                })
        })
    }

    /// The unread small words that end a part of the sentence and are no
    /// phrase known to change nothing.
    pub(super) fn trails(&self) -> bool {
        (0..self.words.len()).any(|i| {
            let next = self
                .words
                .get(i)
                .map_or("", |(_, to)| self.text(*to, self.low.len()));
            if !next.is_empty() && !next.starts_with([',', ';', ':', ')']) {
                return false;
            }
            let mut from = i + 1;
            while from > 0
                && self.loose(from - 1)
                && in_list(JOINTS, self.word(from - 1))
                && (from == i + 1 || self.near(from - 1))
            {
                from -= 1;
            }
            let Some(((start, _), (_, end))) = self.words.get(from).zip(self.words.get(i)) else {
                return false;
            };
            let tail = self.text(*start, *end);
            // "Then $0.30, and $0.45 for the rest": the last of several prices.
            let last = tail == "for the rest" && self.low.matches('$').count() > 1;
            from < i && !last && !known_tail().is_match(tail)
        })
    }

    /// Whether an unread word of the sentence is neither known, nor a name, nor
    /// a noun that nothing of the data hangs on.
    pub(super) fn stray(
        &self,
        known: &dyn Fn(&str) -> bool,
        said: &dyn Fn(&str) -> bool,
        headed: &dyn Fn(&str) -> bool,
        opening: bool,
    ) -> bool {
        let odd = |i: usize| {
            let w = self.word(i);
            self.loose(i)
                && !known(w)
                && !super::guard_words::denial(w)
                && !super::talk::plain(w)
                && !said(w)
                && !in_list(HARMLESS, w)
                && !self.proper(i)
                && !(opening && i == 0)
                && !(0..i).any(|k| self.word(k) == w)
        };
        let data = |w: &str| {
            headed(w)
                || in_list(PARTED, w)
                || in_list(NARROWED, w)
                || COMMON.iter().any(|r| same(r, w))
        };
        let named = |i: usize| {
            let mut from = i;
            while from > 0 && self.near(from - 1) && (odd(from - 1) || self.hyphened(from - 1)) {
                from -= 1;
            }
            let mut to = i;
            while self.near(to) && odd(to + 1) {
                to += 1;
            }
            let (before, after) = (self.word(from.saturating_sub(1)), self.word(to + 1));
            let ends = !self.near(to) || in_list(ENDS, after);
            // "A $25.00 admin fee": the name of a charge.
            let figure = from > 0 && before.bytes().all(|b| b.is_ascii_digit());
            if figure && ["fee", "charge"].contains(&after) && !self.word(to).ends_with("ly") {
                return true;
            }
            // "The prep-room book": a compound that sets the scene.
            if opening && !self.ask && self.hyphened(i) {
                return true;
            }
            // "$2 a kilo in the north", "when the sun shines": a condition.
            let bound = (0..from)
                .rev()
                .take(3)
                .take_while(|&k| self.near(k) && self.loose(k))
                .any(|k| in_list(BINDS, self.word(k)));
            if bound && !opening && !self.ask {
                return false;
            }
            if from == 0
                || !self.near(from - 1)
                || !ends && (data(after) || before != "the" && said(after))
            {
                return false;
            }
            // "A van licence", where the column is "van".
            let behind =
                headed(before) && !["ed", "ly"].iter().any(|end| self.word(to).ends_with(end));
            let owner = self.owner(from - 1) && !in_list(CLIPPED, before) && !data(before);
            behind || owner || figure || in_list(LEADS, before) || self.proper(from - 1)
        };
        (0..self.words.len()).any(|i| odd(i) && !named(i))
    }

    /// Whether "first", "large" or the like picks part of what was meant whole:
    /// "the first days", "large orders".
    pub(super) fn narrowed(
        &self,
        headed: &dyn Fn(&str) -> bool,
        allowed: &dyn Fn(&str) -> bool,
    ) -> bool {
        // "Big shops count for more": why a mean is weighted.
        let why = self.has(re!(
            r"(?-u)\b(?:more weight|counts? (?:for )?more|weighs? more|more heavily|fair|unfair|fairer)\b"
        ));
        (1..self.words.len()).any(|i| {
            let (w, next) = (self.word(i - 1), self.word(i));
            if why
                || !self.loose(i - 1)
                || !in_list(NARROWS, w)
                || headed(w)
                || self.gap(i - 1) != " "
            {
                return false;
            }
            let noun =
                headed(next) || COMMON.iter().any(|r| same(r, next)) || in_list(PARTED, next);
            // "For old members", "in the other column".
            let bound = (0..i - 1)
                .rev()
                .take(2)
                .take_while(|&k| self.near(k) && self.loose(k))
                .any(|k| in_list(BINDS, self.word(k)));
            let noun = noun || bound && self.loose(i) && !in_list(JOINTS, next);
            let whole = match w {
                // "The highest average score", "the average score weighted".
                "average" => {
                    i > 1
                        && ["highest", "best", "lowest", "top", "weighted"]
                            .contains(&self.word(i - 2))
                        || self.word(i + 1) == "weighted"
                }
                "next" => allowed(w),
                // "Any other sign" is all of them; "the other column" is one.
                // "When one shift ends and the other shift starts" tells of both.
                "other" => i < 2 || self.word(i - 2) != "the" || self.any(&["one"]),
                "first" => next == "choice",
                "old" => next == "order",
                // "Linked to a second row, itself linked to a third".
                "second" | "third" => i > 1 && self.word(i - 2) == "a",
                "new" => ["units", "stock"].contains(&next),
                _ => next == "letters",
            };
            noun && !whole
        })
    }

    /// Whether no reader took the word.
    fn loose(&self, i: usize) -> bool {
        self.words
            .get(i)
            .is_some_and(|(from, to)| self.free(*from, *to))
    }

    /// What stands between a word and the next one.
    fn gap(&self, i: usize) -> &str {
        self.words
            .get(i)
            .zip(self.words.get(i + 1))
            .map_or("", |(a, b)| self.text(a.1, b.0))
    }

    /// Whether only a space or a hyphen parts a word from the next one.
    fn near(&self, i: usize) -> bool {
        [" ", "-"].contains(&self.gap(i))
    }

    /// Whether a hyphen binds a word to the one before or after it.
    fn hyphened(&self, i: usize) -> bool {
        self.gap(i) == "-" || i.checked_sub(1).is_some_and(|k| self.gap(k) == "-")
    }

    /// Whether a word is written as the owner of the next one.
    fn owner(&self, i: usize) -> bool {
        self.words
            .get(i)
            .is_some_and(|(from, to)| self.text(*from, *to).ends_with("'s"))
    }

    /// A capital inside a sentence marks a name.
    fn proper(&self, i: usize) -> bool {
        i > 0
            && self.words.get(i).is_some_and(|(from, _)| {
                self.raw
                    .as_bytes()
                    .get(*from)
                    .is_some_and(u8::is_ascii_uppercase)
            })
    }
}
