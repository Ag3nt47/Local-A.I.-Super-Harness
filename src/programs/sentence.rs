//! Judge each sentence around a program by its form. A sentence is a request
//! for the result, a note on the reply, a label, or a scene that introduces
//! something of its own. A sentence that points into the task, or tells the
//! reader to do something else, may change the answer, so it is never
//! passed over.
use super::read;
use std::sync::LazyLock;

/// What a sentence does.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Asks for the result or says how to write it.
    Request,
    /// Names the exercise, the language or the occasion.
    Label,
    /// Introduces something of its own, or tells what the program does.
    Scene,
    /// States what finished code must do.
    Need,
}

const LANG: &str = r"(?:(?:plain|standard|ordinary|modern|vanilla|c)\s*)?(?:python|py|javascript|js|ecmascript|sqlite|sql|node(?:\.?js)?|es\d+)(?:\s*v?\d+(?:\.[\dx]+)*)?\+?";

const COUNT: &str = r"(?:an?|one|two|three|four|five|six|seven|eight|nine|ten|twelve|\d+|several|a\s+few|a\s+pair\s+of|exactly\s+(?:one|two|three|four|\d+))";

/// Names for a program or a part of it that can be run.
const PROGRAM: &str = r"(?:programs?|scripts?|code|snippets?|listing|fragment|(?:select|print|return|sql|final) statement|quer(?:y|ies)|functions?|statements?|select|class|module|file|loops?|simulation|search|routine|one-liner|last expression|final expression|closing expression|example|exercise|calls?|lines|helper|generator|closure|chain|logs|definitions?|class(?:es)?|decorators?|method|interpreter|machine|comprehension|recursion|pipeline|cleanup|cte|destructuring(?:\s+patterns)?|(?:final |last )?(?:print|console\.log)\s+(?:call|statement))";

/// Where a program stands.
const PLACE: &str = r"(?:\s+(?:below|above|here|shown(?:\s+(?:here|below|above))?|given(?:\s+(?:here|below|above))?|as\s+(?:written|shown|given|it\s+stands)|that\s+follows|underneath|at\s+hand|in\s+question|at\s+the\s+(?:bottom|end)|that\s+I\s+wrote))";

/// Words with which one can speak of a task and of changes to it. A scene
/// has to bring words of its own beside them.
const TASK: &str = "
    a an the this that these those it its itself they them their he she his her hers him i me my
    mine we us our you your yours who whom whose which what whatever when where why how there here
    and or but nor so yet if unless because since as than then else though although while until
    cannot not no none nothing nobody never any anything anyone some something someone somebody each
    every everything everyone all both either neither half most many much more less few fewer
    least several other another rest remainder same such only just even still also too again once
    twice thrice double triple quarter zero one two three four five six seven eight nine ten
    eleven twelve twenty hundred thousand first second third fourth fifth last final next previous
    prior former latter middle initial original single lone pair couple dozen
    is are was were be been being am do does did done doing has have had having can could may
    might must shall should will would ought let need want
    of in on at by for from to into onto out off up down over under above below before after
    between within without with about against along around behind beside besides beyond during
    except through toward towards upon via per like near apart aside away back forward together
    alone instead rather however meanwhile afterwards afterward beforehand otherwise therefore
    now later soon already always often sometimes usually really actually indeed fact simply
    merely exactly precisely quite very almost nearly roughly approximately about perhaps maybe
    really truly finally eventually originally initially currently wrongly correctly properly
    number value item entry entrie element line letter digit word character char result output answer reply
    response outcome total sum count figure amount list array string text step row column field
    cell key name table data input argument parameter variable constant index position place spot
    end start beginning top bottom front half part piece bit thing stuff order way time round turn pass
    minute moment case point side left right odd even prime positive negative big small large
    little long short high low great good bad new old extra additional further whole entire full
    empty blank
    program code script snippet query function loop statement expression call listing fragment
    comment condition branch task question problem puzzle exercise example quiz test
    add append insert remove delete drop skip ignore omit exclude discard leave leav keep kept
    take took taken give gave given get got gotten put set make made go goe went gone come came
    happen occur begin began begun stop finish repeat redo undo change replace swap switch
    exchange reverse sort move double halve triple square
    increase decrease increment decrement raise lower reduce subtract minus plus multiply divide
    round turn treat consider
    assume suppose imagine pretend read write print log show return use try run ran execute
    evaluate compute calculate belong matter mean meant seem appear look see saw seen know
    knew known think thought say said tell told ask call hold held stand stood stay remain work
    fix correct wrong true false right mistake error typo bug misprint miss missing lost lose
    forget forgot forgotten lack need require allow permit forbid
    include contain consist equal differ match fit fail break broke broken careful note
    remember please thank thanks sorry sure certain certainly obvious obviously clear clearly
    onward onwards everywhere somewhere anywhere nowhere
    yes okay ok well least first-most lot lots enough less larger largest smaller smallest bigger
    biggest higher highest lower lowest longer longest shorter shortest greater greatest more
    max maximum min minimum average mean median
    alphabetical ascending descending backwards backward upside sideways inside outside
    vowel consonant capital uppercase lowercase upper case
    python javascript js sql sqlite node py json
    today yesterday tomorrow day morning evening week month year";

/// Whether a word speaks of the task itself. Endings are taken off first.
fn plain(word: &str) -> bool {
    static WORDS: LazyLock<std::collections::HashSet<&str>> =
        LazyLock::new(|| TASK.split_whitespace().collect());
    let known = |w: &str| WORDS.contains(w);
    known(word)
        || ["s", "es", "d", "ed", "ing", "ly", "er"].iter().any(|end| {
            word.strip_suffix(end).is_some_and(|stem| {
                let twin = stem.len() > 3
                    && stem.as_bytes()[stem.len() - 1] == stem.as_bytes()[stem.len() - 2];
                known(stem)
                    || *end == "ing" && known(&format!("{stem}e"))
                    || twin && known(&stem[..stem.len() - 1])
            })
        })
}

/// The number of words that belong to a scene and not to the task.
fn own(text: &str) -> usize {
    let mut seen = std::collections::HashSet::new();
    let sized = re!(r"\b\d+(?:x\d+|-[a-z]+)\b").find_iter(text).count();
    sized
        + re!(r"\b[a-z][a-z'-]+")
            .find_iter(text)
            .map(|w| w.as_str().trim_matches('\'').trim_end_matches("'s"))
            .filter(|w| w.len() > 2 && !w.contains('\'') && !w.split('-').all(plain))
            .filter(|w| seen.insert(w.to_string()))
            .count()
}

/// Whether each sentence of `prose` is one that may stand beside `code`.
/// `gap` tells that the code has a blank for one of several candidates.
pub(super) fn settled(prose: &str, code: &str, gap: bool) -> bool {
    let mut before = None;
    let mut asked = false;
    let all = read::sentences(prose);
    all.iter().enumerate().all(|(i, sentence)| {
        let later = all[i + 1..].join(" ").to_ascii_lowercase();
        // A clause after a semicolon goes on with the sentence before it.
        let joined = i > 0 && all[i - 1].ends_with(';');
        let kind = judge(
            sentence,
            code,
            gap,
            joined.then_some(before).flatten(),
            &later,
        );
        before = kind;
        // A story belongs before the question; told after it, it may bear on
        // the answer.
        let late = asked
            && !gap
            && kind == Some(Kind::Scene)
            && !re!(r"\b[PLT]\b").is_match(&marked(sentence, code));
        asked |= kind == Some(Kind::Request);
        kind.is_some() && !late
    })
}

/// Words that say how an answer is written.
const ADVERB: &str = r"(?:just|only|exactly|precisely|simply|merely|solely|nothing but|strictly|literally|please|pls|kindly)";
const DET: &str = r"(?:an?|the|that|this|those|these|its|your|their|his|her|my|all(?: of)?(?: the| those| these)?|both|each|one|two|three|four|five|six|seven|eight|nine|ten|\d+|what|which|T's|P's|L's)";
const ADJ: &str = r"(?:T|single|bare|raw|plain|exact|final|printed|logged|resulting|returned|displayed|shown|selected|produced|correct|right|proper|ordered|flat|valid|compact|whole|entire|full|complete|console|terminal|decimal|space-separated|comma-separated|two-element|whole|literal|precise|very|same|integer|string|text|json|output|result|stdout|model|closing|end|last SELECT|L|\d-letter|one-line|unquoted|expected|finished|numeric|required|matching|signed|array|string|ordered|report)";
const HEAD: &str = r"(?:(?:array|list|dict|dictionary|object|string|variable|constant|value) T|result set|pairs|json|arrays?|objects?|letters?|integers?|numbers?|digits?|strings?|lines?|text|output|outputs|values?|results?|words?|figures?|rows?|options?|choices?|candidates?|answer|solution|list|lists|dict|dictionary|dictionaries|mapping|stdout|characters?|contents?|state|elements?|items?|entries|keys?|names?|ids?|columns?|booleans?|notation|form|format|name|it|them|that|this|those|these|which|console output|standard output|order|T(?: (?:array|list|dict|dictionary|object|string|variable|constant))?|O)";

/// Notes that may follow what is asked for: how it is ordered, spaced or
/// written, and that nothing else is wanted.
const TAIL: &str = concat!(
    r"(?:only|alone|together|copied|quoted|in full|to me|for me|to us|(?:by|on) (?:itself|themselves|its own|their own)|(?:is|are) all (?:that is |that's |that )?(?:wanted|needed|required|asked(?: for)?)|(?:is|are|will be) (?:all|the only thing|the one thing|the reply|the answer|what|everything|the form)(?: that)? (?:i|we)(?:'m| am| are)?(?: (?:want|need|looking for|am after|after|ask(?: for)?|expect))+(?: back)?|please|pls|thanks|thank you|exactly|verbatim|literally|precisely|unchanged|unmodified|unaltered|itself|though|here|there|back|now|again please|word for word|as is|ofc|of course|really|actually|instead of prose",
    r"|(?:and |with |but |plus )?nothing(?: else| more| but (?:it|that|them)| besides| extra| around| added| in addition| before| after| further)*(?: (?:it|that|them|to it|around it|in (?:the|your) (?:reply|answer|response)|at all|whatsoever|than that))?",
    r"|(?:and |with |but )?(?:no|without|not|omit|minus)(?: (?:any|an?|the|extra|other|further|additional|added|surrounding|accompanying|more|code|quotation|adding|using))* (?:explanations?|commentary|comments?|prose|text|words?|quotes?|marks|fences?|markdown|formatting|labels?|preamble|chatter|working|spaces|whitespace|backticks|sentence|remarks?|punctuation|padding|decoration|fluff|extras?|anything|else|more|currency sign|units?|symbols?|brackets?|commas?)(?: (?:or|and|nor|,) (?:\w+ )?\w+)?(?: (?:around|before|after|to|besides) (?:it|them|that))?",
    r"|(?:as|in|into|using|with|by way of|via)(?: (?:an?|the|valid|bare|plain|raw|single|one|flat|proper|compact|strict|decimal|form of an?))* (?:json|text|digits|decimals?|array|line|row|integers?|numbers?|string|letters?|object|list|notation|form|format)(?: (?:arrays?|object|list|form|format|notation|string|value|text|digits|booleans|syntax|only|number|encoding))*(?: of (?:[a-z-]+ )?[a-z-]+s| of \[[a-z_, ]+\] (?:pairs|rows|lists))?",
    r"|(?:keeping |in |by |and in |with |following |preserving )?(?:the |its |their )?(?:same |exact |given |original |printed |returned |output |result |query |row |program |correct |right |that )*order(?: (?:returned|printed|given|shown|logged|produced|as P|of (?:the )?(?:output|rows|result|query|T|P)|(?:that |in which |as )?(?:it|they|them|P|T|the rows)(?: is| are)? \w+(?: \w+)?))?",
    r"|(?:as|the way|like|how|just as|exactly as)(?: (?:it|they|this|P|T|L|that|the output|you see (?:it|them)))?(?: (?:is|are|was|were|would|will|does|do|has|stands?|appears?|gives?|prints?|returns?|shows?|logs?|writes?|separates?|comes?|leaves?|lists?|outputs?|produces?))+(?: (?:it|them|that|out|on (?:the )?(?:screen|console)|printed|shown|returned|logged|displayed|written|to))*",
    r"|as (?:printed|shown|returned|logged|displayed|written|given|output|integers|numbers|strings|text|digits)",
    r"|(?:space |spaces |comma )?separated (?:by|with) (?:(?:an?|one|single|the|exactly|just) )*(?:spaces?|commas?|blanks?)|space-separated|comma-separated",
    r"|(?:(?:with|by|and|put|using) )?(?:(?:an?|one|single|just|exactly) )*(?:space|spaces|blank|blanks|comma|commas) (?:in )?between(?: (?:them|each|the (?:numbers|integers|values|digits)))?|(?:with|by) (?:(?:an?|one|single) )*(?:spaces?|commas?)",
    r"|on (?:(?:an?|one|the|its|single|same) )*(?:own|lines?)|one line|single line",
    r"|(?:character|letter|digit|symbol|char|row|item) (?:for|by) (?:character|letter|digit|symbol|char|row|item)|left to right|from the top",
    r"|(?:of|from|in|for|by|with|under|on|to|at|using|inside)(?: the output of| the end of)? (?:P|L|it)|for T|W|(?:is|are) T|of T|in T|called T|named T",
    r"|(?:to|on|in|onto|at|from)(?: (?:the|my|your|a|an|its|P's))?(?: (?:whole|standard|js|browser|modern|L))* (?:console|screen|terminal|stdout|output|standard output|browser|browser console|reply|answer|response|result|result set|result column|output line)(?: line)?",
    r"|(?:that |which |what )?(?:are |is |was |were |get |gets |will be |being )?(?:printed|returned|logged|displayed|shown|written|sent|produced|yielded|selected|stored|held|asked for|needed|required|wanted|expected)(?: (?:out|exactly|by|in|at|to) (?:P|T|it|L|the end|stdout|the console))*",
    r"|(?:that |which |what |as )?(?:P|it|this|T|L|the (?:identifier|name|variable) T|you|i|we|he|she|they|one|the console|the interpreter)(?: (?:would|will|does|do|finally|actually|really|then|itself|simply))* (?:evaluates? to|prints?|logs?|outputs?|returns?|gives?(?: back)?|yields?|produces?|writes?|sends?|shows?|gets?|sees?|displays?|emits?|lists?|holds?|contains?|refers? to|has|come to|comes to|leaves?|reports?|ends? (?:up )?with|delivers?|spits? out|finds?|denotes?|wants?|needs?|am after|am looking for|expects?|asks? for)(?: (?:it|them|out|back|exactly))*",
    r"|(?:that |which )?(?:completes?|replaces?|fills?|fits?|restores?|belongs? in|goes in|mends|fixes|works(?: for)?|is (?:correct|right))(?: (?:it|P|G|the (?:gap|blank|hole)|there))?",
    r"|if (?:any|there is one|it has one|it is negative)|one (?:per|for each|for every) (?:row|line)|per (?:row|line)|(?:containing|holding|with|having) (?:one|an?|the|each) (?:string|row|value|entry|element|values?)(?: (?:per|for each|for every|of the) (?:row|line|name|column))?",
    r"|for my answer key|that is all|that's all|that's it|will do|is enough|is fine|is sufficient|suffices|is all i (?:need|want|am after|ask)|is what i(?:'m| am)? (?:need|want|after|looking for)|would do|is (?:needed|required|wanted|expected)|as (?:your )?(?:reply|answer|response))",
);

const LEAD: &str =
    r"(?:(?:please|pls|kindly|now|then|so|ok|okay|and|just|only|simply|finally|also) )*";

const GIVE: &str = r"(?:reply|respond|answer|give|write|return|send|show|provide|supply|output|print|state|report|list|put|set|express|format|type|copy|quote|submit|deliver|hand|present|say|tell|use|reproduce|dump|display|enter|name|determine|find|compute|calculate|evaluate|predict|identify|work out|figure out|separate|pick|choose|select|make|let me (?:have|see)|transcribe|render|serialise|serialize|write down|get|see|include)";

const NEED: &str = r"(?:(?:i|we)(?:'m|'d|'ll| am| are| would| will)?(?: (?:only|just|really|simply|also|now))*(?: (?:need|want|like|after|looking for|require|expect|love|interested in|take))(?: (?:to (?:see|know|have|get|read|be told)|only|just|you to (?:give|write|send|tell me)))*|all i (?:need|want|ask(?: for)?|am after)(?: here)? is|what i(?:'m| am)?(?: (?:need|want|after|looking for|am after))+ is|need|want(?:ed)?|looking for|may i have|can i have|to be (?:answered|given))";

const YOURS: &str = r"(?:your|the|that|this)(?: (?:whole|entire|full|only|final|expected|desired))* (?:answer|reply|response|output|form|format)(?: (?:should|must|has to|needs to|is to|is|consists of|is expected|ought to|shall|will|may|can))?(?: (?:be|hold|contain|consist of|have|read|take the form of|to be|consists? of))?";

/// Words that no free place may hold: they point at a part of the task or
/// tell of another version of it.
fn pointing(words: &str) -> bool {
    re!(r"\b(?:first|second|third|fourth|fifth|other|others|next|previous|same|another|new|newer|old|older|modified|changed|reversed?|corrected|fixed|edited|original|updated|altered|patched|shortened|extended|half|double[ds]?|every|each|any|no|not|without|with|if|after|before|when|once|and|or|but|then|than|is|are|was|were|it|that|to|by|does|do|did|rest|remaining|improved|different|such|all|for|in|on|at|of|from|opposite|bigger|smaller|longer|shorter|missing)\b").is_match(words)
}

/// "This Python 3 program below" becomes P, unless its words point at
/// another version of it.
fn programs(text: &str) -> String {
    let named = form!(
        r"^(?:(?:this|the|these|that|those|my|our|his|her|their|following|your|its)( (?:[a-z0-9T][\w'.+-]*,? |L,? ){0,4}?)|an?( (?:[a-z][\w'-]* )?L (?:[a-z][\w'-]* )?))(?:",
        PROGRAM,
        r"|(?:last|final|closing|concluding) line)(?:",
        PLACE,
        r"*(?:$|[^\w-])|",
        PLACE,
        "+$)"
    );
    let inner = re!(r"\b(?:this|the|these|that|those|my|our|his|her|their|an?|your|its)\b");
    let mut out = String::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let fresh = !text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '-' || c == '\'');
        let found = named.captures(rest).filter(|_| fresh).filter(|c| {
            let free = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
            // "This JavaScript logs a string" names no logs.
            let verb = c[0]
                .trim_end_matches(|t: char| !t.is_alphanumeric())
                .ends_with(" logs")
                && !c[0].starts_with("the");
            // "The screen cuts off long lines" is a statement.
            let cut = re!(r"\bs (?:off|out|away|in|up|down)\b")
                .is_match(&re!(r"\w+s ").replace_all(free, "s "));
            !cut && !pointing(free) && !inner.is_match(free) && !verb
        });
        if let Some(c) = found {
            let whole = c[0].len();
            // The mark that ends the name stays in the text.
            let tail = c[0].chars().last().filter(|t| !t.is_alphanumeric());
            out.push('P');
            at += whole - tail.map_or(0, char::len_utf8);
            continue;
        }
        let next = rest.chars().next().unwrap_or(' ');
        out.push(next);
        at += next.len_utf8();
    }
    out
}

/// The sentence in lower case with one capital for each known thing: T for a
/// name, call or expression of the program, P for the program, L for its
/// language, W for the moment it is done, O for a choice of letters and G
/// for the gap.
pub(super) fn marked(sentence: &str, code: &str) -> String {
    let squeezed = code.split_whitespace().collect::<String>();
    // A method is no name of the program's own.
    let names = re!(r"[A-Za-z_$][\w$]*")
        .find_iter(code)
        .filter(|m| {
            let (before, after) = (&code[..m.start()], &code[m.end()..]);
            let made = before.ends_with("def ")
                || before.ends_with("function ")
                || !super::ENGLISH.contains(&m.as_str()) && !plain(m.as_str());
            !before.ends_with('.') && (made || !after.starts_with('('))
        })
        .map(|m| m.as_str())
        .collect::<std::collections::HashSet<_>>();
    let holds = |name: &str| names.contains(name);
    // Capitals of the sentence itself must not look like marks.
    let text = re!(r"\[(?:js|py|sql|python|node|javascript|sqlite)\]").replace_all(sentence, " ");
    let text = re!(r"\b[Aa](?:, [B-Hb-h])*,? (?:or|and) [B-Hb-h]\b|\b1(?:, [2-8])*,? or [2-8]\b")
        .replace_all(&text, "\u{6}");
    let text = re!(r"___+|\?\?\?+|<[A-Z]+>").replace_all(&text, "\u{7}");
    let text = re!(r"`([^`]*)`").replace_all(&text, |c: &regex::Captures| {
        let inner = c[1].split_whitespace().collect::<String>();
        let known = !inner.is_empty() && squeezed.contains(&inner);
        let head = re!(r"[A-Za-z_$][\w$]*")
            .find_iter(&inner)
            .any(|m| holds(m.as_str()));
        if inner == "\u{7}" {
            "\u{7}".to_owned()
        } else if known || head {
            "\u{1}".to_owned()
        } else {
            c[0].to_owned()
        }
    });
    let text = re!(
        r"([A-Za-z_$][\w$]*)(?:\.[A-Za-z_$][\w$]*)*(?:\((?:[^()]|\([^()]*\))*\)|\[[^\[\]]*\])+"
    )
    .replace_all(&text, |c: &regex::Captures| {
        if holds(&c[1]) || code.contains(&c[0]) {
            "\u{1}".to_owned()
        } else {
            c[0].to_owned()
        }
    });
    let text = re!(r"'?[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*").replace_all(
        &text,
        |c: &regex::Captures| {
            let lower = c[0].to_ascii_lowercase();
            if names.contains(c[0].split('.').next().unwrap_or(""))
                && !super::account::common(&c[0])
                && !pointing(&lower)
                && !changes(&lower)
                && !plain(&lower)
            {
                "\u{1}".to_owned()
            } else {
                c[0].to_owned()
            }
        },
    );
    // "After the splice" names a method that the program calls once.
    let text = re!(r"\bafter\s+the\s+([a-z]\w*)\b").replace_all(&text, |c: &regex::Captures| {
        if code.matches(&format!(".{}(", &c[1])).count() == 1 {
            "at the end".to_owned()
        } else {
            c[0].to_owned()
        }
    });
    // A name that is also a word stands for the variable only where one can.
    let text = re!(r"(?i)(\b(?:what(?:'s|\s+is|\s+are|\s+does|\s+do|\s+will|\s+value\s+does|\s+is\s+in)?|does|value\s+of|contents?\s+of|state\s+of|version\s+of|list|array|dict|dictionary|object|string|variable|constant|name|identifier|called|that|show|determine|need|want|(?:stored|left|held|up)\s+in|refer\s+to|return|give|print|write|dump|look\s+at|(?:the\s+)?final|resulting|finished)\s+)([a-z_]\w*)\b(\s+(?:holds?|contains?|equals?|after|at|once|when|looks?|has|have|is|as|ends?|be|in|refers?|denotes?|evaluates?|with|only|by|now|array|list|dict|dictionary|object|string|to|denotes?)\b|\s*(?:'s|[.,?:;)]|$))")
        .replace_all(&text, |c: &regex::Captures| {
            let word = &c[2];
            let taken = crate::harness::pattern::Regex::new(&format!(r"(?m)\b{}\b\s*(?:=[^=]|\+=|,|\.|\[|\)|$)", regex::escape(word)));
            if holds(word) && taken.is_ok_and(|r| r.is_match(code)) && !((pointing(&word.to_ascii_lowercase()) || changes(&word.to_ascii_lowercase())) && !re!(r"(?i)what|variable|constant|name|identifier|called|of\s+$|in\s+$").is_match(&c[1])) && !["it", "this", "that", "the", "a", "an", "in", "is", "as"].contains(&word.to_ascii_lowercase().as_str()) {
                format!("{}\u{1}{}", &c[1], &c[3])
            } else {
                c[0].to_owned()
            }
        });
    // Data that is written out, such as [1, 2] or {a: 1}.
    let text = re!(r#"\[(?:[^\[\]]|\[[^\[\]]*\])*[\d'"](?:[^\[\]]|\[[^\[\]]*\])*\]|\[\]|\{[^{}]*:[^{}]*\}|\{\}"#).replace_all(&text, "\u{4}");
    let mut text = text
        .to_ascii_lowercase()
        .replace("e.g.", "for example")
        .replace("i.e.", "that is");
    text = re!(r"[\s(\[]+")
        .replace_all(&text, |c: &regex::Captures| {
            if c[0].contains('(') {
                ", "
            } else if c[0].contains('[') {
                " ["
            } else {
                " "
            }
        })
        .into_owned();
    text = text.replace(')', ",").replace(['"', '*'], "");
    text = re!(r"\u{1}(?:\s*(?:[-+*/%]|//|\*\*)\s*(?:\u{1}|\d+))+")
        .replace_all(&text, "\u{1}")
        .into_owned();
    text = text
        .replace('\u{1}', "T")
        .replace('\u{6}', "O")
        .replace('\u{4}', "D")
        .replace('\u{7}', "G");
    text = form!(r"\b", LANG, r"(?:$|\b|\s)")
        .replace_all(&text, "L ")
        .into_owned();
    text = re!(r"\s+([.,;:?!]|$)")
        .replace_all(&text, "$1")
        .into_owned();
    text = re!(r"\bthe (?:call|expression|function|function call|method) (?:to )?T\b")
        .replace_all(&text, "T")
        .into_owned();
    text = re!(r"\[[a-z_]+(?:, ?[a-z_]+)+\] (?:pairs|rows|lists|arrays)")
        .replace_all(&text, "pairs")
        .into_owned();
    text = programs(&re!(r"\s+").replace_all(&text, " "));
    text = form!(r"\b(?:this|the|these|my|our|his|her|following|above) (?:[a-z][\w-]* )?L(", PLACE, r"+|[.,;:?!]|$| (?:does|do|is|prints?|returns?|has|runs?|gives?|logs?|and|when|which|that|leaves?|finish(?:es)?|ends?|terminates?|completes?|carefully|closely)\b)")
        .replace_all(&text, |c: &regex::Captures| if form!("^", PLACE, "+$").is_match(&c[1]) { "P".to_owned() } else { format!("P{}", &c[1]) })
        .into_owned();
    text = re!(r"\bthe (?:above|following|below)\b|\ball of P\b|\beach line\b")
        .replace_all(&text, "P")
        .into_owned();
    text = form!(
        r"\b(?:after|once|when|whenever|as soon as|by the time|now that|upon|on|until|if)(?: (?:P|T|it|this|that|everything|all|execution|control|the run|the interpreter|L|(?:every|the last|the final) (?:line|statement)|all (?:of )?(?:the )?(?:lines|statements|work)|you|i|we|he|she|they|\d+ rounds))?",
        r"(?: (?:has|have|is|are|gets|had|been|finally|completely|just|fully|all|being))*",
        r"(?: (?:run|runs|ran|running|finished|finish|finishes|finishing|executed|execute|executes|execution|executing|done|complete|completed|completes|completion|through|over|ended|end|ends|terminated|terminates|termination|stops|stopped|halts|reaches (?:the|its) end|runs? off the end of (?:the )?\w+)\b)+",
        r"(?: (?:P|to (?:completion|the end)|its course|in L|under L|with L|by L|completely|in full))*",
        r"|\b(?:at|in|by|near) (?:the )?(?:very )?end(?: of (?:P|it|the run|execution|it all|everything|L))?\b|\bafter(?: all)? (?:P|this|that|T|\d+ rounds|the run|execution|running)\b|\b(?:afterwards?|eventually|in the final state|on completion|upon completion|when run|when executed)\b",
    ).replace_all(&text, "W").into_owned();
    re!(r"\s+").replace_all(&text, " ").trim().to_owned()
}

/// The parts of a request: what is asked, and every note or further step
/// that is joined to it.
fn parts(text: &str) -> Vec<String> {
    let text = text.trim_end_matches(['.', '?', '!', ';', ' ', ',']);
    // What is left of a note that was taken off before.
    let text = re!(r",? and(?: (?:add|write|say|send|give|put))?$").replace(text, "");
    let cut = re!(r" (?:and|but|then|or|plus)((?: (?:then|also|please|now|just|only|again))* (?:reply|respond|answer|give|write|return|send|show|provide|state|report|list|put|set|tell|let|say|type|copy|nothing|no|not|do|don't|add|leave|keep|double|halve|triple|square|round|reverse|sort|subtract|multiply|divide|swap|drop|skip|remove|take|make|count|it|they|that|its|what|which|how|who|in what|exactly|separate|deliver|submit|hand|use|remember)\b)")
        .replace_all(&text, "\n$1");
    let cut = re!(r" (?:and|but|then) ((?:\w+ ){1,2}(?:it|them|that|those|these|each|every|all|both|the|one|two|three|\d+)\b)").replace_all(&cut, "\n$1");
    re!(r"\n|[,;:=]|\.(?: |$)| - | -- | -$|^- |->")
        .split(&cut)
        .map(|p| {
            p.trim()
                .trim_start_matches(['.', '-', ' '])
                .trim()
                .to_owned()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

/// "Reply with the integer only", "the final value of out as JSON".
fn reply(part: &str) -> bool {
    // "Write that list out as JSON", "set it down".
    let part = &*re!(r"\b(write|hand|set|put|type|copy) (it|them|(?:that|those|the)(?: [a-z]+)?) (?:out|down|over)\b").replace(part, "$1 $2");
    form!(
        "^(?:", LEAD, "(?:(?:", GIVE, "|", NEED, "|", YOURS, ")(?: (?:me|us|back|out|down|up|over|through|in full))*(?: |$))?",
        "(?:", ADVERB, " )*(?:(?:with|in|as|using|by|to|of|for|at) )?(?:", ADVERB, " )*(?:", DET, " )?(?:", ADVERB, " )*(?:", DET, " )?(?:(?:", ADJ, "|", DET, "|", ADVERB, ") )*(?:", HEAD,
        "(?: (?:or|and) (?:", DET, " )?(?:", ADJ, " )*", HEAD, ")?(?: of (?:", ADVERB, " )*(?:", DET, " )?(?:(?:", ADJ, "|", DET, ") )*(?:", HEAD, "|P|expression|statement|call|query|[a-z-]+s))*)?(?: ?", TAIL, "(?: |$))*",
        "|", LEAD, TAIL, "(?: ", TAIL, ")*)$",
    )
    .is_match(part)
        && !re!(r"^(?:(?:and|then|also|now|just|only|please|so) )*(?:(?:use|make|put|set|take|separate|let|get|include|see|keep|leave|pick|choose|select|evaluate|find|determine)(?: (?:it|that|them|this|those|these|all|both|each|one|two|three|\d+))?|(?:give|show|send|tell|name|write|return|print|say|report)(?: (?:this|these|all|both|each|one|two|three|\d+))?)$").is_match(part)
        && !re!(r"\b(?:number|count|amount|total|sum|names?|kind|type|length|order) of\b").is_match(&re!(r"\bnumber of the (?:\w+ )?(?:option|choice|candidate|answer)\b|\border of P\b").replace(part, ""))
        || re!(r"^(?:please|exactly|exact|only|digits|json|bare)$").is_match(part)
}

/// "Do not write anything else", "leave everything else out", "add nothing".
fn hushes(part: &str) -> bool {
    form!("^", LEAD, r"(?:(?:do not|don't|never) (?:write|add|include|say|send|give|put|print|attach|return)(?: (?:it|them))?(?: (?:anything|any|an?|the|other|else|further|extra|more|additional|kind of|between|in|inside))*(?: (?:text|words?|explanations?|comments?|commentary|prose|quotes|quotation marks|formatting|markdown|labels?|reasoning|working|steps))?(?: (?:besides|around|before|after|to) (?:it|that|them))?",
        r"|(?:add|write|say|send|include|give|put) (?:nothing|no more)(?: (?:else|more|further|than that|besides|around it|to it))*",
        r"|(?:including|include|keep|keeping|with) (?:the|a|any) (?:leading )?(?:minus |plus )?sign(?: if (?:it has one|there is one|any|needed))?",
        r"|(?:leave|leaving) (?:out )?(?:everything|anything|all) else(?: out)?",
        r"|(?:that's|that is|this is) (?:all|everything|what|the (?:whole |only )?(?:answer|reply|thing|part)) (?:that )?(?:i|we) (?:want|need|ask for|am after)",
        r"|(?:and )?no (?:other|extra|further|additional|more) (?:output|text|words?|prose|comments?|commentary|explanation|characters?|formatting)(?: (?:please|at all|around it|needed|wanted))?",
        r"|(?:the )?(?:(?:upper and lower|lower and upper|upper or lower) case|case|capitals|capitali[sz]ation|spacing|spaces|punctuation|(?:the )?order)(?: and (?:spacing|spaces|punctuation|case|order))? (?:matters?|counts?|is important|are important)",
        r"|nothing else (?:should|must|may|is to|shall|can) (?:be|appear|go|stand) in (?:your|the) (?:reply|answer|response))$").is_match(part)
}

/// Why the answer is wanted, or where the asker is: "so I can check it".
fn reason(part: &str) -> bool {
    form!("^(?:", r"(?:so|as|since|because) (?:that )?(?:i|we|my|our|they|he|she)\b[a-z' ]*|(?:i'm|i am|we're|we are) (?:on|in|at|writing|preparing|checking|doing|making) [a-z' ]+|(?:i|we) (?:want|need|have) to (?:paste|copy|check|compare|file|show|read|put) (?:it|this|that) [a-z' ]+|(?:i|we|they|he|she) (?:have|has) no L (?:here|at hand|installed|around|handy)|(?:in|by|through) which [a-z' ]+)$").is_match(part)
        && part.split(' ').count() <= 12
        && !changes(part)
        && !reaches(part)
        && !obliges(part)
}

/// "What does the program print", "which rows come back".
fn question(part: &str, marked: bool) -> bool {
    if marked && re!(r"^(?:W )?(?:T|P|it) (?:is|holds|contains|equals|prints|returns) (?:which|what)(?: \w+)?$").is_match(part) {
        return true;
    }
    let body = form!(
        "^(?:",
        LEAD,
        r"(?:(?:W|(?:in|under|with|for|given|according to|by|from|on|using|per) (?:P|L)|by T|quick one|",
        GIVE,
        r"(?: me| us| down| out)?|i(?: also)? (?:want|need|would like|wonder|have)(?: to (?:know|see|learn|say|tell))?|let me know|find out|the question is|you|exercise) )*)*((?:(?:to|in|at|on|by|from|into|for) )?(?:what|which|how|who|where|whose|what's|whats)\b.*)$"
    );
    let Some(asked) = body.captures(part).and_then(|c| c.get(1)) else {
        return false;
    };
    // "What counts is the sum" asks nothing.
    let plain = form!(
        r"^(?:(?:what|who|where|whose|how)(?:'s| is| are| does| do| did| will| was) |what's |whats |(?:which|how) |(?:to |in |at |on )?what (?:(?:single|exact|two|three|four|five|six|\d+|final) )*(?:numbers?|integers?|strings?|lines?|text|values?|list|array|object|dict\w*|rows?|output|result|json|names?|ids|total|word|letters?|order) )"
    );
    if !marked && asked.as_str() == part && !plain.is_match(asked.as_str())
        || re!(r"\bhow many (?:there|are|is|in)\b|\bhow many(?: of (?:them|these|those|it))?$")
            .is_match(asked.as_str())
    {
        return false;
    }
    // "Tell me what comes next" asks for something the program never says.
    let anchored = !re!(r"^what (?:comes|follows|happens|goes) W").is_match(asked.as_str()) && re!(r"\b(?:[TPLWOG]|print\w*|outputs?|log(?:s|ged)|writes?|written|returns?|returned|results?|stdout|console|evaluates?|holds?|contains?|produces?|displays?|displayed|shows?|shown|ends?\s+up|comes?\s+(?:out|back)|emits?|emitted|yields?|computes?|delivers?|gives?|left|appears?|answer|correct|right|completes?|replaces?|belongs?|fits?|called|works?|finish(?:es)?|fills?|does (?:that|this|so)|which letter|what that (?:array|object|list)|(?:do|will|would) (?:i|you|we|he|she|they) (?:get|see)|makes? (?:it|P) do (?:so|that|this)|on (?:that|this|the) (?:line|screen|terminal)|which (?:joins?|expressions?|conditions?|operators?|clauses?|order by clause|replacements?|bounds?|body|arguments?|patch|call|keys?))\b|^(?:what (?:is|are) (?:it|they|that|those|(?:that|the) (?:string|line|text|list|array|number))|what does it say|(?:in )?which (?:ones?|two|three|four|five|line is it|order(?: are they [a-z]+)?))\??$").is_match(asked.as_str());
    // Part of the result, its form or the workings is not the result.
    let partial = re!(r"\b(?:first|second|third|fourth|middle|half|halfway|square|cube|root|binary|hex\w*|octal|rounded|type|as an? (?:word|percentage|fraction)|other way|often|long|should it|start|round|run|share|average|mean|median|difference|product of|sum of|we owe)\b|\b(?:do|work)$").is_match(asked.as_str())
        || marked && re!(r"\bthe [a-z]{3,}est (?:number|value|digit|letter|thing|one|line|word|item)\b").is_match(asked.as_str());
    if !anchored || partial {
        return false;
    }
    // What follows the program in a question says where or how, not more:
    // "what does it print with its letters scrambled" asks for something else.
    let after = asked
        .as_str()
        .rfind(" P ")
        .map_or("", |i| &asked.as_str()[i + 3..]);
    let after = re!(r"^(?:\w+ )?(?:print|output|log|return|show|write|display|produce|give|report|hold|contain|deliver|yield|emit|leave|evaluate to|end up with|come to|send|put|make|do|build)s?\b ?").replace(after, "");
    let adds = re!(r"^(?:with|as|by|for|and|but|plus|per|every|over|above|below)\b")
        .is_match(&after)
        && !re!(r"\b[TPLWG]\b").is_match(&after);
    if adds && !form!("^", TAIL, "(?: ", TAIL, ")*$").is_match(&after) {
        return false;
    }
    let rest = re!(r"\bW\b|\b(?:in|with|by|from|for|under|to|of|on) (?:P|L|T|G)\b")
        .replace_all(asked.as_str(), " ");
    !re!(r"\b(?:when|once|after|before|until|unless|if|while|without|with|except|then|but|instead|plus|minus|again|also|than|twice|had|would have)\b").is_match(&rest)
}

/// "Read the program carefully".
fn inspects(part: &str) -> bool {
    form!("^(?:without (?:actually )?(?:running|executing) (?:it|P)|", LEAD, r"(?:(?:can|could|will|would) you )?(?:help me )?(?:read|trace|run|study|consider|follow|evaluate|execute|examine|look at|go through|work through|work out|step through|take|unpack|see|check|think about|paste|test|try|here is|here's|here are|given(?: is)?)(?: (?:through|into|out|over))? (?:P|L|it|this|T|the exception handling|a js console)(?: (?:carefully|closely|slowly|by hand|through|step by step|for me|once|below|(?:in|under|with|through|on) (?:L|P)|W))*)$").is_match(part)
}

/// A language or version, or how the program is run.
fn tag(part: &str) -> bool {
    re!(r"^(?:(?:in|with|under|using|for|on|run in|run with|it is|it's|that's|this is|runs on|it runs on|it is to be executed with|semantics|node|nothing exotic|all|again|P is|P is in|P is executed by|P is run (?:in|by|with)|P is written in|and|of course|obviously|by the way|btw|one line|expected|just|code|quiz|a|js console) ?)*(?:L|tables|query|semantics)?(?: (?:semantics|code|only|here|again|ofc|console|quiz|interpreter|W|run))*$").is_match(part)
}

fn requests(text: &str) -> bool {
    // "For a slide on words I need the final list" says what it is for.
    let aim = re!(r"^for (?:an?|my|our|the) ([a-z' -]{3,40}?) i (?:need|want)\b").captures(text);
    let aimed = aim
        .filter(|c| {
            !pointing(&c[1].replace(" on ", " "))
                && !measures(&c[1])
                && !changes(&c[1])
                && own(&c[1]) > 0
        })
        .map(|c| c.get(1).map_or(0, |m| m.end() + 1));
    let text = &text[aimed.unwrap_or(0)..];
    if re!(r"^in (?:words|pairs|letters|capitals|figures)\W*$|\buse (?:the |a )?(?:one|two|three|four|five|six|seven|eight|nine|ten|\d+) (?:for|as|in)\b").is_match(text) {
        return false;
    }
    let parts = parts(text);
    let asks = parts.iter().any(|p| question(p, text.contains('?')));
    // A second question is held to the same form as the first.
    let second = re!(r"\band (?:(?:by|in|on|to|from|at) )?((?:what|which|how|who|where)\b.*)$")
        .captures(text);
    if second.is_some_and(|c| {
        c[1].split(" and ")
            .all(|q| !question(q, true) && !re!(r"\b[TPLWG]\b").is_match(q))
    }) {
        return false;
    }
    // "Which patch makes each callback double its argument and add its index"
    // tells what the patch does.
    let effect =
        asks && form!(r"^(?:in L, )?which .*\b", PIECE, r"\s+(?:makes?|lets?)\b").is_match(text);
    let chosen = |p: &str| {
        form!("^", LEAD, r"(?:pick|choose|select|find|give) (?:the )?(?:right|correct|valid|working|fitting) (?:one|", PIECE, ")$").is_match(p)
    };
    parts.iter().any(|p| asks || !reason(p))
        && parts.iter().enumerate().all(|(i, p)| {
            effect || reply(p) || hushes(p) || reason(p) || chosen(p) || question(p, text.contains('?')) || inspects(p) || tag(p)
                // "Which defaults, holes and rest elements" lists its nouns.
                || asks && text.contains('?') && parts[i..].iter().any(|p| re!(r"\b[TPLWG]\b").is_match(p)) && !re!(r"\b(?:and|but|then|it|them|that|those|these|the|each|every|all|both|one|not|no|again|twice|more|less|double[ds]?|half|halve[ds]?|reversed?|rounded|sorted|squared?|tripled?|negated?|added|dropped|removed|skipped|plus|minus|times)\b").is_match(&re!(r"^and | what .*").replace(p, ""))
        })
}

/// "Exercise 7.1 (multiple choice)", "Hi all", "From the quiz".
fn label(text: &str) -> bool {
    let bare = text
        .trim_end_matches(['.', '!', '?', ',', ';', ' ', ':', '-', '^'])
        .trim_start_matches(['^', '-', ' ', ':', '.', ',']);
    let bare = bare.replace(',', "");
    let bare = re!(r"\s+").replace_all(&bare, " ");
    const NUMBERED: &str = r"(?:exercise|question|example|ticket|puzzle|quiz|listing|item|problem|section|chapter|page|figure|lesson|card|clue|slide|no|q|ex)\.? ?#?\d+(?:\.\d+)*[a-z]?";
    bare.is_empty()
        || form!("^(?:", NUMBERED, r"|(?:(?:that|this|it) is )?L|multiple choice|P|you are given|we are given|you have|quick one|hi|hey|hello|good (?:morning|evening|afternoon)|greetings|all|there|everyone|team|folks|thanks|thank you|cheers|many thanks|in advance|so much|for (?:your|the|any) help| )+$").is_match(&bare)
        || occasion(&bare)
}

/// Who sent the program, where it was found and what it is for.
fn occasion(text: &str) -> bool {
    let place = form!(
        r"^(?:(?:P|this|it|this one|here)(?:'s| is| was| comes| came) (?:only |just |a )?|just )?(?:(?:hi|hello|hey) )?(?:(?:a )?(?:quick |little |small |short )*(?:one|question|something|quiz|puzzle|trivia|favour|warm-up)(?: again)? )?(?:for|from|by|on|at|about|sent by|written by|courtesy of) (?:(?:a|an|the|my|our|his|her|their|today's|tonight's|this) )?([a-z][^.;:]*)$"
    );
    let found = re!(
        r"^(?:i|we|he|she|they|students|(?:a|my|our|his|her|this|the|some)(?: [a-z]+){1,2}|someone(?: (?:on|in|at|from) [a-z]+(?: [a-z]+)?)?) (?:found|came across|got|wrote|saw|spotted|copied|received|asked (?:me|us) about|was sent|were sent|picked up|sent (?:me|us)|gave (?:me|us)|showed (?:me|us)|brought|shared) (?:this|it|P)((?: [a-z'-]+){0,9})$"
    );
    let Some(rest) = place
        .captures(text)
        .or_else(|| found.captures(text))
        .and_then(|c| c.get(1))
    else {
        return false;
    };
    let rest = rest.as_str();
    let rest = rest.trim_start();
    (own(rest) >= 1 || rest.is_empty() && !text.starts_with("the "))
        && rest.split(' ').count() <= 9
        && !reaches(rest)
        && !changes(rest)
        && !measures(rest)
        && !re!(r"\b(?:is|are|was|were|has|have|had|gets?|does|do|did|goes|go|comes?|runs?|can|will|would|must|should|one|ones|it|them)\b").is_match(rest)
        && !re!(r"^(?:for|from|by|on|at) .*\b(?:two|three|four|five|six|seven|eight|nine|ten|\d+|years?|months?|days?|hours?)\b").is_match(text)
}

/// "Subnet arithmetic, Python 3": a title, with no one who does anything.
fn title(text: &str, raw: &str, numbered: bool) -> bool {
    raw.split(' ').count() <= if numbered { 6 } else { 8 }
        && own(raw) >= 1
        && (numbered || re!(r"\b[LP]\b").is_match(text) || re!(r"\b(?:closures?|generators?|decorators?|recursion|scopes?|slic(?:es|ing)|formatting|hierarchy|inheritance|coercion|functions|destructuring|hoisting|iterators?|comprehensions?|exceptions|regex|bitmask|state\s+machine|evaluator|parser|interpreter|helper|prep|quiz|puzzle|trivia|kata|homework|interview)\b").is_match(raw) && !re!(r"^(?:the|an?|my|our|his|her|its|this|each|every)\b").is_match(raw))
        && !raw.contains('?')
        && !re!(r"^P |^L [a-z]+s\b").is_match(text)
        && !changes(raw)
        && !measures(raw)
        && !reaches(raw)
        && !obliges(raw)
        && !form!("^", GIVE, " ").is_match(raw)
        && !re!(r"\b(?:is|are|was|were|be|has|have|had|does|do|did|gets?|it|them|this|that|these|those|they|he|she|you|i|we|with|if|when|except|but|not|no)\b").is_match(raw)
}

/// Whether a sentence tells of something being taken out, added, turned
/// round or done over.
fn changes(text: &str) -> bool {
    re!(r"(?x)\b(?:left\s+(?:out|off|over)|leav\w+\s+(?:\w+\s+){0,2}out|tak(?:e|es|en|ing)\s+(?:\w+\s+){0,2}(?:out|away|off)|took\s+(?:\w+\s+){0,2}(?:out|away|off)|cross\w*\s+out|thr(?:ow|own|ew)\w*\s+(?:\w+\s+){0,2}(?:out|away)|struck|strik\w+|cut\s+out|cancel\w*
          |remov\w+|deduct\w*|withh\w+|tamper\w*|interchang\w*|negations?|complements?|\w+fold|ignor\w+|skip\w*|drop(?:s|ped|ping)?|omit\w*|exclud\w+|delet\w+|discard\w*|eras\w+|add(?:s|ed|ing)?|append\w*|prepend\w*|insert\w*|includ\w+\s+twice
          |doubl(?:es?|ed|ing)|tripl(?:es?|ed|ing)|halv(?:es?|ed|ing)|squared|squaring|negat(?:es?|ed|ing)|invert\w*|swap\w*|exchang\w+|revers\w+|flip\w*|mirror\w*|turned\s+(?:round|around|over)|replac\w+|chang\w+|alter\w*|modif\w+|edit(?:ed|s|ing)?|updat\w+|patch(?:ed|es|ing)
          |repeat\w*|redone|redo|restart\w*|start(?:s|ed)?\s+(?:over|again|at|from|with)|count(?:s|ed)?\s+(?:twice|double|for)|round(?:ed|s)?\s+(?:up|down|to)|multipl\w+|divid\w+|subtract\w*|increas\w+|decreas\w+|rais(?:es?|ed|ing)|lower(?:s|ed|ing)|shift\w*|mov(?:es?|ed|ing)|miss(?:es|ed|ing)?|lost|los(?:es|ing)|forg[eo]t\w*|mistak\w+|wrong\w*|typo\w*|misprint\w*|incorrect\w*|broken|faulty|bugs?|void|invalid
          |true|false|untrue|corrections?|corrected|out\s+of\s+date|outdated|obsolete|stale|crash\w*|halt\w*|abort\w*|hang\w*|fail\w*|unfinished|incomplete|partial|abridged|escap\w*|quits?|stripped|disqualif\w+|withdr[ae]w\w*|gone|vanish\w*|disappear\w*|stop(?:s|ped)?\s+(?:at|after|before|early|short)|counts?\s+as|(?:not|n't)\s+count|cheat\w*|lie[sd]?|lying|once\s+more|again|twice|extra|instead|except|without|but\s+not|not\s+all|no\s+longer|any\s*more|never\s+(?:run|runs|happens?|counts?)|other\s+way|sort(?:ed|s|ing)|rotat\w+|shuffl\w+|merg\w+|combin\w+|truncat\w+|shorten\w*|limit\w*)\b")
        .is_match(text)
}

/// Names for a part of the data or of the program.
const PART: &str = r"(?:numbers?|values?|items?|entries|entry|elements?|lines?|letters?|digits?|words?|characters?|results?|totals?|sums?|lists?|arrays?|strings?|steps?|rows?|columns?|figures?|counts?|names?|keys?|loops?|programs?|scripts?|code|rounds?|passes|terms?|ones?|parts?|amounts?|scores?|inputs?|outputs?|data|calls?|variables?)";
const RANK: &str = r"(?:first|last|second|third|fourth|fifth|next|final|previous|middle|other|others|two|three|four|five|rest|remainder|same|whole|smallest|largest|biggest|highest|lowest|greatest|longest|shortest|latter|former|opposite|reverse|one|ones|half|lot)";
const BE: &str = r"(?:is|are|was|were|has|have|had|gets?|got|be|been|being|counts?|does|do|did|don't|doesn't|didn't|isn't|aren't|wasn't|weren't|goes|go|comes?|must|should|will|would|can|could|may|might|needs?|belongs?|stays?|starts?|ends?|takes?)";

/// Whether a sentence points into the task: at its answer, at one of its
/// parts, or at something said elsewhere.
fn reaches(text: &str) -> bool {
    // A long sentence that brings its own things may refer back to them.
    let long = text.split(' ').count();
    let brings = re!(r"^(?:an?|two|three|four|five|six|seven|\w+ thousand|each\s+of\s+(?:two|three|four|five|six)|there\s+(?:is|are)|as\s+soon\s+as\s+an?|here|below|in\s+an?|over|take\s+every|start\s+with|keep|whatever)\s").is_match(text);
    let settled = long >= 14 && brings || long >= 12 && own(text) >= 4;
    // The answer, or what the reader is to do with it.
    re!(r"\b(?:the|this|that|your|its|my|final|correct|right|real|true|actual)\s+(?:\w+\s+)?(?:answers?|repl(?:y|ies)|responses?|outputs?|outcome|results?)\b|\b(?:answers?|repl(?:y|ies)|outputs?)\b").is_match(text)
        // One more, too many, twice as much.
        || form!(r"\b(?:", COUNT, r"|any|some|many|no|once|twice|a lot|a little|much|far|too|slightly)\s+(?:more|less|fewer|extra|additional|further|too\s+(?:many|few|much)|larger|smaller|bigger|higher|lower|longer|shorter|short|over)\b(?:\s+(?:than\s+(?:that|this|it|shown|stated|given|said|there)|is|are|was|were|at|in|to|of|on|for|", PART, r")|[\s.,;!]*$)").is_match(text)
        || form!(r"\banother\s+(?:one|", PART, r")\b|\bonce\s+(?:more|again)\b|\b(?:the|an)\s+other\s+way\b|\btwice\s+(?:as|that|the|this|over)\b|\b(?:half|double|triple|twice|ten times)\s+(?:of\s+)?(?:the|that|this|these|those|it|them|as)\b|\bas\s+(?:many|much|long|big|large|high)\s+(?:\w+\s+)?as\s+(?:that|this|it|before|shown|stated)\b|\b(?:an?|one|two|by)\s+(?:\w+\s+)?(?:tenth|third|quarter|fifth|half|percent)\s*(?:of|off|more|less|taken|higher|lower|extra|is|was|goes|[.,;!]|$)|\bper\s*cent\b|\d\s*%|\bon\s+top\b|\b(?:is|are|was|were|runs?|reads?|goes)\s+", COUNT, r"\s+\w+\s+(?:fast|slow|off|short|late|early|ahead|behind)\b").is_match(text)
        // Something that is there no more.
        || re!(r"\b(?:turned|sent|thrown|driven|given|taken|put|handed)\s+(?:away|back|out|off|home)\b|\btakes?\s+(?:an?|one|two)\s+\w+\s+(?:from|off)\b").is_match(text)
        // A run other than the one shown.
        || re!(r"\b(?:ran|run|runs|tried|started|executed|used|tested|called)\s+(?:it|this|that|them)\s+(?:with|on|twice|again|for|from|under|without|using|once|several|\w+\s+times)\b|\bsets?\s+(?:\w+\s+){1,3}to\b").is_match(text)
        || form!(r"\b", PART, r"\s+(?:from\s+)?(?:right\s+to\s+left|bottom\s+to\s+top|back\s+to\s+front)\b").is_match(text) && !form!(r"\b", PROGRAM, r"\b").is_match(text)
        // Said of every run, or on top of what the program knows.
        || re!(r"\b(?:as\s+well|too|also|(?:every|each)\s+time)\W*$|[;:]\s+it\s+(?:runs?|goes|starts?|ends?|stops?|counts?|reads?|begins?|was|has|should)\b").is_match(text)
        // What went wrong.
        || re!(r"\b(?:mistakes?|typos?|misprints?|slips?\s+in|errors?|wrongly|oversight)\b").is_match(text)
        // A further step, or a correction.
        || re!(r"^(?:maybe|perhaps|possibly|probably|presumably|apparently|supposedly|allegedly|sadly|unfortunately|luckily|fortunately|strictly|normally|rumou?r|word\s+has|legend|it\s+(?:turns|needs|wants|would|has\s+since)|then|also|next|but|however|actually|in\s+fact|in\s+truth|in\s+reality|really|instead|except|again|finally|and|or|plus|minus|not|besides|moreover|furthermore|additionally|afterwards?|after\s+(?:that|this|which|it)|before\s+(?:that|this|it)|this\s+time|on\s+second\s+thought|correction|oops|wait|no|yes|sorry|by\s+mistake|in\s+(?:reverse|total|all)|with\s+(?:that|this|it)|for\s+(?:that|this|it)|only|just|if|unless|suppose|assume|note|nb|ps|p\.s)\b").is_match(text)
        || !settled && refers(text)
}

/// Whether a sentence speaks of things that another sentence would have to
/// name: half of them, the first one, everything after that.
fn refers(text: &str) -> bool {
    // Half of them, each of these, the first one, the last is.
    form!(r"\b(?:half|some|most|all|none|one|two|three|four|both|each|every\s+one|any|many|few|several|either|neither|part|much|the\s+(?:first|last|second|third|rest|other|smallest|largest|sum|total))\s+of\s+(?:(?:them|it|which\s+(?:is|are))\b|(?:these|those|that|this)(?:[\s.,;:!]*$|\s*[.,;:]|\s+", BE, r"\b|\s+(?:in|on|at|to|from|with|twice|again|out|off|away|back|only|first|last|more|not|never)\b))").is_match(text)
        || re!(r"\bthe\s+(?:first|second|third|fourth|fifth|last|next|other|middle|previous)\s+ones?\b").is_match(text)
        || form!(r"\b(?:the|this|that|these|those|its)\s+(?:very\s+)?", RANK, r"(?:\s+", PART, r")?(?:\s+", BE, r"\b|[\s.,;:!]*$|\s*[,;:])").is_match(text)
        // Something of the task that is being changed or judged.
        || changes(text)
            && form!(r"\b(?:the|this|that|these|those|its|all|both|each|every|any|half|some|most|no|one)\s+(?:\w+\s+){0,2}?", PART, r"\s+(?:\w+\s+){0,3}?", BE, r"\b")
                .find_iter(text)
                // "A table of the numbers 1 to 16 gets" speaks of the table.
                .any(|m| !(m.start() > 12 && text[..m.start()].ends_with(" of ")))
        // A sentence or clause about "it", "everything", "nobody".
        || re!(r"(?:^|[,;:]\s+(?:and\s+|but\s+|so\s+|then\s+)?)(?:(?:half|all|none|nothing|nobody|no\s+one|everybody|both|any|anything|either|neither|not|the\s+(?:rest|two|others?|same))\b|everything\s+(?:[a-hj-z]|is\b|i[^n])|(?:some|most|ones?|two|three|four|five|many|several|few)\s+(?:of|is|are|was|were|do|does|did|has|have|had|gets?|got|should|must|will|goes|go|comes?|at|on|in)\b)").is_match(text)
}

/// Whether a sentence tells what ought to be done. The code of a finished
/// program is what it is.
fn obliges(text: &str) -> bool {
    re!(r"\b(?:should|must|ought|shall|let's|had\s+better|supposed\s+to|please|make\s+sure|(?:was|were)\s+(?:meant|intended)\s+to\s+(?:be|have)|be\s+careful|note\s+that|remember\s+that|bear\s+in\s+mind|keep\s+in\s+mind|you\s+(?:don't|do\s+not|need|have\s+to|can|may|will))\b|^(?:don't|do\s+not)\b").is_match(text)
}

/// Whether something is tacked on to a sentence that does more than it: ",
/// then double it", "(minus one)", "but in reverse".
fn tacked(text: &str) -> bool {
    const JOIN: &str = r"(?:[,;:()]\s*|\s-+\s+|\s(?:and|but|then|or)\s+)(?:(?:and|but|then|or|so|now|also|after\s+that|afterwards|please|just|rather|no|even)[,\s]+)*";
    const MORE: &str = r"\s+(?:it|them|that|this|these|those|the|an?|one|two|three|four|five|six|seven|eight|nine|ten|\d+|by|off|out|away|up|down|again|each|every|all|both|half|any|once|twice|from|to|on)\b";
    const DO: &str = r"(?:double|halve|triple|add|subtract|multiply|divide|swap|skip|drop|leave|take|reverse|round|sort|square|negate|remove|delete|ignore|flip|turn|change|replace|increase|decrease|raise|lower|repeat|move|cut|append|insert|omit|exclude|truncate|count|convert|translate|capitali[sz]e|sum|average|invert|rotate|shift|keep|make|do|run|start|go|stop)";
    // "Leave out everything else" is about the reply.
    let text = re!(r"\b(?:leave|leaving)\s+(?:out\s+)?(?:everything|anything|all)\s+else(?:\s+out)?\b|\bkeep\s+the\s+(?:minus|plus)?\s*sign\b|\b(?:base|digit)\s+minus\s+\w+").replace_all(text, "");
    re!(r"\bor\s+rather\b|\bonce\s+more\b").is_match(&text)
        || form!(JOIN, DO, MORE).is_match(&text)
        || form!(JOIN, r"(?:(?:doubled|halved|tripled|squared|reversed|sorted|rounded|negated|mirrored|inverted|capitali[sz]ed|translated|multiplied|divided|increased|decreased|backwards?|upside\s+down|ten\s*fold)\b|(?:minus|plus|times)\s+(?:the|one|two|three|four|five|ten|\d+)\b|in\s+(?:words|reverse|hex\w*|binary|capitals|upper\s*case|lower\s*case|percent|roman|french|english|german|spanish|descending|ascending|the\s+(?:opposite|reverse))\b|as\s+an?\s+(?:percentage|fraction|ratio|word|negative|sum|total)\b|(?:one|two|three|ten|\d+|a\s+\w+)\s+(?:higher|lower|more|less|fewer|larger|smaller)\b|half\s+of\b|each\s+(?:one|of\s+them)\s+\w+ed\b|except\b|excluding\b|without\s+(?:the|its|any)\s+(?:first|last|zeros?|second)|not\s+(?:counting|including|the)\b|(?:only|with)\s+(?:the\s+)?(?:first|last|second|other)\b|the\s+(?:opposite|reverse|other|(?:first|second|third|last|next|previous)(?:\s+ones?)?(?:\s+(?:is|was|does|before|after)\b|\s*[.?!,;)]|$))|what\s+would\b)").is_match(&text)
        || re!(r"\s(?:times|plus|minus)\s+(?:the\s+(?:next|last|first|second|other)|one|two|three|four|five|ten|\d+)(?:\s+ones?)?\s*[.?!;,)]*$|\s(?:without|except(?:\s+for)?|excluding|including)\s+(?:the\s+)?(?:zeros?|ones?|first|last|second|others?)\b[\s\w]{0,12}[.?!;,)]*$").is_match(&text)
}

/// "A spare has to be deducted": something is still to be done.
fn owed(text: &str) -> bool {
    let due = re!(r"\b(?:must|should|(?:has|have|had|needs?|ought|is|are|yet|still|remains?)\s+to)\s+be\s+(?:\w+ly\s+)?(\w+(?:\s+(?:out|off|away|in|up|down))?)").captures(text);
    due.is_some_and(|c| {
        changes(&c[1])
            || re!(r"^(?:taken|put|counted|paid|written|read|set|given)\b").is_match(&c[1])
    })
}

/// Whether a request goes on after its question: "and tack a zero on", "or its
/// mirror image", "multiplied by six", "on the assumption that ...".
fn trails(text: &str) -> bool {
    let text = &*re!(r"\bleave out (?:everything|anything|all) else\b|\b(?:row|line|character|letter|word) by (?:row|line|character|letter|word)\b").replace_all(text, "");
    let joined = re!(
        r"(?:\b(?:and|or|but|then)\s+|[,;(-]\s+(?:and\s+|or\s+|but\s+|then\s+)?)([a-z']+)\s+(it|its|them|that|the|an?|one|two|three|four|five|six|seven|eight|nine|ten|\d+|up|down|off|on|out|by)\b"
    );
    let safe = re!(
        r"^(?:what|which|how|who|whose|where|is|are|in|of|on|at|for|with|as|by|from|to|under|that|the|an?|and|or|so|if|when|once|after|exactly|just|nothing|each|every|one|two|three|four|five|six|both|all|give|write|reply|answer|print|prints|show|name|list|list's|return|returns|does|do|did|has|have|can|will|would|should|please|tell|say|state|report|separate|separated|copy|send|put|use|output|respond|choose|pick|select|run|it|i|we|you|this|these|those|not|no|only|according|given|assuming|using|written|including|holding|containing|expressed|formatted|wrapped|joined|trace|read|work|pick|find|call|called|named|keeping|submit|quote|that's|it's|i'm|item)$"
    );
    // "Which patch makes each callback double its argument and add its index"
    // tells what the patch does.
    let effect = form!(r"(?:^|, )which .*\b", PIECE, r"\s+(?:makes?|lets?)\b").is_match(text);
    // ", padded to eight characters" works on the result, ", separated by
    // commas" writes it down.
    let shaped = re!(r"[,;(-]\s*(\w+ed)\s+(?:to|by|with|from|in|at|over|against)\b").captures_iter(text).any(|c| !re!(r"^(?:separat|format|wrapp|join|express|deliver|return|print|order|call|nam|display|report|bas|execut|quot|enclos)ed$").is_match(&c[1]));
    let supposed = re!(r"\b(?:in|to|as)\s+base\s|\braised\s+to\b|\bwith\s+(?:\w+\s+){1,4}(?:off|out|away|added|removed|missing|swapped|gone)\b|\bonce\s+(?:you|we|one|i)\b|[,;(-]\s*(?:assuming|supposing|provided|granted|given\s+that|if)\b|\bhow\s+(?:far|much\s+more|many\s+more|close)\b|\bby\s+how\b|\bplus\s+an?\s|,\s*(?:an?|one|two|three)\s+\w+\s+(?:earlier|later|before|after|on|back|further|higher|lower)\b|\band\s+(?:which|what)\s+(?:is|are)\s+(?:the\s+)?\w+\s+(?:ones?|out)\b|\bwith\s+(?:its|their|the|all|every|each)\s+[\w\s]*\w(?:ed|en)\W*$|\bas\s+(?:\w+ed|\w+en|read|told|understood)\s+by\s+(?:an?|some\w+|the)\b|,\s*every\s+(?:other|second|third)\b").is_match(text);
    let unit = re!(r"\b(?:expressed|written|given|stated|measured|counted)\s+(?:in|as)\s+(?:an?\s+)?([a-z]+)").captures(text).is_some_and(|c| !re!(r"^(?:json|digits?|figures?|decimals?|plain|python|javascript|js|sql|one|the|order|numerals?|text|numbers?|integers?|words?|string|list|array|object|bare|valid|full|that|this|its|raw|single)$").is_match(&c[1]));
    shaped || supposed || unit || !effect && joined.captures_iter(text).any(|c| !safe.is_match(&c[1]))
        || re!(r"\bor\s+(?:its|the\s+(?:opposite|reverse|mirror))\b|[,;(-]\s*(?:less|plus|minus|times|only)\s+[a-z]+[\s)?.!]*$|\b(?:multiplied|divided|increased|decreased|reduced|raised|bumped|squared|lowered)\b(?:\s+up|\s+down)?(?:\s+by|\s+to|[\s)?.!]*$)|\(its\s|\bwhen\s+\w+\s+(?:goes|is|are|gets?)\s+(?:off|out|away|added|taken|removed)\b|\bon\s+the\s+assumption\b|\b(?:supposing|assuming|provided|granted)\s+(?:that\s+)?(?:it|the|there|we|you|one|an?)\b").is_match(text)
}

/// Whether a sentence speaks of amounts, order or direction, as one about
/// the data of a program would.
fn measures(text: &str) -> bool {
    // Turns of phrase that hold such a word and mean none of it.
    let text = re!(r"\b(?:one\s+(?:after|by)\s+(?:another|one)|one\s+at\s+a\s+time|in\s+turn|now\s+and\s+then|trips?\s+\w+\s+up|base\s+minus|plus\s+an?|(?:smaller|larger|bigger|lower|higher)\s+than\s+expected|sooner\s+or\s+later|hand(?:s|ed|ing)?\s+out|(?:pile|line|queue)[sd]?\s+up|pairs?\s+up|(?:before|after)\s+(?:every|each)\s+[a-z]+|(?:in|on|from)\s+an\s+old\s+[a-z]+|\w*(?:quest|harvest|forest|guest|interest|honest|contest|chest|west|nest)s?)\b").replace_all(text, "");
    re!(r"\b(?:more|less|fewer|extra|half|halves|double|twice|once|later|earlier|before|after|afterwards|again|else|round|around|turns?|over|everything|nothing|everyone|anything|free|minus|plus|percent|upwards?|downwards?|backwards?|forwards?|sideways|bottom|top|first|second|third|fourth|fifth|sixth|last|next|previous|final|former|latter|opening|closing|close|start|end|reverse|opposite|other|others|up|off|out|away|back|old|older|new|newer|wrong|signs|(?:the|a|its|minus|plus)\s+sign|rules|zero|too|instead|also|already|yet|still|not|but|both|either|as\s+well|early|late|best|worst|odd|even|appl(?:y|ies)|account|ascending|descending|short|longer|shorter|higher|lower|larger|smaller|bigger|[a-z]{3,}est|most|least|whole|part|pieces?|empty|gone|left|enter(?:s|ed)|read(?:s)?\s+as|treats?\s+[\w\s]+\s+as|counts?(?:\s+(?:as|for|from|only)|[.!]?$)|(?:the|an?)\s+(?:zero|one|two|three|four|five|six|seven|eight|nine|ten))\b|\balong[.!]?$").is_match(&text)
}

/// Whether a sentence opens as an order to the reader does: with a verb and
/// no one who does it.
fn orders(text: &str) -> bool {
    if form!("^", LANG, r"(?: |'|$)").is_match(text) {
        return false;
    }
    let first = re!(
        r"^(?:please |kindly |now |then |so |and |always |never |do not |don't |just |only )*([a-z][a-z'-]*)(?: ([a-z][a-z'-]*))?(?: ([a-z][a-z'-]*))?"
    );
    let Some(c) = first.captures(text) else {
        return false;
    };
    let word = |i: usize| c.get(i).map_or("", |m| m.as_str());
    let (one, two, three) = (word(1), word(2), word(3));
    let starts = re!(
        r"^(?:an?|the|this|these|those|some|several|many|few|every|each|my|our|his|her|their|its|i|we|he|she|they|it|there|here|below|above|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|twenty|thirty|forty|fifty|hundred|thousand|in|on|at|over|under|from|for|with|during|as|when|while|whenever|whoever|whatever|wherever|to|by|through|between|among|long|once|every|since|because|although|though|behind|inside|outside|near|across|around|until|after|before|no|today|yesterday|sometimes|usually|half)$"
    );
    if starts.is_match(one) || one.contains('\'') || one.contains('-') {
        return false;
    }
    // "Floor tiles, laid by hand" is a heading.
    if re!(r"^[a-z]+ [a-z]+s, (?:laid|made|sold|kept|built|written|[a-z]+ed)(?: (?:by|in|on|at|for)\b|\W*$)").is_match(text) && !changes(text) {
        return false;
    }
    // "Children stand", "stripping the vowels", "print jobs arrive".
    let many = |w: &str| {
        w.ends_with('s') && !w.ends_with("ss") && w.len() > 3
            || matches!(
                w,
                "people"
                    | "children"
                    | "men"
                    | "women"
                    | "mice"
                    | "geese"
                    | "sheep"
                    | "nulls"
                    | "data"
            )
    };
    let article = re!(
        r"^(?:an?|the|this|that|these|those|it|them|every|each|all|both|any|one|two|three|out|up|off|down|away|back|over|in|on|to|from|with|by|for)$"
    );
    if many(one) || one.ends_with("ing") || one.ends_with("tion") || one.ends_with("ion") {
        return false;
    }
    if many(two) {
        // "Double prices first" is an order, "print jobs arrive" is not.
        let acts = re!(
            r"^(?:are|were|is|was|have|had|get|come|came|go|went|arrive[ds]?|pile[ds]?|of|for|make|do|did|behave[ds]?|need|want|that|which|who|on|in|at|from|with|repeat|grow|grew|cross|follow|line|move)$"
        );
        return !acts.is_match(three) || changes(one);
    }
    article.is_match(two) && !re!(r"^(?:coercion|music|money|work|time|weather|traffic|water|snow|rain|bread|life|trouble)$").is_match(one)
        || !re!(r" (?:is|are|was|were|has|have|had|gets?|does|did|can|will|[a-z]+(?:s|ed)) ").is_match(text)
}

/// Whether a sentence holds a number that the program does not. A range
/// ends one past the last number it counts.
fn strange(text: &str, code: &str) -> bool {
    let text = re!(r"(\d)[,_](\d{3})\b").replace_all(text, "$1$2");
    let known = re!(r"\d+")
        .find_iter(code)
        .map(|n| n.as_str())
        .collect::<std::collections::HashSet<_>>();
    let odd = re!(r"\b\d+\b(?:-[a-z]+)?").find_iter(&text).any(|n| {
        let Ok(n) = n.as_str().parse::<u64>() else {
            return false;
        };
        ![n, n + 1]
            .iter()
            .any(|n| known.contains(n.to_string().as_str()))
    });
    odd
}

/// A sentence that introduces something of its own.
fn scene(text: &str, code: &str, gap: bool) -> bool {
    let own = own(text);
    let long = text.split(' ').count() > 10;
    // A program or its language in the sentence sets the scene as well.
    let near = form!(r"\b(?:", LANG, "|", PROGRAM, r"|call\s+to)\b").is_match(text);
    // "This JS snippet doubles the marks above three" sums the program up.
    let sums = form!(
        r"^this\s+",
        LANG,
        r"\s+",
        PROGRAM,
        r"\s+[a-z]+s\s+the\s+[a-z]+s\b"
    )
    .is_match(text)
        && !reaches(text);
    let asks = own < 4
        && text.contains('?')
        && re!(
            r"^(?:and |or |but )?(?:what|which|who|whose|how|where|why|when|is|are|does|do|did)\b"
        )
        .is_match(text);
    let header = re!(r"^(?:hint|twist|rules?|conditions?|assumptions?|corrections?|erratum|update|bonus|caveat|exception|warning|careful|beware|catch|remember|reminder)\s*[:,]").is_match(text);
    // What somebody needs, and what is asked for politely, is no story.
    let wants = own < 5 && re!(r"^(?:i|we|you)(?:'\w+)?\s+(?:\w+\s+)?(?:need|want|require|expect|prefer|like)\s+(?:the|that|this|it|its|them|an?|one|two|three)\b|^(?:please|kindly|pls)\b|^(?:whatever|whichever|what)\s+(?:is|was|it|stands|comes|appears|you)\b").is_match(text) && !near;
    if asks
        || header
        || wants
        || owed(text) && !near
        || re!(r"\b(?:was|were)\s+(?:meant|intended)\s+to\s+(?:be|have)\b").is_match(text)
        || own == 0
        || own == 1 && !long && (!near || changes(text) && !sums)
        || orders(text)
        || reaches(text)
    {
        return false;
    }
    // Of a program itself, only what it does is told.
    if own < 4 && form!(r"^(?:this|the|that|my|our|his|her|their)\s+(?:[\w.]+\s+){0,4}?", PROGRAM, r"\s+(?:\w+\s+)?(?:is|are|was|were|has\s+been|had|will|would|can|could|may|might|does|did)\b").is_match(text) {
        return false;
    }
    // In a short sentence a change or a pointer weighs more than its scene.
    if own < 4 && !(gap && near) && re!(r"^(?:the|this|that|these|those|its)\s+(?:\w+\s+){1,2}(?:is|are|was|were|has\s+been|have\s+been)\s").is_match(text)
        || own < 2 && long && form!(r"^(?:this|the|that|my|our|his|her|their)\s+(?:[\w.]+\s+){0,3}?", PROGRAM, r"\b").is_match(text)
    {
        return false;
    }
    // "The loop variable begins at two", "the operator was a slash".
    if own < 4 && !long && re!(r"\b(?:the|this|that|its)\s+(?:\w+\s+)?(?:variables?|operators?|constants?|index(?:es)?|counters?|arguments?|parameters?|comments?|conditions?|comparisons?|indentation|operands?|brackets?|assignments?|branch(?:es)?|literals?)\s+(?:\w+ly\s+)?(?:is|are|was|were|has|had|begins?|starts?|ends?|goes|runs?|counts?|should|must|holds?|equals?|reads?|says?|takes?|gets?|sits?|stands?)\b").is_match(text) {
        return false;
    }
    // An order may follow a comma: "whenever it is even, start afresh".
    if re!(r"[,;:]\s+(?:then\s+|just\s+|so\s+|please\s+|and\s+)?(?:start|begin|take|add|give|use|drop|skip|stop|make|put|round|double|halve|count|read|go|try|keep|leave|remove|ignore|subtract|multiply|divide|reverse|swap|turn|do|don't|run|repeat|change|replace|write|print|reply|answer|treat)\s+(?:it|them|that|this|the|an?|one|two|three|\d+|out|off|again|afresh|over|at|with|from|by|up|down|to|for)\b").is_match(text) {
        return false;
    }
    // "A queue serves the smallest ticket first" tells how such a queue works.
    let fresh = if own > 1 {
        re!(r"^(an?\s.*)\bthe\s+[a-z]+est\s+[a-z]+\s+first\b").replace(text, "$1")
    } else {
        text.into()
    };
    let text = &*fresh;
    let pointed = re!(r"\b(?:the|its|their)\s+(?:first|second|third|last|next|other)\s+[a-z]+\s+(?:below|above|here)\b").replace_all(text, "");
    let made = form!(r"\ban?\s+", LANG, r"\s").is_match(text);
    let within = text.split(' ').count() <= 10;
    // To sort, merge or turn things is a program's daily work.
    let duty = if near && own > 1 || own > 2 {
        re!(r"\b(?:sort|rotat|shuffl|merg|combin)\w*\b").replace_all(text, "")
    } else {
        text.into()
    };
    // "It runs on a machine that wraps at eight", "we play with two jokers",
    // "she retyped the list".
    let tells = re!(r"^it\b").is_match(text) || !near && re!(r"^(?:i|we|you|they)\b.*\b(?:one|two|three|four|five|six|seven|eight|nine|ten|\d+)\b").is_match(text)
        || !near && re!(r"\b(?:the|this|that|these|those)\s+(?:list|array|string|numbers?|values?|rows?|lines?|data|digits?|letters?|total|sum|count|input|table|column|words?)\b").is_match(text);
    // A patch question often tells what happens too soon or to old data.
    let timed = if gap && near {
        re!(r"\b(?:old|before|after)\b").replace_all(&pointed, "")
    } else {
        pointed.clone()
    };
    // "The tank leaks a litre each hour" gives an amount for a known thing.
    let rated = !near && re!(r"^(?:the|it|he|she|they)\b.*\b(?:one|two|three|four|five|six|seven|eight|nine|ten|\d+|per|(?:a|an) \w+ (?:each|every|per)|numbers?|digits?)\b").is_match(text);
    let loose = within && (measures(&timed) || rated) || own < 4 && !long && tells || own < 4 && !long && (changes(&duty) && !(own > 1 && (made || gap && near) || own > 0 && sums)
        || re!(r"\b(?:ones?|two|three|some|it|them|both|all|half)\s+(?:back|off|out|away|aside|over|up|down|short|less|more|behind|ahead)\b").is_match(text)
        || re!(r"\b(?:it|them|that|this|those|these|ones?|both|all|each|too|so|either)[\s.,;!]*$").is_match(text)
        || re!(r"\b(?:the|its|their|that)\s+(?:first|last|second|third|next|final|other|extra|same|[a-z]{2,}est)\b").is_match(&pointed)
        || strange(text, code));
    // What someone says, wants or doubts is told about the task.
    let told = re!(r"^(?:\w+\s+){1,4}?(?:says?|said|claims?|reckons?|thinks?|thought|believes?|insists?|told|tells|swears?|swore|guess(?:es)?|guessed|doubts?|wish(?:es)?|hopes?|decided|decides|prefers?|preferred|asked|asks|wants?|wanted|needs?|suggest\w*|recommend\w*|warned|warns|knows?|agrees?|agreed|suspects?|noticed|notes?|noted)\b\s*(?:me\b|us\b|you\b|that\b|to\b|it\b|this\b|for\b|them\b|the\b|there\b|they\b|he\b|she\b|its\b)").is_match(text)
        && !re!(r"\b(?:i|we)\s+(?:\w+\s+)?(?:want(?:ed)?|need(?:ed)?)\s+to\s+(?:check|see|know|understand|learn|find\s+out|test|remember)\b").is_match(text);
    !loose && !(told && own < 5)
}

/// Whether a sentence tells, in the present tense, how things are, with no
/// sign that they are other than the program has them. Every number in it
/// stands in the program too.
pub(super) fn calm(text: &str, code: &str) -> bool {
    const SIGNS: &str = r"\b(?:tomorrow|yesterday|today|tonight|overnight|goes\s+(?:up|down|off|out)|go\s+(?:up|down|off|out)|by\s+an?|tenths?|quarters?|fifths?|percent|cent|rises?|falls?|grows?|shrinks?|now|since|already|instead|if|unless|whether|suppose|supposing|assum\w+|imagin\w+|pretend\w*|but|however|though|although|except|actually|really|truly|not|no|nor|never|neither|none|cannot|\w+n't|without|only|just|yet|still|anymore|longer|was|were|had|been|did|will|would|could|should|might|may|must|used\s+to|meant|other|others|another|different\w*|new|newer|old|older|earlier|previous\w*|later|versions?|cop(?:y|ies|ied)|answers?|results?|repl(?:y|ies)|outputs?|wants?|needs?|prefer\w*|half|halves|twice|once|again|also|too|more|less|fewer|further|extra|everything|anything|you|your|yours|then|after|before|while|stops?|ends?|starts?|begins?|means?|counts?\s+(?:as|for|from|only|up|down)|treats?|acts|behaves?|equals?|becomes?|reads|stands?|says?|said|told|tells?|minus|times|here\s+is\s+what|backwards?|upside|first|last|second|third|next|rest|remaining|them|those|that\s+one|this\s+one|each\s+of)\b";
    const SPEAKS: &str = r"(?:the|this|that|its|my|our|a|an|every|each)\s+(?:\w+\s+){0,2}?(?:variables?|operators?|constants?|index(?:es)?|arguments?|parameters?|comments?|conditions?|comparisons?|indentation|operands?|brackets?|assignments?|branch(?:es)?|literals?|initial\w*|limits?|ranges?|steps?|bounds?|signs?|loops?|calls?|lines?|statements?)\s+(?:\w+ly\s+)?(?:is|are|has|have|goes|runs?|takes?|gets?|sits?|holds?|uses?|covers?|includes?|skips?)\b";
    // "Sorts the rivers", "throwing tickets out": what a program does all day.
    let told = re!(r"\b(?:sort|shuffl|merg|combin|rotat)(?:s|es|ing)\b|\b(?:throw|tak|cross|leav)ing\s+(?:\w+\s+){1,2}out\b").replace_all(text, "");
    !text.contains('?')
        && (own(text) >= 2 || own(text) == 1 && text.split(' ').count() > 6)
        && !form!(SIGNS).is_match(text)
        && !form!(SPEAKS).is_match(text)
        && !changes(&told)
        && !obliges(text)
        && !tacked(text)
        && !orders(text)
        && !owed(text)
        && !strange(text, code)
        // "The clerk typed a nine for a one" tells of a deed.
        && !re!(r"\b[a-z]{2,}ed\s+(?:an?|the|it|its|my|our|his|her|their|one|two|three|four|five|six|seven|eight|nine|ten|every|each|some|any|in|out|up|off|over|down|from|to|for|by|at|on)\b|\b(?:wrote|typed|put|took|gave|got|made|came|went|did|ran|saw|fell|broke|lost|left|set|cut|kept|held|found|sold|bought|brought|sent|hid|ate|shut|threw|grew|drew|stood|began|became|swapped)\b").is_match(text)
        && counted(text, code)
}

/// Whether the numbers a sentence spells out stand in the program, or are so
/// small that they count the things in it.
fn counted(text: &str, code: &str) -> bool {
    const NAMES: [&str; 13] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    let figures = re!(r"\d+")
        .find_iter(code)
        .map(|m| m.as_str())
        .collect::<std::collections::HashSet<_>>();
    // "A nine", "the nine", "to nine": the number itself is spoken of.
    !re!(r"\b(?:an?|the|to|for|by|than|at|with|as|is|are|of|plus|minus|from)\s+(?:zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)(?:\W*$|\s+(?:for|in|to|and|at|is|as|by|where|or)\b|[,;.])").is_match(text)
        && re!(r"\b(?:zero|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b").find_iter(text).all(|m| {
            NAMES.iter().position(|n| *n == m.as_str()).is_some_and(|n| n < 4 || figures.contains(n.to_string().as_str()))
                || re!(r"^\s+[a-z]").is_match(&text[m.end()..]) && !changes(text)
        })
}

/// A heading with no verb in it: "Matrix shuffling in Python 3", "Cubes,
/// primes and sets", "Here is a bit of itertools".
fn topic(text: &str, raw: &str) -> bool {
    let bare = raw.trim_end_matches(['.', ':', '!', ' ']);
    let bare = re!(r"^(?:here is|here's|this is|below is|some|just) (?:(?:an?|some|my|our|one) )?(?:(?:bit|piece|little|small|short|quick|spot|touch|lot|example) )*(?:of )?|,? (?:again|for you|for me|sorry|i'm afraid|as usual|for a change)$")
        .replace_all(bare, "");
    let list = re!(r"^(?:[a-z][a-z-]*s, )+(?:and )?[a-z][a-z-]*s?(?: and [a-z][a-z-]*s?)?$|^[a-z][a-z-]*s and [a-z][a-z-]*s$").is_match(&bare);
    let about = re!(r"^(?:[a-z][a-z'-]* ){0,3}?(?:[a-z]+ing|[a-z]+(?:tion|ment|ics|ors|ers|ions|ness|sm|ures|ures|ets|ows|ops|ools|ists?|eries|ries)|[a-z]+s)(?: (?:in|with|over|on|of|for|from|between) (?:(?:an?|the) )?[a-z][a-z'-]*(?: [a-z][a-z'-]*)?)*$").is_match(&bare)
        && (re!(r"\b[LP]\b").is_match(text) || bare.len() < raw.len().saturating_sub(4) || bare.split(' ').count() > 1);
    let kept = re!(r"\b(?:shuffling|sorting|merging|rotating|combining|handling)\b")
        .replace_all(&bare, "");
    (list || about)
        && bare.split(' ').count() <= 7
        && !changes(&kept)
        && !measures(&kept)
        && !reaches(&bare)
        && !obliges(&bare)
        && !form!("^", GIVE, " ").is_match(&bare)
        && !re!(r"\b(?:is|are|was|were|be|has|have|had|does|do|did|gets?|it|them|this|that|these|those|they|he|she|you|i|we|if|when|but|not|no|only|just|counts?|goes|runs?|stops?|starts?|ends?|means?|works?|answers?|results?|\d+)\b").is_match(&bare)
}

/// What a sentence tells about the program itself: that it prints one line,
/// ends in an expression, or does what the scene before it says.
fn describes(text: &str) -> bool {
    const THINGS: &str = r"(?:(?:whole|single|short|bare|plain|different|separate|big|small|little|flat|final|last|closing|array|json|text|integer|string|owner|lone|decimal|boolean) )*(?:numbers?|integers?|lines?|strings?|values?|words?|figures?|rows?|lists?(?: of [a-z ]+)?|arrays?(?: of [a-z ]+)?|objects?(?: of [a-z ]+)?|dictionar(?:y|ies)(?: from [a-z ]+)?|texts?|expression|array expression|array literal|select|(?:print|return)(?: (?:call|statement))?|console\.log(?: call)?|call|totals?|results?|columns?|names?|both figures|nothing|thing|answers?)";
    const TAILS: &str = r"(?:,? (?:to|on|in|at|with|between|by|for|from) (?:(?:the|one|a|an|its|single|standard|same) )*(?:console|screen|terminal|stdout|output|end|line|lines|browser|spaces?|commas?|them|between them|once|W|P)| only| once|,? separated by (?:a |one |single )*(?:spaces?|commas?)| per (?:line|row)| W| here| whose value is an array| before printing \w+ \w+)*";
    let text = text.trim_end_matches(['.', '!', ';', ',', ':', ' ']);
    let one = form!(
        r"^(?:(?:W|when run|in the end|below|here|there),? )?(?:P|it|T|running (?:it|P)|this|the last thing it does)(?: (?:only|just|simply|finally|then|also|really))* (?:prints?|logs?|outputs?|returns?|gives?|yields?|shows?|writes?|produces?|displays?|emits?|ends?(?: up)? (?:in|with|as)|finish(?:es)? with|terminates with|closes with|is|builds?|makes?|contains?|holds?)(?: (?:out|up))?(?: (?:exactly|just|only|precisely|always))? (?:",
        COUNT,
        "|the (?:one|two|three|four|five|six)|both|its|nothing|the following) ?(?:",
        THINGS,
        ")?(?:",
        TAILS,
        ")$"
    );
    let comes = form!(
        r"^(?:(?:W|there|in the end),? )?(?:exactly |just |only )?", COUNT, " (?:", THINGS, ") (?:(?:are|is|gets?|get) (?:printed|logged|returned|shown|written|output|displayed)|comes? (?:out|back)|appears?|results?)(?:", TAILS, ")$"
    );
    let ends = form!(
        r"^what (?:ends up|appears|comes out|you see|is (?:printed|logged|shown))(?: (?:on|in|at) (?:the )?(?:screen|console|stdout|terminal|output))? is (?:",
        COUNT,
        ") (?:",
        THINGS,
        ")$"
    );
    let last = form!(
        r"^(?:in P, )?(?:P|W,? T) is (?:an?|the) (?:",
        THINGS,
        r")$|^W(?: of P)?, (?:the (?:name|variable|identifier) )?[\w]+ (?:is|holds|refers to|is bound to|is left as) (?:an?|the) (?:",
        THINGS,
        r")$|^(?:P|it) (?:only )?(?:prints|logs|writes) (?:only )?once(?: only)?$|^P(?:,? L,?)? (?:is|goes|reads|looks)(?: (?:this|as follows|like this|given|shown|printed|listed|here|below|above))+$|^P (?:is )?(?:run|runs|executes|executed|written|is|works)(?: (?:in|on|under|by|with) (?:L|P))+$"
    );
    let same = re!(r"^(?:that|this) is (?:exactly |just |precisely )?what P does\b|^P does (?:exactly |just |precisely )?(?:that|this|so|both|all (?:of )?(?:that|this))\b(?: and then [a-z]+s [T\w]+)?(?: (?:with|by|using) (?:an? )?[\w ]+)?$").is_match(text);
    let brief =
        re!(r"^L (?:agrees|disagrees|evaluates|decides|obliges|knows|does the work|makes a plan)$");
    let facts =
        re!(r"^(?:P|it|T) (?:\w+ly )?(?:[a-z]+s) ").is_match(text) && re!(r"=").is_match(text);
    let built = re!(r"^T (?:is|are) (?:built|made|filled|assembled|put together|collected|formed|computed|worked out) (?:up )?(?:from|out of|by|with|in|here)\b").is_match(text) && !changes(text) && !reaches(text);
    let also = form!(
        r"^P (?:stops|works out|computes|finds|counts|answers|does|solves) (?:at that (?:moment|point)|then|there|all|both|that|(?:all|both|these|those) (?:of (?:them|these|those)|two|three|four|five|\d+)|them all) and (?:then )?(?:prints|returns|logs|shows|writes|gives) (?:them|the (?:results?|answers?)|",
        COUNT,
        " (?:",
        THINGS,
        "))(?:",
        TAILS,
        ")$"
    );
    let same = same && !changes(text) && !reaches(text);
    let handled = form!(r"^(?:the (?:variable|list|array|dictionary|object|string|value) )?T (?:is|are|gets?) (?:\w+ )?(?:updated|changed|filled|built|modified|set|computed|created|defined|made|grown|kept)(?: in place)? (?:by|in|inside|with) P$|^", COUNT, r" (?:\w+ )?", PART, r" (?:is|are|gets?) (?:sorted|merged|rotated|shuffled|combined|processed|handled|walked|searched|compared) (?:by|in|inside|with) P$|^the [\w ]{2,24}? (?:is|are) (?:written|modelled|built|worked out|generated|computed|rendered|kept|simulated|produced|described) (?:in L|(?:by|in|with) P|below|here)$|^(?:someone|somebody|i|we|he|she|P) (?:calls?|runs?|evaluates?) T(?: (?:on|with|in|from|for) P)?$").is_match(text);
    built
        || handled
        || also.is_match(text)
        || one.is_match(text)
        || comes.is_match(text)
        || ends.is_match(text)
        || last.is_match(text)
        || same
        || brief.is_match(text)
        || facts
}

/// Names for what a gap wants and what may fill it.
const PIECE: &str = r"(?:statements?|conditions?|bounds?|operators?|expressions?|arguments?|clauses?|calls?|tests?|(?:\w+ )?keys?|comparisons?|bod(?:y|ies)|candidates?|options?|replacements?|choices?|functions?|patch(?:es)?|lines?)";

/// "Fill the hole in this one-liner".
fn blank(text: &str) -> bool {
    form!("^", LEAD, r"(?:fill(?: in)?|complete|close|mend|finish) (?:the (?:hole|gap|blank)(?: in P)?|P)(?: of mine)?\.?$").is_match(text)
}

/// What finished code must do: an example with its value, a rule that holds
/// for every input, or a remark on the gap and its candidates.
fn need(text: &str, raw: &str, joined: bool) -> bool {
    let text = text.trim_end_matches(['.', '!', ';', ',', ':', ' ']);
    // "cut(7, 2) is 3", "with these rows the query must return b2 and a1".
    let example = form!(r"(?:^|(?:T|P|D|\]|\}|\d|it|that|output|result|this),? )(?:that )?(?:(?:must|should|has to|have to|needs? to|ought to|shall|will|is|are) )?(?:then |always |exactly |only )*(?:is|are|be|becomes?|become|return|returns|gives?|give|yields?|equals?|equal|produces?|produce|come out as|make|output|print|deliver|->|===?|=) ?(?:exactly |just |the )*.*(?:D|\d|\]|\}|'|T|\btrue\b|\bfalse\b|\bundefined\b|\bnull\b|\bnone\b|\w+ and \w+,? in (?:that|this) (?:order|sequence))").is_match(text);
    // Nothing but calls and their values.
    let left = re!(r"T|D|\[[^\[\]]*\]|\{[^{}]*\}|'[^']*'|[^\w\s]|\d+|\b(?:is|are|be|must|should|shall|has|have|to|ought|returns?|gives?|yields?|equals?|becomes?|produces?|true|false|undefined|null|none|nan|and|so|while|but|for|example|instance|hence|thus|likewise|then|whereas|e|g|expected|values?|test|the|with|four|three|two|some|for|this|these|data|rows|below|L|P|in|that|order|query|just|only|come|out|as|output|print)\b").replace_all(text, "");
    let bare = example && text.contains('T') && left.trim().is_empty();
    // "It must return the first item: head([3, 4]) must be 3."
    let shown = re!(r"^P (?:must|should|has to|ought to) [^:]*: T (?:(?:must|should|has to|ought to) )?(?:be|is|return|returns|give|gives|yield|yields) (?:exactly )?(?:D|T|-?\d+|'[^']*'|true|false)$").is_match(text);
    let general = re!(r"^(?:and |but )?(?:P|it|T|the result|the answer|they|this|that|must|should)?,? ?(?:(?:must|should|has to|have to|needs? to|ought to|shall|is required to) )?(?:hold|work|works|be (?:right|correct|exact)|behave(?: properly)?|do so|do that|do this)(?: properly| correctly)? (?:for|on|with) (?:every|any|all|each|empty|large|negative)\b").is_match(text);
    let gap = !re!(r"\bnot\b").is_match(text) && form!(r"^(?:only |exactly |just )?(?:(?:one|two|three|four|\d+) of |below are |here are |these are |there (?:are|is) )(?:the |these |those |its )?(?:(?:one|two|three|four|five|\d+) )?(?:possible |lettered |given )*(?:P|", PIECE, r")\b.*\b(?:below|above|listed|G|works?|completes?|fits?|does (?:that|so|it|this)|makes? it so|gets? it right|(?:is|are) (?:correct|right|valid))\b").is_match(text)
        || form!("^", LEAD, r"(?:pick|choose|select|find|name|give|insert|supply|fill in) (?:the |which |what |that )?(?:(?:only|right|correct|valid|one|missing|proper|matching) )*(?:pair of )?", PIECE, r" (?:(?:that|which) (?:correctly |properly )?(?:works?|completes?|makes?|fits?|replaces?|fills?|belongs?|restores?|mends?|fixes|solves|goes|does (?:that|this|so|it)|is (?:right|correct)|should|gives?|returns?)|for|to|completing|completes|belongs|goes|fits|works|fills)\b").is_match(text)
        || re!(r"^(?:options|choices|candidates|answers)(?: (?:for G|below))?$").is_match(text);
    let lost = form!(
        r"^(?:the|one|an?) (?:\w+ )?",
        PIECE,
        r" (?:in P |here |there )?(?:is|was|went|got|has gone) (?:missing|lost)(?: (?:from|in) P)?$"
    )
    .is_match(text)
        || form!(
            r"^(?:P|it) (?:lacks|is missing|misses|needs) (?:an?|one|half an?|its|the) (?:\w+ )?",
            PIECE,
            "$"
        )
        .is_match(text)
        || form!(
            r"^(?:this|here|that) is P,? minus (?:one|a|an|its) (?:\w+ )?",
            PIECE,
            "$"
        )
        .is_match(text);
    let input = re!(r"^(?:the )?(?:inputs?|(?:both|all|the)(?: \w+){0,2} columns) (?:is|are|will be) (?:already |always |never |in )?\w").is_match(text);
    // "The right result is 2" gives a value and does not speak of the reply.
    let raw =
        &*re!(r"\b(?:the|a)\s+(?:right\s+|correct\s+|expected\s+)?(?:output|result|answer)s?\b")
            .replace_all(raw, "it");
    let raw = &*re!(r"\s+in\s+(?:that|this)\s+order\b|\bexactly\s+|^with\s+(?:this|these)\s+(?:\w+\s+)?(?:data|rows|tables?),?\s+").replace_all(raw, "");
    let wish = !re!(r"^(?:for L,? )?(?:i|we)\b").is_match(text) && re!(r"\b(?:was|were) meant to (?:be|have)\b|, (?:but|and|so) (?:i|we) (?:want|need)\b|^(?:\w+\s+){1,3}(?:wants?|prefers?|expects?|needs?)\s+(?:the|that|this|it|an?)\b").is_match(raw) && !re!(r"^(?:P|it|T|the (?:condition|result|query|list))\b").is_match(text);
    if wish || owed(raw) && !re!(r"[TPGD]").is_match(text) || re!(r"^(?:i|we) (?:should|must|have to|forgot)\b|,? so (?:please )?(?:give|use|write|say|print|make|add|count|skip|take)\b").is_match(raw) {
        return false;
    }
    let own = own(raw);
    let aim = re!(r"^(?:for L,? )?(?:i|we) (?:want|need) ").is_match(text) && (own > 1 || own > 0 && form!(r"\b", PART, r"\W*$").is_match(text)) || re!(r"^P (?:must|should|has to|needs to) (?:total|sum|count|keep|find|return|give|list|collect|add up) ").is_match(text);
    let asked = re!(r"\b(?:must|should|shall|has\s+to|have\s+to|needs?|want|wants|ought\s+to|(?:meant|supposed|intended|expected|required)\s+to|returns?|takes?|gives?|replaces|preserv\w+)\b").is_match(raw);
    gap && !changes(raw)
        || lost
        || shown && !changes(raw)
        || blank(text)
        || input && !re!(r"\b(?:not|wrong\w*|revers\w*|missing)\b").is_match(raw)
        || (text.starts_with('T') || !orders(raw))
            && !reaches(raw)
            && (example && !(changes(raw) && own < 2)
                || general
                || asked && own >= 2 && !(own < 4 && (changes(text) || measures(text)))
                || joined && own >= 1 && (own > 1 && raw.split(' ').count() > 9 || !changes(raw)))
        || bare
        || aim
            && !changes(raw)
            && !reaches(raw)
            && !re!(r"\b(?:twice|double|half|more|less|other|before|after|instead|one)\b")
                .is_match(raw)
        || form!(r"^(?:only |exactly |just )?one of (?:these|them|those) .*G").is_match(text)
            && own < 1
        || re!(r"^(?:complete|fill in|finish) .*\bso (?:that )?").is_match(raw) && own >= 2
}

fn judge(sentence: &str, code: &str, gap: bool, joined: Option<Kind>, later: &str) -> Option<Kind> {
    let raw = re!(r"\s+")
        .replace_all(sentence.trim(), " ")
        .to_ascii_lowercase();
    let raw = form!(r"\b(", LANG, r")(?:\b|$)").replace_all(&raw, |c: &regex::Captures| {
        re!(r"[\s\d.v]+$").replace(&c[1], "").into_owned()
    });
    let raw = raw.replace("double-check", "check");
    // "Hi all - what does it print?" starts after its greeting.
    if let Some(m) = re!(r"(?i)^(?:(?:hi|hello|hey)(?: (?:all|there|everyone|folks|team))?\s*(?:\x{2014}|\x{2013}|-+|,|!)|q:)\s+").find(sentence.trim_start()) {
        return judge(&sentence.trim_start()[m.end()..], code, gap, joined, later);
    }
    let raw = re!(r"^(?:exercise|example|listing|lesson|section|chapter|figure|problem)\s+\d+(?:\.\d+)*\s+([a-z]+s)\b").replace(&raw, "a lesson $1");
    let raw = raw
        .trim_start_matches(['"', '(', ' '])
        .trim_end_matches(['"', '\'', ')', ' ']);
    if tacked(raw) || raw.contains('?') && trails(raw) {
        return None;
    }
    let mut text = marked(sentence, code);
    if gap {
        text = text.replace(" in alphabetical order", "");
    }
    // "Exercise 7: a queue in Python" is judged by what follows the number.
    let headed = re!(r"(?i)^\W*(?:exercise|question|example|ticket|puzzle|quiz|listing|item|problem|section|chapter|figure|lesson|no|q|ex)\.?\s*#?\d+(?:\.\d+)*[a-z]?(?:\s*[-:,(]+\s*|\.\s+)").find(sentence);
    if let Some(rest) = headed
        .map(|m| &sentence[m.end()..])
        .filter(|r| r.contains(char::is_alphabetic))
    {
        let low = rest.to_ascii_lowercase();
        let named = title(
            &marked(rest, code),
            low.trim_end_matches(['.', '"', ')', ' ', '!']),
            true,
        );
        return if named {
            Some(Kind::Label)
        } else {
            judge(rest, code, gap, None, later)
        };
    }
    if label(&text)
        || title(&text, raw, false)
        || !gap && !sentence.contains('?') && topic(&text, raw)
    {
        return Some(Kind::Label);
    }
    // "I want to see how floor division treats negatives."
    if re!(r"^(?:i|we) (?:want|wanted|need|would like) to (?:see|check|know|understand|learn|test|remember) (?:how|why|whether|when|what) [a-z]{4,} [a-z' -]+?(?: it)?\.?$").is_match(raw)
        && !re!(r"\b(?:many|much|long|often|far|[a-z]{3,}est)\b").is_match(raw)
        && own(raw) >= 2
        && !changes(raw)
        && !reaches(raw)
    {
        return Some(Kind::Scene);
    }
    // "How wide is it and what was the last side? The program prints both."
    if raw.contains('?')
        && own(raw) >= 1
        && !changes(raw)
        && (raw.contains(" and ")
            && re!(r"\bprints? (?:both|them|these|all of them)\b").is_match(later)
            || re!(r"^which [a-z -]+ (?:steps|handlers|blocks|branches) (?:run|fire|execute)\?$")
                .is_match(raw)
                && later.contains('?'))
    {
        return Some(Kind::Scene);
    }
    // "send returns a Promise" describes a function that the program calls.
    let kind = re!(r"^(\w+) returns (?:an? )?[\w<>\[\]]+\.?$").captures(raw);
    if gap && kind.is_some_and(|c| code.contains(&c[1])) && !changes(raw) && !reaches(raw) {
        return Some(Kind::Need);
    }
    // "'#' marks a wall."
    let legend = re!(
        r"^'([^\w\s]{1,2})' (?:\w+ )?(?:marks?|is|are|means?|stands? for) (?:an? |the )?[a-z]+\.?$"
    )
    .captures(raw);
    if legend.is_some_and(|c| code.contains(&c[1])) || describes(&text) {
        return Some(Kind::Scene);
    }
    if requests(&text) {
        if trails(raw) {
            return None;
        }
        return Some(Kind::Request);
    }
    if gap && need(&text, raw, joined.is_some()) {
        return Some(Kind::Need);
    }
    // "P does this with a stack, but the test is missing, and it has to hold
    // for every list" is three statements.
    if gap && raw.contains(", ") {
        let clauses = re!(r", (?:and|but|so) ")
            .split(sentence)
            .collect::<Vec<_>>();
        if clauses.len() > 1
            && clauses
                .iter()
                .all(|c| judge(c, code, gap, None, later).is_some())
        {
            return Some(Kind::Need);
        }
    }
    // "Race times: clock(125) has to give 2:05" is a title and a statement.
    if let Some((_, rest)) = sentence.split_once(": ").filter(|(t, _)| {
        title(&marked(t, code), &t.to_ascii_lowercase(), true) || gap && blank(&marked(t, code))
    }) {
        if let Some(kind) = judge(rest, code, gap, None, later) {
            return Some(kind);
        }
    }
    // A recipe is a scene when the program is said to follow it.
    let recipe = orders(raw)
        && (own(raw) >= 3 || own(raw) >= 1 && raw.contains(|c: char| c.is_ascii_digit()) && !strange(raw, code))
        && !reaches(raw)
        && (re!(r"\b(?:does|do)\s+(?:exactly|just|precisely)\s+(?:that|this|so)\b|\bthat\s+is\s+(?:exactly\s+)?what\s+this\b").is_match(later)
            || re!(r"\band\s+sooner\s+or\s+later\s+(?:it|you)\b").is_match(raw));
    let open = scene(raw, code, gap)
        || calm(raw, code)
        || recipe
        || joined == Some(Kind::Scene)
            && own(raw) >= 1
            && raw.split(' ').count() > 8
            && !reaches(raw)
            && !orders(raw);
    (open && (gap || !obliges(raw))).then_some(Kind::Scene)
}
