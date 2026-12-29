//! What a sentence nobody took as a rule must look like to be left alone.
//! The default is to refuse: it has to be a request, a pointer to the data,
//! the sender's own story or a courtesy, clause by clause, and hold no unread
//! word that could change what was said before it.

use crate::harness::pattern::Regex;

/// Words that turn, repeat, resize or single out something said elsewhere.
const TURNS: &str = "half halves double doubles doubled twice thrice triple once again another one ones two \
    three four five six seven eight nine ten both other others rest remainder remaining more less \
    fewer extra few several some many much most none all missing lost swap swaps swapped exchanged reverse \
    reversed opposite backwards round true false untrue fact actually instead wrong mistake \
    later earlier sooner added adds dropped removed left gone done redone repeat repeats \
    repeated restart starts started over end ends ended beginning first last next previous latter \
    former second third final only just except apart unless if whether still already yet too also \
    even longer long smallest largest biggest lowest highest least latest earliest oldest newest \
    same different way ways changed changes change else besides however though although \
    actual really supposed cut short off away until whenever wherever anyone everyone \
    everything anything something somebody someone nobody every each any either neither \
    old older newer current former draft final fake fakes sample samples joke guess mixed messed \
    little bit stale nearly almost yesterday's slip missed gift copy version void skip skipped ignore ignored count counts counted become becomes became turn turns turned \
    keep keeps kept goes go went put puts take takes took taken moved move moves";

/// Turning words that a request may use of the result it asks for.
const ASKED: &str = "each every all many much most both one ones two three four five six seven eight nine ten \
    over away left go goes went take takes took taken put way end ends any actually really everyone keep keeps \
    some several few some smallest largest biggest lowest highest first some still whether round \
    off just only same different missing lost added more someone somebody anyone changed count counts counted done";

/// Of those, the words that only a question may hold: "add up what is left"
/// asks for another sum.
const NARROWS: &str = "over left off round only missing lost added changed gone went goes away";

fn listed(list: &'static str, word: &str) -> bool {
    crate::harness::wordlist::has(list, word)
}

/// Asks for the result.
fn request() -> &'static Regex {
    re!(
        r"(?-u)^(?:(?:so|and|but|now|ok|okay|hi|hello|hey|today|here|then|please|also|finally|task|question|request|goal|job|aim|what we need|we'd like to know|q|every (?:year|month|week)|(?:at|by) the end of [a-z ]{2,24}?)[,: ]+)*(?:(?:please |kindly )?(?:find|work out|calculate|compute|determine|figure out|establish|select|choose|pick|identify|check|help|add up|sum up|(?:tidy|clean up|clean|deduplicate|balance|go through) (?:the|this|these|our|my)|reconcile|compare|total|tell (?:me|us)|give (?:me|us) (?:the|a|my|our) (?:\w+ )?(?:total|sum|names?|answer|figures?|numbers?)|look (?:up|at)|use the (?:tables?|lists?|data) (?:below|above) to)\b|(?:can|could|would|will) (?:you|u|someone|somebody|anyone)\b|what (?:is|are|was|were|do|does|did|should|would|will|has|have)\b|which [a-z]+\b|who (?:is|are|was|were|should|has|gets|wins|comes)\b|how (?:much|many|long|far|is|are|do|does|did)\b|(?:find|work) out\b|(?:i|we) (?:(?:just|really|only|now|also) )?(?:need|want|should like|would like|wish to|would love|have to|must|am trying|are trying|am looking|are looking|am after|are after|wish|wonder)\b|(?:i'm|we're) (?:trying|looking|after|wondering)\b|(?:i'd|we'd) (?:like|love)\b|(?:my|your|our|the|this) (?:task|job|goal|aim|question|request|problem|idea) (?:is|here is)\b|(?:let's|let us|lets|we are going to|we're going to|i am going to|i'm going to) (?:find|see|work out|look|figure out|choose|pick|select|calculate|add up)\b|(?:for|from|with|using) (?:the|this|these|each|every|our|my) [a-z ]{2,40},? (?:please )?(?:find|work out|calculate|compute|determine|figure out|select|choose|pick|tell me)\b)|\b(?:has|have|had) (?:been )?asked (?:me |us |for |to |how |what |which |who )|\bneeds? (?:to know|to be|to find|to work out|to see|the|a|an|our|your|this|these)\b|\bwish(?:es)? to (?:know|see|find)\b|\b(?:is|are) (?:required|wanted|needed)$|^(?:need|want|wanted|needed|looking for) (?:the|a|an|each|every|one|all|our|my|grand|total|lowest|names?|to know|someone|help|[0-9]+)\b|\bto be (?:totalled|worked out|calculated)\b|\bbe (?:reported|totalled|worked out|calculated|found|determined)$|\bwants? (?:to know|to find|to see|to work out|the|a|an|this|us|me|one)\b|\b(?:would|'d) like (?:to know|to see|the|a|an|this|someone)\b|\b(?:has|have|need|needs) to (?:know|find|work out|decide|choose|pick|check|tell|send|report)\b"
    )
}

/// Sends the reader to the data or the rules.
fn pointer() -> &'static Regex {
    re!(
        r"(?-u)\b(?:below|underneath|beneath|attached|enclosed|pasted|as follows|the following|follows)\b|^(?:(?:and|so|now|ok|right|hey|first)[, ]+)*(?:here(?:'s| is| are| you)|(?:this|that|these|those) (?:is|are|was|were) (?:how|who|what (?:i|we|they|you) (?:have|had|need|got|know|want|charge|charged|counted|found|wrote|wrote down|are owed)|the|a|an|my|our|your|[a-z]+(?:'s|s') [a-z]+)\b|(?:the|these|those) (?:two|three|four) (?:tables|lists|sheets|blocks) are\b|there are (?:two|three|four) (?:[a-z]+ )?(?:tables|lists|sheets|blocks|parts)\b|(?:above|below)(?:,|:| is| are)|in (?:this|the) (?:table|list) (?:is|are)|(?:each|every) (?:[a-z]+ ){1,2}has (?:(?:a|an|its) (?:number|count|set)|how many)\b|(?:this|that)'s (?:the|a|an|my|our)|(?:you are|you're|you have been|you've been|we have|you have|i have|i've got|we've got) (?:given |got |been given )?(?:the|a|an|my|our|two|three|four|some)|(?:the|these|those|my|our|this|each|every) (?:[a-z]+ ){0,3}?(?:tables?|lists?|sheets?|rosters?|logs?|data|names|times|readings|results|periods|rows?|lines?|columns?|rules?|entry|entries|records?|input|inputs|figures|numbers) (?:below|here|shows?|gives?|has|have|holds?|contains?|lists?|says?|(?:comes?|came) (?:from|in|first|last|next|below)|(?:is|are|was|were)(?: all| also| now| simply| just)? (?:below|above|here|listed|given|shown|set out|laid|attached|enclosed|pasted|copied|typed|as follows|unordered|unsorted|sorted|ordered|jumbled|mixed|correct|complete|right|real|in (?:the|no|any|random|arbitrary|time|date) [a-z ]*order|not in [a-z ]*order))|what follows|(?:heres|here's|thats|that's) (?:who|what|the|my|our|how|where))\b|\blike this$|\b(?:held|had|contained|holds|contains) (?:these|the following)\b|^where the data (?:is|lives)\b"
    )
}

/// The sender talking about themselves, the message or the occasion.
fn story() -> &'static Regex {
    re!(
        r"(?-u)^(?:(?:so|and|but|well|now|ok|okay|anyway|today|yesterday|every (?:year|month|week|spring|summer|autumn|winter),?|as (?:you|i) (?:know|said),?|once a (?:year|month|week),?|at the moment,?)[, ]+)*(?:(?:i|we|you|he|she|they)(?:'m|'re|'ve|'d|'ll| am| are| is| was| were| have| has| had| do| did| will| can| could| would| may| might)?(?: (?:always|just|really|usually|only|also|now|never|often|not|been))*(?: (?:hope|hoping|know|think|trust|believe|forget|forgot|promise|promised|ask|asked|asking|try|tried|trying|check|checked|typed?|copied|pasted|exported|wrote|written|writing|do this|did this|do it|run|look after|manage|organi[sz]\w+|volunteer\w*|help\w*|spent|gave up|get(?:ting)? ready|preparing|planning|about to|closing|new|sure|afraid|sorry|grateful|waiting|a|an|good|bad|not good|terrible|hopeless|stuck|busy|late|tired|on holiday|in charge|responsible|treasurer|secretary|away|find everything|see|have questions|coming|going to|got|would rather|rather|teach|sent|send|glad|happy|recall|remember|will recall|will see|will find|will notice|go through|sending|holding|organising)\b)|(?:my |our |the |a |an |one of (?:my|our) )?(?:[a-z]+ ){1,4}?(?:have exported|has exported|asked|asks|wants|needs|is waiting|are waiting|is away|is on holiday|is coming|are coming|meets?|usually does|has asked|have asked|will want|left no|matters|is due|is waiting|is happy|agreed|typed|keeps asking|deserves?)\b|(?:it|this|that) (?:is|was|has|has been|would be|will be|'s) (?:for|about|(?:a|an|our|my) (?:very |rather |bit of a )?(?:busy|quick|long|short|annual|yearly|mess|shame|pity|school|charity|favourite|first|report|lot)|urgent|good|great|nice|helpful|useful|easy|hard|fine|important|quick|all i|everything|not urgent)\b|(?:this|it) (?:came up|goes|works like this|has to be right|is urgent)\b|(?:the|these|those|our|my) (?:rules?|figures|data|numbers) (?:is|are|was|were) (?:simple|fiddly|real|correct|complete|agreed|typed|checked|the ones|strict|the same)\b|(?:it's|that's) (?:for|about|all|everything|it)\b|the (?:[a-z]+ ){1,3}(?:was|were) (?:considered|discussed|presented|laid before the \w+)$)"
    )
}

/// Greetings, thanks and names at the end of a letter.
fn courtesy() -> &'static Regex {
    re!(
        r"(?-u)^(?:(?:ok|okay|right|hi|hello|hey|dear|good (?:morning|afternoon|evening|day)|morning|afternoon|evening|greetings)(?: (?:there|all|everyone|team|sir|madam|folks|both|colleagues?|friends?|[a-z]+))?(?: [a-z]+)?|(?:many |with )?(?:thanks|thank you|ta|cheers|much appreciated)(?: (?:in advance|very much|so much|a lot|again|for (?:your|the|any|all your) (?:help|time|trouble|assistance)|everyone|all|you|for [a-z ]{2,24}))*|(?:best|kind|warm|yours)(?: (?:regards|wishes|sincerely|faithfully|truly))?|regards|sincerely|fwd|re|fw)$"
    )
}

/// Where one clause of a sentence ends and another begins.
fn joint() -> &'static Regex {
    re!(
        r"(?-u)[;:()]| - |, (?:and|but|so|because|as|since|which|while|though|although|where|with)\b|,? (?:but|because|so that|whereas|which means)\b|,? (?:and|so) (?:i|we|it|he|she|they|the|this|that|my|our|you)\b|, "
    )
}

/// "Columns: clinic, trust", "Place: the front desk".
fn field() -> &'static Regex {
    re!(
        r"(?-u)^(?:data|columns?|place|site|subject|topic|title|worksheet|task|job|goal|request|from|to|date|spec|inputs?|output|output wanted|what to compute|wanted|purpose|background|context|exercise|problem|project|event|things to know|notes?|client|customer|re|fwd|ticket|summary):? "
    )
}

/// The opening of a scene: somebody and what they do, not what holds for all.
fn scene() -> &'static Regex {
    re!(
        r"(?-u)^(?:a|an|our|my|the|this|we|i|you|\d+|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|every (?:year|month|week|spring|summer|autumn|winter)|each (?:year|month|week|spring|summer|autumn|winter)|ok|it (?:was|is|has)|there (?:is|are|was|were)|at|in|on|for|after|since|as) "
    )
}

/// Words that lay down what is to happen, or say who gets off lightly.
const DECREES: &str =
    "may must should shall can cannot might ought gets pay pays owe owes free gift gifts \
    cheap cheaper dearer generous special if unless allowed entitled own";

/// Words that lean on something said before.
const LEANING: &str = "it them that those these they one ones theirs he she hers";

/// Verbs that make a statement of a run of words.
const STATES: &str = "matter matters mean means went is are was were has have had do does did will would shall should may might must can could \
    get gets pay pays cost costs owe owes give gives come comes make makes work works apply applies \
    show shows need needs want wants let lets run runs belong belongs fall falls rise rises win wins lose loses \
    cover covers hold holds become use uses said says gave paid came";

/// Whether a sentence can be left out of the reckoning. `read` says which
/// stretches some reader took; `data` which words name the tables or money.
pub(super) fn harmless(
    low: &str,
    kind: Kind,
    read: &dyn Fn(usize, usize) -> bool,
    data: &dyn Fn(&str) -> bool,
    known: &dyn Fn(&str) -> bool,
) -> bool {
    let words: Vec<(usize, &str)> = re!(r"(?-u)[a-z0-9']+")
        .find_iter(low)
        .filter(|m| !read(m.start(), m.end()))
        .map(|m| (m.start(), m.as_str()))
        .collect();
    if courtesy().is_match(low) {
        return true;
    }
    // Past the opening every word has to be one the problem uses elsewhere or
    // one of letters and lists: a new thing brought up here may be a rule.
    let states = |part: &str| {
        part.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| listed(STATES, w))
    };
    // An opening sets the scene, or is a heading or a bare request.
    let bare = !states(low)
        && !words.iter().any(|(_, w)| super::guard_words::denial(w))
        && !words
            .iter()
            .any(|(_, w)| listed(LEANING, w) || listed(ACTORS, w) || *w == "only");
    // The shorter it is, the plainer it has to say what is wanted.
    let aims = re!(r"(?-u)\b(?:needs?|wants?|asked|(?:choos|pick|select|shortlist|hir|appoint|bill|total|work|prepar)ing)\b").is_match(low);
    let sends = re!(
        r"(?-u)^(?:please )?(?:work out the (?:total|sum)|audit the|reconcile the|below (?:is|are) )"
    )
    .is_match(low);
    let least = match (sends, aims) {
        (true, _) => 6,
        (_, true) => 8,
        _ => 10,
    };
    let long = kind == Kind::Opening && (words.len() >= least || bare);
    if !long && (kind != Kind::Title || states(low)) {
        let plain = |w: &str| {
            let w = w.strip_suffix("'s").unwrap_or(w);
            listed(PLAIN, w) || listed(SMALL, w) || listed(TURNS, w) || data(w) || known(w)
        };
        // "How much postage should Hill Studio budget for?" asks for the
        // same thing; "in" or "after" something new would not.
        let bends = |at: usize| {
            re!(r"(?-u)\b(?:in|into|as|with|without|after|before|if|unless|excluding|including|than|to|of|only)(?: (?:the|a|an|our|my|their|all))? $").is_match(low.get(..at).unwrap_or(""))
        };
        let asked = kind == Kind::Question;
        let about = words.iter().filter(|(_, w)| data(w) || known(w)).count() >= 2;
        let fresh = words.iter().enumerate().any(|(k, (at, w))| {
            // "The freight charge": a new word may only say which kind of
            // thing already spoken of, and may not grade it.
            // "Each row is a stall with its average stars" tells the columns.
            let count = re!(r"(?-u)\bhow many [a-z]+ $").is_match(low.get(..*at).unwrap_or(""));
            let told = (count || ["average", "mean", "avg"].contains(w))
                && re!(r"(?-u)^(?:each|every) (?:row|line|entry)\b|^the table\b").is_match(low);
            if told {
                return false;
            }
            let grades = [
                "er", "est", "ed", "ing", "average", "mean", "half", "full", "net", "gross",
            ]
            .iter()
            .any(|e| w.ends_with(e));
            let kind = words.get(k + 1).is_some_and(|(next, n)| {
                low.get(at + w.len()..*next)
                    .is_some_and(|gap| [" ", "-"].contains(&gap))
                    && !listed(SMALL, n)
                    && !listed(TURNS, n)
                    && (data(n) || known(n))
            });
            !plain(w) && (grades || !kind) && !(asked && about && !bends(*at))
        });
        if fresh {
            return false;
        }
    }
    // "These are last month's" says the data is of another time.
    if re!(r"(?-u)^(?:this|that|these|those|it|they|the \w+)(?: is| was| are| were|'s|'re) (?:all |only |just |really |still |from )?(?:last|next|old|yesterday)\b").is_match(low) {
        return false;
    }
    // "Kind to anybody who has had a hard winter" picks some of the people.
    if kind != Kind::Question && re!(r"(?-u)\b(?:any(?:one|body)|every(?:one|body)|whoever|those|ones|people) (?:who|that|with|from|in|at|near|on)\b").is_match(low) && !request().is_match(low) {
        return false;
    }
    let parts = clauses(low);
    let some = |pattern: &Regex| parts.iter().any(|p| pattern.is_match(p.2));
    let asks = kind == Kind::Question || some(request());
    let told = some(story());
    let shown = pointer().is_match(low) || told || kind == Kind::Opening || kind == Kind::Title;
    let turned = |w: &str| {
        listed(TURNS, w)
            && !(asks && listed(ASKED, w) && (kind == Kind::Question || !listed(NARROWS, w)))
            && !(shown && listed(SHOWN, w))
            && !(kind == Kind::Opening && listed(KEPT, w))
    };
    if words.iter().any(|(_, w)| turned(w)) {
        return false;
    }
    let about = words.iter().any(|(_, w)| data(w));
    // Nothing was said yet that "them" or "that one" could mean.
    let leans = words.iter().take(6).any(|(_, w)| listed(LEANING, w));
    let decrees = words.iter().any(|(_, w)| listed(DECREES, w));
    // "I would like it smaller": the asking has to be for the result itself.
    let work = re!(
        r"(?-u)\b(?:work|figure|sort|add|total) (?:it|this|that|these|those|them)(?: all)? (?:out|up)\b|\b(?:clean|tidy|check) (?:it|this|them)\b|\bhelp\b|\bwith (?:it|this|that)\b|\bdo (?:it|this|that)\b"
    );
    if asks && leans && !about && !work.is_match(low) {
        return false;
    }
    // "You need to know that the clock runs fast": an announcement not read.
    if re!(r"(?-u)\b(?:know|understand|remember|aware|told|bear in mind|note) that\b").is_match(low)
    {
        return false;
    }
    // "That was the price before the sale": said of the data, and not read.
    if kind == Kind::Later
        && re!(r"(?-u)^(?:that|this|it|those|these|they) (?:was|were|had|used to)\b").is_match(low)
    {
        return false;
    }
    // "The names of the ones who missed out" asks for others than the rules do.
    if re!(r"(?-u)\b(?:ones?|those|people|person|names?) (?:who|that|which) (?:missed|lost|failed|came|left|were|was|are|is|did|didn't)\b|\bout of place\b").is_match(low) {
        return false;
    }
    match kind {
        Kind::Title => return !decrees,
        Kind::Question => return true,
        Kind::Opening
            if !decrees
                && scene().is_match(low)
                && words.len() >= 8
                && !leans
                && !settles(low, data)
                && !words.iter().any(|(_, w)| super::guard_words::denial(w)) =>
        {
            return true
        }
        _ => {}
    }
    // A request asks for something the tables or the money can answer:
    // "give me that" leaves open what "that" is.
    if asks {
        if words.iter().any(|(_, w)| super::guard_words::denial(w)) {
            return false;
        }
        let enough = about
            || kind == Kind::Opening
            || re!(r"(?-u)^(?:find|show me|tell me) (?:out )?(?:where|which|what|who)$|^(?:then |finally |now )?(?:add up|total up|sum up|add together) (?:all )?(?:the|these|those) (?:[a-z]+ )?[a-z]+$").is_match(low);
        return enough;
    }
    // A label and what stands behind it, with no statement made.
    // "Register of electors": a heading typed as a line of its own.
    let named = kind == Kind::Opening
        && re!(r"(?-u)^(?:the )?[a-z'-]+(?: [a-z'-]+)? (?:of|on) [a-z ,'-]+$").is_match(low);
    let first = low.split(' ').next().unwrap_or("");
    let bare = named && !decrees && !leans
        || field().is_match(low)
        || kind == Kind::Opening
            && !decrees
            && !leans
            && about
            && !listed(ACTORS, first)
            && !words.iter().any(|(_, w)| super::guard_words::denial(w));
    if bare && !states(low) {
        return true;
    }
    // Each clause has to be understood, or be a run of names with no verb.
    for (k, (from, to, part)) in parts.iter().enumerate() {
        let left: Vec<&str> = words
            .iter()
            .filter(|(at, _)| at >= from && at < to)
            .map(|w| w.1)
            .collect();
        // Nothing left, or only what a known turn of phrase was said of.
        let all = part
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '\'')
            .filter(|w| !w.is_empty())
            .count();
        let fresh = !left.is_empty()
            && !(left.len() < all && left.iter().all(|w| listed(SMALL, w) || data(w)));
        let named = part.split(' ').any(data);
        let denied = left.iter().any(|w| super::guard_words::denial(w));
        // A tail such as "add it" or "we split it" does something.
        let acts = left
            .first()
            .is_some_and(|w| super::guard_words::orders(w) || listed(ACTORS, w))
            || left.len() > 1 && left.iter().any(|w| ["it", "them"].contains(w));
        let mine = story().is_match(part);
        let fits = !denied
            && (pointer().is_match(part) || request().is_match(part) || courtesy().is_match(part))
            || mine && (!named || handled().is_match(part))
            || !denied
                && !acts
                && !left.iter().any(|w| listed(STATES, w))
                && (named || (k > 0 || left.len() < all) && left.len() <= 4)
            || k == 0 && left.len() <= 3 && field().is_match(low);
        if fresh && !fits {
            return false;
        }
    }
    true
}

/// "The hall is closed for part of the day" lays down how things are, where
/// "the club is choosing a captain" only tells what goes on.
fn settles(low: &str, subject: &dyn Fn(&str) -> bool) -> bool {
    let words: Vec<&str> = low
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .collect();
    let teller = words.iter().take(2).any(|w| {
        [
            "i", "we", "you", "i'm", "we're", "i've", "we've", "there", "here", "below", "these",
            "this",
        ]
        .contains(w)
    });
    let goes = [
        "asked", "needed", "wanted", "due", "about", "required", "ready", "supposed", "meant",
        "trying", "to",
    ];
    !teller
        && (words.get(1).is_some_and(|w| subject(w))
            || words.windows(2).any(|pair| {
                let (Some(verb), Some(next)) = (pair.first(), pair.get(1)) else {
                    return false;
                };
                ["is", "are", "was", "were"].contains(verb)
                    && !next.ends_with("ing")
                    && !goes.contains(next)
            }))
}

/// The clauses of a sentence and where they stand, each without its joining
/// word.
fn clauses(low: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut from = 0;
    let ends = joint().find_iter(low).map(|m| (m.start(), m.start() + 1));
    for (to, next) in ends.chain(std::iter::once((low.len(), low.len()))) {
        let part = low
            .get(from..to)
            .unwrap_or("")
            .trim_matches(|c: char| !c.is_ascii_alphanumeric());
        let part = ["and ", "but ", "so ", "because "]
            .iter()
            .find_map(|w| part.strip_prefix(w))
            .unwrap_or(part);
        out.push((from, to, part));
        from = next;
    }
    out
}

/// What the sender did with the data on its way here.
fn handled() -> &'static Regex {
    re!(
        r"(?-u)^(?:i|i've|we|we've)(?: have)?(?: just| only)? (?:copied|typed|pasted|exported|wrote|written|checked|attached|listed|put|see)\b"
    )
}

/// Who a clause is about when it says that somebody does something.
const ACTORS: &str = "i we you he she they it think multiply go use swap turn read forget knock";

/// Words of number that belong to a description of the data.
const SHOWN: &str = "each every all several some many any few actually";

/// Verbs that tell what a business does, where the scene is set.
const KEPT: &str = "keep keeps kept started take takes took put holds going adds puts";

/// Where a sentence stands.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Opening,
    /// A line of its own with no closing mark.
    Title,
    Question,
    Later,
}

/// Words that make a title or a name in a list more than a name.
pub(super) fn turning(name: &str) -> bool {
    name.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '\'')
        .any(|w| {
            listed(TURNS, w)
                && ![
                    "count", "counts", "counted", "end", "last", "first", "one", "two", "three",
                    "over",
                ]
                .contains(&w)
                || super::guard_words::denial(w)
                || super::guard_words::hard(w)
        })
}

/// Words that send the reader back or turn a rule over, whatever sentence
/// they stand in.
const BACK: &str =
    "again redone redo repeat repeats repeated restart reversed reverse backwards opposite \
    swapped exchanged true false untrue undone";

pub(super) fn sends_back(word: &str) -> bool {
    listed(BACK, word)
}

/// Whether a colon here ends a sentence of its own: what follows opens with a
/// capital and is a whole sentence in turn, not a value or a list.
pub(super) fn colon_ends(text: &str, at: usize) -> bool {
    let next = text.get(at + 1..).unwrap_or("");
    re!(r"(?-u)^\s+[A-Z][a-z']* [a-z'][A-Za-z', ]*[.?!](?:\s|$)").is_match(next)
}

/// Whether a sentence begins after this space though no stop ends the one
/// before: "... and nothing else We pay for them".
pub(super) fn runs_on(text: &str, at: usize) -> bool {
    let next = text.get(at + 1..).unwrap_or("");
    let lead = text.get(..at).unwrap_or("");
    let ended = re!(
        r"(?-u)(?i)\b(?:(?:nothing|anything) (?:else|further|more)|no (?:other|extra|further|more) [a-z]+|no \$(?: sign)?|that(?:'s| is|s) (?:it|all)|please|pls|thanks|ta)$|\)$|\$$"
    );
    // A small word with a capital, though no name: "... of names Everything".
    let first = next.split(' ').next().unwrap_or("");
    let small = first.trim_end_matches("'s").to_ascii_lowercase();
    let opens = !["i", "i'm", "i'd", "i've", "i'll", "a", "one", "two", "three", "four", "day", "single", "first", "last"].contains(&small.as_str())
        && first.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && first.bytes().skip(1).all(|c| c.is_ascii_lowercase() || c == b'\'')
        && next.as_bytes().get(first.len() + 1).is_some_and(u8::is_ascii_lowercase)
        && (listed(PLAIN, &small) || listed(SMALL, &small) || listed(TURNS, &small))
        && !re!(r"(?-u)^(?:january|february|march|april|may|june|july|august|september|october|november|december|[a-z]+day|spring|summer|autumn|winter)$")
            .is_match(&small);
    let ran = lead
        .ends_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == ')' || c == '$');
    ran && (opens
        // "Only to One and Two": a name behind a joining word.
        && !re!(r"(?-u)\b(?:and|or|to|a|an|the|of|in|for|at|from|with|is|on|by|both|than|as|called|named)$").is_match(lead)
        || ended.is_match(lead) && re!(r"(?-u)^[A-Z][a-z']* [a-z]").is_match(next))
}

/// Everything in the sentence was a known turn of phrase.
pub(super) fn trivial(free: &[&str]) -> bool {
    free.len() <= 6 && free.iter().all(|w| listed(SMALL, w))
}

/// Words of letters, lists and asking, which bring up no rule.
const PLAIN: &str = "gave meeting pricing determined compared built period sign signed logged noted laid held entered used readings space money income roster rota runs what what's whats which who whose where when how can could would will should shall do does did \
    have has had been am i'm we're i'd we'd i've we've it's its here here's heres there there's that's thats let let's if since \
    from into up about across per between under over above below beneath underneath further down like while before after \
    subject fwd fw re worksheet sheet sheets worksheets spreadsheet input inputs output task question request problem exercise report summary notes note specification \
    data table tables table's list lists log logs block blocks column columns section page details information rules rule steps step \
    need needs want wants wanted needed know tell see look looks find found start calculate compute determine work worked works working \
    check checked add up added sum total totals totalled compare measure decide choose pick select identify figure figures number numbers \
    apply applied order ordered random jumbled jumble mixed sorted unsorted arrange arranged top bottom listed set shown shows show gives given give \
    follows following followed attached enclosed pasted copied typed exported written wrote wrote sent send sending \
    he she me us him her their someone somebody people everybody everyone nobody anyone \
    today today's yesterday tomorrow now this week week's month month's year year's quarter term season day days time times morning afternoon evening \
    january february march april june july august september october november december \
    monday tuesday wednesday thursday friday saturday sunday spring summer autumn winter \
    out together overall altogether combined come doing calculates contains format resulting required things run grand avg \
    trying try tried hope sorry glad grateful happy help helps appreciated kindly able asked asking ask wonder wondering \
    going go get got make makes made done use using clean tidy issue issued bill bills due owed late \
    not don't can't too also again back once always never really very quite rather much many few each every all any some \
    must may might long short right correct ready sure exactly exact simple easy \
    issue finance accounts office manager committee team everything first last next more than other others one two three four five six \
    seven eight nine ten eleven twelve thirteen fourteen fifteen";

/// Joining words that say nothing alone.
const SMALL: &str = "a an the and or but so as it is are was be that this these those in on at to of for by i we you \
    then please pls plz sorry just my our your with them they output give write reply return send answer result only \
    hi hello hey thanks thank ok okay job task quick first";

/// True when a label or a title is more than a name: a sentence ends inside
/// it. "K. Ito" and "Dr. Moss" are names all the same.
pub(super) fn talks(label: &str) -> bool {
    re!(r"(?-u)(?:[A-Za-z0-9]{4,}|(?:^|\s)[a-z][a-z']*)[.?!] |[.?!]$").is_match(label)
}

/// Words that bring up nothing new.
pub(super) fn plain(word: &str) -> bool {
    listed(PLAIN, word) || listed(SMALL, word)
}

/// Words that turn a rule, other than the plain "each" and "every".
pub(super) fn turns(word: &str) -> bool {
    listed(TURNS, word) && !listed(SHOWN, word)
}
