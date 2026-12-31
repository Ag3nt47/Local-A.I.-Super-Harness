//! Other ways of wording a condition, folded into the wording the clause
//! patterns know.

/// Fold other ways of putting a condition into the wording the clause
/// patterns know. Every replacement keeps the meaning.
pub(in super::super) fn tidy(text: &str) -> String {
    let mut text = text.trim().to_string();
    // "One of 6, 10 and by 4" holds two tests; joining the lists would make
    // it one, so such a clause is left as no pattern reads it.
    if re!(r"\b(?:one|two|three|any|either|each|all|both|none) of (?:the numbers )?[\d, ]*\d,? (?:(?:and|or) )?by \d").is_match(&text)
    {
        return format!("? {text}");
    }
    let swaps: [(&crate::harness::pattern::Regex, &str); 54] = [
        (re!(r"\bdistinct\b"), "different"),
        (re!(r"\b(are|is|do|does|has|have|ca)n't\b"), "$1 not"),
        (re!(r",? (?:yet|while|whereas|though|although)\b,?"), " but"),
        (re!(r",? (?:and |but )?without being\b"), " but are not"),
        (
            re!(r",? (?:and |but )?without (?:containing|including|having|using)\b"),
            " but do not contain",
        ),
        (
            re!(
                r",? (?:and |but )?without (?:repeating (?:a|any) digits?|(?:any )?repeated digits?)"
            ),
            " but have no repeated digits",
        ),
        (
            re!(r"\bcan be divided (?:evenly |exactly )?by\b"),
            "are divisible by",
        ),
        (
            re!(r"\b(?:are|is) (?:a |an )?(?:exact |whole |integer )?multiples? of\b"),
            "are divisible by",
        ),
        (
            re!(
                r"\b(?:do|does) not have ((?:[a-z]+ ){0,4}?",
                list!(),
                r") as (?:an? |its |their |one of (?:its|their) )?(?:factor|divisor)s?\b"
            ),
            "are not divisible by $1",
        ),
        (
            re!(
                r"\b(?:has|have) ((?:[a-z]+ ){0,4}?",
                list!(),
                r") as (?:an? |its |their |one of (?:its|their) )?(?:factor|divisor)s?\b"
            ),
            "are divisible by $1",
        ),
        (re!(r"\b(?:is|are) equal to\b"), "equals"),
        (re!(r"\b(\d)(?:st|nd|rd|th) digit\b"), "#$1 digit"),
        (re!(r"\bleftmost\b"), "first"),
        (re!(r"\brightmost\b"), "last"),
        (re!(r"\bthrice\b"), "three times"),
        (
            re!(
                r"\b(twice|times|half|double|triple|treble) (?:as (?:large|big|great|much|high) as|the (?:value|size) of)"
            ),
            "$1",
        ),
        (
            re!(
                r"\bthe (first|second|third|fourth|fifth|sixth|last|middle|final) (is|equals|exceeds|and the|and)\b"
            ),
            "the $1 digit $2",
        ),
        (re!(r"\b(?:and|but) also\b"), "and"),
        (re!(r"\bone or more\b"), "at least one"),
        (re!(r"\bprecisely\b"), "exactly"),
        (
            re!(
                r"\b(first|second|third|fourth|fifth|last|middle) and the (first|second|third|fourth|fifth|last|middle) digits\b"
            ),
            "$1 and $2 digits",
        ),
        (
            re!(r"\bdigits? in the (units|ones|tens|hundreds|thousands) place\b"),
            "$1 digit",
        ),
        (re!(r"\b(\d+) or (\d+) or (\d+)\b"), "$1, $2 or $3"),
        (re!(r"\b(\d+) and (\d+) and (\d+)\b"), "$1, $2 and $3"),
        (
            re!(r"\b(by|of) (\d+(?:, \d+)*),? (or|and) (?:by|of) (\d+)\b"),
            "$1 $2 $3 $4",
        ),
        (re!(r"\b(is|are) not even\b"), "$1 odd"),
        (re!(r"\b(is|are) not odd\b"), "$1 even"),
        (
            re!(r"\b(but|and) not (divisible|a multiple|multiples|even|odd)\b"),
            "$1 are not $2",
        ),
        (
            re!(r"\bare (odd|even) (?:numbers|integers) (?:with|having|that have|which have)\b"),
            "are $1 and have",
        ),
        (
            re!(r",? (?:and )?(?:one|at least one) of which is (?:the digit |an? )?(\d)\b"),
            " and contain the digit $1",
        ),
        (re!(r"\btheir (?:sum|total)\b"), "the sum of its digits"),
        (re!(r"\btheir product\b"), "the product of its digits"),
        (re!(r"\b(?:and )?together they\b"), "they"),
        (re!(r"\ball of (its|the|their) digits\b"), "all $1 digits"),
        (re!(r"\bfails? to be\b"), "are not"),
        (
            re!(
                r",? (?:excluding|except(?: for)?|not counting|apart from|other than|leaving out) ",
                r"(?:the |those that are |any |all )?multiples of\b"
            ),
            " but are not divisible by",
        ),
        (re!(r"\b(?:(?:is|are) )?made (?:up )?(?:of|from)\b"), "have"),
        (
            re!(r"\b(has|have|with|uses?|having|using) different digits\b"),
            "$1 all different digits",
        ),
        (
            re!(r"\bequals (twice|half|double|[a-z0-9]+ times)\b"),
            "is $1",
        ),
        (
            re!(r"\bexceeds (.+?) by (\d+|one|two|three|four|five|six|seven|eight|nine)\b"),
            "is $2 more than $1",
        ),
        (
            re!(r"\bhave (?:an? |the digit )(\d) among (?:them|their digits|its digits)\b"),
            "contain the digit $1",
        ),
        (
            re!(r",? including (?:an? |the digit )(\d)\b"),
            " and contain the digit $1",
        ),
        (
            re!(r"\bhave (?:pairwise|mutually) different digits\b"),
            "have all different digits",
        ),
        (
            re!(r"\b(different|repeated) digits (?:that|which) (add up to|sum to|total|add to)\b"),
            "$1 digits and its digits $2",
        ),
        (
            re!(r"\b(different|repeated) digits whose (sum|product) (is|equals)\b"),
            "$1 digits and the $2 of its digits $3",
        ),
        (
            re!(
                r"\b(?:the )?(?:code|pin|number|combination|passcode|password|integer|key)'s (first|second|third|fourth|fifth|last|middle|final) digit\b"
            ),
            "its $1 digit",
        ),
        (re!(r"\b(?:is |are )?(?:triple|treble)\b"), "is three times"),
        (
            re!(
                r"^(?:has|have|with|satisfies|satisfying|meets|obeys) (?:all )?(?:of )?",
                r"(?:these|the following) (?:properties|features|conditions|clues|facts|rules):? "
            ),
            "",
        ),
        (re!(r"(\d),? (or|and) (?:of|by) (\d)"), "$1 $2 $3"),
        (re!(r"(\d), (?:of|by) (\d)"), "$1, $2"),
        (
            re!(
                r"\b(\d+|one|two|three|four|five|six|seven|eight|nine) ",
                r"(?:greater|larger|bigger|higher) than\b"
            ),
            "$1 more than",
        ),
        (
            re!(
                r"\b(\d+|one|two|three|four|five|six|seven|eight|nine) ",
                r"(?:smaller|lower|fewer) than\b"
            ),
            "$1 less than",
        ),
        (
            re!(
                r"\b(?:have )?no digit (?:is )?(?:used|occurring|appearing|written) ",
                r"(?:twice|more than once)\b"
            ),
            "have no repeated digits",
        ),
        (
            re!(
                r"\b(?:have |(and ))(at least one|exactly one|no) digits? ",
                r"(?:equal to|that is|which is|that equals|being) (?:an? )?(\d)\b"
            ),
            "${1}contain $2 $3",
        ),
    ];
    for (pattern, with) in swaps {
        if pattern.is_match(&text) {
            text = pattern.replace_all(&text, with).into_owned();
        }
    }
    // "1st digit" was marked above; spell the place out.
    for (at, place) in ["first", "second", "third", "fourth", "fifth", "sixth"]
        .iter()
        .enumerate()
    {
        text = text.replace(&format!("#{} digit", at + 1), &format!("{place} digit"));
    }
    text
}
