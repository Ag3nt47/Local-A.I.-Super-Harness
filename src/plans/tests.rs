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
fn defers_on_unrelated_text() {
    defers("What is the capital of France?");
    defers("Split the bill of 84 dollars among 6 friends. How much does each pay?");
    defers("How many coins are paid if the price is 3 dollars in quarters?");
    defers("A value that is worth keeping: what is 2 + 2? Reply with digits only.");
}

#[test]
fn shortest_route_is_answered() {
    answers(
        "Six towns are connected by these roads, with distances in miles: Oak-Pine 5, \
         Oak-Quay 9, Pine-Quay 3, Pine-Rill 8, Quay-Sand 7, Rill-Sand 2, Rill-Tarn 6, \
         Sand-Tarn 10. How far is the shortest path from Oak to Tarn? Reply with digits only.",
        "19",
    );
    answers(
        "What is the length of the shortest route from Oak to Tarn? Six towns are joined only \
         by these two-way roads: Oak-Pine 5 km, Oak-Quay 9 km, Pine-Quay 3 km, Pine-Rill 8 \
         km, Quay-Sand 7 km, Rill-Sand 2 km, Rill-Tarn 6 km, Sand-Tarn 10 km. The Pine-Rill \
         road is closed. Give only the number.",
        "23",
    );
    answers(
        "Five camps are linked by these two-way tracks (lengths in km): Lund-Mora 6, \
         Lund-Nora 2, Mora-Nora 3, Mora-Orsa 4, Nora-Orsa 9, Orsa-Pitea 5, Mora-Pitea 11. \
         What is the length in km of the shortest route from Lund to Pitea if the Mora-Nora \
         track is blocked? Answer with just the number.",
        "15",
    );
    answers(
        "Towns A, B, C, D, E and F are linked by two-way roads with these lengths in km: A-B \
         4, A-C 2, B-C 5, B-D 10, C-E 3, E-D 4, D-F 11, E-F 16. What is the length of the \
         shortest route from A to F? Reply with digits only.",
        "20",
    );
    answers(
        "The roads between six towns have the following lengths in km: A-B 4, A-C 2, B-C 5, \
         B-D 10, C-E 3, E-D 4, D-F 11, E-F 16. What is the shortest distance from A to F? \
         Give just the integer.",
        "20",
    );
    answers(
        "A road network has these two-way roads, with lengths in km: A to B: 4 km, A to C: 2 \
         km, B to C: 5 km, B to D: 10 km, C to E: 3 km, E to D: 4 km, D to F: 11 km, E to F: \
         16 km. How long is the shortest route from A to F? Number only.",
        "20",
    );
}

#[test]
fn shortest_route_is_deferred() {
    defers(
        "Six towns are connected by these roads, with distances in miles: Oak-Pine 5, \
         Oak-Quay 9, Pine-Quay 3, Pine-Rill 8, Quay-Sand 7, Rill-Sand 2, Rill-Tarn 6, \
         Sand-Tarn 10. Every road also charges a toll of 2. How far is the shortest path from \
         Oak to Tarn? Reply with digits only.",
    );
    defers(
        "Seven towns are connected by these roads, with distances in miles: Oak-Pine 5, \
         Oak-Quay 9, Pine-Quay 3, Pine-Rill 8, Quay-Sand 7, Rill-Sand 2, Rill-Tarn 6, \
         Sand-Tarn 10. How far is the shortest path from Oak to Tarn? Reply with digits only.",
    );
    defers(
        "Six towns are connected by these roads, with distances in miles: Oak-Pine 5, \
         Oak-Quay 9, Pine-Quay 3, Pine-Rill 8, Quay-Sand 7, Rill-Sand 2, Rill-Tarn 6, \
         Sand-Tarn 10. How far is the shortest path from Oak to Tarn? Reply with the towns on \
         the route as a JSON array.",
    );
    defers(
        "Six towns are connected by these roads, with distances in miles: Oak-Pine 5, \
         Oak-Quay 9, Pine-Quay 3, Pine-Rill 8, Quay-Sand 7, Rill-Sand 2, Rill-Tarn 6, \
         Sand-Tarn 10. Suppose instead the Oak-Pine road were twice as long. How far is the \
         shortest path from Oak to Tarn? Reply with digits only.",
    );
    defers(
        "Six towns are connected by these roads, with distances in miles: Oak-Pine 5, \
         Oak-Quay 9, Pine-Quay 3, Pine-Rill 8, Quay-Sand 7, Rill-Sand 2, Rill-Tarn 6, \
         Sand-Tarn 10. How far is the shortest path from Oak to Tarn in km? Reply with digits \
         only.",
    );
    defers(
        "Six towns are connected by these one-way roads, with distances in miles: Oak-Pine 5, \
         Oak-Quay 9, Pine-Quay 3, Pine-Rill 8, Quay-Sand 7, Rill-Sand 2, Rill-Tarn 6, \
         Sand-Tarn 10. How far is the shortest path from Oak to Tarn? Reply with digits only.",
    );
    defers(
        "Six towns are joined only by these two-way roads: A-B 4, A-C 2, B-C 5, B-D 10, C-E \
         3, E-D 4, D-F 11, E-F 16. How many roads is the shortest route from A to F? Reply \
         with digits only.",
    );
}

#[test]
fn joining_network_is_answered() {
    answers(
        "Five hides - Kite, Lark, Merlin, Nightjar and Owl - are to be joined into one \
         network by pipes, so that every hide can reach every other. Pipes can be laid only \
         along these routes, at these costs in pounds: Kite-Lark 4, Kite-Merlin 8, \
         Lark-Merlin 3, Lark-Nightjar 9, Merlin-Nightjar 6, Merlin-Owl 7, Nightjar-Owl 2. \
         What is the lowest possible total cost of the network, in pounds? Reply with digits \
         only.",
        "15",
    );
    answers(
        "Pipes can be laid only along these routes, at these costs in pounds: Kite-Lark 4, \
         Kite-Merlin 8, Lark-Merlin 3, Lark-Nightjar 9, Merlin-Nightjar 6, Merlin-Owl 7, \
         Nightjar-Owl 2. Five hides must be connected into a single network by pipes. The \
         Kite-Merlin pipe must be laid. The Lark-Nightjar pipe has been promised and must be \
         laid whatever else is chosen. What is the minimum total cost of the network? Give \
         only digits.",
        "22",
    );
    answers(
        "Six depots (Uno, Dos, Tres, Cuatro, Cinco and Seis) need to be linked into one \
         network with fibres, so that every depot can reach every other, possibly via other \
         depots. The possible fibres and their costs in thousands of euros are: Uno-Dos 21, \
         Uno-Tres 14, Dos-Tres 9, Dos-Cuatro 18, Tres-Cuatro 25, Tres-Cinco 30, Cuatro-Cinco \
         11, Cuatro-Seis 16, Cinco-Seis 12. The Tres-Cinco fibre must be included. What is \
         the cheapest possible cost of the network, in thousands of euros? Answer with the \
         number only.",
        "76",
    );
    answers(
        "Six depots (Uno, Dos, Tres, Cuatro, Cinco and Seis) need to be linked into one \
         network with fibres. The possible fibres and their costs in thousands of euros are: \
         Uno-Dos 21, Uno-Tres 14, Dos-Tres 9, Dos-Cuatro 18, Tres-Cuatro 25, Tres-Cinco 30, \
         Cuatro-Cinco 11, Cuatro-Seis 16, Cinco-Seis 12. What is the least total cost of the \
         network? Reply with digits only.",
        "64",
    );
    answers(
        "A firm wants to connect six offices with cable so that every office can reach every \
         other. The possible links and their costs in thousands of dollars are: A-B 4, A-C 2, \
         B-C 5, B-D 10, C-E 3, E-D 4, D-F 11, E-F 16. What is the minimum total cost? Reply \
         with the integer alone.",
        "24",
    );
    answers(
        "Six offices need to be connected into one network by cables. The possible cables and \
         their costs in dollars are: A-B 4, A-C 2, B-C 5, B-D 10, C-E 3, E-D 4, D-F 11, E-F \
         16. The B-D cable must be included. What is the minimum total cost to connect all \
         six offices? Answer in digits only.",
        "30",
    );
}

#[test]
fn joining_network_is_deferred() {
    defers(
        "Five hides - Kite, Lark, Merlin, Nightjar and Owl - are to be joined into one \
         network by pipes. Pipes can be laid only along these routes, at these costs in \
         pounds: Kite-Lark 4, Kite-Merlin 8, Lark-Merlin 3, Nightjar-Owl 2. What is the \
         lowest possible total cost of the network, in pounds? Reply with digits only.",
    );
    defers(
        "Six depots (Uno, Dos, Tres, Cuatro, Cinco and Seis) need to be linked into one \
         network with fibres. The possible fibres and their costs in thousands of euros are: \
         Uno-Dos 21, Uno-Tres 14, Dos-Tres 9, Dos-Cuatro 18, Tres-Cuatro 25, Tres-Cinco 30, \
         Cuatro-Cinco 11, Cuatro-Seis 16, Cinco-Seis 12. What is the least total cost of the \
         network, in euros? Reply with digits only.",
    );
    defers(
        "Five hides - Kite, Lark, Merlin, Nightjar and Owl - are to be joined into one \
         network by pipes. Pipes can be laid only along these routes, at these costs in \
         pounds: Kite-Lark 4, Kite-Merlin 8, Lark-Merlin 3, Lark-Nightjar 9, Merlin-Nightjar \
         6, Merlin-Owl 7, Nightjar-Owl 2. The Kite-Owl pipe must be laid. What is the lowest \
         possible total cost of the network, in pounds? Reply with digits only.",
    );
    defers(
        "Five hides - Kite, Lark, Merlin, Nightjar and Owl - are to be joined into one \
         network by pipes. Pipes can be laid only along these routes, at these costs in \
         pounds: Kite-Lark 4, Kite-Merlin 8, Lark-Merlin 3, Lark-Nightjar 9, Merlin-Nightjar \
         6, Merlin-Owl 7, Nightjar-Owl 2. No hide may have more than two pipes. What is the \
         lowest possible total cost of the network, in pounds? Reply with digits only.",
    );
    defers(
        "Five hides - Kite, Lark, Merlin, Nightjar and Owl - are to be joined into one \
         network by pipes. Pipes can be laid only along these routes, at these costs in \
         pounds: Kite-Lark 4, Kite-Merlin 8, Lark-Merlin 3, Lark-Nightjar 9, Merlin-Nightjar \
         6, Merlin-Owl 7, Nightjar-Owl 2. What is the lowest possible total cost of the \
         network, in pounds? Reply with the list of pipes.",
    );
    defers(
        "Six offices need to be connected into one network by cables. The possible cables and \
         their costs in dollars are: A-B 4, A-C 2, B-C 5, B-D 10, C-E 3, E-D 4, D-F 11, E-F \
         16. What is the minimum total cost if the A-C cable is free? Answer in digits only.",
    );
    defers(
        "A firm never wants to connect six offices with cable. The possible links and their \
         costs in dollars are: A-B 4, A-C 2, B-C 5, B-D 10, C-E 3, E-D 4, D-F 11, E-F 16. \
         What is the minimum total cost? Answer in digits only.",
    );
}

#[test]
fn project_schedule_is_answered() {
    answers(
        "A project has six tasks. Their durations in days are: K 3, L 7, M 2, N 5, O 4, Q 6. \
         A task can start only when all its prerequisites are finished: M needs K; N needs K \
         and L; O needs M and N; Q needs L. K and L have no prerequisites, and any number of \
         tasks may run at the same time. What is the shortest possible duration of the whole \
         project in days? Reply with digits only.",
        "16",
    );
    answers(
        "A job consists of eight tasks with these durations in hours: A1 5, A2 3, A3 8, A4 2, \
         A5 6, A6 4, A7 7, A8 3. A task can start only when the tasks it depends on are \
         finished: A3 depends on A1; A4 depends on A1 and A2; A5 depends on A2; A6 depends on \
         A3 and A4; A7 depends on A4 and A5; A8 depends on A6 and A7. Only two workers are \
         available. Each task is done by one worker from start to finish without a break, a \
         worker does one task at a time, and either worker can do any task. What is the least \
         number of hours in which the whole job can be completed? Reply with digits only.",
        "21",
    );
    answers(
        "There are three fitters. Each task is carried out by a single fitter from start to \
         finish, and any fitter can do any task. A refit is made up of eight tasks with these \
         durations in days: A1 5, A2 3, A3 8, A4 2, A5 6, A6 4, A7 7, A8 3. A task may start \
         only after all of its prerequisites are done: A3 needs A1; A4 needs A1 and A2; A5 \
         needs A2; A6 needs A3 and A4; A7 needs A4 and A5; A8 needs A6 and A7. What is the \
         smallest number of days needed to finish the whole refit? Give only digits.",
        "20",
    );
    answers(
        "A job consists of eight tasks with these durations in hours: A1 5, A2 3, A3 8, A4 2, \
         A5 6, A6 4, A7 7, A8 3. A task can start only when the tasks it depends on are \
         finished: A3 depends on A1; A4 depends on A1 and A2; A5 depends on A2; A6 depends on \
         A3 and A4; A7 depends on A4 and A5; A8 depends on A6 and A7. Only one worker is \
         available. Each task is done by one worker from start to finish, and any worker can \
         do any task. What is the least number of hours in which the whole job can be \
         completed? Reply with digits only.",
        "38",
    );
    answers(
        "A project has five tasks: A takes 3 days; B takes 2 days and needs A; C takes 4 days \
         and needs A; D takes 1 day and needs B and C; E takes 5 days and needs C. Any number \
         of tasks can run at the same time. What is the minimum number of days needed to \
         complete the project? Reply with the integer alone.",
        "12",
    );
    answers(
        "The tasks of a project are: A (3 days), B (2 days, after A), C (4 days, after A), D \
         (1 day, after B and C), E (5 days, after C). What is the shortest possible duration \
         of the project in days? Give only the number.",
        "12",
    );
    answers(
        "A project has five tasks. Their durations in days are: A 3, B 2, C 4, D 1, E 5. B \
         needs A. C needs A. D needs B and C. E needs C. What is the earliest the whole \
         project can finish, in days? Use digits only.",
        "12",
    );
    answers(
        "A project has five tasks. Their durations in days are: A 3, B 2, C 4, D 1, E 5. A \
         task can start only when all its prerequisites are finished: B needs A; C needs A; D \
         needs B and C; E needs C. What is the length in days of the critical path? Just the \
         number.",
        "12",
    );
}

#[test]
fn project_schedule_is_deferred() {
    defers(
        "A project has six tasks. Their durations in days are: K 3, L 7, M 2, N 5, O 4, Q 6. \
         A task can start only when all its prerequisites are finished: M needs K; N needs K \
         and L; O needs M and N; Q needs L; K needs O. What is the shortest possible duration \
         of the whole project in days? Reply with digits only.",
    );
    defers(
        "A project has six tasks. Their durations in days are: K 3, L 7, M 2, N 5, O 4, Q 6. \
         A task can start only when all its prerequisites are finished: M needs K; N needs K \
         and L; O needs M and N; Q needs Z. What is the shortest possible duration of the \
         whole project in days? Reply with digits only.",
    );
    defers(
        "A project has six tasks. Their durations in days are: K 3, L 7, M 2, N 5, O 4, Q 6. \
         A task can start only when all its prerequisites are finished: M needs K; N needs K \
         and L; O needs M and N; Q needs L. K, L and M have no prerequisites. What is the \
         shortest possible duration of the whole project in days? Reply with digits only.",
    );
    defers(
        "A project has six tasks. Their durations in days are: K 3, L 7, M 2, N 5, O 4, Q 6. \
         A task can start only when all its prerequisites are finished: M needs K; N needs K \
         and L; O needs M and N; Q needs L. Task N may not start before day 12. What is the \
         shortest possible duration of the whole project in days? Reply with digits only.",
    );
    defers(
        "A project has six tasks. Their durations in days are: K 3, L 7, M 2, N 5, O 4, Q 6. \
         A task can start only when all its prerequisites are finished: M needs K; N needs K \
         and L; O needs M and N; Q needs L. What is the shortest possible duration of the \
         whole project in weeks? Reply with digits only.",
    );
    defers(
        "A project has five tasks. Their durations in days are: K 3, L 7, M 2, N 5, O 4, Q 6. \
         A task can start only when all its prerequisites are finished: M needs K; N needs K \
         and L; O needs M and N; Q needs L. What is the shortest possible duration of the \
         whole project in days? Reply with digits only.",
    );
    defers(
        "A job consists of eight tasks with these durations in hours: A1 5, A2 3, A3 8, A4 2, \
         A5 6, A6 4, A7 7, A8 3. A task can start only when the tasks it depends on are \
         finished: A3 depends on A1; A4 depends on A1 and A2; A5 depends on A2; A6 depends on \
         A3 and A4; A7 depends on A4 and A5; A8 depends on A6 and A7. Only two workers are \
         available. Each task is done by one worker, and either worker can do any task. What \
         is the least number of hours in which the whole job can be completed? Reply with \
         digits only.",
    );
    defers(
        "A job consists of eight tasks with these durations in hours: A1 5, A2 3, A3 8, A4 2, \
         A5 6, A6 4, A7 7, A8 3. A task can start only when the tasks it depends on are \
         finished: A3 depends on A1; A4 depends on A1 and A2; A5 depends on A2; A6 depends on \
         A3 and A4; A7 depends on A4 and A5; A8 depends on A6 and A7. Only two workers are \
         available. Each task is done by one worker from start to finish without a break, a \
         worker does one task at a time, and either worker can do any task. Which task \
         finishes last? Reply with the task name.",
    );
    defers(
        "A project has five tasks. Their durations in days are: A 3, B 2, C 4, D 1, E 5. B \
         needs A. C needs A. D needs B and C. E needs C. Tasks B and C cannot run at the same \
         time. What is the shortest possible duration of the whole project in days? Reply \
         with digits only.",
    );
    defers(
        "A project has five tasks. Their durations in days are: A 3, B 2, C 4, D 1, E 5. B \
         needs A. C needs A. D needs B and C. E needs C. Only two workers are available. What \
         is the shortest possible duration of the whole project in days? Reply with digits \
         only.",
    );
}

#[test]
fn fewest_containers_is_answered() {
    answers(
        "Eight crates of 9, 8, 7, 6, 5, 4, 3 and 2 tonnes must be loaded onto trucks that \
         each carry at most 15 tonnes. A crate cannot be split between trucks. What is the \
         smallest number of trucks that can hold all eight crates? Reply with digits only.",
        "3",
    );
    answers(
        "No reel may be divided. Seven film reels of 60, 50, 40, 40, 30, 30 and 20 minutes \
         need to be stored on tapes that hold 100 minutes each. What is the minimum number of \
         tapes needed to hold all the reels? Give only digits.",
        "3",
    );
    answers(
        "12 parcels weighing 7, 7, 7, 5, 5, 5, 3, 3, 3, 2, 2 and 2 kg are to be packed into \
         boxes that can hold up to 12 kg each. Parcels must not be split across boxes. How \
         many boxes are needed at least? Answer with just the number.",
        "5",
    );
    answers(
        "Eight blocks of 51, 51, 51, 49, 26, 26, 23 and 23 kg have to be placed in bins that \
         each take exactly 100 kg. Each block cannot be split. What is the fewest number of \
         bins required for the eight blocks? Reply with only the number.",
        "3",
    );
    answers(
        "Eight crates of 9, 8, 7, 6, 5, 4, 3 and 2 tonnes must be loaded onto trucks that \
         each carry at most 15 tonnes. What is the smallest number of trucks that can hold \
         all eight crates? Reply with digits only.",
        "3",
    );
    answers(
        "Five crates of 6, 6, 6, 6 and 6 tonnes must be loaded onto trucks that each carry at \
         most 10 tonnes. A crate cannot be split between trucks. What is the smallest number \
         of trucks that can hold all five crates? Reply with digits only.",
        "5",
    );
    answers(
        "A removal firm must pack eight boxes weighing 9, 8, 7, 6, 5, 4, 3 and 2 kg into \
         crates that hold at most 15 kg each. What is the minimum number of crates needed? \
         Reply with digits only.",
        "3",
    );
    answers(
        "Songs of 7, 6, 5, 4, 4, 3 and 3 minutes must be recorded onto tapes that each hold \
         10 minutes. A song cannot be split across tapes. What is the fewest number of tapes \
         needed? Reply with digits only.",
        "4",
    );
}

#[test]
fn fewest_containers_is_deferred() {
    defers(
        "Five crates of 6, 6, 6, 6 and 6 tonnes must be loaded onto trucks that each carry at \
         most 10 tonnes. What is the smallest number of trucks that can hold all five crates? \
         Reply with digits only.",
    );
    defers(
        "Eight crates of 9, 8, 7, 6, 5, 4, 3 and 20 tonnes must be loaded onto trucks that \
         each carry at most 15 tonnes. A crate cannot be split between trucks. What is the \
         smallest number of trucks that can hold all eight crates? Reply with digits only.",
    );
    defers(
        "Eight crates of 9, 8, 7, 6, 5, 4, 3 and 2 tonnes must be loaded onto trucks that \
         each carry at most 15 tonnes. A crate cannot be split between trucks. No truck may \
         carry more than three crates. What is the smallest number of trucks that can hold \
         all eight crates? Reply with digits only.",
    );
    defers(
        "Nine crates of 9, 8, 7, 6, 5, 4, 3 and 2 tonnes must be loaded onto trucks that each \
         carry at most 15 tonnes. A crate cannot be split between trucks. What is the \
         smallest number of trucks that can hold all nine crates? Reply with digits only.",
    );
    defers(
        "Eight crates of 9, 8, 7, 6, 5, 4, 3 and 2 tonnes must be loaded onto trucks that \
         each carry at most 15 kg. A crate cannot be split between trucks. What is the \
         smallest number of trucks that can hold all eight crates? Reply with digits only.",
    );
    defers(
        "Eight crates of 9, 8, 7, 6, 5, 4, 3 and 2 tonnes must be loaded onto trucks that \
         each carry at most 15 tonnes. A crate cannot be split between trucks. What is the \
         smallest number of trucks that can hold all eight crates? Reply with a JSON array of \
         the loads.",
    );
    defers(
        "Ten video files of 47, 43, 41, 38, 36, 33, 29, 26, 14 and 12 GB must be copied onto \
         memory cards that each hold exactly 80 GB. A file can be split between cards. What \
         is the smallest number of cards that can hold all ten files? Reply with digits only.",
    );
}

#[test]
fn fewest_coins_is_answered() {
    answers(
        "The island of Brae issues only coins worth 1, 7 and 10 pence. A fare of exactly 14 \
         pence must be paid with the fewest coins possible. Which coins are handed over? \
         Reply with only a JSON array of the coin values as numbers, largest first, repeating \
         a value once for each coin of that value.",
        "[7,7]",
    );
    answers(
        "A debt of 29 marks has to be paid using as few coins as possible, and no change is \
         given. The only coins are worth 1, 5, 8 and 14 marks. Which coins should be used? \
         Reply with only a JSON array of the coin values, smallest first, with one entry per \
         coin.",
        "[1,14,14]",
    );
    answers(
        "In Orrin, coins come only in denominations of 3, 7 and 16 dinars. No change is \
         given. A bill of 45 dinars must be paid with the smallest number of coins. How many \
         coins are needed? Reply with digits only.",
        "5",
    );
    answers(
        "The town of Hask mints coins worth 2, 5, 11 and 20 pence. A fee of exactly 38 pence \
         must be paid with the fewest coins possible. How many coins are used? Give only \
         digits.",
        "4",
    );
    answers(
        "A country uses coins of 1, 5, 12 and 20 cents. What is the fewest number of coins \
         needed to make exactly 37 cents? Reply with digits only.",
        "3",
    );
    answers(
        "A vending machine accepts only coins worth 3, 8 and 11 pence. What is the smallest \
         number of coins that pay exactly 30 pence? Give only the number.",
        "3",
    );
}

#[test]
fn fewest_coins_is_deferred() {
    defers(
        "The town of Hask mints coins worth 2, 5, 11 and 20 pence. A fee of exactly 38 pence \
         must be paid with the fewest coins possible. Which coins are handed over? Reply with \
         only a JSON array of the coin values as numbers, largest first, repeating a value \
         once for each coin of that value.",
    );
    defers(
        "The town of Hask mints coins worth 1, 4, 6 and 9 pence. A fee of exactly 10 pence \
         must be paid with the fewest coins possible. Which coins are handed over? Reply with \
         only a JSON array of the coin values as numbers, largest first, repeating a value \
         once for each coin of that value.",
    );
    defers(
        "The town of Hask mints coins worth 4 and 6 pence. A fee of exactly 7 pence must be \
         paid with the fewest coins possible. How many coins are used? Give only digits.",
    );
    defers(
        "The island of Brae issues only coins worth 1, 7 and 10 pence. A fare of 14 pence \
         must be paid with the fewest coins possible. Which coins are handed over? Reply with \
         only a JSON array of the coin values as numbers, largest first, repeating a value \
         once for each coin of that value.",
    );
    defers(
        "The island of Brae issues only coins worth 1, 7 and 10 pence. A fare of exactly 14 \
         pence must be paid with the fewest coins possible. Only one coin of each value is \
         available. Which coins are handed over? Reply with only a JSON array of the coin \
         values as numbers, largest first, repeating a value once for each coin of that \
         value.",
    );
    defers(
        "The island of Brae issues only coins worth 1, 7 and 10 pence. A fare of exactly 14 \
         pence must be paid with the fewest coins possible. Which coins are handed over? \
         Reply with only a JSON array of the distinct coin values.",
    );
    defers(
        "The kingdom of Vell mints only coins worth 1, 9, 12 and 25 grots. A toll of exactly \
         83 grots must be paid with the fewest coins possible, and change is given. Which \
         coins are handed over? Reply with only a JSON array of the coin values as numbers, \
         largest first, repeating a value once for each coin of that value.",
    );
    defers(
        "The kingdom of Vell no longer mints coins worth 1, 9, 12 and 25 grots. A toll of \
         exactly 83 grots must be paid with the fewest coins possible. How many coins are \
         used? Reply with digits only.",
    );
}

#[test]
fn best_load_is_answered() {
    answers(
        "The following two-way tracks join five camps, with lengths in km: Lund-Mora 6, \
         Lund-Nora 2, Mora-Nora 3, Mora-Orsa 4, Nora-Orsa 9, Orsa-Pitea 5 and Mora-Pitea 11. \
         What is the distance in km of the shortest route from Lund to Pitea when all tracks \
         are open, and what is that distance once the Orsa-Pitea track is closed? Respond \
         with only a JSON object with the keys \"closed\" and \"open\" and integer values.",
        "{\"closed\":16,\"open\":14}",
    );
    answers(
        "A build consists of six steps with these durations in weeks: K 3, L 7, M 2, N 5, O \
         4, Q 6. Each task can begin only once the tasks it depends on are complete: M \
         depends on K, N depends on K and L, O depends on M and N, Q depends on L. What is \
         the minimum time for the whole build in weeks, and by how many weeks at most could \
         task M alone overrun without delaying that minimum time? Reply with only a JSON \
         object with the keys \"slack\" and \"time\" and whole-number values.",
        "{\"slack\":7,\"time\":16}",
    );
    answers(
        "Any number of tasks can be done in parallel. Q requires L. O requires M and N. N \
         requires K and L. M requires K. The durations in hours are: K 3, L 7, M 2, N 5, O 4, \
         Q 6. A job has six tasks. What is the least number of hours in which the whole job \
         can be finished, and by how many hours at most could task Q alone take longer than \
         planned without lengthening the job? Reply with only a JSON object with the keys \
         \"duration\" and \"overrun\" and whole-number values.",
        "{\"duration\":16,\"overrun\":3}",
    );
    answers(
        "A mule can carry at most 12 kg. Five tools are available: anvil, 9 kg, worth 40 \
         florins; bellows, 4 kg, worth 17; chisel, 2 kg, worth 11; drill, 6 kg, worth 29; \
         easel, 5 kg, worth 20. Each tool is either taken whole or left behind. Which set of \
         tools has the greatest total worth without exceeding the weight limit? Reply with \
         only a JSON array of the chosen tool names in alphabetical order.",
        "[\"bellows\",\"chisel\",\"drill\"]",
    );
    answers(
        "Eight items are on offer: map (1 kg) worth 6; kettle (3 kg) worth 10; axe (4 kg) \
         worth 12; stool (5 kg) worth 13; lantern (2 kg) worth 7; net (6 kg) worth 19; tarp \
         (7 kg) worth 20; flask (2 kg) worth 8. No item can be split. The limit is 13 kg. \
         Which items should be taken to get the highest total value without going over the \
         limit? Give only a JSON array of the names of the chosen items in alphabetical \
         order.",
        "[\"axe\",\"flask\",\"map\",\"net\"]",
    );
    answers(
        "A small boat can hold up to 20 kg. Five tools are waiting: anvil, 9 kg, worth 40 \
         florins; bellows, 4 kg, worth 17 florins; chisel, 2 kg, worth 11 florins; drill, 6 \
         kg, worth 29 florins; easel, 5 kg, worth 20 florins. Each tool is taken whole or \
         left behind. What is the greatest total worth that can be carried without exceeding \
         the weight limit? Reply with digits only.",
        "89",
    );
    answers(
        "A mule can carry at most 15 kg. Five tools are available: Anvil, 9 kg, worth 40 \
         florins; Bellows, 4 kg, worth 17; Chisel, 2 kg, worth 11; Drill, 6 kg, worth 29; \
         Easel, 5 kg, worth 20. Each tool is either taken whole or left behind. Which \
         combination of tools has the highest total value without exceeding the limit? Reply \
         with only a JSON array of the tool names in alphabetical order.",
        "[\"Anvil\",\"Drill\"]",
    );
    answers(
        "Six towns are joined only by these two-way roads, with lengths in km: A\u{2013}B 4, A\u{2013}C 2, \
         B\u{2013}C 5, B\u{2013}D 10, C\u{2013}E 3, E\u{2013}D 4, D\u{2013}F 11, E\u{2013}F 16. What is the length in km of the \
         shortest route from A to F when every road is open, and what is it when the E\u{2013}D road \
         is closed? Return only a JSON object with keys \"open\" and \"closed\" and integer \
         values.",
        "{\"open\":20,\"closed\":21}",
    );
    answers(
        "A pack can hold at most 8 kg. The available items are: tent (4 kg, value 12), stove \
         (3 kg, value 9), rope (2 kg, value 5), lamp (1 kg, value 4), axe (5 kg, value 13). \
         Each item can be taken at most once. What is the maximum total value that can be \
         carried? Reply with digits only.",
        "25",
    );
    answers(
        "A pack can hold at most 8 kg. Five items are available: tent (4 kg, worth 12); stove \
         (3 kg, worth 9); rope (2 kg, worth 5); lamp (1 kg, worth 4); axe (5 kg, worth 13). \
         Each item is either taken whole or left behind. Which items should be taken to get \
         the greatest total worth without exceeding the weight limit? Reply with only a JSON \
         array of the item names in alphabetical order.",
        "[\"lamp\",\"stove\",\"tent\"]",
    );
}

#[test]
fn best_load_is_deferred() {
    defers(
        "Three towns are connected by these roads, with distances in miles: Oak-Pine 5, \
         Pine-Quay 3. What is the length of the shortest route from Oak to Quay when every \
         road is open, and what is it when the Oak-Pine road is closed? Reply with only a \
         JSON object with the keys \"open\" and \"closed\" and whole-number values.",
    );
    defers(
        "A mule can carry at most 3 kg. Three tools are available: red, 3 kg, worth 5 \
         florins; blue, 3 kg, worth 5; green, 4 kg, worth 6. Each tool is either taken whole \
         or left behind. Which set of tools has the greatest total worth without exceeding \
         the weight limit? Reply with only a JSON array of the chosen tool names in \
         alphabetical order.",
    );
    defers(
        "A mule can carry at most 12 kg. Five tools are available: anvil, 9 kg, worth 40 \
         florins; bellows, 4 kg, worth 17; chisel, 2 kg, worth 11; drill, 6 kg, worth 29; \
         easel, 5 kg, worth 20. Which set of tools has the greatest total worth without \
         exceeding the weight limit? Reply with only a JSON array of the chosen tool names in \
         alphabetical order.",
    );
    defers(
        "A mule can carry at most 12 kg. Five tools are available: anvil, 9 lb, worth 40 \
         florins; bellows, 4 lb, worth 17; chisel, 2 lb, worth 11; drill, 6 lb, worth 29; \
         easel, 5 lb, worth 20. Each tool is either taken whole or left behind. Which set of \
         tools has the greatest total worth without exceeding the weight limit? Reply with \
         only a JSON array of the chosen tool names in alphabetical order.",
    );
    defers(
        "A mule can carry at most 12 kg. Five tools are available: anvil, 9 kg, worth 40 \
         florins; bellows, 4 kg, worth 17; chisel, 2 kg, worth 11; drill, 6 kg, worth 29; \
         easel, 5 kg, worth 20. Each tool is either taken whole or left behind. The drill and \
         the chisel cannot travel together. Which set of tools has the greatest total worth \
         without exceeding the weight limit? Reply with only a JSON array of the chosen tool \
         names in alphabetical order.",
    );
    defers(
        "A mule can carry at most 12 kg. Five tools are available: anvil, 9 kg, worth 40 \
         florins; bellows, 4 kg, worth 17; chisel, 2 kg, worth 11; drill, 6 kg, worth 29; \
         easel, 5 kg, worth 20. Each tool is either taken whole or left behind. Which set of \
         tools has the greatest total worth without exceeding the weight limit? Reply with \
         only a JSON array of the chosen tool names, heaviest first.",
    );
    defers(
        "A cargo drone can lift at most 15 kg. Seven parcels are waiting: stove, 4 kg, worth \
         19 credits; tent, 7 kg, worth 31; rope, 3 kg, worth 12; camera, 2 kg, worth 9; \
         radio, 5 kg, worth 22; blanket, 6 kg, worth 26; lamp, 1 kg, worth 3. Each parcel is \
         either taken whole or left behind. Which set of parcels has the smallest total \
         worth? Reply with only a JSON array of the chosen parcel names in alphabetical \
         order.",
    );
    defers(
        "A cargo drone can lift at most 15 kg. Seven parcels are waiting: stove, 4 kg, worth \
         19 credits; tent, 7 kg, worth 31; rope, 3 kg, worth 12; camera, 2 kg, worth 9; \
         radio, 5 kg, worth 22; blanket, 6 kg, worth 26; lamp, 1 kg, worth 3. Each parcel is \
         either taken whole or left behind. The drone must carry at least four parcels. Which \
         set of parcels has the greatest total worth without exceeding the weight limit? \
         Reply with only a JSON array of the chosen parcel names in alphabetical order.",
    );
}

#[test]
fn grid_routes_is_answered() {
    answers(
        "A robot moves on a grid from the point (0,0) to the point (4,3). Each move is one \
         unit right or one unit up. How many distinct paths are there? Reply with digits \
         only.",
        "35",
    );
    answers(
        "A delivery van drives on a city grid from the corner (1,2) to the corner (6,5). \
         Every step goes exactly one block north, from (x,y) to (x,y+1), or one block east, \
         from (x,y) to (x+1,y). The corners (3,3), (4,4) and (5,2) are blocked. How many \
         different routes can the delivery van take? Give only digits.",
        "10",
    );
    answers(
        "The intersections (1,1), (3,2), (2,4) and (5,5) are closed and may not be entered. A \
         courier walks on a street grid from the intersection (0,0) to the intersection \
         (6,6). Every step goes exactly one block east or one block north. How many routes \
         are possible? Answer with the number only.",
        "87",
    );
    answers(
        "On a grid, a robot starts at (0,0) and must reach (5,4), moving only one step right \
         or one step up at a time. The cells (2,2) and (4,1) are blocked. How many different \
         paths are there? Reply with digits only.",
        "46",
    );
    answers(
        "A taxi drives on a city grid from the corner (0,0) to the corner (3,6). It can only \
         move one block east or one block north at a time. The corner (1,3) is closed. How \
         many different routes can the taxi take? Give only digits.",
        "44",
    );
}

#[test]
fn grid_routes_is_deferred() {
    defers(
        "A courier walks on a street grid from the intersection (0,0) to the intersection \
         (5,4). Every step goes exactly one block east, from (x,y) to (x+1,y), or one block \
         north, from (x,y) to (x,y+1). The intersections (0,0) and (4,1) are closed and may \
         not be entered. How many different routes can the courier take? Give only digits.",
    );
    defers(
        "A courier walks on a street grid from the intersection (0,0) to the intersection \
         (5,4). Every step goes exactly one block east, from (x,y) to (x+1,y), or one block \
         north, from (x,y) to (x,y+1). The courier may also step diagonally once. How many \
         different routes can the courier take? Give only digits.",
    );
    defers(
        "A courier walks on a street grid from the intersection (0,0) to the intersection \
         (5,4). Every step goes exactly one block east, from (x,y) to (x,y+1), or one block \
         north, from (x,y) to (x+1,y). How many different routes can the courier take? Give \
         only digits.",
    );
    defers(
        "A courier walks on a street grid from the intersection (0,0) to the intersection \
         (5,4). Every step goes exactly one block east or one block west. How many different \
         routes can the courier take? Give only digits.",
    );
    defers(
        "A courier walks on a street grid from the intersection (0,0) to the intersection \
         (5,4). Every step goes exactly one block east or one block north. How many different \
         routes can the courier take that pass through (2,2)? Give only digits.",
    );
    defers(
        "A courier walks on a street grid from the intersection (0,0) to the intersection \
         (5,4). Every step goes exactly one block east or one block north. How many different \
         routes can the courier take? Reply with the answer as a fraction.",
    );
    defers(
        "A courier walks on a street grid from the intersection (0,0) to the intersection \
         (5,4). Every step goes one or two blocks east or one block north. How many different \
         routes can the courier take? Give only digits.",
    );
}

#[test]
fn measuring_jugs_is_answered() {
    answers(
        "You have an unmarked 3-litre jug and an unmarked 5-litre jug, both empty, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; or pour from one jug into the other until the first is \
         empty or the second is full, whichever happens first. What is the smallest number of \
         moves after which one of the jugs holds exactly 4 litres? Reply with digits only.",
        "6",
    );
    answers(
        "You are given an empty 5-gallon bucket and an empty 8-gallon bucket and a well. Each \
         move is one of the following: fill a bucket from the well, empty a bucket onto the \
         ground, or pour from one bucket into the other until the first is empty or the \
         second is full. What is the least number of moves needed so that the 8-gallon bucket \
         contains exactly 2 gallons? Give only digits.",
        "6",
    );
    answers(
        "You have a 4-litre jug, a 9-litre jug and a 13-litre jug, all empty, and a tap. A \
         move is one of these: pour from one jug into another until the first is empty or the \
         second is full, whichever comes first; fill any jug to the top from the tap; empty \
         any jug completely. What is the minimum number of moves after which some jug holds \
         exactly 6 litres? Answer with the number only.",
        "8",
    );
    answers(
        "You have an unmarked 9-pint jug and an unmarked 13-pint jug, both empty, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; or pour from one jug into the other until the first is \
         empty or the second is full, whichever happens first. What is the fewest number of \
         moves after which either jug holds exactly 7 pints? Reply with digits only.",
        "16",
    );
    answers(
        "You have a 3-litre jug and a 5-litre jug, both empty, and an unlimited supply of \
         water. You may fill a jug, empty a jug, or pour from one jug into the other until \
         the first is empty or the second is full. Each of these counts as one move. What is \
         the minimum number of moves needed to get exactly 4 litres in one of the jugs? Reply \
         with digits only.",
        "6",
    );
    answers(
        "You have an empty 4-litre jug and an empty 7-litre jug and a tap. In one move you \
         can fill one jug from the tap, empty one jug, or pour from one jug into the other \
         until the first is empty or the second is full. What is the fewest number of moves \
         needed to measure exactly 5 litres? Reply with digits only.",
        "8",
    );
}

#[test]
fn measuring_jugs_is_deferred() {
    defers(
        "You have an unmarked 4-litre jug and an unmarked 6-litre jug, both empty, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; or pour from one jug into the other until the first is \
         empty or the second is full, whichever happens first. What is the smallest number of \
         moves after which one of the jugs holds exactly 3 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 3-litre jug and an unmarked 5-litre jug and a tap. One move is \
         any one of these: fill one jug to the brim from the tap; empty one jug completely \
         down the drain; or pour from one jug into the other until the first is empty or the \
         second is full, whichever happens first. What is the smallest number of moves after \
         which one of the jugs holds exactly 4 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 3-litre jug and an unmarked 5-litre jug, both empty, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; pour half of one jug away; or pour from one jug into the \
         other until the first is empty or the second is full, whichever happens first. What \
         is the smallest number of moves after which one of the jugs holds exactly 4 litres? \
         Reply with digits only.",
    );
    defers(
        "You have an unmarked 3-litre jug and an unmarked 5-litre jug, both empty, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; or pour from one jug into the other until the first is \
         empty or the second is full, whichever happens first. What is the smallest number of \
         moves after which the jugs together hold exactly 4 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 3-litre jug and an unmarked 5-litre jug, both empty, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; or pour from one jug into the other until the first is \
         empty or the second is full, whichever happens first. What is the smallest number of \
         moves after which one of the jugs holds exactly 4 litres? Reply with the sequence of \
         moves.",
    );
    defers(
        "You have an unmarked 7-litre jug and an unmarked 11-litre jug, both full, and a tap. \
         One move is any one of these: fill one jug to the brim from the tap; empty one jug \
         completely down the drain; or pour from one jug into the other until the first is \
         empty or the second is full, whichever happens first. What is the smallest number of \
         moves after which one of the jugs holds exactly 6 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 7-litre jug and an unmarked 11-litre jug, both empty, and a \
         tap. One move is any one of these: fill one jug to the brim from the tap; empty one \
         jug completely down the drain; or pour from one jug into the other until the first \
         is empty or the second is full, whichever happens first. What is the smallest number \
         of pours after which one of the jugs holds exactly 6 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 7-litre jug and an unmarked 11-litre jug, both empty, and a \
         tap. One move is any one of these: fill one jug to the brim from the tap; empty one \
         jug completely down the drain; or pour from one jug into the other until the first \
         is empty or the second is full, whichever happens first. What is the smallest number \
         of moves after which one of the jugs holds exactly 6 litres and the other is empty? \
         Reply with digits only.",
    );
}
