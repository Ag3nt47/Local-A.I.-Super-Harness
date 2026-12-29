//! What makes two entries the same person, read from the sentences.

use super::{Grid, Sent};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Field {
    Email,
    Phone,
    Name,
}

pub(super) struct Sheet {
    pub(super) id: usize,
    pub(super) email: usize,
    pub(super) phone: usize,
    pub(super) names: Vec<usize>,
}

/// Where a sentence speaks of each column, in order.
pub(super) fn mentions(s: &Sent, grid: &Grid, sheet: &Sheet) -> Vec<(usize, Field)> {
    let mut out: Vec<(usize, Field)> = Vec::new();
    let mut add = |field: Field, head: Option<&String>, usual: &crate::harness::pattern::Regex| {
        if let Some(head) = head {
            out.extend(s.phrase(head).into_iter().map(|(at, _)| (at, field)));
        }
        out.extend(usual.find_iter(&s.low).map(|m| (m.start(), field)));
    };
    add(
        Field::Email,
        grid.head.get(sheet.email),
        re!(r"(?-u)\be-?mails?\b|\baddress(?:es)?\b"),
    );
    add(
        Field::Phone,
        grid.head.get(sheet.phone),
        re!(r"(?-u)\b(?:tele)?phones?\b|\bmobiles?\b|\btel\b"),
    );
    add(Field::Name, None, re!(r"(?-u)\bnames?\b"));
    // A header such as "customer" is also the word for a person; it means
    // the column only where it is called one.
    for head in sheet.names.iter().filter_map(|&c| grid.head.get(c)) {
        for (at, to) in s.phrase(head) {
            if re!(r"(?-u)^ (?:field|column|cell|value|entry|entries)").is_match(s.after(to, 9)) {
                out.push((at, Field::Name));
            }
        }
    }
    out.sort_by_key(|m| m.0);
    out.dedup();
    out
}

/// What the wording settles; `None` for a rule it leaves unsaid.
#[derive(Default)]
pub(super) struct Rules {
    pub(super) fold_case: Option<bool>,
    pub(super) digits: Option<bool>,
    pub(super) blank_apart: bool,
    pub(super) chain: bool,
    pub(super) low: bool,
    pub(super) high: bool,
    pub(super) up: bool,
    pub(super) down: bool,
}

pub(super) fn often() -> &'static crate::harness::pattern::Regex {
    re!(r"(?-u)\b(?:twice|(?:two|three|four|several|multiple|many) times)\b")
}

pub(super) fn read(s: &Sent, grid: &Grid, sheet: &Sheet, rules: &mut Rules) -> Option<()> {
    let found = mentions(s, grid, sheet);
    let has = |f: Field| found.iter().any(|m| m.1 == f);
    // "One record per row with name, email and phone", "people sign up again
    // with a new phone": columns named with no rule about them.
    let rule = s.has(re!(
        r"(?-u)\b(?:same|match\w*|compar\w+|agree\w*|equal\w*|identical|link\w*|sharing|share\w*|unless|must|only|if|when|spelt|spelled|blank|empty|missing|digits?|case|capitals?|upper|lower|irrelevant|format\w*|punctuation|written|(?:out of|leave|left))\b"
    )) || s.has(super::leaves_out())
        || (0..s.words.len()).any(|i| super::guard_words::denial(s.word(i)));
    // "Two tickets belong to the same buyer if either of these holds."
    let either = re!(
        r"(?-u)\b(?:two|2) \w+ (?:belong to|are|count as|come from|refer to|mean) (?:the |one and the )?same \w+ (?:if|when|where|whenever) (?:either|any|one|at least one) (?:one )?of (?:these|the following|the two)(?: rules| conditions| things| tests)?(?: holds?| is true| applies| is met| fits)?\b"
    );
    if s.takes(either) > 0 {
        s.touch(&[]);
    }
    // Why there is a list to clean at all.
    let messy = re!(
        r"(?-u)\b(?:contains?|full of|has|have|with|got) (?:some |many |a lot of |lots of |several )?(?:repeats|duplicates|doubles|dupes)\b|\b(?:sign\w*|written|put|entered|enter|registered|appears?|listed|down|in there|it)(?: \w+){0,5}? (?:twice|more than once|several times|again)\b|\bcontains? (?:several|many|multiple) (?:records|rows|entries) for (?:some|many|the same)\b|\bone (?:line|row|entry|record) (?:per|for each|for every) (?:actual |real )?\w+\b|\bdeduplicat\w+\b|\bonce (?:the )?duplicates?(?: \w+)? (?:are|have been) (?:merged|removed|joined)\b|\b(?:two|three) or (?:three|four|more) times\b|\b(?:bought|made|got|sent|filled in|took|have|has) more than one \w+\b"
    );
    if s.has(messy) && found.is_empty() && !s.has(re!(r"(?-u)\bjson\b")) {
        s.takes(messy);
        s.takes(re!(
            r"(?-u)\bnot always with the same (?:details|spelling|address|contact details)\b"
        ));
        s.takes(often());
        s.touch(&["some", "several", "many", "per", "each", "every"]);
    }
    if !rule && !found.is_empty() && !s.has(re!(r"(?-u)\bjson\b")) {
        s.takes(often());
        return Some(());
    }
    if s.has(re!(r"(?-u)\bjson\b")) {
        // The reply holds row numbers and nothing else.
        if !found.is_empty() || s.has(re!(r"(?-u)\b(?:arrays|lists|sub-?arrays?|sub-?lists?)\b")) {
            return None;
        }
    }
    if has(Field::Name) {
        // Names are left out of it: said outright, or in a sentence of their own.
        let outright = s.takes(re!(
            r"(?-u)\b(?:no (?:account|notice)(?: is| be| to be| should be)? taken of|ignor\w+|disregard\w*|regardless of|whatever|never mind|forget|(?:pay|paying|take) no (?:attention to|notice of|account of)|(?:do not|don't|never) (?:look at|use|compare|rely on|trust|go by|consider|match on))(?: the| any| what| what's| what is| in| all| their)*(?: [\w']+){0,2}? names?\b|\bnames?: (?:not used|unused|ignored?|not compared|n/a)\b|\bnames?(?: columns?| fields?)?(?: \w+){0,3}? (?:plays? no part|(?:is|are) irrelevant|(?:do|does) not (?:matter|count)|(?:don't|doesn't) (?:matter|count)|(?:is|are|should be|can be|must be) ignored|proves? nothing|means? nothing|(?:is|are) (?:only |just )?(?:there |here )?for (?:reading|show|information|convenience|reference)|(?:is|are) (?:not|never) (?:used|compared|considered|evidence|relevant)|out of (?:it|this)|carr(?:y|ies) no weight|tells? you nothing)\b"
        )) > 0;
        // "Do not count the ones with a long name" is about rows.
        let rows = s.has(re!(r"(?-u)\b(?:ones?|rows?|entries|lines?|people|person|anyone|anybody|those|records?|names) (?:with|whose|who|where|that have|that are|which)\b"));
        let used = s.has(re!(
            r"(?-u)\b(?:us(?:e|ed|ing|eful)|useless|match\w*|matters?|count|counts|compar\w+|evidence|relevant|irrelevant|part|role|prove\w*|rel(?:y|ied|iable)|unreliable|trust\w*|consider\w*|account|attention|notice|go by|look\w*|ignor\w+|disregard\w*|regardless|whatever|aside|weight|say|tell|mean|means|help|decide\w*|bearing|play)\b"
        ));
        let alone = !rows
            && used
            && !has(Field::Email)
            && !has(Field::Phone)
            && (0..s.words.len()).any(|i| {
                let w = s.word(i);
                super::guard_words::denial(w)
                    || [
                        "irrelevant",
                        "regardless",
                        "unreliable",
                        "whatever",
                        "aside",
                    ]
                    .contains(&w)
                    || w.starts_with("ignor")
                    || w.starts_with("disregard")
            });
        if !outright && !alone {
            return None;
        }
        s.vouch();
        s.takes(re!(r"(?-u)\b(?:ignor\w+|disregard\w*)\b"));
        s.touch(&[
            "not", "no", "never", "nothing", "don't", "doesn't", "isn't", "aren't", "neither",
            "nor", "cannot", "can't", "only", "none",
        ]);
        if !has(Field::Email) && !has(Field::Phone) {
            return Some(());
        }
    }
    // A blank phone: it must be said to match nothing.
    let blank = s.takes(re!(
        r"(?-u)\b(?:blank|empty|missing|absent|unfilled|lacks?|lacking|(?:without|with no|no|has no|have no|having no|(?:haven't|hasn't|have not|has not|don't have|doesn't have)(?: got)?)(?: an?| any| their| its)?(?: \w+)? (?:phone|number|mobile|tel|digits|entry|value)|not (?:given|filled|supplied|provided|there|present)|no phone (?:means|is)|left (?:out|blank|empty)|nothing (?:in|entered|written))\b"
    )) > 0;
    if blank {
        if !has(Field::Phone) && !s.has(re!(r"(?-u)\b(?:number|numbers|digits|cell|cells|field)\b"))
        {
            return None;
        }
        let apart = (0..s.words.len()).any(|i| {
            let free = s.words.get(i).is_some_and(|(a, b)| s.free(*a, *b));
            free && super::guard_words::denial(s.word(i))
        });
        // "... can only match by email", "go by the email alone".
        let other = s.takes(re!(
            r"(?-u)\bonly (?:be )?(?:match\w*|compar\w+|link\w*)(?: up)? (?:by|on|through|via) (?:the |its )?e-?mails?\b|\b(?:go|goes|match\w*|judge|decide|compare) (?:by|on) (?:the |its )?e-?mails? (?:alone|only)\b|\bonly the e-?mail (?:counts|matters|is used)\b"
        )) > 0;
        if !apart && !other && !s.has(re!(r"(?-u)\bno (?:phone )?match\b")) {
            return None;
        }
        rules.blank_apart = true;
        s.vouch();
        s.touch(&[
            "not", "no", "never", "nothing", "cannot", "can't", "none", "neither", "nor",
            "doesn't", "don't", "isn't", "aren't", "won't", "without", "nobody", "even",
        ]);
    }
    s.takes(re!(r"(?-u)\bwhether [a-z' ]{0,40}\bor not\b"));
    s.takes(re!(
        r"(?-u)\bwithout (?:sharing|having) anything (?:directly|in common)\b"
    ));
    // Ways of naming what is not compared; the "not" in them denies nothing.
    s.takes(re!(
        r"(?-u)\b(?:upper|lower)(?: ?(?:or|and|versus|vs|/) ?(?:upper|lower))?(?:[- ]?case)?\b|\b(?:not|isn't|aren't) (?:a |an )?(?:digit|digits|numeral|numerals|numeric)\b|\b(?:everything|anything|all|any \w+|all \w+|every \w+|whatever is) (?:except|but|other than|apart from|besides)(?: for)?(?: the)? (?:digits?|numbers?|numerals?)\b"
    ));
    // What is said of each column runs from where it is named to the next.
    for (k, (at, field)) in found.iter().enumerate() {
        let from = if k == 0 { 0 } else { *at };
        let to = found.get(k + 1).map_or(s.low.len(), |m| m.0);
        let part = s.text(from, to).trim_end_matches(" first");
        let denied = (0..s.words.len()).any(|i| {
            s.words
                .get(i)
                .is_some_and(|(a, b)| *a >= from && *b <= to && s.free(*a, *b))
                && super::guard_words::denial(s.word(i))
        });
        let strict = re!(
            r"(?-u)\b(?:exact\w*|verbatim|as written|as typed|character for character|letter for letter|including)\b"
        )
        .is_match(part);
        let waved = re!(
            r"(?-u)\b(?:taken into account|counts?|matters?|considered|significant|important|distinguish\w*|differences?|different|compared|relevant|attention|regard|care|sensitive)\b"
        )
        .is_match(part);
        match field {
            Field::Email => {
                if re!(
                    r"(?-u)\b(?:dots?|periods?|plus|domains?|local|prefix|suffix|username|part|parts|whitespace|trim\w*|alias\w*|before the @|after the @)\b"
                )
                .is_match(part)
                {
                    return None;
                }
                let case = re!(
                    r"(?-u)\b(?:case|cases|capital\w*|upper|lower|uppercase|lowercase|caps|lettercase|case-?insensitiv\w*|letters|lettering)\b"
                )
                .is_match(part);
                let folds = re!(
                    r"(?-u)\b(?:ignor\w+|disregard\w*|regardless|irrespective|\w*insensitiv\w*|fold\w*|lowercas\w*|uppercas\w*|normali[sz]\w*|convert\w*|aside)\b"
                )
                .is_match(part);
                if strict || denied && (folds || !waved || !case) && !blank {
                    return None;
                }
                if case {
                    s.vouch();
                    if rules.fold_case == Some(false) {
                        return None;
                    }
                    rules.fold_case = Some(true);
                }
            }
            Field::Phone => {
                if re!(
                    r"(?-u)\b(?:last|first|final|leading|trailing|country|area|code|codes|prefix|extension|zeros?|zeroes|ending|end|start\w*|begin\w*)\b"
                )
                .is_match(part)
                {
                    return None;
                }
                let shape = re!(
                    r"(?-u)\b(?:digits?|numerals?|numeric|punctuation|formatting|format\w*|spac\w+|separators?|dash\w*|hyphen\w*|brackets?|symbols?|layout|non-digits?)\b"
                )
                .is_match(part);
                // "exactly the same digits" is exact about the digits only.
                if strict && !shape || denied && !(waved && shape) && !blank {
                    return None;
                }
                if shape {
                    rules.digits = Some(true);
                    s.vouch();
                }
            }
            Field::Name => {}
        }
    }
    if has(Field::Email) && has(Field::Phone) && !blank {
        // The two tests are alternatives: one is enough.
        // "Same email = same person, same phone = same person".
        let each = re!(r"(?-u)\bsame (?:\w+ )?\w+ ?(?:=|means) ?(?:the )?same\b")
            .find_iter(&s.low)
            .count()
            >= 2;
        if !each
            && !s.has(re!(
                r"(?-u)\bor\b|\beither\b|\bany of\b|\bat least one\b|\bone of\b"
            ))
        {
            return None;
        }
    }
    if has(Field::Email) {
        s.touch(&["caps", "capitals", "uppercase", "lowercase"]);
    }
    if has(Field::Phone) {
        s.takes(re!(r"(?-u)\bfirst$"));
        s.touch(&[
            "bracket",
            "brackets",
            "hyphen",
            "hyphens",
            "parentheses",
            "capitals",
        ]);
        // The digits are what is kept.
        if s.has(re!(r"(?-u)(?:^|(?:all|the|any|every) )digits? (?:is |are |has been |have been )?(?:removed|dropped|ignored|stripped|deleted|taken out|thrown)\b")) {
            return None;
        }
    }
    if has(Field::Email) || has(Field::Phone) {
        s.takes(re!(
            r"(?-u)\b(?:ignor\w+|disregard\w*|remov\w+|discard\w*|drop\w*|only|at least one|not taken into account|(?:does|do)(?: not|n't) (?:matter|count)|makes? no difference|no matter|not important|without regard)\b"
        ));
        s.touch(&[]);
    }
    Some(())
}
