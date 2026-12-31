//! The same data under another question, another reply order or a changed
//! rule: the tool must not hand over its usual figure.
use super::solve;

/// Each question put after the story must be left alone, and the last one,
/// the usual question, must still be answered.
#[track_caller]
fn only_the_usual(story: &str, usual: (&str, &str), others: &[&str]) {
    let task = format!("{story} {}", usual.0);
    assert_eq!(solve(&task).as_deref(), Some(usual.1), "{task}");
    let answered: Vec<_> = others
        .iter()
        .filter_map(|other| Some((other, solve(&format!("{story} {other}"))?)))
        .collect();
    assert!(answered.is_empty(), "{story} {answered:#?}");
}

#[track_caller]
fn defers(tasks: &[&str]) {
    for task in tasks {
        assert_eq!(solve(task), None, "{task}");
    }
}

const TOWNS: &str =
    "Four towns are joined by these two-way roads, with lengths in km: Avon-Brook 7, \
     Avon-Crag 12, Brook-Crag 4, Crag-Dell 9, Brook-Dell 15.";
const VILLAGES: &str = "Five villages are joined by these two-way lanes, with lengths in miles: \
     Elm-Fern 3, Elm-Gorse 8, Fern-Gorse 4, Gorse-Holly 6, Fern-Holly 11, Holly-Ivy 5.";

#[test]
fn another_question_about_routes_is_deferred() {
    only_the_usual(
        TOWNS,
        (
            "What is the length in km of the shortest route from Avon to Dell? Reply with digits only.",
            "20",
        ),
        &[
            "How much longer is the shortest route from Avon to Dell when the Brook-Crag road is closed? Reply with digits only.",
            "By how many km does the shortest route from Avon to Dell grow when the Brook-Crag road is closed? Reply with digits only.",
            "How many shortest routes are there from Avon to Dell? Reply with digits only.",
            "What is the shortest road in km between Avon and Crag? Reply with digits only.",
            "What is the shortest time in minutes from Avon to Dell? Reply with digits only.",
            "What is the lowest cost from Avon to Dell? Reply with digits only.",
            "What is the length in tens of km of the shortest route from Avon to Dell? Reply with digits only.",
            "What is the length in km of the shortest route from Brook to Dell through all the others? Reply with digits only.",
            "What is the length in km of the shortest route from Avon to Dell and from Dell to Avon? Reply with digits only.",
            "The Brook-Crag road may be closed. What is the length in km of the shortest route from Avon to Dell? Reply with digits only.",
        ],
    );
    only_the_usual(
        VILLAGES,
        (
            "What is the shortest distance in miles from Elm to Ivy? Give only the number.",
            "18",
        ),
        &[
            "How many miles longer is the shortest route from Elm to Ivy when the Fern-Gorse lane is closed? Give only the number.",
            "How many miles are added to the shortest route from Elm to Ivy when the Fern-Gorse lane is closed? Give only the number.",
            "What is the difference in miles between the shortest route from Elm to Ivy and the one with the Fern-Gorse lane closed? Give only the number.",
            "How many villages lie on the shortest route from Elm to Ivy? Give only the number.",
            "How many lanes does the shortest route from Elm to Ivy use? Give only the number.",
            "How long is the longest lane on the shortest route from Elm to Ivy? Give only the number.",
            "What is the average lane length on the shortest route from Elm to Ivy? Give only the number.",
            "What is the shortest lane in miles between Elm and Gorse? Give only the number.",
            "How many hours is the shortest walk from Elm to Ivy? Give only the number.",
            "What is the cheapest route from Elm to Ivy? Give only the number.",
            "What is the length in dozens of miles of the shortest route from Elm to Ivy? Give only the number.",
            "What is the shortest distance in miles from Elm to Ivy and back? Give only the number.",
            "What is the shortest distance in miles from Elm to Ivy through every other village? Give only the number.",
            "The Fern-Gorse lane might be flooded. What is the shortest distance in miles from Elm to Ivy? Give only the number.",
            "Perhaps the Fern-Gorse lane is closed. What is the shortest distance in miles from Elm to Ivy? Give only the number.",
            "What is the shortest distance in miles from Elm to Ivy? Add 4. Give only the number.",
            "What is the shortest distance in miles from Elm to Ivy? Then double it. Give only the number.",
            "What is the shortest distance in miles from Elm to Ivy? Give only the number of lanes.",
            "What is the shortest distance in miles from Elm to Ivy? Reply with the number of digits only.",
        ],
    );
}

#[test]
fn another_question_about_a_network_is_deferred() {
    let farms = "Four farms are to be joined into one network by cables, so that every farm can \
         reach every other, possibly by way of other farms. Cables can be laid only along these \
         routes, at these costs in thousands of crowns: Ash-Birch 12, Ash-Cedar 9, Birch-Cedar \
         7, Birch-Dove 14, Cedar-Dove 16.";
    only_the_usual(
        farms,
        (
            "What is the least total cost of the network in thousands of crowns? Reply with digits only.",
            "30",
        ),
        &[
            "How much is the cheapest cable in thousands of crowns? Reply with digits only.",
            "What is the cost of the cheapest cable in thousands of crowns? Reply with digits only.",
            "What is the least total cost of the network in thousands of pounds? Reply with digits only.",
            "What is the least total cost of the network in pounds? Reply with digits only.",
            "What is the lowest cost of a cable in thousands of crowns? Reply with digits only.",
            "What is the total cost of all the cables in thousands of crowns? Reply with digits only.",
            "How much is saved by the cheapest network against laying them all, in thousands of crowns? Reply with digits only.",
            "How much does the dearest cable of the cheapest network cost in thousands of crowns? Reply with digits only.",
            "What is the least average cost of a cable in the network in thousands of crowns? Reply with digits only.",
            "What is the least total cost of the network in thousands of crowns? Reply with only the number of cables.",
        ],
    );
}

const PROJECT: &str =
    "A project has five tasks. Their durations in days are: A 4, B 6, C 9, D 5, E 2. \
     A task can start only when all its prerequisites are finished: C needs A; D needs B; E \
     needs C and D. A and B have no prerequisites, and any number of tasks may run at the same \
     time.";

#[test]
fn another_question_about_a_plan_is_deferred() {
    only_the_usual(
        PROJECT,
        (
            "What is the shortest possible duration of the whole project in days? Reply with digits only.",
            "15",
        ),
        &[
            "What is the least number of workers needed to finish in the shortest time in days? Reply with digits only.",
            "What is the total number of days of work at least? Reply with digits only.",
            "What is the least number of days of labour for the whole project? Reply with digits only.",
            "What is the least number of tasks on the critical path? Reply with digits only.",
            "How many days does the shortest task take? Reply with digits only.",
            "What is the shortest duration of a task in days? Reply with digits only.",
            "What is the least number of days for one worker to do the whole project? Reply with digits only.",
            "What is the least number of days until half the project is done? Reply with digits only.",
            "How many days are saved at least by running tasks at the same time? Reply with digits only.",
            "What is the shortest possible duration of the whole project in weeks? Reply with digits only.",
            "What is the shortest possible duration of the whole project in days? Reply with the number of digits only.",
            "What is the shortest possible duration of the whole project in days? Reply with only the number of tasks.",
            "What is the shortest possible duration of the whole project in days? Subtract 2. Reply with digits only.",
        ],
    );
    for needs in [
        "any of C and D",
        "either of C and D",
        "one of C and D",
        "at least one of C and D",
    ] {
        let task = format!(
            "{} What is the shortest possible duration of the whole project in days? Reply with digits only.",
            PROJECT.replace("needs C and D", &format!("needs {needs}")),
        );
        assert_eq!(solve(&task), None, "{task}");
    }
}

#[test]
fn another_question_about_shared_workers_is_deferred() {
    let job = "A job consists of four tasks with these durations in hours: P 4, Q 3, R 5, S 2. A \
         task can start only when the tasks it depends on are finished: R depends on P; S \
         depends on P and Q. Only two workers are available. Each task is done by one worker \
         from start to finish without a break, a worker does one task at a time, and either \
         worker can do any task.";
    let usual = "What is the least number of hours in which the whole job can be completed? Reply with digits only.";
    only_the_usual(
        job,
        (usual, "9"),
        &[
            "What is the least number of hours for one worker to do the whole job? Reply with digits only.",
            "What is the least number of hours in which a single worker can complete the whole job? Reply with digits only.",
            "How many hours is a worker idle at least? Reply with digits only.",
            "What is the smallest number of workers for the whole job? Reply with digits only.",
            "How many hours sooner at most is the whole job done than by one worker? Reply with digits only.",
        ],
    );
    for by in [
        "is done by two workers",
        "needs two workers",
        "is done by both workers",
        "takes two workers",
    ] {
        let task = format!("{} {usual}", job.replace("is done by one worker", by));
        assert_eq!(solve(&task), None, "{task}");
    }
}

#[test]
fn another_question_about_containers_is_deferred() {
    only_the_usual(
        "Five video files of 47, 43, 41, 38 and 36 GB must be copied onto memory cards that each \
         hold exactly 80 GB. A file cannot be split between cards.",
        (
            "What is the smallest number of cards that can hold all five files? Reply with digits only.",
            "3",
        ),
        &[
            "How many GB are left free on the smallest number of cards? Reply with digits only.",
            "How many files are on the fullest card at least? Reply with digits only.",
            "How many full cards are there at least? Reply with digits only.",
            "How many cards are needed at most? Reply with digits only.",
            "How many files need a card of their own at least? Reply with digits only.",
            "How many GB do the files take at least? Reply with digits only.",
            "What is the least number of GB on one card? Reply with digits only.",
            "What is the smallest number of files on a card? Reply with digits only.",
            "How many cards are left empty at least? Reply with digits only.",
            "What is the smallest number of cards that can hold all five files? Reply with only the number of files.",
            "What is the smallest number of cards that can hold all five files? Add 1. Reply with digits only.",
        ],
    );
}

#[test]
fn another_question_about_coins_is_deferred() {
    let toll =
        "The kingdom of Vell mints only coins worth 1, 9, 12 and 25 grots. A toll of exactly \
         83 grots must be paid with the fewest coins possible, and no change is given.";
    only_the_usual(
        toll,
        (
            "How many coins are handed over? Reply with digits only.",
            "5",
        ),
        &[
            "How many grots is the largest coin? Reply with digits only.",
            "How many old coins are handed over? Reply with digits only.",
            "How many equal coins are handed over? Reply with digits only.",
            "Which coins are handed over? Reply with digits only.",
            "How many grots are handed over? Reply with digits only.",
            "How much is the smallest coin used worth? Reply with digits only.",
            "How many coins of 25 grots are handed over? Reply with digits only.",
            "How many kinds of coins are used? Reply with digits only.",
            "How many more coins are needed for 84 grots? Reply with digits only.",
            "How many coins are handed over? Reply with only the number of grots.",
            "How many coins are handed over? Multiply by 2. Reply with digits only.",
        ],
    );
    for aim in [
        "fewest kinds of coins",
        "fewest different coins",
        "smallest number of types of coin",
        "fewest values of coins",
    ] {
        let task = format!(
            "{} How many coins are handed over? Reply with digits only.",
            toll.replace("fewest coins", aim),
        );
        assert_eq!(solve(&task), None, "{task}");
    }
}

#[test]
fn another_question_about_a_load_is_deferred() {
    let drone =
        "A cargo drone can lift at most 9 kg. Four parcels are waiting: stove, 4 kg, worth 19 \
         credits; tent, 7 kg, worth 20; rope, 3 kg, worth 12; camera, 2 kg, worth 9. Each \
         parcel is either taken whole or left behind.";
    only_the_usual(
        drone,
        (
            "What is the greatest total worth that can be carried? Reply with digits only.",
            "40",
        ),
        &[
            "What is the greatest total weight that can be carried? Reply with digits only.",
            "What is the greatest load in kg that can be carried? Reply with digits only.",
            "What is the greatest number of parcels that can be carried? Reply with digits only.",
            "What is the greatest total worth in dollars that can be carried? Reply with digits only.",
            "What is the greatest total worth that can be carried? Reply with only the number of parcels.",
            "What is the greatest total worth that can be carried? Reply with the number of digits only.",
            "What is the greatest total worth that can be carried? Reply with digits only, in hours.",
            "What is the greatest worth of a parcel? Reply with digits only.",
            "What is the greatest total worth of two parcels that can be carried? Reply with digits only.",
            "What is the greatest total worth that is left behind? Reply with digits only.",
            "What is the greatest total worth that can be carried? Reply with only the weight.",
        ],
    );
    let list = "Reply with only a JSON array of the chosen parcel names in alphabetical order.";
    let set = format!("Which set of parcels has the greatest total worth without exceeding the weight limit? {list}");
    let others = [
        "Which pair of parcels has the greatest total worth without exceeding the weight limit?",
        "Which two parcels have the greatest total worth without exceeding the weight limit?",
        "Which parcel has the greatest worth?",
        "Which parcels are left behind for the greatest total worth?",
        "Which set of parcels has the greatest total weight without exceeding the weight limit?",
        "Which set of three parcels has the greatest total worth without exceeding the weight limit?",
    ]
    .map(|other| format!("{other} {list}"));
    only_the_usual(
        drone,
        (&set, "[\"camera\",\"rope\",\"stove\"]"),
        &others.each_ref().map(String::as_str),
    );
}

#[test]
fn another_question_about_a_grid_is_deferred() {
    let grid = "A robot moves on a grid from (0,0) to (5,4). Each step goes one unit right or one \
         unit up. It must not pass through the points (2,1) and (3,3).";
    only_the_usual(
        grid,
        ("How many different routes are there? Reply with digits only.", "33"),
        &[
            "How many routes are ruled out? Reply with digits only.",
            "How many routes are lost to the closed points? Reply with digits only.",
            "How many routes pass through the points? Reply with digits only.",
            "How many fewer routes are there than without the closed points? Reply with digits only.",
            "How many different routes are there for two robots? Reply with digits only.",
            "How many different routes are there? Reply with digits and the unit.",
            "How many steps does a route have? Reply with digits only.",
            "How many points does a route pass? Reply with digits only.",
            "How many shortest routes are there? Add 1. Reply with digits only.",
            "How many different routes are there? Double the result. Reply with digits only.",
        ],
    );
    for rule in [
        "through both the points",
        "through both of the points",
        "through both points",
        "through all the points",
    ] {
        let task = format!(
            "{} How many different routes are there? Reply with digits only.",
            grid.replace("through the points", rule),
        );
        assert_eq!(solve(&task), None, "{task}");
    }
}

#[test]
fn a_move_for_one_jug_only_is_deferred() {
    let jugs =
        "You have an unmarked 3-litre jug and an unmarked 4-litre jug, both empty, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; or pour from one jug into the other until the first is \
         empty or the second is full, whichever happens first.";
    let usual = "What is the smallest number of moves after which one of the jugs holds exactly 1 litres? Reply with digits only.";
    only_the_usual(
        jugs,
        (usual, "2"),
        &[
            "What is the smallest number of litres drawn from the tap until one of the jugs holds exactly 1 litres? Reply with digits only.",
            "What is the smallest number of fillings after which one of the jugs holds exactly 1 litres? Reply with digits only.",
        ],
    );
    for (from, to) in [
        ("pour from one jug", "pour from the 3-litre jug"),
        ("pour from one jug", "pour from the 4-litre jug"),
        ("fill one jug", "fill the 3-litre jug"),
        ("fill one jug", "fill only the 4-litre jug"),
        ("empty one jug", "empty the 4-litre jug"),
        ("fill one jug", "fill the first jug"),
        ("fill one jug", "fill both jugs"),
        ("both empty", "neither empty"),
    ] {
        let task = format!("{} {usual}", jugs.replace(from, to));
        assert_eq!(solve(&task), None, "{task}");
    }
}

#[test]
fn a_bare_graph_with_another_reply_order_is_deferred() {
    let graph =
        "An undirected weighted graph has edges A-B: 4, A-C: 9, B-C: 3, C-D: 2, B-D: 8. What \
         is the length of the shortest path from A to D?";
    only_the_usual(
        graph,
        ("Return only the number.", "9"),
        &[
            "Return only the number of edges.",
            "Return only the number of nodes on it.",
            "Return only the number of hops.",
            "Return only the number of digits.",
        ],
    );
    defers(&[
        "An undirected weighted graph has edges P-Q: 6, P-R: 2, Q-R: 3, R-S: 7. What is the shortest \
         path from P to S? Return only the number of edges.",
    ]);
}

#[test]
fn usual_questions_in_other_dress_are_still_answered() {
    for (task, expected) in [
        (
            format!("{TOWNS} What is the length in km of the shortest route from Avon to Dell when every road is open, and what is it on a day when the Brook-Crag road is closed? Reply with only a JSON object with the keys \"open\" and \"closed\" and whole-number values."),
            r#"{"open":20,"closed":21}"#,
        ),
        (
            "Building a boat involves four jobs, which take the following numbers of days: K 3, L 6, M 4, N 2. No job may begin until every job it relies on is complete: M relies on K; N relies on L and M. K and L rely on nothing, and there is no limit on how many jobs can be under way at once. What is the least number of days in which the whole boat can be built, and what is the largest number of extra days that job L by itself could take, beyond its stated time, without making that least number any bigger? Answer with only a JSON object with the keys \"days\" and \"slack\", both integers.".to_string(),
            r#"{"days":9,"slack":1}"#,
        ),
        (
            "Shops in a small republic accept three kinds of coin, worth 1, 7 and 10 dram. A customer who owes exactly 24 dram will not receive any change and wishes to hand over as few coins as she can. List the coins she hands over. Format: a JSON array of numbers, one entry per coin (so a value appears as many times as it is used), sorted from the highest value to the lowest, with no other text.".to_string(),
            "[10,7,7]",
        ),
    ] {
        assert_eq!(solve(&task).as_deref(), Some(expected), "{task}");
    }
}

#[test]
fn a_rate_or_a_multiple_in_the_data_is_deferred() {
    defers(&[
        "A sledge can carry at most 9 kg. Three crates are waiting: salt, 4 kg, worth 19 crowns each kg; \
         wool, 7 kg, worth 20; tin, 3 kg, worth 12. Each crate is either taken whole or left behind. \
         What is the greatest total worth that can be carried? Reply with digits only.",
        "Five pairs of parcels of 47, 43, 41, 38 and 36 kg must go into lockers that each hold exactly \
         80 kg. A parcel cannot be split between lockers. What is the smallest number of lockers that \
         can hold all the parcels? Reply with digits only.",
    ]);
}
