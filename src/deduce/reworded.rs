//! The puzzles of `tests.rs` told in other people's words: third-person
//! wording, new values, new clue forms. Each tool also gets sentences it
//! must refuse now that it reads more loosely: an added rule, a changed
//! rule word, a number it has no use for, a hypothetical.

use super::tests::{defers, says, says_json};

mod grid_reworded {
    use super::*;

    #[test]
    fn value_asked_three_categories() {
        says(
            concat!(
                "Three musicians - Rosa, Sven and Tilda - each play a different instrument (oboe, viola or tuba), each wear a different colour of hat (red, grey or pink) and each cook a different dish (pie, stew or rice). ",
                "The tuba player wears the grey hat. ",
                "Rosa cooks stew. ",
                "Whoever cooks pie does not play the oboe. ",
                "Sven's hat is neither grey nor pink. ",
                "Tilda is not the one who plays the tuba. ",
                "The musician in the pink hat cooks rice. ",
                "Which dish does Tilda cook? ",
                "Reply with just the dish.",
            ),
            "rice",
        );
    }

    #[test]
    fn lists_after_colons_and_passive_clues() {
        says_json(
            concat!(
                "At a bake sale, four volunteers (Nia, Omar, Pavel and Quinn) each baked a different treat: scones, brownies, flapjacks or muffins. ",
                "Each of them also wore a different coloured apron: red, green, blue or white. ",
                "The volunteer in the green apron baked the muffins. ",
                "Nia's apron was not blue, and she did not bake the scones. ",
                "The one with the red apron is Omar. ",
                "Pavel baked either the brownies or the flapjacks. ",
                "The brownies were baked by the person wearing the white apron. ",
                "Omar did not bake the flapjacks. ",
                "The flapjacks were not baked by Pavel. ",
                "What did each volunteer bake? ",
                "Reply with a JSON object mapping every volunteer's name to their treat.",
            ),
            r#"{"Nia": "muffins", "Omar": "scones", "Pavel": "brownies", "Quinn": "flapjacks"}"#,
        );
    }

    #[test]
    fn people_and_values_in_their_own_sentence() {
        says(
            concat!(
                "Five pupils have each joined a different club. ",
                "The pupils are Edda, Faro, Gwen, Hugo and Iris, and the clubs are chess, drama, choir, rugby and debate. ",
                "Edda joined neither chess nor rugby. ",
                "Faro is in the choir. ",
                "Gwen did not join drama, debate or rugby. ",
                "Iris is not in drama, and the pupil in the rugby club is not Iris. ",
                "Who is in the debate club? ",
                "Reply with just that pupil's name.",
            ),
            "Iris",
        );
    }

    #[test]
    fn two_word_verbs_and_day_names() {
        says_json(
            concat!(
                "Four keepers at a zoo - Alma, Boris, Chika and Davide - each look after a different group of animals (lions, otters, owls or zebras), and each has a different day off (monday, tuesday, friday or sunday). ",
                "The keeper who looks after the owls has friday off. ",
                "Alma looks after neither the lions nor the zebras. ",
                "Boris's day off is monday. ",
                "The lions are looked after by the keeper whose day off is sunday. ",
                "Chika does not look after the owls. ",
                "Boris does not look after the zebras. ",
                "Chika's day off is not sunday. ",
                "Which animals does each keeper look after? ",
                "Give a JSON object with the keepers' names as keys and the animals as values.",
            ),
            r#"{"Alma": "owls", "Boris": "otters", "Chika": "zebras", "Davide": "lions"}"#,
        );
    }

    #[test]
    fn person_named_after_what_they_do() {
        says_json(
            concat!(
                "Four cousins - Hedda, Ioan, Jorie and Kwame - each took up a different sport this year (tennis, rowing, fencing or judo), and each of them keeps a different pet (a rabbit, a parrot, a tortoise or a ferret). ",
                "The fencer keeps the tortoise. ",
                "Ioan took up neither rowing nor judo. ",
                "Jorie's pet is the parrot. ",
                "Whoever does judo keeps neither the rabbit nor the parrot. ",
                "Kwame does not keep the ferret, nor does he play tennis. ",
                "Hedda is not the fencer. ",
                "The tennis player does not keep the parrot. ",
                "Which sport did each cousin take up? ",
                "Reply with a JSON object only: the four names are the keys, and each value is one of tennis, rowing, fencing or judo.",
            ),
            r#"{"Hedda": "judo", "Ioan": "tennis", "Jorie": "rowing", "Kwame": "fencing"}"#,
        );
    }

    #[test]
    fn values_led_by_two_words_and_no_question_mark() {
        says_json(
            concat!(
                "Four colleagues, Nora, Pavel, Quinn and Sami, all commute differently: one by ferry, one by bus, one by train and one by scooter. ",
                "Their lunches are all different too: a bagel, a wrap, sushi and noodles. ",
                "Sushi is the lunch of the colleague who takes the ferry. ",
                "Pavel uses neither the bus nor the train. ",
                "The wrap belongs to Quinn. ",
                "Neither the bagel nor the wrap is brought by the train commuter. ",
                "Sami has neither noodles nor a scooter. ",
                "Nora does not take the ferry. ",
                "The scooter rider's lunch is not the wrap. ",
                "Work out how each of them commutes. ",
                "Your answer must be a JSON object mapping each name to one of: ferry, bus, train, scooter.",
            ),
            r#"{"Nora": "train", "Pavel": "scooter", "Quinn": "bus", "Sami": "ferry"}"#,
        );
    }

    #[test]
    fn defers_on_added_rule_sentence() {
        defers(
            concat!(
                "Three artists, Emi, Farid and Gus, each work in a different medium: oils, chalk or ink. ",
                "Two of them may share a medium. ",
                "Emi never uses ink. ",
                "Gus is the one who works in oils. ",
                "What medium does each artist use? ",
                "Respond with a JSON object mapping each artist's name to a medium.",
            ),
        );
    }

    #[test]
    fn defers_on_changed_rule_word() {
        defers(
            concat!(
                "Three artists, Emi, Farid and Gus, each work in a different medium: oils, chalk or ink. ",
                "Emi rarely uses ink. ",
                "Gus is the one who works in oils. ",
                "What medium does each artist use? ",
                "Respond with a JSON object mapping each artist's name to a medium.",
            ),
        );
    }

    #[test]
    fn defers_on_unused_number() {
        defers(
            concat!(
                "Three artists, Emi, Farid and Gus, each work in a different medium: oils, chalk or ink. ",
                "Emi never uses ink. ",
                "Gus is the one who works in oils 3 days a week. ",
                "What medium does each artist use? ",
                "Respond with a JSON object mapping each artist's name to a medium.",
            ),
        );
    }

    #[test]
    fn defers_on_supposed_swap() {
        defers(
            concat!(
                "Three artists, Emi, Farid and Gus, each work in a different medium: oils, chalk or ink. ",
                "Emi never uses ink. ",
                "Gus is the one who works in oils. ",
                "Suppose Emi and Gus then swap media. ",
                "What medium does each artist use? ",
                "Respond with a JSON object mapping each artist's name to a medium.",
            ),
        );
    }

    #[test]
    fn defers_on_story_sentence_after_the_start() {
        defers(
            concat!(
                "Three artists, Emi, Farid and Gus, each work in a different medium: oils, chalk or ink. ",
                "The culprit had an accomplice. ",
                "Emi never uses ink. ",
                "Gus is the one who works in oils. ",
                "What medium does each artist use? ",
                "Respond with a JSON object mapping each artist's name to a medium.",
            ),
        );
    }

    #[test]
    fn defers_on_nor_with_nothing_denied_before_it() {
        defers(
            concat!(
                "Three artists, Emi, Farid and Gus, each work in a different medium: oils, chalk or ink. ",
                "Emi uses nor ink. ",
                "Gus is the one who works in oils. ",
                "What medium does each artist use? ",
                "Respond with a JSON object mapping each artist's name to a medium.",
            ),
        );
    }
}

mod row_reworded {
    use super::*;

    #[test]
    fn compass_sides_and_reply_from_the_far_end() {
        says_json(
            concat!(
                "Five beach huts in a line are numbered 1 to 5 from north to south. ",
                "Kai, Liv, Moe, Nel and Oz own one hut each. ",
                "Moe owns the middle hut. ",
                "Kai's hut is further north than Liv's. ",
                "Nel's hut is not at either end of the line. ",
                "Oz's hut is directly south of Moe's. ",
                "Liv's hut has an odd number. ",
                "Who owns which hut? ",
                "Answer with a JSON array of the names in order from hut 5 down to hut 1.",
            ),
            r#"["Liv", "Oz", "Moe", "Nel", "Kai"]"#,
        );
    }

    #[test]
    fn number_asked_with_comparisons() {
        says(
            concat!(
                "Four cubbyholes are numbered 1 to 4 from left to right. ",
                "Each belongs to one of Una, Vito, Wren and Xavi, and each contains a different book: an atlas, a diary, a novel or a comic. ",
                "The atlas is in cubbyhole 1. ",
                "Una's cubbyhole is the one immediately to the right of the cubbyhole containing the novel. ",
                "Vito's and Wren's cubbyholes are next to each other. ",
                "Xavi's cubbyhole does not contain the diary. ",
                "The comic is in a lower-numbered cubbyhole than the diary. ",
                "Wren's cubbyhole is not the rightmost one. ",
                "Vito's cubbyhole has an even number. ",
                "Wren's cubbyhole has a higher number than Xavi's. ",
                "Which cubbyhole is Xavi's? ",
                "Answer with the number only.",
            ),
            "1",
        );
    }

    #[test]
    fn six_places_with_between_and_sums() {
        says_json(
            concat!(
                "Six fishing huts along a pier are numbered 1 to 6 from west to east, and each of Abe, Bex, Col, Dee, Eli and Fen rents exactly one of them. ",
                "Abe's hut is somewhere to the west of Bex's. ",
                "There are exactly three huts between Col's hut and Dee's hut. ",
                "Eli rents hut 2. ",
                "Fen's hut is next to Dee's but not next to Abe's. ",
                "Col's hut number is odd. ",
                "Bex's and Dee's hut numbers add up to 9. ",
                "Who rents which hut? ",
                "Reply with a JSON array of the names in order from hut 1 to hut 6.",
            ),
            r#"["Col", "Eli", "Abe", "Bex", "Dee", "Fen"]"#,
        );
    }

    #[test]
    fn numbered_from_east_to_west() {
        says_json(
            concat!(
                "Six boats are moored in a line at berths numbered 1 to 6 from east to west. ",
                "They belong to Quentin, Rana, Sol, Tavi, Umi and Vern, one boat each. ",
                "Rana's boat is in berth 6. ",
                "Sol's berth is immediately east of Tavi's. ",
                "Exactly two berths lie between Quentin's and Umi's. ",
                "Vern's berth has a smaller number than Sol's. ",
                "Umi's berth is next to Rana's. ",
                "Quentin's berth number is even. ",
                "Whose boat is in which berth? ",
                "Answer with a JSON array of the six names in berth order, from berth 1 to berth 6.",
            ),
            r#"["Vern", "Quentin", "Sol", "Tavi", "Umi", "Rana"]"#,
        );
    }

    #[test]
    fn end_places_and_not_neighbours() {
        says_json(
            concat!(
                "Five allotment plots lie side by side, numbered 1 to 5 from left to right. ",
                "Each of Anouk, Bashir, Corin, Delia and Emeka tends one plot, and a different crop grows on each plot: beans, leeks, onions, peas or rhubarb. ",
                "Corin's plot is the one immediately to the right of the onion plot. ",
                "Anouk has one of the two end plots. ",
                "Peas grow on plot 3. ",
                "Bashir's plot is somewhere to the left of Delia's, and they are not neighbours. ",
                "Emeka's plot has an even number, and it grows neither leeks nor rhubarb. ",
                "The bean plot is right next to Anouk's. ",
                "Bashir does not grow onions. ",
                "The rhubarb plot has a lower number than the leek plot. ",
                "Who tends which plot? ",
                "Give only a JSON array of the five names, in plot order from 1 to 5.",
            ),
            r#"["Bashir", "Emeka", "Corin", "Delia", "Anouk"]"#,
        );
    }

    #[test]
    fn labelled_places_and_first_place_named() {
        says_json(
            concat!(
                "At a fair, five booths stand side by side and are labelled 1 to 5, running west to east. ",
                "Each of the booths is staffed by one of Faye, Gino, Hope, Ivor and Jade, and each sells a different product: bread, soap, cheese, jam or fish. ",
                "Booth 2 sells bread. ",
                "Gino's booth is immediately east of the booth that sells cheese. ",
                "Hope's booth has a higher number than Gino's. ",
                "The numbers of Ivor's and Gino's booths add up to 5. ",
                "Jade's booth number is odd. ",
                "The jam booth and the soap booth have exactly two booths between them. ",
                "Faye's booth is next to the jam booth. ",
                "Who staffs each booth? ",
                "Give a JSON array of the five names in booth order, booth 1 first.",
            ),
            r#"["Ivor", "Faye", "Jade", "Gino", "Hope"]"#,
        );
    }

    #[test]
    fn defers_on_added_rule_sentence() {
        defers(concat!(
            "A car park has five bays in a line, numbered 1 to 5 from north to south. ",
            "Petra, Quill, Rex, Sana and Theo each park in a different bay. ",
            "Bay 3 is left empty. ",
            "Rex parks in bay 4. ",
            "Petra parks directly north of Sana. ",
            "Quill parks in one of the end bays. ",
            "Theo's bay has a lower number than Petra's. ",
            "Who parks where? ",
            "Give a JSON array of the five names in bay order, starting from bay 1.",
        ));
    }

    #[test]
    fn defers_on_changed_rule_word() {
        defers(concat!(
            "A car park has five bays in a line, numbered 1 to 5 from north to south. ",
            "Petra, Quill, Rex, Sana and Theo each park in a different bay. ",
            "Rex parks in bay 4. ",
            "Petra parks roughly north of Sana. ",
            "Quill parks in one of the end bays. ",
            "Theo's bay has a lower number than Petra's. ",
            "Who parks where? ",
            "Give a JSON array of the five names in bay order, starting from bay 1.",
        ));
    }

    #[test]
    fn defers_on_unused_number() {
        defers(concat!(
            "A car park has five bays in a line, numbered 1 to 5 from north to south. ",
            "Petra, Quill, Rex, Sana and Theo each park in a different bay. ",
            "Rex parks in bay 4 for 2 hours. ",
            "Petra parks directly north of Sana. ",
            "Quill parks in one of the end bays. ",
            "Theo's bay has a lower number than Petra's. ",
            "Who parks where? ",
            "Give a JSON array of the five names in bay order, starting from bay 1.",
        ));
    }

    #[test]
    fn defers_on_supposed_departure() {
        defers(concat!(
            "A car park has five bays in a line, numbered 1 to 5 from north to south. ",
            "Petra, Quill, Rex, Sana and Theo each park in a different bay. ",
            "Rex parks in bay 4. ",
            "Petra parks directly north of Sana. ",
            "Quill parks in one of the end bays. ",
            "Theo's bay has a lower number than Petra's. ",
            "Suppose Quill then leaves. ",
            "Who parks where? ",
            "Give a JSON array of the five names in bay order, starting from bay 1.",
        ));
    }

    #[test]
    fn defers_on_order_named_by_its_end() {
        defers(concat!(
            "A car park has five bays in a line, numbered 1 to 5 from north to south. ",
            "Petra, Quill, Rex, Sana and Theo each park in a different bay. ",
            "Rex parks in bay 4. ",
            "Petra parks directly north of Sana. ",
            "Quill parks in one of the end bays. ",
            "Theo's bay has a lower number than Petra's. ",
            "Who parks where? ",
            "Give a JSON array of the five names in bay order, ending with bay 1.",
        ));
    }

    #[test]
    fn defers_when_two_ends_have_no_joining_word() {
        defers(concat!(
            "A car park has five bays in a line, numbered 1 to 5 from north to south. ",
            "Petra, Quill, Rex, Sana and Theo each park in a different bay. ",
            "Rex parks in bay 4. ",
            "Petra parks directly north of Sana. ",
            "Quill parks in one of the end bays. ",
            "Theo's bay has a lower number than Petra's. ",
            "Who parks where? ",
            "Give a JSON array of the five names in bay order, starting from last bay 1.",
        ));
    }

    #[test]
    fn defers_when_which_could_mean_either_place() {
        defers(concat!(
            "A car park has five bays in a line, numbered 1 to 5 from north to south. ",
            "Petra, Quill, Rex, Sana and Theo each park in a different bay. ",
            "Rex parks in bay 4. ",
            "Petra's bay is directly north of Sana's, which has an odd number. ",
            "Quill parks in one of the end bays. ",
            "Theo's bay has a lower number than Petra's. ",
            "Who parks where? ",
            "Give a JSON array of the five names in bay order, starting from bay 1.",
        ));
    }
}

mod race_reworded {
    use super::*;

    #[test]
    fn order_from_last_to_first() {
        says_json(
            concat!(
                "In a swimming gala, Uma, Vic, Wes, Xia and Yul finished in five different places. ",
                "Vic was faster than Wes. ",
                "Xia took third place. ",
                "Uma finished somewhere behind Yul. ",
                "Wes finished immediately in front of Xia. ",
                "Yul didn't win. ",
                "Give a JSON array of the five names from last place to first.",
            ),
            r#"["Uma", "Yul", "Xia", "Wes", "Vic"]"#,
        );
    }

    #[test]
    fn six_climbers_other_verbs() {
        says_json(
            concat!(
                "Six climbers - Sia, Tod, Uli, Vee, Wim and Zoe - raced to the summit; no two arrived together. ",
                "Sia and Tod both finished ahead of Uli. ",
                "There were exactly three climbers between Vee and Wim. ",
                "Zoe finished in fourth place. ",
                "Tod finished one place behind Vee. ",
                "Wim was not last. ",
                "Zoe finished ahead of Uli. ",
                "Reply with a JSON array giving the six names in the order they finished, first to last.",
            ),
            r#"["Vee", "Tod", "Sia", "Zoe", "Wim", "Uli"]"#,
        );
    }

    #[test]
    fn faster_than_and_no_shared_place() {
        says(
            concat!(
                "Flora, Gert, Hale and Imani competed in a cycling time trial, and all four recorded different times, so nobody shared a place. ",
                "Hale was faster than Gert. ",
                "Imani finished directly ahead of Flora. ",
                "Gert finished in second place. ",
                "Who came last? ",
                "Give only the name.",
            ),
            "Flora",
        );
    }

    #[test]
    fn counts_of_people_ahead() {
        says_json(
            concat!(
                "Six skiers - Jules, Kat, Lior, Moe, Nell and Ode - completed a downhill run, with no two sharing a position. ",
                "Kat finished three places ahead of Lior. ",
                "Nell was beaten by Jules. ",
                "Moe finished in the position immediately after Ode. ",
                "Jules finished second. ",
                "Lior finished before Ode. ",
                "Give a JSON array of the skiers' names in finishing order, from first to last.",
            ),
            r#"["Kat", "Jules", "Nell", "Lior", "Ode", "Moe"]"#,
        );
    }

    #[test]
    fn order_from_winner_down_to_last() {
        says_json(
            concat!(
                "Six runners - Tove, Ugne, Viktor, Wilf, Xiomara and Yusuf - ran a road race, and there were no dead heats. ",
                "Ugne came in after Yusuf but before Wilf. ",
                "Tove and Viktor were separated by exactly one runner. ",
                "Xiomara crossed the line right behind Wilf. ",
                "Viktor did not finish last. ",
                "Tove was quicker than Yusuf. ",
                "List the six names as a JSON array, from the winner down to the last finisher, and give nothing else.",
            ),
            r#"["Tove", "Yusuf", "Viktor", "Ugne", "Wilf", "Xiomara"]"#,
        );
    }

    #[test]
    fn a_clause_about_the_one_just_named() {
        says_json(
            concat!(
                "Alma, Bjorn, Chidi, Dalia, Emre and Freya took part in a cross-country race in which nobody tied. ",
                "Freya beat Bjorn, who in turn beat Dalia. ",
                "There was exactly one runner between Alma and Chidi at the finish. ",
                "Emre crossed the line straight after Dalia. ",
                "Chidi did not finish last. ",
                "Alma finished before Freya. ",
                "List the runners from first to last as a JSON array of names, with no other text.",
            ),
            r#"["Alma", "Freya", "Chidi", "Bjorn", "Dalia", "Emre"]"#,
        );
    }

    #[test]
    fn defers_on_added_rule_sentence() {
        defers(
            concat!(
                "Flora, Gert, Hale and Imani competed in a cycling time trial, and all four recorded different times, so nobody shared a place. ",
                "Hale was faster than Gert. ",
                "Imani finished directly ahead of Flora. ",
                "Gert finished in second place. ",
                "Two riders were later disqualified. ",
                "Who came last? ",
                "Give only the name.",
            ),
        );
    }

    #[test]
    fn defers_on_changed_rule_word() {
        defers(
            concat!(
                "Flora, Gert, Hale and Imani competed in a cycling time trial, and all four recorded different times, so nobody shared a place. ",
                "Hale was faster than Gert. ",
                "Imani finished well ahead of Flora. ",
                "Gert finished in second place. ",
                "Who came last? ",
                "Give only the name.",
            ),
        );
    }

    #[test]
    fn defers_on_unused_number() {
        defers(
            concat!(
                "Flora, Gert, Hale and Imani competed in a cycling time trial, and all four recorded different times, so nobody shared a place. ",
                "Hale was faster than Gert. ",
                "Imani finished directly ahead of Flora. ",
                "Gert finished in second place after 40 minutes. ",
                "Who came last? ",
                "Give only the name.",
            ),
        );
    }

    #[test]
    fn defers_on_what_would_have_happened() {
        defers(
            concat!(
                "Flora, Gert, Hale and Imani competed in a cycling time trial, and all four recorded different times, so nobody shared a place. ",
                "Hale was faster than Gert. ",
                "Imani finished directly ahead of Flora. ",
                "Gert finished in second place. ",
                "Who would have come last if Hale had fallen? ",
                "Give only the name.",
            ),
        );
    }

    #[test]
    fn defers_when_a_denial_may_cover_two_halves() {
        defers(
            concat!(
                "Flora, Gert, Hale and Imani competed in a cycling time trial, and all four recorded different times, so nobody shared a place. ",
                "Hale was not faster than Gert and slower than Imani. ",
                "Imani finished directly ahead of Flora. ",
                "Gert finished in second place. ",
                "Who came last? ",
                "Give only the name.",
            ),
        );
    }

    #[test]
    fn defers_on_a_narrow_win() {
        defers(
            concat!(
                "Flora, Gert, Hale and Imani competed in a cycling time trial, and all four recorded different times, so nobody shared a place. ",
                "Hale just beat Gert. ",
                "Imani finished directly ahead of Flora. ",
                "Gert finished in second place. ",
                "Who came last? ",
                "Give only the name.",
            ),
        );
    }
}

mod ring_reworded {
    use super::*;

    #[test]
    fn seven_seats_with_gaps() {
        says(
            concat!(
                "Seven diplomats are seated evenly around a round table: Asha, Bram, Chen, Dov, Elke, Finn and Gita. ",
                "Chen is two seats clockwise from Asha. ",
                "Dov and Elke sit side by side. ",
                "Finn is not adjacent to Gita. ",
                "There is exactly one person between Bram and Dov. ",
                "Bram sits immediately anticlockwise from Asha. ",
                "Who sits three seats clockwise from Bram? ",
                "Reply with one name.",
            ),
            "Chen",
        );
    }

    #[test]
    fn listing_anticlockwise_from_a_person() {
        says_json(
            concat!(
                "Five scouts, Mo, Nat, Oz, Pam and Quy, sit evenly spaced in a circle around a campfire. ",
                "Nat is two places clockwise from Mo. ",
                "Oz is not next to Mo. ",
                "Pam sits immediately anticlockwise from Nat. ",
                "Starting from Mo and moving anticlockwise, who sits where? ",
                "Answer with a JSON array of the five names in that order.",
            ),
            r#"["Mo", "Quy", "Oz", "Nat", "Pam"]"#,
        );
    }

    #[test]
    fn neighbours_named_by_direction() {
        says_json(
            concat!(
                "Six board members - Pia, Quint, Rosa, Stefan, Tess and Uwe - are seated at equal intervals around a circular table. ",
                "Rosa is seated directly opposite Pia. ",
                "Quint is in the seat immediately clockwise from Pia. ",
                "Stefan is not seated next to Quint. ",
                "Tess is not seated next to Pia. ",
                "Stefan is seated immediately clockwise from Rosa. ",
                "Going clockwise and starting with Pia, in what order are they seated? ",
                "Reply with a JSON array of the six names.",
            ),
            r#"["Pia", "Quint", "Tess", "Rosa", "Stefan", "Uwe"]"#,
        );
    }

    #[test]
    fn five_seats_no_opposites() {
        says_json(
            concat!(
                "Vida, Wolf, Xena, Yuri and Zane are playing cards at a round table with five evenly spaced chairs. ",
                "Wolf sits immediately anticlockwise from Vida. ",
                "Xena and Yuri do not sit next to each other. ",
                "Yuri is not next to Vida. ",
                "Starting with Vida and going clockwise, list who sits where as a JSON array of the five names.",
            ),
            r#"["Vida", "Xena", "Zane", "Yuri", "Wolf"]"#,
        );
    }

    #[test]
    fn no_question_only_an_instruction() {
        says_json(
            concat!(
                "Nuala, Olek, Priya, Quirin, Rafaela and Soren are seated round a circular table at six evenly spaced places, each of them facing the centre. ",
                "Nuala and Olek sit directly opposite one another. ",
                "Quirin's seat is the next one clockwise from Priya's. ",
                "Rafaela is not a neighbour of Nuala. ",
                "Neither Soren nor Priya sits beside Olek. ",
                "List the six names as a JSON array, starting with Nuala and proceeding clockwise; reply with the array only.",
            ),
            r#"["Nuala", "Priya", "Quirin", "Olek", "Rafaela", "Soren"]"#,
        );
    }

    #[test]
    fn direction_given_once_for_two_clauses() {
        says_json(
            concat!(
                "Eight people - Abe, Bea, Cy, Dot, Ed, Flo, Gus and Hal - are sitting at a round table with eight evenly spaced seats, all of them facing the centre. ",
                "Moving clockwise, the person right after Flo is Dot, and the person right after Ed is Bea. ",
                "Hal sits directly opposite Dot. ",
                "Abe has neither Dot, Gus nor Hal as a neighbour. ",
                "Gus and Bea are not neighbours. ",
                "Name the eight people in clockwise order, beginning with Abe. ",
                "Answer with a JSON array of names only.",
            ),
            r#"["Abe", "Flo", "Dot", "Gus", "Ed", "Bea", "Hal", "Cy"]"#,
        );
    }

    #[test]
    fn defers_on_added_rule_sentence() {
        defers(
            concat!(
                "Five scouts, Mo, Nat, Oz, Pam and Quy, sit evenly spaced in a circle around a campfire. ",
                "Nat is two places clockwise from Mo. ",
                "Oz is not next to Mo. ",
                "Pam sits immediately anticlockwise from Nat. ",
                "Then Mo and Pam swap seats. ",
                "Starting from Mo and moving anticlockwise, who sits where? ",
                "Answer with a JSON array of the five names in that order.",
            ),
        );
    }

    #[test]
    fn defers_on_changed_rule_word() {
        defers(
            concat!(
                "Five scouts, Mo, Nat, Oz, Pam and Quy, sit evenly spaced in a circle around a campfire. ",
                "Nat is two places clockwise from Mo. ",
                "Oz is not next to Mo. ",
                "Pam sits almost anticlockwise from Nat. ",
                "Starting from Mo and moving anticlockwise, who sits where? ",
                "Answer with a JSON array of the five names in that order.",
            ),
        );
    }

    #[test]
    fn defers_on_unused_number() {
        defers(
            concat!(
                "Five scouts, Mo, Nat, Oz, Pam and Quy, sit evenly spaced in a circle around a campfire. ",
                "Nat is two places clockwise from Mo. ",
                "Oz is not next to Mo, who is 12. ",
                "Pam sits immediately anticlockwise from Nat. ",
                "Starting from Mo and moving anticlockwise, who sits where? ",
                "Answer with a JSON array of the five names in that order.",
            ),
        );
    }

    #[test]
    fn defers_on_imagined_bench() {
        defers(
            concat!(
                "Five scouts, Mo, Nat, Oz, Pam and Quy, sit evenly spaced in a circle around a campfire. ",
                "Nat is two places clockwise from Mo. ",
                "Oz is not next to Mo. ",
                "Pam sits immediately anticlockwise from Nat. ",
                "Imagine the circle is now a straight bench. ",
                "Starting from Mo and moving anticlockwise, who sits where? ",
                "Answer with a JSON array of the five names in that order.",
            ),
        );
    }

    #[test]
    fn defers_when_a_denial_covers_two_people() {
        defers(
            concat!(
                "Five scouts, Mo, Nat, Oz, Pam and Quy, sit evenly spaced in a circle around a campfire. ",
                "Nat is two places clockwise from Mo. ",
                "Oz is not next to Mo and Pam. ",
                "Pam sits immediately anticlockwise from Nat. ",
                "Starting from Mo and moving anticlockwise, who sits where? ",
                "Answer with a JSON array of the five names in that order.",
            ),
        );
    }

    #[test]
    fn defers_on_left_hand_neighbour() {
        defers(
            concat!(
                "Five scouts, Mo, Nat, Oz, Pam and Quy, sit evenly spaced in a circle around a campfire. ",
                "Nat is two places clockwise from Mo. ",
                "Oz is not next to Mo. ",
                "Pam sits immediately to the left of Nat. ",
                "Starting from Mo and moving anticlockwise, who sits where? ",
                "Answer with a JSON array of the five names in that order.",
            ),
        );
    }
}

mod kinds_reworded {
    use super::*;

    #[test]
    fn kinds_named_in_passing() {
        says(
            concat!(
                "Five monks live in a cloister. ",
                "Some are sages, who never lie, and the rest are jesters, who never tell the truth. ",
                "Tom says: \"Neither Una nor Val is a sage.\" ",
                "Una says: \"Tom and Wyn are of the same type.\" ",
                "Val says: \"At least two of us five are jesters.\" ",
                "Wyn says: \"Zak is a sage.\" ",
                "Zak says: \"Tom is a jester.\" ",
                "How many of the five are sages? ",
                "Reply with a single integer.",
            ),
            "3",
        );
    }

    #[test]
    fn kinds_sharing_a_noun() {
        says(
            concat!(
                "Three robots are either honest models, which never say anything false, or faulty models, which never say anything true. ",
                "Ari says: \"Bo is faulty.\" ",
                "Bo says: \"Ari and Cy are different kinds.\" ",
                "Cy says: \"Ari is honest.\" ",
                "How many of the robots are faulty? ",
                "Answer with digits only.",
            ),
            "1",
        );
    }

    #[test]
    fn five_speakers_shared_noun() {
        says_json(
            concat!(
                "Each of the five elves Dag, Eva, Fritz, Gerd and Hedi is either a truthful elf (all of whose statements are true) or a lying elf (all of whose statements are false). ",
                "Dag says: \"Eva is a lying elf.\" ",
                "Eva says: \"Fritz and Gerd are both truthful elves.\" ",
                "Fritz says: \"At most one of us is a lying elf.\" ",
                "Gerd says: \"Hedi is a lying elf.\" ",
                "Hedi says: \"Dag is a truthful elf and Fritz is a lying elf.\" ",
                "Who are the lying elves? ",
                "Reply with a JSON array of their names, sorted alphabetically.",
            ),
            r#"["Eva", "Fritz", "Gerd"]"#,
        );
    }

    #[test]
    fn kinds_named_by_what_they_do() {
        says_json(
            concat!(
                "Four travellers each belong to one of two tribes: the Truthful, who always speak the truth, and the Deceivers, who always lie. ",
                "Abel says: \"Bina is a Deceiver.\" ",
                "Bina says: \"Cato is a Deceiver.\" ",
                "Cato says: \"Abel and Bina are both Deceivers.\" ",
                "Dora says: \"Abel is a Deceiver.\" ",
                "Which of the four are Deceivers? ",
                "Reply with a JSON array of their names in alphabetical order.",
            ),
            r#"["Abel", "Cato"]"#,
        );
    }

    #[test]
    fn one_kind_named_by_two_words() {
        says_json(
            concat!(
                "On a remote island live two sorts of people: truthful folk, whose statements are all true, and deceivers, whose statements are all false. ",
                "Five islanders speak. ",
                "Anselm says: \"Birgit is a deceiver.\" ",
                "Birgit says: \"Cosmo and Dalia are of the same sort.\" ",
                "Cosmo says: \"Among the five of us there are exactly two deceivers.\" ",
                "Dalia says: \"Anselm is truthful, and Ewan is a deceiver.\" ",
                "Ewan says: \"Cosmo is a deceiver.\" ",
                "Who are the deceivers? ",
                "Reply with only a JSON array of their names in alphabetical order.",
            ),
            r#"["Anselm", "Cosmo", "Dalia"]"#,
        );
    }

    #[test]
    fn kinds_named_by_adjectives_alone() {
        says_json(
            concat!(
                "Five monks each belong to one of two orders: the candid, who always tell the truth, and the crooked, who always lie. ",
                "Rosa says: \"Sunil is crooked.\" ",
                "Sunil says: \"Tova and Uri belong to the same order.\" ",
                "Tova says: \"Among the five of us there are exactly two crooked monks.\" ",
                "Uri says: \"Rosa is candid, whereas Vida is crooked.\" ",
                "Vida says: \"Tova is crooked.\" ",
                "Who are the crooked monks? ",
                "Reply with a JSON array of their names in alphabetical order and nothing else.",
            ),
            r#"["Rosa", "Tova", "Uri"]"#,
        );
    }

    #[test]
    fn defers_on_added_rule_sentence() {
        defers(
            concat!(
                "Three robots are either honest models, which never say anything false, or faulty models, which never say anything true. ",
                "Faulty models sometimes tell the truth. ",
                "Ari says: \"Bo is faulty.\" ",
                "Bo says: \"Ari and Cy are different kinds.\" ",
                "Cy says: \"Ari is honest.\" ",
                "How many of the robots are faulty? ",
                "Answer with digits only.",
            ),
        );
    }

    #[test]
    fn defers_on_changed_rule_word() {
        defers(
            concat!(
                "Three robots are either honest models, which never say anything false, or faulty models, which rarely say anything true. ",
                "Ari says: \"Bo is faulty.\" ",
                "Bo says: \"Ari and Cy are different kinds.\" ",
                "Cy says: \"Ari is honest.\" ",
                "How many of the robots are faulty? ",
                "Answer with digits only.",
            ),
        );
    }

    #[test]
    fn defers_on_unused_number() {
        defers(
            concat!(
                "Three robots are either honest models, which never say anything false, or faulty models, which never say anything true. ",
                "Ari says: \"Bo is faulty.\" ",
                "Bo says: \"Ari and Cy are different kinds.\" ",
                "Cy says: \"Ari is honest 9 times out of 10.\" ",
                "How many of the robots are faulty? ",
                "Answer with digits only.",
            ),
        );
    }

    #[test]
    fn defers_on_supposed_silence() {
        defers(
            concat!(
                "Three robots are either honest models, which never say anything false, or faulty models, which never say anything true. ",
                "Ari says: \"Bo is faulty.\" ",
                "Bo says: \"Ari and Cy are different kinds.\" ",
                "Cy says: \"Ari is honest.\" ",
                "Suppose Cy had said nothing. ",
                "How many of the robots are faulty? ",
                "Answer with digits only.",
            ),
        );
    }

    #[test]
    fn defers_on_claim_that_says_nothing() {
        defers(
            concat!(
                "Three robots are either honest models, which never say anything false, or faulty models, which never say anything true. ",
                "Ari says: \"Bo is faulty.\" ",
                "Bo says: \"Ari and Cy are different kinds.\" ",
                "Cy says: \"Ari is a model and Bo is a faulty model.\" ",
                "How many of the robots are faulty? ",
                "Answer with digits only.",
            ),
        );
    }
}

mod culprit_reworded {
    use super::*;

    #[test]
    fn deed_told_before_the_people() {
        says(
            concat!(
                "Somebody ate the last slice of cake. ",
                "It was exactly one of five flatmates: Jay, Kim, Lou, Max and Nia. ",
                "Jay says: \"It was Kim or Lou.\" ",
                "Kim says: \"It was not me.\" ",
                "Lou says: \"It was Max.\" ",
                "Max says: \"Nia did it.\" ",
                "Nia says: \"Jay is innocent.\" ",
                "Exactly two of the five statements are true; the rest are false. ",
                "Who ate the last slice of cake? ",
                "Answer with the name only.",
            ),
            "Kim",
        );
    }

    #[test]
    fn count_of_liars() {
        says(
            concat!(
                "Somebody spilled ink on the register, and it was one of three clerks: Finn, Gaby and Hoss. ",
                "Finn says: \"I am innocent.\" ",
                "Gaby says: \"Hoss did it.\" ",
                "Hoss says: \"Gaby is lying.\" ",
                "Only one of the three clerks is telling the truth. ",
                "Who spilled the ink? ",
                "Answer with the clerk's name only.",
            ),
            "Finn",
        );
    }

    #[test]
    fn people_listed_in_a_second_sentence() {
        says(
            concat!(
                "One of five lodgers broke the hall lamp. ",
                "The lodgers are Quin, Rhea, Seb, Tori and Ugo. ",
                "Quin says: \"It was Rhea or Seb.\" ",
                "Rhea says: \"It was not me.\" ",
                "Seb says: \"Tori did it.\" ",
                "Tori says: \"It was neither Seb nor me.\" ",
                "Ugo says: \"Quin did it.\" ",
                "Exactly three of the five statements are true. ",
                "Who broke the hall lamp? ",
                "Reply with only the name.",
            ),
            "Quin",
        );
    }

    #[test]
    fn deed_words_inside_the_claims() {
        says(
            concat!(
                "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal. ",
                "Vik says: \"I scored it.\" ",
                "Wanda says: \"Vik did not score it.\" ",
                "Xan says: \"Wanda scored it.\" ",
                "Just one of these three statements is false. ",
                "Who scored the winning goal? ",
                "Reply with the name only.",
            ),
            "Wanda",
        );
    }

    #[test]
    fn total_stated_before_the_count() {
        says(
            concat!(
                "Five lodgers - Fenna, Gregor, Hilde, Imre and Jacek - share a house, and exactly one of them forgot to lock the front door. ",
                "Fenna: \"Gregor or Hilde did it.\" ",
                "Gregor: \"It was either Hilde or Jacek.\" ",
                "Hilde: \"I didn't do it.\" ",
                "Imre: \"It was Fenna or Jacek.\" ",
                "Jacek: \"Imre is not the one who did it.\" ",
                "Of these five statements, exactly one is true; the rest are false. ",
                "Who forgot to lock the front door? ",
                "Give the name and nothing else.",
            ),
            "Imre",
        );
    }

    #[test]
    fn only_one_said_twice() {
        says(
            concat!(
                "Six interns shared an office: Greg, Hattie, Imran, Josie, Karl and Lola. ",
                "One of them, and only one, ate the boss's cake. ",
                "Greg says: \"Hattie or Lola ate it.\" ",
                "Hattie says: \"Josie or Lola ate it.\" ",
                "Imran says: \"Josie ate it.\" ",
                "Josie says: \"I did not eat it.\" ",
                "Karl says: \"It was one of Hattie, Imran and Josie.\" ",
                "Lola says: \"Greg did not eat it.\" ",
                "Exactly one of the six statements is true. ",
                "Who ate the cake? ",
                "Reply with the name and nothing else.",
            ),
            "Greg",
        );
    }

    #[test]
    fn defers_on_added_rule_sentence() {
        defers(concat!(
            "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal. ",
            "One of them never tells the truth. ",
            "Vik says: \"I scored it.\" ",
            "Wanda says: \"Vik did not score it.\" ",
            "Xan says: \"Wanda scored it.\" ",
            "Just one of these three statements is false. ",
            "Who scored the winning goal? ",
            "Reply with the name only.",
        ));
    }

    #[test]
    fn defers_on_changed_rule_word() {
        defers(concat!(
            "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal. ",
            "Vik says: \"I scored it.\" ",
            "Wanda says: \"Vik did not score it.\" ",
            "Xan says: \"Wanda scored it.\" ",
            "No more than one of these three statements is false. ",
            "Who scored the winning goal? ",
            "Reply with the name only.",
        ));
    }

    #[test]
    fn defers_on_unused_number() {
        defers(concat!(
            "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal. ",
            "Vik says: \"I scored it in minute 80.\" ",
            "Wanda says: \"Vik did not score it.\" ",
            "Xan says: \"Wanda scored it.\" ",
            "Just one of these three statements is false. ",
            "Who scored the winning goal? ",
            "Reply with the name only.",
        ));
    }

    #[test]
    fn defers_on_what_would_have_happened() {
        defers(concat!(
            "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal. ",
            "Vik says: \"I scored it.\" ",
            "Wanda says: \"Vik did not score it.\" ",
            "Xan says: \"Wanda scored it.\" ",
            "Just one of these three statements is false. ",
            "Who would have scored the winning goal if Xan were lying? ",
            "Reply with the name only.",
        ));
    }

    #[test]
    fn defers_when_the_count_is_of_something_else() {
        defers(concat!(
            "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal. ",
            "Vik says: \"I scored it.\" ",
            "Wanda says: \"Vik did not score it.\" ",
            "Xan says: \"Wanda scored it.\" ",
            "Just one of these three rumours is false. ",
            "Who scored the winning goal? ",
            "Reply with the name only.",
        ));
    }

    #[test]
    fn defers_on_story_sentence_after_the_start() {
        defers(concat!(
            "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal. ",
            "The scorer had an accomplice. ",
            "Vik says: \"I scored it.\" ",
            "Wanda says: \"Vik did not score it.\" ",
            "Xan says: \"Wanda scored it.\" ",
            "Just one of these three statements is false. ",
            "Who scored the winning goal? ",
            "Reply with the name only.",
        ));
    }

    #[test]
    fn defers_when_one_is_not_one_of_them() {
        defers(
            concat!(
                "Exactly one of three players - Vik, Wanda and Xan - scored the winning goal by one point. ",
                "Vik says: \"I scored it.\" ",
                "Wanda says: \"Vik did not score it.\" ",
                "Xan says: \"Wanda scored it.\" ",
                "Just one of these three statements is false. ",
                "Who scored the winning goal? ",
                "Reply with the name only.",
            ),
        );
    }
}

mod league_reworded {
    use super::*;

    #[test]
    fn five_teams_totals_with_words() {
        says(
            concat!(
                "Elks, Foxes, Gulls, Hares and Ibex contested a tournament in which each side faced every other side once. ",
                "Wins were worth 2 points, draws 1 and losses 0. ",
                "Elks finished with 8 points, Foxes with 5, Gulls with 5, Hares with 1 and Ibex with 1. ",
                "How many games were drawn? ",
                "Answer with just the number.",
            ),
            "2",
        );
    }

    #[test]
    fn result_of_one_match_asked() {
        says(
            concat!(
                "In a hockey tournament, Pumas, Quails, Rams and Seals each played the other three teams once. ",
                "Teams got 2 points for a win, 1 for a draw and 0 for a loss. ",
                "Pumas, Quails, Rams and Seals finished with 5, 5, 1 and 1 points respectively. ",
                "What was the result of the match between Quails and Seals? ",
                "Reply with the winner's name, or with the single word draw.",
            ),
            "Quails",
        );
    }

    #[test]
    fn totals_one_sentence_each() {
        says(
            concat!(
                "Four sides, Yaks, Zebus, Emus and Ibis, took part in a tournament where every side played each of the others once. ",
                "Three points were given for a win, one point for a draw and no points for a loss. ",
                "Yaks ended with 7 points. ",
                "Zebus ended with 4 points. ",
                "Emus ended with 4 points. ",
                "Ibis ended with 1 point. ",
                "Yaks beat Zebus. ",
                "What was the result of the match between Emus and Ibis? ",
                "Reply with the name of the winner, or the word draw.",
            ),
            "Emus",
        );
    }

    #[test]
    fn three_teams_draw_count() {
        says(
            concat!(
                "Colts, Drakes and Finches played a three-team round-robin, meeting each other once. ",
                "A win scored 2 points, a draw 1 point and a defeat 0. ",
                "The final table: Colts 4, Drakes 1, Finches 1. ",
                "How many of the games were draws? ",
                "Answer with a single integer.",
            ),
            "1",
        );
    }

    #[test]
    fn reply_says_when_to_answer_draw() {
        says(
            concat!(
                "In a four-team round-robin, Kestrels, Lynxes, Martens and Newts each faced the other three once. ",
                "Winning a match was worth 3 points, drawing 1 point, and losing nothing. ",
                "The table finished: Kestrels 7 points, Lynxes 5, Martens 3, Newts 1. ",
                "Who won the match between Martens and Newts? ",
                "Reply with just the winner's name, or with the single word draw if nobody won.",
            ),
            "Martens",
        );
    }

    #[test]
    fn scoring_with_the_loss_named_first() {
        says(
            concat!(
                "Rovers, Saints, Titans and United played a round-robin tournament: each team played each of the other three exactly once. ",
                "Teams were awarded 3 points for a win and 1 point for a draw; a defeat earned nothing. ",
                "When all six matches had been played, the totals were Rovers 6, Saints 5, Titans 4 and United 1. ",
                "What was the result of the match between Rovers and Saints? ",
                "Reply with the name of the winning team, or with the word draw if the match was drawn.",
            ),
            "Saints",
        );
    }

    #[test]
    fn defers_on_added_rule_sentence() {
        defers(concat!(
            "Colts, Drakes and Finches played a three-team round-robin, meeting each other once. ",
            "A win scored 2 points, a draw 1 point and a defeat 0. ",
            "The final table: Colts 4, Drakes 1, Finches 1. ",
            "Drakes had one point deducted. ",
            "How many of the games were draws? ",
            "Answer with a single integer.",
        ));
    }

    #[test]
    fn defers_on_changed_rule_word() {
        defers(concat!(
            "Colts, Drakes and Finches played a three-team round-robin, meeting each other twice. ",
            "A win scored 2 points, a draw 1 point and a defeat 0. ",
            "The final table: Colts 4, Drakes 1, Finches 1. ",
            "How many of the games were draws? ",
            "Answer with a single integer.",
        ));
    }

    #[test]
    fn defers_on_unused_number() {
        defers(concat!(
            "Colts, Drakes and Finches played a three-team round-robin, meeting each other once. ",
            "A win scored 2 points, a draw 1 point and a defeat 0. ",
            "The final table after 3 weeks: Colts 4, Drakes 1, Finches 1. ",
            "How many of the games were draws? ",
            "Answer with a single integer.",
        ));
    }

    #[test]
    fn defers_on_what_would_have_happened() {
        defers(concat!(
            "Colts, Drakes and Finches played a three-team round-robin, meeting each other once. ",
            "A win scored 2 points, a draw 1 point and a defeat 0. ",
            "The final table: Colts 4, Drakes 1, Finches 1. ",
            "How many of the games would be draws if Colts had lost one? ",
            "Answer with a single integer.",
        ));
    }

    #[test]
    fn defers_on_story_sentence_after_the_start() {
        defers(concat!(
            "Colts, Drakes and Finches played a three-team round-robin, meeting each other once. ",
            "In this league, left means right. ",
            "A win scored 2 points, a draw 1 point and a defeat 0. ",
            "The final table: Colts 4, Drakes 1, Finches 1. ",
            "How many of the games were draws? ",
            "Answer with a single integer.",
        ));
    }
}

mod order_of_reply {
    use super::*;

    const RACE: &str = concat!(
        "Four rowers finished the race with no ties. ",
        "Zane came in ahead of Yuri. ",
        "Xena finished after Yuri but before Walt. ",
    );

    fn asks(how: &str) -> String {
        format!("{RACE}Give a JSON array of the four names{how}.")
    }

    #[test]
    fn range_and_marker_forms() {
        let down = r#"["Zane","Yuri","Xena","Walt"]"#;
        let up = r#"["Walt","Xena","Yuri","Zane"]"#;
        says_json(&asks(" from first to last"), down);
        says_json(&asks(", winner first"), down);
        says_json(&asks(", from the winner down to the last finisher"), down);
        says_json(
            &asks(", starting with the winner and ending with whoever came last"),
            down,
        );
        says_json(&asks(", last place first"), up);
        says_json(&asks(" from last to first"), up);
    }

    #[test]
    fn defers_when_the_winner_is_to_come_last() {
        defers(&asks(" with the winner last"));
        defers(&asks(", first place last"));
        defers(&asks(" in reverse finishing order"));
    }

    #[test]
    fn defers_when_only_the_end_of_the_list_is_named() {
        defers(&asks(" to first"));
        defers(&asks(", ending with the winner"));
        defers(&asks(" from place to first"));
    }
}
