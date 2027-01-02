//! Account for the words of a request. A request that brings its own data, or
//! that wants something done to the result, asks for more than the program
//! gives. So every number, quotation and operator in it must come from the
//! program, and no word may speak of a change or a further step.

use super::read;

/// Words that ask for a result and say how to write it. A word about
/// anything else is missing here on purpose.
const LEXICON: &str = "
    a about above accompanying act acting actual add adding after afterwards again all alone
    alright also am an and answer answers any anything anyway appear appears are array arrays as
    asked assistant at back backticks bare be because been before being below besides between
    boolean booleans both brackets btw but by calculate calculated calculates can change
    character characters chatter cheers clean code column columns come comes commas comment
    commentary comments complete completed completes completion compute computed computes
    consider console constant contain contained contains content contents copied copy could
    decimal deliver delivers determine dict dictionary did digit digits display displayed
    displays do does done down each echo echoed echoes eight elements else emit emits emitted
    end ends entire equal equals evaluate evaluated evaluates evaluating evaluation eventually
    everything exact exactly examine examined execute executed executes executing execution
    exercise exotic expect expected explain explaining explanation expression extra false fancy
    field fields figure figures fill final finally find finish finished finishes five flat float
    follow following follows for form format four from full further fuss fyi get gets give given
    gives gladly go goes got gotten had hand happen happens has have head held here hi hold
    holds i i'd i'm identifier in include including inside integer integers interpreter into
    intro is it it's items its itself javascript job js json just keep keeping kindly know known
    last leave left let letter letters like line lines list listed listing lists literal
    literally log logged logging logs look looks many matching matter matters me model more must
    my named names need needed needs nine no node nodejs not notation nothing now number numbers
    object objects of ofc on once one ones only or order ordered ordinary other out output
    outputs over padding page paste pasted per pieces placed plain please pls post precise
    precisely predict present print printed printout prints produce produced produces program
    programs prose provide put puts py python python3 query question questions quick quiz quote
    quoted quotes raw reach reached reaches read reads really refer reply report reported
    reports reproduce required respond response result resulting results return returned
    returning returns role row rows run running runs same say says screen script see seen select
    selected semantics send sends sent sentence separate separated sequence set seven shell
    should show showing shown shows sign simple simply single six snippet so solution some
    something space spaces special spelled spit spits sql sqlite sqlite3 stand standard stands
    state statement stdout still store stored stores string strings submit supply surrounding
    take takes task tbh tell tells ten terminal text thank thanks that that's the their them
    then there these they thing this those three through thx titles to together told top trace
    triple true tuple two ty unaltered unchanged under unedited unmodified untouched unusual up
    updated updates us use using valid value values variable verbatim want wanted was way we
    were what what's whatever when where whereby which whichever while whole whose will with
    within without word words work would write writes writing written yield yields you your
    yours";

/// Words that may stand beside a target, or speak of the form, but do not
/// by themselves show that the whole program is meant.
const COMPANY: &str = "
    according accurately across actually added addition additional additionally afterward ahead
    already altogether answered appended appreciate appreciated around arrive arrived assigned
    associated attach avoid await based become becomes begin behind beyond big blank blanks body
    bottom brace braces bracketed briefly browser build builds built call called calling calls
    can't cannot care carefully carry cell chars check chitchat cleanly closes closing column's
    comma completely completing conclude concluded concludes concluding consist consisting
    consists containing couldn't curious curly currency database dear decoration defined
    definition delimited delimiter denote denotes describe details determined directly doesn't
    don't dump dumped element embellishment emitting enclose enclosed enclosing encoded ended
    ending enough entries entry equivalent established ever every everyone exclusively
    execution's exit exited exits expects explained express expressed fact filled fine finishing
    fixture fluff folks followed formatted formatting formed friend friends frills fully
    function functions generate generated generates glad good grateful guess halt halts hands
    happy he he's hello help helps here's hers hey him holding homework honestly hope how's i'll
    i've identical included indeed individual inner instance int interested interpreter's
    introduction introductory isn't keys keyword language large leading let's list's listen
    listening loop loops machine made make makes manner mapping may maybe method might mind
    modern module myself name needing nested newline newlines nicely nil null numeric numerical
    o'clock obtain obtained obtains ok okay one's ornament ought outcome outer own pair pairs
    perhaps period plainly portion possible preamble preface prefer preferably presented press
    process program's programming proper properly provided provides purely puzzle quickly re
    real receive receives record recorded records referenced refers regards relation remain
    remaining remains render rendered repeat repr represent representation represented
    representing request requested require requires rest retrieve retrieved review sanity scalar
    screen's seeing semicolon separates separating separator serialise serialize serialized
    shall she she's simulation since sized sole solely sorry stated statements stating
    statistics stick stop stopped stops str structure study style such suffices sufficient
    sufficing supplied sure survive survives team terminated terminates termination terms test
    than there's they're think though time title total totals trailing transcribe tuples turned
    type typed ultimately unadorned understand understanding unformatted unquoted upon usual
    various verify via visible waffle waiting wants we'll we're we've welcome well where's
    whether whitespace who who's whoever whom why wise wish won't wonder wondering working
    would've yes yet you'll you're yourself";

fn familiar(text: &str, company: bool) -> bool {
    static WORDS: std::sync::LazyLock<std::collections::HashSet<&str>> =
        std::sync::LazyLock::new(|| LEXICON.split_whitespace().collect());
    static BESIDE: std::sync::LazyLock<std::collections::HashSet<&str>> =
        std::sync::LazyLock::new(|| COMPANY.split_whitespace().collect());
    re!(r"[a-z][a-z0-9']*")
        .find_iter(text)
        .map(|w| w.as_str().trim_matches('\''))
        .all(|w| WORDS.contains(w) || company && BESIDE.contains(w))
}

/// Whether a request asks for the result of the program as a whole. With
/// any other word it may be about something else.
pub(super) fn whole(request: &str) -> bool {
    let lower = request.to_ascii_lowercase();
    !lower.trim().is_empty()
        && read::sentences(&unlabelled(&lower)).iter().all(|s| familiar(&bared(s), false))
        // A count, a kind, a name or an account of the program is another matter.
        && !re!(r"(?x)\bhow\b | \btype\b | \b(?:number|names?|order|kind)\s+of\b
            | \b(?:what|which)\s+(?:lines?|statement|query|character)\s+(?:is|are|of|does|do|will|in)\s+(?:not|the|this)\b
            | \b(?:program|code|script|snippet|query|statement|it|this|that|line)\s+(?:do|does)\b
            | \b(?:the|a|any|which|what)\s+(?:named?|comments?|variable|constant|identifier)\b | \b(?:which|what)\s+(?:is\s+(?:the\s+)?)?(?:statement|query)\b
            | \bin\s+(?:the|this|that)\s+(?:code|program|script|snippet|query|expression)\b")
            .is_match(&lower)
}

/// The text without version and exercise numbers, bit widths, examples of
/// the form and arrows, none of which carry data.
pub(super) fn unlabelled(text: &str) -> std::borrow::Cow<'_, str> {
    re!(r"(?xi)\b(?:python|py|node(?:\.js|js)?|sqlite|ecmascript|es|javascript|js|cpython|v)\s*v?\d+(?:\.[\dx]+)*\b
        | \b(?:exercise|question|ex|listing|example|ticket|puzzle|quiz|clue|item|part|no|card|task|problem|section|chapter|page|figure|lesson|week|slide)\.?\s*[\#:]?\s*\d+(?:\.\d+)*[a-z]?\b
        | \b(?:e\.g\.|for\s+example|for\s+instance|like\s+so)[,:]?\s*(?:\[[^\]]*\]|\{[^}]*\})
        | \b\d+[\s-]bits?\b
        | \[\s*[a-z_]+(?:\s*,\s*[a-z_]+)+\s*\] | \bquotation\s+marks\b | \[(?:js|py|sql|python|node|javascript|sqlite)\] | -> | => | ` ")
        .replace_all(text, " ")
}

/// Whether `text` holds `name` as a word by itself.
pub(super) fn mentions(text: &str, name: &str) -> bool {
    crate::harness::pattern::Regex::new(&format!(
        r"(?:^|[^\w'.$]){}(?:$|[^\w$(\[])",
        regex::escape(name)
    ))
    .is_ok_and(|alone| alone.is_match(text))
}

/// Whether a name is also a word that requests use.
pub(super) fn common(name: &str) -> bool {
    familiar(&name.to_ascii_lowercase(), true) || super::ENGLISH.contains(&name)
}

/// "Give the winners as a JSON array": whatever a query selects, its rows
/// are the only thing such a request can mean.
pub(super) fn rows_named(request: &str) -> String {
    re!(r"\b((?i:give|list|send|show|name|report|provide|write|return|state)\s+(?:(?i:me|back|out|down|us)\s+)*(?i:the|its|their|all)\s+)((?:[a-z-]+\s+){0,2}[a-z-]+s)(\s+(?:in|as|that|it|this|which|from)\b|[.,;])")
        .replace_all(request, |c: &regex::Captures| {
            if weighty(&c[2]) || re!(r"\b(?:number|name|type|kind|columns?|tables?|differs?)\b").is_match(&c[2]) {
                c[0].to_owned()
            } else {
                format!("{}rows{}", &c[1], &c[3])
            }
        })
        .into_owned()
}

/// Whether nothing in a request goes beyond the program. `targets` are the
/// names, calls and expressions the request asks about.
pub(super) fn accounted(request: &str, targets: &[&str], code: &str) -> bool {
    let mut text = request.to_owned();
    for target in targets {
        // The mark cannot be typed, so a target stays apart from the words.
        let quoted = regex::escape(target);
        // A name stands alone: "r" is no part of "under", nor "s" of "it's".
        if let Ok(alone) =
            crate::harness::pattern::Regex::new(&format!(r"(^|[^\w'.]){quoted}($|[^\w(])"))
        {
            text = alone.replace_all(&text, "${1}\u{1}${2}").into_owned();
        }
    }
    let text = text.to_ascii_lowercase();
    // "After the splice" names a method that the program calls once.
    let text = re!(r"\bafter\s+the\s+([a-z]\w*)\b").replace_all(&text, |c: &regex::Captures| {
        if code.matches(&format!(".{}(", &c[1])).count() == 1 {
            "at the end".to_owned()
        } else {
            c[0].to_owned()
        }
    });
    let code = code.to_ascii_lowercase();
    let text = unlabelled(&text);
    let told = text.to_string();
    let spoken = re!(r#""([^"]*)""#).captures_iter(&text).all(|c| {
        let said = c[1].trim_end_matches(['?', '.', '!', ',']);
        code.contains(said) || said.len() < c[1].len() && said.contains(' ')
    });
    let text = re!(r#""[^"]*""#).replace_all(&text, " ");
    let counted = re!(r"\d+(?:\.\d+)?").find_iter(&text).all(|n| {
        crate::harness::pattern::Regex::new(&format!(r"\b{}\b", regex::escape(n.as_str())))
            .is_ok_and(|r| r.is_match(&code))
    });
    // "Once "not" goes", "for "a"": a quoted text that is brought in.
    spoken
        && !re!(r#"\b(?:once|when|for|with|after|before|until|except|if)\s+""#).is_match(&told)
        && counted
        && !re!(r#"["=<>\[\]{}+*%^|&~@$\\]"#).is_match(&text)
        && read::sentences(&text)
            .iter()
            .all(|s| !weighty(s) && understood(s))
}

/// Whether a short remark after the request adds nothing to it. "The 8 is
/// left out" and "round to tens" would.
pub(super) fn idle(remarks: &str, targets: &[&str], code: &str) -> bool {
    accounted(remarks, targets, code)
        && read::sentences(&unlabelled(&remarks.to_ascii_lowercase()))
            .iter()
            .all(|s| {
                describes(s)
                    || familiar(&bared(s), true) && !s.contains(|c: char| c.is_ascii_digit())
            })
}

/// "It mixes integers and floats" describes the program. "Think about how
/// defaults work" is a hint.
fn describes(sentence: &str) -> bool {
    re!(r"^think\s+(?:about|of)\s|^(?:it|this|the\s+(?:program|script|code|snippet|query))\s+[a-z]+s\s").is_match(sentence)
}

/// Whether each word of a sentence that speaks of the result is known.
fn understood(sentence: &str) -> bool {
    let speaks = re!(
        r"\b(?:print\w*|output\w*|return\w*|log|logs|show\w*|yield\w*|result|value|numbers?|integers?|lines?|text|words?|nothing|json|exact|give|put|reply|answer)\b|\x01"
    );
    // A short instruction says how to reply. A question, a need or a long
    // sentence may tell a story.
    let tells = sentence.ends_with('?')
        || re!(r"^(?:i|we)\b").is_match(sentence)
        || sentence.split_whitespace().count() > 8;
    describes(sentence) || tells && !speaks.is_match(sentence) || familiar(&bared(sentence), true)
}

/// A sentence without the places where any word may stand: the name of the
/// program, the noun after "which", and phrases that tell whom the answer
/// is for and why.
fn bared(sentence: &str) -> String {
    let named = re!(r"(?x)\b(?:the|this|that|these|my|our|his|her|their|following|a|an)\s+(?:[a-z][a-z'-]*\s+){0,3}
            (?:program|script|code|snippet|listing|fragment|query|function|statements?|select|class|module|file|loop|simulation|search|routine|one-liner|expression|example|exercise
              |closure|chain|pipeline|handling|cleanup|generator|comprehension|recursion|reducer|decorator|destructuring|one-liners?)\b
        | \b(?:returned|printed|logged|resulting|selected)\s+(?:[a-z-]+\s+){0,2}(?:names?|ids?|titles?|keys?|codes?|labels?)\b
        | \b(?:what|which|how\s+many)\s+(?:(?:two|three|four|\d+)\s+)?(?:[a-z][a-z'-]*\s+){1,3}(?:does|do|did|is|are|will|would|come|comes)\b
        | \b(?:what|which)\s+(?:[a-z][a-z'-]*\s+){1,3}(?:in|inside)\s+\x01 | \bfor\s+an?\s+\d+-[a-z]+(?:\s+[a-z]+)?\b | \babout\s+[a-z]+ing\s+(?:exactly\s+)?(?:on\s+)?(?:exactly\s+)?\d+\s+[a-z]+\b
        | \b(?:for|on|in|into|onto|from)\s+(?:my|our|his|her|their|the|an?)\s+(?:[a-z][a-z'-]*\s+){0,2}[a-z][a-z'-]*\b
        | ^[a-z][a-z'\ -]{0,60}:\s
        | (?:,\s*|\b)(?:so|as|since|because)\s+(?:that\s+)?(?:i|we|my|our|they|he|she)(?:'m|'re|'ll|'d)?\s+[a-z'\ -]*
        | \bi(?:'m|\s+am)\s+[a-z'\ -]*
        | \b(?:my|our|his|her|the|your)\s+(?:[a-z][a-z'-]*\s+)?[a-z][a-z'-]*\s+(?:sees?|gets?|reads?|finds?|receives?|asks?|wants?|needs?)\b
        | ^[a-z][a-z'\ -]*,\s+(?:what|which|please|i|give|tell)\b")
        .replace_all(sentence, |c: &regex::Captures| {
            // Such a phrase may still place the question at another moment.
            if re!(r"\b(?:first|second|third|middle|start|beginning|front|when|once|with|after|before|on\s+line|by|end|round)\b").is_match(&c[0]) {
                c[0].to_owned()
            } else {
                " ".to_owned()
            }
        });
    re!(r"(\s|^|\x01)'s\b")
        .replace_all(&named, " ")
        .into_owned()
}

/// Whether a sentence speaks of a change, of other data, or of a further
/// step to take with the result.
fn weighty(sentence: &str) -> bool {
    // "Without a comment", "no more than that" and "nothing added" bound the reply.
    let plain = re!(r"(?x)\b(?:without|no|not|nothing|never|don't|do\s+not)\s+(?:(?:any|an?|other|further|extra|the|be|in|is)\s+)*
            (?:addition\w*|add\w*|more\s+than\s+that|more|else|further|extra|words?|text|comments?|commentary|explanations?|quotes?|quotation|rounding|changes?|new\s*lines?)\b
        | \bword\s+for\s+word\b | \bas\s+(?:one|a)\s+single\b | \bone\s+(?:row|string|number|value)\s+per\b
        | \bleav\w+\s+(?:out\s+)?(?:everything|anything|all)\s+else(?:\s+out)?\b
        | \b(?:separated|split|delimited|divided)\s+by\s+(?:(?:a|one|single|the)\s+)*(?:spaces?|commas?|blanks?|new\s*lines?|semicolons?|tabs?)\b
        | \bseparated\s+the\s+way\b | \b(?:order|sorted|ordered|rounded)\s+(?:as|that|in\s+which|they|the\s+(?:program|query))\b")
        .replace_all(sentence, " ");
    let result = re!(
        r"\b(?:program|script|code|snippet|query|statement|print\w*|output\w*|return\w*|log(?:s|ged|ging)?|show\w*|yield\w*|result|value)\b|\x01"
    );
    re!(r"(?x)
        # Arithmetic and other work on the result.
        \b(?: plus|minus|times|twice|thrice|double[ds]?|triple[ds]?|half|halve[ds]?|squared?|squares|cubed?|cubes|divided|multipl(?:y|ied|ying)|subtract\w*
            | negat(?:e[ds]?|ing|ion)|absolute|modulo|remainder|percent\w*|average\w*|mean|median|sum|sums|summed|difference|ratio|factorial|rounded|nearest
            | reverse[ds]?|reversing|backwards?|descending|ascending|sorted|sorting|order\s+by|shuffled?|join\w*|concatenat\w+|merg\w+|combin\w+|flatten\w*|dedupl\w+|duplicates?|distinct|unique
            | upper|uppercased?|lower|lowercased?|capital\w*|abbreviat\w*|translat\w*|converted|convert|encod\w+|decod\w+|hash\w*|hex\w*|binary|octal|roman|spell(?:ed|ing)?|spelt
            | english|french|german|spanish|italian|dutch|latin|truncat\w+|shorten\w*|trimm?\w*|evens?|odds?|primes?|lengths?|counts?|initials|vowels|consonants|index(?:es)?|indices|positions|differences|parity|long|digit\s+sum )\b
        # Other data, other versions, other moments.
        | \b(?: edits?|edited|editing|changes?|changed|changing|replac\w+|swap\w*|remov\w+|delet\w+|drop\w*|insert\w*|append\w*|prepend\w*|added|adding|add\s+(?:\d|one|two|up|the|an?|them|it|both|all|each)|modif\w+|alter\w*|updat\w+|patch\w*|renam\w+|comment(?:ed|ing)\s+out|uncomment\w*
            | without|except|excluding|ignor\w+|skip\w*|omitt\w+|apart|besides\s+the|missing|absent|gone|goes\s+away|removed|aside|le(?:av\w+|ft)\s+(?:\w+\s+){0,2}out|omit|never|(?:do|does|did)(?:\s+not|n't)\s+(?:come|return|print|appear|show|get)|the\s+columns|as\s+(?:an?\s+)?(?:floats?|fractions?)|(?:one|two|three|\d+)\s+(?:more|less|fewer)\s+than|mirror\w*|flipped|exchanged|exchange|other\s+way|bigger|smaller|gap|typo|add\s+up|in\s+brackets|as\s+words|(?:two|three|four)\s+letters|pad(?:ded)?|the\s+other|i\s+meant|patched|stderr|brackets?\s+around|initially|instead|rather|otherwise|unless|if|suppose\w*|imagin\w+|pretend\w*|assum\w+|hypothetical\w*
            | had|were\s+(?:it|we|they|the)|kept|second\s+run|twice|again\s+and|another|different\s+(?:list|input|value|data)|begins?|starts?\s+(?:at|with|from)|initial\w*|originally|original\s+value|previous\w*|before
            | mysql|postgres\w*|python\s*2|ruby|deno|defaults?\s+to|follows\s+(?:this|the|it)|preced\w+|limit|(?:above|below)\s+-?\d|at\s+least|at\s+most|fewer|greater )\b
        # Matters about the text of the program.
        | \b(?: complexity|bugs?|errors?|(?:which|what)\s+exceptions?|raises?|wrong|fail\w*|faster|slower|memory|purpose|meaning|means|improve\w*|fix|fixe[sd]|fixing|correct\s+version )\b
        # Places where the program would have to be cut or moved.
        | \b(?:inside|outside)\s+the\s+(?:loop|function|class|if) | \b(?:iteration|round|pass|cycle|turn)s?\s+(?:of|number|\d) | \b(?:first|second|third|fourth|fifth|last|final|next|each|every|one)\s+(?:iteration|pass|cycle|digit|letter|character|word|run)\b
        | \b(?:with|for|on|as)\s+-?\d | \bwith\s+(?:commas|semicolons|dashes|hyphens|tabs|each|every|all)\b | \bfor\s+[a-z_]\w*\s+(?:above|below|under|over|equal|greater|less)\b | \bwhich\s+line\s+(?:of|in)\b")
        .is_match(&plain)
        || re!(r"\bas\s+strings\s*[.?!]?$").is_match(&plain)
        || re!(r"\bnumbers\b.*\btotal\s*\?").is_match(&plain)
        // The longest word printed is not what is printed. A story may speak of a longest run.
        || result.is_match(&plain)
            && re!(r"\b(?:biggest|smallest|largest|fewest|longest|shortest|highest|lowest|greatest|least|most|widest|maximum|minimum|max|min)\b").is_match(&plain)
}
