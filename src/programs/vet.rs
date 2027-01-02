//! The closing check on the words around a program. The readers before it
//! find what is asked. This one looks for what they passed over: a runtime
//! the guests do not stand for, a run on other data, a deed of the program
//! that is not its output, someone who touches the program, and a form of
//! reply that the answer does not have. Where a sentence could mean any of
//! these the question stays open.
use super::{read, sentence};

/// Names of the runtimes that the guests stand for.
const OURS: &str = r"(?i:python(?:\s*3(?:\.\d+)*)?|cpython(?:\s*3(?:\.\d+)*)?|py(?:thon)?3?|javascript|js|ecmascript|es\d+|node(?:\.?js)?|sqlite3?|sql|json)";

/// Whether the words name another language, engine or version than the
/// guests run.
pub(crate) fn foreign(prose: &str) -> bool {
    // Names that are no ordinary words.
    re!(r"(?ix)\b(?: duckdb|mysql|maria\s?db|postgres\w*|oracle|sql\s+server|t-?sql|pl/?sql|mssql|ms\s+access|big\s?query|snowflake|redshift|clickhouse|db2|sybase|firebird|trino|hiveql|cockroach\s?db|databricks|teradata|vertica|exasol|spark\s*sql|pyspark|couchbase
            |typescript|coffee\s?script|kotlin|golang|haskell|ocaml|clojure|erlang|elixir|fortran|cobol|matlab|jython|iron\s?python|micro\s?python|circuit\s?python|cython|starlark|gdscript|applescript|power\s?shell|php|vb\.net|vba|c\#|f\#|objective-c|visual\s+basic|autohotkey|actionscript|jscript|rhino|livescript|rescript|purescript|assemblyscript|mongo\s?db|redis
            |(?:python|py)\s*(?:v(?:ersion)?\.?\s*)?[12](?:\.\d+)*|es3|ie\s*\d+|internet\s+explorer|dialects? )(?:$|[^\w])
        | \bc\+\+")
        .is_match(prose)
        // Names that are also words, where a language would stand.
        || re!(r"\b(?:awk|sed|bash|zsh|lua|luau|perl|ruby|julia|scala|dart|swift|rust|nim|zig|groovy|octave|tcl|scheme|lisp|racket|prolog|crystal|forth|pascal|basic|ruby|elm|ballerina|solidity|c)\s+(?:programs?|scripts?|code|snippets?|quer(?:y|ies)|listing|functions?|interpreter|compiler|one-liner|repl|shell|console)\b|\b(?:written|runs?|ran|coded|writes?|wrote)\s+(?:it\s+|(?:this|the|a|my|our)\s+(?:\w+\s+){0,2}?)?(?:in|with|under|through|by)\s+(?:plain\s+|modern\s+)?(?:awk|sed|bash|zsh|lua|luau|perl|ruby|julia|scala|dart|swift|rust|nim|zig|groovy|octave|tcl|scheme|lisp|racket|prolog|crystal|forth|pascal|basic|elm)\b").is_match(prose)
        || re!(r"(?i)\b(?:older|old|ancient|legacy|early|earlier|pre-?release)\s+(?:versions?\s+of\s+)?(?:python|node|javascript|js|sqlite)\b").is_match(prose)
        || dressed(prose)
        || !form!(r"\b", OURS, r"\b").is_match(prose) && titled(prose)
}

/// Whether a text that names none of our runtimes holds some other name,
/// which may be that of the language: "I am learning Wren", "Boo homework".
fn titled(prose: &str) -> bool {
    re!(r"^\s*[A-Z][\w+#-]*\s+(?:question|homework|exercise|quiz|puzzle|problem|task|test|exam|lesson|course|kata|challenge|beginner|learner|programmer|developer|trivia)s?\b").is_match(prose)
        || read::sentences(prose).into_iter().any(|s| {
            re!(r"[a-z,]\s+([A-Z][\w+#-]*)").captures_iter(s).any(|c| {
                !re!(r"^(?:I|[A-H]|NULL|JSON|UTC|ASCII|CSV|SELECT|WHERE|FROM|JOIN|UNION|ALL|LEFT|GROUP|ORDER|BY|MAX|MIN|SUM|COUNT|AVG|WITH|VALUES|True|False|None|NaN|Array|Map|Set|Object|Promise|Math|Number|String|Unicode)$")
                    .is_match(&c[1])
            })
        })
}

/// "In Ruby", "a Lua script", "on Zorbbase": a name with a capital where a
/// language or an engine would stand.
fn dressed(prose: &str) -> bool {
    let ours = form!("^(?:", OURS, r")$");
    let name = |text: &str| !ours.is_match(text.trim_end_matches(['.', ',', '\'']));
    // An option letter, a pronoun or the first word of a sentence is no name.
    let kind = re!(
        r"(?:^|\s)((?:[A-Z][\w+#.-]*|C|R)(?:\s\d[\d.]*)?)\s+(?:source\s+)?(?:programs?|scripts?|code|snippets?|quer(?:y|ies)|listing|functions?|statements?|interpreter|compiler|engine|database|syntax|semantics|dialect|file|module|one-liner|repl|shell|console|server|instance|cluster|warehouse|backend|installation|runtime|vm|host|box)\b"
    );
    let kinds = kind.captures_iter(prose).any(|c| {
        let word = &c[1];
        let common = re!(r"^(?:The|This|That|These|Those|A|An|My|Our|His|Her|Their|Your|One|Two|Three|Four|Each|Every|Which|What|Some|Another|Whose|Its|Following|Given|In|On|For|By|At|From|To|With|If|When|No|Any|All|Both|First|Last|Final|Print|Return|SELECT|I|Below|Above|Here|Read|Run|Trace|Execute|Evaluate|Study|See|Follow|Good|Old|Short|Small|Tiny|Little|Simple|Quick|Regex|Unix|Web|Text|Window|Hash|Higher-order|Generator|Arrow|Nested|Recursive|Lambda|Helper|String|Array|Aggregate|CTE|NULL|ASCII|CSV|UTF-?\d*|UNION|JSON|PRINT|EXACT|WHAT|THIS|THE)$");
        let opens = c.get(1).is_some_and(|m| {
            let before = prose[..m.start()].trim_end();
            before.is_empty() || before.ends_with(['.', '?', '!', ':', ';'])
        });
        name(word) && !common.is_match(word) && !(opens && word.len() > 2 && !re!(r"^[A-Z][a-z]+$").is_match(word) && word.ends_with("ing"))
    });
    // "Written in X", "runs on X", "under X". A town would do no harm, but
    // cannot be told from a language here.
    let ran = re!(
        r"\b(?i:in|on|under|using|with|for|by|through|via|to|from)\s+(?:the\s+|a\s+|plain\s+|old\s+|modern\s+|standard\s+)*((?:[A-Z][\w+#.-]*)(?:\s[A-Z][\w+#-]*|\s\d[\d.]*)?)"
    );
    let about = re!(
        r"(?i)\b(?:program|script|code|snippet|query|statement|function|listing|this|it|run|runs|written|wrote|return|returns|print|prints|output)\b"
    );
    kinds
        || read::sentences(prose).into_iter().any(|s| {
            about.is_match(s)
                && ran.captures_iter(s).any(|c| {
                    let word = c[1].trim_end_matches(['.', ',']);
                    let known = re!(r"^(?:NULL|JSON|UTC|ASCII|CSV|SELECT|WHERE|JOIN|UNION(?: ALL)?|LEFT|GROUP|ORDER|MAX|MIN|SUM|COUNT|AVG|WITH|VALUES|True|False|None|NaN|Array|Map|Set|Object|Promise|Math|Number|String|I|O|ES\d+|[A-Z]|Unicode|Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday)\b").is_match(word)
                        && !(re!(r"^[A-Z]$").is_match(word) && re!(r"(?i)\b(?:wrote|written|coded|runs?|ran|running)\b[^,;]*\b(?:in|on|under|with|through)\s+[A-Z]\b").is_match(s));
                    let ours = form!("^(?:", OURS, r")\b").is_match(word);
                    !known && !ours
                })
        })
}

/// What a program does with its result, as opposed to what it does on the
/// way. Asking for the object of any other verb asks for something else.
const SHOWS: &str = r"(?:print|output|log|return|give|show|display|write|produce|yield|emit|deliver|send|evaluate|hold|contain|have|equal|end|finish|come|leave|look|become|refer|point|be|result|report|store|say|get|see|spit|dump|echo|make|put|compute|calculate|work|arrive|settle|say|read as|resolve|bind|do|generate|build|create|find|count|keep|list|name|select|total|add up|sum|turn|reach|remain|survive|appear|stand|denote|mean|select|answer|conclude|stop|close|amount|hand|pass back|tell|terminate|exit|run|know|sit|obtain|receive|deduce|state|express|land)";

/// Whether a request asks for something other than what the program gives.
fn strays(text: &str) -> bool {
    // "Every number whose digits add up to" describes the number.
    let text = &*if text.contains('?') {
        text.into()
    } else {
        re!(r"([a-z0-9]) whose\b").replace_all(text, "$1 with")
    };
    let question = text.contains('?') || re!(r"\b(?:what|which|whose|how)\b").is_match(text);
    if !question {
        return false;
    }
    // A note on the reply may say "not" and "last". The question may not.
    let asked = re!(r"[^.?!;]*\b(?:what|which|whose|how)\b[^.?!;]*").find_iter(text);
    asked.into_iter().any(|m| {
        let text = m.as_str();
        // "which rarely does what people expect", "I can never remember what".
        // "I don't trust my own working, so what number comes out?"
        let text = &*re!(r"^\s*(?:i|we) (?:do not|don't|can't|cannot|never) (?:quite |really |fully )?(?:trust|believe|follow|understand|get|see|know|remember) (?:my|our|this|it|them|how)\b[a-z' ]*,? (?:so|but|and) ").replace(text, "");
        let text = &*re!(r"\b(?:can|could|will) never remember\b|\b(?:cannot|can't|don't|do not) (?:remember|recall|know|see|tell|say|work out|figure out)\b|\b(?:not|never) sure\b").replace_all(text, "wonder");
        let text = if text.contains('?') { text.into() } else { re!(r", (?:and |but )?which [^,;]*").replace_all(text, "") };
        let bare = &*re!(r"\bnot? (?:more|else|other|extra)\b.*|\bnothing (?:else|more|but|besides)\b.*|\b(?:do not|don't) (?:explain|add|include|write)\b.*|\bwithout (?:any |an? )?(?:quotes|quotation|explanation|comment\w*|words|text)\b.*|,? if any\b").replace_all(&text, "");
        let denied = re!(r"\b(?:not|never|n't|cannot|neither|nor|hardly|barely|rarely|\w+n't)\b").is_match(bare);
        // "What does P VERB", with the adverbs that say nothing.
        let deed = form!(r"\b(?:does|do|did|will|would|can|could|should|has|have) (?:P|it|T|L|you|i|we|one|he|she|they)(?: (?:in|of|from|for|under|with|on) (?:P|L|T))*(?: (?:actually|really|finally|ultimately|eventually|exactly|just|only|then|now|also|itself|together|W))* ([a-z]+)\b(?: ([a-z]+))?");
        let acts = deed.captures_iter(bare).any(|c| {
            let verb = &c[1];
            let known = form!("^", SHOWS, "$").is_match(verb)
                || re!(r"^(?:in|on|at|of|for|with|to|when|after|once|and|or|as|by|from|about|end|the|up|under|has|have|had|been|is|are)$").is_match(verb);
            let place = c.get(2).map_or("", |m| m.as_str());
            !known || re!(r"^(?:last|first|next|second|third|least|most|less|more|away|off|over|against|without|instead|behind|aside|untouched|unread|unused)$").is_match(place)
                || re!(r"^(?:keep|leave|hold|stay|turn|send|put|stand|run)$").is_match(verb) && place == "out"
        });
        // "What does this small inventory allocator VERB": the reader does not
        // know where the subject ends, so the verb is looked for.
        let free = re!(r"\b(?:does|do|did|will|would|can|could|should|has|have) (?:the|this|that|my|our|your|its|a|an|each|all|both|these|those) (.+)").captures(bare).is_some_and(|c| {
            let words = c[1].split(|c: char| !(c.is_ascii_alphanumeric() || c == '\'' || c == '-')).filter(|w| !w.is_empty()).collect::<Vec<_>>();
            let shows = |w: &&str| form!("^", SHOWS, "$").is_match(w);
            let Some(at) = words.iter().position(&shows) else { return true };
            let tail = &words[at..];
            let placed = tail.iter().any(|w| re!(r"^(?:in|on|at|for|when|after|once|as|by|from|about|to|with|under|here|then|now|finally|below|above|and|if|if|while|given|exactly|instead|out|up|back)$").is_match(w));
            !placed && !words.last().is_some_and(shows) || tail.get(1).is_some_and(|w| re!(r"^(?:last|first|next|second|third|least|most)$").is_match(w))
        });
        // "Which integer is VERBed by P".
        let done = form!(r"\b(?:is|are|was|were|gets?|got|be|being|been) (?:(?:actually|really|finally|ultimately|just|only|then|now) )*([a-z]+(?:ed|en|t|n|d))\b(?: (first|last|next|twice|out|away))? (?:by|in|from) (?:P|L|T|it|this)\b").captures_iter(bare).any(|c| {
            !re!(r"^(?:printed|logged|returned|output|shown|displayed|written|produced|yielded|emitted|delivered|sent|stored|held|kept|left|contained|given|computed|calculated|reported|selected|listed|named|called|obtained|generated|built|created|bound|assigned|put|spit|spat|echoed|dumped|present|in|and|found|worked|collected|counted|represented|defined|declared|evaluated|expected|written)$").is_match(&c[1])
                || c.get(2).is_some()
        });
        let missing = re!(r"\b(?:missing|absent|excluded|left out|filtered|dropped|skipped|rejected|omitted|hidden|removed|discarded|lost|ignored) (?:from|by|in|out)\b|\b(?:last|first|next)\W*$").is_match(bare);
        denied || acts || free || done || missing || elsewhere(bare)
    })
}

/// A run on other data than the program holds: "on an empty stock", "for no
/// rows", "with nothing in it".
fn elsewhere(text: &str) -> bool {
    re!(r"\b(?:on|for|with|given|over|from|against|in|under|using|into|at|to|when|if|by|of|without)\s+(?:(?:an?|the|this|that|our|my|its|some|any|no|zero|only|completely|totally|entirely|all|two|three|\d+)\s+)*(?:empty|emptied|blank|bare|cleared|drained|vacant|void|null|missing|absent|fresh|new|brand-new|other|another|different|unsorted|sorted|reversed|shuffled|doubled|halved|modified|altered|changed|single|larger|bigger|smaller|longer|shorter|random|negative|positive|similar|second|separate)\s+(?:P\s+|T\s+)?[a-zPT]").is_match(text)
        && !re!(r"\b(?:single|new|separate|blank|other|positive|negative|second)\s+(?:json|line|lines|space|spaces|integer|number|string|letter|word|browser|object|array|list|row|rounds?|comma|digit|value)\b").is_match(text)
        || re!(r"\b(?:for|with|given|on|over|from|against)\s+(?:no|zero|nothing)\b").is_match(text)
            && !re!(r"\bwith\s+(?:no|nothing)\s+(?:else|more|extra|added|other|explanation|comment\w*|words?|text|quotes|spaces?|around|before|after|besides)\b").is_match(text)
        || re!(r"\b(?:empty|emptied|blank|cleared|wiped|drained)\b").is_match(text)
        || re!(r"\bwithout\s+(?:any\s+)?(?:rows|items|values|entries|data|input|elements)\b").is_match(text)
}

/// Whether a further step stands between the question and the call, name or
/// expression it asks for: "one over T", "T by two", "a tenth of T".
fn worked(text: &str) -> bool {
    if !text.contains('?') && !re!(r"^(?:please |now |just )?(?:give|tell|compute|calculate|find|report|write|state|return|evaluate|reply|answer|print|show)\b").is_match(text) {
        return false;
    }
    let before = re!(
        r"\b(?:what is|what's|what are|what will|equals?|give(?: me)?|tell me|compute|calculate|find|report|write|state|return)((?: (?:\d+|[a-z'-]+)){1,8}) T\b( that\b)?"
    );
    let plain = re!(
        r"^(?:the|a|an|value|values|contents?|result|results|output|state|of|in|inside|left|stored|held|kept|final|resulting|end|ends|up|exact|by|from|returned|printed|given|calling|evaluating|running|call|function|expression|list|dict|dictionary|array|object|string|number|integer|variable|constant|be|become|becomes|does|do|returns|returning|for|to|call|json|only|just|name|tuple|set|map|mapping|counter|is|what|as|with|when|called|named|text|bound|assigned)$"
    );
    before.captures_iter(text).any(|c| {
        let words = c[1].split_whitespace().collect::<Vec<_>>();
        let steps = re!(r"\b(?:by|to|out of|with|as|for) T\b").is_match(&c[0]) && !re!(r"\b(?:returned by|given by|printed by|held by|bound to|assigned to|for T)\b").is_match(&c[0]);
        // "The fewest coins that will do it" is what the program looks for.
        c.get(2).is_none() && (steps || words.iter().any(|w| !plain.is_match(w)))
    })
        // What follows it may only say where, when and how.
        || re!(r"^(?:what|give|tell|compute|calculate|find|report|write|state|return|evaluate)\b[^,;]*?\bT (?:over|by|times|plus|minus|less|more|squared|cubed|and|or|short|out|above|below|of|than|per|off|on|apart|upon|mod|modulo|to the (?:\d+|one|two|three|four|five|power|tenth))\b").is_match(text)
}

/// Verbs that tell how somebody came by a program or what it is wanted for,
/// and leave it as it is.
const HARMLESS: &str = r"(?:wrote|write|writes|written|sent|sends|gave|gives|found|finds|asked|asks|shared|shares|posted|posts|maintain|maintains|use|uses|used|need|needs|needed|want|wants|wanted|like|have|has|had|got|spotted|saw|see|came|collected|showed|shows|brought|brings|received|quotes|read|reads|study|studies|studying|trust|trusts|love|loves|know|knows|understand|expect|expected|suspect|suspects|guess|wonder|wonders|keep|keeps|check|checks|checking|test|tests|testing|learn|teach|teaches|explains|explain|discuss|discusses|print|prints|run|runs|ran|running|am|is|are|was|were|made|makes|built|builds|assumed|assumes|thought|misremember|lose|leans?|think|discussed|published|maintained|created|composed|designed|coded|programmed|mentioned|presented|tell|tells|do|does|did|can|will|would|be|been|could|may|should|must)";

/// Whether somebody or something outside the program does a thing to it: "a
/// colleague types stock.clear() ahead of the loop".
fn meddles(sentence: &str, code: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    let squeezed = code.split_whitespace().collect::<String>();
    // Code that the program does not hold is what somebody put there.
    let brought = re!(r"([A-Za-z_$][\w$]*)(?:\.([A-Za-z_$][\w$]*))*\([^()]*\)|`[^`]+`|\b[A-Za-z_]\w*\s=\s\S").find_iter(sentence).any(|m| {
        let text = m.as_str().trim_matches('`');
        let text = text.split_whitespace().collect::<String>();
        let name = text.split('(').next().unwrap_or("");
        let last = name.rsplit('.').next().unwrap_or(name);
        let known = !last.is_empty() && squeezed.contains(&format!("{last}("));
        !squeezed.contains(&text) && !(known && (!name.contains('.') || squeezed.contains(name))) && !(name.len() == text.len() && squeezed.contains(name))
            // "next()" speaks of a method, "[a, b]" of a form.
            && !(text.ends_with("()") && !name.contains('.') && squeezed.contains(name))
    });
    if brought {
        return true;
    }
    // "This interpreter treats > as >=", "+ means times".
    // A dash between words or a difference of two names is no such thing.
    const SIGN: &str = r"[`'\x22]?(?:[<>!=]=?|[-+*/%&|^]|//|\*\*|&&|\|\|)[`'\x22]?";
    if form!(r"(?:^|\s)", SIGN, r"\s+(?:means?|is|are|was|stands?|becomes?|became|counts?|works?|acts?|does|as)\b").is_match(&lower)
        || form!(r"\b(?:treats?|treated|reads?|takes?|took|interprets?|understands?|sees?|parses?|swaps?|swapped|turns?|turned|changes?|changed|every|each)\s+", SIGN, r"(?:\s|$)").is_match(&lower)
    {
        return true;
    }
    // A copy is spoken of where it is not quite the listing.
    if re!(r"^(?:[a-z]+ )?(?:this|that|our|my|your|his|her|their|the|one|another) (?:\w+ )?(?:copy|copies|fork|edition|printout|variant|transcript|reprint|screenshot)\b").is_match(&lower) {
        return true;
    }
    // A sign between words is spoken of. Between two values it is a sum.
    if form!(r"(?:^|\s)[`'\x22]?(?:[<>!=]=?|[+*/%&|^]|//|\*\*|&&|\|\|)[`'\x22]?\s+(?:to|into|for|with|by|where|when|instead|and|or|sign)\b").is_match(&lower)
        || form!(r"\b(?:to|into|with|for|as|of|rewrites?|replaces?|drops?|removes?|an?|the)\s+[`'\x22]?(?:[<>!=]=?|[+*/%&|^]|//|\*\*|&&|\|\|)[`'\x22]?(?:[\s.,;]|$)").is_match(&lower)
    {
        return true;
    }
    // "The 3 is now 33", "the 8 should read 9".
    if re!(r"\b(?:the|that|this|each|every)\s+(?:\w+\s+)?\d+\s+(?:is|was|has|had|becomes?|became|turns?|turned|got|gets|should|must|reads?|means?|stands?|counts?|went)\b|\b\d+\s+(?:is|means|becomes|became|should\s+(?:be|read)|must\s+(?:be|read)|turns?\s+into|turned\s+into)\s+(?:\w+\s+)?-?\d").is_match(&lower) {
        return true;
    }
    // "By the time it runs, jars holds nothing", "jars has since grown".
    let bound = names(code);
    if re!(r"\b(?:now|no\s+longer|nowadays|since|by\s+then|by\s+the\s+time|beforehand|instead|(?:hold|holds|contains?|has|have|is|are|gets?|left)\s+(?:nothing|none|no)|with\s+(?:nothing|none)|gone|zero|void|lacks?|missing)\b").is_match(&lower)
        && lower
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|w| bound.contains(w))
        && !re!(r"\b(?:with\s+(?:nothing|no)\s+(?:else|more|added|extra|commentary|comment\w*|explanation|other|text|words|prose)|without\s+(?:any\s+|an?\s+)?(?:other|further|second|commentary|comment\w*|explanation|text|words|prose|extra))\b").is_match(&lower)
    {
        return true;
    }
    // "Sets in Python 3: cubes holds" has its subject behind the title.
    if let Some((title, rest)) = sentence.split_once(": ") {
        if form!(r"^[^,;:]{0,40}\b(?:in|on) ", OURS, "$").is_match(title) {
            return meddles(title, code) || meddles(rest, code);
        }
    }
    // Who does it. A sentence about the program itself describes it.
    let subject = re!(
        r"^(?:(?:and|but|so|then|now|well|yesterday|today|tonight|once|later|meanwhile|sadly|overnight|at \w+|in \w+),? )*(?:(i|we|he|she|they|you|someone|somebody|everyone|everybody|nobody|anyone)\b|(?:an?|the|my|our|his|her|their|some|one|two|three|another|this|each|every)\s+((?:[a-z'-]+\s+){0,2}?[a-z'-]+)|([a-z]+s))\s+"
    );
    let Some(c) = subject.captures(&lower) else {
        return false;
    };
    let rest = &lower[c.get(0).map_or(0, |m| m.end())..];
    let who = c.get(2).or(c.get(3)).map_or("", |m| m.as_str());
    const OWN: &str = r"\b(?:python|javascript|js|sqlite|sql|node|program|script|code|snippet|query|statement|function|loop|generator|iterator|expression|regex|pattern|class|closure|callback|recursion|cte|select|calls?|sort|sorts|map|array|list|dict|dictionary|report|view|table|cache|machine|interpreter|simulation|search|helper|parser|decorator|comprehension|promise|consumers?|counters?|variables?|null|nulls|operators?|numbers?|values?|strings?|words?)\b";
    let names = names(code);
    // "Stock is emptied before the loop". Where the program calls the deed
    // by the same name, the sentence tells what the program does.
    let early =
        re!(r"\b(?:before|beforehand|first|ahead|already|earlier|prior)\b").is_match(&lower);
    let lists = code.to_ascii_lowercase();
    if form!(r"\b([a-z_$][\w$]*) (?:is|was|are|were|gets?|got|has been|had been|have been|being) (?:\w+ )?(", CHANGES, r")\b")
        .captures_iter(&lower)
        .any(|c| {
            let own = c[2].get(..4).is_some_and(|stem| lists.contains(stem));
            names.contains(&c[1]) && (early || !own)
        })
    {
        return true;
    }
    // "The outer query returns", "each of the six branches yields".
    if re!(r"^(?:the|an?|this|that|each|every|one|both|all)(?: of (?:the(?: \w+)?|\w+))? (?:regular expression|(?:outer|inner|recursive|nested|main|first|second|last) (?:query|loop|cte|select|function)|(?:\w+ )?(?:branch(?:es)?|rounds?|passes|steps?|iterations?))\b").is_match(&lower) {
        return false;
    }
    // The noun may be longer than what was read so far: "this toy number
    // generator" is the program, "the code reviewer" is not.
    let next = rest.split(' ').next().unwrap_or("");
    let own = form!(OWN);
    let person = re!(r"^[a-z-]+(?:er|or|ist)$").is_match(next) && !own.is_match(next);
    if !person
        && (own.is_match(who)
            || own.is_match(next)
            || who.split(' ').any(|w| names.contains(w))
            // "This toy weight counter goes round".
            || names.contains(next) && rest.split(' ').nth(1).is_some_and(|w| own.is_match(w)))
    {
        return false;
    }
    // The first words after the subject hold its verb.
    let article = |w: &&str| {
        re!(r"^(?:an?|the|this|that|these|those|my|our|his|her|their|its|each|every)$").is_match(w)
    };
    let verbs = rest
        .split(' ')
        .take_while(|w| !article(w))
        .take(3)
        .collect::<Vec<_>>();
    // "A little set algebra" names a subject and sets nothing.
    let spoken = re!(
        r"\bset (?:algebra|theory|arithmetic|operations?|comprehensions?|differences?|unions?)\b"
    )
    .replace_all(rest, "it");
    let changes = form!(r"\b", CHANGES, r"\b").is_match(&spoken);
    let harmless = verbs
        .iter()
        .any(|v| form!("^", HARMLESS, "$").is_match(v.trim_end_matches([',', '.'])));
    if harmless
        && !form!(
            r"\b(?:that|which|to|and|then|so)\s+(?:\w+\s+)?",
            CHANGES,
            r"\b"
        )
        .is_match(rest)
    {
        return false;
    }
    // "We pick raffle winners by going round": a habit, with its own words.
    if re!(r"^(?:i|we|they|he|she)$").is_match(c.get(1).map_or("", |m| m.as_str()))
        && sentence::calm(&lower, code)
    {
        return false;
    }
    // A part of the listing as the thing it is done to. What a program is
    // about, such as rows and lists, a story may well speak of.
    let part = re!(r"\b(?:the|this|that|our|my|its|each|every|a|an)\s+(?:\w+\s+){0,2}?(?:programs?|scripts?|code|snippet|listing|source|copy|quer(?:y|ies)|loops?|print|conditions?|comparisons?|comparators?|operators?|assignments?|additions?|subtractions?|multiplications?|divisions?|plus|minus|asterisk|star|slash|(?:plus|minus|equals|comparison) signs?|statements?|function|lines?|indentation|variables?|constants?|literals?|arguments?|parameters?|insert|select|clause)\b|\bgreater-than\b|\bless-than\b|\bequals\s+sign\b").is_match(rest);
    part || changes
        && rest
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|w| names.contains(w))
}

/// Verbs for what somebody does to the data of a program.
const CHANGES: &str = r"(?:(?:empt(?:y|i)|clear|wip|reset|remov|delet|eras|chang|swap|replac|flip|add|insert|append|put|set|fill|doubl|tripl|halv|skip|drop|discard|break|broke|stop|overwr[io]t|cut|mov|shift|alter|edit|sort|shuffl|revers|truncat|drain|purg|blank|zero|nullif|negat|invert|increment|decrement|rais|lower|bump|sho[ov]|slip|sneak|snuck|typ|patch|modif|tweak|tamper|mess|corrupt|scrambl|steal|stole|eat|ate|tak|took|throw|threw|toss|scrub|flush|trim|chop|strip|prepend|push|pop)[a-z]*)";

/// The names a program binds, in lower case, without those of a letter.
fn names(code: &str) -> std::collections::HashSet<String> {
    re!(r"(?m)\b([A-Za-z_$][\w$]*)\s*(?:[-+*/%|&^]|//)?=[^=]|\b(?:for|let|const|var|def|function|TABLE)\s+([A-Za-z_$][\w$]*)|\b([A-Za-z_]\w*)\s+(?:INT|INTEGER|TEXT|REAL)\b")
        .captures_iter(code)
        .filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3)))
        .map(|m| m.as_str().to_ascii_lowercase())
        .filter(|w| w.len() > 1)
        .collect()
}

/// Whether a sentence tells of another state of the program than the one
/// shown: "our linter has turned both into", "on my side", "we never get to".
fn departs(text: &str) -> bool {
    re!(r"(?x)\b(?:turn|convert|rewr[io]t|translat|renam|switch|chang|replac|swap)\w*\s+(?:[^.;]{1,60}\s)?(?:into|to)\b.*\bafter\b
        | \b(?:has|have|had|'s|'ve)\s+(?:now|since|just|recently)\s+\w+(?:ed|en|n|t)\b
        | \b(?:i|we|he|she|they|someone|somebody|(?:a|an|the|my|our|his|her|their)\s+\w+)\s+(?:has|have|had)\s+already\s+\w+(?:ed|en|n|t)\b
        | \b(?:on|at|in)\s+(?:my|our|his|her|their)\s+(?:side|end|machine|copy|version|branch|screen|laptop|edition|printout|book|notes)\b
        | \b(?:never|don't|do\s+not|doesn't|does\s+not|didn't)\s+(?:get|gets|reach|reaches|make\s+it)\s+(?:to|as\s+far|that\s+far|past)\b
        | \b(?:i|we)\s+only\s+(?:run|press|call|use|take|keep|execute|load|feed|pass|look)\b
        | \bafter\s+that\b").is_match(text)
}

/// Whether the words around a program leave it and its result as they are.
pub(crate) fn steady(prose: &str, code: &str) -> bool {
    if foreign(prose) {
        return false;
    }
    read::sentences(prose).into_iter().all(|s| {
        let marked = sentence::marked(s, code);
        !(departs(&s.to_ascii_lowercase())
            || strays(&marked)
            || worked(&marked)
            || !marked.contains('?') && meddles(s, code))
    })
}

/// Whether an answer has the form that the words ask for. `prose` is the
/// text as written, before notes on the form are taken off.
pub(super) fn shaped(prose: &str, code: &str, answer: &str) -> bool {
    let reading = read::split(prose);
    let words = format!("{} {}", reading.request, reading.remarks);
    let marked = sentence::marked(&words, code);
    let value = serde_json::from_str::<serde_json::Value>(answer).ok();
    let lacks = |marks: &[char]| !answer.contains(marks);
    // "No brackets", "without the currency sign".
    let banned = re!(
        r"\b(?:no|without|omit|omitting|drop|dropping|strip|stripping|leave out|leaving out|not|avoid|nor|or|skip|remove|exclude)(?: (?:any|the|its|all|an?|surrounding|extra|enclosing|square|curly|round|outer|leading|trailing|added|additional|other|further|using|in|percent|currency|dollar|decimal|thousands|minus|plus))* (brackets?|parenthes[ei]s|braces?|quotes?|quotation|spaces?|whitespace|blanks?|commas?|punctuation|signs?|symbols?|units?|digits?|letters?|capitals?|capitalization|uppercase|lowercase|dots?|periods?|points?|decimals?|hyphens?|dashes?|dash|colons?|semicolons?|slashes|zeros?|zeroes|newlines?|separators?|percent|currency|accents?|numbers?)\b"
    );
    let kept = banned.captures_iter(&marked).all(|c| match &c[1] {
        "bracket" | "brackets" | "parenthesis" | "parentheses" | "brace" | "braces" => {
            lacks(&['[', ']', '(', ')', '{', '}'])
        }
        "quote" | "quotes" | "quotation" => {
            value.is_some() || lacks(&['\'', '"']) || answer.starts_with(['[', '(', '{'])
        }
        "space" | "spaces" | "whitespace" | "blank" | "blanks" => {
            // Between the items of a JSON value they are taken out.
            !answer.contains(char::is_whitespace)
                || value
                    .as_ref()
                    .is_some_and(|v| v.is_array() || v.is_object())
                    && marked.contains("json")
                    && !v_holds_space(answer)
        }
        "comma" | "commas" => lacks(&[',']),
        "separator" | "separators" => lacks(&[',', ' ', '-', '/', '|', ';']),
        "digit" | "digits" | "number" | "numbers" => !answer.contains(|c: char| c.is_ascii_digit()),
        "letter" | "letters" => !answer.contains(char::is_alphabetic),
        "capital" | "capitals" | "capitalization" | "uppercase" => {
            !answer.contains(char::is_uppercase)
        }
        "lowercase" => !answer.contains(char::is_lowercase),
        "dot" | "dots" | "period" | "periods" | "point" | "points" | "decimal" | "decimals" => {
            lacks(&['.'])
        }
        "accent" | "accents" => answer.is_ascii(),
        "zero" | "zeros" | "zeroes" => lacks(&['0']),
        "newline" | "newlines" => lacks(&['\n']),
        "unit" | "units" => {
            !answer.contains(|c: char| c.is_ascii_digit())
                || !answer.contains(char::is_alphabetic)
                    && lacks(&['$', '%', '\u{20ac}', '\u{a3}', '\u{a5}'])
        }
        // Signs, symbols, punctuation and whatever else is left.
        _ => answer
            .chars()
            .all(|c| c.is_alphanumeric() || c.is_whitespace()),
    });
    // "With the brackets taken off".
    let off = re!(r"\b(?:brackets?|parenthes[ei]s|braces?|quotes|spaces?|commas?|punctuation|signs?) (?:removed|stripped|dropped|omitted|taken (?:off|out)|left out|replaced)\b").is_match(&marked);
    kept && !off && laid(&marked, answer, value.as_ref())
}

/// Whether a space stands anywhere but between two items.
fn v_holds_space(answer: &str) -> bool {
    re!(r#""[^"]*\s[^"]*""#).is_match(answer)
}

/// Whether the answer is laid out as asked: "as a list", "in a column", "an
/// array of arrays".
fn laid(text: &str, answer: &str, value: Option<&serde_json::Value>) -> bool {
    use serde_json::Value;
    let items = value.and_then(Value::as_array);
    let json = text.contains("json");
    // "One string per row", "each row as an object", "nested".
    let inner = |kind: &str| {
        let every = |f: fn(&Value) -> bool| items.is_some_and(|items| items.iter().all(f));
        match kind.trim_end_matches('s') {
            "array" | "list" | "row" | "tuple" => every(Value::is_array),
            "pair" => every(|v| v.as_array().is_some_and(|v| v.len() == 2)),
            "triple" => every(|v| v.as_array().is_some_and(|v| v.len() == 3)),
            "object" | "dict" | "record" | "map" | "dictionarie" => every(Value::is_object),
            "string" => every(Value::is_string),
            "integer" => every(|v| v.is_i64() || v.is_u64()),
            "number" => every(Value::is_number),
            _ => true,
        }
    };
    let nested = re!(r"\b(?:array|list) (?:of|holding|containing|with) (?:(?:the|only|just|\w+-(?:element|item|value|column)|one|two|three|four|five|six|seven|single|inner|nested|json|bare|plain) )*(arrays?|lists|tuples|pairs|triples|objects|dicts|dictionaries|records|maps|strings?|integers?|numbers)\b")
        .captures_iter(text)
        .all(|c| inner(&c[1]));
    let each = re!(r"\b(?:one|an?) (array|list|tuple|object|dict|record|pair|string|integer|number) (?:per|for each|for every) (?:row|record|line|item)\b|\beach (?:row|record|item|line) (?:as|in|is|being|becoming) (?:its own |an? |one )?(?:json )?(array|list|tuple|object|dict|record|pair|string|integer|number)\b")
        .captures_iter(text)
        .all(|c| c.get(1).or(c.get(2)).is_none_or(|m| !json || inner(m.as_str())));
    let deep = !re!(r"\bnested (?:json|array|list)\b|\b(?:2d|two-dimensional) ").is_match(text)
        || items.is_some_and(|items| {
            !items.is_empty() && items.iter().all(|v| v.is_array() || v.is_object())
        });
    let keyed = !re!(r"\bwith (?:the )?(?:column names?|headers?|keys|labels|field names)\b")
        .is_match(text);
    if !(nested && each && deep && keyed) {
        return false;
    }
    let lines = answer.lines().count();
    // Lines, columns, separators.
    if re!(r"\bin (?:an? |one )?(?:single )?columns?\b|\b(?:one|each|a number|an integer) (?:per|on (?:its|their|a|an|one|separate)(?: own)?(?: new| separate)?) lines?\b|\b(?:separate|different|two|three|four|five|own|successive|individual) lines\b|\bvertical\w*\b|\bstacked\b|\bunder(?:neath)? each other\b|\bline by line\b|\bdown the page\b").is_match(text)
        && lines < 2 && !json
    {
        return false;
    }
    if re!(r"\b(?:comma-separated|separated by (?:\w+ )?commas?|commas? between|csv)\b").is_match(text)
        && !answer.contains(',')
        || re!(r"\b(?:semicolons?|dashes|hyphens|slashes|pipes|tabs|colons|plus signs|underscores|dots|bars)\b").is_match(text)
            && !json && re!(r"\b(?:separated|joined|split|delimited|divided|linked|glued|connected|with|between|by)\b").is_match(text)
            && answer.contains(' ')
        || !json && re!(r"\b(?:joined|glued|run|stuck|pushed|squeezed) (?:together|up)\b|\bas (?:one|a single) (?:number|integer|word|figure)\b").is_match(text)
            && answer.contains(' ')
    {
        return false;
    }
    // "As a list", "in a table", "in words".
    let shape = re!(
        r"\b(?:as|in|into|like|using|with|inside|within|between) (?:(?:an?|the|one|its|their|plain|bare|valid|python|L|ordinary|single|proper|square|round|curly|short|full|complete|double|matching) )*(lists?|arrays?|tuples?|sets?|dict|dictionary|object|tables?|markdown|bullets?|bulleted|csv|xml|html|yaml|sentences?|words|english|roman|hex\w*|binary|octal|scientific|quotes|quotation|brackets?|parenthes[ei]s|braces?|percent\w*|fractions?|floats?|currency|euros?|dollars?|capitals|uppercase|lowercase|period|full stop|reverse|backticks|bold|italics|columns?|grid)\b"
    );
    shape.captures_iter(text).all(|c| {
        let word = &c[1];
        match word {
            "list" | "lists" | "array" | "arrays" => {
                answer.starts_with('[')
                    || re!(r"\b(?:in|inside|into|with) (?:\w+ ){0,4}(?:list|array)\b")
                        .is_match(&c[0])
                        && !c[0].starts_with("in ")
                        && !c[0].starts_with("into ")
            }
            "tuple" | "tuples" | "parenthesis" | "parentheses" => answer.starts_with('('),
            "set" | "sets" => c[0].starts_with("with ") || answer.starts_with('{'),
            "dict" | "dictionary" | "object" | "brace" | "braces" => {
                answer.starts_with('{') || c[0].starts_with("in ") || json
            }
            "bracket" | "brackets" => answer.starts_with('['),
            "quote" | "quotes" | "quotation" => answer.starts_with(['"', '\'']),
            "word" | "words" => {
                !answer.contains(|c: char| c.is_ascii_digit()) || c[0].starts_with("with")
            }
            // Tables and columns of the data are spoken of as well.
            "table" | "tables" | "column" | "columns" => {
                !re!(r"^(?:as|in|into|like) (?:an? |one |markdown )").is_match(&c[0]) || lines > 1
            }
            "float" | "floats" => answer.contains('.'),
            _ => false,
        }
    })
}
