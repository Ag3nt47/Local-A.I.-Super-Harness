//! Turns of phrase that say nothing about the sums.

use super::Prose;

impl Prose {
    /// Takes the wordings that say nothing about the sums: thanks, requests,
    /// "nothing else" and the like.
    pub(super) fn idioms(&self) {
        // "(1) ... (2) ..." inside a sentence numbers its parts.
        let listed = self.sents.iter().any(|s| s.low.contains("(1)"));
        for s in &self.sents {
            // "Give only the JSON" comes after the form was told.
            s.takes(re!(
                r"(?-u)^(?:and |please |just )?(?:give|write|send|return|print|output|reply with|answer with) (?:only|just) (?:that|this|it|the (?:json|answer|result|total|number|array|object|names?|list))$|^(?:read|see|look at|go through|study) (?:the|these) (?:[a-z]+ )?[a-z]+ below$"
            ));
            if listed {
                s.takes(re!(r"(?-u)\(\d\)"));
            }
            // "It was noted that ..." tells what follows as minutes do; the
            // reason after "because" changes no rule.
            s.takes(re!(
                r"(?-u)\bit (?:was|is|has been|had been) (?:(?:also|further|then|next|again) )?(?:explained|reported|noted|resolved|agreed|stated|recorded|confirmed|decided|pointed out)(?: (?:also|further))?(?: that\b)?|\bbecause\b|\b(?:after|before)-(?:school|work|hours|dinner|lunch)\b|\b(?:three|four|five|six|seven|eight|nine|ten|eleven|[3-9]|11)-a-side\b"
            ));
            // "the four rules below", "three of us".
            s.takes(re!(
                r"(?-u)(?:^|[a-z(,:] ?)\b(?:two|three|four|five|six|seven|eight|[2-8]) (?:\w+ )?(?:rules|steps|conditions|checks|things|instructions|paragraphs)\b|\b(?:two|three|four|five|six) (?:kinds|types|sizes|sorts|categories)\b|\b(?:two|three|four|five|six) of (?:us|them)\b|\ball (?:two|three|four|five|six)(?: of (?:these|them|those))? (?:are|is|tie|ties|match|agree)\b"
            ));
            s.takes(re!(r"(?-u)\bsort out (?:which|who|what)\b|\ball sorts of\b|\b(?:would|will|do|does|did|ha\w+)(?: not|n't) (?:come|came|add up|look|seem) (?:out )?right\b|\bhere and there\b"));
            // "rule 2", "steps 1 and 2": pointers to other lines.
            s.takes(re!(
                r"(?-u)\b(?:rules?|steps?|tests?|checks?|conditions?|points?|paragraphs?|clauses?|sections?|items?|parts?|notes?) (?:\d|[a-d])\b(?:(?:,| and| \+| plus| &| or) (?:\d|[a-d])\b)*|\b(?:in|the) (?:the )?correct order\b|\binterest-free\b"
            ));
            s.takes(re!(
                r"(?-u)\b(?:and |with |but )?(?:nothing (?:else|more|further|besides|added|around it|at all|except|but|other than|apart from|beyond)|no (?:other |extra |additional |further |accompanying |surrounding )?(?:text|words|prose|commentary|comment|comments|explanation|explanations|notes?|preamble|working|workings|chat|output|units?|labels?)(?: else| more| further| besides| added| around it| at all| is to be given)?)\b"
            ));
            s.takes(re!(
                r"(?-u)\b(?:and |but )?(?:do not|don't|please don't|never) (?:include|add|write|give|say|put|send|output|print|return|provide) (?:any |an )?(?:other |more |further |additional |extra |accompanying |surrounding )*(?:text|words?|prose|commentary|comments?|explanations?|notes?|preamble|anything else|anything more)(?: else)?\b|\b(?:and |but )?(?:add|say|write|include) nothing(?: else| more)?\b|\b(?:and |but )?(?:leave out|leave off|omit|skip|spare me) (?:any|the|all|all the|your) (?:\w+ )?(?:explanations?|workings?|words|text|comments?|commentary|reasoning)\b"
            ));
            // Small talk about the sender's own work, not about the data.
            s.takes(re!(
                r"(?-u)\b(?:i|we) (?:did|tried|worked|added|have tried|have done|'ve tried|'ve done)\b[a-z' ]{0,40}\bgot (?:it|this|them) wrong\b|\bdouble[- ]checked\b|\b(?:checked|been over|gone over|been through)\b[a-z ]{0,24}\b(?:twice|two times|three times)\b|\b(?:nobody|no one|no two of us|none of us)\b[a-z ]{0,24}\b(?:agrees?|sure|certain)\b|\bsince (?:19|20)\d\d\b|\b(?:last|this|next) (?:mon|tues|wednes|thurs|fri|satur|sun)day\b|\brather not\b|\blet me know if\b[a-z' ]*|\btake your time\b|\b(?:you )?(?:do not|don't) (?:need|have) to (?:show|explain|tell me|say)\b(?: \w+){1,3}? (?:there|works?|workings?|steps|it|reasoning)\b|\bnot (?:\w+ )?(?:good|great|confident) (?:with|at)\b|\bif you could be\b|\b(?:it|that|this) would be (?:\w+ ){1,3}(?:to (?:have|get|see|know) (?:this|it|the answer)|help|relief|favou?r)\b|\b(?:agreed|set|decided|adopted|fixed|voted)\b(?: [a-z]+){0,5} last (?:year|month|week|autumn|spring|summer|winter)\b|\bread (?:the|these|all) [a-z ]{0,20}(?:first|carefully|through)\b"
            ));
            // "Last month's tickets" says what the data is; near a price or a
            // rule it could say which one to use.
            if !s.has(re!(r"(?-u)\b(?:use|uses|appl\w+|prices?|rates?|rules?|fees?|charge\w*|instead|only)\b|^(?:this|that|these|those|it|they|the \w+)(?: is| was| are| were|'s) last\b")) {
                // "As in last year's sheet" points at something not shown.
                if !s.has(re!(r"(?-u)\b(?:as|like|than|from|in|to|with|by|until) last (?:month|week|year|season|term|quarter)\b")) {
                    s.takes(re!(r"(?-u)\blast (?:month|week|year|night|season|term|quarter)(?:'s)?\b"));
                }
            }
            s.takes(re!(
                r"(?-u)\b(?:you (?:may|can) )?assume (?:that )?(?:the|all the|this) (?:data|figures|numbers|table) (?:is|are) (?:correct|right|accurate|complete)\b|\bno (?:mistakes|errors|typos) in (?:the|this|these) (?:data|table|list|figures|numbers)\b|\b(?:the )?names (?:have been|are|were) (?:changed|invented|made up|fictional)\b|\blet me explain(?: how (?:it|this) works)?\b|\b(?:is|are|am|was|were|away|off) on holiday\b|\b(?:quick|fast|prompt) (?:answer|reply|response)\b|\bat (?:the|our) last meeting\b|\bget back to (?:everyone|you|them|him|her|people)\b|\bsince (?:last|this|yesterday|(?:mon|tues|wednes|thurs|fri|satur|sun)day)\b(?: (?:week|month|year|morning))?|\bthis (?:morning|afternoon|evening)\b|\bnext to (?:it|them|its name|their names?)\b|\bsuits? (?:us|me) best\b|\bcheck (?:your|the) answer\b|\bonly (?:do|did) (?:this|it)\b|\bmy (?:own )?(?:total|answer|result|sums?|figures?)\b[a-z ]{0,16}\b(?:did not|didn't|does not|doesn't) (?:match|agree|tally|add up)\b|\b(?:in )?no (?:particular|special|specific|real|set|sensible) order\b|\b(?:the )?order of the [a-z]+ (?:does not|doesn't|is not|isn't) (?:matter|important|relevant)\b|\bmatters more than speed\b"
            ));
            s.takes(re!(
                r"(?-u)\b(?:i|we) (?:do not|don't) (?:need|want) anything (?:else|more|further)\b|\b(?:without|with no) (?:any |an |further )?(?:explanations?|commentary|comments?|working|workings|other text|other words)\b"
            ));
            s.takes(re!(
                r"(?-u)\b(?:a|the|shelf|stock|stocktake) counts? of\b|\bshelf counts?\b|\btaken from (?:the|our|my|a)\b|\btook place\b|\bjust as (?:they|it|we|i) \w+(?: \w+)?(?: down)?\b|\b(?:go|going|goes|went) through (?:the|our|my)\b|\b(?:at|since) the (?:beginning|start|end) of (?:the |this |last |each )?(?:year|month|term|season|quarter|week)\b|\b(?:its|it's|it is|they are|they're)? ?all (?:jumbled|mixed|muddled) up\b"
            ));
            // The work itself, told in so many words.
            s.takes(re!(
                r"(?-u)\bapply (?:these|the|all the) (?:\w+ )?rules to (?:each|every|all)(?: of)?(?: the| our)?(?: \w+)?|\bprice (?:each|every) \w+ (?:on its own|separately|by itself)\b|\b(?:[a-z]+ (?:is|are) )?(?:worked out|calculated|charged|priced|billed) (?:per|for each) \w+ and (?:then )?(?:totalled|added up|summed)\b|\b(?:pricing|the price|the charge|the tariff|the rate) is (?:stepped|tiered|banded|graduated)\b|\badd (?:everything|them all|it all|all of them) up\b|\b(?:needs?|wants?|want|is|are after) (?:just |only )?one (?:number|figure|total|answer)\b|\b(?:row|line|entry)(?: (?:of|in) the \w+)? is one\b"
            ));
            // "One line per deal": what a row is.
            s.takes(re!(
                r"(?-u)\b(?:has|have|holds?|with|is|are)? ?one (?:line|row|entry|record) (?:per|for each|for every)\b"
            ));
            s.takes(re!(
                r"(?-u)\bi only (?:need|want) (?:those|these|the) (?:two )?(?:numbers|figures|names?|answer|result|total)$|\bbefore (?:the|this|these|our|we) (?:[a-z]+ ){1,4}?(?:go|goes|gets?|is|are) (?:out|sent|posted|printed)\b|\bnot worth (?:sending|billing|posting|the (?:stamp|postage|paper))(?: otherwise)?\b|\b(?:do not|don't) want (?:anybody|anyone|people|somebody) to (?:get|receive|be sent) (?:it|this|one|two) (?:twice|two|again)\b"
            ));
            // "Late ones go to the bottom" is a rule about the order.
            let moved = s.has(re!(
                r"(?-u)\b(?:go|goes|move\w*|sent|drop\w*|push\w*|put|placed|rank\w*)\b[ -~]{0,20}\bto the (?:very )?(?:bottom|top|end|foot)\b"
            ));
            if moved {
                continue;
            }
            s.takes(re!(
                r"(?-u)\b(?:at|to|from) the (?:very )?(?:bottom|top|end|foot)\b|\bon top\b|\btop to bottom\b|\b(?:further|farther) down\b|\b(?:i|we|they|you|codes|entries|letters|words|headers|headings|columns|these|those|that|it|not|what (?:the |these |those )?\w+) mean\b|\b(?:add|adds|added|adding|come|comes|came|sum|sums) up to\b"
            ));
            s.takes(re!(
                r"(?-u)\b(?:would (?:like|love)|more than (?:one|once)|not (?:always|necessarily|quite)|would be (?:perfect|ideal|great|grateful|glad|good|fine|lovely|helpful|nice|enough|best|handy|useful)|if you could|if possible|no idea|not sure|no need)\b"
            ));
        }
    }
}
