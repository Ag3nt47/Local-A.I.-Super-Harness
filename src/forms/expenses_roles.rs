//! The settling-up rules read by role: who is in the group, the word
//! for all of them, whether the payer always shares, and which way the
//! balance runs.

use super::expenses::Rules;
use super::read::{record_words, Page};
use super::roles::{
    bare_sums, echo_header, goal_talk, idioms, json_reply, keyed_shape, layout_talk, Shape, TURNS,
};
use super::{count, Doc};

/// What such a question is about.
#[rustfmt::skip]
const SUBJECT: &[&str] = &[
    "people", "person", "sharer", "buyer", "price", "holiday", "bill", "supplies", "payer",
    "portion", "participant", "settlement", "sum", "purchase", "paid", "pay", "cost", "expense",
    "share", "shares", "balance", "net", "position", "money", "owe", "owed", "settle",
    "dollars", "split", "costs", "spent", "bought",
];

/// Words that would change how a cost is shared or how the balance is
/// written.
#[rustfmt::skip]
const RISK: &[&str] = &[
    "positive", "negative", "proportion", "proportional", "ratio", "weighted", "percent",
    "percentage", "twice", "double", "half", "tip", "tax", "fee", "discount", "interest",
    "children", "kids", "rounded", "round", "nearest", "cents", "decimals", "decimal", "string",
    "strings", "currency", "symbol", "minus", "less", "subtract", "plus", "unequal", "unevenly",
    "uneven", "extra", "already", "settled", "repaid", "refund", "refunded", "transfer",
    "transfers", "payments", "fewest", "minimum", "largest", "biggest", "debtor", "creditor",
    "equal", "equally", "evenly", "payer", "automatically", "each", "every", "all", "both",
    "everyone", "everybody", "whole", "entire",
];

const GROUP_NOISE: &[&str] = &[
    "all",
    "whole",
    "entire",
    "every",
    "each",
    "everyone",
    "everybody",
    "both",
    "always",
    "namely",
    "other",
];

#[rustfmt::skip]
const SPLIT_NOISE: &[&str] = &[
    "each", "every", "all", "always", "between", "among", "last", "first", "second", "third",
    "one", "per", "three", "then", "equal", "equally", "evenly", "payer", "both", "latter",
    "former", "everyone", "everybody", "whole", "entire", "divided", "divide", "over", "more",
];

#[rustfmt::skip]
const PAYER_NOISE: &[&str] = &[
    "beneficiary", "beneficiaries", "for", "responsible", "borne", "bore", "bear", "sharers",
    "charged", "something", "anything", "they", "only", "if", "when", "where", "unless",
    "automatically", "one", "there", "isn't", "don't", "doesn't", "aren't", "payer", "own",
    "then", "that", "nothing", "case", "each", "all", "every", "everyone", "everybody", "whole",
    "but", "however", "won't", "last", "third", "without", "free", "else",
];

#[rustfmt::skip]
const BALANCE_NOISE: &[&str] = &[
    "you're", "housemate", "each", "every", "all", "everything", "minus", "less", "payer",
    "one", "so", "both", "whole", "then", "everyone", "everybody", "if", "when", "must", "only",
];

/// Who is owed: the person, as the one a debt is due to.
macro_rules! creditor {
    () => {
        r"(?i)(?:\b(?:is|are|be|being)|'s|'re|'m) owed\b|\bow(?:e|es|ed) (?:them|him|her|him or her|it to them|that person|the person|this person|that member|the member)\b|\bgets? (?:money |something )?back\b|\bshould (?:get|receive) money\b|\b(?:receives?|to receive|should receive|is due|in credit|is up|to be paid|gets paid|be reimbursed|is reimbursed)\b"
    };
}

macro_rules! debtor {
    () => {
        r"(?i)\b(?:owes?|must pay|should pay|has to pay|have to pay|needs? to pay|in debt|is down|pays? in|pay up)\b"
    };
}

pub(super) fn read_rules<'a>(
    doc: &Doc<'a>,
    names: &[&'a str],
    groups: &[&'a str],
) -> Option<Rules<'a>> {
    let statements = doc.statements();
    let mut page = Page::new(&statements, record_words(names), RISK);
    page.knows(doc.rows.first().copied());
    page.knows(SUBJECT.iter().copied());
    goal_talk(
        &mut page,
        re!(
            r"(?i)\b(?:balances?|net (?:position|balance|amount))\b.*\b(?:of|for|each|every|is|are)\b|\bneed the balance\b|\bwho owes what\b|\bsettle the expenses\b|\bwho (?:owes|is owed)\b|\b(?:everyone|person|each)'s balance\b"
        ),
    );
    page.excuse_phrases(re!(
        r"(?i)^(?:now )?we need to see who is up and who is down$|\bwhat it cost\b|\bpaid for something\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\beverything (?:we|they) (?:spent|paid for)\b|\bdifferent people paid for different things\b|\b(?:lists?|gives?|shows?|columns:) (?:the )?payer\b"
    ));
    page.excuse_phrases(re!(
        r"(?i)\b(?:in|on) the \x22(?:for|between|split|shared by)\x22 column\b"
    ));
    page.excuse_phrases(re!(r"(?i)\badd up (?:everything|all|the)\b"));
    // Who is not named bears nothing.
    page.denials(re!(
        r"(?i)\b(?:not|never) (?:named|listed|among|in|on)\b[^.;]*\b(?:takes no share|does not share|carries none|has no share|owes nothing)\b"
    ));
    idioms(&mut page);
    bare_sums(&mut page);
    echo_header(&mut page, doc);
    // The group, named one by one.
    let mut people: Vec<&'a str> = Vec::new();
    let listed = page.all(re!(
        r"\b[A-Z][a-z'-]+\)?(?:, [A-Z][a-z'-]+)+(?:,? (?:and|&) [A-Z][a-z'-]+)?\b|\b[A-Z][a-z'-]+ (?:and|&) [A-Z][a-z'-]+\b"
    ));
    if let [hit] = listed.as_slice() {
        for name in hit.get(0)?.split([',', ' ', '&', ')']) {
            if !name.is_empty() && name != "and" {
                people.push(name);
            }
        }
        // A list may not open with a word that is no one's name.
        if hit.start() == 0 && !names.contains(people.first()?) {
            return None;
        }
        page.excuse(hit.at, GROUP_NOISE);
    } else if !listed.is_empty() {
        return None;
    }
    if names
        .iter()
        .any(|name| !people.is_empty() && !people.contains(name))
    {
        return None;
    }
    // The word for the whole group: a quoted cell of the records that is
    // said to be all of them.
    let mut all: Option<&'a str> = None;
    for at in 0..page.len() {
        let text = page.text(at);
        for c in re!(r#""([A-Za-z][a-z ]*)""#).captures_iter(text) {
            let (quoted, word) = (c.get(0)?, c.get(1)?);
            if !groups.iter().any(|g| g.eq_ignore_ascii_case(word.as_str())) {
                continue;
            }
            let tail = text.get(quoted.end()..)?;
            let tail = tail.get(..tail.find('"').unwrap_or(tail.len()))?;
            if !re!(r"(?i)\b(?:all|whole|entire|full|every(?:one|body)?|each|of us|of them|of you|everybody|group|(?:the|these|those) (?:two|three|four|five|six|seven|eight|nine|ten|eleven|twelve))\b").is_match(tail)
                || all.is_some_and(|known| known != word.as_str())
            {
                return None;
            }
            all = Some(word.as_str());
            page.mark(at, quoted.start(), quoted.end());
            page.all_in(at, re!(r"(?: = | -> |=)"));
            page.excuse(at, GROUP_NOISE);
        }
    }
    // Every head count in the rules must be the size of the group.
    let mut sizes = Vec::new();
    for hit in page.all(re!(
        r"(?i)\b(two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b|\b(\d{1,2}) (?:people|friends|members|persons|names|of us|of them|colleagues|housemates|flatmates)\b"
    )) {
        sizes.push(count(&hit.get(1).or(hit.get(2))?.to_ascii_lowercase())?);
        page.excuse(hit.at, GROUP_NOISE);
    }
    // Costs are split in equal parts.
    let even = page.all(re!(
        r"(?i)\b(?:equal(?:ly)?(?: (?:parts|shares|portions|amounts|measure))?|evenly|even (?:shares|parts)|the same (?:size|amount|share))\b"
    ));
    if even.is_empty() {
        return None;
    }
    for hit in &even {
        page.excuse(hit.at, SPLIT_NOISE);
    }
    for at in page.places(re!(
        r"(?i)\b(?:lines?|rows?|entry|entries|records?|columns?|table)\b"
    )) {
        page.excuse(at, SPLIT_NOISE);
    }
    // Whether a payer outside the list still takes a share: only one who
    // is listed does.
    let mut payer_rule = false;
    // "They bear a part only when they are named there", of the payers.
    for hit in page.all(re!(
        r"(?i)^they (?:bear|pay|have|get|take|owe) (?:a |their )?(?:part|share)(?: of (?:the cost|it|that))? only (?:when|if|where) they are (?:named|listed|included)(?: there| in it)?$"
    )) {
        payer_rule |= hit.at > 0 && re!(r"(?i)\bpa(?:id|ys?|yers?)\b").is_match(page.text(hit.at - 1));
    }
    let paying = re!(
        r"(?i)\b(?:payer|buyer|(?:who|whoever|that|one|you|they|he|she|person|someone|anyone) (?:has |have )?(?:paid|pays?|paying)|paying)\b"
    );
    let listing = re!(
        r"(?i)\b(?:listed|named|names?|list|among|appears?|one of|included|includes|mentioned|there|column|participants?|sharers?)\b"
    );
    let bound = re!(
        r"(?i)\bonly\b|\bunless\b|\bnot automatically\b|\b(?:isn't|is not|aren't|are not|not) (?:in|on|listed|named|included|among|one of|mentioned)\b"
    );
    let wide = re!(
        r"(?i)\b(?:always|even if|even when|regardless|whether or not|in any case|as well|too|still|nevertheless|nonetheless|added|automatically (?:shares?|takes?|bears?|pays?))\b"
    );
    let denial = re!(r"(?i)\b(?:not|no|never|nothing|none|without|free|zero|excused)\b|n't\b");
    for at in 0..page.len() {
        let text = page.text(at);
        if !paying.is_match(text) || !listing.is_match(text) || page.touched(at) {
            continue;
        }
        if wide.is_match(text) {
            return None;
        }
        if !bound.is_match(text) {
            continue;
        }
        // "Only if listed" is enough; "if not listed" must go on to say
        // that such a payer takes no share.
        let denials = denial.find_iter(text).count();
        let settled = if re!(r"(?i)\bonly\b|\bnot automatically\b").is_match(text) {
            // "Only if not listed" is the opposite rule.
            !re!(r"(?i)\bonly\b[^.;]*(?:\bnot|n't|\bnever|\bunless)\b[^.;,]*\b(?:in|on|listed|named|included|among|one of|mentioned|there|appear)\b").is_match(text)
        } else if re!(r"(?i)\bunless\b").is_match(text) {
            denials == 1
        } else {
            denials == 2
        };
        if !settled {
            return None;
        }
        payer_rule = true;
        page.all_in(at, bound);
        page.all_in(at, paying);
        page.excuse(at, PAYER_NOISE);
    }
    // Shares put on top of what was paid, or taken from another column.
    if !page.places(re!(r"(?i)\bpaid(?: in total)? (?:plus|together with|added to) [a-z' ]*\b(?:shares?|portions?|parts?)\b|\b(?:people|those|anyone|everyone|whoever|named|listed|names?|not|aren't|isn't|is|are)\b[a-z' ]* in the (?:first|second|middle) column\b")).is_empty() {
        return None;
    }
    // The balance: what was paid less the shares, so that money owed to
    // a person counts as positive.
    let mut defined = false;
    // A balance may be marked with the sign's own name.
    let sign = re!(
        r"(?i)\b(positive|negative)(?: (?:sign|figure|number|amount|value|balance|one|position|net position|total|result|net))?(?:$|[,:)]| (?:if|when|for|means?|meaning|shows?|says|=|is|that|indicates?|where))|\b(plus|minus)(?: (?:sign|figure|number|balance))?(?:[:]| (?:if|when|for|means?|meaning|shows?|says|=|is|indicates?))"
    );
    for hit in page.all(re!(
        r"(?i)\b(?:minus|less|take away|subtract(?:ing)?|after subtracting|deduct(?:ing)?)\b"
    )) {
        let text = page.text(hit.at).to_ascii_lowercase();
        if text
            .get(hit.start()..)
            .is_some_and(|rest| sign.find(rest).is_some_and(|m| m.start() == 0))
        {
            continue;
        }
        let lead = text.get(..hit.start())?;
        let tail = text.get(hit.end()..)?;
        let paid = re!(r"\b(?:paid|pays|spent|put in|laid out|contributed|outlay|payments)\b");
        let owed = re!(
            r"\b(?:shares?|portions?|parts?|owes?|owed|should pay|must pay|have to pay|bears?|consumed|used)\b"
        );
        if !paid.is_match(lead) || !owed.is_match(tail) || paid.is_match(tail) {
            return None;
        }
        defined = true;
        page.excuse(hit.at, BALANCE_NOISE);
    }
    let mut signs = [false, false];
    for at in 0..page.len() {
        let text = page.text(at);
        let mut start = 0;
        let mut cuts: Vec<(usize, usize)> = re!(r", | and | while | whereas | but |\(")
            .find_iter(text)
            .map(|m| (m.start(), m.end()))
            .collect();
        cuts.push((text.len(), text.len()));
        let mut seen = false;
        for (end, next) in cuts {
            let clause = text.get(start..end)?;
            start = next;
            let mut positive = false;
            let mut negative = false;
            for c in sign.captures_iter(clause) {
                match c
                    .get(1)
                    .or(c.get(2))?
                    .as_str()
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "positive" | "plus" => positive = true,
                    _ => negative = true,
                }
            }
            let credit = re!(creditor!()).is_match(clause);
            let rest = re!(creditor!()).replace_all(clause, " ");
            let debit = re!(debtor!()).is_match(&rest);
            // The group being owed is the person owing.
            let turned = re!(
                r"(?i)\b(?:group|others|rest|pot|kitty|party|house|everyone else) (?:is|are) owed\b"
            )
            .is_match(clause)
                || re!(
                    r"(?i)\b(?:group|others|rest|pot|kitty|party|house|everyone else) ow(?:e|es)\b"
                )
                .is_match(&rest);
            match (positive, negative) {
                (false, false) => continue,
                (true, false) if credit && !debit && !turned => *signs.first_mut()? = true,
                (false, true) if debit && !credit && !turned => *signs.get_mut(1)? = true,
                (true, true) if !credit && !debit => {}
                _ => return None,
            }
            seen = true;
        }
        if seen {
            page.all_in(at, re!(r"(?i)\b(?:positive|negative|plus|minus)\b| = "));
            page.excuse(at, BALANCE_NOISE);
            page.excuse(at, &["others", "other", "back", "not"]);
        }
    }
    if !defined && signs != [true, true] {
        return None;
    }
    let asked = page.places(re!(r"\bJSON\b")).into_iter().any(|at| {
        re!(r"(?i)\b(?:net|amounts?|balances?|positions?|figures?|numbers?|values?|totals?)\b")
            .is_match(page.text(at))
    });
    for key in ["name", "person", "member"] {
        keyed_shape(&mut page, key);
    }
    if !asked || !json_reply(&mut page, Shape::Object) {
        return None;
    }
    for at in page.places(re!(r"\bJSON\b")) {
        page.excuse(at, GROUP_NOISE);
    }
    for at in 0..page.len() {
        page.excuse(at, TURNS);
        // "Each person's balance" is no rule; "each pays" might be.
        if !re!(r"(?i)\b(?:shar\w*|split\w*|divid\w*|pays?|cover\w*|costs?|owes?|bears?)\b")
            .is_match(page.text(at))
        {
            page.excuse(at, GROUP_NOISE);
        }
    }
    layout_talk(&mut page);
    page.rest_is_idle().then_some(Rules {
        people,
        sizes,
        payer_rule,
        all,
    })
}
