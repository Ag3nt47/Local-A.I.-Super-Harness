//! Sentences that look like setting and are not. Both readings pass over
//! a sentence about the whole group, the story of a deed or the frame of a
//! tournament. What such a sentence says must then be no more than that;
//! where it says more, the puzzle is left alone.

use super::gist::{self, kin, Stmt, BACK, CLOSED, DEEDS};
use super::text::{self, among};

fn lowered(words: &[String]) -> Vec<String> {
    words.iter().map(|w| w.to_ascii_lowercase()).collect()
}

/// Whether the prompt states an arrangement that neither reading takes for
/// a clue: an order that is told by the list of names itself ("Bo, Al and
/// Cy finished in that order"), or pairs told by two lists side by side.
pub(super) fn dictated(task: &str) -> bool {
    // The layout drops "if possible" as a courtesy; of a match it is a condition.
    if re!(
        r"(?i)\b(?:once|each other|one another)(?: each)?,? (?:if|where|when|whenever) possible\b"
    )
    .is_match(task)
    {
        return true;
    }
    let Some(stmts) = gist::layout(task) else {
        return false;
    };
    // What people say has no order that matters, and points may be listed
    // for each team in turn.
    if stmts.iter().any(|stmt| stmt.quote.is_some()) || task.contains(" point") {
        return false;
    }
    let names = gist::names(&stmts);
    let mut casts = 0;
    stmts
        .iter()
        .filter(|stmt| !gist::requests(stmt))
        .any(|stmt| {
            let lower = lowered(&stmt.words);
            let said = lower.join(" ");
            let told = re!(
                r"\brespectively\b|\bin (?:just |exactly |precisely )?(?:that|this|the same|the above|the following|the given|the stated|the listed)(?: very| exact| same)? (?:order|sequence)\b",
                r"|\bin (?:the |an? )?(?:[a-z]+ )?(?:order|sequence) (?:given|listed|named|shown|stated|written|printed|mentioned|above|below|just|here|i|we|they are|you see)\b"
            );
            let numbering = lower
                .iter()
                .any(|w| among("numbered labelled labeled", w));
            if told.is_match(&said) && !numbering {
                return true;
            }
            let whole = names.len() > 2 && names.iter().all(|name| stmt.words.contains(name));
            if !whole {
                return false;
            }
            casts += 1;
            let ordered = re!(
                r"\bin (?:order|sequence|succession|turn)\b|\b(?:consecutively|successively|sequentially)\b",
                r"|\b(?:as|just as|exactly as) (?:listed|named|written|given|stated|shown|printed)\b|\blike (?:this|that|so)\b|\bjust so\b"
            );
            let sized = lower.iter().any(|w| text::count(w) == Some(names.len()));
            let queued = re!(r"\bone (?:after|behind) (?:the other|another)\b");
            // Named a second time, the group is named for a reason.
            casts > 1
                || ordered.is_match(&said) && !said.contains("in order to")
                || queued.is_match(&said) && !sized
        })
}

/// Whether a sentence gives everybody or everything to each: "each person
/// drinks every tea", "everyone holds all four". A grid where each has one
/// thing cannot hold it.
pub(super) fn lavish(words: &[String], n: usize) -> bool {
    const EACH: &str = "each every everyone everybody all both";
    const AFTER: &str =
        "other others different distinct of time day week facing the used taken once";
    let lower = lowered(words);
    if lower
        .iter()
        .any(|w| among("different distinct one 1 no once", w))
    {
        return false;
    }
    lower
        .split(|w| [",", ";", ":", "(", ")", "-", "and", "but"].contains(&w.as_str()))
        .any(|clause| {
            let Some(first) = clause.iter().position(|w| among(EACH, w)) else {
                return false;
            };
            let word = |at: usize| clause.get(at).map_or("", String::as_str);
            (first + 2..clause.len()).any(|at| {
                let whole = among("every each all both", word(at));
                // "Each of the four people": the count of the group itself.
                let sum = text::count(word(at)) == Some(n)
                    && !clause
                        .get(first..at)
                        .is_some_and(|gap| gap.iter().any(|w| w == "of" || w == "the"));
                let next = word(at + 1);
                sum || whole && !next.is_empty() && (next == "the" || !among(AFTER, next))
            })
        })
}

/// Whether a sentence says of the whole group how truthful it is ("all
/// three speak truly"), which is a fact about these people and defines no kind.
pub(super) fn verdict(words: &[String], names: &[String]) -> bool {
    const TRUE: &str =
        "true truth truths truly truthful truthfully honest honestly sincere sincerely \
        candid candidly correct correctly accurate accurately trustworthy";
    const FALSE: &str =
        "false falsely falsehood falsehoods lie lies lying lied untrue untruth untruths \
        untruthful dishonest dishonestly insincere deceitful deceive deceives fib fibs fibbing incorrect wrong";
    let lower = lowered(words);
    let said = lower.join(" ");
    let has = |list: &'static str| lower.iter().any(|w| among(list, w));
    // "The three always agree" ties their kinds, whatever these are.
    if has("agree agrees agreed disagree disagrees disagreed contradict contradicts") {
        return true;
    }
    if has(TRUE) == has(FALSE) {
        return false;
    }
    let n = names.len();
    let sized = lower
        .iter()
        .enumerate()
        .any(|(at, w)| text::count(w) == Some(n) && lower.get(at + 1).is_none_or(|w| w != "kinds"));
    let grouped = re!(r"\b(?:each|every one|all|none|both)(?: [a-z]+)?\b").is_match(&said) && sized;
    let everybody = re!(
        r"\b(?:everyone|everybody|nobody|no one|they(?: are)? all|all of (?:them|these people)|none of them|each of them|every one of them)(?: ([a-z]+))?"
    )
    .captures(&said)
    // "Everybody who is a knight", "everyone from the east side".
    .is_some_and(|caps| {
        !among(
            "who whose from in of that with on belonging called born wearing living",
            text::group(&caps, 1),
        )
    });
    grouped || everybody || n > 1 && names.iter().all(|name| words.contains(name))
}

/// Whether a count is of a part of a kind: "two of the knights are bakers"
/// says nothing of how many knights there are.
pub(super) fn partitive(words: &[String], kind: &dyn Fn(&str) -> bool) -> bool {
    const LINKS: &str = "the these those our their all";
    let lower = lowered(words);
    lower.iter().enumerate().any(|(at, w)| {
        among("of among", w)
            && lower
                .iter()
                .skip(at + 1)
                .find(|w| !among(LINKS, w) && text::count(w).is_none())
                .is_some_and(|w| kind(w))
    })
}

/// Whether every mention of how often two sides met says once and no more.
/// "At least once", "once a month" and "once on each ground" do not.
pub(super) fn met_once(words: &[String]) -> bool {
    let lower = lowered(words);
    let word = |at: usize| lower.get(at).map_or("", String::as_str);
    lower.iter().enumerate().all(|(at, w)| {
        // "One match was drawn" is a result and not a rule.
        let counted = among("one single 1", w)
            && among("match game meeting fixture encounter time", word(at + 1))
            && lower
                .iter()
                .any(|w| among("play plays played playing met meet meets faced", w))
            && lower.iter().any(|w| among("other others each every pair", w));
        if w != "once" && !counted {
            // "Three round robins", but not "three clubs played a round robin".
            let robin = among("robin robins round-robin round-robins", w);
            let times = lower
                .iter()
                .take(at)
                .rev()
                .find(|w| !among("round full complete whole successive", w));
            return !(robin && times.is_some_and(|w| {
                text::count(w).is_some_and(|k| k > 1)
                    || among("double triple treble quadruple several repeated", w)
            }));
        }
        const LOOSE: &str = "least most than about around roughly approximately almost nearly or maybe perhaps \
            possibly probably to not never even usually normally over under if every per";
        let before = lower
            .iter()
            .take(at)
            .rev()
            .find(|w| !among("a an the only just exactly", w));
        if before.is_some_and(|w| among(LOOSE, w)) {
            return false;
        }
        // "Once if possible", "once, or not at all".
        let tail: Vec<&str> = (at + 1..at + 5).map(word).collect();
        let doubt = tail.iter().any(|w| among("if unless possible possibly perhaps maybe", w))
            || tail.windows(2).any(|pair| {
                matches!(pair, ["or", next] if among("not never none twice more less even two three", next))
            });
        if doubt {
            return false;
        }
        // The rest of the clause may name the rival or the contest, no more.
        const RIVALS: &str = "other others of one opponent opponents rival rivals team teams side sides club clubs";
        const PLAIN: &str = "against with the all other others of them each every and so which that by when where \
            during over in this a whole entire season tournament league competition group contest cup event round-robin \
            match game meeting fixture encounter time opponent opponents rival rivals team teams side sides club clubs \
            year summer winter spring autumn series championship table pool division then for there will is was were \
            have has had they to total only exactly just";
        let next = word(at + 1);
        if among("a an per in on at every each more again or before already", next)
            && !(next == "in" && among("the this a", word(at + 2)))
            && !(among("each every", next) && (word(at + 2).is_empty() || among(RIVALS, word(at + 2))))
            && !([",", ".", ";"].contains(&word(at + 2)) && next == "each")
        {
            return false;
        }
        let rest = lower
            .iter()
            .enumerate()
            .skip(at + 1)
            .take_while(|(_, w)| w.bytes().any(|b| b.is_ascii_alphanumeric()));
        let rest: Vec<usize> = rest
            .take_while(|(_, w)| !among("and so which that making giving for", w))
            .map(|(at, _)| at)
            .collect();
        rest.iter().all(|at| {
            let (w, next) = (word(*at), word(at + 1));
            text::count(w).is_some()
                || among(PLAIN, w) && !(among("each every", w) && !next.is_empty() && !among(RIVALS, next))
        })
    })
}

/// Whether the totals of a table are not those the matches ended with.
pub(super) fn unreal(words: &[String]) -> bool {
    const UNREAL: &str = "predicted predict predicts prediction predictions expected projected projection forecast \
        forecasted estimated estimate estimates anticipated likely target targets targeted hoped planned simulated \
        simulation imagined imaginary fictional supposed alleged rumoured rumored guessed guess wrong unofficial \
        provisional previous former earlier old last-year halfway interim half-time midseason mid-season possible \
        potential theoretical ideal desired wished dreamed dreamt intended reported claimed corrected adjusted average";
    words.iter().any(|w| among(UNREAL, &w.to_ascii_lowercase()))
}

/// Whether a possessive names a place beside its owner. In "on Bo's left
/// is Cy" it is Cy who sits to the left, not Bo, so the owner cannot
/// simply be read as the place.
pub(super) fn sidelong(words: &[String]) -> bool {
    const SIDES: &str =
        "left right left-hand right-hand clockwise anticlockwise anti-clockwise counterclockwise \
        counter-clockwise west east north south western eastern northern southern near far other";
    let lower = lowered(words);
    let word = |at: usize| lower.get(at).map_or("", String::as_str);
    (0..lower.len()).any(|at| {
        let close = among("immediate direct next very nearest closest", word(at + 1));
        // "Bo's right next to Cy" is short for "Bo is".
        let short = |w: &str| among("to next beside opposite after before behind across of", w);
        word(at) == "'s"
            && (close && !short(word(at + 2))
                || among(SIDES, word(at + 1)) && !short(word(at + 2)) && word(at + 2) != "from")
    })
}

/// "Bo's clockwise neighbour is Cy" said from the neighbour's side: "Cy is
/// immediately clockwise from Bo".
pub(super) fn turned(words: &[String]) -> Vec<String> {
    let said = words.join(" ");
    let owner = re!(
        r"\b([A-Z][a-z]+) 's (?:(?:very )?(?:immediate|next|direct|nearest) )?((?:anti|counter)?-?clockwise) neighbou?r is (not )?([A-Z][a-z]+)( |$)"
    );
    let said = owner.replace_all(&said, "$4 is ${3}immediately $2 from $1$5");
    let told = re!(
        r"\b([A-Z][a-z]+) is (not )?([A-Z][a-z]+) 's (?:(?:very )?(?:immediate|next|direct|nearest) )?((?:anti|counter)?-?clockwise) neighbou?r( |$)"
    );
    told.replace_all(&said, "$1 is ${2}immediately $4 from $3$5")
        .split(' ')
        .map(str::to_string)
        .collect()
}

/// A line without its "one of", where that picks from things and not from
/// people: "one of the end seats". Before people it stays, and no pattern
/// takes "one of A and B" for "A and B".
pub(super) fn unpicked(line: &str) -> String {
    let own = re!(r"\boneof (@\d (?:'s )?beside)\b").replace_all(line, "$1");
    re!(r"\boneof ([^@%#=\d][^ ]*)(?: |$)")
        .replace_all(&own, |c: &regex::Captures| {
            let next = c.get(1).map_or("", |m| m.as_str());
            if among("both either neither ppl them & , oneof", next) {
                format!("oneof {next} ")
            } else {
                format!("{next} ")
            }
        })
        .trim_end()
        .to_string()
}

/// Whether the story names somebody for the deed who is not one of the
/// people, or more than one of them: "a teacher broke the vase", "it was
/// broken by the wind", "all four broke it together".
pub(super) fn other_doer(task: &str) -> bool {
    let Some(stmts) = gist::layout(task) else {
        return false;
    };
    if !stmts.iter().any(|stmt| stmt.quote.is_some()) {
        return false;
    }
    let names = gist::names(&stmts);
    let n = names.len();
    let story: Vec<(&Stmt, Vec<String>)> = stmts
        .iter()
        .filter(|stmt| stmt.quote.is_none() && !gist::requests(stmt))
        .map(|stmt| (stmt, lowered(&stmt.words)))
        .collect();
    const AUX: &str = "has had have is was 's been be it really actually secretly then did not";
    let content = |w: &String| {
        w.len() > 2
            && !among(CLOSED, w)
            && text::count(w).is_none()
            && !names.iter().any(|name| name.eq_ignore_ascii_case(w))
    };
    // The deed is what the question asks about, and what "one of them" did.
    let mut verbs: Vec<String> = Vec::new();
    let mut things: Vec<String> = Vec::new();
    let mut add = |tail: &[String]| {
        let mut tail = tail.iter().skip_while(|w| among(AUX, w));
        if let Some(verb) = tail.next().filter(|w| content(w)) {
            verbs.push(verb.clone());
            things.extend(tail.filter(|w| content(w)).cloned());
        }
    };
    let mut asks = false;
    for stmt in stmts
        .iter()
        .filter(|s| s.quote.is_none() && gist::requests(s))
    {
        let lower = lowered(&stmt.words);
        if let Some(at) = lower
            .iter()
            .position(|w| among("who which whoever whom", w))
        {
            let skip = if lower.get(at).is_some_and(|w| w == "which") {
                2
            } else {
                1
            };
            asks = true;
            add(lower.get(at + skip..).unwrap_or_default());
        }
        asks |= lower
            .iter()
            .any(|w| among("culprit guilty thief responsible blame", w));
    }
    // Truth-tellers and liars have no deed.
    if !asks {
        return false;
    }
    let mut nouns: Vec<String> = Vec::new();
    for (stmt, lower) in &story {
        for pair in lower.windows(2) {
            if let [size, noun] = pair {
                if text::count(size) == Some(n) && content(noun) {
                    nouns.push(noun.clone());
                }
            }
        }
        let someone = lower.iter().position(|w| among("someone somebody", w));
        let last = stmt.words.iter().rposition(|w| names.contains(w));
        // "One of four pupils - Al, Bo ... - broke", "one of them broke",
        // "one pupil broke".
        let one = lower.iter().position(|w| w == "one").map(|one| {
            last.filter(|last| *last > one).unwrap_or_else(|| {
                let small =
                    |w: &&String| among("of the these those my our", w) || text::count(w).is_some();
                one + 1 + lower.iter().skip(one + 1).take_while(small).count()
            })
        });
        if let Some(at) = someone.or(one) {
            let tail = lower.get(at + 1..).unwrap_or_default();
            let marks = tail
                .iter()
                .take_while(|w| !w.bytes().any(|b| b.is_ascii_alphanumeric()))
                .count();
            add(tail.get(marks..).unwrap_or_default());
        }
    }
    story.iter().any(|(stmt, lower)| {
        (0..lower.len()).any(|at| {
            let word = |at: usize| lower.get(at).map_or("", String::as_str);
            let here = word(at);
            let back = among(BACK, here);
            let done = among("did done", here) && among("it this that", word(at + 1));
            let blamed = among("guilty responsible blame fault", here);
            // "Every pupil took part", "they acted together", "a gust of wind".
            let shared =
                at + 2 == lower.len() && among("took take", here) && word(at + 1) == "part"
                    || among("acted worked conspired plotted", here)
                        && among("together jointly as", word(at + 1));
            if shared || among("accomplice accomplices earthquake tremor gust", here) {
                return true;
            }
            // Owning up is as good as the deed, unless nobody did.
            let owned = among("confessed confesses confess admitted admits admit", here)
                && !lower
                    .iter()
                    .take(at)
                    .any(|w| among("nobody none no not never nor neither", w));
            let deed = verbs.iter().any(|verb| kin(here, verb))
                || among(DEEDS, here) && !back && !among("did done lost moved finished", here);
            // "Left the room" is not "left the gate open".
            let other = back
                && !lower
                    .iter()
                    .skip(at + 1)
                    .any(|w| w == "it" || things.iter().any(|t| kin(t, w)));
            if !(done || blamed || deed || owned) || other || among("culprit thief", here) {
                return among("culprit thief", here)
                    && among("was is were are", word(at + 1))
                    && !among(
                        "one among someone somebody never not definitely",
                        word(at + 2),
                    );
            }
            let before = at.checked_sub(1).map_or("", word);
            if !blamed && among("was were is are been being be got", before) {
                let by = lower.iter().skip(at + 1).position(|w| w == "by");
                return by.is_some_and(|by| {
                    !among(
                        "one exactly someone somebody just only accident mistake",
                        word(at + by + 2),
                    )
                });
            }
            // "The broken vase", "admits to breaking it".
            if among("the a an this that my our 's to of", before) {
                return false;
            }
            let start = lower
                .iter()
                .take(at)
                .rposition(|w| among("when while that after before because as since but", w))
                .map_or(0, |i| i + 1);
            let subject = lower.get(start..at).unwrap_or_default();
            !single(subject, stmt, start, at, &names, &nouns)
                || lower.iter().skip(at).any(|w| among("together jointly", w))
        })
    })
}

// Whether the subject of a deed is exactly one person, who may be any of the group.
fn single(
    subject: &[String],
    stmt: &Stmt,
    start: usize,
    verb: usize,
    names: &[String],
    nouns: &[String],
) -> bool {
    let said = subject.join(" ");
    if re!(r"\b(?:nobody|no one) else\b").is_match(&said) {
        return true;
    }
    if subject
        .iter()
        .any(|w| among("else another outside other", w))
    {
        return false;
    }
    // "One of the pupils and a teacher": somebody besides the one.
    let company = (start..verb).any(|at| {
        stmt.words.get(at).is_some_and(|w| among("and or", w))
            && at + 1 < verb
            && stmt.words.get(at + 1).is_some_and(|w| {
                !names.contains(w) && !among("only just one exactly", &w.to_ascii_lowercase())
            })
    });
    if company {
        return false;
    }
    if subject
        .iter()
        .any(|w| among("someone somebody whoever culprit thief", w))
    {
        return true;
    }
    let Some(one) = subject.iter().position(|w| among("one 1", w)) else {
        return false;
    };
    let noun = subject
        .iter()
        .skip(one + 1)
        .find(|w| {
            !among(
                "of the these those my our your his her their following only just exactly",
                w,
            ) && text::count(w).is_none()
                && w.bytes().any(|b| b.is_ascii_alphanumeric())
        })
        .map_or("them", String::as_str);
    among(
        "them us you person people friend friends suspect suspects child children one",
        noun,
    ) || names.iter().any(|name| name.eq_ignore_ascii_case(noun))
        || nouns.is_empty()
        || nouns.iter().any(|known| kin(known, noun))
        || among("has had is was did secretly must really actually", noun)
}

/// Quoted speech cut where it starts afresh ("it was not Bo, it was Cy"),
/// so that a denial does not reach what follows. Gives nothing when a
/// denial may or may not reach a name.
pub(super) fn clauses(said: &[String]) -> Option<Vec<Vec<String>>> {
    let lower = lowered(said);
    let word = |at: usize| lower.get(at).map_or("", String::as_str);
    let mut cuts = vec![0];
    for at in 1..lower.len() {
        let fresh = among("it that", word(at)) && among("was is", word(at + 1));
        if !fresh {
            continue;
        }
        let joint = word(at - 1);
        let denied = lower.iter().take(at).any(|w| gist::denies(w));
        if [",", ";", ":", "-", "and", "but"].contains(&joint) {
            cuts.push(at);
        } else if denied && word(at - 1) != "and" {
            // "Not Bo or it was Cy", "not Bo it was Cy".
            return None;
        }
    }
    cuts.push(lower.len());
    let mut out = Vec::new();
    for pair in cuts.windows(2) {
        let mut piece = said.get(*pair.first()?..*pair.last()?)?;
        while let [head @ .., last] = piece {
            if ![",", ";", ":", "-", "and", "but"].contains(&last.to_ascii_lowercase().as_str()) {
                break;
            }
            piece = head;
        }
        if piece.is_empty() || dangling(piece) {
            return None;
        }
        out.push(piece.to_vec());
    }
    Some(out)
}

// "Not Bo, Cy did it": after a denial that opens the clause a verb comes
// again behind the names, so the last of them may well be the one accused.
fn dangling(piece: &[String]) -> bool {
    let lower = lowered(piece);
    let named = |w: &String| w.bytes().next().is_some_and(|b| b.is_ascii_uppercase());
    let first = piece.iter().position(|w| {
        w.len() > 1
            && named(w)
            && !among(
                "it that not neither none nobody no",
                &w.to_ascii_lowercase(),
            )
    });
    let Some(first) = first else {
        return false;
    };
    let denied = lower.iter().take(first).any(|w| gist::denies(w));
    let several = lower.iter().skip(first).any(|w| w == ",");
    let last = piece.iter().rposition(named).unwrap_or(first);
    let after = lower.get(last + 1).map_or("", String::as_str);
    denied && several && !after.is_empty() && !among("who that either", after)
}
