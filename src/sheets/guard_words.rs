//! The words that change a rule, and those that never do.

use crate::harness::pattern::Regex;

/// Words that change a rule wherever they stand. A reader must have used
/// them or allowed them, or the sentence is not understood.
pub(super) const HARD: &str =
    "only except excepting excluding barring unless otherwise instead besides \
    double doubled doubles twice half halve halved halves triple tripled treble plus \
    minus percent percentage rebate tax vat cap caps capped ceiling floor minimum maximum \
    min max free median mode average averaged averages mean weighted unweighted ascending \
    descending reverse reversed alphabetical alphabetically nearest truncate truncated";

pub(super) const HARD_STEMS: &str =
    "ignor skip exclud omit discard disregard drop remov disqualif \
    eliminat discount surcharg penal refund waiv exempt round limit multipl divid subtract \
    deduct sort rank";

pub(super) const STEM_ENDS: &str =
    "e es ed ing s y ies ied ion ions al als ment ments er ers ty ties ise \
    ises ised ize izes ized led ling lation lations ication able ation ations ement ements ped \
    ping";

pub(super) fn hard_phrases() -> &'static Regex {
    re!(
        r"(?-u)\b(?:leave out|left out|leaving out|leaves out|at least|at most|more than|less than|fewer than|greater than|higher than|lower than|no more|no fewer|no less|or more|or less|or fewer|or above|or below|or higher|or lower|or over|or under|or better|or worse|and above|and over|and under|and below|up to|per cent|apart from|other than|aside from|as long as|rule out|ruled out|cross out|in excess of|not counting|rounds (?:up|down|off|to))\b"
    )
}

pub(super) const DENIALS: &str = "not no never none neither nor nothing nobody without cannot nil";

/// Words that state a rule only when they speak of the data.
pub(super) const SOFT: &str =
    "if when whenever where while until once after before since because although \
    though whereas but yet however more less fewer greater higher lower larger smaller bigger \
    better worse beyond within outside inside between past most least \
    fewest highest lowest largest smallest biggest best worst top bottom first last next \
    previous prior earliest latest newest oldest longest shortest times same different other \
    another also too again still both either whole per extra additional further each every \
    second count counts counted counting treat treats treated add adds added adding total \
    totals sum";

/// Wordings that ask what would happen under other rules: never answered.
pub(super) fn hypothetical() -> &'static Regex {
    re!(
        r"(?-u)\b(?:what if|suppose|supposing|imagine|pretend|hypothetical|hypothetically|if [ -~]{0,60}?\bhad (?:been|not)|had (?:it|they|he|she) (?:been|not)|were to|if instead|instead of|now assume|would (?:have|it|the|that|this|happen|change)|what would|assum\w+ (?:that )?[a-z' ]{1,30}\b(?:were|was|is|are|had|has))\b"
    )
}

/// Words that ask for another look of the reply, put the data right, or
/// loosen the sum. They are refused wherever they stand unread, unless the
/// problem at hand allows them or a header uses them.
pub(super) const RISKY: &str = "french german spanish italian dutch welsh latin english roman binary hex \
    capitals capitalised capitalized uppercase lowercase italics bold markdown csv xml yaml html \
    coin coins cent cents pence penny pennies thousand thousands million millions hundred hundreds dozen \
    dozens euro euros currency convert converted converting conversion exchange \
    comma commas semicolon semicolons bracket brackets parentheses braces quoted \
    hyphen hyphens underscore underscores prefix suffix separator separators \
    rough roughly approximate approximately approx estimate estimated estimates estimating \
    ballpark thereabouts guess \
    mistake mistakes mistaken wrong wrongly error errors erroneous typo typos misprint misprinted \
    misread incorrect incorrectly correct corrected correction corrections correcting swap swaps \
    swapped replace replaced replaces replacing amend amended amends transposed inverted invert \
    void voided duplicate duplicates duplicated merge merged cancelled canceled scrapped joke \
    opposite backwards backward missing provisional superseded obsolete outdated expired revised \
    interest compound compounded compounding loyalty voucher vouchers coupon coupons \
    refundable instalment instalments vat gst inflation pro workings explain explains explained \
    explanation justify justification reasoning prime squared dearest cheapest costliest priciest \
    heaviest lightest median nearly almost similar similarly closely \
    weekly daily nightly yearly ideally preferably occasionally sometimes usually mostly";

/// Where a text holds a risky phrase. "From first line to last" is none.
pub(super) fn risky_spots(low: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    risky_phrases()
        .find_iter(low)
        .map(|m| (m.start(), m.end()))
        .filter(|(_, to)| {
            let next = low.get(*to..).unwrap_or("");
            !next.starts_with(" to last") && !next.starts_with(" to the last")
        })
}

pub(super) fn risky_phrases() -> &'static Regex {
    re!(
        r"(?-u)\bwhichever is \w+\b|\bin words\b|\bspel(?:l|t|led) (?:\w+ ){0,3}out\b|\b(?:first|last|final|top|bottom|opening) (?:rows?|lines?|entry|entries|records?|ones?|column|figure|pair)\b|\b(?:put|give|write|present|show|format|return|send|set|display|lay)\b[ a-z]{0,30}\b(?:in|as|into) an? (?:table|list|sentence|column|row|line|paragraph|grid|chart)\b|\bfull stop\b|\bcode block\b|\bgive or take\b|\bor so\b|\bno longer\b|\bvice versa\b|\bthe other way (?:round|around)\b|\bother way about\b|\bon the house\b|\boff the books\b|\bleft alone\b|\bleave (?:\w+ ){1,3}alone\b|\bstands? for\b|\bcounts? (?:as|for) (?:two|three|double)\b|\bnot in force\b|\bshould (?:read|say|have been)\b|\bmeant to (?:read|say|be)\b|\bas of\b|\bsecond[- ](?:lowest|highest|best|smallest|largest|most|least|biggest|placed|from)\b|\bround\w* (?:\w+ )?(?:down|up)\b|\baside\b|\bevery (?:other|second|third|tenth) (?:one|[a-z]+)\b|\b(?:is|are|was|were|be)(?: \w+)? out by\b|\b(?:have|has|had) (?:already |all )?been (?:already )?rounded\b|\balready rounded\b|\bin doubt\b|\bas if (?:it|they) were for\b|\b(?:old|new|other|usual) way\b|\bupside down\b|\bask me\b|\bdo (?:this|it|that) (?:twice|again|three times)\b|\b(?:charged|billed|paid|compounded|added|applied|accrues?|due|rises?) (?:\w+ )?(?:daily|weekly|hourly|yearly|annually|fortnightly)\b|\b(?:in|inside|with|within|around|add) (?:the |double |single )?(?:quotes|quotation marks)\b|\bquotes around\b|\bwrong (?:order|way|columns?|places?|headings?)\b|\b(?:old|new|other|previous|usual|normal|standard|special|holiday) (?:rules?|tariffs?|schemes?)\b|\b(?:first|last) (?:one|two|few|couple)\b|\b(?:one|two) (?:more |extra |full |whole )?(?:days?|units?|kilos?|kg|minutes?|hours?|weeks?|months?|points?|places? (?:up|down|higher|lower))\b|\b(?:go|goes|move|moves|moved|sent|drop|drops|pushed|put|placed)\b[ -~]{0,20}\bto the (?:bottom|top|end|back|front)\b|\bgrace\b|\bper (?:day|week|hour|year|annum)\b|\bodd[- ](?:numbered|numbers?|rows?)\b|\beven[- ](?:numbered|numbers?|rows?)\b|\brunners?[- ]up\b|\b(?:an?|one) (?:quarter|third|fifth|tenth) (?:of|off|more|less|extra|on top|cheaper|dearer|higher|lower|as)\b|\b(?:by|add|adds|plus|minus|less|pays?|only) (?:an?|one) (?:quarter|third|fifth|tenth)\b|\b(?:show|include|with|give|see|your|any)(?: \w+)? working\b|\bfrom (?:now|then) on\b"
    )
}

/// Times and occasions: in a sentence of rules they narrow the rule.
pub(super) const TIMES: &str =
    "monday mondays tuesday tuesdays wednesday wednesdays thursday thursdays friday \
    fridays saturday saturdays sunday sundays weekday weekdays weekend weekends holiday holidays \
    morning mornings afternoon afternoons evening evenings midnight noon overnight peak offpeak \
    summer winter spring autumn christmas easter seasonal temporarily usually normally mostly \
    typically generally";

/// A time or occasion that narrows what is said: "on weekdays", "in summer",
/// but not "for the summer festival".
pub(super) fn occasion(text: &str, read: impl Fn(usize, usize) -> bool) -> bool {
    re!(
        r"(?-u)\b(?:on|in|during|at|over|for|after|before) (?:the |any |all )?(?:bank |public )?(?:weekends?|weekdays?|(?:mon|tues|wednes|thurs|fri|satur|sun)days|holidays?|mornings?|afternoons?|evenings?|nights?|midnight|noon|peak)\b|\b(?:in|during|over|after|before) (?:the )?(?:summer|winter|spring|autumn|christmas|easter)\b"
    )
    .find_iter(text)
    .filter(|m| !read(m.start(), m.end()))
    .any(|m| {
        let next = text.get(m.end()..).unwrap_or("");
        let word = next.strip_prefix(' ').map(|n| n.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or(""));
        word.is_none_or(|w| ["and", "or", "but", "the", "a", "is", "are", "it", "they", "we", ""].contains(&w))
    })
}

/// Another stretch of time than the one the data covers.
pub(super) fn dated() -> &'static Regex {
    re!(r"(?-u)\b(?:last|previous|next|prior) (?:year|month|week|season|quarter|term)\b")
}

/// Words that carry no rule of their own; with the words of the tables they
/// make up a sentence that is understood though no reader took it.
pub(super) const PLAIN: &str = "a an the of to in on at by for from with into onto under as is are was were be been \
    being am has have had do does did done will shall can could may might must should would and or \
    so then that this these those it its they them their he she his her who which what how whose \
    i we you me us my our your there here one all any each every both per than out up down over \
    given gives give get gets got take taken takes put make makes made come comes came go goes \
    find found look work works working worked calculate calculated compute computed add adds added \
    together multiply multiplied times divide divided sum sums total totals totalled result results \
    resulting count counts counted number numbers order orders ordered listed list lists table \
    row rows line lines entry entries record records column columns belong belongs belonging \
    refer refers name names named show shows shown see seen write written start starting apply \
    applied compare compared agree agrees state stated below above underneath following follows \
    follow same different own just also too more most first last next final overall whole \
    x if when where while remaining not no nothing else other another combined mean average \
    weighted figure figures amount amounts value values bill bills charge charges fee fees cost \
    costs price prices rate rates end day days month period data matter matters \
    pricing stepped tiered banded graduated";

/// Words at the head of a sentence that tell the reader to do something to
/// the data or the reply.
pub(super) const ORDERS: &str =
    "reply respond answer write give show use end finish wrap spell explain convert \
    estimate assume treat replace correct merge swap add forget scratch make read allow include \
    express state print return send format present list name say tell report divide mark note move \
    change switch put take keep start work let consider remember imagine set prefix append \
    quote begin sign stop leave ask do round cut halve open close charge pay bill";

/// Words that turn a table's rows into sums: they speak of the data as much
/// as its headers do.
pub(super) const DEALINGS: &str =
    "pay pays paid charged billed bills owe owes owed costs cost priced prices rates \
    fees gets get receives earns earn worth counts belong belongs";

pub(super) fn in_list(list: &'static str, word: &str) -> bool {
    crate::harness::wordlist::has(list, word)
}

pub(super) fn orders(word: &str) -> bool {
    in_list(ORDERS, word)
}

pub(super) fn hard(word: &str) -> bool {
    // "rounds" alone is a noun: rounds of a cup, a delivery round.
    if word == "rounds" {
        return false;
    }
    in_list(HARD, word)
        || HARD_STEMS.split_ascii_whitespace().any(|stem| {
            word.strip_prefix(stem)
                .is_some_and(|end| end.is_empty() || in_list(STEM_ENDS, end))
        })
}

/// "don't", also typed without its mark.
pub(super) fn shortened_not(word: &str) -> bool {
    word.ends_with("n't")
        || in_list(
            "dont doesnt didnt isnt arent wasnt werent wont cant couldnt shouldnt wouldnt hasnt havent",
            word,
        )
}

pub(super) fn denial(word: &str) -> bool {
    in_list(DENIALS, word) || shortened_not(word)
}
