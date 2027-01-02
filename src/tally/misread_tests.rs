//! Wordings that once got a wrong direct answer: a word the reader did not
//! know stood inside a statement and turned it round, narrowed it or gave it
//! to something else. Each must now be declined, or answered as it reads.
use super::tests::{check, defer};

/// Every wording in turn, set between the same opening and question.
fn between(opening: &str, wordings: &[&str], question: &str) {
    for wording in wordings {
        defer(&[&format!("{opening} {wording} {question}")]);
    }
}

#[test]
fn a_minus_sign_in_a_sum_of_powers_is_kept() {
    // Worked out with whole numbers in a separate script.
    check(&[
        ("If the sum 9^40 - 3^40 + 5^40 is divided by 19, what is left over? Digits only.", "18"),
        ("If the sum 7^35 - 2^35 + 4^35 is divided by 23, what is left over? Digits only.", "9"),
        ("Work out the sum 5^20 - 3^20 - 2^20 and divide it by 13. What is left over? Digits only.", "9"),
    ]);
    // Too large to tell whether the total is negative.
    defer(&[
        "The sum 16^283 - 10^169 is divided by 57. What is the remainder? Digits only.",
        "The sum 12^95 - 7^95 is divided by 31. What is the remainder? Digits only.",
    ]);
}

#[test]
fn a_step_taken_on_the_sum_of_powers_is_not_passed_over() {
    between(
        "",
        &[
            "Take the successor of 3^64 + 8^64 + 10^64.",
            "Take the predecessor of 3^50 + 5^50 + 6^50.",
            "Take the number after 4^30 + 5^30 + 6^30.",
            "Bump 4^41 + 6^41 + 9^41 up a notch.",
            "Add one to 3^50 + 5^50 + 6^50.",
        ],
        "What is the remainder when it is divided by 7? Digits only.",
    );
}

#[test]
fn a_second_divisor_test_does_not_join_the_list_of_the_first() {
    defer(&[
        "Tickets are numbered 1 to 1000. A ticket wins if its number is divisible by at least one of 6, 10 and 15 and by 4. How many tickets win? Digits only.",
        "Rooms are numbered 1 to 800. A room is painted if its number is divisible by at least one of 4, 9 and 12 and by 5. How many rooms are painted? Digits only.",
        "How many whole numbers from 1 to 500 inclusive are divisible by exactly one of 4, 6, 9 and by 5? Digits only.",
        "Lockers are numbered 1 to 700. A locker is blue if its number is divisible by any of 4, 6 and 14 and by 9. How many lockers are blue? Digits only.",
    ]);
}

#[test]
fn a_rule_for_every_digit_or_for_their_order_is_not_holding_a_digit() {
    defer(&[
        "How many whole numbers from 1 to 999 use only the digit 7? Digits only.",
        "Tickets are numbered 100 to 999. A ticket wins if each digit is an 8. How many tickets win? Digits only.",
        "Lots are numbered 10 to 999. A lot is sold if every digit is a 3. How many lots are sold? Digits only.",
        "How many whole numbers from 1 to 999 are written using nothing but the digit 2? Digits only.",
        "How many whole numbers from 1 to 500 are made with the digit 4? Digits only.",
        "Tickets are numbered 1000 to 4999. A ticket wins if its number contains a 7 followed by a 3. How many tickets win? Digits only.",
        "Lots are numbered 100 to 999. A lot is sold if its number contains a 2, then a 5. How many lots are sold? Digits only.",
        "Lots are numbered 100 to 999. A lot is sold if its number contains a 2 next to a 5. How many lots are sold? Digits only.",
        "Lots are numbered 100 to 999. A lot is sold if its number contains a 2 or a 5. How many lots are sold? Digits only.",
    ]);
}

#[test]
fn a_test_for_another_outcome_does_not_narrow_the_count() {
    defer(&[
        "Tickets are numbered 1 to 999. Tickets with a number divisible by 6 win a hat. Tickets with a number divisible by 8 win a cap. How many tickets win a hat? Digits only.",
        "Seats are numbered 1 to 600. Seats with a number divisible by 5 get a cushion and those divisible by 7 get a blanket. How many seats get a cushion? Digits only.",
        "Tickets are numbered 1 to 999. A ticket wins if its number is divisible by 6 or 8. Multiples of 5 also win. How many tickets win? Digits only.",
        "Rooms are numbered 1 to 400. A room is cleaned if its number is divisible by 6. Rooms divisible by 9 are also cleaned. How many rooms are cleaned? Digits only.",
        "Tickets are numbered 1 to 999. A ticket wins if its number is divisible by 6 or 8. A ticket is green if it has a 7 in it. How many tickets win? Digits only.",
        "Tickets are numbered 1 to 999. A ticket wins if its number is divisible by 6 or 8. A winning ticket earns a jackpot if its number is divisible by 5. How many tickets win? Digits only.",
        "Rooms are numbered 1 to 400. A room is cleaned if its number is divisible by 6. Rooms divisible by 9 never get flowers. How many rooms are cleaned? Digits only.",
        "Rooms are numbered 1 to 400. A room is cleaned if its number is divisible by 6. How many rooms have a number divisible by 9? Digits only.",
    ]);
    check(&[(
        "Doors are numbered 1 to 500. A door is red if its number is divisible by 4. It must also be divisible by 5. How many doors are red? Digits only.",
        "25",
    )]);
}

#[test]
fn what_is_left_is_not_counted_from_an_unknown_verb() {
    for verb in [
        "burns",
        "hands Ann",
        "gives Ann",
        "passes on",
        "sells",
        "shreds",
        "mislays",
        "is robbed of",
    ] {
        for ask in [
            "cards remain",
            "cards does Tom have left",
            "cards does he still have",
        ] {
            defer(&[&format!(
                "Cards are numbered 1 to 500. Tom {verb} every card whose number is divisible by 6 or 8. How many {ask}? Digits only."
            )]);
        }
    }
    defer(&[
        "Trees are numbered 1 to 500. A tree is felled if its number is divisible by 6 or 8. How many trees are standing? Digits only.",
        "Lamps are numbered 1 to 300. A lamp is broken if its number is divisible by 6 or 8. How many lamps are working? Digits only.",
        "Coins are numbered 1 to 300. Every coin divisible by 6 or 8 melts. How many coins remain? Digits only.",
    ]);
}

#[test]
fn a_total_that_is_not_stated_as_this_rolls_own_is_not_given() {
    between(
        "Three fair six-sided dice are rolled.",
        &[
            "The sum beats 11.",
            "The sum surpasses 11.",
            "The sum trails 11.",
            "The sum is up to 11.",
            "Tom doubts that the sum is 11.",
            "Tom lies that the sum is 13.",
            "Tom wrongly says that the sum is 13.",
            "Ann needs the sum to be 13.",
            "Ann hopes that the sum is 13.",
            "The target sum is 13.",
            "A sum of 13 wins.",
            "Yesterday the sum was 13.",
            "Last night the sum was 13.",
            "On Monday the sum was 13.",
            "Bob rolls too, and his sum is 13.",
            "Bob's dice add up to 13.",
            "The faces resting on the felt add up to 10.",
            "The faces on the bottom add up to 10.",
            "The faces we cannot see add up to 10.",
            "The downward faces add up to 10.",
        ],
        "What is the probability that at least one die shows a 4? Reply with a reduced fraction a/b.",
    );
    // Counted by hand from the 25 rolls with a sum of 9: 15 show a 2.
    for known in [
        "Ann sees that the sum is 9.",
        "You are told that the sum is 9.",
    ] {
        check(&[(
            &format!("Three fair six-sided dice are rolled. {known} What is the probability that at least one die shows a 2? Reply with a reduced fraction a/b."),
            "3/5",
        )]);
    }
}

#[test]
fn several_dice_rolled_several_times_have_no_one_sum() {
    defer(&[
        "Two fair dice are rolled twice. What is the probability that the sum is 7? Reply as a reduced fraction a/b.",
        "Three fair dice are rolled twice. What is the probability that the sum is 9? Reply as a reduced fraction a/b.",
        "Two fair dice are rolled three times. What is the probability that the total is 7? Reply as a reduced fraction a/b.",
        "A pair of fair dice is rolled twice. What is the probability that the sum is 5? Reply as a reduced fraction a/b.",
    ]);
    check(&[(
        "One fair die is rolled twice. What is the probability that the sum is 7? Reply as a reduced fraction a/b.",
        "1/6",
    )]);
}

#[test]
fn a_clue_that_is_denied_or_about_another_code_is_not_used() {
    between(
        "A lock has a four-digit code. All four digits are different. The digits add up to 19.",
        &[
            "Ann denies that the first digit is three times the fourth digit.",
            "Ann doubts that the first digit is three times the fourth digit.",
            "Ann rules out that the first digit is three times the fourth digit.",
            "It is a myth that the first digit is three times the fourth digit.",
            "Ann wishes the first digit was three times the fourth digit.",
            "The first digit used to be three times the fourth digit.",
            "The old code's first digit is three times its fourth digit.",
            "Bob's first digit is three times his fourth digit.",
            "On the other lock the first digit is three times the fourth digit.",
        ],
        "The second digit is 1 more than the third digit. What is the code? Reply with the four digits only.",
    );
    defer(&[
        "A four-digit code uses four different digits, and its digits add up to 19. The old code's first digit is three times its last digit. Its second digit is 1 more than its third digit. What is the code? Reply with the four digits only.",
    ]);
}

#[test]
fn a_divisor_that_is_denied_does_not_restore_a_number() {
    between(
        "A six-digit number is written 83P1Q6. P and Q are unknown digits.",
        &[
            "Ann denies that the number is divisible by 88.",
            "The old number was divisible by 88.",
            "It is a myth that the number is divisible by 88.",
            "The number ought to be divisible by 88.",
            "The number could be divisible by 88.",
        ],
        "What is the number? Six digits only.",
    );
}

#[test]
fn a_rule_on_a_row_is_not_turned_round() {
    between(
        "Nine different maps hang in one row: four sea maps, three star maps and two road maps.",
        &[
            "It is illegal for the two road maps to hang together.",
            "It would be a crime to have the two road maps together.",
            "The curator opposes hanging the two road maps apart.",
            "The curator objects to the two road maps being together.",
            "The curator vetoes the two road maps hanging together.",
            "The two road maps are too large to hang together.",
            "The two road maps clash when together.",
            "The two road maps used to hang together.",
        ],
        "In how many orders can they hang? Digits only.",
    );
}

#[test]
fn a_fixed_place_or_a_closed_ring_is_not_a_plain_row() {
    between(
        "Nine different maps hang in one row: four sea maps, three star maps and two road maps.",
        &[
            "The two road maps hang together beside the door at the far left.",
            "The two road maps hang together in the middle.",
            "The two road maps hang together next to a lamp.",
            "The two road maps hang together by the door.",
        ],
        "In how many orders can they hang? Digits only.",
    );
    for row in [
        "row that closes on itself",
        "row that forms a loop",
        "row whose ends meet",
    ] {
        defer(&[&format!(
            "Nine different mugs are lined up in one {row}: four tumblers, three goblets and two steins. How many ways can these mugs be arranged if the two steins are next to each other? Answer with the number only."
        )]);
    }
}

#[test]
fn what_the_last_group_lacks_is_not_what_is_left_over() {
    for last in [
        "the last box needs 2 eggs",
        "the last box lacks 2 eggs",
        "the last box has room for 2 more eggs",
        "the last box has 2 empty places",
        "2 boxes are left over",
    ] {
        defer(&[&format!(
            "The farm has more than 300 but fewer than 900 eggs. Packed into boxes of 9, {last}; into boxes of 10, they leave 3 over; into boxes of 7, they leave 4 over. How many eggs does the farm have? Digits only."
        )]);
    }
    check(&[(
        "The farm has more than 300 but fewer than 900 eggs. Packed into boxes of 9, the last box holds only 2 eggs; into boxes of 10, they leave 3 over; into boxes of 7, they leave 4 over. How many eggs does the farm have? Digits only.",
        "893",
    )]);
}

#[test]
fn a_part_that_is_grouped_does_not_count_the_whole() {
    let ask = |who: &str| {
        format!("There are more than 200 but fewer than 500 pupils at a school. {who}, lined up in rows of 6, leave 5 over; in rows of 7 they leave 4 over; in rows of 11 they leave 6 over. How many pupils are at the school? Digits only.")
    };
    for who in [
        "The girls",
        "The boys",
        "The older ones",
        "Those in uniform",
        "The children from the village",
    ] {
        defer(&[&ask(who)]);
    }
    check(&[(&ask("The pupils"), "347")]);
}

#[test]
fn a_draw_that_is_limited_or_not_at_random_has_no_plain_chance() {
    between(
        "A bag holds 6 red, 5 navy and 2 cream scarves.",
        &[
            "Three scarves are drawn from the red and navy ones without replacement.",
            "Three scarves are drawn from the top layer without replacement.",
            "Red scarves are easier to grab. Three scarves are drawn without replacement.",
            "Ann carefully chooses three scarves she likes without replacement.",
            "Ann picks her favourite three scarves without replacement.",
            "Three scarves are drawn at random, with a preference for red, without replacement.",
            "Three scarves are drawn at random with a bias and without replacement.",
            "Three scarves are drawn from the bag by a magnet without replacement.",
        ],
        "What is the probability that exactly two different colours are drawn? Reply with a reduced fraction a/b.",
    );
}

#[test]
fn who_handles_the_things_or_knows_the_facts_is_only_named() {
    // Worked out by listing every order or number in a separate script.
    check(&[
        (
            "A baker lines up seven different loaves on a shelf: three ryes, two brioches and two plaits. The three ryes stand together. In how many orders can they stand? Digits only.",
            "720",
        ),
        (
            "A jeweller sets out six different polished gems on a tray in one row: three opals, two pearls and one ruby. She insists that the three opals sit together with nothing between them. Count the possible left-to-right line-ups. Reply with the count and nothing else.",
            "144",
        ),
        (
            "A tea merchant knows that a chest holds more than 200 but fewer than 500 packets. Put into tins of 6, they leave 5 over; into tins of 7, they leave 4 over; into tins of 11, they leave 6 over. How many packets are in the chest? Digits only.",
            "347",
        ),
        (
            "The bolts in a crate number more than 200 but fewer than 500. Bagged in sixes, 5 are left over; bagged in sevens, 4 are left over; bagged in elevens, 6 are left over. How many bolts are in the crate? Digits only.",
            "347",
        ),
        (
            "I have forgotten the four-digit code of my gym locker but remember this much: no digit occurs twice; adding the four digits gives 19; the first digit is three times the fourth digit; and the second digit is 1 more than the third digit. Which code is it? Reply with the four digits only.",
            "3871",
        ),
    ]);
    defer(&[
        "A baker doubts that seven different loaves stand on a shelf: three ryes, two brioches and two plaits. The three ryes stand together. In how many orders can they stand? Digits only.",
    ]);
}

#[test]
fn faces_that_sum_to_a_number_state_the_total() {
    check(&[(
        "You roll three standard six-sided dice, all of them fair, and are told only that the three faces sum to 9. How likely is it that a 2 appears on one or more of the dice? Reply with a reduced fraction a/b.",
        "3/5",
    )]);
}

#[test]
fn every_entry_of_a_list_of_conditions_narrows_the_count() {
    check(&[(
        "Take the integers 100, 101, and so on up to 999. How many of them satisfy both of these conditions: the number is divisible by 6; the number is divisible by 8? Digits only.",
        "37",
    )]);
    defer(&[
        "Take the integers from 100 to 999. How many of them satisfy one of these conditions: the number is divisible by 6; the number is divisible by 8? Digits only.",
        "Take the integers from 100 to 999. How many of them do not satisfy both of these conditions: the number is divisible by 6; the number is divisible by 8? Digits only.",
    ]);
}

#[test]
fn a_total_is_not_one_more_kind_when_the_things_are_named_once() {
    let ask = "I grab three at random, all at once. What's the probability that I get exactly two different types? Simplified fraction only, like 3/8.";
    // Worked out by listing every draw in a separate script.
    for setup in [
        "There are 15 chocolates in a box: 6 milk, 4 caramel and 5 truffle.",
        "A box has 6 milk, 4 caramel and 5 truffle chocolates.",
        "There are 15 chocolates in a box, 6 milk, 4 caramel and 5 truffle.",
    ] {
        check(&[(&format!("{setup} {ask}"), "43/65")]);
    }
    check(&[(
        &format!("There are 12 pens in a tin: 5 red and 7 blue. {ask}"),
        "35/44",
    )]);
    between(
        "",
        &[
            "There are 20 chocolates in a box: 6 milk, 4 caramel and 5 truffle.",
            "There are 20 chocolates in a box, 6 milk, 4 caramel and 5 truffle.",
            "There are 15 mixed chocolates in a box, 6 milk, 4 caramel and 5 truffle.",
            "There are 20 mixed chocolates in a box, 6 milk, 4 caramel and 5 truffle.",
            "There are 15 chocolates in a box: 6 milk and 4 caramel.",
        ],
        ask,
    );
}
