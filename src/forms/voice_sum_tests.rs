//! Questions about matches, money and hours, in voices the other tests do
//! not have, and plain sentences that change them: each of those must be
//! declined, wherever it stands.

use super::solve;

/// The prompt with a sentence put before it, between two of its sentences,
/// before its records and after everything.
fn with(prompt: &str, sentence: &str) -> Vec<String> {
    let mut out = vec![
        format!("{sentence} {prompt}"),
        format!("{prompt}\n\n{sentence}"),
        prompt.replacen("\n\n", &format!("\n\n{sentence}\n\n"), 1),
    ];
    if let Some((head, tail)) = prompt.split_once(". ") {
        out.push(format!("{head}. {sentence} {tail}"));
    }
    out
}

fn declines(prompts: &[&str], edits: &[(usize, &str, &str)], sentences: &[&str]) {
    for (at, old, new) in edits {
        let prompt = prompts[*at];
        assert!(prompt.contains(old), "{old}");
        assert_eq!(solve(&prompt.replacen(old, new, 1)), None, "{new}");
    }
    for prompt in prompts {
        for sentence in sentences {
            for text in with(prompt, sentence) {
                assert_eq!(solve(&text), None, "{sentence}: {text}");
            }
        }
    }
}

fn answers(prompts: &[&str], expected: &[&str]) {
    assert_eq!(prompts.len(), expected.len());
    for (prompt, answer) in prompts.iter().zip(expected) {
        assert_eq!(solve(prompt).as_deref(), Some(*answer), "{prompt}");
    }
}

const NOTICE: &[&str] = &[
    r#"Hi Sanne,

One of our hire bikes is badly overdue and somebody needs a nudge. Today is 2026-05-20. Please pick the tenant whose bike should have come back the longest time ago (days overdue is today's date minus the due back date) and fill in our standard message:

Hello {first name}, your {bike} was due back on {due back} - that is {days} days ago. The late fee stands at ${fee}.

Please write the date like 7 May 2026 (day, month in full, year). Weekly contracts pay $2.50 per day overdue and Monthly contracts $1.75 per day overdue, but never more than $55.00, and the fee always has two decimals. April has 30 days.

I only need the message itself.

tenant | contract | bike | due back
Aurelio Santos | Weekly | city bike | 2026-05-04
Niamh Byrne | Monthly | cargo bike | 2026-04-22
Oskar Lind | Weekly | road bike | 2026-04-27
Thu Pham | Monthly | folding bike | 2026-05-30"#,
    r#"Write ONE reminder, to the borrower whose tool is the most days overdue.

Today: 2026-06-30. Days overdue = today minus the due date.
Fill in this text and send back only the finished text:

Dear {first name}, the {tool} you borrowed was due on {due date} and is now {days} days overdue. You owe ${fine} so far.

Dates: day, full month name, year, e.g. 4 August 2026.
Fines: Staff $0.80 per day overdue, Public $1.10 per day overdue. No fine is higher than $18.00. Always two decimals.
NB: June has 30 days.

borrower | group | tool | due
Lucinda Farrow | Staff | heat gun | 2026-06-19
Maarten Vos | Public | pressure washer | 2026-06-11
Nadira Khan | Public | floor sander | 2026-06-25
Obed Asante | Staff | tile cutter | 2026-06-13"#,
    r#"whoever has had their thing overdue the longest needs a nudge, can you write it for me? it's 2025-05-01 today, and days overdue is today minus the due date. use this and fill in the gaps:

Hey {first name}, any chance of getting the {thing} back? It was due {due date}, that's {days} days ago, and the late fee is up to ${fee}.

write the date like Mar 9, 2025 (short month, day, year). late fee is $0.60 a day for basic and $0.35 a day for plus, max $12.00, always with 2 decimals. april has 30 days. just the message pls

neighbour | plan | thing | due
Rosie Clarke | basic | hedge trimmer | 2025-04-18
Sven Holm | plus | wheelbarrow | 2025-04-02
Tariq Aziz | basic | ladder | 2025-04-07
Uma Patel | plus | leaf blower | 2025-05-06"#,
    r#"As of 2026-03-15, one of the customers below is further past the due date than any other. Please prepare the notice for that customer. The number of days overdue is 2026-03-15 minus the due date. Use the template below, replace each placeholder, and return only the completed notice.

Dear {first name}, our records show that the {equipment} was due on {due date} and is {days} days overdue. The outstanding late fee is ${fee}.

Format the date as month name, day, comma, year (for example, July 9, 2026). The late fee is $1.25 per day overdue for Premium members and $2.00 per day overdue for Standard members, up to a maximum of $45.00. Show the fee with two decimal places. February 2026 has 28 days.

customer | membership | equipment | due date
Alicia Romero | Premium | projector | 2026-03-02
Brandon Lee | Standard | sound system | 2026-02-17
Chiara Conti | Premium | camera | 2026-02-20
Derek Olsen | Standard | tripod | 2026-04-01"#,
];

#[test]
fn notice_in_other_voices() {
    answers(
        NOTICE,
        &[
            r#"Hello Niamh, your cargo bike was due back on 22 April 2026 - that is 28 days ago. The late fee stands at $49.00."#,
            r#"Dear Maarten, the pressure washer you borrowed was due on 11 June 2026 and is now 19 days overdue. You owe $18.00 so far."#,
            r#"Hey Sven, any chance of getting the wheelbarrow back? It was due Apr 2, 2025, that's 29 days ago, and the late fee is up to $10.15."#,
            r#"Dear Brandon, our records show that the sound system was due on February 17, 2026 and is 26 days overdue. The outstanding late fee is $45.00."#,
        ],
    );
}

#[test]
fn notice_declines_what_it_cannot_place() {
    declines(
        NOTICE,
        &[
            (0, "but never more than", "and never less than"),
            (1, "No fine is higher than", "Every fine is higher than"),
            (2, "max $12.00", "min $12.00"),
            (3, "The late fee is $", "The late fee is not $"),
        ],
        &[
            "The first one has already paid.",
            "We gave everybody an extra week.",
            "Half price for the little ones.",
            "The last person moved away.",
        ],
    );
}

const BRACKET: &[&str] = &[
    r#"Four bakers reached the last stage of the village baking contest, which was run as a knockout: in the semi-finals the first seed took on the fourth seed while the second seed took on the third, and the two who came through met in the final. In every round the judges gave each baker a mark, shown in the table under that round, and whoever had the higher mark won; if the marks were the same, the baker with the smaller seed number went through. Who took the prize, and whom did they beat in the final? Answer as Champion/Runner-up.

seed | baker | semi | final
1 | Leocadia | 31 | 35
2 | Matthias | 28 | 36
3 | Nerys | 28 | 38
4 | Oberon | 33 | 38"#,
    r#"4 of us did a karting knockout, seeded 1 to 4. semis were 1 v 4 and 2 v 3 and then the winners raced in the final. numbers in the table are seconds so lower wins. if it was a dead heat the one with the higher seed number went through. who won and who came second? answer like winner/runner-up

seed | name | semi | final
1 | dee | 301 | 288
2 | arlo | 305 | 290
3 | tam | 296 | 290
4 | bex | 301 | 275"#,
    r#"Eight companies entered the sales pitch tournament, seeded 1 through 8. The quarterfinal pairings were 1 vs 8, 4 vs 5, 2 vs 7, and 3 vs 6. In the semifinals, the winner of 1 vs 8 faced the winner of 4 vs 5, and the winner of 2 vs 7 faced the winner of 3 vs 6. The two semifinal winners competed in the final. The company with the higher score in a round won its matchup. In the event of a tie, the better-seeded company (the one with the lower seed number) advanced. The table shows the score of each company for every round, including rounds it did not reach.

Which company won, and which was the runner-up? Reply in the format Winner/Runner-up.

seed | company | quarterfinal | semifinal | final
1 | Apex | 88 | 79 | 91
2 | Borealis | 76 | 84 | 85
3 | Cobalt | 81 | 84 | 77
4 | Delphi | 90 | 82 | 80
5 | Everest | 90 | 86 | 83
6 | Falcon | 79 | 75 | 95
7 | Granite | 74 | 88 | 70
8 | Horizon | 85 | 80 | 89"#,
    r#"Four chefs cooked against each other in a knockout competition. They were seeded from 1 to 4. In the first semi-final, seed 1 cooked against seed 4. In the second semi-final, seed 2 cooked against seed 3. The winner of the first semi-final and the winner of the second semi-final then cooked against each other in the final. In each round, the chef who received more points won. If both chefs received the same number of points, the chef with the lower seed number won. The table shows the points for each round. Give only the name of the chef who won the final.

seed | chef | semi-final | final
1 | Umberto | 17 | 15
2 | Vanessa | 14 | 18
3 | Wolfgang | 14 | 19
4 | Xenia | 16 | 20"#,
];

#[test]
fn bracket_in_other_voices() {
    answers(
        BRACKET,
        &[
            r#"Oberon/Matthias"#,
            r#"bex/tam"#,
            r#"Borealis/Delphi"#,
            r#"Vanessa"#,
        ],
    );
}

#[test]
fn bracket_declines_what_it_cannot_place() {
    declines(
        BRACKET,
        &[
            (1, "lower wins", "lower wins when it rains"),
            (0, "in the final", "in the final, twice"),
            (1, "lower wins", "lower wins, except in the final"),
            (2, "won its matchup", "did not win its matchup"),
            (
                3,
                "the chef who received more points won",
                "the chef who received more points lost",
            ),
        ],
        &[
            "Whoever came second is the one we want.",
            "The two best players changed places.",
            "The first round was played again.",
            "One of them went home early.",
            "This year the loser takes the prize.",
        ],
    );
}

const LEAGUE: &[&str] = &[
    r#"Goal: final league table.
Input: one result per line, home team, home goals-away goals, away team.
Points:
- win: 2
- draw: 1
- loss: 0
- losing by exactly one goal: 1 bonus point
Order:
1. points, highest first
2. goal difference (scored minus conceded)
3. goals scored
4. team name, A to Z
Output: JSON array of [team, points] arrays from first to last, e.g. [["A",9],["B",4]]. JSON only.

Comets 5-3 Meteors
Rockets 2-2 Comets
Meteors 1-0 Rockets
Comets 0-1 Rockets
Meteors 4-4 Comets
Rockets 3-1 Meteors"#,
    r#"these are the scores from the office foosball league. can you do the final table? 2 points for a win, 1 for a draw, 0 for a loss. if teams are tied on points it goes to goal difference, then most goals scored, then alphabetical. i want it as a JSON array of [team, points] pairs, best team first, like [["a",5],["b",3]]. just the array

accounts 3-3 design
sales 1-0 ops
design 2-4 sales
ops 2-2 accounts
sales 0-0 accounts
ops 1-3 design"#,
    r#"The standings shall be compiled from the results below, in which the home club is named first. A win shall earn 4 points, a draw 2 points and a loss no points. A club that loses by 4 or fewer shall in addition earn 1 bonus point. Clubs shall be placed in order of points; where points are equal, the club with the greater points difference (scored minus conceded) shall be placed higher, and if that is also equal, the clubs shall be placed in alphabetical order. The reply shall be a JSON array of arrays, each containing the name of a club and its points, from first place to last, for example [["Q",8],["R",5]].

Northgate 21-14 Southfield
Eastmoor 17-17 Northgate
Southfield 24-20 Eastmoor
Northgate 13-16 Southfield
Eastmoor 30-9 Southfield
Northgate 22-19 Eastmoor"#,
    r#"Three teams played each other at home and away. You will find all their results below. Work out the final table. The winner of a match gets three points. If a match ends in a draw, both teams get one point. The loser gets no points. Put the team with the most points at the top. If two or more teams have the same number of points, put the one with the better goal difference higher. If they are still level, put the one that has scored more goals higher, and if that does not separate them either, use alphabetical order. Reply with a JSON array of [team, points] pairs in the order of the table, for example [["A",6],["B",3]]. Write nothing else.

Reds 1-0 Blues
Greens 2-2 Reds
Blues 3-1 Greens
Reds 0-2 Greens
Blues 2-0 Reds
Greens 1-1 Blues"#,
];

#[test]
fn league_in_other_voices() {
    answers(
        LEAGUE,
        &[
            r#"[["Rockets",6],["Comets",5],["Meteors",3]]"#,
            r#"[["sales",5],["design",3],["accounts",3],["ops",1]]"#,
            r#"[["Northgate",11],["Eastmoor",8],["Southfield",8]]"#,
            r#"[["Blues",7],["Greens",5],["Reds",4]]"#,
        ],
    );
}

#[test]
fn league_declines_what_it_cannot_place() {
    declines(
        LEAGUE,
        &[
            (1, "best team first", "best team first and the date"),
            (0, "1. points, highest first", "1. points, lowest first"),
            (1, "best team first", "best team last"),
            (
                3,
                "with the better goal difference higher",
                "with the better goal difference lower",
            ),
            (
                3,
                "has scored more goals higher",
                "has scored more goals lower",
            ),
            (2, "greater points difference", "smaller points difference"),
        ],
        &[
            "The first match does not count.",
            "One team was sent home.",
            "The last two teams joined together.",
            "Turn the table upside down.",
        ],
    );
}

const EXPENSES: &[&str] = &[
    r#"Hi all,

Time to settle up for the ski trip (that's Anneke, Bilal, Chloe and Dmitri). Below is everything we spent: who paid, how much in dollars, and for whom. Each cost is split equally between the people it was for, and "everyone" is all four of us. If you paid for something but aren't in the last column, you don't owe any of it. What I'd like is each person's balance, i.e. what they paid in total less their shares in total: plus for people who should get money back, minus for people who should pay.

Send it as a JSON object with our names as keys and the balances as numbers, please.

who paid | amount | for whom
Anneke | 260 | everyone
Bilal | 48 | Bilal, Chloe
Chloe | 90 | Anneke, Bilal, Dmitri
Dmitri | 100 | everyone
Anneke | 21 | Chloe, Dmitri, Anneke"#,
    r#"me (Lou), Max and Nia went camping and need to sort out the money. here's who paid what in dollars and who it was for, split evenly between whoever's in the last column ("all" is the three of us). if the person who paid isn't in that column they don't pay a share. can you tell me what everyone's balance is? that's what you paid minus your shares, so plus means you're owed and minus means you owe. JSON object with names and numbers please, no other text

paid by | amount | split between
Lou | 72 | all
Max | 18 | Nia, Lou
Nia | 45 | all
Max | 24 | Max, Nia, Lou
Lou | 10 | Max, Nia"#,
    r#"Please settle the expenses from the conference trip. The participants were Carlos, Denise, Evan, and Farah. The table shows who paid, the amount in dollars, and who shared the expense. Each expense is divided equally among the people who shared it; "everyone" refers to all four participants. The person who paid is only responsible for a share if he or she is listed in the last column.

For each participant, calculate the total amount paid minus the total of his or her shares. A positive result means the participant is owed money; a negative result means the participant owes money. Return a JSON object with the participants' names as keys and the results as numbers. Do not include any other text.

paid by | amount | shared by
Carlos | 340 | everyone
Denise | 96 | Carlos, Evan
Evan | 150 | Denise, Evan, Farah
Farah | 88 | everyone
Denise | 60 | Farah, Denise"#,
    r#"Five friends, Jonas, Katya, Liam, Mona and Nico, shared a holiday house. Each line below tells you who paid for something, what it cost in dollars, and between whom the cost is split. The cost is always split in equal parts. "the whole group" means all five of them. The person who paid has a part of the cost only when their name is in the last column. Now work out the balance of each friend. The balance is everything the friend has paid minus all of the friend's parts. It is positive when the friend should receive money, and negative when the friend should pay money. Reply with a JSON object that has the five names as keys and the balances as numbers.

who paid | cost | split between
Jonas | 125 | the whole group
Katya | 30 | Jonas, Katya
Liam | 75 | the whole group
Mona | 42 | Liam, Katya, Jonas
Nico | 100 | the whole group
Katya | 16 | Nico, Mona"#,
];

#[test]
fn expenses_in_other_voices() {
    answers(
        EXPENSES,
        &[
            r#"{"Anneke":154,"Bilal":-96,"Chloe":-31,"Dmitri":-27}"#,
            r#"{"Lou":26,"Max":-10,"Nia":-16}"#,
            r#"{"Carlos":185,"Denise":-31,"Evan":-55,"Farah":-99}"#,
            r#"{"Jonas":36,"Katya":-43,"Liam":1,"Mona":-26,"Nico":32}"#,
        ],
    );
}

#[test]
fn expenses_declines_what_it_cannot_place() {
    declines(
        EXPENSES,
        &[
            (
                1,
                "minus your shares",
                "minus your shares for the first week",
            ),
            (0, "in the last column", "in the first column"),
            (1, "minus your shares", "plus your shares"),
            (
                3,
                "only when their name is in",
                "only when their name is not in",
            ),
            (
                2,
                "only responsible for a share if he or she is listed",
                "only responsible for a share if he or she is not listed",
            ),
        ],
        &[
            "The first bill was paid back already.",
            "Two of us share a purse.",
            "The last one eats for free.",
            "The prices are in another currency.",
        ],
    );
}

const PAYROLL: &[&str] = &[
    r#"Goal: gross pay per employee for the week.
Input: employee,day,start,end (24-hour clock).
Rates per hour: Cosmo $20.00, Delia $18.00, Edda $22.00.
Rules:
- Hours in a shift = end minus start.
- Unpaid break: 45 minutes if the shift is longer than 6 hours, otherwise none.
- Monday to Saturday: paid hours up to 7.5 per shift at the hourly rate, paid hours above 7.5 at 1.5 times the hourly rate.
- Sunday: all paid hours at 2 times the hourly rate; no overtime rule.
Output: JSON object, employee -> gross pay in dollars (number). JSON only.

employee,day,start,end
Cosmo,Mon,06:00,16:30
Cosmo,Wed,06:00,12:00
Cosmo,Sun,08:00,14:30
Delia,Tue,11:00,20:45
Delia,Sat,11:00,16:30
Edda,Thu,05:30,14:00
Edda,Sun,10:00,13:00"#,
    r#"can you do the wages for the bar this week? Ravi gets $14.00 an hour and Suki gets $15.00. if a shift is longer than 5 hours take off 30 min for the break. anything over 8 hours in one shift (once the break's off) is time and a half. sundays are double time for the whole shift, no overtime on top. JSON object with what each of them earned in dollars pls, just numbers

who,day,start,finish
Ravi,Tue,11:00,20:00
Suki,Tue,16:00,22:00
Ravi,Fri,10:00,21:30
Suki,Sun,12:00,19:00"#,
    r#"How much did Orla and Pavel earn at the garden centre this week? Orla earns $15.00 an hour and Pavel $18.00. A shift lasts from its from time to its to time, but if that is more than 5 hours, 45 minutes are taken off for lunch, which is not paid. On an ordinary weekday the first 8 paid hours of a shift are paid at the normal rate and any further hours at one and a half times that rate. On Saturdays every paid hour counts for 1.5 times the normal rate, however long the shift. Give a JSON object with the two names and what each of them earned in dollars.

name,day,from,to
Orla,Tue,09:00,19:00
Pavel,Tue,13:00,18:00
Orla,Sat,09:00,15:00
Pavel,Thu,08:00,18:30"#,
    r#"Hello,

Could you work out this week's gross pay for Hedda and Ivar, who cover our reception? Hedda is on $17.00 an hour and Ivar on $19.00 an hour. Anyone who is in for more than 6 hours takes a 30-minute break that we do not pay for. The first 8 paid hours of a shift are at the normal rate, and anything beyond that is at 1.5 times the normal rate. Saturday is the exception: all paid hours on a Saturday are at twice the normal rate, however many there are.

Please send me a JSON object with their names and the pay in dollars, without a dollar sign and without any other text.

name | day | arrived | left
Hedda | Tue | 08:00 | 18:00
Ivar | Wed | 12:00 | 17:30
Hedda | Sat | 09:00 | 14:00
Ivar | Mon | 07:30 | 18:00"#,
];

#[test]
fn payroll_in_other_voices() {
    answers(
        PAYROLL,
        &[
            r#"{"Cosmo":567.5,"Delia":274.5,"Edda":305.25}"#,
            r#"{"Ravi":297.5,"Suki":277.5}"#,
            r#"{"Orla":266.25,"Pavel":281.25}"#,
            r#"{"Hedda":344.25,"Ivar":313.5}"#,
        ],
    );
}

#[test]
fn payroll_declines_what_it_cannot_place() {
    declines(
        PAYROLL,
        &[
            (0, "otherwise none", "otherwise none unless it is late"),
            (0, "otherwise none", "otherwise the same"),
            (1, "no overtime on top", "overtime on top"),
            (2, "which is not paid", "which is paid"),
            (3, "that we do not pay for", "that we pay for"),
        ],
        &[
            "The rule about breaks was dropped this year.",
            "The first shift was a trial and nobody was paid for it.",
            "The clock was an hour fast.",
            "One of them works for free.",
            "Everybody gets ten dollars more.",
        ],
    );
}
