//! The grammar of requests: a request for a list, or for how a match
//! ended, is taken only when known phrases account for all of it.
//! "The names in finishing order, but one" leaves words over.

use super::gist::{
    kin, layout, names, requests, told, unpadded, Stmt, ASKING, CHANGES, CLOSED, PUZZLE, REPLY,
};
use super::text::{self, among};
use crate::harness::pattern::Regex;
use std::sync::LazyLock;

/// What a list is ordered by, which decides the phrases that may ask for it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Race,
    Ring,
    Row,
    Truth,
}

// Courtesy, verbs of writing and the shape of the reply, common to all.
const COMMON: &[&str] = &[
    r"please|pls|kindly|thanks|thank you|if you please|just|only|simply|alone|now|so|then|ok|also|well|and|nicely|ideally|exactly|here|too|do|nothing",
    r"(?:the )?(?:whole|entire|full|complete|final|required|expected|correct) ?(?:order)?",
    r"(?:can|could|would|will) you(?: please)?(?: help(?: me| us)?(?: to)?)?|let (?:me|us) have(?: it| them)?|let 's have(?: it| them)?|help me(?: to)?",
    r"(?:i|we|she|he|they|you|visitors|readers|candidates) (?:(?:is|are|am|has|have|must|will|would|should|shall|'ll|only|just|really|want|wants|need|needs|like|love|take|to|know|after|asked|invited|required|wish|wishes|got) ?)+(?:back)?",
    r"(?:what|all) (?:i|we) (?:want|need|am after|are after)(?: is)?|(?:is |that 's |that is )?all (?:i|we) (?:want|need)|(?:back|will do|is fine|is enough|is all)",
    r"(?:(?:the|your|my|a|each|its|this|that|whole|entire|full|complete|final) )*(?:answers?|reply|response|output|solution|format|form|task|question|goal|objective|result wanted)(?: of (?:the )?(?:answer|reply))?(?: format)?",
    r"(?:(?:must|should|is|are|needs?|has|have|will|can|may|to|be|given|written|stated|listed|sent|reported|returned|set|put|expressed|presented|wanted|required|expected|needed|consist|consisting|formatted|submitted|shown|made|named) ?)+",
    r"(?:give|reply|respond|answer|return|output|send|write|provide|state|report|present|express|print|put|set|show|tell|list|name|say|supply|submit|lay|draw|spell|work|find|determine|deduce|identify|establish|figure|reconstruct|rebuild|sort|decide|solve|make|post|use|read|format|arrange|get|recover|specify|indicate|fill|post)(?: (?:me|us|them|it|this|that|back|down|out|up|in))*",
    r"as|in|with|by means of|in the form of|in form|using|of|for me|for us|into|by",
    r"(?:a |one |the |this |that |single |plain |valid )*(?:json )?(?:array|list|sequence)(?: (?:that|which) (?:has|holds|lists|contains|gives))?",
    r"(?:of |with |containing |holding |listing |for |has )?(?:all )?(?:of )?(?:the |their |its |these |those )?(?:# )?(?:full )?names?(?: only| alone)?",
    r"(?:with |of )(?:# )(?:entries|items|elements)|(?:the|all) #|and # names?",
    r"(?:of )?(?:all )?(?:the |these |those |our )?(?:# )?(?:P|readers|runners|finishers)(?: ?'s?)?(?: names?)?",
    r"names? of (?:all )?(?:of )?(?:the |these |those |our )?(?:# )?(?:P|them)",
    r"leave everything else out|do this #|this #|down|giving|ordered|sorted|arranged|listed|(?:and )?no more|(?:add )?nothing to it|there",
];

const RACE: &[&str] = &[
    r"(?:in |from )?(?:the |their |a )?(?:(?:full|complete|final|whole|exact) )*(?:finishing|arrival|race|placing|ranking) order|(?:the )?(?:full |complete |final )?ranking|(?:from )?fastest (?:first )?to slowest|(?:from )?slowest to fastest|(?:in )?(?:the )?order of (?:finish|finishing|arrival|merit|rank|placing|crossing(?: the line)?)(?: of (?:the )?(?:# )?P)?|in order|the (?:ranking|placings|standings|result)|in that order",
    r"(?:from |reading )?(?:the )?(?:first|winner|1st|rank #|1)(?: place| home| to finish| place)? (?:down |through )?(?:to|through) (?:the )?(?:last|[a-z]+th|#th|\dth|rank #|#|[a-z]+th place)(?: place| home| to finish)?(?: place)?",
    r"(?:from )?(?:first|winner|#|rank #|1st|earliest|fastest|quickest|best|best rank|earliest arrival|first place|the winner|slowest)(?: home| arrival| finisher)? first|(?:from )?(?:first|winner) (?:down )?(?:to|through) (?:sixth|seventh|eighth|fifth|fourth|last)|from the winner (?:down )?to (?:the )?(?:[a-z]+th|last)(?: place| finisher)?|from the winner|slowest first|last(?: place| home)? first",
    r"(?:from )?(?:first|last)(?: place| home)? to (?:first|last)(?: place| home)?",
    r"(?:starting|beginning|start|begin)(?: off)? (?:with|from) (?:the )?(?:winner|(?:P|one|person) (?:who|that|which) (?:came|finished|was|arrived) first|first)(?: place)?",
    r"the first place at the (?:beginning|start) and the last(?: place)? at the end",
    r"(?:what|which) (?:was|is|'s) the (?:(?:full|final|complete|finishing) )*order(?: at the end| of finish(?:ing)?)?",
    r"in (?:what|which) order did (?:they|(?:all )?the (?:# )?P|the #|everyone|(?:@ )+)(?: all)? ?(?:finish(?: the race)?|arrive|come home|come in|cross the line|get home|reach the [a-z]+)",
    r"how did (?:they|the (?:# )?P) finish|(?:in )?the order (?:they|the P) (?:finished|arrived|came home|came in)|(?:and )?ending with (?:whoever|the (?:one|P) who) (?:came|finished) last|to the (?:one|P) in last place|(?:the )?order in which (?:they|the (?:# )?P) (?:finished|arrived|came home|came in|crossed the line)",
    r"(?:the )?(?:# )?(?:P|them|children|everyone) in order|what do we know|what i remember|what does the scoreboard say|the finishing",
    r"(?:the )?order|all #",
];

const RING: &[&str] = &[
    r"(?:starting|beginning|start|starts|begin|begins|reading|read|going|go|moving|move|proceeding|continuing|listed|working|that)(?: (?:off|out|round|around|starts?|begins?))?(?: (?:with|from|at) @)?",
    r"(?:in )?(?:a |the )?(?:clockwise|anticlockwise|counterclockwise|counter-clockwise|anti-clockwise)(?: (?:seating )?(?:order|direction))?(?: (?:from|of) @)?(?: (?:round|around))?|in (?:that )?order|in that order",
    r"(?:all the way )?(?:round|around)(?: (?:the|their) (?:table|circle|ring|fire|T))?|from @|if (?:i|we|you) (?:start|begin) (?:with|from|at) @|@ first",
    r"(?:list )?who (?:sits|sat|is|was|is sitting|is seated|had sat|has sat) where",
    r"what (?:is|was|'s) the (?:clockwise |seating )*order|in what order (?:are|were|do|did) (?:they|the (?:# )?P|the #) (?:seated|sitting|sit|sat)|how (?:are|were) they (?:seated|sitting)|what order do you get",
    r"(?:the )?(?:seating|seating plan)(?: order| arrangement)?(?: of the (?:# )?P)?|(?:the )?order of the (?:# )?P|(?:the )?order of the #|everyone|the P",
];

const ROW: &[&str] = &[
    r"(?:from )?(?:the )?(?:S )?# (?:down |up )?(?:to|through) (?:the )?(?:S )?#|reading|(?:the )?S # first(?: and S # last)?|(?:starting|beginning|start|begin) (?:with|from|at) S #|(?:S )?# first",
    r"(?:in )?(?:the )?order(?: of (?:the |their )?(?:S|number)(?: numbers?)?)?|in (?:the |their )?S(?: number)? order|(?:in )?(?:ascending|increasing|numerical) (?:order(?: of S(?: numbers?)?)?|S(?: numbers?)?(?: order)?)|in that order|(?:sorted|ordered|arranged|listed) by S(?: numbers?)?",
    r"the [a-z]+ assigned to each S|whose (?:[a-z]+|S) (?:is|was) (?:in|at|on) which S|(?:from )?left to right|(?:from )?right to left|(?:S )?(?:# )+(?:and #)?",
    r"(?:who|(?:of )?which P) (?:is|has|had|V)(?: (?:at|in|on|from))? (?:which|what|each|every|the|all|of the|all of the)(?: of the)?(?: #)? S|(?:who|which P) (?:is|has|had|V|lives?|sits?|sleeps?|parks?|works?|stands?) where",
    r"(?:who|which P) (?:owns|has|had|V) S(?: #)*(?: and #)?|who 's (?:at|in|on) (?:which|each|every) S",
    r"whose S (?:is|was) (?:which|whose)|which S (?:is|was) whose|(?:the )?P of (?:the |each )?(?:# )?S|at each S|who (?:is|was) at each S",
    r"the P(?: assigned to each S)?",
];

const TRUTH: &[&str] = &[
    r"(?:sorted|ordered|arranged|listed|put)?(?: in)?(?: an?)? ?(?:alphabetical|alphabetic|alphabetically|abc)(?: ?(?:order|ordered|sorted|arranged|by name))?|(?:in |from )?a(?: |-)to(?: |-)z(?: order)?|in order from a to z|in alphabetical order by name|sort",
    r"(?:which|who|which ones?)(?: (?:of )?(?:them|these|those|(?:the |these |those )?(?:# )?P|the #|these #))? (?:is|are|was|were)(?: all)?(?: the| a)? K(?: ones)?|which P are K|(?:which|who) (?:K|of the K) are (?:the )?K(?: ones)?|who can you believe|which (?:of (?:them|these|the P) )?(?:lie|always lie|tell the truth)",
    r"(?:of )?(?:all )?(?:of )?(?:the |each |every |any )*K(?: K)?(?: P| ones)?(?: ?'s?)?(?: names?)?|names? of (?:all |each |every )*(?:of )?(?:the )?K(?: P)?|(?:the )?names of all P K as a K",
    r"(?:who|that) (?:is|are|was|were) K|(?:this|here) is what (?:they|each|everyone) (?:said|say|told|told me|told us|says)|what (?:they|each of them|each) (?:said|say|told me)",
];

fn grammar(kinds: &[&[&str]]) -> Option<Regex> {
    let phrases: Vec<String> = kinds
        .iter()
        .flat_map(|k| k.iter())
        .map(|p| format!("(?:{p})"))
        .collect();
    Regex::new(&format!("^(?:(?:{}) )+$", phrases.join("|"))).ok()
}

static GRAMMARS: LazyLock<[Option<Regex>; 4]> =
    LazyLock::new(|| [RACE, RING, ROW, TRUTH].map(|kind| grammar(&[COMMON, kind])));

/// The words of a statement with people, places and numbers replaced by a sign.
pub(super) fn outline(
    stmt: &Stmt,
    names: &[String],
    sign: &dyn Fn(&str) -> Option<&'static str>,
) -> String {
    let mut out = String::new();
    for word in unpadded(&stmt.words) {
        let lower = word.to_ascii_lowercase();
        let shown = if names.contains(&word) {
            "@"
        } else if !lower.bytes().any(|b| b.is_ascii_alphanumeric()) && lower != "'" {
            continue;
        } else if let Some(sign) = sign(&lower) {
            sign
        } else if text::count(&lower).is_some() {
            "#"
        } else {
            &lower
        };
        out.push_str(shown);
        out.push(' ');
    }
    out
}

/// Whether known phrases account for the whole of a request for a list.
pub(super) fn lists(kind: Kind, line: &str) -> bool {
    let [race, ring, row, truth] = &*GRAMMARS;
    let grammar = match kind {
        Kind::Race => race,
        Kind::Ring => ring,
        Kind::Row => row,
        Kind::Truth => truth,
    };
    grammar.as_ref().is_some_and(|g| g.is_match(line))
}

/// Whether a question asks how the match between two teams ended.
pub(super) fn ends(line: &str) -> bool {
    let lead = re!(
        r"^(?:(?:please|kindly|so|now|then|and|ok|just|only|also|can you|could you|would you|will you|i want to know|i need to know|she has to say|he has to say|we want to know|say|state|tell me|tell us|give|find|determine|deduce|establish|work out|figure out|report|identify|decide|question|name|well|the question is) )*"
    );
    let line = lead.replace(line, "");
    let line = line.trim();
    let whole = re!(
        r"^(?:what (?:was|is) )?(?:the )?(?:final )?(?:result|outcome)(?: (?:of|in|when|from|for))?(?: (?:the|their))?(?: (?:match|game|meeting|fixture|encounter))?(?: (?:between|of|when|in which|where))?(?: the)? @ (?:and|v|vs|versus|against|played|met|or) (?:the )?@(?: (?:match|game|meeting|fixture|encounter|met))?$",
        r"|^what happened(?: (?:in|when|between))?(?: the)?(?: (?:match|game|meeting|fixture|encounter))?(?: (?:between|of|when|in which|where))?(?: the)? @ (?:and|v|vs|versus|against|played|met|faced) (?:the )?@(?: (?:match|game|meeting|fixture|encounter|met))?$",
        r"|^how (?:did|was|has)? ?(?:it|things|the (?:match|game|meeting|fixture|encounter))(?: end| finish| go)? between (?:the )?@ and (?:the )?@(?: (?:end|ended|finish|finished|go|went|turn out|turned out|decided))?$",
        r"|^(?:who|which P|which of them) won(?: (?:the|their))?(?: (?:match|game|meeting|fixture|encounter))?(?: (?:between|when|of|in))?(?: the)? @ (?:and|v|vs|versus|against|met|played|or) (?:the )?@(?: (?:met|match|game))?(?: or was it (?:a draw|drawn))?$",
        r"|^how many (?:matches|games) (?:did @ (?:win|draw|lose)|ended in a draw|were drawn|were draws)$|^how many of the (?:matches|games) were (?:draws|drawn)$",
        r"|^@ @ who won$|^did (?:the )?@ or (?:the )?@ win(?: (?:the|their) (?:match|game|meeting))?(?: or was it (?:a draw|drawn))?$",
        r"|^(?:what (?:was|is) the (?:result|outcome)|what happened|who won(?: it| that #| that| that match| that game| the match| the game)?|which P won(?: it| that match| that game| the match| the game)?)(?: or was it (?:a draw|drawn))?$"
    );
    whole.is_match(line)
}

/// A verb for having or using a place, when the story does not say one.
pub(super) fn keeps(word: &str) -> bool {
    among(
        "sits sit sat owns owned own uses used rents rented runs ran tends tended staffs staffed keeps kept holds held occupies \
         occupied gets got takes took works worked mans books booked",
        word,
    )
}

// Places in a row, which a list of names may be ordered by.
const PLACES: &str = "locker stall bench house room seat booth cubby pitch shed desk box slot cabin tent plot bay \
    berth hut shop chair cell space spot position place peg hook stool shelf shelves drawer garage stable \
    cage tank bed lane cottage office unit stand door pigeonhole kennel table compartment kiosk garden \
    allotment studio bunk cubbies benches boxes shelve wagon row number numbers ascending numerical left right";
const PEOPLE: &str = "people person persons everyone everybody owner owners holder holders keeper keepers occupant \
    occupants tenant tenants winner winners team side club victor culprit thief them who sitter sitters";

/// Whether the requests ask for what the tools give. Their words may all
/// be known and still ask for another thing: "the names of the hats",
/// "in order of name", "the starting order", "whom did Al name?".
pub(super) fn plainly(task: &str) -> bool {
    let Some(stmts) = layout(task) else {
        return false;
    };
    let names = names(&stmts);
    let lowered = |stmt: &Stmt| -> Vec<String> {
        stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect()
    };
    let quoted = stmts.iter().any(|stmt| stmt.quote.is_some());
    // "Rank 1 to rank 7" numbers no places.
    let spots = stmts.iter().flat_map(&lowered).any(|w| {
        !among(CLOSED, &w)
            && PLACES
                .split_whitespace()
                .take_while(|p| *p != "wagon")
                .any(|p| !among("place position stand lane space", p) && kin(p, &w))
    });
    let numbered = stmts.iter().any(|stmt| {
        let lower = lowered(stmt);
        lower
            .iter()
            .any(|w| among("number numbers numbered labelled labeled", w))
            || spots
                && lower
                    .windows(3)
                    .any(|w| matches!(w, [a, to, _] if a == "1" && to == "to"))
    });
    let round = stmts.iter().any(|stmt| {
        stmt.words
            .iter()
            .any(|w| w.to_ascii_lowercase().contains("clockwise"))
    });
    // "Five gardeners - Ana, ...": the noun counted with the people, not with the places.
    let mut nouns: Vec<String> = Vec::new();
    for stmt in stmts.iter().filter(|stmt| !requests(stmt)) {
        let lower = lowered(stmt);
        // "One gardener: Garth, Sana ...".
        for w in stmt.words.windows(4) {
            let [count, noun, mark, first] = w else {
                continue;
            };
            if text::count(&count.to_ascii_lowercase()).is_some()
                && matches!(mark.as_str(), ":" | "," | "-")
                && names.first() == Some(first)
            {
                nouns.push(noun.to_ascii_lowercase());
            }
        }
        if lower.iter().any(|w| among("numbered labelled labeled", w)) {
            continue;
        }
        for w in lower.windows(3) {
            let [count, noun, after] = w else { continue };
            if text::count(count) == Some(names.len()) {
                nouns.push(noun.clone());
                if !noun.ends_with('s') && !among("of in to", noun) {
                    nouns.push(after.clone());
                }
            }
        }
    }
    nouns.sort();
    nouns.dedup();
    let crowd = |word: &str| {
        among(PEOPLE, word)
            || !among(CLOSED, word)
                && nouns.iter().any(|noun| kin(noun, word))
                && !PLACES.split_whitespace().any(|place| kin(place, word))
    };
    let scored = stmts.iter().any(|stmt| {
        stmt.words
            .iter()
            .any(|w| among("point points", &w.to_ascii_lowercase()))
    });
    let replies = |forms: &'static str| {
        stmts.iter().any(|stmt| {
            stmt.quote.is_none()
                && stmt
                    .words
                    .iter()
                    .any(|w| among(forms, &w.to_ascii_lowercase()))
                && requests(stmt)
        })
    };
    let (array, object) = (
        replies("array list"),
        replies("object dictionary map mapping dict"),
    );
    let stop = |word: &str| {
        !word.bytes().any(|b| b.is_ascii_alphanumeric()) && word != "'s" && word != "'"
            || among("in from with to sorted ordered arranged starting beginning for by and as that at on going \
                running listed reading read then or where which first last alphabetically clockwise if please", word)
    };
    if quoted && array && two_kinds(&stmts, &crowd) {
        return false;
    }
    stmts.iter().filter(|stmt| stmt.quote.is_none() && !stmt.chat && requests(stmt)).all(|stmt| {
        let lower = lowered(stmt);
        let said = lower.join(" ");
        if object && lower.iter().any(|w| among("different another list lists array arrays", w)) {
            return false;
        }
        // "Ending with Ana" does not say where to begin.
        if re!(r"\b(?:end|ends|ending|finish|finishing) (?:with|at|on)\b").is_match(&said)
            && !re!(r"\b(?:start|starts|starting|begin|begins|beginning|first|from)\b").is_match(&said)
            || re!(r"\b(?:start|starting|opening|original|entry) (?:order|line-up|lineup|grid)\b").is_match(&said)
        {
            return false;
        }
        if array {
            let kind = match (quoted, round, numbered) {
                (true, ..) => Kind::Truth,
                (_, true, _) => Kind::Ring,
                (_, _, true) => Kind::Row,
                _ => Kind::Race,
            };
            let sign = |w: &str| {
                // "Four cubbyholes in a row are numbered 1 to 4".
                let numbers = |s: &Stmt| {
                    let lower = lowered(s);
                    lower.iter().any(|w| among("numbered labelled labeled", w))
                        && lower.windows(2).any(|p| matches!(p, [count, noun] if text::count(count) == Some(names.len()) && kin(noun, w)))
                };
                let place = || {
                    !among(CLOSED, w)
                        && (PLACES.split_whitespace().any(|place| kin(place, w)) || stmts.iter().any(numbers))
                };
                match kind {
                    Kind::Race if among("winner winners", w) => None,
                    Kind::Row if keeps(w) => Some("V"),
                    _ if among(PEOPLE, w) && !among("who them everyone they", w) || crowd(w) && !among("who them everyone they", w) => Some("P"),
                    Kind::Row if !among("left right number numbers numerical ascending row", w) && place() => Some("S"),
                    Kind::Truth if !among(ASKING, w) && !among(REPLY, w) && !among(CLOSED, w) && (told(&stmts, stmt, w) || among("liars liar", w)) => Some("K"),
                    _ => None,
                }
            };
            let line = outline(stmt, &names, &sign);
            // "What I remember: Ana came in ..." is a clue, which the reader weighs.
            let recalled = !stmt.ask && line.contains('@') && re!(r"^what (?:i|we) (?:remember|know|recall|have been told)\b").is_match(&line);
            if !recalled && !lists(kind, &line) {
                return false;
            }
        }
        if quoted && array && !kind_asked(stmt, &|w| crowd(w)) {
            return false;
        }
        if object && !shared_out(&stmts, stmt, &crowd, &stop) {
            return false;
        }
        if quoted {
            return array || deed_asked(&stmts, stmt, &names, &|w| crowd(w));
        }
        let tie = lower.iter().any(|w| among("draw drawn drew tie tied", w));
        if !array && !object {
            return !(tie || stmt.ask && scored) || match_asked(stmt, &names);
        }
        // "Who makes it for whom?", "with a tie for first".
        if re!(r"\b(?:for|by|with|from|about|before|after|than|near|on|at) whom\b|\bwho [a-z]+ whom\b|\b(?:tie|ties|tied)\b").is_match(&said)
            || object && re!(r"\bfirst\b").is_match(&said) && !re!(r"\b(?:names?|person|people|key|keys) first\b").is_match(&said)
        {
            return false;
        }
        !re!(r"\bone (?:name|person|entry|key)\b|\b(?:named|mentioned|mention)\b").is_match(&said)
    })
}

// Whether requests name both kinds: "Which are knaves? Give a list of the
// knights", "which knaves are knights?".
fn two_kinds(stmts: &[Stmt], crowd: &dyn Fn(&str) -> bool) -> bool {
    let lowered = |stmt: &Stmt| -> Vec<String> {
        stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect()
    };
    let mut kinds: Vec<Vec<String>> = Vec::new();
    for stmt in stmts
        .iter()
        .filter(|stmt| stmt.quote.is_none() && requests(stmt))
    {
        let kind = |w: &String| {
            w.len() > 2
                && ![ASKING, REPLY, CLOSED].iter().any(|list| among(list, w))
                && !crowd(w)
                && text::count(w).is_none()
                && told(stmts, stmt, w)
        };
        let found: Vec<String> = lowered(stmt).into_iter().filter(kind).collect();
        // "Which knaves are knights?"
        if stmt.ask && found.iter().any(|a| found.iter().any(|b| !kin(a, b) && stmts.iter().any(|s| {
                s.quote.is_none() && !requests(s) && {
                    let line = lowered(s).join(" ");
                    let line = line.rsplit_once("either ").map_or(line.as_str(), |(_, rest)| rest);
                    let either: Vec<&str> = line.split(" or ").collect();
                    matches!(either.as_slice(), [one, two] if one.split(' ').any(|w| kin(w, a)) && two.split(' ').any(|w| kin(w, b)))
                }
            }))) {
                return true;
            }
        if !found.is_empty() {
            kinds.push(found);
        }
    }
    let apart = |a: &[String], b: &[String]| !a.iter().any(|x| b.iter().any(|y| kin(x, y)));
    kinds.windows(2).any(|w| matches!(w, [a, b] if apart(a, b)))
}

// Whether a question in a grid asks what each person has.
fn shared_out(
    stmts: &[Stmt],
    stmt: &Stmt,
    crowd: &dyn Fn(&str) -> bool,
    stop: &dyn Fn(&str) -> bool,
) -> bool {
    // "Which town does each pilot fly from?": the question is put in
    // the words of the puzzle, and does not end on a word that turns it.
    let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
    if lower
        .iter()
        .any(|w| among("which what who whose how where", w))
    {
        let said = lower.join(" ");
        const AUX: &str = "which what who whom whose how where when does do did is are was were has have had been each every \
                everyone everybody person people one them they belong belongs go goes get gets colour color kind sort type means \
                make makes making use uses using choose chose pick picked take takes took can tell know say says all 's ' s";
        let strange = |w: &String| {
            w.bytes().any(|b| b.is_ascii_alphanumeric())
                && ![AUX, CLOSED, ASKING].iter().any(|list| among(list, w))
                && ![REPLY, "json object value values key keys keyed mapping"]
                    .iter()
                    .any(|list| among(list, w))
                && text::count(w).is_none()
                && !crowd(w)
                && !told(stmts, stmt, w)
        };
        // The verb after "each pilot" is the story's own, not "know" or "make".
        let tail = lower
            .iter()
            .skip_while(|w| !among("each every everyone everybody", w));
        let verb = |w: &String| {
            (among(ASKING, w) || among(AUX, w) || among(CLOSED, w))
                    && !among("each every everyone everybody one of them they the these those is are was were has have had do does did get gets got go goes use uses used using to 's ' s in on at a an with for by", w)
                    && w.bytes().any(|b| b.is_ascii_alphanumeric()) && text::count(w).is_none()
                    && !told(stmts, stmt, w) && !crowd(w)
        };
        if lower
            .iter()
            .any(|w| strange(w) || w == "live" && !told(stmts, stmt, w))
            || tail.take_while(|w| !stop(w)).any(verb)
            || re!(r"\bwho (?:does|did|do|is|was|has|had) (?:each|every)\b").is_match(&said)
            || re!(
                r"\b(?:from|over|back|past|near|behind|without|against|off)(?: to)?(?: [,?.].*)?$"
            )
            .is_match(&said)
        {
            return false;
        }
    }
    true
}

// Whether a request in a puzzle of accusations asks for the doer of the
// deed the story tells of, or for a speaker by the truth of the words.
fn deed_asked(stmts: &[Stmt], stmt: &Stmt, names: &[String], crowd: &dyn Fn(&str) -> bool) -> bool {
    const SPEECH: &str =
        "he she they him them says say said names named accuses accused accuse blamed blames \
        blame spoke speaks mentions mentioned statement statements with for word according if none";
    const GENERIC: &str = "did done responsible guilty culprit thief behind";
    if stmt
        .words
        .iter()
        .any(|w| names.contains(w) || w.eq_ignore_ascii_case("names"))
    {
        return false;
    }
    let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
    let honest = re!(
        r"\b(?:who|which [a-z]+|person|one) (?:(?:is|was|who|that|has|had) )*(?:(?:told|tells|telling|spoke|speaking) the truth|lied|lying|the liar|truthful|honest)$"
    );
    let mark = |w: &String| !w.bytes().any(|b| b.is_ascii_alphanumeric()) && w != "'" && w != "'s";
    for piece in lower.split(mark) {
        let said = piece.join(" ");
        if honest.is_match(&said) {
            continue;
        }
        if re!(r"\b(?:true|truth|truthful|honest|lie|lies|lied|lying|liar|liars)\b").is_match(&said)
        {
            return false;
        }
        let asks = piece.iter().rposition(|w| among("who which whom that", w));
        let after = asks.or_else(|| piece.iter().position(|w| among("name names", w)));
        let clause = after.and_then(|at| piece.get(at + 1..)).unwrap_or_default();
        if clause.iter().any(|w| among(SPEECH, w))
            && !re!(r"\b(?:to blame|one word|a word|the word)\b").is_match(&said)
        {
            return false;
        }
        // "The parrot's name" is not the culprit's.
        let owner = piece.windows(3).any(|w| {
            matches!(w, [who, own, name] if among("'s '", own) && among("name names", name) && !crowd(who) && !among(GENERIC, who))
        });
        if owner {
            return false;
        }
        // "The name of the soup", "the name of the cook to his left".
        let of = re!(r"\bnames? of (?:the |that |one |a )*([a-z]+)(.*)$").captures(&said);
        if of.is_some_and(|caps| {
            let (whose, tail) = (text::group(&caps, 1), text::group(&caps, 2).trim());
            !(crowd(whose) || among(GENERIC, whose)) || !re!(r"^(?:(?:who|that|which|responsible|only|alone|and nothing|please|will|is|as)\b.*)?$").is_match(tail)
        }) {
            return false;
        }
        let Some(at) = asks else { continue };
        // What leads up to "who" only asks: "she has to say who ...".
        let lead = piece.get(..at).unwrap_or_default();
        let asking = |w: &String| {
            among(ASKING, w) || among(CLOSED, w) || crowd(w) || among("asked invited", w)
        };
        if lead
            .iter()
            .any(|w| among("who which whom", w) || !asking(w) && !(stmt.opens && among(PUZZLE, w)))
        {
            return false;
        }
        // The deed comes straight after "who" or "which boy", in the words
        // of the story: not "who has the cake" or "who helped to eat it".
        let deed = |w: &String| {
            !among(CLOSED, w)
                && !crowd(w)
                && text::count(w).is_none()
                && (told(stmts, stmt, w) || stmt.opens)
        };
        // "By whom was the window broken?"
        if re!(r"^by whom (?:was|were) (?:the|my|our) [a-z ]+$").is_match(&said)
            && clause.last().is_some_and(|w| told(stmts, stmt, w))
        {
            continue;
        }
        let which = piece.get(at).is_some_and(|w| w == "which");
        let mut rest = clause.iter().skip(usize::from(which)).peekable();
        let mut passive = false;
        while let Some(w) = rest.next_if(|w| among("has had is was 's it that have been", w)) {
            passive |= among("is was 's", w);
        }
        let first = rest.next();
        let blamed = clause
            .iter()
            .any(|w| among(GENERIC, w) && !among("did done", w));
        let did = first.is_some_and(|w| among("did done", w))
            && rest.peek().is_some_and(|w| among("it this that", w));
        // "Hid from the cake" is no deed done to the cake.
        let away = rest.peek().is_some_and(|next| {
            among("from to at against near behind on off out in up", next)
                && !stmt.opens
                && !stmts.iter().filter(|s| !std::ptr::eq(*s, stmt) && s.quote.is_none()).any(|s| {
                    s.words.windows(2).any(|w| {
                        matches!((w, first), ([a, b], Some(verb)) if kin(&a.to_ascii_lowercase(), verb) && b.eq_ignore_ascii_case(next))
                    })
                })
        });
        if !(did || passive && blamed || !passive && !away && first.is_some_and(deed)) {
            return false;
        }
        // All that is said of the deed must be found in one statement of the
        // story: "first", "twice" and "on Abe" would ask for something else.
        // "Who ate the three cousins?" has a doer in the place of the thing.
        if !stmt.opens
            && !(did || passive)
            && clause
                .iter()
                .skip(usize::from(which))
                .any(|w| crowd(w) || text::count(w).is_some_and(|k| k > 1))
        {
            return false;
        }
        let heavy = |w: &&String| {
            !among(
                "the a an my our your this that it 's ' had has have was is been to did done",
                w,
            )
        };
        let within = |s: &Stmt| {
            clause
                .iter()
                .skip(usize::from(which))
                .filter(heavy)
                .all(|w| s.words.iter().any(|o| kin(&o.to_ascii_lowercase(), w)))
        };
        let stated = stmts
            .iter()
            .filter(|s| !std::ptr::eq(*s, stmt) && s.quote.is_none())
            .any(within);
        let spoiled = clause
            .iter()
            .any(|w| among(CHANGES, w) || among("first last twice once again", w));
        if !(stated || passive && blamed || did && clause.len() <= 2 || stmt.opens && !spoiled) {
            return false;
        }
    }
    true
}

// Whether a request in a puzzle of two kinds asks who is of one kind,
// and for those alone: not whom they would call a liar, nor everybody.
fn kind_asked(stmt: &Stmt, crowd: &dyn Fn(&str) -> bool) -> bool {
    let lower: Vec<String> = stmt.words.iter().map(|w| w.to_ascii_lowercase()).collect();
    let said = lower.join(" ");
    let said = re!(r"\b(?:i|we) (?:would|should) like\b|\bnames? first\b|\bby means of\b")
        .replace_all(&said, " ");
    let turned = re!(
        r"\b(?:would|could|might|may|call|calls|called|like|likes|liked|become|became|met|own|first|last|both|by|if|than|other|others)\b"
    );
    let plain = re!(r"\b(?:no|any) other [a-z]+\b|\bno others?\b|\b(?:can|could|would) you\b|\bby (?:name|alphabet)\b|\bif you (?:please|can|like)\b").replace_all(&said, " ");
    let all = re!(r"\bnames? of (?:the |all |these |those |our |my )*([a-z]+)(?: (who|that|which|you|built|made))?").captures(&said);
    let everyone =
        all.is_some_and(|caps| crowd(text::group(&caps, 1)) && text::group(&caps, 2).is_empty());
    !turned.is_match(&plain) && !everyone
}

// Whether a request in a league asks how one match ended.
fn match_asked(stmt: &Stmt, names: &[String]) -> bool {
    let said: Vec<String> = stmt
        .words
        .iter()
        .map(|w| {
            if names.contains(w) {
                "@".to_string()
            } else {
                w.to_ascii_lowercase()
            }
        })
        .collect();
    let said = said.join(" ");
    // "The word draw if it was won" turns the reply round.
    let backed = re!(r"\b(?:draw|tie) (?:, )?(?:if|when|in case|should|where)\b(.*)")
        .captures(&said)
        .is_none_or(|caps| {
            re!(r"\b(?:drawn|level|tie|tied|nobody|no|neither|shared|draw|drew|equal|even|not)\b")
                .is_match(text::group(&caps, 1))
        });
    // "Can you work this out?" asks nothing of the league.
    let bears =
        re!(r"\b(?:who|which|what|whose|how|did|was|were|had|won|win|beat|lost)\b").is_match(&said);
    let reply = re!(r"^(?:can|could|would|will) you (?:please )?(?:give|send|tell|write) (?:me |us )?(?:just |only )?the (?:name|winner)\b").is_match(&said);
    let asked = stmt.ask && bears && !reply || said.matches('@').count() > 1;
    let fine = re!(
        r"\b(?:result|outcome)\b|\bwhat happened\b|\bhow (?:did|was|has|the (?:match|game))\b.*\b(?:end|ended|turn out|turned out|go|went|finish|finished|decided)\b",
        r"|\b(?:who|which (?:team|side|club|one)|(?:team|side|club) that) (?:won|beat|came out on top)\b|\bdid (?:the )?@ or (?:the )?@ win\b|\bhow many\b|\bdid (?:the )?@ (?:beat|win|lose|draw)\b"
    );
    // Every word of the question must belong to how one match ended.
    const MATCH: &str = "result outcome match matches game games meeting fixture encounter clash contest tie draw draws \
        drawn between against versus v vs won win wins beat beaten played play plays met meet meets happened happen \
        happens ended end ends finish finished turn turned out go went decided winner winning winners team side club \
        clubs teams sides name names word single only just alone or and if when in by it that this what which who how \
        was were did do does is has have had the a an of to for with on 's ' say state tell give find determine \
        deduce establish work figure report know want wants wanted need me us you your i she he they their its we can could \
        would should please then so now ok reply answer respond nobody neither no none not one many were kindly giving @ : ; , - ? . ( ) / asked \
        lose lost quoted straight question goal deducing";
    let plain = said.split(' ').all(|w| {
        among(MATCH, w) || text::count(w).is_some() || !w.bytes().any(|b| b.is_ascii_alphanumeric())
    });
    if re!(r"\bword (?:win|won|yes|no|lost|loss|true|false)\b").is_match(&said) {
        return false;
    }
    // "The result they needed" is not the one they got.
    let mine = re!(
        r"\b(?:i|we|he|she|all|what) (?:only |just |really )?(?:want|wants|wanted|need|needed)\b"
    )
    .replace_all(&said, "");
    if re!(r"\b(?:want|wants|wanted|need|needed)\b").is_match(&mine) {
        return false;
    }
    let drew = re!(
        r"\b(?:which (?:match|game)|drew (?:with|against))\b|@ and (?:the )?@ (?:want|need|had)"
    )
    .is_match(&said);
    let sign = |w: &str| among("team side club teams", w).then_some("P");
    let line = outline(stmt, names, &sign);
    let line = re!(r" giving the name of .*$")
        .replace(&line, "")
        .into_owned();
    backed && (!asked || fine.is_match(&said) && plain && !drew && ends(&line))
}
