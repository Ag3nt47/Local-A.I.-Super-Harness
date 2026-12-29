//! Questions in wordings no reader was written for, and near misses in
//! which one unread word would change the answer.
use super::tests::{check, defer};

#[test]
fn reads_arrangements_in_a_row_in_free_wording() {
    check(&[
        ("Hi, quick one from the gallery team. We're hanging nine photographs, no two alike, in a straight line on the north wall: four landscapes, three portraits and two still lifes. The curator insists the three portraits form one continuous stretch, and she doesn't want the two still lifes touching. How many hanging orders does that leave us? A single number is all I need.", "21600"),
        ("A museum guide is planning the order of eight different exhibits along a corridor: two fossils, four minerals and two meteorites. The four minerals have to follow each other without interruption, while the two fossils may not come directly after one another. How many orders of the exhibits are allowed? Respond with a number and nothing else.", "1728"),
        ("Notice to the stage crew: ten different banners will be hung in one straight row above the stage, namely five school banners, three club banners and two sponsor banners. The three club banners shall hang as one continuous block. The two sponsor banners shall not hang in neighbouring positions. State how many orders comply with this notice, giving the number only.", "181440"),
        ("Welcome back, sports fans! Nine different medals go up on one long hook rail today: four golds, two silvers and three bronzes. House rules say the four golds hang side by side with nothing in between, and the two silvers must be kept apart. How many ways are there to hang all nine medals? Just the number, folks.", "11520"),
    ]);
}

#[test]
fn free_arrangements_in_a_row_defer_when_changed() {
    defer(&[
        "Seven different flags hang in a row: three red, two blue and two green. If the red ones hang together, the blue ones hang apart. How many orders are there? Digits only.",
        "Seven different flags, 2 blue, 3 green and 2 white, stand in a row. The green ones must all be next to each other and the white ones must be separated by a blue flag. How many orders are there? Number only.",
        "Seven different flags hang in a row: three red, two blue and two green. The red ones hang together. Ann wants a blue flag at the left. How many orders are there? Digits only.",
        "Seven different flags hang in a row: three red, two blue and two green. The red ones hang together, or the blue ones do. How many orders are there? Digits only.",
        "Seven different flags, 2 blue, 3 green and 2 white, stand along a circular track. The green ones must stand together. In how many orders? Number only.",
        "Seven different flags, 2 blue, 3 green and 2 white, stand in a row. The green ones must stand together. The two white ones hang low, and they must be apart. How many flags are there? Number only.",
        "Seven different flags hang in a row: three red, two blue and two green. The red ones hang together. The blue ones hang together with the green ones. How many orders are there? Digits only.",
    ]);
}

#[test]
fn reads_range_counts_in_free_wording() {
    check(&[
        ("Morning! Our ticket numbers run from 1 to 1600 (both included). A ticket gets a refund when its number is a multiple of 12, 15 or 20, except that multiples of 9 never get one. How many tickets get a refund? Digits only please.", "196"),
        ("From 1 to 999, how many whole numbers are divisible by 6 or 9 or 15, yet not by 10? Give me the number alone.", "211"),
        ("Rooms in the museum depot are numbered 1 to 1100. A room is checked at night if its number is divisible by 9, by 15 or by 25 (one of the three is sufficient), provided that it is not divisible by 6. How many rooms are checked at night? Answer in digits.", "116"),
        ("Parking permits are numbered consecutively from 1 to 1300. A permit is renewed automatically if its number is divisible by at least one of 10, 12 and 25; permits with a number divisible by 8 are excluded from this. How many permits are renewed automatically? Reply in digits only.", "167"),
        ("Ship's log, day 13. Crates numbered 1 to 1500 checked. Opened: crates with a number divisible by 10, by 14 or by 35. Not opened: any crate with a number divisible by 4. Number of crates opened? Figures only.", "139"),
    ]);
}

#[test]
fn free_range_counts_defer_when_changed() {
    defer(&[
        "Numbers from 1 to 900. If a number is divisible by 4, it has to be divisible by 6. How many numbers fit? Digits only.",
        "Rooms are numbered 1 to 1100. A room is checked if its number is divisible by 9, by 15 or by 25 (one of the three is not sufficient), provided that it is not divisible by 6. How many rooms are checked? Digits only.",
        "Tickets are numbered 1 to 1600 inclusive. A ticket gets a refund when its number is a multiple of 12, 15 or 20, and multiples of 9 get half. How many tickets get a refund? Digits only.",
        "Numbers from 1 to 1300. Those divisible by 10, 12 or 25 are kept; those divisible by 8 are not excluded. How many are kept? Digits only.",
        "Tickets are numbered 1 to 1600 inclusive. Cross out the multiples of 12. How many tickets are crossed out? Digits only.",
        "The houses are numbered from 1 to 900. A house is painted if its number is divisible by 5 or 7. Each needs two pots. How many pots are needed? Digits only.",
    ]);
}

#[test]
fn reads_grouped_counts_in_free_wording() {
    check(&[
        ("Do you remember how many chairs we ordered for the conference? I only know it was somewhere from 1500 to 2500. Rows of 7 left 4 chairs over, rows of 16 left 3 chairs over and rows of 9 left 2 chairs over. Please reply with the number of chairs, digits only.", "1523"),
        ("For ten points: a general has between 1100 and 2100 soldiers, neither figure being the exact count. Lined up in columns of 10 there are 9 without a place, in columns of 11 there are 3 without a place, and in columns of 9 there are 5 without a place. How many soldiers does he have? The number only.", "1499"),
        ("The museum's coin cabinet contains over 900 but not more than 1900 coins. Sorted into trays of 8, the coins leave 1 over. Sorted into trays of 11, they leave 9 over. Sorted into trays of 13, they leave 6 over. Work out the number of coins in the cabinet and write only that number.", "1241"),
        ("The registry holds between 4000 and 5000 files (both limits excluded). When the files are boxed in lots of 9, 7 files are left; when boxed in lots of 13, 11 files are left; when boxed in lots of 14, 6 files are left. State the number of files in the registry, using digits only.", "4444"),
        ("What a crowd today, somewhere above 1000 and below 2100! Seat them in rows of 7 and 6 fans are left standing. Seat them in rows of 11 and 1 is left standing. Seat them in rows of 15 and 14 are left standing. How many fans are in the crowd? Just the number, folks.", "1574"),
    ]);
}

#[test]
fn free_grouped_counts_defer_when_changed() {
    defer(&[
        "I bought a bag with more than 500 but fewer than 1100 sweets. Shared among 6 children, 1 sweet is left over. Shared among 11 children, 6 sweets are left over. Shared among 13 children, 7 sweets are left over. I then ate some. How many sweets are in the bag now? The answer is one number.",
        "A bag holds more than 500 but fewer than 1100 sweets. Shared among 6 children, 1 sweet is left over. Shared among 11 children, 6 sweets are left over. Shared among 13 children, 7 sweets are left over. How many sweets does each of the 13 children get? The answer is one number.",
        "A bag holds more than 500 but fewer than 1100 sweets. Shared among 6 children, 1 sweet is left over. Shared among 11 children, 6 sweets are left over. Shared among 13 children, 7 sweets are left over. How many red sweets are there? The answer is one number.",
        "Find the smallest number of crates between 200 and 500: in stacks of 7, 3 are left; in stacks of 11, 5 are left; in stacks of 5, 4 are left. How many stacks of 5 are there? Digits only.",
        "Bead count n lies in the range 2500 < n < 3500. n mod 9 = 5, n mod 10 = 7, n mod 13 = 3. What is n + 1? Integer only.",
        "Bead count n lies in the range 2500 < n < 3500. 2n mod 9 = 5, n mod 10 = 7, n mod 13 = 3. What is n? Integer only.",
    ]);
}

#[test]
fn reads_sums_of_powers_in_free_wording() {
    check(&[
        ("Can you double-check my modular arithmetic? I need (4^150 + 9^150 + 13^150) mod 19 (^ is the power operator). Only the resulting number, please.", "14"),
        ("The number 2^500 + 7^500 + 9^500 is far too long to print here. But if you divide it by 29, what is left over? (^ means \"to the power\".) Answer in digits only.", "11"),
        ("Suppose we add the three powers 5^88, 6^88 and 9^88 (the symbol ^ is used for powers). If the total is divided by 19, what will the remainder be? Respond with digits only.", "10"),
        ("Worked example 4. Determine the remainder of the division of 3^160 + 5^160 + 8^160 by 29. The notation a^b means a multiplied by itself b times. Your answer should consist of digits only.", "6"),
        ("Ship's log, day 15. Navigator's exercise: remainder of 2^90 + 7^90 + 9^90 on division by 31 (^ is power). Figures only.", "3"),
    ]);
}

#[test]
fn free_sums_of_powers_defer_when_changed() {
    defer(&[
        "Add 5^88, 6^88 and twice 9^88 and divide by 19. What is the remainder? Digits only.",
        "Work out 6^52, 9^52 and 13^52, add them up and then add one, and divide by 23. Which remainder do you get? Digits only.",
        "Work out 6^52, 9^52 and 13^52, multiply the three together and divide by 23. Which remainder do you get? Digits only.",
        "What is the remainder of 3^45 + 10^45 + 12^45 divided by 17 in the third step? Digits only.",
        "Find the remainder when the sum of 6^52, 9^52 and 13^52, doubled, is divided by 23. Digits only.",
        "Find the remainder when 6^52 + 9^52 + 13^52 is divided by 23, and add 4. Digits only.",
    ]);
}

#[test]
fn reads_digit_codes_in_free_wording() {
    check(&[
        ("I'm locked out of the supply room. The keypad takes a 4-digit code and all I have is Dana's note: \"No two digits the same. Digits sum to 20. First digit is twice the last digit. Third digit is 3 more than the second digit.\" What's the code? Just send the four digits.", "6473"),
        ("CRACK THE CODE. Four digits, all different. Added together they give 27. The fourth is three times the first. The third is one more than the second. What is the code? Four digits, no spaces.", "3789"),
        ("The guide has set a four-digit code for the audio device. All four digits differ, and they total 21. The third digit is half the first digit, and the second digit is 2 more than the fourth digit. Which four digits have to be entered? Give them without any other text.", "6735"),
        ("The entrance is protected by a four-digit code. The four digits are different from one another and add up to 23. The second digit is 5 greater than the first digit. The fourth digit is twice the first digit. Which code opens the entrance? State the four digits only.", "4928"),
        ("The trophy cabinet is locked with a four-digit code, sports fans! All four digits are different and together they make 18. The third digit is 4 more than the first. The second digit is double the fourth. What's the code? Just the four digits, folks.", "1854"),
    ]);
}

#[test]
fn free_digit_codes_defer_when_changed() {
    defer(&[
        "A code has four different digits which add up to 18. If the first digit is 4 less than the third, the second is double the fourth. What is the code? Four digits only.",
        "A code has four digits, all different, and they add up to 18. The third digit is 4 more than the first. The second digit is double the fourth. What is the code in reverse order? Just the four digits.",
        "A code has four digits, no two of them equal, with a sum of 22. Digit one is twice digit three. Digit four is five more than digit two. The code is entered in reverse. What is the code? Four digits only.",
        "A code has four different digits which add up to 18. Ann says the third digit is 4 more than the first, but she lies. The second digit is double the fourth. What is the code? Four digits only.",
        "A code has four digits, all different. The first two together make 18. The third digit is 4 more than the first. The second digit is double the fourth. What is the code? Just the four digits.",
        "A code has four digits, all different. Add them up and you get 18, or 19 if you count the dash. The third digit is 4 more than the first. The second digit is double the fourth. What is the code? Just the four digits.",
    ]);
}

#[test]
fn reads_blotted_numbers_in_free_wording() {
    check(&[
        ("Our scanner garbled a six-digit order number: it came through as 83K1L6, K and L being the digits it couldn't read (they might be identical, they might not). Order numbers in that series are always divisible by 88. Which order is it? Send me the six digits only.", "836176"),
        ("2E05F0 is a six-digit multiple of 88. The letters E and F each hide a digit; whether they hide the same digit is for you to find out. What is the number? Six digits only.", "230560"),
        ("On an old museum label the inventory number reads 5C46D8; C and D are digits nobody can make out any more, and they may well be the same. The inventory number was a six-digit multiple of 99. What was it? Six digits only.", "544698"),
        ("File number 7A21B6 has six digits, two of which, marked A and B, can no longer be read; A and B are not necessarily different. All file numbers in this registry are multiples of 99. State the complete file number, six digits only.", "722106"),
        ("Mud on the shirt, sports fans! The player's six-digit licence number reads 2P179Q, and mud covers the digits P and Q, which could be the same or not. The referee knows the number divides exactly by 88. What's the full licence number? Just the six digits, folks.", "231792"),
    ]);
}

#[test]
fn free_blotted_numbers_defer_when_changed() {
    defer(&[
        "A six-digit number is written 4X517Y, where X and Y are digits nobody can read. 72 goes into the number after 3 more is added. What is the number? Six digits only.",
        "If you divide the number 9R653S by 72, nothing is left over but 3. R and S are unknown digits, maybe equal. What is the number? Write all six digits.",
        "A six-digit number reads 5P38Q2. P and Q are unknown digits adding up to nine. 88 divides the number. What is the number? Six digits only.",
        "A six-digit number reads 5P38Q2 upside down. P and Q are unknown digits. 88 divides the number. What is the number? Six digits only.",
        "A six-digit number is written 4X517Y, where X and Y are digits nobody can read. Dividing the number by 9 leaves no remainder of 5. What is the number? Six digits only.",
        "A six-digit number reads 5P38Q2. P and Q are unknown digits. 88 divides the number, and the number is as large as possible. What is the number? Six digits only.",
    ]);
}

#[test]
fn reads_draws_from_counted_kinds_in_free_wording() {
    check(&[
        ("Office raffle question. The box has 7 pink, 4 white and 5 yellow slips in it. We pull three slips at random and don't put any back. What are the chances of ending up with exactly two different colours? Please answer with a reduced fraction (a/b).", "53/80"),
        ("For the jackpot: from a hat with 4 aces, 5 kings and 6 queens - fifteen cards in all - three cards are drawn blindly and not returned. What is the probability that exactly two ranks turn up? Fraction in lowest terms, form a/b.", "43/65"),
        ("In a museum shop basket lie 5 ruby, 6 jade and 4 opal pendants. A visitor picks three pendants at random and does not put any of them back. What is the probability that she has picked pendants of exactly two different stones? State it as a fully reduced fraction.", "43/65"),
        ("The tombola drum contains 5 blue, 8 green and 2 red tickets. Three tickets are drawn at random, and a ticket that has been drawn is not put back. State the probability that the three tickets drawn are of exactly two colours, as a fraction in lowest terms.", "309/455"),
        ("Ship's log, day 18. Flag locker holds 6 red, 2 white, 5 blue flags. Three taken at random, none returned. Chance that exactly two colours are taken? Reduced fraction only.", "98/143"),
    ]);
}

#[test]
fn free_draws_from_counted_kinds_defer_when_changed() {
    defer(&[
        "Flag locker holds 6 red, 2 white, 5 blue flags. Three taken at random, none returned. Chance that exactly two colours are left? Reduced fraction only.",
        "Flag locker holds 6 red, 2 white, 5 blue flags and a pennant. Three taken at random, none returned. Chance that exactly two colours are taken? Reduced fraction only.",
        "A bag holds 4 red, 5 blue and 3 green marbles. Bob takes a red marble home. Three are drawn at random without replacement. What is the probability that exactly two different colours are drawn? Reduced fraction a/b.",
        "A bag holds 4 red, 5 blue and 3 green marbles. The green marbles are sticky, so they come out twice as often. Three are drawn at random without replacement. What is the probability that exactly two different colours are drawn? Reduced fraction a/b.",
        "A bag holds 4 red, 5 blue and 3 green marbles. Ann draws three marbles at random without replacement. What is the probability that exactly two different colours stay in the bag? Reply as a reduced fraction a/b.",
        "A bag holds 4 red, 5 blue and 3 green marbles. Three are drawn at random without replacement. The first one is red. What is the probability that exactly two different colours are drawn? Reduced fraction a/b.",
    ]);
}

#[test]
fn reads_rolls_with_a_known_total_in_free_wording() {
    check(&[
        ("Settle an argument for us: someone rolled three fair six-sided dice and told us the total was 13. What's the probability that at least one of them was a 6? Reduced fraction only, e.g. 3/8.", "5/7"),
        ("UNDER THE CUP. Three fair six-sided dice lie hidden under a cup. The host peeks and says: \"The sum of the dice is 10.\" What is the probability that at least one die is showing a 2? Reduced fraction only.", "4/9"),
        ("Visitors to the games room roll three fair six-sided dice. In one roll the faces added up to 7. What is the probability that in this roll at least one die showed a 3? Answer with a reduced fraction only.", "2/5"),
        ("Three fair six-sided dice are thrown in front of a witness, who reports that the sum of the three numbers is 13. On the basis of this report, state the probability that at least one of the dice shows a 3, as a fraction in lowest terms.", "3/7"),
        ("Ship's log, day 19. Crew rolled three fair six-sided dice. Total reported: 14. Probability that at least one die shows a 5? Reduced fraction only.", "3/5"),
    ]);
}

#[test]
fn free_rolls_with_a_known_total_defer_when_changed() {
    defer(&[
        "Three fair six-sided dice are rolled. The sum is 10. What is the probability that at least one die does not show a 4? Reduced fraction a/b.",
        "Three fair six-sided dice are rolled. We scored 14 in total with the 2 bonus points. Probability that at least one die shows a 5? Reduced fraction only.",
        "Three fair six-sided dice are rolled twice. We rolled 14 altogether. Probability that at least one die shows a 5? Reduced fraction only.",
        "A bag holds 4 red, 5 blue and 3 green marbles. Ann draws three marbles at random without replacement. What is the probability that Ann guesses exactly two different colours? Reply as a reduced fraction a/b.",
        "Three fair six-sided dice are rolled. The sum is 10. What is the probability that at least one die shows a 4 on the next roll? Reduced fraction a/b.",
        "Three fair six-sided dice are rolled. Two of them come to 9 altogether. Probability that at least one die shows a 5? Reduced fraction only.",
    ]);
}

#[test]
fn reads_digits_of_numbers_in_free_wording() {
    check(&[
        ("We're assigning extension numbers 2000 to 6999, both ends included. I only want odd ones with four different digits, one of which is a 4. How many are there? Number only, thanks.", "532"),
        ("FOUR DIFFERENT DIGITS. Look at the numbers from 3000 up to and including 9999. Which of them are odd, consist of four different digits and contain a 5? Say how many there are, in digits only.", "854"),
        ("Range 4000-7999, both ends included. Wanted: even numbers, four distinct digits, digit 6 present. How many? Number only.", "546"),
        ("Licence plates carry the numbers 1000 to 6999. A plate is reserved for officials if its number is even, consists of four different digits and contains the digit 8. State how many plates are reserved for officials, using digits only.", "630"),
        ("Tickets 2000 to 7999 are in the draw today! You win a cap if your ticket number is odd, has four different digits and has a 6 in it somewhere. How many tickets win a cap? Just the number, folks.", "588"),
    ]);
}

#[test]
fn free_digits_of_numbers_defer_when_changed() {
    defer(&[
        "Numbers from 1000 to 4999. If a number is odd, it must have four different digits. How many fit? Digits only.",
        "How many whole numbers from 1000 to 4999 are odd, have four different digits, or contain the digit 7? Digits only.",
        "How many odd numbers from 1000 to 4999 have four different digits, with 7 as the last? Digits only.",
        "Write down the odd numbers from 1000 to 4999 with four different digits and a 7. How many digits did you write? Digits only.",
        "How many odd numbers from 1000 to 4999 have four different digits and rarely contain the digit 7? Digits only.",
        "How many odd numbers from 1000 to 4999 have four different digits and contain a 7 next to a 2? Digits only.",
    ]);
}

/// One question for each reader, in plain wording.
const ASKED: &[&str] = &[
    "A curator hangs seven different maps in one row: four sea maps and three star maps. In how many orders can they hang so that no two star maps are next to each other? Digits only.",
    "How many whole numbers from 1 to 500 inclusive are divisible by 6 or 8 but not by 5? Digits only.",
    "The museum has more than 900 but fewer than 1900 coins. Sorted into trays of 8, they leave 1 over; into trays of 11, they leave 9 over; into trays of 13, they leave 2 over. How many coins does the museum have? Digits only.",
    "Find the remainder when 3^64 + 8^64 + 10^64 is divided by 7. Digits only.",
    "A lock has a four-digit code. All four digits are different. The digits add up to 19. The first digit is three times the fourth digit. The second digit is 1 more than the third digit. What is the code? Reply with the four digits only.",
    "The six-digit number 31P9Q6 has two unknown digits, P and Q, which may be equal. The number is divisible by 88. What is the number? Reply with the six digits only.",
    "A bag holds 6 red, 5 navy and 2 cream scarves. Three scarves are drawn at random without replacement. What is the probability that exactly two different colours are drawn? Reply with a reduced fraction a/b.",
    "Three fair six-sided dice are rolled. The sum is 13. What is the probability that at least one die shows a 4? Reply with a reduced fraction a/b.",
    "How many odd numbers from 2000 to 8999 inclusive have four different digits and contain the digit 6? Digits only.",
];

#[test]
fn an_unread_statement_stops_the_answer_wherever_it_stands() {
    #[rustfmt::skip]
    let strays = [
        "Three have already gone.", "The owner kept one.", "Each is worth two.",
        "It has shrunk since.", "The real figure is a little higher.", "Take off one.",
        "Whoever wrote this mixed up the names.", "The digits count for two.",
        "We care for the runner-up.", "Read it backwards.", "Each digit stands for six.",
        "Hello, somebody took a couple away.", "Correction for the last question.",
        "I have forgotten the code, which was altered.",
    ];
    for question in ASKED {
        assert!(super::solve(question).is_some(), "{question}");
        for stray in strays {
            let opened = format!("{stray} {question}");
            assert_eq!(super::solve(&opened), None, "{opened}");
            if let Some((first, rest)) = question.split_once(". ") {
                let inside = format!("{first}. {stray} {rest}");
                assert_eq!(super::solve(&inside), None, "{inside}");
            }
        }
    }
}

#[test]
fn a_greeting_or_heading_changes_nothing() {
    for question in ASKED {
        let plain = super::solve(question);
        for opening in [
            "Hello.",
            "Good morning!",
            "Pub quiz question.",
            "Here is what we know.",
        ] {
            let opened = format!("{opening} {question}");
            assert_eq!(super::solve(&opened), plain, "{opened}");
        }
    }
}
