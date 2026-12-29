//! The edges of a sentence. A condition can be hung on the end or put before
//! the subject without any mark, so both must be of a kind known here.

use super::count;
use super::jobs::WORKERS;
use super::page::{neutral, shifting, words, Page, NEUTRAL, RISKY};
use crate::harness::pattern::Regex;
use std::ops::Range;

/// Whether each piece of a sentence begins and ends in a way known here.
pub(super) fn ends_known(page: &Page, span: &Range<usize>, opening: bool) -> bool {
    let text = page.seen_in(span.clone());
    let mut from = 0;
    for piece in text.split([',', ':', ';', '(', ')', '|']) {
        let base = span.start + from;
        let heading = from == 0;
        from += piece.len() + 1;
        let (plain, scene) = outline(page, piece, base, opening);
        if heading && !begins(&plain) {
            return false;
        }
        // What a point or a bracket carries on is not at an end yet.
        let carried = text.as_bytes().get(from - 1) == Some(&b'(');
        if !carried && !closes(piece, &plain, &scene) {
            return false;
        }
    }
    true
}

/// The words of a piece with all data alike ("#"), all counts alike ("~")
/// and all nouns that the page keeps using alike ("x"). In the second list
/// a noun that sets the scene is an "n" as well: "in an old mill".
fn outline<'a>(
    page: &'a Page,
    piece: &'a str,
    base: usize,
    opening: bool,
) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut plain: Vec<&str> = Vec::new();
    let mut scene: Vec<&str> = Vec::new();
    for (at, word) in words(piece, base) {
        let named = !plain.is_empty()
            && !NEUTRAL.contains(&word)
            && page
                .original(at..at + word.len())
                .starts_with(|c: char| c.is_ascii_uppercase());
        let crossed = page.low().as_bytes().get(at) == Some(&b'#');
        let (one, two) = if crossed || named || word.bytes().any(|b| b.is_ascii_digit()) {
            ("#", "#")
        } else if word != "one" && count(word).is_some() {
            ("~", "~")
        } else if theme(page, word) || WORKERS.contains(&word) {
            ("x", "x")
        } else if opening && word.len() > 3 && scenic(word) {
            (word, "n")
        } else {
            (word, word)
        };
        if one != "#" || plain.last() != Some(&"#") {
            plain.push(one);
            scene.push(two);
        }
    }
    (plain, scene)
}

/// What a figure is counted in.
const UNIT: &str = concat!(
    r"(?:nautical )?(?:kilometres|kilometers|km|miles|metres|meters|leagues|furlongs|",
    r"minutes|hours|days|weeks|months|litres|liters|pints|gallons|kg|kilos|tonnes|gb|mb|",
    r"cm|mm|pounds|crowns|dollars|euros?|cents|pence|points|shillings)",
);

/// What is done to the things of the problem.
const VERB: &str = concat!(
    r"(?:finish|complete|do|connect|join|link|carry|hold|pack|store|cut|load|ship|move|",
    r"perform|pay|reach|make|fit|record|cover|fill|empty|use|get)",
);

/// A pattern for a text that is one of these phrases as a whole. "x" is a
/// noun of the problem, "n" one of the scene, "#" data and "~" a count.
fn any_of(phrases: &[&str]) -> String {
    let all = phrases
        .join("|")
        .replace("<unit>", UNIT)
        .replace("<verb>", VERB);
    format!("^(?:{all})$")
}

fn joins(word: &str) -> bool {
    re!([
        concat!(
            r"^(?:in|on|at|to|for|by|from|with|without|after|before|until|as|than|of|into|onto|through",
            r"|within|over|once|save|minus|plus|given|not|but|and|or|less|bar|up|down|off|out|between",
            r"|along|about|around|if|when|while|per|via|under|against|above|across|beneath|beyond|despite",
            r"|towards?|round|amid|upon)$",
        ),
    ])
    .is_match(word)
}

/// Whether nothing strange stands before the subject. "In reverse the tasks
/// are" turns round what follows.
fn begins(plain: &[&str]) -> bool {
    let links = ["and", "or", "so", "then", "please", "ok", "but", "also"];
    let skip = plain.iter().take_while(|word| links.contains(word)).count();
    let plain = plain.get(skip..).unwrap_or(&[]);
    // A phrase that is a whole by itself cannot open a sentence without a
    // comma: "the wrong way round roads have closed".
    let apart = re!([concat!(
        r"^(?:give or take|(?:the|one|~|all|some|this|every|no) (?:[a-z]+ )?(?:way (?:round|about|up)",
        r"|at (?:a time|once)|being [a-z]+|asked|short|ahead|or (?:less|more|so|fewer|two))) [a-z~#]+",
        r" [a-z~#]",
    ),]);
    let leads = re!([
        concat!(
            r"^in (?:(?:one|a|each|every|any)(?: single)? (?:x|move|step|turn|go|operation|certain|cave",
            r"|bakery|board|computer|park|town|shop|laboratory|workshop)|#|days|minutes|hours|weeks|which",
            r"|how (?:many|few)|(?:my|our|a certain) |the (?:x|table|list|game)|order the|total)",
        ),
        concat!(
            r"^on (?:an? (?:certain|square|map|grid|board|x|island)|the (?:island|ground|squares|x|map",
            r"|grid|road)|squared|#)",
        ),
        r"^at (?:(?:each|every|any) |market he|# |a sawmill)",
        r"^(?:for|of) (?:each|every|its|technical|the (?:following|precedence|x)|these|those|#)",
        r"^from (?:#|x|each|every|to)|^between (?:~|some|the|#)|^by how many|^after (?:how many|#)",
        r"^before (?:a x can|#|x #)|^given|^if (?:each of|i use|the #|# |a x|necessary|x)",
        r"^with (?:the #|all x|an? |every |which|#|~|no )|^to (?:[a-z]+ (?:an?|the|#|~)|be) ",
        r"^when (?:an?|the|all) x|^while the|^once (?:an? x|started|begun)|^as many",
    ]);
    // One word before an article is an order: "count the routes".
    let orders = re!([concat!(
        r"^(?:the|an?|one|it|there|this|these|those|each|every|any|no|some|please|below|near|beside",
        r"|step|my|our|its|i|we|you|he|she|they|calculate|choose|compute|connect|consider|count",
        r"|determine|find|give|list|load|open|output|pack|pay|pick|picture|imagine|suppose|present",
        r"|report|return|select|send|state|say|tell|throw|tip|use|write|building|moving|preparing",
        r"|putting|sawing|refitting|fitting|fill|filling|empty|emptying|pour|pouring|make|making|take",
        r"|is|are|was|does|do|did|can|could|will|would|should|what|what's|who|which|here's|here",
        r"|there's|where|how|exactly|name|draw|plan|get|cut|store|drive|run|solve|work|reply|answer",
        r"|respond|just|only|all|both|both of|let|connecting|has|have|ignore|today|x|#|~|and|or|so",
        r"|then|that|since|because|[a-z]+ing) (?:the|an?|each|every|any|all|you|i|we|there|~|#|what",
        r"|what's|how|which|if|find|reply|answer|give|it|its|this|these|those|no|he|she|they|my|our",
        r"|your|some) ",
    ),]);
    let subject = re!([concat!(
        r"^[a-z']+ (?:the|an?|each|every|any|all|you|i|we|there|~|#|what|what's|how|which|if|find",
        r"|reply|answer|give|it|its|this|these|those|no|he|she|they|my|our|your|some) ",
    ),]);
    let whole = plain.join(" ");
    if apart.is_match(&whole) {
        return false;
    }
    if plain.first().is_some_and(|first| joins(first)) {
        return plain.len() < 2 || leads.is_match(&whole) && asks_plainly(plain);
    }
    (!subject.is_match(&whole) || orders.is_match(&whole)) && opens(plain) && asks_plainly(plain)
}

/// Words that say how or when, and so stand before no verb of their own.
fn adverbs() -> &'static Regex {
    re!([concat!(
        r"^(?:[a-z]+(?:wards?|ly)|afterwards?|tomorrow|yesterday|tonight|now|soon|later|together|alone",
        r"|apart|too|again|always|sometimes|often|perhaps|maybe|besides|first|last|next|twice|thrice",
        r"|once|instead|otherwise|likewise|nowadays|not|more|fewer|less|back|half|so|well|short|long",
        r"|upside)$",
    ),])
}

const VERBS: &[&str] = &[
    "is", "are", "was", "were", "has", "have", "had", "do", "does", "did", "can", "can't", "could",
    "cannot", "may", "must", "will", "would", "should", "needs", "takes",
];

/// What goes with "up", "down" or "out": "tip out", "it is poured down".
fn carries(word: &str) -> bool {
    re!([
        concat!(
            r"^(?:hand|handed|hands|is|are|anything|tip|tips|tipped|throw|throws|thrown|pour|pours|poured",
            r"|empty|empties|emptied|fill|fills|filled|help|work|working|move|moves|moved|moving|go|goes",
            r"|going|step|steps|stepping|left|entirely|ruled|taken|carried|carry|set|laid|cut|give|given",
            r"|pick|picks|make|makes|all|it|them|one|unit|block|square|x|#|~|right|across|or|and|start",
            r"|starts|run|over|get|gets|back|break|breaks|broken|tie|add|adds|divided|split|closed|shut",
            r"|washed|use|used|settle|settled)$",
        ),
    ]).is_match(word)
}

/// Whether a sentence begins with its subject or an order. "Or fewer the
/// jobs take" and "every other day eight huts are" put two side by side.
fn opens(plain: &[&str]) -> bool {
    let Some(first) = plain.first() else {
        return true;
    };
    if adverbs().is_match(first) && !matches!(*first, "exactly" | "initially" | "first") {
        return false;
    }
    let starts = re!([concat!(
        r"^(?:the|an?|one|either|neither|both|all|any|each|every|some|no|this|these|those|my|our|its",
        r"|their|i|we|you|he|she|it|they|there|[a-z]+'(?:s|m|ve|re)|[a-z]+ing|what|how|which|who|here",
        r"|below|beside|near|if|x|#|~)$",
    ),]);
    let particle = matches!(
        plain.get(1),
        Some(&("up" | "down" | "out" | "over" | "off" | "back" | "round"))
    );
    if !starts.is_match(first) && particle && !carries(first) {
        return false;
    }
    // Up to the verb, a second subject needs a word that leads to it.
    let second = re!(
        r"^(?:the|an?|each|every|you|they|we|i|he|she|it|there|this|these|no|~|find|determine|calculate|compute|state)$"
    );
    let leading = re!([concat!(
        r"^(?:the|an?|each|every|all|both|either|~|#|x|[a-z]+ing|[a-z]{3,}s|[a-z]{4,}est|split|broke",
        r"|[a-z]+'(?:s|m|ve|re)|and|or|that|which|who|if|because|where|also|such|among|direct",
        r"|following|turn|move|step|minimum|beside|near|below|join|link|got|run|want|connect|store",
        r"|make|form|accept|build|share|stand|work|give|choose|cover|cross|complete|use|stage|start",
        r"|count|take|need|hold|sell|employ|serve|rate|keep|enter|visit|leave|know|find|determine",
        r"|calculate|compute|state|see|show|list|let|me|only|just|exactly)$",
    ),]);
    let idle = re!([concat!(
        r"^(?:being|well|day|time|way|round|block|asked|days|times|rounds|costs|friends|hours|weeks",
        r"|minutes|others|odds)$",
    ),]);
    let person = re!(r"^(?:you|they|we|i|he|she|there)$");
    let linking = re!(r"^(?:and|or|but|if|when|while|as|than|before|after|until|once|given)$");
    let mut before = *first;
    let mut earlier = "";
    // "One job at a time each" has nothing after its last word.
    let body = plain.get(1..plain.len().saturating_sub(1)).unwrap_or(&[]);
    // What follows an order's verb is its object: "find the least number".
    let ordered = usize::from(!starts.is_match(first));
    if *first == "because" {
        return true;
    }
    for (at, &word) in body.iter().enumerate() {
        if VERBS.contains(&word)
            || VERBS.contains(&before)
            || matches!(before, "what" | "how" | "which")
        {
            return true;
        }
        let owned = matches!(
            before,
            "these" | "those" | "her" | "his" | "its" | "my" | "our" | "their"
        );
        let led = if person.is_match(word) && joins(before) {
            linking.is_match(before)
        } else {
            owned
                || joins(before)
                || leading.is_match(before) && (ordered == 1 || !idle.is_match(before))
        };
        // "Every other day cables ..." has a day and then a new subject.
        let timed = matches!(
            before,
            "day" | "time" | "way" | "week" | "hour" | "round" | "asked"
        ) && matches!(
            earlier,
            "other" | "this" | "that" | "wrong" | "right" | "same" | "questions" | "half"
        );
        if at >= ordered && second.is_match(word) && !led || timed && !joins(word) {
            return false;
        }
        if !matches!(word, "only" | "just" | "exactly") {
            earlier = before;
            before = word;
        }
    }
    true
}

/// Whether what stands before "what" or "how many" leads to it: not so in
/// "give or take one what is the least number".
fn asks_plainly(plain: &[&str]) -> bool {
    let asks = |word: &&str| matches!(*word, "what" | "what's" | "how" | "which");
    let Some(at) = plain.iter().position(asks) else {
        return true;
    };
    let before = plain.get(..at).unwrap_or(&[]);
    let lead = re!([concat!(
        r"^(?:in|by|after|at|to|of|for|from|and|or|so|then|me|us|is|find|count|determine|calculate",
        r"|compute|state|say|tell|know|given|decide|choose|see|work out|on|with|x|#|the|,)$",
    ),]);
    before.iter().any(|word| VERBS.contains(word))
        || match before {
            [] => true,
            [.., "work" | "figure" | "find", "out"] => true,
            [.., "so" | "and" | "or", "on"] => false,
            [.., "no", "matter"] => true,
            // "In how many ways" begins its question.
            [front @ .., "in" | "by" | "after" | "at" | "to" | "of" | "for" | "from" | "on" | "with"] => {
                plain.get(at) == Some(&"which") || front.iter().all(|word| lead.is_match(word))
            }
            [.., last] => lead.is_match(last),
        }
}

/// Whether the words after the last preposition are of a kind known here:
/// not so in "how soon can all be done with one hand tied".
fn closes(piece: &str, plain: &[&str], scene: &[&str]) -> bool {
    // A last word that only looks like a preposition: "no change is given".
    let closed = re!([concat!(
        r"(?:\b(?:most|only|counted|exactly) once|\b(?:is|are|be|being|never) given|\bto begin with",
        r"|\bis one of|\bgoing in|\bdepends on|\bcome after|\bat a time and|^\s*(?:and )?(?:given|with",
        r"|from|each of))\W*$",
    ),]);
    if closed.is_match(piece) {
        return true;
    }
    // "One job at a time" is how work goes; "seven jobs one at a time" is new.
    let single = re!(r"\bone at a time\W*$");
    let bound = re!(r"\b(?:only|than|on|just|does|do|handles|exactly|most) one at a time\W*$");
    if single.is_match(piece) && !bound.is_match(piece) {
        return false;
    }
    let forms = re!(&any_of(&[
        r"across (?:x|#)",
        r"beyond its stated time",
        concat!(
            r"(?:in|on|at|to|for|by|from|with|after|before|until|of|into|onto|through|over|",
            r"between|along|when|if|and|or|via|down|as|than|within|up|out|per|off|around|given|",
            r"given that|but|while) (?:(?:the|an?|any|each|every|all|either|both|these|those|its|",
            r"their|this|your|of) )*[#~x]+(?:[ ,]+(?:and |or |of |the |x's )?[#~x]+)*(?: (?:is|",
            r"are|can be|must be|be|have been|has been)(?: #| ~| x| closed| blocked| shut|",
            r" finished| complete| completed| ready| full| empty| connected| packed| edited|",
            r" painted| used| included| removed| involved)?| (?:holds|contains) exactly #|",
            r" contains the #| cannot be used| can finish x| can take| closed| removed| included|",
            r" needed| required| used| possible| each| exactly| below)?",
        ),
        concat!(
            r"(?:in|on|of|to|for|by|into|between|through|at|with|over|from|onto) (?:at most |",
            r"exactly |just |only )?[#~]+ ?(?:way |n|<unit>)?(?: ?n| ?x)?(?: (?:each|long|wide|",
            r"empty|is|are))?",
        ),
        concat!(
            r"(?:in|on|of|to|by|from|for|at) (?:an? (?:old |single |board )?n(?: n)?(?: [nx])?|the",
            r" n(?: x)?)",
        ),
        concat!(
            r"(?:to|and) <verb>(?: exactly)?(?: (?:all|every|the|both|these|each|any|this|that|",
            r"an?|whole|of|~|#|x))* [#~x]+(?: (?:done|finished|connected|together|completely|",
            r"possible|here))?",
        ),
        concat!(
            r"after (?:which (?:the |all |either |one |some |# )*[x~]+ (?:holds|contains|can be)",
            r" (?:exactly )?(?:#|finished|done)|it(?: here)?|the start|each pair|others have been",
            r" finished)",
        ),
        concat!(
            r"(?:along|between|by|on|with|in|of|through) (?:only )?(?:the|these|this|those)?(?:",
            r" following| ~ way| ~| possible)*(?: (?:n|x|pairs|routes?|roads?|table|lengths|",
            r"precedence rules|lines))+(?: below| x)?",
        ),
        r"along (?:it|each|certain x|grid x)",
        r"and some [a-z]+ x",
        r"and there is no change",
        r"and (?:the following undirected x|what each would x x|have listed ~ x|some n x)",
        concat!(
            r"and (?:no more|not more|no others?|nothing else|no change|gives no(?:thing back|",
            r" change)|no change is (?:returned|given)|(?:both |are |start )?(?:initially )?empty|",
            r"have no mark(?:s inside|ings)|neither has any markings|without any marks|an?",
            r" (?:garden |water )?(?:tap|well|river|hose|sink)|there is (?:a tap|#)|stands beside",
            r" a well|cannot be (?:crossed|visited|used)|out of use|it makes no difference who",
            r" does what|items cannot be split|a x cannot be divided|(?:any|either) x can do any",
            r" x|x (?:may overlap|are plentiful)|activities may overlap|never (?:#|a decrease))",
        ),
        concat!(
            r"and (?:(?:must|x) be (?:built|used|included|laid)(?: whatever else is chosen)?|",
            r"(?:their |its |an? )?(?:values?|hours|costs?|weights?|lengths|prices|durations|",
            r"prerequisites|usefulness|importance|expected)(?: points| x)?|its immediate",
            r" predecessors|must (?:reach|pay|be fed exactly) (?:the x )?#(?: x)?|# are walls|a #",
            r" one|the (?:~|other|x) (?:has )?#|an empty # x|how many x x # can x longer|only ~ x|",
            r"x ~ identical x|we x do ~ x|what must be (?:done first|complete beforehand)|each can",
            r" be (?:walked|used|n|hiked) (?:both|n) (?:ways|n)|by how many (?:days|weeks|x)",
            r" (?:could )?x # (?:x|could be extended|could be delayed)|with x # removed|a drain",
            r" (?:x|takes) it away|links all ~ x|the longest that # could x|i)",
        ),
        concat!(
            r"(?:and|or) (?:~ |one x |one (?:step|block|stop) )?(?:(?:the )?(?:east|north|up|",
            r"right|upwards?|rightwards?|below|upward)|x y)(?: #)?(?: by one)?(?: x)?",
        ),
        r"as one",
        concat!(
            r"as (?:possible|follows|well|a whole(?: took longer)?|you (?:like|(?:could )?want)|",
            r"useful|needed|necessary|(?:i|she|he) can|(?:much as )?is useful|it can be|a step|one",
            r" (?:x|step|move)|a single (?:x|move)|anyone could want|(?:the|these) rules allow|a",
            r" separate entry|a grid)",
        ),
        concat!(
            r"(?:at|on|in) the (?:pass|quay|market|shop|station|bank|dock|platform|jetty|shelf|",
            r"floor|shore|park|yard|warehouse)",
        ),
        r"at most can x # x",
        concat!(
            r"at (?:all|most|least|a time(?: each)?|the same time(?: there is no limit)?|(?:the )",
            r"?(?:very )?(?:least|most|minimum|earliest|latest)|best|home|minimum total x|which",
            r" (?:all )?(?:the )?x(?: can be connected)?|once(?: as these rules allow)?|minimum",
            r" are all x ready)",
        ),
        concat!(
            r"at (?:the (?:start|tap|pump|well|sink|spring|beginning|end|market)|(?:or below )",
            r"?#(?: x)?(?: each)?|(?:most|least|exactly) #(?: [a-z]+)?(?: each)?|(?:stop|grid",
            r" point|x) #)",
        ),
        concat!(
            r"before (?:it are finished|it can begin|it|its prerequisites are complete|that(?:",
            r" minimum gets pushed back)?|(?:all )?(?:the )?x (?:is |are )?(?:ready|done|finished|",
            r"begin)|a x can start|others begin|certain others are finished)",
        ),
        r"between ~ [a-z]+s(?: [a-z]+s)?",
        r"between ~ [a-z]+ there are (?:x|only) the following [a-z]+ x",
        r"between (?:~ )?(?:[nx]|farms|buildings|boats)(?: [nx])?",
        concat!(
            r"between (?:them|~ x|some x there is a road|~ [nx] there are (?:x|only) the following",
            r" [nx] x)",
        ),
        r"by [a-z]+ (?:cables|lines|walks|roads|tracks|paths|pipes|wires|x)",
        r"by one",
        r"by n n n",
        concat!(
            r"by (?:sea|side|itself could x|how many (?:x|days|weeks|hours) (?:could |can )?x #(?:",
            r" could be extended| x)?|itself|(?:covered |power )?(?:cables?|pipes?|roads?|tracks?|",
            r"trails?|bridges?|tunnels?|wires?|fibres?|x)(?: so that every x can reach every",
            r" other)?)",
        ),
        concat!(
            r"(?:down|into|onto|out into|out onto|on|off|over) (?:the )?(?:drain|sink|ground|",
            r"table|tap|river|yard|grass|waste|way|blocked x|limit|x limit|weight limit|tracks",
            r" that remain|x that remain)",
        ),
        r"(?:down )?into ~ (?:n|x|steps|activities)",
        r"for a # x [a-z]+",
        r"for carrying it",
        r"for (?:[a-z]+ )?repairs",
        concat!(
            r"for (?:it|them|water|you|repairs|resurfacing|this|how (?:useful it is|much she wants",
            r" it)|usefulness|each|its whole length|which the total value is greatest|which the x",
            r" can achieve its aim|the (?:item exactly|# x is # signed|precedence table below|run",
            r" #|n move|n x|(?:x|n) move|~ blocks|whole [a-z]+)|a (?:# x |long |n )?n)",
        ),
        r"from (?:every|any) other",
        r"from earlier x",
        concat!(
            r"from (?:the (?:tap|sink|hose|well|river|pump|start|spring|stream|moment work starts)",
            r"|work|stock|start to finish|when we start|above|a single (?:x|trip)|x that are all #",
            r" x long|stock x that are each # x long)",
        ),
        r"given in #",
        r"given in <unit>",
        r"given (?:to one x|for each|below|back|that road # is closed|~ empty|~ x weighing #)",
        concat!(
            r"if (?:need be|necessary|needed|nothing else x|it is closed|the needed x are",
            r" finished|(?:the )?(?:# )?(?:road|path|track|x)(?: #)? (?:is (?:closed|blocked|shut|",
            r"x)|cannot be used)|only (?:~ )?x (?:x )?(?:are available|is (?:x|late))|i use a x",
            r" value ~ (?:x|times))",
        ),
        r"in a [a-z]+ are # x wide",
        r"in an? n takes x worth #",
        r"in (?:~ (?:steps|parts|n)|x that the boat can x|x miles|km # x|brackets|between|#)",
        r"in an? n(?: n)? (?:are|x n) #(?: x wide)?",
        r"in our n(?: n)? ~ x",
        r"in (?:whole |(?:tens|hundreds|thousands) of )?<unit>(?: (?:is|are|each|today))?(?: #)?",
        r"in how (?:many|few) <unit>",
        concat!(
            r"(?:in|of|on|to|into|by) (?:exactly )?(?:one|a single) (?:n|x|piece|move|way|network)",
            r"(?: x| n)*(?: can be (?:built|finished|completed))?",
        ),
        concat!(
            r"in (?:total|all|full|parallel|part|use|any (?:case|event)|every case|advance|either",
            r" direction|~ directions|both directions|one (?:unbroken )?piece|every (?:x|move)|it|",
            r"x|y|progress together|progress at the same time|hand together|the table|the yard|the",
            r" river|unlimited supply|one time|the same time|the way|the middle)",
        ),
        concat!(
            r"in (?:which (?:all |the |whole |~ |[a-z]+ )*(?:x|set) can be (?:built|finished|",
            r"completed|done|packed|edited|ready)|which the whole [a-z]+ can be (?:built|finished|",
            r"completed|done|edited)|how many (?:different |distinct )?ways can (?:i|it|the (?:n|",
            r"x|trip)) (?:do the (?:x|walk)|complete its (?:x|walk)|reach #|make the (?:x|journey)",
            r"|be made|get there)|how few (?:steps|x|hours|days|weeks) can (?:she do it|all the x",
            r" be (?:x|painted|done|finished)|~ x finish all ~ x)|the (?:lowest|highest|greatest|",
            r"smallest|least) total x|x that (?:can be packed|the x can x|each take exactly # x)|",
            r"(?:the )?x (?:y )?(?:x|direction)|(?:the )?(?:values|circulation are worth|x are|# x",
            r" is exactly|n are) #|one x exactly #|until (?:those|they) are done|# (?:pieces|x",
            r" lengths))",
        ),
        r"into (?:one|a single) [a-z]+ (?:network|system)",
        r"into (?:one|a single) n n",
        r"into is full",
        concat!(
            r"not (?:be (?:entered|visited|split(?: across x)?)|exist|shown|given|exceeded|exceed",
            r" (?:#|(?:the |its |their )?(?:x|limit|capacity|weight limit))(?: x)?|count|done|",
            r"loaded|more|work|return change|give change|get money back|need more days|use that x|",
            r"x|listed have no direct road)",
        ),
        r"of admissible (?:walks|paths|routes)",
        r"of the plan",
        concat!(
            r"of (?:the network|a network|steps|paths|routes|ways|moves|other (?:n|farms)|weeks",
            r" the x can x|an existing agreement|pipe #|~ (?:n|x|items|activities|steps))",
        ),
        r"of n",
        r"of <unit>",
        r"(?:of|for) [a-z]+ing (?:all|every|the|a|~| )*x(?: completely)?",
        r"(?:of|for) others?(?: x| n)?",
        concat!(
            r"of (?:them|us|it are|its (?:x|prerequisites are done)|these|the following|the way",
            r" the work fits together ?#?|work|water|coins|money|cable|recording|freight|spare",
            r" capacity|overrun|value|use|each(?: x| track| cable)?|each (?:is available|may be",
            r" used)|an item|(?:these|those) is one move|the (?:shortest|cheapest|critical)",
            r" (?:route|way|path|x)(?: #)?(?: now)?|(?:the )?possible paths|the x x # now|a",
            r" minimum (?:spanning )?(?:tree|x x?)|a set of x|a network joining all the x|which",
            r" has any markings|them does which|the x (?:alone|may be used)|them are (?:closed|",
            r"blocked)|move are permitted|x are allowed|x can do any x|x helping|x cost|x time|",
            r"steps she x|her ~ x|(?:x|~)(?: (?:she|he|i|you) (?:needs?|must buy|can use|can",
            r" carry))(?: needed)?)",
        ),
        concat!(
            r"of (?:x|containers|these x) that (?:will (?:do(?: it)?|be needed)|x be used|",
            r"(?:makes?|gives?|pays?|holds?|links?|ties|can (?:hold|x)|will take|connects)(?:",
            r" exactly| only| up| for)?(?: (?:all|the|this|its|these|an?|one|every|both|[a-z]+'s))",
            r"*(?: [#~xn]+| price)+(?: exactly)?)",
        ),
        concat!(
            r"of x (?:totalling|connecting)(?: exactly| only| up| for)?(?: (?:all|the|this|its|",
            r"these|an?|one|every|both|[a-z]+'s))*(?: [#~xn]+| price)+(?: exactly)?",
        ),
        concat!(
            r"of (?:x|moves|steps) needed(?: so that (?:the |one )?(?:# )?[x~] (?:contains|holds)",
            r" (?:exactly )?#)?",
        ),
        r"of different (?:routes?|paths?|ways?|x)(?: it can take)?",
        r"of (?:items|x) has the highest total value",
        concat!(
            r"of (?:# (?:are minted|await shipment|x must be settled exactly|x lengths the x x",
            r" buy)|(?:value|sizes|lengths|denominations|capacity|n|cable weigh) # ?x?(?: each)?|",
            r"length # x are available|(?:n|#) (?:the (?:only |x )?x |issues (?:only |x )?x |mints",
            r" (?:only |x )?x |x x )?(?:are )?worth #)",
        ),
        concat!(
            r"on (?:it|them|either|offer(?: are)?|order are|time|its own|the go|at once|in order|",
            r"the exact price|(?:is|are|have been|it x have been) (?:complete|finished|completed)|",
            r"which it x have been finished|the way|the ground are|the (?:first|~) day|others",
            r" being ready|together|nothing may start straight away|a certain day ~ x x be done|",
            r"an? (?:square )?(?:grid|board)|~ grid|one flight|one x side)",
        ),
        concat!(
            r"once (?:begun|a x is begun|it has been started|(?:it's|it is) started|the # (?:x|",
            r"track) is closed)",
        ),
        r"onto [a-z]+s",
        r"onto n",
        r"onto (?:it|them)",
        r"on(?:to)? (?:n|x|memory x) that (?:each )?hold(?: exactly)? # ?(?:x|minutes)?(?: each)?",
        concat!(
            r"or (?:nothing|not at all|not (?:done|loaded)|stays home|left behind|refused|",
            r"interrupted|below #|indirectly|can take no more|up by one|make one x empty|",
            r"(?:through|via) intermediate x|the (?:second|other) can take no more)",
        ),
        concat!(
            r"or (?:the )?(?:other|second|first|last|one|x|~|destination|receiving x|pouring (?:x|",
            r"can)|one being poured|one you pour into)(?: (?:x|one))?(?: (?:is|are))? (?:full|",
            r"empty)(?: are each one (?:x|step)| whichever (?:comes|happens) (?:~|first))?",
        ),
        r"or the ~ can take no more",
        concat!(
            r"out (?:entirely|simultaneously|completely|exactly #|take|~ n x|of service|as a grid|",
            r"at the same time|or the second is full|and can no longer be used)",
        ),
        r"over (?:~ way x|several x|once it's started)",
        r"over",
        r"than (?:the limit|these|one(?: [a-z]+)?|(?:planned|stated) could (?:x|step) # (?:x|run))",
        concat!(
            r"through (?:them|those|it|the network|intermediate [a-z]+|other x is fine|~ x is",
            r" fine|take #)",
        ),
        r"to put (?:x|cables?|pipes?) (?:x )?here",
        r"to finish the whole [a-z]+",
        r"(?:to|and|and still|out) <verb> (?:up )?(?:all )?(?:exactly )?(?:#|~ x|~ lengths)",
        r"(?:to|with to) (?:go|measure|contain) (?:exactly )?#",
        concat!(
            r"to (?:do|these precedence rules|all the others using the x|build the # x|move ~ [nx]",
            r" weighing #|(?:finish|complete) the whole [nx]|(?:fill|use) (?:every|the fewest)",
            r" (?:order|x)(?: possible)?)",
        ),
        r"to pay a n n exactly # n",
        r"to all n",
        r"(?:to|for|of|than|over|within|and|or|with|up to) # <unit>(?: (?:each|long|only))?",
        concat!(
            r"(?:to|into|through|via|or through|or via|over|or over|on) (?:(?:any|every|each|the|",
            r"all the) others?|another|others?)(?: one| x| n)?(?: where necessary| somehow| if",
            r" necessary)?",
        ),
        concat!(
            r"to (?:the (?:brim|top|end(?: ~)?|corner|right|left|last x|destination)|begin with|",
            r"start with|finish(?: x| ~)?|end|that|it|them|her|him|y|pay|wait(?: ~)?|walk|know|",
            r"travel(?: #)?|reach (?:the x )?#|insert|board|dispatch|prepare|bring|archive|",
            r"communicate|pieces|flooding|unchanged|its stated time|exactly one x|end ~|discs|",
            r"maximise the total value|(?:get|collect) the (?:highest|most|greatest)(?: total)? x|",
            r"get everything done|make the following x|complete everything|complete all the",
            r" activities|record them all|x|a (?:well|pump|tap)|every ~ one)",
        ),
        r"to (?:x|n) (?:an? n|the # (?:x|n|track)|the exact sum|n x here)",
        concat!(
            r"to be (?:included|installed|interconnected|networked|painted|built|laid|used|paid|",
            r"baked|paid exactly|shipped weigh #|among those opened)",
        ),
        concat!(
            r"to know (?:the earliest we can have everything finished|how long the x (?:x |ride )",
            r"?# is)",
        ),
        concat!(
            r"until (?:it is (?:done|finished|full)|further notice|everything is done|full|",
            r"(?:others have been completed|those are done))",
        ),
        r"up to # (?:x|minutes)(?: each)?",
        concat!(
            r"up (?:by x|a (?:n )?x|another|at (?:the well|every step|a time)|from the tap|in",
            r" either x|on the following routes only|our ~ x #)",
        ),
        r"(?:up|out|over|down|off)",
        concat!(
            r"when (?:full|packed|we start|all its prerequisites are finished|other x are",
            r" finished|(?:all|every) (?:x|road|n) (?:is|are) (?:open|available)|a x x a x|the #",
            r" (?:road|x) is closed)",
        ),
        r"with the (?:minutes|hours|days|weeks) each will take",
        r"with to maximise the total value",
        r"with cable so that every office can reach every other",
        concat!(
            r"with (?:unlimited water|water|the (?:fewest|minimum|least) x(?: possible)?|a tap|the",
            r" end date staying (?:put|x)|the real (?:figures|numbers)|the x each will take|which",
            r" this can be done|integer coordinates|the greatest total value that the x can carry|",
            r"no (?:change|breaks|(?:measuring )?(?:markings|marks))|any markings|cable|pipes|",
            r"durations|(?:their )?(?:weights|values)(?: #)?|both x empty|every (?:x|n|path|road|",
            r"track|trail) (?:x|open)|all x running|every other x|(?:cable |pipe )?so that every",
            r" (?:x|n) can reach every (?:~|other(?: x)?))",
        ),
        concat!(
            r"within (?:(?:the|its|that|a|x|weight|limit|what|can lift|[a-z]+'s| )+|one x|what the",
            r" x can x)",
        ),
        concat!(
            r"without (?:interruption|joins|(?:any )?limit|(?:expecting |receiving )?change|(?:any",
            r" )?(?:marks|markings)(?: are provided)?|preemption|restriction|stopping|(?:a )",
            r"?(?:stop|pause|breaks?)|such a condition can start immediately|exceeding (?:the|its|",
            r"that|x|limit|weight|capacity|rating|[a-z]+'s| )*|(?:changing|extending|delaying|",
            r"lengthening|prolonging|moving)(?: (?:that|the|whole|shortest|minimum|total|launch|",
            r"date|finish|time|duration|project|job|x))*|(?:making|the) (?:that|the|x|least|",
            r"number|whole|project|job|finish|refit|total|time|taking| )*(?:any )?(?:later|longer|",
            r"bigger))",
        ),
    ]));
    // Words a sentence ends on when no preposition is near.
    let ends = re!([concat!(
        r"^(?:a|only|normally|allowed|amount|are|available|avoided|away|below|bidirectional|blocked",
        r"|both|built|candidates|capacity|carried|carry|cells|change|closed|complete|completely",
        r"|compulsory|connected|connections|constraints?|costs?|crawl|credits|crew|data|days",
        r"|denominations|dependencies|dismantled|distance|divided|do|dollars|done|dug|durations?|east",
        r"|edges|emptied|empty|entirely|equipment|euros|exist|facts|finish|finished|first|fits|florins",
        r"|follow|freely|fully|game|get|goal|graph|grid|happens|hours|identical|important|included",
        r"|indivisible|interchangeable|interrupted|is|it|items?|itself|km|laid|lengths?|limits?|list",
        r"|long|mandatory|markings|minimum|minted|minutes|moves?|much|need|needed|network|nodes|none",
        r"|north|numbers?|objective|obligatory|obtained|offered|one|operations|options|ordering",
        r"|others?|overlap|pack|paid|pass|paths|permitted|pick|pieces|plan|points|possible|precedence",
        r"|preemptive|prerequisites|price|problem|puzzle|questions?|relaid|required|respected|here",
        r"|exactly|right|route|path|walk|trip|roads?|routes|rules?|scales?|schedule|scheduling|setup",
        r"|shipment|shown|shut|silver|source|spend|split|start|steps?|stream|sum|supply|take|taken",
        r"|taps?|target|tasks?|that|them|there|thick|this|time|times|today|totals?|unchanged|up",
        r"|upwards|use|used|values?|vertices|waiting|walls?|way|ways|weeks?|weights?|what|wide",
        r"|undirected|mb|gb|kg|litres|points|promised|predecessors|names|crowns|pounds|river|pump|hose",
        r"|sink|money|visit|enter|order|hand|parallel)$",
    ),]);
    // Of two prepositions side by side the first opens the phrase.
    let mut start = None;
    let mut before = false;
    for (at, word) in plain.iter().enumerate() {
        let joint = joins(word);
        if joint && !before {
            start = Some(at);
        }
        before = joint;
    }
    if let Some(start) = start {
        // "Upside down" at the end says how all before it is meant.
        let particle = matches!(
            plain.get(start..),
            Some(["up" | "down" | "out" | "over" | "off"])
        );
        let bearer = start.checked_sub(1).and_then(|at| plain.get(at));
        if particle && bearer.is_some_and(|word| !carries(word)) {
            return false;
        }
        return [plain, scene]
            .iter()
            .any(|all| forms.is_match(&all.get(start..).unwrap_or(&[]).join(" ")));
    }
    let Some(last) = plain.last() else {
        return true;
    };
    // "The key" may be any thing, but "12 backwards" is no unit.
    let thing = match plain.iter().rev().nth(1) {
        Some(&("a" | "an" | "the")) => true,
        Some(&("~" | "#")) => last.ends_with('s') && !adverbs().is_match(last),
        _ => false,
    };
    matches!(*last, "#" | "~" | "x")
        || ends.is_match(last)
        || thing && !shifting().is_match(last) && !RISKY.contains(last)
}

/// A word that may name the place or the thing the story is about. It must
/// not say when, how or how much.
fn scenic(word: &str) -> bool {
    let turns = re!([concat!(
        r"^(?:sides?|ends?|orders?|ways?|times?|hands?|(?:week|day|hour|minute|month|year|second)s?",
        r"|reverse|halves|rest|others?|discount|random|vain|secret|error|whole|single|same|once|each",
        r"|every|this|that|these|those|them|both|either|only|following|exactly|most|least|there|have",
        r"|take|takes|worth|with|must|cannot|can)$",
    ),]);
    word.bytes().all(|b| b.is_ascii_lowercase())
        && !word.ends_with("ed")
        && !turns.is_match(word)
        && !adverbs().is_match(word)
        && !RISKY.contains(&word)
        && !shifting().is_match(word)
}

/// A noun or verb of the problem itself: it is used again, and is none of
/// the small words that turn a meaning.
pub(super) fn theme(page: &Page, word: &str) -> bool {
    // "From the other side", "in reverse order", "by the end of the week".
    let turns = re!([concat!(
        r"^(?:sides?|ends?|orders?|ways?|times?|hands?|weeks?|days?|hours?|minutes?|years?|reverse",
        r"|halves|rest|others?|comes?|nows?)$",
    ),]);
    !word.ends_with("ed")
        && !turns.is_match(word)
        && !RISKY.contains(&word)
        && !NEUTRAL.contains(&word)
        && !shifting().is_match(word)
        && neutral(page, word)
}
