//! Wordings a third person might use: new stories and values, answers
//! worked out by exhaustive search, and near misses that must be declined.
use super::solve;

#[track_caller]
fn answers(task: &str, expected: &str) {
    assert_eq!(solve(task).as_deref(), Some(expected), "{task}");
}

#[track_caller]
fn defers(task: &str) {
    assert_eq!(solve(task), None, "{task}");
}

#[test]
fn reworded_shortest_route_is_answered() {
    answers(
        "A valley has six farms. The tracks between them run both ways and are listed here with \
         their lengths in furlongs; no other tracks exist: Alder-Beck 6, Alder-Croft 11, \
         Beck-Croft 4, Beck-Dale 9, Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, \
         Edge-Ford 6. Find the shortest distance in furlongs from Alder to Ford. Then find it \
         again assuming the Dale-Edge track is washed out. Reply with a JSON object only, with \
         keys \"usual\" and \"washed_out\" and integer values.",
        "{\"usual\":26,\"washed_out\":27}",
    );
    answers(
        "Here is the complete list of paths, each usable in either direction, linking six farms, \
         with distances in leagues: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. How long is the \
         shortest journey from Alder to Ford with every path open? And how long is it if the \
         Dale-Edge path cannot be used? Give your answer as a JSON object with the keys \
         \"all_open\" and \"blocked\", both whole numbers, and nothing else.",
        "{\"all_open\":26,\"blocked\":27}",
    );
    answers(
        "Between six farms there are only the following cart tracks, all two-way (lengths in km): \
         Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, Croft-Dale 7, Croft-Edge 13, \
         Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. What is the shortest route, in km, from Alder to \
         Ford normally, and what does it become when the track between Dale and Edge is closed \
         for repairs? Respond with JSON only: an object with keys \"before\" and \"after\" \
         holding integers.",
        "{\"before\":26,\"after\":27}",
    );
    answers(
        "Six farms are joined by tracks that can be walked in both directions. The full list, \
         with each length in miles, is: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. What is the least \
         distance in miles that one must walk to get from Alder to Ford? Just the number.",
        "26",
    );
    answers(
        "The only roads among six farms are two-way and have these lengths in km: Alder-Beck 6, \
         Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, \
         Dale-Ford 12, Edge-Ford 6. The Dale-Edge road is shut today. How many km is the shortest \
         drive from Alder to Ford? Answer with digits only.",
        "27",
    );
}

#[test]
fn reworded_shortest_route_is_deferred() {
    defers(
        "Six farms are joined by tracks that can be walked in both directions. The full list, \
         with each length in miles, is: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. Every track also \
         costs a toll of 2. What is the least distance in miles that one must walk to get from \
         Alder to Ford? Just the number.",
    );
    defers(
        "Six farms are joined by tracks that can be walked in both directions. The full list, \
         with each length in miles, is: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. What is the \
         greatest distance in miles that one must walk to get from Alder to Ford? Just the \
         number.",
    );
    defers(
        "Six farms are joined by tracks that can be walked in both directions. The full list, \
         with each length in miles, is: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. The valley was \
         mapped 3 years ago. What is the least distance in miles that one must walk to get from \
         Alder to Ford? Just the number.",
    );
    defers(
        "Six farms are joined by tracks that can be walked in both directions. The full list, \
         with each length in miles, is: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. What is the least \
         distance in miles that one must walk to get from Alder to Ford? What would it be if the \
         Beck-Croft track were twice as long? Just the number.",
    );
    defers(
        "Six farms are joined by tracks that can be walked in one direction only. The full list, \
         with each length in miles, is: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. What is the least \
         distance in miles that one must walk to get from Alder to Ford? Just the number.",
    );
    defers(
        "The only roads among six farms are two-way and have these lengths in km: Alder-Beck 6, \
         Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, \
         Dale-Ford 12, Edge-Ford 6. The Dale-Edge road is open again today. How many km is the \
         shortest drive from Alder to Ford? Answer with digits only.",
    );
    defers(
        "Here is the complete list of paths, each usable in either direction, linking six farms, \
         with distances in leagues: Alder-Beck 6, Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, \
         Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, Dale-Ford 12, Edge-Ford 6. How long is the \
         shortest journey from Alder to Ford with every path open? And how long is it if the \
         Dale-Edge path must be used? Give your answer as a JSON object with the keys \
         \"all_open\" and \"blocked\", both whole numbers, and nothing else.",
    );
    defers(
        "The only roads among six farms are two-way and have these lengths in km: Alder-Beck 6, \
         Alder-Croft 11, Beck-Croft 4, Beck-Dale 9, Croft-Dale 7, Croft-Edge 13, Dale-Edge 5, \
         Dale-Ford 12, Edge-Ford 6. The Dale-Edge road is shut today. The drive must pass through \
         Croft. How many km is the shortest drive from Alder to Ford? Answer with digits only.",
    );
}

#[test]
fn reworded_joining_network_is_answered() {
    answers(
        "A council wants to connect six villages - Ash, Bay, Cove, Dune, Elm and Fen - with water \
         mains so that every village is linked to every other, directly or indirectly. The only \
         possible mains and their costs, in thousands of pounds, are: Ash-Bay 14, Ash-Cove 8, \
         Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen 12, Elm-Fen 7. \
         The council has already promised to build the Ash-Bay main, so it must be part of the \
         plan. What is the minimum total cost in thousands of pounds? Answer with the number \
         only.",
        "40",
    );
    answers(
        "Six villages (Ash, Bay, Cove, Dune, Elm and Fen) are to be linked up by pipelines; it is \
         enough that one can get from any village to any other, perhaps through others. A \
         pipeline may be built only between these pairs, at the cost shown in millions of kroner: \
         Ash-Bay 14, Ash-Cove 8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, \
         Dune-Fen 12, Elm-Fen 7. Because of an old agreement the Ash-Bay pipeline has to be \
         included. What is the cheapest possible total cost, in millions of kroner? Reply with \
         digits only.",
        "40",
    );
    answers(
        "Six huts must all be connected, directly or through other huts, by power lines. Lines \
         can only be run on the following routes (cost of each in hundreds of dollars): Ash-Bay \
         14, Ash-Cove 8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen \
         12, Elm-Fen 7. What is the least total cost, in hundreds of dollars, of connecting all \
         six huts? Give only the number.",
        "34",
    );
    answers(
        "Six islands need ferry cables so that the whole group forms one connected network. The \
         table of allowed cables with their prices in thousands of marks is: Ash-Bay 14, Ash-Cove \
         8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen 12, Elm-Fen \
         7. The Ash-Bay cable is compulsory. Find the smallest total price, in thousands of \
         marks, of a network joining all the islands. Answer with digits only.",
        "40",
    );
}

#[test]
fn reworded_joining_network_is_deferred() {
    defers(
        "Six huts must all be connected, directly or through other huts, by power lines. Lines \
         can only be run on the following routes (cost of each in hundreds of dollars): Ash-Bay \
         14, Ash-Cove 8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen \
         12, Elm-Fen 7. No hut may have more than two lines. What is the least total cost, in \
         hundreds of dollars, of connecting all six huts? Give only the number.",
    );
    defers(
        "Six huts must all be connected, directly or through other huts, by power lines. Lines \
         can only be run on the following routes (cost of each in hundreds of dollars): Ash-Bay \
         14, Ash-Cove 8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen \
         12, Elm-Fen 7. What is the greatest total cost, in hundreds of dollars, of connecting \
         all six huts? Give only the number.",
    );
    defers(
        "Six huts must all be connected, directly or through other huts, by power lines. Lines \
         can only be run on the following routes (cost of each in hundreds of dollars): Ash-Bay \
         14, Ash-Cove 8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen \
         12, Elm-Fen 7. The budget is 90. What is the least total cost, in hundreds of dollars, \
         of connecting all six huts? Give only the number.",
    );
    defers(
        "Six huts must all be connected, directly or through other huts, by power lines. Lines \
         can only be run on the following routes (cost of each in hundreds of dollars): Ash-Bay \
         14, Ash-Cove 8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen \
         12, Elm-Fen 7. Suppose the Cove-Elm line were free. What is the least total cost, in \
         hundreds of dollars, of connecting all six huts? Give only the number.",
    );
    defers(
        "A council wants to connect six villages - Ash, Bay, Cove, Dune, Elm and Fen - with water \
         mains so that every village is linked to every other, directly or indirectly. The only \
         possible mains and their costs, in thousands of pounds, are: Ash-Bay 14, Ash-Cove 8, \
         Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen 12, Elm-Fen 7. \
         The council has already promised to build the Ash-Bay main, so it must not be part of \
         the plan. What is the minimum total cost in thousands of pounds? Answer with the number \
         only.",
    );
    defers(
        "Six islands need ferry cables so that the whole group forms one connected network. The \
         table of allowed cables with their prices in thousands of marks is: Ash-Bay 14, Ash-Cove \
         8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, Dune-Fen 12, Elm-Fen \
         7. The Ash-Bay cable is forbidden. Find the smallest total price, in thousands of marks, \
         of a network joining all the islands. Answer with digits only.",
    );
    defers(
        "Six villages (Ash, Bay, Cove, Dune, Elm and Fen) are to be linked up by pipelines; it is \
         enough that one can get from any village to any other, perhaps through others. A \
         pipeline may be built only between these pairs, at the cost shown in millions of kroner: \
         Ash-Bay 14, Ash-Cove 8, Bay-Cove 6, Bay-Dune 11, Cove-Dune 15, Cove-Elm 9, Dune-Elm 4, \
         Dune-Fen 12, Elm-Fen 7. Because of an old agreement the Ash-Bay pipeline has to be \
         included. What is the cheapest possible total cost, in thousands of kroner? Reply with \
         digits only.",
    );
}

#[test]
fn reworded_project_schedule_is_answered() {
    answers(
        "A kitchen refit is broken into seven jobs. Times in days: A 2, B 4, C 3, D 5, E 6, F 2, \
         G 3. Dependencies: C needs A; D needs A and B; E needs C; F needs C and D; G needs E and \
         F. A and B can begin straight away, and as many jobs as you like can go on at once. How \
         many days does the refit take at the least, and how many days longer than planned could \
         job F run, on its own, without making the refit finish any later? Answer with only a \
         JSON object with keys \"days\" and \"spare\" (integers).",
        "{\"days\":14,\"spare\":0}",
    );
    answers(
        "Seven tasks make up a software release. Their durations in hours are A 2, B 4, C 3, D 5, \
         E 6, F 2, G 3. Prerequisites: C requires A; D requires A and B; E requires C; F requires \
         C and D; G requires E and F. Tasks may overlap freely. What is the minimum total time in \
         hours to finish the release, and what is the total float of task D in hours? Return only \
         a JSON object with the keys \"minimum_time\" and \"float\".",
        "{\"minimum_time\":14,\"float\":0}",
    );
    answers(
        "To stage a play, seven tasks are needed, taking these numbers of weeks: A 2, B 4, C 3, D \
         5, E 6, F 2, G 3. C comes after A. D comes after A and B. E comes after C. F comes after \
         C and D. G comes after E and F. Any number of tasks can be in progress together. What is \
         the earliest that everything can be finished, in weeks, and by how many weeks could task \
         F alone be delayed without delaying that finish? Reply with only a JSON object with the \
         keys \"finish\" and \"delay\" and integer values.",
        "{\"finish\":14,\"delay\":0}",
    );
    answers(
        "A project consists of seven activities with durations (days) A 2, B 4, C 3, D 5, E 6, F \
         2, G 3. Precedence: A precedes C and D; B precedes D; C precedes E and F; D precedes F; \
         E precedes G; F precedes G. What is the length of the project in days if activities may \
         run in parallel? Reply with digits only.",
        "14",
    );
    answers(
        "Seven jobs make up a harvest. Job A takes 2 days. Job B takes 4 days. Job C takes 3 days \
         and needs A. Job D takes 5 days and needs A and B. Job E takes 6 days and needs C. Job F \
         takes 2 days and needs C and D. Job G takes 3 days and needs E and F. There is no limit \
         on how many jobs run at once. What is the least number of days for the whole harvest? \
         Answer with digits only.",
        "14",
    );
}

#[test]
fn reworded_project_schedule_is_deferred() {
    defers(
        "Seven jobs make up a harvest. Job A takes 2 days. Job B takes 4 days. Job C takes 3 days \
         and needs A. Job D takes 5 days and needs A and B. Job E takes 6 days and needs C. Job F \
         takes 2 days and needs C and D. Job G takes 3 days and needs E and F. There is no limit \
         on how many jobs run at once. Job E may not start before day 9. What is the least number \
         of days for the whole harvest? Answer with digits only.",
    );
    defers(
        "Seven jobs make up a harvest. Job A takes 2 days. Job B takes 4 days. Job C takes 3 days \
         and needs A. Job D takes 5 days and needs A and B. Job E takes 6 days and needs C. Job F \
         takes 2 days and needs C and D. Job G takes 3 days and needs E and F. There is no limit \
         on how many jobs run at once. What is the greatest number of days for the whole harvest? \
         Answer with digits only.",
    );
    defers(
        "Seven jobs make up a harvest. Job A takes 2 days. Job B takes 4 days. Job C takes 3 days \
         and needs A. Job D takes 5 days and needs A and B. Job E takes 6 days and needs C. Job F \
         takes 2 days and needs C and D. Job G takes 3 days and needs E and F. There is no limit \
         on how many jobs run at once. The farm has 4 ladders. What is the least number of days \
         for the whole harvest? Answer with digits only.",
    );
    defers(
        "Seven jobs make up a harvest. Job A takes 2 days. Job B takes 4 days. Job C takes 3 days \
         and needs A. Job D takes 5 days and needs A and B. Job E takes 6 days and needs C. Job F \
         takes 2 days and needs C and D. Job G takes 3 days and needs E and F. There is no limit \
         on how many jobs run at once. Assume job B takes twice as long. What is the least number \
         of days for the whole harvest? Answer with digits only.",
    );
    defers(
        "Seven jobs make up a harvest. Job A takes 2 days. Job B takes 4 days. Job C takes 3 days \
         and needs A. Job D takes 5 days and needs A and B. Job E takes 6 days and needs C. Job F \
         takes 2 days and needs C and D. Job G takes 3 days and needs E and F. There is no limit \
         on how many jobs run at once. Nobody works at the weekend. What is the least number of \
         days for the whole harvest? Answer with digits only.",
    );
    defers(
        "Seven jobs make up a harvest. Job A takes 2 days. Job B takes 4 days. Job C takes 3 days \
         and needs A or B. Job D takes 5 days and needs A and B. Job E takes 6 days and needs C. \
         Job F takes 2 days and needs C and D. Job G takes 3 days and needs E and F. There is no \
         limit on how many jobs run at once. What is the least number of days for the whole \
         harvest? Answer with digits only.",
    );
    defers(
        "Seven tasks make up a software release. Their durations in hours are A 2, B 4, C 3, D 5, \
         E 6, F 2, G 3. Prerequisites: C requires A; D requires A and B; E requires C; F requires \
         C and D; G requires E and F. Tasks may overlap freely. What is the minimum total time in \
         hours to finish the release, and what is the free float of task D in hours? Return only \
         a JSON object with the keys \"minimum_time\" and \"float\".",
    );
    defers(
        "To stage a play, seven tasks are needed, taking these numbers of weeks: A 2, B 4, C 3, D \
         5, E 6, F 2, G 3. C comes after A. D comes after A and B. E comes after C. F comes after \
         C and D. G comes after E and F. Any number of tasks can be in progress together. What is \
         the earliest that everything can be finished, in weeks, and by how many weeks could \
         tasks E and F together be delayed without delaying that finish? Reply with only a JSON \
         object with the keys \"finish\" and \"delay\" and integer values.",
    );
    defers(
        "A project consists of seven activities with durations (days) A 2, B 4, C 3, D 5, E 6, F \
         2, G 3. Precedence: A precedes C and D; B precedes D; C precedes E and F; D precedes F; \
         E precedes G; F precedes G. What is the length of the project in weeks if activities may \
         run in parallel? Reply with digits only.",
    );
}

#[test]
fn reworded_shared_workers_is_answered() {
    answers(
        "Two electricians have to wire a house. The work is split into seven jobs lasting (in \
         hours): A 2, B 4, C 3, D 5, E 6, F 2, G 3. Order constraints: C needs A; D needs A and \
         B; E needs C; F needs C and D; G needs E and F. Each job is done by exactly one \
         electrician, who cannot stop until it is finished, and either electrician can do any \
         job. What is the smallest number of hours in which all seven jobs can be finished? \
         Digits only.",
        "14",
    );
    answers(
        "A boatyard has three shipwrights and seven tasks whose lengths in days are A 2, B 4, C \
         3, D 5, E 6, F 2, G 3. A task cannot start before its prerequisites are complete: C \
         requires A; D requires A and B; E requires C; F requires C and D; G requires E and F. \
         Any shipwright can do any task, a shipwright handles one task at a time, and a task once \
         started is finished by the same shipwright without a break. What is the minimum number \
         of days needed to complete every task? Answer with digits only.",
        "14",
    );
    answers(
        "A workshop employs two joiners. A cabinet takes six jobs, whose lengths in hours are: P \
         6, Q 2, R 5, S 4, T 3, U 7. R needs P; S needs P and Q; T needs Q; U needs R and S. Any \
         joiner can do any job, each joiner works on one job at a time, and a job that has been \
         started is carried through to the end without a break. What is the minimum number of \
         hours needed to finish the cabinet? Answer with digits only.",
        "18",
    );
}

#[test]
fn reworded_shared_workers_is_deferred() {
    defers(
        "A workshop employs two joiners. A cabinet takes six jobs, whose lengths in hours are: P \
         6, Q 2, R 5, S 4, T 3, U 7. R needs P; S needs P and Q; T needs Q; U needs R and S. Any \
         joiner can do any job, each joiner works on one job at a time, and a job that has been \
         started is carried through to the end without a break. Each joiner rests for 1 hour \
         between jobs. What is the minimum number of hours needed to finish the cabinet? Answer \
         with digits only.",
    );
    defers(
        "A workshop employs two joiners. A cabinet takes six jobs, whose lengths in hours are: P \
         6, Q 2, R 5, S 4, T 3, U 7. R needs P; S needs P and Q; T needs Q; U needs R and S. Only \
         the older joiner can do job U, each joiner works on one job at a time, and a job that \
         has been started is carried through to the end without a break. What is the minimum \
         number of hours needed to finish the cabinet? Answer with digits only.",
    );
    defers(
        "A workshop employs two joiners. A cabinet takes six jobs, whose lengths in hours are: P \
         6, Q 2, R 5, S 4, T 3, U 7. R needs P; S needs P and Q; T needs Q; U needs R and S. Any \
         joiner can do any job, each joiner works on one job at a time, and a job that has been \
         started is carried through to the end without a break. The workshop has 3 benches. What \
         is the minimum number of hours needed to finish the cabinet? Answer with digits only.",
    );
    defers(
        "A workshop employs two joiners. A cabinet takes six jobs, whose lengths in hours are: P \
         6, Q 2, R 5, S 4, T 3, U 7. R needs P; S needs P and Q; T needs Q; U needs R and S. Any \
         joiner can do any job, each joiner works on one job at a time, and a job that has been \
         started is carried through to the end without a break. Suppose a third joiner were \
         hired. What is the minimum number of hours needed to finish the cabinet? Answer with \
         digits only.",
    );
    defers(
        "A workshop employs two joiners. A cabinet takes six jobs, whose lengths in hours are: P \
         6, Q 2, R 5, S 4, T 3, U 7. R needs P; S needs P and Q; T needs Q; U needs R and S. Any \
         joiner can do any job, each joiner works on one job at a time, and a job that has been \
         started is carried through to the end without a break. What is the maximum number of \
         hours needed to finish the cabinet? Answer with digits only.",
    );
    defers(
        "Two electricians have to wire a house. The work is split into seven jobs lasting (in \
         hours): A 2, B 4, C 3, D 5, E 6, F 2, G 3. Order constraints: C needs A; D needs A and \
         B; E needs C; F needs C and D; G needs E and F. Each job is done by both electricians \
         together, who cannot stop until it is finished, and either electrician can do any job. \
         What is the smallest number of hours in which all seven jobs can be finished? Digits \
         only.",
    );
}

#[test]
fn reworded_fewest_containers_is_answered() {
    answers(
        "A removals firm has to move eleven crates weighing 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 \
         and 5 kg. Each van can carry up to 60 kg and crates can't be split between vans. What is \
         the minimum number of vans needed? Answer with a single integer.",
        "3",
    );
    answers(
        "I have eleven recordings lasting 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 and 5 minutes and \
         some blank tapes, each with room for 45 minutes. No recording may be cut in two. How \
         many tapes do I need at the least to record them all? Reply with just the number.",
        "4",
    );
    answers(
        "Loads of 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 and 5 tonnes need to go by lorry. A lorry \
         can take no more than 45 tonnes, and a load must travel whole on one lorry. What is the \
         fewest lorries that will do? Reply with digits only.",
        "4",
    );
    answers(
        "Eleven parcels have these weights in kg: 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 and 5. They \
         go into sacks, and a sack holds at most 60 kg; a parcel is never divided between sacks. \
         What is the smallest number of sacks that will take all eleven parcels? Give only \
         digits.",
        "3",
    );
}

#[test]
fn reworded_fewest_containers_is_deferred() {
    defers(
        "A removals firm has to move eleven crates weighing 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 \
         and 5 kg. Each van can carry up to 60 kg and crates can't be split between vans. Fragile \
         crates travel alone. What is the minimum number of vans needed? Answer with a single \
         integer.",
    );
    defers(
        "A removals firm has to move eleven crates weighing 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 \
         and 5 kg. Each van can carry at least 60 kg and crates can't be split between vans. What \
         is the minimum number of vans needed? Answer with a single integer.",
    );
    defers(
        "A removals firm has to move eleven crates weighing 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 \
         and 5 kg. Each van can carry up to 60 kg and crates can't be split between vans. The \
         firm owns 9 vans. What is the minimum number of vans needed? Answer with a single \
         integer.",
    );
    defers(
        "A removals firm has to move eleven crates weighing 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 \
         and 5 kg. Each van can carry up to 60 kg and crates can't be split between vans. Suppose \
         each van could carry twice as much. What is the minimum number of vans needed? Answer \
         with a single integer.",
    );
    defers(
        "A removals firm has to move eleven crates weighing 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 \
         and 5 kg. Each van can carry up to 60 kg and crates can't be split between vans. What is \
         the maximum number of vans needed? Answer with a single integer.",
    );
    defers(
        "Loads of 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 and 5 tonnes need to go by lorry. A lorry \
         can take no more than 45 tonnes, and a load may be shared between two lorries. What is \
         the fewest lorries that will do? Reply with digits only.",
    );
    defers(
        "I have eleven recordings lasting 23, 19, 17, 16, 14, 12, 11, 9, 8, 6 and 5 minutes and \
         some blank tapes, each with room for 45 seconds. No recording may be cut in two. How \
         many tapes do I need at the least to record them all? Reply with just the number.",
    );
}

#[test]
fn reworded_fewest_coins_is_answered() {
    answers(
        "In Tarn the mint strikes coins of just four values: 1, 6, 10 and 15 quills. A customer \
         owes exactly 57 quills and wants to hand over as few coins as possible; no change is \
         given. Which coins does the customer hand over? Answer with only a JSON array of the \
         coin values, from the largest to the smallest, with one entry for every coin.",
        "[15,15,15,6,6]",
    );
    answers(
        "A parking meter takes only coins worth 2, 5, 11 and 20 cents. What is the smallest \
         number of coins that makes exactly 63 cents? Answer with digits only.",
        "6",
    );
    answers(
        "The coins of Ulm are worth 1, 4, 9 and 22 pips. A bill of 57 pips must be settled \
         exactly, with no change, using the minimum number of coins. Which coins are paid? Give a \
         JSON array of the coin values in ascending order, repeating a value once for each coin \
         of that value.",
        "[4,9,22,22]",
    );
    answers(
        "The coins of Ulm are worth 1, 4, 9 and 22 pips. Exactly 57 pips has to be paid with as \
         few coins as possible, and no change is given. List the coins used. Reply with only a \
         JSON array of the coin values as numbers, largest first, one entry per coin.",
        "[22,22,9,4]",
    );
}

#[test]
fn reworded_fewest_coins_is_deferred() {
    defers(
        "A parking meter takes only coins worth 2, 5, 11 and 20 cents. At most three coins of \
         each kind are available. What is the smallest number of coins that makes exactly 63 \
         cents? Answer with digits only.",
    );
    defers(
        "A parking meter takes only coins worth 2, 5, 11 and 20 cents. What is the smallest \
         number of coins that makes at least 63 cents? Answer with digits only.",
    );
    defers(
        "A parking meter takes only coins worth 2, 5, 11 and 20 cents. The meter is 4 years old. \
         What is the smallest number of coins that makes exactly 63 cents? Answer with digits \
         only.",
    );
    defers(
        "A parking meter takes only coins worth 2, 5, 11 and 20 cents. Suppose the 20 cent coin \
         were withdrawn. What is the smallest number of coins that makes exactly 63 cents? Answer \
         with digits only.",
    );
    defers(
        "A parking meter takes only coins worth 2, 5, 11 and 20 cents. What is the largest number \
         of coins that makes exactly 63 cents? Answer with digits only.",
    );
    defers(
        "The coins of Ulm are worth 1, 4, 9 and 22 pips. A bill of 57 pips must be settled \
         exactly, with no change, using the minimum number of coins. Which coins are paid? Give a \
         JSON array of the coin values in no particular order, repeating a value once for each \
         coin of that value.",
    );
    defers(
        "In Tarn the mint strikes coins of just four values: 1, 6, 10 and 15 quills. A customer \
         owes exactly 57 quills and wants to hand over as few coins as possible; no change is \
         given. Which coins does the customer hand over? Answer with only a JSON array of the \
         coin values, from the largest to the smallest, with one entry for every different value.",
    );
}

#[test]
fn reworded_best_load_is_answered() {
    answers(
        "A rucksack holds at most 11 kg. Six things are on the table: compass, 1 kg, worth 8 \
         points; tent, 5 kg, worth 30 points; stove, 3 kg, worth 16 points; rope, 2 kg, worth 11 \
         points; lamp, 2 kg, worth 9 points; books, 4 kg, worth 18 points. Each thing is either \
         packed whole or left out. Which things give the greatest total worth without the load \
         going over the limit? Reply with a JSON array of their names, sorted alphabetically, and \
         nothing else.",
        "[\"compass\",\"rope\",\"stove\",\"tent\"]",
    );
    answers(
        "A raft can carry up to 11 kg. The six items on offer are: compass (1 kg, value 8), tent \
         (5 kg, value 30), stove (3 kg, value 16), rope (2 kg, value 11), lamp (2 kg, value 9), \
         books (4 kg, value 18). An item cannot be split, and each item can be taken only once. \
         Which selection of items has the highest total value while staying within the raft's \
         limit? Answer with only a JSON array of the item names in alphabetical order.",
        "[\"compass\",\"rope\",\"stove\",\"tent\"]",
    );
    answers(
        "A porter may carry no more than 11 kg. Six goods are waiting: compass - 1 kg - worth 8 \
         shillings; tent - 5 kg - worth 30 shillings; stove - 3 kg - worth 16 shillings; rope - 2 \
         kg - worth 11 shillings; lamp - 2 kg - worth 9 shillings; books - 4 kg - worth 18 \
         shillings. Goods are taken whole or not at all. Which set of goods is worth the most \
         without exceeding the porter's limit? Answer with only a JSON array of the names of the \
         chosen goods, in alphabetical order.",
        "[\"compass\",\"rope\",\"stove\",\"tent\"]",
    );
    answers(
        "A rucksack holds at most 11 kg. Six things are on the table: compass, 1 kg, worth 8 \
         points; tent, 5 kg, worth 30 points; stove, 3 kg, worth 16 points; rope, 2 kg, worth 11 \
         points; lamp, 2 kg, worth 9 points; books, 4 kg, worth 18 points. Each thing is either \
         packed whole or left out. What is the greatest total worth that fits within the limit? \
         Reply with digits only.",
        "65",
    );
}

#[test]
fn reworded_best_load_is_deferred() {
    defers(
        "A raft can carry up to 11 kg. The six items on offer are: compass (1 kg, value 8), tent \
         (5 kg, value 30), stove (3 kg, value 16), rope (2 kg, value 11), lamp (2 kg, value 9), \
         books (4 kg, value 18). An item cannot be split, and each item can be taken only once. \
         The tent and the stove cannot both be taken. Which selection of items has the highest \
         total value while staying within the raft's limit? Answer with only a JSON array of the \
         item names in alphabetical order.",
    );
    defers(
        "A raft can carry up to 11 kg. The six items on offer are: compass (1 kg, value 8), tent \
         (5 kg, value 30), stove (3 kg, value 16), rope (2 kg, value 11), lamp (2 kg, value 9), \
         books (4 kg, value 18). An item cannot be split, and each item can be taken only once. \
         Which selection of items has the lowest total value while staying within the raft's \
         limit? Answer with only a JSON array of the item names in alphabetical order.",
    );
    defers(
        "A raft can carry up to 11 kg. The six items on offer are: compass (1 kg, value 8), tent \
         (5 kg, value 30), stove (3 kg, value 16), rope (2 kg, value 11), lamp (2 kg, value 9), \
         books (4 kg, value 18). An item cannot be split, and each item can be taken only once. \
         The raft is 3 years old. Which selection of items has the highest total value while \
         staying within the raft's limit? Answer with only a JSON array of the item names in \
         alphabetical order.",
    );
    defers(
        "A raft can carry up to 11 kg. The six items on offer are: compass (1 kg, value 8), tent \
         (5 kg, value 30), stove (3 kg, value 16), rope (2 kg, value 11), lamp (2 kg, value 9), \
         books (4 kg, value 18). An item cannot be split, and each item can be taken only once. \
         Suppose the raft could carry twice as much. Which selection of items has the highest \
         total value while staying within the raft's limit? Answer with only a JSON array of the \
         item names in alphabetical order.",
    );
    defers(
        "A raft can carry up to 11 kg. The six items on offer are: compass (1 kg, value 8), tent \
         (5 kg, value 30), stove (3 kg, value 16), rope (2 kg, value 11), lamp (2 kg, value 9), \
         books (4 kg, value 18). An item cannot be split, and each item can be taken up to twice. \
         Which selection of items has the highest total value while staying within the raft's \
         limit? Answer with only a JSON array of the item names in alphabetical order.",
    );
    defers(
        "A rucksack holds at most 11 kg. Six things are on the table: compass, 1 kg, worth 8 \
         points; tent, 5 kg, worth 30 points; stove, 3 kg, worth 16 points; rope, 2 kg, worth 11 \
         points; lamp, 2 kg, worth 9 points; books, 4 kg, worth 18 points. Each thing is packed \
         whole or in part. What is the greatest total worth that fits within the limit? Reply \
         with digits only.",
    );
    defers(
        "A porter may carry no more than 11 kg. Six goods are waiting: compass - 1 kg - worth 8 \
         shillings; tent - 5 kg - worth 30 shillings; stove - 3 kg - worth 16 shillings; rope - 2 \
         kg - worth 11 shillings; lamp - 2 kg - worth 9 shillings; books - 4 kg - worth 18 \
         shillings. Goods are taken whole or not at all. Which set of goods is worth the most \
         without exceeding the porter's limit? Answer with only a JSON array of the names of the \
         chosen goods, in order of weight.",
    );
    defers(
        "A rucksack holds at least 11 kg. Six things are on the table: compass, 1 kg, worth 8 \
         points; tent, 5 kg, worth 30 points; stove, 3 kg, worth 16 points; rope, 2 kg, worth 11 \
         points; lamp, 2 kg, worth 9 points; books, 4 kg, worth 18 points. Each thing is either \
         packed whole or left out. Which things give the greatest total worth without the load \
         going over the limit? Reply with a JSON array of their names, sorted alphabetically, and \
         nothing else.",
    );
}

#[test]
fn reworded_grid_routes_is_answered() {
    answers(
        "On a square lattice a beetle crawls from (0,0) to (5,5). Every move is one unit to the \
         right or one unit up. The points (1,2), (3,3) and (4,1) are flooded and cannot be \
         visited. How many different paths can the beetle take? Digits only.",
        "56",
    );
    answers(
        "A token starts at the corner (0,0) of a grid and must reach (7,3). Each move is either \
         one step to the right, from (x,y) to (x+1,y), or one step upward, from (x,y) to (x,y+1). \
         The cells (2,1) and (5,2) are walls and may not be entered. In how many ways can the \
         token get there? Just the number.",
        "30",
    );
    answers(
        "A delivery rider cycles through a grid of streets, starting at junction (1,1) and \
         finishing at junction (6,4). At every junction the rider goes one block east or one \
         block north. Junctions (3,2) and (4,4) are closed, so the rider must avoid them. How \
         many distinct routes are there? Reply with digits only.",
        "15",
    );
    answers(
        "A robot on a grid has to get from (0,0) to (4,6). It moves one cell at a time, each time \
         either east, from (x,y) to (x+1,y), or north, from (x,y) to (x,y+1). It may never enter \
         (2,2), (1,4) or (3,5). What is the number of different routes it can take? Answer with \
         digits only.",
        "36",
    );
}

#[test]
fn reworded_grid_routes_is_deferred() {
    defers(
        "On a square lattice a beetle crawls from (0,0) to (5,5). Every move is one unit to the \
         right or one unit up. The points (1,2), (3,3) and (4,1) are flooded and cannot be \
         visited. Diagonal moves are also allowed. How many different paths can the beetle take? \
         Digits only.",
    );
    defers(
        "On a square lattice a beetle crawls from (0,0) to (5,5). Every move is two units to the \
         right or one unit up. The points (1,2), (3,3) and (4,1) are flooded and cannot be \
         visited. How many different paths can the beetle take? Digits only.",
    );
    defers(
        "On a square lattice a beetle crawls from (0,0) to (5,5). Every move is one unit to the \
         right or one unit up. The points (1,2), (3,3) and (4,1) are flooded and cannot be \
         visited. The lattice was drawn 2 days ago. How many different paths can the beetle take? \
         Digits only.",
    );
    defers(
        "On a square lattice a beetle crawls from (0,0) to (5,5). Every move is one unit to the \
         right or one unit up. The points (1,2), (3,3) and (4,1) are flooded and cannot be \
         visited. Suppose the point (2,2) were flooded too. How many different paths can the \
         beetle take? Digits only.",
    );
    defers(
        "A delivery rider cycles through a grid of streets, starting at junction (1,1) and \
         finishing at junction (6,4). At every junction the rider goes one block east, one block \
         north or one block west. Junctions (3,2) and (4,4) are closed, so the rider must avoid \
         them. How many distinct routes are there? Reply with digits only.",
    );
    defers(
        "A token starts at the corner (0,0) of a grid and must reach (7,3). Each move is either \
         one step to the right, from (x,y) to (x+1,y), or one step upward, from (x,y) to (x,y+1). \
         The cells (2,1) and (5,2) are walls and must each be entered. In how many ways can the \
         token get there? Just the number.",
    );
    defers(
        "A robot on a grid has to get from (0,0) to (4,6). It moves one cell at a time, each time \
         either east, from (x,y) to (x+1,y), or north, from (x,y) to (x,y+1). It must pass \
         through (2,2), (1,4) or (3,5). What is the number of different routes it can take? \
         Answer with digits only.",
    );
}

#[test]
fn reworded_measuring_jugs_is_answered() {
    answers(
        "There are two unmarked pails, of 5 and 8 pints, both empty to begin with, next to a \
         pump. In one move you can fill a pail completely at the pump, pour a pail out onto the \
         ground, or pour one pail into the other until either the first is empty or the second is \
         full. What is the minimum number of moves needed before one of the pails holds exactly 2 \
         pints? Give only the number.",
        "4",
    );
    answers(
        "You have a 4-gallon tub and a 9-gallon tub, both unmarked and both empty, and a hose. \
         One step is any of the following: fill either tub to the top from the hose; empty either \
         tub; pour from one tub into the other, stopping when the first is empty or the second is \
         full. What is the fewest steps after which the 9-gallon tub holds exactly 6 gallons? \
         Answer with digits only.",
        "8",
    );
    answers(
        "Three unmarked jugs hold 3, 7 and 10 litres; all are empty at the start, and there is a \
         tap. A move is one of these: fill a jug to the brim; empty a jug completely; or pour one \
         jug into another until the first is empty or the second is full. What is the least \
         number of moves after which some jug contains exactly 5 litres? Reply with digits only.",
        "8",
    );
    answers(
        "A cook has an empty 6-cup measure and an empty 11-cup measure, neither with any \
         markings, and a tap. A single move is one of: fill a measure right up from the tap; tip \
         out everything in a measure; pour one measure into the other until the first is empty or \
         the second is full, whichever comes first. What is the smallest number of moves needed \
         so that one of the measures contains exactly 4 cups? Answer with digits only.",
        "8",
    );
}

#[test]
fn reworded_measuring_jugs_is_deferred() {
    defers(
        "There are two unmarked pails, of 5 and 8 pints, both empty to begin with, next to a \
         pump. In one move you can fill a pail completely at the pump, pour a pail out onto the \
         ground, or pour one pail into the other until either the first is empty or the second is \
         full. Each fill of the larger pail counts as two moves. What is the minimum number of \
         moves needed before one of the pails holds exactly 2 pints? Give only the number.",
    );
    defers(
        "There are two unmarked pails, of 5 and 8 pints, both empty to begin with, next to a \
         pump. In one move you can fill a pail completely at the pump, pour a pail out onto the \
         ground, or pour one pail into the other until either the first is empty or the second is \
         full. What is the minimum number of moves needed before one of the pails holds at least \
         2 pints? Give only the number.",
    );
    defers(
        "There are two unmarked pails, of 5 and 8 pints, both empty to begin with, next to a \
         pump. In one move you can fill a pail completely at the pump, pour a pail out onto the \
         ground, or pour one pail into the other until either the first is empty or the second is \
         full. The pump is 6 years old. What is the minimum number of moves needed before one of \
         the pails holds exactly 2 pints? Give only the number.",
    );
    defers(
        "There are two unmarked pails, of 5 and 8 pints, both empty to begin with, next to a \
         pump. In one move you can fill a pail completely at the pump, pour a pail out onto the \
         ground, or pour one pail into the other until either the first is empty or the second is \
         full. Suppose the pails start full. What is the minimum number of moves needed before \
         one of the pails holds exactly 2 pints? Give only the number.",
    );
    defers(
        "There are two unmarked pails, of 5 and 8 pints, both full to begin with, next to a pump. \
         In one move you can fill a pail completely at the pump, pour a pail out onto the ground, \
         or pour one pail into the other until either the first is empty or the second is full. \
         What is the minimum number of moves needed before one of the pails holds exactly 2 \
         pints? Give only the number.",
    );
    defers(
        "Three unmarked jugs hold 3, 7 and 10 litres; all are empty at the start, and there is a \
         tap. A move is one of these: fill a jug to the brim; empty a jug completely; or pour one \
         jug into another until the second is half full. What is the least number of moves after \
         which some jug contains exactly 5 litres? Reply with digits only.",
    );
    defers(
        "A cook has an empty 6-cup measure and an empty 11-cup measure, neither with any \
         markings, and a tap. A single move is one of: fill a measure right up from the tap; tip \
         out half of a measure; pour one measure into the other until the first is empty or the \
         second is full, whichever comes first. What is the smallest number of moves needed so \
         that one of the measures contains exactly 4 cups? Answer with digits only.",
    );
    defers(
        "You have a 4-gallon tub and a 9-gallon tub, both unmarked and both empty, and a hose. \
         One step is any of the following: fill either tub to the top from the hose; empty either \
         tub; pour from one tub into the other, stopping when the first is empty or the second is \
         full. What is the most steps after which the 9-gallon tub holds exactly 6 gallons? \
         Answer with digits only.",
    );
}
