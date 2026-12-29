//! Puzzles in voices that were not used while the readers were written,
//! and the same puzzles with a sentence that changes or spoils them.

use super::tests::{defers, says, says_json};

// The prompt with a sentence put at its start, in the middle, before its
// last sentence and at its end.
fn places(prompt: &str, said: &str) -> Vec<String> {
    let cuts: Vec<usize> = prompt.match_indices(". ").map(|(at, _)| at + 2).collect();
    let mut out = vec![format!("{said} {prompt}"), format!("{prompt} {said}")];
    for at in [cuts.len() / 2, cuts.len().saturating_sub(1)] {
        if let Some((head, tail)) = cuts.get(at).and_then(|cut| prompt.split_at_checked(*cut)) {
            out.push(format!("{head}{said} {tail}"));
        }
    }
    out
}

// Said of any puzzle, each of these may change what is asked.
const ANYWHERE: &[&str] = &[
    "Half of them do not count.",
    "The rest can be ignored.",
    "Then the same thing happens once more.",
    "Start from the end.",
    "Give the one after that.",
    "A few of them left early.",
    "Each of these is one too many.",
    "I have left one out.",
    "Everything after that is done again from the start.",
    "One of them is missing.",
    "What comes next cancels that.",
    "All but one of these hold.",
    "Someone changed it later.",
    "Take one away.",
    "Only those on the left matter.",
    "Use the old names.",
    "Put the last one first.",
    "Each of them had a go at both.",
];

fn unmoved(prompt: &str, own: &[&str]) {
    assert!(super::solve(prompt).is_some(), "{prompt}");
    for said in ANYWHERE {
        defers(&format!("{said} {prompt}"));
        defers(&format!("{prompt} {said}"));
    }
    for said in own {
        for changed in places(prompt, said) {
            defers(&changed);
        }
    }
}

mod grid {
    use super::*;

    #[test]
    fn voice_1() {
        says_json(
            r#"hey, quick one for you! Ian, Val, Farid, Arlo and Vesna all got a new mug this week, every mug a different colour (white, teal, blue, crimson, ivory), and each of them drinks something different out of it: milk, lemonade, cocoa, coffee or cider. Ian drinks coffee. Ian's mug isn't ivory and it isn't teal. Farid drinks milk. Vesna doesn't drink lemonade or milk. Farid's mug isn't white, ivory or teal. The crimson mug doesn't have lemonade in it. Ian's mug is either teal or white. Whoever has the crimson mug drinks neither cocoa nor milk. Arlo's mug is blue or ivory. Arlo drinks cocoa or coffee. So what colour is everyone's mug? Send it as a JSON object, name: colour, nothing else, thanks!"#,
            r#"{"Ian":"white","Val":"teal","Farid":"blue","Arlo":"ivory","Vesna":"crimson"}"#,
        );
    }

    #[test]
    fn voice_2() {
        says_json(
            r#"Four Travellers, Four Cities, Four Coats. This display shows the travellers Dmitri, Kofi, Max and Otis. Each made a journey to one city - Perth, Seoul, Oslo or Turin - and each wore a coat of one colour - crimson, green, white or teal. No city and no colour appears twice. Kofi travelled to neither Seoul nor Perth. The traveller who went to Perth wore neither crimson nor white. Otis did not travel to Seoul. Otis's coat was neither green nor teal. The traveller who went to Turin wore crimson. Max did not travel to Seoul. Max's coat was not green. Either Kofi or Max travelled to Turin. Visitors are invited to work out the colour of each traveller's coat. The answer should be given as a JSON object with the travellers' names as keys and the colours as values."#,
            r#"{"Dmitri":"green","Kofi":"crimson","Max":"teal","Otis":"white"}"#,
        );
    }

    #[test]
    fn voice_3() {
        says_json(
            r#"Stuck on a puzzle from an escape room app, anyone want a crack at it? You've got five characters: Carl, Pell, Cyrus, Ken and Eli. Each one is from a different city (Lima, Cairo, Quito, Oslo, Vienna), has a different job (baker, clerk, miner, farmer, tailor) and is carrying a different fruit (grapes, apples, lemons, quinces, pears). The hints it gives are these. Whoever has the lemons isn't from Quito or Oslo. The clerk has the grapes. The farmer isn't from Quito or Cairo. The miner has the apples. Ken is from Lima or Quito. Carl isn't the clerk or the farmer. Cyrus doesn't have quinces, pears or apples. Cyrus isn't from Cairo or Quito. Carl isn't the baker. The pears are with the person from Vienna. Eli has the quinces. Pell isn't the miner or the tailor. Pell isn't from Cairo, Vienna or Lima. So who has which fruit? If you could post it as a JSON object (character: fruit) I'd be grateful."#,
            r#"{"Carl":"pears","Pell":"grapes","Cyrus":"lemons","Ken":"apples","Eli":"quinces"}"#,
        );
    }

    #[test]
    fn voice_4() {
        says_json(
            r#"## Lunch order mix-up

**Employees:** Gwen, Keir, Val, Birch, Owen
**Dishes:** risotto, goulash, paella, tacos, stew
**Drinks:** milk, cider, juice, lemonade, coffee

Each employee ordered exactly one dish and one drink. No duplicates.

### What we know
* The risotto was ordered by either Birch or Gwen.
* Whoever ordered the paella did not order milk or lemonade.
* Val ordered the risotto or the tacos.
* Tacos went with coffee.
* Gwen did not order the risotto, the stew or the tacos.
* Birch ordered coffee or milk.
* Keir did not order lemonade, juice or milk.
* Owen ordered the paella.

### Expected output
A JSON object that maps every employee to the drink they ordered. No other text."#,
            r#"{"Gwen":"lemonade","Keir":"cider","Val":"coffee","Birch":"milk","Owen":"juice"}"#,
        );
    }

    #[test]
    fn defers_when_a_sentence_upsets_it() {
        unmoved(
            r#"hey, quick one for you! Ian, Val, Farid, Arlo and Vesna all got a new mug this week, every mug a different colour (white, teal, blue, crimson, ivory), and each of them drinks something different out of it: milk, lemonade, cocoa, coffee or cider. Ian drinks coffee. Ian's mug isn't ivory and it isn't teal. Farid drinks milk. Vesna doesn't drink lemonade or milk. Farid's mug isn't white, ivory or teal. The crimson mug doesn't have lemonade in it. Ian's mug is either teal or white. Whoever has the crimson mug drinks neither cocoa nor milk. Arlo's mug is blue or ivory. Arlo drinks cocoa or coffee. So what colour is everyone's mug? Send it as a JSON object, name: colour, nothing else, thanks!"#,
            &[
                "The first two pets were later swapped.",
                "Nobody ended up with the drink they asked for.",
                "The colours are listed wrongly.",
                "One person has two of the pets.",
                "The last clue is about somebody else.",
                "The names and the colours do not go together.",
                "Two of them share a colour.",
                "One colour was never used.",
            ],
        );
    }

    #[test]
    fn defers_on_wordings_that_only_look_alike() {
        let prompt = r#"Emi, Finn and Gus each own a different pet: a cat, a dog or an owl. Emi owns the cat. Gus owns the owl. Which pet does each person own? Reply with a JSON object mapping each name to a pet."#;
        assert!(super::super::solve(prompt).is_some(), "{prompt}");
        for (said, instead) in [
            ("Emi owns the cat", "Emi wants the cat"),
            ("Emi owns the cat", "Emi's flatmate owns the cat"),
            ("Emi owns the cat", "Emi feeds the cat"),
            ("Emi owns the cat", "Emi used to own the cat"),
            (
                "each own a different pet",
                "each own a different pet, though two later swapped",
            ),
            (
                "mapping each name to a pet",
                "mapping each name to the pet they wanted",
            ),
        ] {
            assert!(prompt.contains(said), "{said}");
            defers(&prompt.replacen(said, instead, 1));
        }
    }
}

mod row {
    use super::*;

    #[test]
    fn voice_1() {
        says_json(
            r#"Question 5. Six lockers stand in a row and are numbered 1 to 6 from left to right. Each locker is assigned to one student and contains one book. The students are Yoel, Vida, Lara, Uri, Lior and Una. The books are an atlas, an almanac, a diary, a comic, a novel and a ledger. The following information is provided. (a) Exactly one locker separates Una's locker from the locker containing the comic. (b) Lior's locker has an odd number. (c) The novel is to the left of Yoel's locker but not adjacent to it. (d) There are exactly three lockers between the novel and the diary. (e) The ledger and the diary are not in adjacent lockers. (f) The almanac and the comic are in adjacent lockers. (g) There are exactly three lockers between Uri's locker and the diary. (h) Uri's locker is at one end of the row. (i) Lara's locker is to the left of Una's but not adjacent to it. (j) Vida's locker is to the left of Yoel's. (k) Una's locker has an odd number. Determine the student assigned to each locker. Give your answer as a JSON array of names in order of locker number. [6 marks]"#,
            r#"["Uri","Lara","Lior","Vida","Una","Yoel"]"#,
        );
    }

    #[test]
    fn voice_2() {
        says_json(
            r#"The Gardeners' Benches. These five benches stood in a row in the old greenhouse and were numbered 1 to 5 from left to right. Each bench belonged to one gardener: Garth, Sana, Lara, Maren or Jorin. Each held one tool: a fork, a spade, a rake, a hoe or a pair of shears. The spade was not kept on bench 2. Garth kept the rake. Exactly one bench stood between the fork and Maren's bench. The rake was kept on the bench immediately to the left of Maren's. The shears were kept on bench 3. The hoe was kept on the bench immediately to the right of Jorin's. Sana did not keep the fork. Visitors are invited to work out whose bench was whose. The answer should be given as a JSON array of the five gardeners, in order from bench 1 to bench 5."#,
            r#"["Lara","Garth","Maren","Jorin","Sana"]"#,
        );
    }

    #[test]
    fn voice_3() {
        says_json(
            r#"Little brain teaser for a rainy day. Five shelves in a row, labelled 1 to 5 going left to right. Each shelf belongs to one person (Glen, Ian, Juno, Orrin or Sue) and has one thing on it (a clock, a mirror, a globe, a lamp or a kettle). Ian's shelf doesn't have the globe or the clock. The clock is somewhere left of Ian's shelf. If you add up the numbers of Glen's and Ian's shelves you get 6. Ian's shelf is somewhere left of the mirror, and they aren't neighbours. There are two shelves in between Orrin's and the globe. Sue's shelf has neither the mirror nor the kettle on it. Who owns each shelf, 1 through 5? JSON array of names please, no spoilers in the text!"#,
            r#"["Orrin","Ian","Sue","Glen","Juno"]"#,
        );
    }

    #[test]
    fn voice_4() {
        says_json(
            r#"Our village market has five stalls in a row, and for the purposes of this puzzle they are numbered 1 to 5 from left to right. The stallholders are Arlo, Fenna, Hakon, Nina and Zora, and between them they sell olives, cheese, bread, honey and soap, one product per stall. You will find Hakon somewhere to the left of the soap stall. The honey stall stands immediately to the right of the soap stall. Hakon does not sell olives. There is exactly one stall between Arlo's and the bread stall. There are exactly two stalls between the olive stall and Fenna's. Honey and bread are sold at neighbouring stalls. Hakon is to the left of Zora, with at least one stall between them. Hakon's stall has an even number. Who has which stall? Give me the five names from stall 1 to stall 5 in a JSON array."#,
            r#"["Nina","Hakon","Arlo","Fenna","Zora"]"#,
        );
    }

    #[test]
    fn defers_when_a_sentence_upsets_it() {
        unmoved(
            r#"Little brain teaser for a rainy day. Five shelves in a row, labelled 1 to 5 going left to right. Each shelf belongs to one person (Glen, Ian, Juno, Orrin or Sue) and has one thing on it (a clock, a mirror, a globe, a lamp or a kettle). Ian's shelf doesn't have the globe or the clock. The clock is somewhere left of Ian's shelf. If you add up the numbers of Glen's and Ian's shelves you get 6. Ian's shelf is somewhere left of the mirror, and they aren't neighbours. There are two shelves in between Orrin's and the globe. Sue's shelf has neither the mirror nor the kettle on it. Who owns each shelf, 1 through 5? JSON array of names please, no spoilers in the text!"#,
            &[
                "The numbers were later turned round.",
                "The row was then moved along by one.",
                "Two of the places were joined into one.",
                "The middle one stayed empty.",
                "The end ones changed hands.",
                "The numbers are painted on the wrong ones.",
                "The first number is hidden.",
                "One of them has no number.",
            ],
        );
    }

    #[test]
    fn defers_on_wordings_that_only_look_alike() {
        let prompt = r#"Four lockers in a row are numbered 1 to 4 from left to right. Ana, Bo, Cy and Dee have one locker each, and each locker holds a different thing: a hat, a scarf, a coat or a bag. Ana has locker 1. Cy has locker 3. Ana's locker holds the hat. The scarf is in locker 2. The coat is in locker 4. Bo's locker holds the scarf. Reply with a JSON array of the names in order from locker 1 to locker 4."#;
        assert!(super::super::solve(prompt).is_some(), "{prompt}");
        for (said, instead) in [
            ("Ana has locker 1.", "Ana has the key to locker 1."),
            ("Ana has locker 1.", "Ana's sister has locker 1."),
            ("Cy has locker 3.", "Cy had locker 3 last year."),
            ("from left to right", "from left to right, skipping 3"),
            (
                "from left to right",
                "from left to right, except that 2 and 3 are swapped",
            ),
        ] {
            assert!(prompt.contains(said), "{said}");
            defers(&prompt.replacen(said, instead, 1));
        }
    }
}

mod race {
    use super::*;

    #[test]
    fn voice_1() {
        says_json(
            r#"we did a pancake race at work today lol, six of us in it: Hollis, Vida, Vesna, Lara, Pam and Noor, no ties. Pam came in two places ahead of Noor. Vesna beat Vida. There was one person between Lara and Pam. Vida wasn't sixth. There were three people between Hollis and Vida. bet you can't work out the full order! JSON array please, winner first"#,
            r#"["Hollis","Lara","Vesna","Pam","Vida","Noor"]"#,
        );
    }

    #[test]
    fn voice_2() {
        says_json(
            r#"This is the last question on my daughter's sheet and it's a hard one. Eight children ran the egg and spoon race: Tamsin, Arlo, Quill, Maren, Ugo, Odalys, Ken and Edric. There were no ties. We are told the following. Two children finished between Quill and Edric. Tamsin and Ken did not finish one after the other. Ken was not in the first three. Ken finished before Tamsin. Edric finished before Quill. Edric did not win. Odalys finished four places ahead of Maren. Maren finished right after Ugo. She has to put the children in order from first to last. Could you give the answer as a JSON array?"#,
            r#"["Arlo","Edric","Odalys","Ken","Quill","Ugo","Maren","Tamsin"]"#,
        );
    }

    #[test]
    fn voice_3() {
        says_json(
            r#"MEMORANDUM. Re: order of arrival of six couriers. The couriers were Garth, Tamsin, Priya, Quill, Greer and Ugo. No two arrived at the same time. The following has been established. (i) Quill arrived before Priya. (ii) Tamsin was the first to arrive. (iii) Greer arrived before Quill. (iv) Ugo arrived immediately after Garth. (v) Exactly two couriers arrived between Ugo and Quill. Kindly set out the names in order of arrival, earliest first, as a JSON array."#,
            r#"["Tamsin","Greer","Quill","Priya","Garth","Ugo"]"#,
        );
    }

    #[test]
    fn voice_4() {
        says_json(
            r#"On the first Sunday of May eight villagers set off up the hill, and one by one they reached the chapel at the top: Bashir, Cyrus, Eli, Fran, Hakon, Keir, Lucan and Timo, no two at the same moment. Bashir and Fran did not arrive one right after the other. Hakon arrived before Keir. Cyrus was among the first three. Eli arrived before Bashir. Keir arrived exactly three places ahead of Lucan. Exactly two villagers arrived between Lucan and Fran. In which order did they reach the chapel? Set the eight names down in a JSON array, earliest arrival first."#,
            r#"["Hakon","Keir","Cyrus","Eli","Lucan","Bashir","Timo","Fran"]"#,
        );
    }

    #[test]
    fn defers_when_a_sentence_upsets_it() {
        unmoved(
            r#"we did a pancake race at work today lol, six of us in it: Hollis, Vida, Vesna, Lara, Pam and Noor, no ties. Pam came in two places ahead of Noor. Vesna beat Vida. There was one person between Lara and Pam. Vida wasn't sixth. There were three people between Hollis and Vida. bet you can't work out the full order! JSON array please, winner first"#,
            &[
                "The race was run again.",
                "The winner was sent to the back.",
                "The order was later changed.",
                "The places are given from the back.",
                "The last two crossed together.",
                "The finish was in the middle of the course.",
                "The race was stopped before the end.",
                "The second and third were later swapped.",
            ],
        );
    }

    #[test]
    fn defers_on_wordings_that_only_look_alike() {
        let prompt = r#"Five runners - Ana, Bo, Cy, Dee and Eli - ran a race with no ties. Ana finished ahead of Bo. Cy finished ahead of Dee. Dee finished ahead of Eli. Bo finished ahead of Cy. Give the finishing order as a JSON array of the names, winner first."#;
        assert!(super::super::solve(prompt).is_some(), "{prompt}");
        for (said, instead) in [
            (
                "Ana finished ahead of Bo.",
                "Ana had finished ahead of Bo last year.",
            ),
            ("Ana finished ahead of Bo.", "Ana started ahead of Bo."),
            (
                "Ana finished ahead of Bo.",
                "Ana's brother finished ahead of Bo.",
            ),
            ("Ana finished ahead of Bo.", "Ana was last but one."),
            ("Give the finishing order", "Give the order they started in"),
            ("winner first", "winner last"),
        ] {
            assert!(prompt.contains(said), "{said}");
            defers(&prompt.replacen(said, instead, 1));
        }
    }
}

mod truth {
    use super::*;

    #[test]
    fn voice_1() {
        says_json(
            r#"Question 7. Each of five islanders, Priya, Uri, Nina, Xena and Carl, is either a knight or a knave. Knights make only true statements and knaves make only false statements. Priya states: "Xena and Nina are of different types." Uri states: "Nina and Xena are of the same type." Nina states: "At least four of the five of us are knaves." Xena states: "At least one of Nina and Uri is a knave." Carl states: "At least one of Nina and Xena is a knave." Identify all of the knaves. Your answer must be a JSON array of names arranged in alphabetical order. [4 marks]"#,
            r#"["Nina","Uri"]"#,
        );
    }

    #[test]
    fn voice_2() {
        says_json(
            r#"The Island of Two Clans. On this island lived two clans. The Trues always told the truth. The Falses always lied. Four islanders are shown here: Maren, Pam, Signe and Soren. Maren said: "Pam is a True and Signe is a False." Pam said: "Neither Soren nor Maren is a False." Signe said: "Maren is a True." Soren said: "Signe and Pam are both Falses." Visitors are invited to work out which islanders were Falses. The answer should be given as a JSON array of names in alphabetical order."#,
            r#"["Maren","Pam","Signe"]"#,
        );
    }

    #[test]
    fn voice_3() {
        says_json(
            r#"MEMORANDUM. Re: reliability of four deponents. The deponents are Rania, Nina, Ray and Noor. It is agreed that each deponent is either reliable, in that everything the deponent says is true, or unreliable, in that everything the deponent says is false. Rania stated: "Ray and Nina are of the same kind." Nina stated: "Noor is unreliable and Rania is reliable." Ray stated: "At least one of Rania and Nina is reliable." Noor stated: "Exactly three of the four of us are unreliable." Kindly identify the unreliable deponents by means of a JSON array of names in alphabetical order."#,
            r#"["Noor"]"#,
        );
    }

    #[test]
    fn voice_4() {
        says_json(
            r#"You will remember the island where everyone is either a saint, who only ever tells the truth, or a scoundrel, who only ever lies. On my latest visit I had tea with seven of the residents: Birch, Cass, Fran, Hiro, Niko, Wes and Yoel. Birch remarked, "Neither Hiro nor Fran is a saint." Cass remarked, "Wes and Fran are the same sort." Fran remarked, "Wes is a scoundrel and Birch is a scoundrel." Hiro remarked, "At least one of Fran and Cass is a scoundrel." Niko remarked, "Neither Cass nor Birch is a scoundrel." Wes remarked, "Exactly six of the seven of us are scoundrels." Yoel remarked, "Birch and Hiro are of different sorts." Who are the scoundrels? A JSON array of their names in alphabetical order, please."#,
            r#"["Birch","Cass","Niko","Wes"]"#,
        );
    }

    #[test]
    fn defers_when_a_sentence_upsets_it() {
        unmoved(
            r#"The Island of Two Clans. On this island lived two clans. The Trues always told the truth. The Falses always lied. Four islanders are shown here: Maren, Pam, Signe and Soren. Maren said: "Pam is a True and Signe is a False." Pam said: "Neither Soren nor Maren is a False." Signe said: "Maren is a True." Soren said: "Signe and Pam are both Falses." Visitors are invited to work out which islanders were Falses. The answer should be given as a JSON array of names in alphabetical order."#,
            &[
                "One of the statements was never made.",
                "The liars tell the truth today.",
                "Somebody changed sides halfway.",
                "The last speaker was only joking.",
                "The names were mixed up by the guide.",
                "Everyone lied about themselves.",
                "One of them was asleep and said nothing.",
                "The two sorts trade places at noon.",
            ],
        );
    }

    #[test]
    fn defers_on_wordings_that_only_look_alike() {
        let prompt = r#"Question 7. Each of five islanders, Priya, Uri, Nina, Xena and Carl, is either a knight or a knave. Knights make only true statements and knaves make only false statements. Priya states: "Xena and Nina are of different types." Uri states: "Nina and Xena are of the same type." Nina states: "At least four of the five of us are knaves." Xena states: "At least one of Nina and Uri is a knave." Carl states: "At least one of Nina and Xena is a knave." Identify all of the knaves. Your answer must be a JSON array of names arranged in alphabetical order. [4 marks]"#;
        assert!(super::super::solve(prompt).is_some(), "{prompt}");
        for (said, instead) in [
            (
                "is either a knight or a knave",
                "is either a knight, or a knave, or a spy",
            ),
            (
                "Knights make only true statements",
                "Knights make mostly true statements",
            ),
            (
                "Knights make only true statements",
                "Knights make no true statements",
            ),
            (
                "Knights make only true statements",
                "Knights make only true statements about themselves",
            ),
            (
                "knaves make only false statements",
                "knaves make true or false statements",
            ),
            (
                "knaves make only false statements",
                "knaves make false statements in the morning",
            ),
        ] {
            assert!(prompt.contains(said), "{said}");
            defers(&prompt.replacen(said, instead, 1));
        }
    }
}

mod culprit {
    use super::*;

    #[test]
    fn voice_1() {
        says(
            r#"Question 8. Exactly one of six students, Bodhi, Cyrus, Elowen, Hope, Vida and Wes, left a tap running in the laboratory. Each student made one statement. Bodhi: "It was Vida or Elowen." Cyrus: "It was not Bodhi." Elowen: "It was not me." Hope: "It was Wes, Bodhi or Vida." Vida: "It was neither Cyrus nor Elowen." Wes: "It was Bodhi or Cyrus." Exactly five of the six statements are true. Identify the student who left the tap running. Write the name only. [3 marks]"#,
            "Vida",
        );
    }

    #[test]
    fn voice_2() {
        says(
            r#"The Case of the Vanished Teapot. In 1932 a silver teapot was taken from this very room. It was taken by one, and only one, of the five members of staff: Dara, Vesna, Hope, Mika and Abby. Their statements are reproduced below. Dara: "It was neither Hope nor Mika." Vesna: "It was Dara." Hope: "It was not I." Mika: "It was neither Dara nor Hope." Abby: "It was Hope, Dara or Vesna." Only one of these five statements was true. Visitors are invited to name the person who took the teapot. The answer should be the name alone."#,
            "Hope",
        );
    }

    #[test]
    fn voice_3() {
        says(
            r#"Who ate my yoghurt?? It was definitely one of my six housemates (Arlo, Imani, Nell, Niko, Orrin, Wes), and just one of them. Here's what they said in the group chat. Arlo: "It was Niko or Wes." Imani: "It wasn't Orrin or Wes." Nell: "It was Niko or Orrin." Niko: "It wasn't me." Orrin: "It wasn't Wes." Wes: "It was Imani or Arlo." Two of these are true and the other four are lies. Who's the yoghurt thief? Just the name."#,
            "Wes",
        );
    }

    #[test]
    fn voice_4() {
        says(
            r#"Someone has eaten the last slice of my birthday cake. There were only four people in the house, Elowen, Farid, Max and Mika, and one of them, acting alone, is to blame. I asked each of them about it. "It wasn't Mika," said Elowen. "It was either Max or Elowen," said Farid. "It was me," said Max. "It was Max," said Mika. I have since learned that exactly two of those four statements are true. Who ate the cake? Just the name will do."#,
            "Elowen",
        );
    }

    #[test]
    fn defers_when_a_sentence_upsets_it() {
        unmoved(
            r#"Who ate my yoghurt?? It was definitely one of my six housemates (Arlo, Imani, Nell, Niko, Orrin, Wes), and just one of them. Here's what they said in the group chat. Arlo: "It was Niko or Wes." Imani: "It wasn't Orrin or Wes." Nell: "It was Niko or Orrin." Niko: "It wasn't me." Orrin: "It wasn't Wes." Wes: "It was Imani or Arlo." Two of these are true and the other four are lies. Who's the yoghurt thief? Just the name."#,
            &[
                "One of the statements was never made.",
                "The culprit always tells the truth.",
                "Two of them did it.",
                "The last speaker got the name wrong.",
                "Nobody here did it.",
                "The culprit spoke second.",
                "It was done by the tallest.",
                "Everyone lied about themselves.",
            ],
        );
    }

    #[test]
    fn defers_on_wordings_that_only_look_alike() {
        let prompt = r#"Exactly one of four boys - Al, Bo, Cy and Dan - broke the vase. Al says: "It was Bo." Bo says: "It was not me." Cy says: "It was Bo or Dan." Dan says: "It was Cy." Exactly one of the four statements is true. Who broke the vase? Reply with the name only."#;
        assert!(super::super::solve(prompt).is_some(), "{prompt}");
        for (said, instead) in [
            ("It was Cy.", "It was not only Cy."),
            ("It was Cy.", "It was the brother of Cy."),
            (
                "Exactly one of the four statements is true.",
                "Exactly one of the four vases is real.",
            ),
            ("Who broke the vase?", "Who mended the vase?"),
            (
                "Who broke the vase?",
                "Who broke the vase? The one who broke it had a brother.",
            ),
        ] {
            assert!(prompt.contains(said), "{said}");
            defers(&prompt.replacen(said, instead, 1));
        }
    }
}

mod ring {
    use super::*;

    #[test]
    fn voice_1() {
        says_json(
            r#"seating plan emergency!! eight of us round one big round table, evenly spaced and all facing the middle: Noor, Val, Signe, Pell, Emre, Uri, Bodhi and Alder. Emre can't be next to Noor. Bodhi can't be opposite Uri. Noor is two seats clockwise from Signe. Pell is next to Uri. Alder can't be next to Noor. There's exactly one seat between Alder and Bodhi. Pell is next to Val. can you give me everyone going clockwise starting with Noor? JSON array of names please"#,
            r#"["Noor","Uri","Pell","Val","Emre","Alder","Signe","Bodhi"]"#,
        );
    }

    #[test]
    fn voice_2() {
        says_json(
            r#"Board game night seating puzzle, help me out. Eight of us at a round table, eight chairs evenly spaced, everybody facing the centre: Odalys, Reza, Elowen, Rafe, Xena, Wes, Arlo and Vesna. Elowen isn't next to Wes. Vesna isn't next to Wes. Arlo is next to Odalys. Rafe is three seats clockwise from Wes. Arlo is two seats clockwise from Rafe. Xena is one seat clockwise from Elowen. Going clockwise from Odalys, what's the seating order? JSON array starting with Odalys please."#,
            r#"["Odalys","Arlo","Elowen","Xena","Wes","Reza","Vesna","Rafe"]"#,
        );
    }

    #[test]
    fn voice_3() {
        says_json(
            r#"My sister-in-law gave a dinner for eight the other evening, at a round table with eight evenly spaced chairs, everyone facing the middle. The guests were Cyrus, Dara, Magnus, Nina, Orrin, Soren, Tobin and Tom. Orrin sat immediately clockwise from Tobin. Orrin sat three places clockwise from Nina. Dara and Nina were not put next to each other. Cyrus sat directly opposite Orrin. Tom sat two places clockwise from Magnus. Can you draw up the seating plan? Start with Cyrus, go clockwise, and give me the names as a JSON array."#,
            r#"["Cyrus","Nina","Soren","Tobin","Orrin","Magnus","Dara","Tom"]"#,
        );
    }

    #[test]
    fn voice_4() {
        says_json(
            r#"Six travellers came to the inn that evening and were shown to a round table with six stools at equal distances, so that everyone looked towards the middle. Their names were Elowen, Ian, Jorin, Orrin, Rania and Ugo. Rania took the stool immediately clockwise from Jorin. There was one stool between Elowen and Orrin. Orrin sat two stools clockwise from Jorin. Orrin sat immediately anticlockwise of Ian. Beginning with Elowen and going round clockwise, how were they seated? Answer with a JSON array of the six names and not a word more."#,
            r#"["Elowen","Ugo","Jorin","Rania","Orrin","Ian"]"#,
        );
    }

    #[test]
    fn defers_when_a_sentence_upsets_it() {
        unmoved(
            r#"seating plan emergency!! eight of us round one big round table, evenly spaced and all facing the middle: Noor, Val, Signe, Pell, Emre, Uri, Bodhi and Alder. Emre can't be next to Noor. Bodhi can't be opposite Uri. Noor is two seats clockwise from Signe. Pell is next to Uri. Alder can't be next to Noor. There's exactly one seat between Alder and Bodhi. Pell is next to Val. can you give me everyone going clockwise starting with Noor? JSON array of names please"#,
            &[
                "The table was then turned by one place.",
                "Two of them later changed seats.",
                "One seat is empty.",
                "The seats are counted from the door.",
                "The last two sat on the floor.",
                "The table was seen in a mirror.",
                "One of them had two seats.",
                "Clockwise means the other way here.",
            ],
        );
    }

    #[test]
    fn defers_on_wordings_that_only_look_alike() {
        let prompt = r#"seating plan emergency!! eight of us round one big round table, evenly spaced and all facing the middle: Noor, Val, Signe, Pell, Emre, Uri, Bodhi and Alder. Emre can't be next to Noor. Bodhi can't be opposite Uri. Noor is two seats clockwise from Signe. Pell is next to Uri. Alder can't be next to Noor. There's exactly one seat between Alder and Bodhi. Pell is next to Val. can you give me everyone going clockwise starting with Noor? JSON array of names please"#;
        assert!(super::super::solve(prompt).is_some(), "{prompt}");
        for (said, instead) in [
            (
                "Emre can't be next to Noor",
                "Emre can't always be next to Noor",
            ),
            ("Emre can't be next to Noor", "Emre can't stand Noor"),
            (
                "There's exactly one seat",
                "There's supposed to be one seat",
            ),
            ("all facing the middle", "all facing the middle except Val"),
            ("starting with Noor", "starting with the one after Noor"),
        ] {
            assert!(prompt.contains(said), "{said}");
            defers(&prompt.replacen(said, instead, 1));
        }
    }
}

mod league {
    use super::*;

    #[test]
    fn voice_1() {
        says(
            r#"so our 5-a-side group finished last night, four teams (Pumas, Sharks, Arrows, Athletic) and everyone played everyone once. it's 2 points for a win, 1 for a draw, 0 for losing. Pumas ended up on 0, Sharks on 4, Arrows on 3 and Athletic on 5. what happened when Pumas played Athletic?? just say the team that won, or draw"#,
            "Athletic",
        );
    }

    #[test]
    fn voice_2() {
        says(
            r#"My daughter has a question about football points and I'm no use at it. Four teams called Albion, Cobras, Borough and Kestrels all play each other once. You get 3 points if you win, 1 point if you draw and 0 points if you lose. When all the matches have been played, Albion have 1 point, Cobras have 3, Borough have 7 and Kestrels have 6. She has to say what happened when Cobras played Albion. Could you give me the name of the team that won, or the word draw if it was a draw?"#,
            "Cobras",
        );
    }

    #[test]
    fn voice_3() {
        says(
            r#"MEMORANDUM. Re: result of the match between Wasps and Ravens. Four clubs, namely Ravens, Albion, Eagles and Wasps, contested a tournament in which each club played each other club once. Three points were awarded for a win, one point for a draw and none for a defeat. The final totals were as follows: Ravens 2, Albion 4, Eagles 6, Wasps 4. Kindly state the result of the match between Wasps and Ravens, giving the name of the winning club or, if the match was drawn, the word "draw"."#,
            "draw",
        );
    }

    #[test]
    fn voice_4() {
        says(
            r#"Four pub sides, the Arrows, the Magpies, the Rangers and the Eagles, ran a little league over the winter. Every side played every other side once, with the traditional three points for a win and one for a draw, and nothing for a defeat. At the end the Arrows had nine points, the Eagles four, the Rangers three and the Magpies one. I missed the game between the Eagles and the Arrows. What was the result? Give the winner's name, or the word draw if nobody won."#,
            "Arrows",
        );
    }

    #[test]
    fn defers_when_a_sentence_upsets_it() {
        unmoved(
            r#"so our 5-a-side group finished last night, four teams (Pumas, Sharks, Arrows, Athletic) and everyone played everyone once. it's 2 points for a win, 1 for a draw, 0 for losing. Pumas ended up on 0, Sharks on 4, Arrows on 3 and Athletic on 5. what happened when Pumas played Athletic?? just say the team that won, or draw"#,
            &[
                "One of the matches was played twice.",
                "The last match does not count.",
                "The winners were given one more point.",
                "The table is out of date.",
                "The last team was thrown out.",
                "A draw was worth nothing after June.",
                "One match was never played.",
                "Two teams share the same points by mistake.",
                "The points were rounded.",
            ],
        );
    }

    #[test]
    fn defers_on_wordings_that_only_look_alike() {
        let prompt = r#"so our 5-a-side group finished last night, four teams (Pumas, Sharks, Arrows, Athletic) and everyone played everyone once. it's 2 points for a win, 1 for a draw, 0 for losing. Pumas ended up on 0, Sharks on 4, Arrows on 3 and Athletic on 5. what happened when Pumas played Athletic?? just say the team that won, or draw"#;
        assert!(super::super::solve(prompt).is_some(), "{prompt}");
        for (said, instead) in [
            (
                "everyone played everyone once",
                "nearly everyone played everyone once",
            ),
            (
                "everyone played everyone once",
                "everyone played everyone once apart from Pumas and Sharks",
            ),
            ("0 for losing", "0 for losing, minus one for a red card"),
            ("just say the team that won", "just say the team that lost"),
            ("Athletic on 5", "Athletic on 5 before a deduction"),
        ] {
            assert!(prompt.contains(said), "{said}");
            defers(&prompt.replacen(said, instead, 1));
        }
    }
}

// Each request is put in the words of the puzzle and still asks for something else.
#[test]
fn defers_when_something_else_is_asked() {
    for (puzzle, plain, others) in [
        (
r#"Three pilots, Uma, Vic and Wes, each fly to a different town: Oslo, Bern or Cork. Each also carries one parcel: a lamp, a clock or a vase. Uma flies to Oslo. The pilot who carries the lamp flies to Bern. Vic carries the vase. "#,
"Which town does each pilot fly to? Give a JSON object mapping each name to a town.",
&[
"Where does each pilot live? Give a JSON object mapping each name to a town.",
"Which town does each pilot fly over? Give a JSON object mapping each name to a town.",
"Which town does each pilot fly to, after Uma and Vic trade? Give a JSON object mapping each name to a town.",
"Which town does each pilot carry? Give a JSON object mapping each name to a town.",
"Which town does each pilot fly to most? Give a JSON object mapping each name to a town.",
"Which town has each pilot seen? Give a JSON object mapping each name to a town.",
"What does each town carry? Give a JSON object mapping each name to a town.",
"Which town does each pilot come home to? Give a JSON object mapping each name to a town.",
"Which town does each pilot fly to? Give a JSON object mapping each name to the town of the pilot in Oslo.",
"Which town does each pilot fly to? Give a JSON object mapping each name to a town, or a vase.",
][..],
        ),
        (
r#"Five shelves are numbered 1 to 5 from left to right. Uma, Vic, Wes, Xan and Yan own one shelf each. Uma owns shelf 4. Vic's shelf is immediately to the left of Uma's shelf. Wes does not own shelf 5 or shelf 1. Xan owns shelf 1. "#,
"Who owns which shelf? Give a JSON array of the names, shelf 1 to shelf 5.",
&[
"Who filled which shelf? Give a JSON array of the names, shelf 1 to shelf 5.",
"Who owns which shelf? Give a JSON array of the names, shelf 1 to shelf 5, Yan excepted.",
"Who owns which shelf? Give a JSON array of the names, shelf 1 to shelf 5, as last year.",
"Who owns which shelf? Give a JSON array of the names, shelf 1, shelf 3 and shelf 5.",
"Who owns which shelf? Give a JSON array of the names, shelf 1 to shelf 5, one missing.",
"Who is left of each shelf? Give a JSON array of the names, shelf 1 to shelf 5.",
"Who can reach which shelf? Give a JSON array of the names, shelf 1 to shelf 5.",
"Who gets which shelf when Uma leaves? Give a JSON array of the names, shelf 1 to shelf 5.",
"Who owns the same shelf? Give a JSON array of the names, shelf 1 to shelf 5.",
"Who owns which shelf? Give a JSON array of the names, shelf 2 to shelf 5.",
][..],
        ),
        (
r#"Five horses, Uma, Vic, Wes, Xan and Yan, ran a race with no ties. Uma finished ahead of Wes. Wes finished ahead of Yan. Yan finished ahead of Vic. Vic finished ahead of Xan. "#,
"Give a JSON array of the names in finishing order, first to last.",
&[
"Who owns which horse? Give a JSON array of the names, first to last.",
"Give a JSON array of the riders in finishing order.",
"Give a JSON array of the names in finishing order, first to last, by year.",
"Give a JSON array of the names in finishing order, one place each side of Wes.",
"In what order did they finish last time? Give a JSON array of the names, first to last.",
"In what order did they finish eating? Give a JSON array of the names, first to last.",
"Give a JSON array of the names in finishing order, first to last, for the return race.",
"Give a JSON array of the names in finishing order, first to last, but swap places one and two.",
"Give a JSON array of the names in order, slowest first, winner last.",
"Give a JSON array of the names, winner first, last second.",
][..],
        ),
        (
r#"Exactly one of three cousins ate the cake: Uma, Vic or Wes. Uma says: "It was Vic." Vic says: "It was not me." Wes says: "It was me." Exactly two of the three statements are true. "#,
"Who ate the cake? Give the name only.",
&[
"Who ate with the cousins? Give the name only.",
"Who ate the cake? Give the name of the cousin next to them.",
"Who ate the cake? Give the names of the cousins.",
"Who ate the cake last? Give the name only.",
"Who ate the cake? Give the baker's name only.",
"Who ate the three cousins? Give the name only.",
"Which cousin was not asked? Give the name only.",
"Who is the cake for? Give the name only.",
"Who took the blame? Give the name only.",
"Who is guilty of the statement? Give the name only.",
][..],
        ),
        (
r#"Five pilots, Uma, Vic, Wes, Xan and Yan, sit evenly spaced around a round table facing the centre. Vic is immediately clockwise from Uma. Wes is immediately clockwise from Vic. Xan is immediately anticlockwise from Uma. "#,
"Clockwise from Uma, who sits where? Give a JSON array of the names.",
&[
"Clockwise from Uma, who flew where? Give a JSON array of the names.",
"Clockwise from Uma, who stands where? Give a JSON array of the names.",
"Clockwise from Uma, who sits where? Give a JSON array of the names on either side.",
"Clockwise from Uma, who is oldest? Give a JSON array of the names.",
"Clockwise from Uma, who sits where? Give a JSON array of the names they gave.",
"Clockwise from Uma, who sits in front of whom? Give a JSON array of the names.",
"Clockwise from Uma, who sits where? Give a JSON array of the names, then clockwise from Vic.",
"Clockwise from Uma, in what order do the pilots sit? Give a JSON array of the names, Vic first.",
][..],
        ),
        (
r#"Four clubs, Elms, Oaks, Pines and Firs, each played every other club exactly once. A win earned 3 points, a draw 1 point each and a defeat 0. The final points were Elms 9, Oaks 4, Pines 2 and Firs 1. "#,
"What was the result of Oaks against Pines? Give the winner's name, or the word draw.",
&[
"What was the result of Oaks against Pines, home and away? Give the winner's name, or the word draw.",
"How did Oaks and Pines do against Firs? Give the winner's name, or the word draw.",
"Who won, Oaks against Firs or Pines against Firs? Give the winner's name, or the word draw.",
"Who did not win when Oaks met Pines? Give the name, or the word draw.",
"What happened to Oaks when Pines played Firs? Give the winner's name, or the word draw.",
"Who won one match, Oaks or Pines? Give the winner's name, or the word draw.",
"Who did Oaks beat when Pines beat no one? Give the name, or the word draw.",
"What was the result of Oaks against Pines and Firs? Give the winner's name, or the word draw.",
"What was the result of Oaks against Pines? Give the winner's name.",
"Did Oaks beat Pines? Give the winner's name, or the word draw.",
][..],
        ),
        (
r#"Each of three islanders - Uma, Vic and Wes - is either a knight, who always tells the truth, or a knave, who always lies. Uma says: "Vic is a knave." Vic says: "Wes is a knave." Wes says: "Uma and Vic are both knaves." "#,
"Which of them are knaves? Give a JSON array of the names in alphabetical order.",
&[
"Which of them are knaves? Give a JSON array of the names of the others in alphabetical order.",
"Which of them are knaves on Sundays? Give a JSON array of the names in alphabetical order.",
"Which of them are both? Give a JSON array of the names in alphabetical order.",
"Which of them are knaves? Give a JSON array of the names in alphabetical order, Uma first.",
"Which of them are knaves? Give a JSON array of the names in alphabetical order with one mistake.",
"Which of them are knaves? Give a JSON array of the names in alphabetical order as Vic tells it.",
"Which of them are knaves? Give a JSON array of the knights in alphabetical order.",
"Which of them speak to the knaves? Give a JSON array of the names in alphabetical order.",
"Which are not knaves? Give a JSON array of the names in alphabetical order.",
][..],
        ),
    ] {
        let asked = format!("{puzzle}{plain}");
        assert!(super::solve(&asked).is_some(), "{asked}");
        for other in others {
            defers(&format!("{puzzle}{other}"));
        }
    }
}
