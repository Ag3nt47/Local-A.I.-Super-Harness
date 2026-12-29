use super::solve;

fn json(text: &str) -> Option<serde_json::Value> {
    serde_json::from_str(text).ok()
}

/// The reply must be exactly this text.
pub(super) fn says(prompt: &str, want: &str) {
    assert_eq!(solve(prompt).as_deref(), Some(want), "{prompt}");
}

/// The reply must be this JSON value, whatever the spacing.
pub(super) fn says_json(prompt: &str, want: &str) {
    let got = solve(prompt).and_then(|reply| json(&reply));
    assert!(got.is_some() && got == json(want), "{prompt}: {got:?}");
}

pub(super) fn defers(prompt: &str) {
    assert_eq!(solve(prompt), None, "{prompt}");
}

#[test]
fn defers_on_unrelated_text() {
    defers("What is the capital of France?");
    defers("");
    defers("Six friends sit round a table. Who is the tallest? Reply with one name.");
}

#[test]
fn object_keys_follow_the_order_of_the_names() {
    says(
        concat!(
            "Zoe, Yan and Abe each keep a different pet - a newt, a crab or a mole. ",
            "Zoe keeps the crab. ",
            "Abe does not keep the newt. ",
            "What does each person keep? ",
            "Reply with only a JSON object whose keys are the three names and whose values are each one of the words newt, crab or mole.",
        ),
        r#"{"Zoe":"crab","Yan":"newt","Abe":"mole"}"#,
    );
}

mod grid {
    use super::*;

    #[test]
    fn three_people_two_categories() {
        says_json(
            concat!(
                "Tess, Ugo and Vera each play a different instrument - flute, cello or drums - and each drinks a different tea - mint, green or black. ",
                "Ugo does not play the cello. ",
                "The drums player drinks mint. ",
                "Vera drinks neither mint nor black. ",
                "Tess does not drink black. ",
                "What does each person play? ",
                "Reply with only a JSON object whose keys are the three names and whose values are each one of the words flute, cello or drums.",
            ),
            r#"{"Tess": "drums", "Ugo": "flute", "Vera": "cello"}"#,
        );
    }

    #[test]
    fn who_holds_a_value() {
        says(
            concat!(
                "Four neighbours - Anil, Bea, Cruz and Dana - each own a different pet: a cat, a dog, a parrot or a hamster. ",
                "Each also grows a different vegetable: leeks, beans, kale or peas. ",
                "The dog owner grows kale. ",
                "Anil owns neither the cat nor the dog. ",
                "Bea grows peas. ",
                "The one who owns the parrot does not grow beans. ",
                "Cruz does not own the dog and does not grow leeks. ",
                "Dana's pet is not the cat. ",
                "Neither Anil nor Bea owns the cat. ",
                "Who grows the leeks? ",
                "Answer with the name only.",
            ),
            "Anil",
        );
    }

    #[test]
    fn which_value_a_person_holds() {
        says(
            concat!(
                "Four neighbours - Anil, Bea, Cruz and Dana - each own a different pet: a cat, a dog, a parrot or a hamster. ",
                "Each also grows a different vegetable: leeks, beans, kale or peas. ",
                "The dog owner grows kale. ",
                "Anil owns neither the cat nor the dog. ",
                "Bea grows peas. ",
                "The one who owns the parrot does not grow beans. ",
                "Cruz does not own the dog and does not grow leeks. ",
                "Dana's pet is not the cat. ",
                "Neither Anil nor Bea owns the cat. ",
                "Which pet does Dana own? ",
                "Reply with just the pet.",
            ),
            "dog",
        );
    }

    #[test]
    fn categories_in_separate_sentences() {
        says_json(
            concat!(
                "Four neighbours - Anil, Bea, Cruz and Dana - each own a different pet: a cat, a dog, a parrot or a hamster. ",
                "Each also grows a different vegetable: leeks, beans, kale or peas. ",
                "The dog owner grows kale. ",
                "Anil owns neither the cat nor the dog. ",
                "Bea grows peas. ",
                "The one who owns the parrot does not grow beans. ",
                "Cruz does not own the dog and does not grow leeks. ",
                "Dana's pet is not the cat. ",
                "Neither Anil nor Bea owns the cat. ",
                "Bea does not own the parrot. ",
                "Who owns which pet? ",
                "Respond with just a JSON object whose keys are the four names and whose values are each one of cat, dog, parrot or hamster.",
            ),
            r#"{"Anil": "parrot", "Bea": "hamster", "Cruz": "cat", "Dana": "dog"}"#,
        );
    }

    #[test]
    fn five_people_with_travel_words() {
        says_json(
            concat!(
                "Ines, Jorn, Kaya, Leif and Mona each travel to school a different way - by bus, by car, by bike, by train or on foot - and each packs a different fruit - a plum, a pear, a fig, a kiwi or a lime. ",
                "Jorn neither drives nor takes the bus. ",
                "Mona does not cycle. ",
                "Ines goes by train. ",
                "The walker packs the fig. ",
                "The bus rider packs neither the plum nor the kiwi. ",
                "Kaya packs the lime. ",
                "The one who drives packs the pear. ",
                "Leif does not pack the plum and does not go on foot. ",
                "Jorn does not cycle. ",
                "How does each person travel to school? ",
                "Reply with only a JSON object whose keys are the five names and whose values are each one of the words bus, car, bike, train or foot.",
            ),
            r#"{"Ines": "train", "Jorn": "foot", "Kaya": "bus", "Leif": "bike", "Mona": "car"}"#,
        );
    }

    #[test]
    fn who_from_travel_grid() {
        says(
            concat!(
                "Ines, Jorn, Kaya, Leif and Mona each travel to school a different way - by bus, by car, by bike, by train or on foot - and each packs a different fruit - a plum, a pear, a fig, a kiwi or a lime. ",
                "Jorn neither drives nor takes the bus. ",
                "Mona does not cycle. ",
                "Ines goes by train. ",
                "The walker packs the fig. ",
                "The bus rider packs neither the plum nor the kiwi. ",
                "Kaya packs the lime. ",
                "The one who drives packs the pear. ",
                "Leif does not pack the plum and does not go on foot. ",
                "Jorn does not cycle. ",
                "Who packs the plum? ",
                "Give just the name.",
            ),
            "Ines",
        );
    }

    #[test]
    fn defers_when_not_determined() {
        defers(concat!(
            "Ines, Jorn, Kaya, Leif and Mona each travel to school a different way - by bus, by car, by bike, by train or on foot - and each packs a different fruit - a plum, a pear, a fig, a kiwi or a lime. ",
            "Jorn neither drives nor takes the bus. ",
            "Mona does not cycle. ",
            "Ines goes by train. ",
            "The walker packs the fig. ",
            "The bus rider packs neither the plum nor the kiwi. ",
            "Kaya packs the lime. ",
            "The one who drives packs the pear. ",
            "Leif does not pack the plum and does not go on foot. ",
            "How does each person travel to school? ",
            "Reply with only a JSON object whose keys are the five names and whose values are each one of the words bus, car, bike, train or foot.",
        ));
    }

    #[test]
    fn defers_on_unknown_clue() {
        defers(concat!(
            "Four neighbours - Anil, Bea, Cruz and Dana - each own a different pet: a cat, a dog, a parrot or a hamster. ",
            "Each also grows a different vegetable: leeks, beans, kale or peas. ",
            "The dog owner grows kale. ",
            "Anil owns neither the cat nor the dog. ",
            "Bea grows peas. ",
            "The one who owns the parrot does not grow beans. ",
            "Cruz does not own the dog and does not grow leeks. ",
            "Dana's pet is not the cat. ",
            "Neither Anil nor Bea owns the cat. ",
            "Dana lives next door to Bea. ",
            "Who grows the leeks? ",
            "Answer with the name only.",
        ));
    }

    #[test]
    fn defers_on_hypothetical() {
        defers(concat!(
            "Four neighbours - Anil, Bea, Cruz and Dana - each own a different pet: a cat, a dog, a parrot or a hamster. ",
            "Each also grows a different vegetable: leeks, beans, kale or peas. ",
            "The dog owner grows kale. ",
            "Anil owns neither the cat nor the dog. ",
            "Bea grows peas. ",
            "The one who owns the parrot does not grow beans. ",
            "Cruz does not own the dog and does not grow leeks. ",
            "Dana's pet is not the cat. ",
            "Neither Anil nor Bea owns the cat. ",
            "Suppose instead that Bea grows kale. ",
            "Who grows the leeks? ",
            "Answer with the name only.",
        ));
    }

    #[test]
    fn defers_on_other_reply_form() {
        defers(concat!(
            "Four neighbours - Anil, Bea, Cruz and Dana - each own a different pet: a cat, a dog, a parrot or a hamster. ",
            "Each also grows a different vegetable: leeks, beans, kale or peas. ",
            "The dog owner grows kale. ",
            "Anil owns neither the cat nor the dog. ",
            "Bea grows peas. ",
            "The one who owns the parrot does not grow beans. ",
            "Cruz does not own the dog and does not grow leeks. ",
            "Dana's pet is not the cat. ",
            "Neither Anil nor Bea owns the cat. ",
            "Who grows the leeks? ",
            "Reply with a full sentence.",
        ));
    }

    #[test]
    fn defers_when_listed_values_are_incomplete() {
        defers(concat!(
            "Ines, Jorn, Kaya, Leif and Mona each travel to school a different way - by bus, by car, by bike, by train or on foot - and each packs a different fruit - a plum, a pear, a fig, a kiwi or a lime. ",
            "Jorn neither drives nor takes the bus. ",
            "Mona does not cycle. ",
            "Ines goes by train. ",
            "The walker packs the fig. ",
            "The bus rider packs neither the plum nor the kiwi. ",
            "Kaya packs the lime. ",
            "The one who drives packs the pear. ",
            "Leif does not pack the plum and does not go on foot. ",
            "Jorn does not cycle. ",
            "How does each person travel to school? ",
            "Reply with only a JSON object whose keys are the five names and whose values are each one of the words bus, car, bike or train.",
        ));
    }

    #[test]
    fn defers_on_contradiction() {
        defers(concat!(
            "Four neighbours - Anil, Bea, Cruz and Dana - each own a different pet: a cat, a dog, a parrot or a hamster. ",
            "Each also grows a different vegetable: leeks, beans, kale or peas. ",
            "The dog owner grows kale. ",
            "Anil owns neither the cat nor the dog. ",
            "Bea grows peas. ",
            "The one who owns the parrot does not grow beans. ",
            "Cruz does not own the dog and does not grow leeks. ",
            "Dana's pet is not the cat. ",
            "Neither Anil nor Bea owns the cat. ",
            "Bea grows kale. ",
            "Who grows the leeks? ",
            "Answer with the name only.",
        ));
    }
}

mod row {
    use super::*;

    #[test]
    fn four_places_in_order() {
        says_json(
            concat!(
                "Four desks in a row are numbered 1 to 4 from left to right. ",
                "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
                "Nora's desk is immediately to the left of the desk holding the globe. ",
                "The fern is in desk 1. ",
                "Milo's desk is at the right end of the row. ",
                "Otis does not have the fern. ",
                "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
                "The clock is in a higher-numbered desk than the stapler. ",
                "Otis's desk is directly next to Lena's. ",
                "Who has which desk? ",
                "Reply with only a JSON array of the four names in desk order from 1 to 4.",
            ),
            r#"["Lena", "Otis", "Nora", "Milo"]"#,
        );
    }

    #[test]
    fn who_has_an_item() {
        says(
            concat!(
                "Four desks in a row are numbered 1 to 4 from left to right. ",
                "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
                "Nora's desk is immediately to the left of the desk holding the globe. ",
                "The fern is in desk 1. ",
                "Milo's desk is at the right end of the row. ",
                "Otis does not have the fern. ",
                "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
                "The clock is in a higher-numbered desk than the stapler. ",
                "Otis's desk is directly next to Lena's. ",
                "Who has the clock? ",
                "Answer with the name only.",
            ),
            "Nora",
        );
    }

    #[test]
    fn which_number_someone_has() {
        says(
            concat!(
                "Four desks in a row are numbered 1 to 4 from left to right. ",
                "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
                "Nora's desk is immediately to the left of the desk holding the globe. ",
                "The fern is in desk 1. ",
                "Milo's desk is at the right end of the row. ",
                "Otis does not have the fern. ",
                "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
                "The clock is in a higher-numbered desk than the stapler. ",
                "Otis's desk is directly next to Lena's. ",
                "Which desk is Otis's? ",
                "Reply with just the desk number.",
            ),
            "2",
        );
    }

    #[test]
    fn five_places_without_items() {
        says_json(
            concat!(
                "Five huts in a row are numbered 1 to 5 from left to right. ",
                "Aron, Bela, Caio, Dita and Emil have one hut each. ",
                "There are exactly two huts between Aron's hut and Emil's hut. ",
                "Bela's hut is not next to Caio's. ",
                "Dita's hut is in the middle of the row. ",
                "Aron's hut is somewhere to the left of Bela's. ",
                "Emil's hut is not at either end of the row. ",
                "Caio's hut number is higher than Emil's. ",
                "Who has which hut? ",
                "Give just a JSON array of the five names in hut order from 1 to 5.",
            ),
            r#"["Aron", "Bela", "Dita", "Emil", "Caio"]"#,
        );
    }

    #[test]
    fn six_places_in_order() {
        says_json(
            concat!(
                "Six sheds in a row are numbered 1 to 6 from left to right. ",
                "Gwen, Hugo, Iris, Jack, Kira and Luca have one shed each, and each shed holds one different tool: a drill, a saw, a rake, a hose, an axe or a vise. ",
                "Gwen's shed is at one end of the row. ",
                "Iris's shed is to the left of Hugo's, with at least two sheds between them. ",
                "Jack's shed number is even, and his shed holds neither the hose nor the vise. ",
                "Kira's shed is next to Luca's. ",
                "The rake is in shed 4. ",
                "Luca's shed is immediately to the right of the shed holding the saw. ",
                "The axe is in a shed directly next to Gwen's. ",
                "The drill is in a lower-numbered shed than the hose. ",
                "Iris has the vise. ",
                "Kira's shed is immediately to the left of Luca's. ",
                "Jack does not have the rake. ",
                "Hugo has the axe or the hose. ",
                "Who has which shed? ",
                "Reply with only a JSON array of the six names in shed order from 1 to 6.",
            ),
            r#"["Iris", "Jack", "Kira", "Luca", "Hugo", "Gwen"]"#,
        );
    }

    #[test]
    fn six_places_one_owner() {
        says(
            concat!(
                "Six sheds in a row are numbered 1 to 6 from left to right. ",
                "Gwen, Hugo, Iris, Jack, Kira and Luca have one shed each, and each shed holds one different tool: a drill, a saw, a rake, a hose, an axe or a vise. ",
                "Gwen's shed is at one end of the row. ",
                "Iris's shed is to the left of Hugo's, with at least two sheds between them. ",
                "Jack's shed number is even, and his shed holds neither the hose nor the vise. ",
                "Kira's shed is next to Luca's. ",
                "The rake is in shed 4. ",
                "Luca's shed is immediately to the right of the shed holding the saw. ",
                "The axe is in a shed directly next to Gwen's. ",
                "The drill is in a lower-numbered shed than the hose. ",
                "Iris has the vise. ",
                "Kira's shed is immediately to the left of Luca's. ",
                "Jack does not have the rake. ",
                "Hugo has the axe or the hose. ",
                "Who has the rake? ",
                "Reply with the name only.",
            ),
            "Luca",
        );
    }

    #[test]
    fn defers_when_not_determined() {
        defers(concat!(
            "Five huts in a row are numbered 1 to 5 from left to right. ",
            "Aron, Bela, Caio, Dita and Emil have one hut each. ",
            "There are exactly two huts between Aron's hut and Emil's hut. ",
            "Bela's hut is not next to Caio's. ",
            "Dita's hut is in the middle of the row. ",
            "Who has which hut? ",
            "Give just a JSON array of the five names in hut order from 1 to 5.",
        ));
    }

    #[test]
    fn defers_on_bare_left_of() {
        defers(concat!(
            "Four desks in a row are numbered 1 to 4 from left to right. ",
            "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
            "Nora's desk is immediately to the left of the desk holding the globe. ",
            "The fern is in desk 1. ",
            "Milo's desk is at the right end of the row. ",
            "Otis does not have the fern. ",
            "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
            "The clock is in a higher-numbered desk than the stapler. ",
            "Otis's desk is directly next to Lena's. ",
            "Nora's desk is to the left of Milo's. ",
            "Who has which desk? ",
            "Reply with only a JSON array of the four names in desk order from 1 to 4.",
        ));
    }

    #[test]
    fn defers_on_hypothetical() {
        defers(concat!(
            "Four desks in a row are numbered 1 to 4 from left to right. ",
            "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
            "Nora's desk is immediately to the left of the desk holding the globe. ",
            "The fern is in desk 1. ",
            "Milo's desk is at the right end of the row. ",
            "Otis does not have the fern. ",
            "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
            "The clock is in a higher-numbered desk than the stapler. ",
            "Otis's desk is directly next to Lena's. ",
            "If Milo's desk were at the left end instead, who would have which desk? ",
            "Reply with only a JSON array of the four names in desk order from 1 to 4.",
        ));
    }

    #[test]
    fn defers_on_reversed_order_reply() {
        defers(concat!(
            "Four desks in a row are numbered 1 to 4 from left to right. ",
            "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
            "Nora's desk is immediately to the left of the desk holding the globe. ",
            "The fern is in desk 1. ",
            "Milo's desk is at the right end of the row. ",
            "Otis does not have the fern. ",
            "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
            "The clock is in a higher-numbered desk than the stapler. ",
            "Otis's desk is directly next to Lena's. ",
            "Who has which desk? ",
            "Reply with only a JSON array of the four names in reverse desk order.",
        ));
    }

    #[test]
    fn defers_on_number_outside_the_row() {
        defers(concat!(
            "Four desks in a row are numbered 1 to 4 from left to right. ",
            "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
            "Nora's desk is immediately to the left of the desk holding the globe. ",
            "The fern is in desk 1. ",
            "Milo's desk is at the right end of the row. ",
            "Otis does not have the fern. ",
            "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
            "The clock is in a higher-numbered desk than the stapler. ",
            "Otis's desk is directly next to Lena's. ",
            "The globe is not in desk 6. ",
            "Who has which desk? ",
            "Reply with only a JSON array of the four names in desk order from 1 to 4.",
        ));
    }

    #[test]
    fn defers_on_unknown_clue() {
        defers(concat!(
            "Four desks in a row are numbered 1 to 4 from left to right. ",
            "Lena, Milo, Nora and Otis have one desk each, and each desk holds one different item: a stapler, a globe, a clock or a fern. ",
            "Nora's desk is immediately to the left of the desk holding the globe. ",
            "The fern is in desk 1. ",
            "Milo's desk is at the right end of the row. ",
            "Otis does not have the fern. ",
            "Lena's desk number is odd, and her desk holds neither the globe nor the stapler. ",
            "The clock is in a higher-numbered desk than the stapler. ",
            "Otis's desk is directly next to Lena's. ",
            "Lena dislikes ferns. ",
            "Who has which desk? ",
            "Reply with only a JSON array of the four names in desk order from 1 to 4.",
        ));
    }
}

mod race {
    use super::*;

    #[test]
    fn asked_place() {
        says(
            concat!(
                "Five cyclists - Odile, Piet, Quon, Rafe and Suki - completed a race without ties. ",
                "Piet finished immediately behind Suki. ",
                "Quon finished two places ahead of Rafe. ",
                "Odile was not first. ",
                "Suki beat Quon. ",
                "Who finished fourth? ",
                "Reply with one name.",
            ),
            "Odile",
        );
    }

    #[test]
    fn whole_order() {
        says_json(
            concat!(
                "Five cyclists - Odile, Piet, Quon, Rafe and Suki - completed a race without ties. ",
                "Piet finished immediately behind Suki. ",
                "Quon finished two places ahead of Rafe. ",
                "Odile was not first. ",
                "Suki beat Quon. ",
                "Give just a JSON array of the five names in finishing order, first place to last.",
            ),
            r#"["Suki", "Piet", "Quon", "Odile", "Rafe"]"#,
        );
    }

    #[test]
    fn names_only_in_clues() {
        says(
            concat!(
                "Four rowers finished the race with no ties. ",
                "Zane came in ahead of Yuri. ",
                "Xena finished after Yuri but before Walt. ",
                "Who came last? ",
                "Answer with the name alone.",
            ),
            "Walt",
        );
    }

    #[test]
    fn seven_runners() {
        says_json(
            concat!(
                "Seven sprinters - Alba, Bryce, Cato, Demi, Enzo, Flora and Gael - ran a race with no ties. ",
                "Exactly two sprinters finished between Alba and Gael. ",
                "Bryce finished in the place immediately before Cato. ",
                "Demi finished fourth. ",
                "Enzo finished ahead of Alba but behind Flora. ",
                "Gael was not last. ",
                "Demi finished ahead of Cato, and Gael did not win. ",
                "Alba did not finish last. ",
                "Reply with only a JSON array of the seven names in finishing order, first place to last.",
            ),
            r#"["Flora", "Gael", "Enzo", "Demi", "Alba", "Bryce", "Cato"]"#,
        );
    }

    #[test]
    fn defers_when_not_determined() {
        defers(concat!(
            "Four rowers finished the race with no ties. ",
            "Zane came in ahead of Yuri. ",
            "Xena finished after Yuri. ",
            "Who came last? ",
            "Answer with the name alone.",
        ));
    }

    #[test]
    fn defers_on_hypothetical() {
        defers(concat!(
            "Five cyclists - Odile, Piet, Quon, Rafe and Suki - completed a race without ties. ",
            "Piet finished immediately behind Suki. ",
            "Quon finished two places ahead of Rafe. ",
            "Odile was not first. ",
            "Suki beat Quon. ",
            "What if Odile had been first? ",
            "Who finished fourth? ",
            "Reply with one name.",
        ));
    }

    #[test]
    fn defers_on_unknown_place_phrase() {
        defers(concat!(
            "Five cyclists - Odile, Piet, Quon, Rafe and Suki - completed a race without ties. ",
            "Piet finished immediately behind Suki. ",
            "Quon finished two places ahead of Rafe. ",
            "Odile was not first. ",
            "Suki beat Quon. ",
            "Who finished second to last? ",
            "Reply with one name.",
        ));
    }

    #[test]
    fn defers_when_count_and_names_disagree() {
        defers(concat!(
            "Six cyclists - Odile, Piet, Quon, Rafe and Suki - completed a race without ties. ",
            "Piet finished immediately behind Suki. ",
            "Quon finished two places ahead of Rafe. ",
            "Odile was not first. ",
            "Suki beat Quon. ",
            "Who finished fourth? ",
            "Reply with one name.",
        ));
    }

    #[test]
    fn defers_on_alphabetical_reply() {
        defers(concat!(
            "Five cyclists - Odile, Piet, Quon, Rafe and Suki - completed a race without ties. ",
            "Piet finished immediately behind Suki. ",
            "Quon finished two places ahead of Rafe. ",
            "Odile was not first. ",
            "Suki beat Quon. ",
            "Give just a JSON array of the five names in alphabetical order.",
        ));
    }

    #[test]
    fn defers_on_unknown_clue() {
        defers(concat!(
            "Five cyclists - Odile, Piet, Quon, Rafe and Suki - completed a race without ties. ",
            "Piet finished immediately behind Suki. ",
            "Quon finished two places ahead of Rafe. ",
            "Odile was not first. ",
            "Suki beat Quon. ",
            "Rafe trained harder than Suki. ",
            "Who finished fourth? ",
            "Reply with one name.",
        ));
    }
}

mod ring {
    use super::*;

    #[test]
    fn neighbour_question_five_seats() {
        says(
            concat!(
                "Five cousins sit at equal intervals around a round table. ",
                "Abe sits immediately clockwise from Bo. ",
                "Cy is not next to Abe. ",
                "Di sits immediately anticlockwise from Cy. ",
                "Eve and Bo sit next to each other. ",
                "Who sits immediately anticlockwise from Bo? ",
                "Reply with the name only.",
            ),
            "Eve",
        );
    }

    #[test]
    fn seats_counted_clockwise() {
        says(
            concat!(
                "Five cousins sit at equal intervals around a round table. ",
                "Abe sits immediately clockwise from Bo. ",
                "Cy is not next to Abe. ",
                "Di sits immediately anticlockwise from Cy. ",
                "Eve and Bo sit next to each other. ",
                "Who sits two seats clockwise from Eve? ",
                "Reply with the name only.",
            ),
            "Abe",
        );
    }

    #[test]
    fn anticlockwise_listing() {
        says_json(
            concat!(
                "Six guests - Hana, Imre, Juno, Kofi, Lars and Mei - sit in six evenly spaced seats around a circular table, all facing the centre. ",
                "Hana and Kofi sit opposite each other. ",
                "Juno sits between Hana and Lars. ",
                "Mei is in the seat immediately clockwise from Imre. ",
                "Imre does not sit next to Hana. ",
                "Starting with Kofi and going anticlockwise round the table, who sits where? ",
                "Give just a JSON array of the six names in that order.",
            ),
            r#"["Kofi", "Lars", "Juno", "Hana", "Mei", "Imre"]"#,
        );
    }

    #[test]
    fn opposite_question() {
        says(
            concat!(
                "Six guests - Hana, Imre, Juno, Kofi, Lars and Mei - sit in six evenly spaced seats around a circular table, all facing the centre. ",
                "Hana and Kofi sit opposite each other. ",
                "Juno sits between Hana and Lars. ",
                "Mei is in the seat immediately clockwise from Imre. ",
                "Imre does not sit next to Hana. ",
                "Who sits directly opposite Mei? ",
                "Give just one name.",
            ),
            "Lars",
        );
    }

    #[test]
    fn four_seats() {
        says_json(
            concat!(
                "Four players sit at equal intervals around a round table. ",
                "Sam sits immediately clockwise from Rosa. ",
                "Uli is not immediately clockwise from Sam, and Tia sits opposite Rosa. ",
                "Starting with Rosa and going clockwise around the table, who sits where? ",
                "Reply with only a JSON array of the four names in that order.",
            ),
            r#"["Rosa", "Sam", "Tia", "Uli"]"#,
        );
    }

    #[test]
    fn defers_on_mirror_image() {
        defers(concat!(
            "Six guests - Hana, Imre, Juno, Kofi, Lars and Mei - sit in six evenly spaced seats around a circular table, all facing the centre. ",
            "Hana and Kofi sit opposite each other. ",
            "Juno sits between Hana and Lars. ",
            "Imre does not sit next to Hana. ",
            "Starting with Kofi and going clockwise round the table, who sits where? ",
            "Give just a JSON array of the six names in that order.",
        ));
    }

    #[test]
    fn defers_on_left_and_right() {
        defers(concat!(
            "Six guests - Hana, Imre, Juno, Kofi, Lars and Mei - sit in six evenly spaced seats around a circular table, all facing the centre. ",
            "Hana and Kofi sit opposite each other. ",
            "Juno sits between Hana and Lars. ",
            "Mei is in the seat immediately clockwise from Imre. ",
            "Imre does not sit next to Hana. ",
            "Lars sits immediately to the left of Juno. ",
            "Who sits directly opposite Mei? ",
            "Give just one name.",
        ));
    }

    #[test]
    fn defers_on_question_with_two_answers() {
        defers(concat!(
            "Six guests - Hana, Imre, Juno, Kofi, Lars and Mei - sit in six evenly spaced seats around a circular table, all facing the centre. ",
            "Hana and Kofi sit opposite each other. ",
            "Juno sits between Hana and Lars. ",
            "Mei is in the seat immediately clockwise from Imre. ",
            "Imre does not sit next to Hana. ",
            "Who sits next to Hana? ",
            "Give just one name.",
        ));
    }

    #[test]
    fn defers_on_hypothetical_swap() {
        defers(concat!(
            "Six guests - Hana, Imre, Juno, Kofi, Lars and Mei - sit in six evenly spaced seats around a circular table, all facing the centre. ",
            "Hana and Kofi sit opposite each other. ",
            "Juno sits between Hana and Lars. ",
            "Mei is in the seat immediately clockwise from Imre. ",
            "Imre does not sit next to Hana. ",
            "Hana and Mei then swap seats. ",
            "Who sits directly opposite Mei? ",
            "Give just one name.",
        ));
    }

    #[test]
    fn defers_on_opposite_with_odd_seats() {
        defers(concat!(
            "Five cousins sit at equal intervals around a round table. ",
            "Abe sits immediately clockwise from Bo. ",
            "Cy is not next to Abe. ",
            "Di sits immediately anticlockwise from Cy. ",
            "Eve sits opposite Bo. ",
            "Who sits immediately anticlockwise from Bo? ",
            "Reply with the name only.",
        ));
    }
}

mod kinds {
    use super::*;

    #[test]
    fn four_people_other_role_words() {
        says_json(
            concat!(
                "Each of four villagers is either a saint, who always tells the truth, or a rogue, who always lies. ",
                r#"Pax says: "Quill is a rogue." "#,
                r#"Quill says: "Pax and Sol are different kinds." "#,
                r#"Roz says: "Quill and I are both rogues." "#,
                r#"Sol says: "Exactly two of us are saints." "#,
                "Who are the rogues? ",
                "Reply with only a JSON array of the rogues' names in alphabetical order.",
            ),
            r#"["Pax", "Roz"]"#,
        );
    }

    #[test]
    fn six_people_roles_swapped() {
        says_json(
            concat!(
                "Each of six islanders is either a knave, whose every statement is false, or a knight, whose every statement is true. ",
                r#"Vera says: "Milo and Zed are both knaves." "#,
                r#"Milo says: "Vera is the same kind as me." "#,
                r#"Zed says: "Exactly three of us six are knaves." "#,
                r#"Bryn says: "Odo is a knight." "#,
                r#"Odo says: "Zed is a knave and Milo is a knave." "#,
                r#"Fenn says: "Bryn and Zed are different kinds." "#,
                "Which of the six are knights? ",
                "Reply with only a JSON array of the knights' names in alphabetical order.",
            ),
            r#"["Bryn", "Fenn", "Odo", "Vera"]"#,
        );
    }

    #[test]
    fn counting_one_kind() {
        says(
            concat!(
                "Each of six islanders is either a knave, whose every statement is false, or a knight, whose every statement is true. ",
                r#"Vera says: "Milo and Zed are both knaves." "#,
                r#"Milo says: "Vera is the same kind as me." "#,
                r#"Zed says: "Exactly three of us six are knaves." "#,
                r#"Bryn says: "Odo is a knight." "#,
                r#"Odo says: "Zed is a knave and Milo is a knave." "#,
                r#"Fenn says: "Bryn and Zed are different kinds." "#,
                "How many of the six are knaves? ",
                "Reply with digits only.",
            ),
            "2",
        );
    }

    #[test]
    fn three_people() {
        says_json(
            concat!(
                "Each of three guards is either a truth-teller, whose statements are always true, or a liar, whose statements are always false. ",
                r#"Ivy says: "Gil is a liar." "#,
                r#"Gil says: "Exactly one of us is a truth-teller." "#,
                r#"Hod says: "Ivy and I are the same type." "#,
                "Which of the three are liars? ",
                "Give just a JSON array of the liars' names in alphabetical order.",
            ),
            r#"["Gil"]"#,
        );
    }

    #[test]
    fn defers_when_not_determined() {
        defers(concat!(
            "Each of three guards is either a truth-teller, whose statements are always true, or a liar, whose statements are always false. ",
            r#"Ivy says: "Gil is a liar." "#,
            r#"Gil says: "Ivy is a liar." "#,
            r#"Hod says: "Ivy and I are the same type." "#,
            "Which of the three are liars? ",
            "Give just a JSON array of the liars' names in alphabetical order.",
        ));
    }

    #[test]
    fn defers_when_or_could_be_read_two_ways() {
        defers(concat!(
            "Each of six islanders is either a knave, whose every statement is false, or a knight, whose every statement is true. ",
            r#"Vera says: "Milo and Zed are both knaves." "#,
            r#"Milo says: "Vera is the same kind as me." "#,
            r#"Zed says: "Exactly three of us six are knaves." "#,
            r#"Bryn says: "Odo is a knight." "#,
            r#"Odo says: "Fenn is a knave or Vera is a knight." "#,
            r#"Fenn says: "Bryn and Zed are different kinds." "#,
            "Which of the six are knights? ",
            "Reply with only a JSON array of the knights' names in alphabetical order.",
        ));
    }

    #[test]
    fn defers_on_conditional_statement() {
        defers(concat!(
            "Each of three guards is either a truth-teller, whose statements are always true, or a liar, whose statements are always false. ",
            r#"Ivy says: "If Gil is a liar then Hod is a liar." "#,
            r#"Gil says: "Exactly one of us is a truth-teller." "#,
            r#"Hod says: "Ivy and I are the same type." "#,
            "Which of the three are liars? ",
            "Give just a JSON array of the liars' names in alphabetical order.",
        ));
    }

    #[test]
    fn defers_on_speaking_order_reply() {
        defers(concat!(
            "Each of three guards is either a truth-teller, whose statements are always true, or a liar, whose statements are always false. ",
            r#"Ivy says: "Gil is a liar." "#,
            r#"Gil says: "Exactly one of us is a truth-teller." "#,
            r#"Hod says: "Ivy and I are the same type." "#,
            "Which of the three are liars? ",
            "Give just a JSON array of the liars' names in the order they spoke.",
        ));
    }

    #[test]
    fn defers_on_extra_fact() {
        defers(concat!(
            "Each of three guards is either a truth-teller, whose statements are always true, or a liar, whose statements are always false. ",
            r#"Ivy says: "Gil is a liar." "#,
            r#"Gil says: "Exactly one of us is a truth-teller." "#,
            r#"Hod says: "Ivy and I are the same type." "#,
            "Hod is the tallest. ",
            "Which of the three are liars? ",
            "Give just a JSON array of the liars' names in alphabetical order.",
        ));
    }
}

mod culprit {
    use super::*;

    #[test]
    fn four_people_statement_about_a_statement() {
        says(
            concat!(
                "Exactly one of four interns - Wes, Xia, Yan and Zoe - broke the printer. ",
                r#"Wes says: "It was Xia." "#,
                r#"Xia says: "It was not me." "#,
                r#"Yan says: "It was Wes or Zoe." "#,
                r#"Zoe says: "Wes is telling the truth." "#,
                "Exactly one of these four statements is true and the other three are false. ",
                "Who broke the printer? ",
                "Answer with the name only.",
            ),
            "Yan",
        );
    }

    #[test]
    fn six_people_other_wordings() {
        says(
            concat!(
                "Exactly one of six campers - Ravi, Sade, Tom, Uma, Vik and Wren - ate the last biscuit. ",
                r#"Ravi says: "I didn't do it." "#,
                r#"Sade says: "Tom did it." "#,
                r#"Tom says: "It was Sade, Uma or Wren." "#,
                r#"Uma says: "It wasn't me." "#,
                r#"Vik says: "It was neither me nor Ravi." "#,
                r#"Wren says: "I did it." "#,
                "Only one of the statements is true. ",
                "Who ate the last biscuit? ",
                "Reply with just the name.",
            ),
            "Ravi",
        );
    }

    #[test]
    fn count_of_false_statements_first() {
        says(
            concat!(
                "One of Ned, Olga and Pim left the gate open. ",
                "Exactly two of the three statements are false. ",
                r#"Ned says: "Olga did it." "#,
                r#"Olga says: "Ned is lying." "#,
                r#"Pim says: "It was not Olga." "#,
                "Who left the gate open? ",
                "Answer with the name only.",
            ),
            "Olga",
        );
    }

    #[test]
    fn defers_when_not_determined() {
        defers(concat!(
            "Exactly one of four interns - Wes, Xia, Yan and Zoe - broke the printer. ",
            r#"Wes says: "It was Xia." "#,
            r#"Xia says: "It was not me." "#,
            r#"Yan says: "It was Wes or Zoe." "#,
            r#"Zoe says: "It was not Wes." "#,
            "Exactly two of these four statements are true and the other two are false. ",
            "Who broke the printer? ",
            "Answer with the name only.",
        ));
    }

    #[test]
    fn defers_without_a_count_of_true_statements() {
        defers(concat!(
            "Exactly one of four interns - Wes, Xia, Yan and Zoe - broke the printer. ",
            r#"Wes says: "It was Xia." "#,
            r#"Xia says: "It was not me." "#,
            r#"Yan says: "It was Wes or Zoe." "#,
            r#"Zoe says: "Wes is telling the truth." "#,
            "Who broke the printer? ",
            "Answer with the name only.",
        ));
    }

    #[test]
    fn defers_on_at_least() {
        defers(concat!(
            "Exactly one of four interns - Wes, Xia, Yan and Zoe - broke the printer. ",
            r#"Wes says: "It was Xia." "#,
            r#"Xia says: "It was not me." "#,
            r#"Yan says: "It was Wes or Zoe." "#,
            r#"Zoe says: "Wes is telling the truth." "#,
            "At least one of these four statements is true. ",
            "Who broke the printer? ",
            "Answer with the name only.",
        ));
    }

    #[test]
    fn defers_on_other_question() {
        defers(concat!(
            "Exactly one of four interns - Wes, Xia, Yan and Zoe - broke the printer. ",
            r#"Wes says: "It was Xia." "#,
            r#"Xia says: "It was not me." "#,
            r#"Yan says: "It was Wes or Zoe." "#,
            r#"Zoe says: "Wes is telling the truth." "#,
            "Exactly one of these four statements is true and the other three are false. ",
            "Who is telling the truth? ",
            "Answer with the name only.",
        ));
    }

    #[test]
    fn defers_on_hypothetical() {
        defers(concat!(
            "Exactly one of four interns - Wes, Xia, Yan and Zoe - broke the printer. ",
            r#"Wes says: "It was Xia." "#,
            r#"Xia says: "It was not me." "#,
            r#"Yan says: "It was Wes or Zoe." "#,
            r#"Zoe says: "Wes is telling the truth." "#,
            "Exactly one of these four statements is true and the other three are false. ",
            "Suppose Zoe had said nothing. ",
            "Who broke the printer? ",
            "Answer with the name only.",
        ));
    }
}

mod league {
    use super::*;

    #[test]
    fn drawn_match() {
        says(
            concat!(
                "Four clubs - Falcons, Geckos, Herons and Ibises - each played every other club exactly once. ",
                "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
                "The final totals were Falcons 9, Geckos 4, Herons 2 and Ibises 1. ",
                "What was the outcome of the match between Herons and Ibises? ",
                "Reply with the winning team's name only, or with the single word draw.",
            ),
            "draw",
        );
    }

    #[test]
    fn won_match() {
        says(
            concat!(
                "Four clubs - Falcons, Geckos, Herons and Ibises - each played every other club exactly once. ",
                "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
                "The final totals were Falcons 9, Geckos 4, Herons 2 and Ibises 1. ",
                "What was the result of the game between Ibises and Geckos? ",
                "Reply with the winning team's name only, or with the single word draw.",
            ),
            "Geckos",
        );
    }

    #[test]
    fn number_of_draws() {
        says(
            concat!(
                "Four clubs - Falcons, Geckos, Herons and Ibises - each played every other club exactly once. ",
                "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
                "The final totals were Falcons 9, Geckos 4, Herons 2 and Ibises 1. ",
                "How many matches ended in a draw? ",
                "Reply with digits only.",
            ),
            "2",
        );
    }

    #[test]
    fn five_teams_two_points_a_win() {
        says(
            concat!(
                "Five teams - Jays, Kites, Larks, Moths and Newts - each played every other team exactly once. ",
                "A win is worth 2 points, a draw gives each team 1 point, and a defeat is worth nothing. ",
                "The final standings were Jays 8, Kites 5, Larks 4, Moths 2 and Newts 1. ",
                "How many matches did Jays win? ",
                "Reply with digits only.",
            ),
            "4",
        );
    }

    #[test]
    fn results_given_outright() {
        says(
            concat!(
                "Five teams - Jays, Kites, Larks, Moths and Newts - each played every other team exactly once. ",
                "A win is worth 2 points, a draw gives each team 1 point, and a defeat is worth nothing. ",
                "The final standings were Jays 8, Kites 5, Larks 4, Moths 2 and Newts 1. ",
                "Kites beat Larks. ",
                "Moths drew with Newts. ",
                "What was the outcome of the match between Kites and Moths? ",
                "Reply with the winning team's name only, or with the single word draw.",
            ),
            "draw",
        );
    }

    #[test]
    fn stated_number_of_draws() {
        says(
            concat!(
                "Five teams - Jays, Kites, Larks, Moths and Newts - each played every other team exactly once. ",
                "A win is worth 2 points, a draw gives each team 1 point, and a defeat is worth nothing. ",
                "The final standings were Jays 8, Kites 5, Larks 4, Moths 2 and Newts 1. ",
                "Exactly one match was drawn. ",
                "What was the outcome of the match between Newts and Moths? ",
                "Reply with the winning team's name only, or with the single word draw.",
            ),
            "Moths",
        );
    }

    #[test]
    fn three_teams_reordered_totals() {
        says(
            concat!(
                "Three sides - Otters, Pumas and Quails - each played every other side exactly once. ",
                "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
                "The final totals were Pumas 4, Quails 0 and Otters 4. ",
                "Who won the match between Pumas and Otters? ",
                "Reply with the winner's name only, or with the single word draw.",
            ),
            "draw",
        );
    }

    #[test]
    fn defers_when_not_determined() {
        defers(concat!(
            "Five teams - Jays, Kites, Larks, Moths and Newts - each played every other team exactly once. ",
            "A win is worth 2 points, a draw gives each team 1 point, and a defeat is worth nothing. ",
            "The final standings were Jays 8, Kites 5, Larks 4, Moths 2 and Newts 1. ",
            "What was the outcome of the match between Kites and Larks? ",
            "Reply with the winning team's name only, or with the single word draw.",
        ));
    }

    #[test]
    fn defers_on_cycle() {
        defers(concat!(
            "Three sides - Otters, Pumas and Quails - each played every other side exactly once. ",
            "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
            "The final totals were Pumas 3, Quails 3 and Otters 3. ",
            "Who won the match between Pumas and Otters? ",
            "Reply with the winner's name only, or with the single word draw.",
        ));
    }

    #[test]
    fn defers_on_unknown_clue() {
        defers(concat!(
            "Five teams - Jays, Kites, Larks, Moths and Newts - each played every other team exactly once. ",
            "A win is worth 2 points, a draw gives each team 1 point, and a defeat is worth nothing. ",
            "The final standings were Jays 8, Kites 5, Larks 4, Moths 2 and Newts 1. ",
            "Kites beat Larks. ",
            "No other match was drawn. ",
            "What was the outcome of the match between Kites and Moths? ",
            "Reply with the winning team's name only, or with the single word draw.",
        ));
    }

    #[test]
    fn defers_on_two_meetings() {
        defers(concat!(
            "Four clubs - Falcons, Geckos, Herons and Ibises - each played every other club exactly twice. ",
            "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
            "The final totals were Falcons 9, Geckos 4, Herons 2 and Ibises 1. ",
            "What was the outcome of the match between Herons and Ibises? ",
            "Reply with the winning team's name only, or with the single word draw.",
        ));
    }

    #[test]
    fn defers_on_impossible_totals() {
        defers(concat!(
            "Four clubs - Falcons, Geckos, Herons and Ibises - each played every other club exactly once. ",
            "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
            "The final totals were Falcons 8, Geckos 4, Herons 2 and Ibises 1. ",
            "What was the outcome of the match between Herons and Ibises? ",
            "Reply with the winning team's name only, or with the single word draw.",
        ));
    }

    #[test]
    fn defers_when_reply_has_no_word_for_a_draw() {
        defers(concat!(
            "Four clubs - Falcons, Geckos, Herons and Ibises - each played every other club exactly once. ",
            "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
            "The final totals were Falcons 9, Geckos 4, Herons 2 and Ibises 1. ",
            "What was the outcome of the match between Herons and Ibises? ",
            "Reply with the winning team's name only.",
        ));
    }

    #[test]
    fn defers_on_hypothetical() {
        defers(concat!(
            "Four clubs - Falcons, Geckos, Herons and Ibises - each played every other club exactly once. ",
            "A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. ",
            "The final totals were Falcons 9, Geckos 4, Herons 2 and Ibises 1. ",
            "If Geckos had beaten Falcons instead, what would the outcome of the match between Herons and Ibises have been? ",
            "Reply with the winning team's name only, or with the single word draw.",
        ));
    }
}
