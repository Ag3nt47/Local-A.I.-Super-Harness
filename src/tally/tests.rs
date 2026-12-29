use super::solve;

// Expected values were worked out apart from the solver, by listing every
// case in a separate script or by hand.
fn check(cases: &[(&str, &str)]) {
    for &(request, result) in cases {
        assert_eq!(solve(request).as_deref(), Some(result), "{request}");
        // An extra sentence nobody recognises must stop the answer.
        let longer = format!("{request} Explain how this changes on a leap day.");
        assert_eq!(solve(&longer), None, "{longer}");
    }
}

fn defer(cases: &[&str]) {
    for request in cases {
        assert_eq!(solve(request), None, "{request}");
    }
}

#[test]
fn defers_on_unrelated_text() {
    defer(&[
        "What is the capital of France?",
        "How many legs does a spider have?",
        "The probability of rain is high. Should I take an umbrella?",
        "",
    ]);
}

#[test]
fn counts_numbers_in_a_range() {
    check(&[
        ("How many integers between 1 and 500 inclusive are multiples of 4 or 6 but not multiples of 8? Just the number.", "105"),
        ("How many of the whole numbers from 200 to 899 inclusive are odd, have three different digits and do not contain the digit 7? Respond with only the number.", "154"),
        ("How many four-digit whole numbers are odd, have all different digits, and contain the digit 0? Reply with just the number.", "560"),
        ("How many positive integers up to 300 are divisible by neither 4 nor 9?", "200"),
        ("How many whole numbers from 1 to 2000 inclusive are divisible by exactly one of 4, 6 and 9 and are not divisible by 5? Digits only.", "445"),
        ("How many whole numbers from 100 to 999 inclusive leave a remainder of 2 when divided by 7 and end in 3 or 8?", "25"),
        ("How many five-digit integers are palindromes and have a digit sum of 23? Give the count alone.", "41"),
        ("How many positive integers less than 1000 are even, have a digit sum that is odd, and contain at least one 4? Answer with a single number.", "90"),
        ("Among the whole numbers from 50 to 750 inclusive, how many are divisible by 4 or 9 but not by 6?", "156"),
        ("How many odd whole numbers from 2000 to 5999 inclusive have four different digits and contain at least one 3?", "546"),
    ]);
}

#[test]
fn range_counts_defer_when_unclear() {
    defer(&[
        // A choice between two different kinds of condition.
        "How many whole numbers from 1 to 1000 inclusive are divisible by 7 or contain the digit 7?",
        // Both ends are multiples of 5 and "between" does not say if they count.
        "How many integers between 10 and 50 are divisible by 5?",
        "How many whole numbers from 1 to 1000 inclusive are divisible by 6 and have a prime number of divisors?",
        "How many whole numbers from 1 to 1000 inclusive are divisible by 6? What if the range ended at 2000 instead?",
        "How many whole numbers from 1 to 1000 inclusive are divisible by 6? Reply with the answer in words.",
        // Shorter numbers cannot have four different digits; the reading is open.
        "How many whole numbers from 1 to 9999 inclusive have four different digits?",
        "How many whole numbers from 1 to 100 inclusive are not divisible by 4 and 6?",
        "How many whole numbers from 1 to 100 inclusive contain the digit 3 but not by 6?",
        "How many whole numbers from 1000 to 9999 inclusive have digits in increasing order?",
        "How many whole numbers less than 100 are divisible by 5?",
        "How many whole numbers from 1 to 900000000 inclusive are even?",
    ]);
}

#[test]
fn finds_a_count_from_its_remainders() {
    check(&[
        ("A crate contains over 500 but under 900 bolts. Packed in nines, 4 bolts remain; packed in elevens, 6 remain; packed in sevens, 1 remains. How many bolts does the crate contain? Number only.", "589"),
        ("There are more than 300 but fewer than 700 coins in a chest. When the coins are stacked in piles of 8, 5 are left over. When they are stacked in piles of 9, 2 are left over. When they are stacked in piles of 5, none are left over. How many coins are in the chest? Give digits only.", "605"),
        ("A number is between 100 and 200. It leaves a remainder of 2 when divided by 5, 3 when divided by 7 and 1 when divided by 4. What is the number?", "157"),
        ("Between 2000 and 4000 tiles were delivered. Laying them in rows of 16 leaves 7 over. Laying them in rows of 15 leaves 11 over. Laying them in rows of 7 leaves 2 over. How many tiles were delivered? Give only the number.", "2711"),
        ("The number of pegs in a tub is more than 200 but less than 500. If the pegs are put into bags of 6, 5 are left over; in bags of 7, 4 are left over; in bags of 11, 6 are left over. How many pegs are in the tub?", "347"),
    ]);
}

#[test]
fn remainder_puzzles_defer_when_unclear() {
    defer(&[
        // Two counts fit: 47 and 59.
        "A tray holds at least 40 and at most 60 buns. Counted in sixes, 5 buns are left over; counted in fours, 3 are left over. How many buns are in the tray?",
        // Nothing fits: odd and even at once.
        "A tray holds more than 40 but fewer than 60 buns. Counted in fours, 1 bun is left over; counted in twos, none are left over. How many buns are in the tray?",
        "A crate contains over 500 but under 900 bolts. Packed in nines, 4 bolts remain; packed in elevens, 6 remain; packed in sevens, 1 remains. If 5 more bolts were added, how many bolts would the crate contain?",
        "A crate contains over 500 but under 900 bolts. Packed in nines, 4 bolts remain; packed in elevens, 6 remain; packed in sevens, 1 remains. The number of bolts is a perfect square. How many bolts does the crate contain?",
        // 589 is an end of the range and "between" leaves it open.
        "Between 589 and 900 bolts were delivered. Packing them in boxes of 9 leaves 4 over. Packing them in boxes of 11 leaves 6 over. Packing them in boxes of 7 leaves 1 over. How many bolts were delivered?",
        // More left over than fit in a group.
        "A crate contains over 500 but under 900 bolts. Packed in nines, 12 bolts remain; packed in elevens, 6 remain. How many bolts does the crate contain?",
        "A crate contains over 500 but under 900 bolts. Packed in nines, 4 bolts remain; packed in elevens, 6 remain; packed in sevens, 1 remains. How many bolts does the crate contain? Reply as a reduced fraction a/b.",
        "A crate contains over 500 but under 900 bolts. Packed in nines, 4 bolts remain; packed in elevens, 6 remain; packed in sevens, 1 remains. How many nuts does the crate contain?",
    ]);
}

#[test]
fn reduces_sums_of_powers() {
    check(&[
        ("What is the remainder when 4^50 + 6^75 * 3^2 is divided by 17? Digits only.", "10"),
        ("What remainder do you get when 3^200 + 4^300 is divided by 7? Here ^ denotes exponentiation.", "3"),
        ("What remainder is left when 2^64 + 5^33 + 7^21 + 10^10 is divided by 19? Reply with digits only.", "15"),
        ("Find the remainder when 5^6 - 3^4 is divided by 11.", "1"),
        ("What is 9**9 * 8**8 mod 1000? Give just the number.", "624"),
        ("Find the last digit of 7^777 + 2^50.", "1"),
        ("Find the remainder when 7^2025 + 11^2025 is divided by 9. Reply with digits only.", "0"),
        ("What is (6^40 + 7^41) mod 23? Give just the number.", "14"),
        ("What is the remainder of 3^77 + 4^88 when divided by 15?", "4"),
    ]);
}

#[test]
fn power_remainders_defer_when_unclear() {
    defer(&[
        // A tower of powers has two readings.
        "What is the remainder when 2^3^4 is divided by 7?",
        // The total is negative.
        "What is the remainder when 2^5 - 3^5 is divided by 7?",
        // Too large to tell whether the total is negative.
        "What is the remainder when 2^500 - 3^300 is divided by 7?",
        "What is the remainder when 2^100 + x^2 is divided by 13?",
        "What is the remainder when 2^100 + 3^100 is divided by 13? What if the divisor were 17 instead?",
        "What is the remainder when 2^100 + 3^100 is divided by 13? Reply as a reduced fraction a/b.",
        "What is the remainder when 2^100 + 3^100 is divided by 13? Here ^ means bitwise exclusive or.",
        "What is the remainder when 2^100 + 3^100 is divided by 0?",
    ]);
}

#[test]
fn finds_a_code_from_its_digits() {
    check(&[
        ("A five-digit safe code has five different digits. The sum of its digits is 20. Its first digit is twice its second digit. Its last digit is 3 less than its fourth digit. Its third digit is 0. The code is even. What is the safe code? Reply with the five digits only.", "63074"),
        ("A three-digit PIN has digits that add up to 16. Its middle digit is half its first digit, and its last digit is one more than its first digit. What is the PIN? Give just the three digits.", "637"),
        ("A safe has a four-digit code. All four digits are different. The sum of the digits is 10. The first digit is 4 and the last digit is 3. The second digit is greater than the third. What is the code?", "4213"),
        ("I am thinking of a three-digit number. Its digits add up to 12. Its first digit is twice its last digit. The middle digit is 3. What is the number?", "633"),
        // A code may start with zero.
        ("A three-digit locker combination has no repeated digit. The sum of its digits is 6. It is odd. Its first digit is zero. Its second digit is less than its third digit. What is the combination? Reply with the three digits only.", "015"),
        ("A gate code uses the digits 1, 3, 5, 7 and 8 exactly once each. The 8 comes somewhere before the 1. Its second digit is 4 more than its first digit. The 5 comes immediately after the 1. What is the gate code?", "37815"),
        ("A four-digit number is a palindrome, is divisible by 9 and its first digit is 2. What is the number? Digits only.", "2772"),
        ("The digits of a three-digit PIN are all different and add up to 9. Its first digit is 4 more than its last digit. Its middle digit is three times its last digit. What is the PIN?", "531"),
        ("A gate code has five digits, all different, and they add up to 25. The first digit is twice the last digit, and the second digit is 3 less than the third. The fourth digit is 9. The first digit is less than the second. What is the code? Reply with only the five digits.", "25891"),
    ]);
}

#[test]
fn code_puzzles_defer_when_unclear() {
    defer(&[
        // Ten palindromes start with 2.
        "A four-digit number is a palindrome. Its first digit is 2. What is the number?",
        // Four digits cannot add up to 40.
        "A four-digit vault code uses four different digits, and its digits add up to 40. Its second digit is twice its third digit. What is the code?",
        "A three-digit PIN has digits that add up to 16. Its middle digit is half its first digit, and its last digit is one more than its first digit. What would the PIN be if its digits were reversed?",
        "A three-digit PIN has digits that add up to 16. Its middle digit is half its first digit, and its last digit is one more than its first digit. Its digits are all lucky. What is the PIN?",
        "A three-digit PIN has digits that add up to 16. Its middle digit is half its first digit, and its last digit is one more than its first digit. What is the PIN? Give just the five digits.",
        // The same puzzle about a number: 051 and 015 are not three-digit numbers.
        "A three-digit number has no repeated digit. The sum of its digits is 6. It is odd. Its first digit is zero. What is the number?",
        "A three-digit PIN has digits that add up to 16. Its middle digit is half its first digit, and its last digit is one more than its first digit. What is the passcode?",
    ]);
}

#[test]
fn fills_in_letters_that_stand_for_digits() {
    check(&[
        ("In the five-digit number 7A4B2, A and B each represent a digit. The number is divisible by 88. What is the number? Reply with the five digits only.", "76472"),
        ("The five-digit number 4X27Y is divisible by 72, where X and Y are digits. What is X + Y?", "5"),
        // Only one of the two ways to fill it uses three different digits.
        ("In the seven-digit number 2P46Q8R, the letters P, Q and R each stand for a different digit. The number is divisible by 792. What is the number?", "2546280"),
        ("In the four-digit number 3K52, the letter K stands for a digit. The number leaves a remainder of 4 when divided by 9. What digit does K stand for? Reply with digits only.", "3"),
        ("In the number 8P3Q2, P and Q are digits. The number is a multiple of 132. Find the number.", "81312"),
    ]);
}

#[test]
fn letter_puzzles_defer_when_unclear() {
    defer(&[
        // A + B can be 1 or 10.
        "In the seven-digit number 31A52B6, the letters A and B stand for different digits. The number is divisible by 72. What is A + B? Reply with digits only.",
        // Two ways to fill it when the digits may repeat.
        "In the seven-digit number 2P46Q8R, the letters P, Q and R each stand for a single digit. The number is divisible by 792. What is the number?",
        "In the six-digit number 8M17N6, the letters M and K each stand for a single digit. The number is divisible by 36. What is the number?",
        "In the five-digit number 7A4B2, A and B each represent a digit. The number is divisible by 88. What is A - B?",
        "In the six-digit number 7A4B2, A and B each represent a digit. The number is divisible by 88. What is the number?",
        "In the five-digit number 7A4B2, A and B each represent a digit. The number is a perfect power. What is the number?",
        "In the five-digit number 7A4B2, A and B each represent a digit. The number is divisible by 88. Suppose B were 9 instead. What is the number?",
        "In the five-digit number 7A4B2, A and B each represent a digit. The number is divisible by 88. What is the number? Reply with the six digits only.",
    ]);
}

#[test]
fn chance_of_a_draw() {
    check(&[
        ("A box contains 3 white, 4 black and 2 grey buttons. Two buttons are taken out together at random. What is the probability that they are of different colours? Reply as a reduced fraction a/b.", "13/18"),
        ("A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. Given that at least one is yellow, what is the probability that exactly two are red? Reply as a reduced fraction a/b.", "15/23"),
        ("A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random with replacement. What is the probability that two are red and one is yellow? Reply as a reduced fraction a/b.", "225/512"),
        ("An urn holds 6 white, 2 black and 4 red balls. Four balls are drawn at random without replacement. What is the probability that all three colours appear among the four balls drawn? Reply as a reduced fraction a/b.", "24/55"),
        ("A drawer contains 5 black socks, 4 white socks and 3 grey socks. Two socks are taken at random without replacement. What is the probability that both socks are the same colour? Give a reduced fraction a/b.", "19/66"),
        ("A tin holds 3 gold, 2 silver, 4 bronze and 1 copper tokens. Three tokens are drawn at random without replacement. What is the probability that exactly two different colours appear among the three tokens drawn? Write only a fraction in lowest terms as a/b.", "13/24"),
        ("A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked one after another without replacement. What is the probability that the first is red and the last is yellow? Reply as a reduced fraction a/b.", "15/56"),
        ("There are 2 pink, 7 white and 3 lilac beads in a pouch. Two beads are drawn at random without replacement. What is the probability that no white bead is drawn, given that they are of different colours? Reply only with a reduced fraction in the form a/b.", "6/41"),
        ("From a tin containing 2 gold, 3 silver and 5 bronze medals, four medals are taken at random without replacement. What is the probability that exactly two of the three colours appear? Reply as a reduced fraction a/b.", "10/21"),
    ]);
}

#[test]
fn draws_defer_when_unclear() {
    defer(&[
        // Nothing says whether a sweet goes back in the jar.
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random. What is the probability that two are red and one is yellow? Reply as a reduced fraction a/b.",
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. What is the probability that exactly two are red? Reply as a percentage.",
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. What is the probability that exactly two are red?",
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. What is the probability that exactly two are purple? Reply as a reduced fraction a/b.",
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. If a fourth sweet were picked, what is the probability that it is red? Reply as a reduced fraction a/b.",
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. What is the probability that the second sweet is sweeter than the first? Reply as a reduced fraction a/b.",
        // More sweets drawn than the jar holds.
        "A jar has 2 red sweets and 1 yellow sweets. Four sweets are picked at random without replacement. What is the probability that exactly two are red? Reply as a reduced fraction a/b.",
        // "Two are red" alone could mean at least two.
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. What is the probability that two are red? Reply as a reduced fraction a/b.",
        // Drawn in one go, so there is no first sweet.
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked together at random. What is the probability that the first is red? Reply as a reduced fraction a/b.",
        // A certain event: the question was probably meant differently.
        "A jar has 5 red sweets and 3 yellow sweets. Three sweets are picked at random without replacement. What is the probability that at most three are red? Reply as a reduced fraction a/b.",
    ]);
}

#[test]
fn chance_with_dice() {
    check(&[
        ("Four fair six-sided dice are rolled. Given that the four numbers shown add up to 9, what is the probability that exactly one of the dice shows a 1? Reply only with a reduced fraction in the form a/b.", "3/7"),
        ("Two fair six-sided dice are thrown. Given that the sum of the two numbers is at least 9, what is the probability that both dice show the same number? Reply as a reduced fraction a/b.", "1/5"),
        ("A fair six-sided die is rolled three times. What is the probability that all three numbers are different? Reply as a reduced fraction a/b.", "5/9"),
        ("Four fair eight-sided dice are rolled. Given that no die shows a number greater than 4, what is the probability that the product of the numbers shown is odd? Give a fraction in lowest terms.", "1/16"),
        ("Two fair dice are rolled. What is the probability that the sum is at least 10, given that the first die shows an even number? Reply as a reduced fraction a/b.", "2/9"),
        ("Three standard dice are tossed. Given that the three dice show different numbers, what is the probability that the largest number shown is 5? Reply as a reduced fraction a/b.", "3/10"),
        ("Two fair ten-sided dice are rolled. What is the probability that the total is a multiple of 3? Reply as a reduced fraction a/b.", "33/100"),
        ("Two fair six-sided dice are thrown and the numbers shown total 8. What is the probability that at least one of the dice shows a 3? Reply as a reduced fraction a/b.", "2/5"),
    ]);
}

#[test]
fn dice_defer_when_unclear() {
    defer(&[
        // Nothing says the dice are fair.
        "Two dice are rolled. What is the probability that the sum is 8? Reply as a reduced fraction a/b.",
        "Two fair dice are rolled. What is the probability that the sum is 8?",
        "Two fair dice are rolled. What is the probability that the sum is 8? Reply as a decimal.",
        // A six-sided die has no 7.
        "Two fair dice are rolled. What is the probability that at least one die shows a 7? Reply as a reduced fraction a/b.",
        "Two fair dice are rolled. What is the expected value of the sum? Reply as a reduced fraction a/b.",
        "Two fair dice are rolled. If a third die were rolled as well, what is the probability that the sum is 8? Reply as a reduced fraction a/b.",
        "Two fair dice are rolled. What is the probability that the sum is a lucky number? Reply as a reduced fraction a/b.",
        // The condition can never hold.
        "Two fair dice are rolled. Given that the sum is 13, what is the probability that both dice show the same number? Reply as a reduced fraction a/b.",
        // "Exactly two the same" is open to more than one reading with four dice.
        "Four fair dice are rolled. What is the probability that exactly two dice show the same number? Reply as a reduced fraction a/b.",
    ]);
}

#[test]
fn arrangements_in_a_row() {
    check(&[
        ("Nine different mugs are lined up in one row on a rack: four tumblers, three goblets and two steins. How many ways can these mugs be arranged if the two steins are next to each other and the three goblets are not all together? Answer with the number only.", "72000"),
        ("Six distinct mugs sit in a line: four tumblers and two steins. In how many ways can the six mugs be arranged so that the steins are apart?", "480"),
        ("A shelf holds six different folders: two ledgers, two diaries and two manuals. How many arrangements of the six folders are there in which a ledger stands at each end and the two diaries are not next to each other? Digits only.", "24"),
        ("Three different novels, two different atlases and one dictionary are to be arranged in a row on a shelf. In how many ways can the six books be arranged so that the dictionary is at the left end and no two novels are side by side?", "12"),
        ("Eight different mugs are lined up in a row: three tumblers, three goblets and two steins. In how many ways can the mugs be arranged if the goblets must all be together and no tumbler is next to a stein?", "144"),
        ("Seven different tiles are placed in a row: two circles, two squares, two stars and one moon. In how many different orders can the seven tiles be arranged so that the moon is at the left end, the two circles are side by side and no square is next to a star? Give just the number.", "16"),
        ("Six distinct flags hang in a line: three pennants and three banners. In how many orders can the flags be arranged so that no two pennants are next to each other?", "144"),
        ("Eight different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many ways can the eight pots be arranged so that no orchid is at either end and the two orchids are together?", "7200"),
        ("There are eight different mugs on a rack: three tumblers, three goblets and two steins. In how many ways can they be arranged in a row so that the goblets form a single block and the two steins are separated?", "2880"),
    ]);
}

#[test]
fn arrangements_defer_when_unclear() {
    defer(&[
        "Eight different pots stand in a circle on a table: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that the three ferns stand together?",
        // For three, "not next to one another" has two readings.
        "Eight different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that the three ferns are not next to one another?",
        "Eight identical pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that the three ferns stand together?",
        "Eight different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that the two tulips are together?",
        "Eight different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that the three ferns stand together? What if the orchids were removed?",
        "Eight different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that the ferns are in order of height?",
        // The kinds add up to eight, not seven.
        "Seven different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the seven pots be arranged so that the three ferns stand together?",
        // The stated size of a kind is wrong.
        "Eight different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that the two ferns stand together?",
        // No arrangement has a fern at both ends and all ferns in one block.
        "Eight different pots stand in a single row on a ledge: three ferns, three palms and two orchids. In how many different orders can the eight pots be arranged so that a fern is at each end and the three ferns stand together?",
    ]);
}
