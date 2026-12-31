//! Sentences that carry a clue or a change where a reader could take them
//! for setting, and clues whose words are easily turned round.

use super::tests::{defers, says, says_json};

mod culprit {
    use super::*;

    #[test]
    fn a_denial_does_not_reach_the_person_accused_after_it() {
        says("Exactly one of four pupils - Ned, Wes, Kit and Sue - broke the vase. Ned says: \"It was me.\" Wes says: \"It was not Kit, it was Sue.\" Kit says: \"It was Sue.\" Sue says: \"Wes did not do it.\" Exactly three of these four statements are true. Who broke the vase? Answer with the name only.", "Sue");
        let five = |ada: &str, ben: &str, dot: &str, k: &str| {
            format!("Exactly one of five cooks - Ada, Ben, Cy, Dot and Eve - burned the stew. Ada says: \"{ada}\" Ben says: \"{ben}\" Cy says: \"It was not me.\" Dot says: \"{dot}\" Eve says: \"It was not me.\" Exactly {k} of these five statements are true. Who burned the stew? Answer with the name only.")
        };
        let (eve_or_cy, dot_or_eve) = ("It was Eve or Cy.", "It was Dot or Eve.");
        says(
            &five("It was not Ben, it was Dot.", eve_or_cy, dot_or_eve, "four"),
            "Dot",
        );
        says(
            &five(
                "It was not Ben, it was Dot.",
                eve_or_cy,
                dot_or_eve,
                "three",
            ),
            "Eve",
        );
        says(
            &five(
                "It was Dot.",
                eve_or_cy,
                "It was not Ben, it was me or Eve.",
                "four",
            ),
            "Dot",
        );
        says(
            &five(
                "It was neither Ben nor Cy, it was Dot.",
                eve_or_cy,
                dot_or_eve,
                "four",
            ),
            "Dot",
        );
        says(
            &five(
                "It was Dot, and it was not Ben.",
                eve_or_cy,
                dot_or_eve,
                "three",
            ),
            "Eve",
        );
    }

    #[test]
    fn a_denial_of_unclear_reach_declines() {
        for said in [
            "Not Ben, Dot did it.",
            "It was not Ben, Dot.",
            "It was neither Ben nor Cy, Dot.",
            "It was not Ben or it was Dot.",
            "Not Ben, Cy or Dot did it.",
        ] {
            defers(&format!("Exactly one of five cooks - Ada, Ben, Cy, Dot and Eve - burned the stew. Ada says: \"{said}\" Ben says: \"It was Eve or Cy.\" Cy says: \"It was not me.\" Dot says: \"It was Dot or Eve.\" Eve says: \"It was not me.\" Exactly four of these five statements are true. Who burned the stew? Answer with the name only."));
        }
    }

    const TALK: &str = "Ada says: \"It was Bob or Cy.\" Bob says: \"It was Dee.\" Cy says: \"It was not me.\" Dee says: \"It was Bob or Ada.\" Exactly one of these four statements is true.";

    fn told(story: &str) -> String {
        format!("Exactly one of four pupils - Ada, Bob, Cy and Dee - broke the vase. {story} {TALK} Who broke the vase? Answer with the name only.").replace("  ", " ")
    }

    #[test]
    fn a_doer_named_by_the_story_is_not_passed_over() {
        says(&told(""), "Cy");
        says(&told("The vase was broken on Monday."), "Cy");
        for story in [
            "All four pupils broke the vase together.",
            "A teacher broke the vase.",
            "The vase was broken by the wind.",
            "The cat broke the vase.",
            "It was the caretaker who broke the vase.",
            "Two teachers broke it.",
            "Someone else broke the vase.",
            "One of the teachers broke the vase.",
            "One of the pupils and a teacher broke the vase.",
            "The wind was to blame.",
            "The culprit was a teacher.",
            "The janitor confessed to breaking the vase.",
            "An earthquake shook the vase off its shelf.",
            "Every pupil took part.",
            "The four pupils acted together.",
        ] {
            defers(&told(story));
        }
    }

    #[test]
    fn the_doer_is_told_apart_in_other_stories_too() {
        let cake = |story: &str| {
            format!("Somebody ate the last slice of cake. {story} It was one of Ada, Bob, Cy and Dee. {TALK} Who ate the cake? Answer with the name only.")
        };
        for story in [
            "The dog ate the cake.",
            "Grandma ate the cake.",
            "The cake was eaten by a mouse.",
        ] {
            defers(&cake(story));
        }
    }
}

mod ring {
    use super::*;

    const ASK: &str = "Starting with Ana and going clockwise round the table, who sits where? Give just a JSON array of the five names in that order.";

    fn five(facing: &str, clues: &str) -> String {
        format!("Five friends - Ana, Bo, Cai, Dee and Eli - sit in five evenly spaced seats round a circular table{facing}. {clues} {ASK}")
    }

    #[test]
    fn the_neighbour_of_somebody_is_the_one_who_sits_on_that_side() {
        says_json("Six friends sit in six evenly spaced seats round a circular table, all facing the centre. Hugo sits directly opposite Iris. Karl's clockwise neighbour is Lena. Mats is not next to Hugo. Nora is not next to Iris. Karl is not next to Iris. Starting with Hugo and going clockwise round the table, who sits where? Give just a JSON array of the six names in that order.", r#"["Hugo","Karl","Lena","Iris","Mats","Nora"]"#);
        let inward = ", all facing the centre";
        for clues in [
            "Ana's anticlockwise neighbour is Cai. Bo's clockwise neighbour is Dee. Ana is not next to Bo.",
            "Cai is Ana's anticlockwise neighbour. Bo's immediate clockwise neighbour is Dee. Ana is not next to Bo.",
        ] {
            says_json(&five(inward, clues), r#"["Ana","Eli","Bo","Dee","Cai"]"#);
        }
        says_json(
            &five(inward, "Ana is Cai's clockwise neighbour. Bo is Dee's clockwise neighbour. Ana is not next to Dee."),
            r#"["Ana","Eli","Dee","Bo","Cai"]"#,
        );
    }

    #[test]
    fn a_place_beside_somebody_is_not_that_persons_place() {
        for clue in [
            "The person to Bo's immediate left is Dee.",
            "On Bo's immediate left is Dee.",
            "To Bo's left sits Dee.",
        ] {
            let prompt = five(
                ", all facing the centre",
                &format!("{clue} Cai sits immediately to the left of Ana. Ana is not next to Bo."),
            );
            defers(&prompt);
        }
    }

    #[test]
    fn one_of_two_is_not_both() {
        defers("Five friends sit in five evenly spaced seats round a circular table, all facing the centre. Their names are Lou, Vic, Pam, Jem and Kit. Jem and Kit are neighbours. Lou sits next to one of Jem and Vic. Pam is immediately clockwise from Kit. Starting with Lou and going clockwise round the table, who sits where? Give just a JSON array of the five names in that order.");
        for clue in [
            "Ana sits next to one of Bo and Eli.",
            "Ana is beside one of the two friends Bo and Eli.",
            "One of Bo and Eli sits next to Ana.",
        ] {
            defers(&five("", &format!("{clue} Dee is immediately clockwise from Bo. Eli is immediately clockwise from Cai.")));
        }
    }

    #[test]
    fn left_and_right_need_everybody_facing_the_middle() {
        let clues = "Bo sits immediately to the left of Ana. Cai sits immediately to the left of Bo. Dee sits immediately to the left of Cai.";
        for facing in [
            ", all facing the centre",
            ", each facing the centre",
            " and all face the centre",
        ] {
            says_json(&five(facing, clues), r#"["Ana","Bo","Cai","Dee","Eli"]"#);
        }
        for facing in [
            ", all with their backs facing the centre",
            ", some facing the centre",
            ", one of them facing the centre",
            ", with only two facing the centre",
            ", most of them facing the centre",
            ", all with their backs to the centre",
            "",
        ] {
            defers(&five(facing, clues));
        }
    }

    #[test]
    fn an_order_told_by_the_list_of_names_is_a_clue() {
        let rest = "Hugo sits directly opposite Iris. Lena is in the seat immediately clockwise from Karl. Mats is not next to Hugo. Nora is not next to Iris. Karl is not next to Iris. Starting with Hugo and going clockwise round the table, who sits where? Give just a JSON array of the six names in that order.";
        for told in [
            "Iris, Karl, Lena, Hugo, Mats and Nora sit in that order.",
            "Iris, Karl, Lena, Hugo, Mats and Nora sit in this order.",
            "Iris, Karl, Lena, Hugo, Mats and Nora sit exactly as listed.",
            "They sit in the order given.",
        ] {
            defers(&format!("Six friends sit in six evenly spaced seats round a circular table, all facing the centre. {told} {rest}"));
        }
    }
}

mod race {
    use super::*;

    const ASK: &str =
        "Give just a JSON array of the five names in finishing order, first place to last.";
    const OPENING: &str =
        "Five runners - Abe, Bea, Cal, Dot and Eli - finished a race with no ties.";

    #[test]
    fn one_of_two_is_not_both() {
        says_json(
            &format!("{OPENING} Dot won. Eli finished second. Bea finished ahead of Cal. Abe finished ahead of Bea and Cal. {ASK}"),
            r#"["Dot","Eli","Abe","Bea","Cal"]"#,
        );
        for clue in [
            "Abe finished ahead of one of Bea and Cal.",
            "Abe finished behind one of Dot and Eli.",
            "Abe beat one of the two runners Bea and Cal.",
            "One of Bea and Cal finished behind Abe.",
        ] {
            defers(&format!(
                "{OPENING} Dot won. Eli finished second. Bea finished ahead of Cal. {clue} {ASK}"
            ));
        }
    }

    #[test]
    fn an_order_told_by_the_list_of_names_is_a_clue() {
        let rest = "Exactly one runner finished between Abe and Cal. Dot finished immediately after Cal. Abe finished ahead of Bea. Bea finished ahead of Cal. Eli was last.";
        says_json(
            &format!("{OPENING} {rest} {ASK}"),
            r#"["Abe","Bea","Cal","Dot","Eli"]"#,
        );
        for told in [
            "Bea, Abe, Cal, Dot and Eli finished in that order.",
            "Bea, Abe, Cal, Dot and Eli finished in sequence.",
            "Bea, Abe, Cal, Dot and Eli crossed the line one after another.",
            "Bea, Abe, Cal, Dot and Eli finished.",
            "They finished in the order listed.",
        ] {
            defers(&format!("{OPENING} {told} {rest} {ASK}"));
            defers(&format!("{OPENING} {rest} {told} {ASK}"));
        }
    }
}

mod kinds {
    use super::*;

    fn four(names: &str, extra: &str, talk: &str) -> String {
        format!("Each of four islanders - {names} - is either a knight, whose every statement is true, or a knave, whose every statement is false. {extra} {talk} Which of the four are knaves? Reply with only a JSON array of the knaves' names in alphabetical order.")
    }

    #[test]
    fn a_part_of_a_kind_does_not_count_the_kind() {
        let first = "Kit says: \"Ida is a knight and Hal is a knave.\" Abel says: \"At least one of Hal and Kit is a knave.\" Hal says: \"Abel is not a knight.\" Ida says: \"Hal and I are not the same kind.\"";
        let second = "Jem says: \"Lou never lies.\" Ida says: \"Zoe and Jem are not both knaves.\" Zoe says: \"Lou, Jem and Ida are not all knights.\" Lou says: \"Zoe and Ida are of different kinds.\"";
        says_json(
            &four(
                "Kit, Abel, Hal and Ida",
                "Exactly one of them is a knave.",
                first,
            ),
            r#"["Hal"]"#,
        );
        says_json(
            &four(
                "Kit, Abel, Hal and Ida",
                "There is exactly one knave on the island.",
                first,
            ),
            r#"["Hal"]"#,
        );
        for extra in [
            "One of the knaves is a baker.",
            "One of the knaves is tall.",
            "Exactly one of the knaves plays chess.",
            "One knave is a baker.",
            "There is one knave in the bakery.",
            "One knave lives at the harbour.",
        ] {
            defers(&four("Kit, Abel, Hal and Ida", extra, first));
        }
        for extra in [
            "Two of the knights are bakers.",
            "Two of the knights live by the harbour.",
            "Two knights are bakers.",
        ] {
            defers(&four("Jem, Ida, Zoe and Lou", extra, second));
        }
    }

    #[test]
    fn what_is_said_of_everybodys_honesty_is_a_fact() {
        let three = |extra: &str| {
            format!("Each of three islanders is either a knight, whose every statement is true, or a knave, whose every statement is false. {extra} Ann says: \"Ben is a knave.\" Ben says: \"Ann and Cat are the same kind.\" Cat says: \"Ben is a knight.\" Who are the knaves? Reply with only a JSON array of the names in alphabetical order.").replace("  ", " ")
        };
        says_json(&three(""), r#"["Ben","Cat"]"#);
        for extra in [
            "Each of the three islanders makes a false statement.",
            "All three speak truly.",
            "All three are sincere.",
            "Everyone here lies.",
            "Everybody speaks the truth today.",
            "Ann, Ben and Cat all speak truly.",
            "The three islanders are all knaves.",
            "Ann, Ben and Cat are all knights.",
            "The three always agree.",
        ] {
            defers(&three(extra));
        }
    }
}

mod league {
    use super::*;

    fn table(met: &str, totals: &str) -> String {
        format!("Four teams - Reds, Blues, Greens and Golds - each played every other team {met}. A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. {totals}. What was the outcome of the match between Greens and Golds? Reply with the winning team's name only, or with the single word draw.")
    }

    const FINAL: &str = "The final totals were Reds 7, Blues 5, Greens 3 and Golds 1";

    #[test]
    fn once_with_a_condition_is_not_one_meeting() {
        for met in ["exactly once", "once", "just once", "once in the season"] {
            says(&table(met, FINAL), "Greens");
        }
        for met in [
            "at most once",
            "at least once",
            "once a month",
            "once a week",
            "once on each ground",
            "once per season",
            "once every spring",
            "about once",
            "no more than once",
            "once or more",
            "once in each half of the season",
            "at least one time",
            "once if possible",
            "once, or not at all",
            "once or twice",
        ] {
            defers(&table(met, FINAL));
        }
    }

    #[test]
    fn a_count_of_teams_is_not_a_count_of_round_robins() {
        let robin = |kind: &str| {
            format!("Four teams - Reds, Blues, Greens and Golds - played {kind}, so each team met each of the other three once. A win earns 3 points, a draw earns each side 1 point, and a loss earns 0. {FINAL}. What was the outcome of the match between Greens and Golds? Reply with the winning team's name only, or with the single word draw.")
        };
        says(&robin("a single round robin"), "Greens");
        says(&robin("a full round robin"), "Greens");
        for kind in [
            "a double round robin",
            "a triple round robin",
            "three full round robins",
            "two round-robins",
        ] {
            defers(&robin(kind));
        }
    }

    #[test]
    fn totals_that_are_not_the_real_ones_decline() {
        for word in [
            "predicted",
            "expected",
            "projected",
            "target",
            "estimated",
            "simulated",
            "half-time",
        ] {
            defers(&table("exactly once", &FINAL.replace("final", word)));
        }
        defers(&table(
            "exactly once",
            &FINAL.replace("final totals were", "totals were predicted to be"),
        ));
    }
}

mod row {
    use super::*;

    const CAST: &str = "Anna, Boris, Clara, Dmitri and Elena have one hut each, and each hut holds one different item: a drum, a kite, a globe, a violin or a clock.";
    const CLUES: &str = "Clara's hut is immediately to the right of the hut holding the globe. Anna's hut is at one end of the row. The violin is in hut 3. Boris's hut is to the left of Dmitri's, with at least one hut between them. Elena's hut number is even, and her hut holds neither the kite nor the clock. The drum is in a hut directly next to Anna's. Boris does not have the globe. The clock is in a lower-numbered hut than the kite.";

    fn huts(early: &str, late: &str) -> String {
        format!("Five huts in a row are numbered 1 to 5 from left to right. {early} {CAST} {late} {CLUES} Who has which hut? Reply with only a JSON array of the five names in hut order from 1 to 5.").replace("  ", " ")
    }

    #[test]
    fn a_clue_in_front_of_the_cast_is_not_dropped() {
        says_json(
            &huts("", ""),
            r#"["Boris","Elena","Clara","Dmitri","Anna"]"#,
        );
        for early in [
            "The drum is in hut 5.",
            "The kite is not in hut 5.",
            "The globe and the clock are in huts 1 and 5.",
            "Hut 5 holds the drum.",
        ] {
            defers(&huts(early, ""));
        }
    }

    #[test]
    fn a_place_beside_somebody_is_not_that_persons_place() {
        for clue in [
            "The hut to Boris's immediate left is Elena's.",
            "On Boris's immediate left is Elena.",
            "Every hut holds every item.",
        ] {
            defers(&huts("", clue));
        }
    }
}

mod grid {
    use super::*;

    fn three(extra: &str, ask: &str) -> String {
        format!("Mona, Nils and Orla each play a different instrument - harp, oboe or cello - and each drink a different tea - mint, black or green. {extra} Mona plays the harp. The oboe player drinks mint. Nils does not play the oboe. Mona does not drink green. {ask} Reply with only a JSON object whose keys are the three names.").replace("  ", " ")
    }

    #[test]
    fn lists_set_against_each_other_and_rules_for_all_are_no_setting() {
        let plays = "Who plays what instrument?";
        for extra in [
            "Harp, oboe and cello go with mint, black and green respectively.",
            "Harp, oboe and cello go with mint, black and green.",
            "The harp, the oboe and the cello match mint, black and green in that order.",
            "Mona, Nils and Orla play the cello, the harp and the oboe respectively.",
            "Each person drinks every tea.",
            "Everyone plays every instrument.",
            "Everybody drinks all three teas.",
            "Each of them drinks all the teas.",
        ] {
            defers(&three(extra, plays));
            defers(&three(extra, "Which tea does each person drink?"));
        }
    }
}
