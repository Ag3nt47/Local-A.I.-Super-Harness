//! The last look at a question a reader has answered. The readers pick up
//! numbers and names and judge the words between them leniently, so a word
//! that turns a clause round ("cut to 80%", "past the first hour") could
//! slip by. Here each kind of story has its closed vocabulary: a word that
//! is not in it must be a name the text uses twice, or stand in the line
//! that sets the story up. On top of that come the turns that are made of
//! known words only: a percentage of another price, a sum that is not what
//! was paid, a question about one hour of a trip.
use super::page::{clauses, numbers, risky, words, Page};
use super::{same_noun, singular, Form};

/// The kind of story a reader has understood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Ratio,
    Trip,
    Markup,
    Mixture,
    Sequence,
    Counts,
}

/// Words of any story.
const COMMON: &str = "reply answer a an the of in on at to for from by with and as is are was \
    were be been being has have had it its he she they we i you his her their our my your \
    them him us me itself himself herself that this these those there here who which then now \
    while when so but also up down into upon having together following follows exactly \
    precisely just please thanks thank hello hi team one what how many much did does do will \
    s x";

/// Words a question is put with.
const ASKED: &str = "quantity quantities bill point steps percentage percent per cent the \
    shall what which how many much long did does do will would could is are was were find \
    give tell state determine calculate compute work out figure say report know need want \
    question exactly altogether together total all combined overall number amount value start \
    beginning begin end finish first originally initially at in or if by after before final \
    counting us someone let have both across among between plus adding add sum come comes \
    came taking taken take each every same most asking required can up show";

const DATES: &str = "monday tuesday wednesday thursday friday saturday sunday january \
    february march april may june july august september october november december spring \
    summer autumn winter day week month year morning afternoon evening night weekend holiday \
    season today yesterday date time later";

const MARKUP: &str =
    "auction event top asked originally price prices priced pricing list listed lists tag \
    tagged shelf sticker ticket retail marked marked-up marks mark marking up down asking \
    above over more than higher greater dearer cost costs costing paid pays pay paying buys \
    buy bought buying purchase purchased purchases acquires acquired added adds add adding \
    gets get getting got takes take taken taking off cut cuts cutting reduced reduces \
    reducing lowered lowers lowering falls fall fell drops drop dropped knocks knocked \
    slashed discount discounted discounts reduction reductions sale sales tax taxes vat gst \
    markup mark-up premium buyer's further another additional extra next after afterwards \
    finally final lastly last first second during once charged charge charges levied applied \
    applies bill total altogether all end ends in amount sum owes owed laid handed hands hand \
    handing forks receives received receive gives gave give given giving allowed allows allow \
    comes come came coming goes went attaches sets set setting member members customer buyer \
    shopper client clients purchaser holder holders card cardholder cardholders club loyalty \
    membership staff employee employees trade coupon voucher clearance promotion promotional \
    promotions anniversary event special seasonal end-of-season mid-season long-standing \
    regular payment outlay invoice arrives time dollar dollars plus result resulting new \
    newly original wholesale supplier under below lower offers offered offer till counter \
    checkout less level figure comparison relative before initially per may makes make \
    becomes out made that's then";

const MIXTURE: &str = "percentage percent litre litres liter liters gallon gallons ml \
    millilitre millilitres pint pints quart quarts l gal volume weight holds hold holding \
    contains contain containing starts start started begins begin filled full rest remainder \
    remaining balance other everything else water drawn draws draw drew off removed remove \
    removes taken take takes took out away drained drains drain poured pours pour pumped run \
    siphoned ladled withdrawn withdrew withdraws tipped let drunk drank replaced replace \
    replaces replacing swapped exchanged substituted made make makes making up topped tops \
    top added add adds goes go went given gives introduced instead place stead put loss same \
    amount equal quantity more pure plain fresh clean stronger weaker weak strong different \
    drink mix mixed mixes mixing mixture solution solutions fluid liquid liquor stir stirred \
    stirs stirring shaken shake shakes blended well thoroughly fully evenly completely good \
    until uniform even through again after before afterwards thereafter once each every this \
    that first firstly second secondly third next finally final last lastly later initially \
    initial beginning someone tank vat vessel tub drum barrel urn cask container contents all \
    only level bare needed";

const TRIP: &str = "van lorry truck coach bus car barge boat ferry train tram taxi cab \
    earnings tanker km kilometre kilometres kilometer kilometers mile miles mph litre litres \
    liter liters gallon gallons l hour hours drives drive driving driven drove travels travel \
    travelling travelled covers cover covering goes going makes make run runs does trip \
    journey route leg distance speed steady constant average averages averaging held keeps \
    keep uniform burns burn burned burnt burning uses use used using drinks consumes consume \
    consuming needs gets through consumption engine tank fuel diesel petrol gas gasoline oil \
    kerosene costs cost costing costings price priced prices sold sells sell buy buys bought \
    pay pays paid paying earns earn earned receives wage wages rate rates driver pilot \
    courier operator operators vehicle per each every wheel behind road over 1 counts count \
    counted counting taking take taken treat treated treating convert conversion converting \
    reckon reckons reckoned assume assuming assumed mean means equals equal long crowns crown \
    dollars dollar euros euro pounds pound marks mark francs franc florins florin kroner \
    krone pesos rupees yen cents pence out only whole way's away between day";

const SEQUENCE: &str = "eleventh twelfth thirteenth fourteenth fifteenth sixteenth \
    seventeenth eighteenth nineteenth twentieth twenty-fifth sequence series list chain row \
    term terms number numbers value values entry entries cell cells item items element \
    elements member members starts start starting begins begin beginning opens open opening \
    first second third fourth fifth sixth seventh eighth ninth tenth initial inputs input \
    next new later subsequent further following additional every each any after before \
    immediately directly just previous preceding prior last latest most recent recently two \
    pair both them made make makes built build formed form found obtained produced computed \
    calculated worked determined derived generated born beneath below above come comes \
    depends expected check checks checking sum sums total totals result answer product add \
    adds added adding together plus minus less more than greater larger least multiply \
    multiplied times twice half halve halves halved divided divide dividing divisible \
    multiple even odd if otherwise when whenever where whereas while not or until get gets \
    gives give given giving take takes taken taking becomes become equals equal equalling \
    output outputs write writes written append appended appending extend extends extending \
    look looks looking its let denote denotes stand stands standing head said called rule \
    rules instance example accordingly hence thus therefore means consecutive successive same \
    n increased an even-numbered of case whether should instead spec followed follow follows \
    onward onwards on out down work position place whole subtract subtracted";

const COUNTS: &str = "screening performance showing according last counted loading manifest show sold sell sells selling \
    sale sales cost costs costing price prices priced worth weigh weighs weighed weighing \
    weight weights total totals totalled totalling altogether all combined together sum \
    takings receipts revenue income proceeds took taken take takes came come comes bringing \
    brings brought raised raising collected received receives gross value values exactly more \
    fewer less than twice double triple thrice half times many number numbers numbered \
    numerous plentiful count counts outnumber outnumbers outnumbered equal equals equalled \
    equalling above below each every apiece either or least minimum once one no none neither \
    present occur occurs represented found appear appears appearing aboard board missing \
    absent left out kind kinds type types sort sorts size sizes variety varieties category \
    categories band bands class classes tickets passes seats fares holds hold carries \
    carrying carried contains contain loaded load loads stacked lies lie sit sits there other \
    others only two went going goes through used hung hang in cent cents dollar dollars kg g \
    oz lb tonne tonnes ton tons pound pounds kilogram kilograms gram grams ounce ounces split \
    shop exist exists three four five them for some item items evening afternoon leave leaves \
    plus not may box office gate door people we're has need whole first second third";

const RATIO: &str = "weigh weighed ratio ratios proportion proportions weight weights volume \
    amounts amount quantities quantity stock stocks stocked stores store stored supply \
    supplies held hold holds keep keeps kept keeping has stand stands stood standing kg \
    kilogram kilograms kilo kilos g gram grams tonne tonnes ton tons litre litres liter \
    liters gallon gallons lb pounds used use uses using sold sell sells eaten eat eats ate \
    consumed removed withdrawn withdraws withdrew dispensed dispatched issued shipped sent \
    spent given gone go goes went going drunk drank lost paid pay pays burned burnt out off \
    away bought buy buys purchased purchases delivered delivery deliveries deliver delivers \
    received receive receives arrived arrive arrives brought brings bring added adds add came \
    come comes coming in up drops drop takes took taken take won gains gained acquires \
    acquired more further extra now then after afterwards since later once while changes \
    change changed becomes became become finds found find opened opening open closed close \
    closes start began beginning before during over first second total all altogether three \
    four two both each of thus being been leaves leaving left originally initially at end";

/// What a person does in these stories, and a price or a sack does not.
const DEEDS: &str = "pay pays paid buy buys bought get gets got receive receives received take \
    takes took use uses used eat eats ate drink drinks drank sell sells sold add adds added give \
    gives gave send sends sent remove removes removed withdraw withdraws withdrew draw draws drew \
    pour pours poured replace replaces replaced deliver delivers delivered bring brings brought \
    drop drops hand hands handed owe owes";

/// Words that turn a clause round without looking like it. They are no
/// names, however often they are said.
const TURNS: &str = "half halfway quarter double twice thrice triple partly partially part can \
    could able room space roughly barely hardly return returns back both neither another else \
    different unpaid free minus nearly halves";

/// Is this one of the words of a list written as a line?
fn listed(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|w| w == word)
}

struct Story<'a> {
    page: &'a Page,
    told: Vec<&'a str>,
    ask: &'a str,
    /// The names the reply is keyed by.
    keys: Vec<String>,
    /// Every word of the text, singular.
    seen: Vec<String>,
}

impl<'a> Story<'a> {
    fn new(page: &'a Page) -> Option<Story<'a>> {
        let ask = page.sentences.iter().find(|s| s.asks)?.text.as_str();
        Some(Story {
            page,
            told: page
                .sentences
                .iter()
                .filter(|s| !s.asks)
                .map(|s| s.text.as_str())
                .collect(),
            ask,
            keys: match &page.form {
                Form::Json(keys) => keys.iter().map(|k| k.to_ascii_lowercase()).collect(),
                _ => Vec::new(),
            },
            seen: page
                .sentences
                .iter()
                .flat_map(|s| words(&s.text).map(singular))
                .collect(),
        })
    }

    fn echoes(&self, word: &str) -> bool {
        let own = singular(word);
        self.seen.iter().filter(|w| **w == own).count() > 1
    }

    /// Whether every word is one the kind of story is told with, a name met
    /// twice, or a noun of the line that sets the story up.
    fn known(&self, kind: Kind) -> bool {
        let own = match kind {
            Kind::Markup => MARKUP,
            Kind::Mixture => MIXTURE,
            Kind::Trip => TRIP,
            Kind::Sequence => SEQUENCE,
            Kind::Counts => COUNTS,
            Kind::Ratio => RATIO,
        };
        let mut begun = false;
        self.page.sentences.iter().all(|sentence| {
            let text = sentence.text.as_str();
            // "Hello, I need help with my homework" is about the asker.
            let asker = re!(
                r"^(?:(?:hello|hi|hey)\b[,! ]+)?(?:i|we)(?:'m| am|'re| are)? (?:need|working|stuck|doing|practi[cs]ing|revising|studying)\b"
            );
            if numbers(text).is_empty() && asker.is_match(text) {
                return true;
            }
            let setting = !begun;
            begun |= !sentence.asks && !numbers(text).is_empty();
            re!(r"[a-z][a-z'-]*").find_iter(text).all(|m| {
                let word = m.as_str().trim_matches(['\'', '-']);
                let word = word.strip_suffix("'s").unwrap_or(word);
                let after_digit = m.start() > 0
                    && text
                        .as_bytes()
                        .get(m.start() - 1)
                        .is_some_and(u8::is_ascii_digit);
                // "These four foods", "in the pantry": in the question, a
                // word for all the things together or for where they are.
                let lead = text.get(..m.start()).unwrap_or("");
                let gathers = matches!(kind, Kind::Ratio | Kind::Counts)
                    && sentence.asks
                    && (re!(r"\b\d+ $").is_match(lead) && word.ends_with('s')
                        || re!(r"\b(?:in|on|aboard) (?:the|a) $").is_match(lead)
                        || re!(r"\b(?:of|each|were|which) $").is_match(lead)
                        );
                // "The cooks used 5 kg", "eaten by the guests": whoever does
                // it, the deed is what counts. A trip has only its driver.
                let next = words(text.get(m.end()..).unwrap_or(""))
                    .find(|w| !matches!(*w, "then" | "now" | "also" | "later"))
                    .unwrap_or("");
                let doer = kind != Kind::Trip
                    && (re!(r"\b(?:a|an|the|one|each) $").is_match(lead) && listed(DEEDS, next)
                        || re!(r"\b(?:eaten|used|drunk|sold|sent|given|taken|bought|paid|removed|delivered|handed|issued|shipped|dispatched|lent) (?:by|to) (?:a |an |the )?$").is_match(lead)
                        || re!(r"\b(?:paid|pays|gave|gives|sold|sells|sent|sends) (?:his|her|their|the) $").is_match(lead));
                // What a thing is called where its data are given: "a
                // cleaning fluid", "24% is fruit concentrate", "$4 for a
                // foot passenger".
                let named = match kind {
                    Kind::Mixture => {
                        listed("mix mixture fluid liquid solution drink", next)
                            || re!(r"(?:%|percent)(?: of (?:the |its )?[a-z]+)?(?: is| of)? $")
                                .is_match(lead)
                    }
                    Kind::Counts => {
                        re!(r"\$\d+(?:\.\d+)? for (?:a|an|the|each) (?:[a-z]+ )?$").is_match(lead)
                    }
                    Kind::Ratio => re!(r"\bat $").is_match(lead) && next.is_empty(),
                    _ => false,
                };
                let source = re!(r"\baccording to $").is_match(lead);
                let part = |w: &str| {
                    let plain = listed(COMMON, w)
                        || listed(own, w)
                        || kind != Kind::Trip && listed(DATES, w)
                        || sentence.asks && listed(ASKED, w);
                    let manner = w.ends_with("ly") || w.ends_with("ed") || w.ends_with("ing");
                    plain || self.keys.iter().any(|k| words(k).any(|k| same_noun(k, w)))
                        || !risky(w) && !listed(TURNS, w) && (gathers || doer || named || source || self.echoes(w) || setting && !manner)
                };
                after_digit
                    || word.is_empty()
                    || part(word)
                    || word.contains('-') && word.split('-').all(|w| w.is_empty() || part(w))
            })
        })
    }

    /// "The price of a hat" in a story about a coat.
    fn one_subject(&self) -> bool {
        let mut named: Vec<&str> = Vec::new();
        for text in &self.told {
            for c in re!(
                r"\b(?:price|cost|tag|label|sticker) (?:of|on|for) (?:a|an|the|this|that|each|every) ([a-z-]+(?: [a-z-]+)?)"
            )
            .captures_iter(text)
            {
                named.extend(c.get(1).map(|m| m.as_str()));
            }
        }
        named.iter().all(|name| {
            let mut parts = words(name);
            let asked = |w: &str| words(self.ask).any(|a| same_noun(a, w));
            parts.any(|w| asked(w) && !listed(COMMON, w))
                || !re!(r"\b(?:for|did|does) (?:the|a|an|this|that) ").is_match(self.ask)
        })
    }

    /// Two days joined together, on each of which a thing may happen.
    fn on_several_days(&self) -> bool {
        self.told.iter().any(|text| {
            re!(
                r"\b(?:mon|tues|wednes|thurs|fri|satur|sun)day(?:,| and| or| to| through| until| till)+ (?:on |the )?(?:mon|tues|wednes|thurs|fri|satur|sun)day\b"
            )
            .is_match(text)
        })
    }

    /// An amount told by the day, or a comparison with another day.
    fn over_time(&self) -> bool {
        self.told.iter().any(|text| {
            re!(
                r"\d[^,;]{0,40}\b(?:per|each|every|a) (?:day|week|month|year|night|morning|evening)\b|\bdaily\b|\b(?:than|as)\b[^;]*\b(?:yesterday|the day before|last (?:week|month|year|time))\b"
            )
            .is_match(text)
                && !re!(r"\b(?:after|within|in|during|over|later) (?:a|each|every) (?:day|week|month|year|night|morning|evening)\b").is_match(text)
        })
    }

    fn markup(&self) -> bool {
        !self.on_several_days()
            && self.one_subject()
            && self.steps_on_the_price()
            && self.paid_for_one()
    }

    /// Who paid the cost, as the question names them.
    fn payer(&self) -> &str {
        re!(r"\b(?:did|does|do|had) (?:the |a |an )?((?:[a-z-]+ )+?)(?:itself |himself |herself |originally )?(?:pay|give|buy|spend)\b")
            .captures(self.ask)
            .and_then(|c| c.get(1))
            .and_then(|m| words(m.as_str()).last())
            .unwrap_or("")
    }

    /// Each percentage changes the latest price, and by that much: none is
    /// a level reached, a share of another price or a cut of the mark-up.
    fn steps_on_the_price(&self) -> bool {
        let payer = self.payer();
        let strangers = self.told.iter().any(|text| {
            re!(r"\b(?:what|than|which|that|price|sum|amount) (?:the |a |an )?((?:[a-z-]+ )+?)(?:itself |himself |herself |originally |had |has )*(?:paid|spent|gave)\b")
                .captures_iter(text)
                .filter_map(|c| c.get(1))
                .filter_map(|m| words(m.as_str()).last())
                .any(|w| w != payer && !listed(COMMON, w) && !listed(MARKUP, w))
        });
        if strangers && !payer.is_empty() {
            return false;
        }
        let mut step = 0;
        let mut bases: Vec<&str> = Vec::new();
        for text in &self.told {
            for (_, clause) in clauses(text) {
                let rate = re!(r"\d(?:\.\d+)? ?(?:%|percent\b|per cent\b)");
                let rates = rate.find_iter(clause).count();
                let first = step == 0 && rates > 0;
                let marked = re!(r"\b(?:mark-?ups?|margins?|profits?)\b");
                let levy = re!(
                    r"\b(?:tax|vat|gst|duty|levy|premium)\b[^,;%]{0,24}\b(?:cut|reduced|lowered|falls?|fell|drops?|dropped)\b|\b(?:cuts?|cutting|reduces?|reduced|lowers?|lowered|drops?|dropped) (?:the |its )?(?:[a-z]+ )?(?:tax|vat|gst|duty|levy|premium)\b"
                );
                if !first && marked.is_match(clause) || levy.is_match(clause) {
                    return false;
                }
                if rates == 0 {
                    continue;
                }
                let level = re!(
                    r"\b(?:to|leaving|leaves|left|at) (?:(?:a|an|the|just|only|about) )?\d+(?:\.\d+)? ?(?:%|percent|per cent)(?: of\b|$|[ ,;](?:[a-z]+ )*?of\b)|\bto (?:(?:a|an|the|just|only) )?\d+(?:\.\d+)? ?(?:%|percent|per cent)|(?:%|percent|per cent) of\b"
                );
                if level.is_match(clause) {
                    return false;
                }
                let tail = rate
                    .find(clause)
                    .and_then(|m| clause.get(m.end()..))
                    .unwrap_or("");
                if first {
                    // The mark-up is on the cost, not on the price it makes.
                    let turned = re!(
                        r"^(?: (?:markup|mark-up|margin|premium|more))?,? (?:of|on|from|off|based on) (?:the |its |a )?(?:final |full )?(?:list|listed|selling|sale|retail|marked|shelf|tag|sticker|ticket|asking)\b"
                    );
                    if turned.is_match(tail)
                        || re!(r"\b(?:markup|mark-up|margin|profit)\b.{0,12}\b(?:on|of|off|from) (?:the |its )?(?:list|listed|selling|sale|retail|marked|shelf|tag|sticker|ticket|asking)\b")
                            .is_match(clause)
                    {
                        return false;
                    }
                } else {
                    let based = re!(r"\b(?:off|on|of|from|to|above|over|below)\b(.*)$")
                        .captures(tail)
                        .and_then(|c| c.get(1))
                        .map_or("", |m| m.as_str());
                    let cost = re!(r"\b(?:costs?|paid|wholesale|bought|purchased?|supplier|discounts?|reductions?|savings?|cuts?|tax|vat)\b")
                        .is_match(based);
                    let by_payer = !payer.is_empty()
                        && words(based).any(|w| w == payer)
                        && re!(r"\b(?:pays?|owes?|spends?|gives?)\b").is_match(based);
                    // "What the coat was listed at" is no one's bill.
                    let what = re!(r"\b(?:what|whatever)\b").is_match(based)
                        && !re!(r"\b(?:owes|pays|is (?:charged|billed|asked)|has to pay)\b")
                            .is_match(based);
                    let early = step >= 2
                        && re!(
                            r"\b(?:list|listed|tag|shelf|sticker|label|marked|marked-up|ticket|retail|full|original|regular|asking|first|earlier|old|previous|initial|starting)\b"
                        )
                        .is_match(based);
                    // "The cost is cut", which is not the price.
                    let cost = cost
                        || re!(r"\b(?:costs?|(?:cost|wholesale|purchase|buying) price) (?:is|was|gets|falls?|fell|drops?|dropped|rises?|rose)\b")
                            .is_match(clause);
                    // "Cut by 20% for members" tells of the payer only if
                    // the payer is one of them.
                    let others = re!(r"^ (?:off )?(?:for|to) (?:a |an |all |any |the |its )?(?:[a-z]+ )*?([a-z]+)$")
                        .captures(tail)
                        .and_then(|c| c.get(1))
                        .is_some_and(|m| {
                            let who = m.as_str();
                            who.ends_with('s') && !self.told.iter().any(|t| {
                                words(t).any(|w| w != who && same_noun(w, who))
                            })
                        });
                    if cost || by_payer || what || early || others {
                        return false;
                    }
                    // Two steps that name the same price cannot both work on
                    // the latest one.
                    for c in re!(r"\b([a-z-]+)(?:'s?)? price\b").captures_iter(clause) {
                        let name = c.get(1).map_or("", |m| m.as_str());
                        if matches!(name, "the" | "this" | "that" | "its" | "new" | "latest") {
                            continue;
                        }
                        if bases.contains(&name) {
                            return false;
                        }
                        bases.push(name);
                    }
                }
                step += rates;
            }
        }
        true
    }

    /// The sum of money is what one buyer paid for one article.
    fn paid_for_one(&self) -> bool {
        self.told
            .iter()
            .filter_map(|text| {
                let sum = numbers(text)
                    .into_iter()
                    .find(|n| n.money || n.unit == "$" || !n.percent)?;
                clauses(text)
                    .into_iter()
                    .filter(|(at, c)| *at <= sum.at && sum.at < at + c.len())
                    .map(|(at, _)| text.get(at..).unwrap_or(""))
                    .next()
            })
            .all(|paying| {
                let other = re!(
                    r"\b(?:sav\w+|discount\w*|cuts?|reduc\w+|tax|vat|gst|mark-?up|profit|difference|less|more|off|above|below|extra|further|added|adds?|per|pair|set of|couple|dozen|brace|both|each|apiece)\b"
                );
                let role = re!(
                    r"\b(?:pays?|paid|paying|payment|charged?|hands?|handed|handing|forks|bill|final|comes?|came|invoice|outlay|receive[sd]?|price|costs?|amount|sum|owes)\b"
                );
                // "The buyer pays $480 for the coats."
                let several = words(paying)
                    .any(|w| words(self.ask).any(|a| a != w && same_noun(a, w) && w.ends_with('s'))
                        && !matches!(w, "pays" | "costs" | "dollars" | "comes"));
                // The seller's own payment is the cost, or something else.
                let payer = self.payer();
                let sellers = !payer.is_empty()
                    && re!(r"^(?:.*\b)?([a-z-]+) (?:then |finally )?(?:pays?|paid|hands?|owes)\b")
                        .captures(paying)
                        .and_then(|c| c.get(1))
                        .is_some_and(|m| m.as_str() == payer);
                role.is_match(paying) && !sellers && !other.is_match(paying) && !several
            })
    }

    fn mixture(&self) -> bool {
        let part = |w: &str| {
            w == "water"
                || self.told.iter().any(|t| {
                    re!(
                        r"(?:%|percent) (?:of (?:it|the [a-z]+) (?:is |being )?)?(?:pure )?([a-z]+)"
                    )
                    .captures_iter(t)
                    .any(|c| c.get(1).is_some_and(|m| m.as_str() == w))
                })
        };
        let vessels =
            "tank vat vessel tub drum barrel urn cask jug bucket jar bottle keg pot bowl \
            basin trough bath kettle pan flask beaker canister cistern churn";
        let mut held: Vec<String> = words(&self.all())
            .map(singular)
            .filter(|w| listed(vessels, w))
            .collect();
        held.sort_unstable();
        held.dedup();
        let one_vessel = held.len() <= 1 || held.len() == 2 && held.iter().any(|w| w == "vessel");
        one_vessel
            && !self.on_several_days()
            && self.told.iter().all(|text| {
                let volumes = numbers(text).iter().any(|n| !n.percent && !n.ordinal);
                // The order told in words may be the reverse of the order
                // the amounts stand in.
                let turned = re!(
                    r"\b(?:once|after|before|when|until|while|as soon as|having|following)\b[^,;]*\d"
                );
                let into = re!(r"\b(?:to|into|from|onto) \d|\b(?:mix|stir|shak|blend)\w* in \d|\b(?:is|are|was|were) in \d");
                let stirred_in = re!(
                    r"\b(?:stir\w*|mix\w*|shak\w*|blend\w*|whisk\w*) in(?:to)? |\b(?:drawn|removed|taken|drained|withdrawn|poured|let|run)\b[^,;]*\b(?:mixed|blended|combined|diluted|stirred|shaken|topped up) (?:up )?with \d"
                );
                let often = re!(r"\b(?:each|every|both|twice|thrice|times|again|repeat\w*)\b");
                let often = clauses(text)
                    .iter()
                    .any(|(_, c)| often.is_match(c) && c.bytes().any(|b| b.is_ascii_digit()));
                // Water or syrup alone taken out is not some of the drink.
                let apart = re!(
                    r"\d+(?:\.\d+)? ?[a-z]+ of (?:the |its )?(?:pure |plain )?([a-z]+) (?:is|are|was|were|has been|have been) (?:then |now )?(?:drawn|removed|taken|drained|poured (?:out|away|off)|pumped out|run off|siphoned|ladled out|withdrawn|let out)"
                )
                .captures_iter(text)
                .any(|c| c.get(1).is_some_and(|m| part(m.as_str())))
                    || re!(r"\b(?:draws?|drew|removes?|takes?|took|drains?|withdraws?|withdrew|pours?|poured) (?:out |off |away )?\d+(?:\.\d+)? ?[a-z]+ of (?:the |its )?(?:pure |plain )?([a-z]+)")
                        .captures_iter(text)
                        .any(|c| c.get(1).is_some_and(|m| part(m.as_str())));
                !volumes || !(turned.is_match(text) || into.is_match(text) || often || apart)
                    && !stirred_in.is_match(&format!("{text} "))
            })
            && !re!(r"\b(?:drawn|removed|taken|drained|poured|pumped|added|replaced)\b")
                .is_match(self.ask)
    }

    fn all(&self) -> String {
        let told = self.told.join(". ");
        format!("{told}. {}", self.ask)
    }

    /// How many different words of a list the text uses.
    fn variety(&self, list: &str) -> usize {
        let mut used: Vec<String> = words(&self.all())
            .map(|w| {
                if listed(list, w) {
                    w.to_string()
                } else {
                    singular(w)
                }
            })
            .filter(|w| listed(list, w))
            .collect();
        used.sort_unstable();
        used.dedup();
        used.len()
    }

    fn trip(&self) -> bool {
        let one_story = self.variety("van lorry truck coach bus car barge boat ferry train tram taxi cab tanker plane ship motorbike minibus tractor") <= 1
            && self.variety("diesel petrol gasoline gas oil kerosene") <= 1
            && self.variety("driver pilot courier skipper captain") <= 1;
        let paid = self.told.iter().all(|text| {
            // "For each hour of driving", with no hour set apart.
            re!(r"\b(?:each|every|per|an|a) hour\b(.*)$|/hour\b(.*)$")
                .captures_iter(text)
                .all(|c| {
                    let rest = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
                    re!(r"^(?:,? (?:of (?:driving|(?:the|this|that) [a-z]+)|at (?:the|his|her) wheel|behind the wheel|on the road|driven|constant|steady|over (?:it|the [a-z]+)))*(?:$|[,;:]| and )")
                        .is_match(rest)
                })
                && !re!(r"\bas (?:much|many)\b|\b(?:each|every) (?:way|leg|trip|day)\b").is_match(text)
        });
        // What one mile is taken to be is no part of the question.
        let ask = re!(
            r"\b(?:a|1|one) mile (?:is |as |to be |being |taken |counted |= ?|equal to )*(?:exactly )?\d+(?:\.\d+)? ?[a-z]+"
        )
        .replace_all(self.ask, " ");
        let measure = re!(
            r"\b(?:km|kilomet(?:re|er)s?|miles?|lit(?:re|er)s?|gallons?|hours?|minutes?|half|halfway|per|each|every)\b"
        );
        let mut asked: Vec<&str> = measure.find_iter(&ask).map(|m| m.as_str()).collect();
        if let Some(c) = re!(r"\bhow many ([a-z]+)\b").captures(&ask) {
            let wanted = c.get(1).map_or("", |m| m.as_str());
            if let Some(at) = asked.iter().position(|w| *w == wanted) {
                asked.remove(at);
            }
        }
        one_story && paid && asked.is_empty()
    }

    fn sequence(&self) -> bool {
        let text = self.all();
        // Which earlier terms: the last ones, said so that no other pair
        // can be meant.
        let picked = re!(
            r"\b(?:first|second|third|fourth|\d(?:st|nd|rd|th)) (?:and|or) (?:the )?(?:first|second|third|fourth|\d(?:st|nd|rd|th)) (?:(?:terms?|numbers?|values?|entry|entries) )?(?:before|preceding|previous|back|behind|above|of (?:the|those|these))\b|\b(?:term|number|value|entry|item)s?(?: number)? 0\b|\b0th\b|\bbefore (?:the )?last\b|\b(?:first|second|third|fourth|\d(?:st|nd|rd|th)) (?:term |number |value |entry )?(?:before|preceding|previous|back) (?:it|that|them|this)\b"
        );
        if picked.is_match(&text) {
            return false;
        }
        // What is done to the sum before it is tested is not a branch.
        let parity = re!(r"\b(?:even|odd|multiple|divisible|otherwise)\b");
        let Some(tested) = parity.find(&text) else {
            return true;
        };
        let before = text.get(..tested.start()).unwrap_or("");
        let own = before
            .rfind([',', ';', ':', '.', '('])
            .map_or(0, |at| at + 1);
        let lead = before.get(..own).unwrap_or("");
        // "Add 2 to their sum and, if it is even, ..."
        let changed = re!(
            r"\b(?:add|adds|adding|plus|subtract|subtracts|minus|take away|less|increase[sd]?|raise[sd]?|multipl(?:y|ied)(?: by)?|times|divided? by) (?:a |another |a further )?\d+\b(?: (terms?|numbers?|values?|entry|entries|before|previous|preceding|last|latest))?"
        )
        .captures_iter(lead)
        .any(|c| c.get(1).is_none());
        let grown = re!(
            r"\b\d+ (?:is |are )?(?:more|added|less|greater|fewer|subtracted|taken)\b|\b(?:one|two) (?:more|less) than\b|\b(?:twice|double[ds]?|doubling|triple[ds]?|thrice|square[ds]?|times)\b"
        )
        .is_match(lead);
        // The same inside the clause of the test itself: "their sum plus 2
        // is even".
        let own = before.get(own..).unwrap_or("");
        let within = re!(
            r"\b(?:sum|total|result|it|them) (?:plus|minus|less|and|increased by|times) \d+ (?:is|be|are|comes out|turns out)\b"
        )
        .is_match(&format!("{own} "))
            || re!(r"\badd(?:ing)? \d+ to\b.*\b(?:and|then)\b.* (?:if|when) ").is_match(own);
        !changed && !grown && !within
    }

    fn counts(&self) -> bool {
        self.told.iter().all(|text| {
            // "More income from adult tickets", "more kilograms of sand":
            // money and weight compared, not how many there are.
            let compared = re!(r"\b(?:more|fewer|less|twice|half|double|triple|thrice|times|than|outnumber\w*|equal\w*|as many|as much|above|below|same|exceed\w*|greater|higher|larger)\b");
            let measured = re!(
                r"\b(?:income|money|takings|revenue|receipts|proceeds|earnings|sales|cost|costs|worth|value|weighs?|weighed|weight of|heavier|lighter|much|dollars|kilograms|kilos|grams|tonnes of|tons of|kg of|pounds of|ounces of|brought|raised|took)\b"
            );
            let sums = re!(r"[$]?\d+(?:\.\d+)? ?(?:kilograms|kilos|grams|dollars|tonnes|pounds|ounces)\b(?: of)?");
            let compares = re!(r", and |; |, ").split(text).any(|c| {
                let bare = sums.replace_all(c, " ");
                compared.is_match(&bare) && measured.is_match(&bare)
            });
            // "The sacks and the cart weigh 200 kg."
            let company = re!(
                r"[a-z] (?:and|with|including|plus) (?:the|its|their|a|an) (?:[a-z]+ )?[a-z]+,? (?:together |altogether |combined )?(?:weigh(?:s|ed)?|cost|costs|brought|took|came|come)\b"
            );
            !compares && !company.is_match(text)
        })
    }
}

/// True when nothing in the wording turns the story a reader understood
/// into another one.
pub(super) fn plain(page: &Page, kind: Kind) -> bool {
    let Some(story) = Story::new(page) else {
        return false;
    };
    story.known(kind)
        && match kind {
            Kind::Markup => story.markup(),
            Kind::Mixture => story.mixture(),
            Kind::Trip => story.trip(),
            Kind::Sequence => story.sequence(),
            Kind::Counts => !story.over_time() && story.counts(),
            Kind::Ratio => !story.over_time(),
        }
}

#[cfg(test)]
#[path = "vet_tests.rs"]
mod tests;
