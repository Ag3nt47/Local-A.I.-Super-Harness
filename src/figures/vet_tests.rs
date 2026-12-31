//! Stories one turn of phrase away from one that is answered. Each story is
//! first shown to be answered as it stands, so that a test cannot pass
//! because the story is not read at all.
use super::super::solve;

/// A story, its answer, and changes of wording that must stop the answer.
fn stops(story: &str, answer: &str, changes: &[(&str, &str)]) {
    assert_eq!(solve(story).as_deref(), Some(answer), "{story}");
    for (from, to) in changes {
        assert!(story.contains(from), "{from:?} is not in {story:?}");
        let text = story.replacen(from, to, 1);
        assert_eq!(solve(&text), None, "{text}");
    }
}

const COAT: &str = "A shop sets the list price of a coat 50% above what the shop paid for it. In a sale the list price is cut by 20%. Finally 5% tax is added. The buyer pays $252 in total. How many dollars did the shop pay for the coat? Reply with digits only.";
const RUG: &str = "A dealer buys a rug and adds 25% to the cost to get the tag price. In a clearance the tag price is reduced by 10%. A member gets a further 20% off the clearance price, and then tax at 10% is added to the member's price. The member pays $198 in total. How much did the dealer pay for the rug? Reply with the number only.";
const VAT: &str = "A vat holds 40 litres of a drink that is 15% syrup by volume, the rest water. Then 10 litres are drawn off and replaced with 10 litres of water. What percentage of the vat's contents is syrup now? Reply with the number only.";
const TANK: &str = "A tank contains 60 litres of cordial that is 20% juice, the rest water. First 15 litres are removed and replaced by 15 litres of a cordial that is 40% juice, and the tank is stirred. Then 12 litres are removed and replaced by 12 litres of water. What percentage of the tank's contents is juice now? Reply with the number only.";
const VAN: &str = "A van drives 200 km at a steady 50 km/h. It burns 10 litres of diesel per 100 km, and diesel costs 1.50 crowns per litre. The driver is paid 18 crowns for each hour of driving. What do the fuel and the driver cost together, in crowns? Reply with the number only.";
const LORRY: &str = "A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. Taking 1 mile as exactly 1.6 km, how many litres of petrol does the lorry use on this trip? Reply with digits only.";
const HALVED: &str = "A sequence begins 4, 2. Every later term is made from the two terms immediately before it: add those two terms; if the sum is even, the new term is half the sum, and if the sum is odd, the new term is the sum plus 1. What is the 8th term? Reply with digits only.";
const PAIRED: &str = "A sequence starts with 5 and 8. To get each later term, add the last two terms: an even sum is halved, while an odd sum has 3 added to it. What is the 6th term? Answer with digits only.";
const FAIR: &str = "A fair sold 120 tickets of three kinds: adult at $9, youth at $5 and senior at $6. The takings came to $860. The number of youth tickets was twice the number of senior tickets. How many tickets of each kind were sold? Reply with only a JSON object with the keys \"adult\", \"youth\" and \"senior\" and whole-number values.";
const CART: &str = "A handcart carries exactly 30 sacks. Each sack weighs 4 kg, 7 kg or 11 kg, and there is at least one sack of each weight. Together the sacks weigh exactly 200 kg. There are more 11 kg sacks than 7 kg sacks. How many 4 kg sacks are on the cart? Answer with digits only.";
const LIFT: &str = "A lift is loaded with 24 crates. Each crate weighs 3 kg, 8 kg or 12 kg, and all three weights are present. The crates weigh 162 kg altogether. There are more 8 kg crates than 12 kg crates. How many 3 kg crates are there? Digits only.";

#[test]
fn a_change_to_a_percentage_is_not_a_change_by_it() {
    stops(
        COAT,
        "200",
        &[
            (
                "the list price is cut by 20%",
                "the price is reduced to 80% of the list price",
            ),
            ("is cut by 20%", "falls to 80%"),
            ("is cut by 20%", "is cut, leaving 80% of it"),
            ("is cut by 20%", "is lowered to just 80%"),
            ("is cut by 20%", "drops and stands at 80%"),
        ],
    );
    stops(
        RUG,
        "200",
        &[
            ("is reduced by 10%", "is reduced to 90% of what it was"),
            ("is reduced by 10%", "is brought down to 90 percent"),
            ("a further 20% off", "the rug for 80% of"),
        ],
    );
}

#[test]
fn a_percentage_of_another_price_is_not_one_of_the_latest() {
    stops(
        COAT,
        "200",
        &[
            (
                "50% above what the shop paid for it",
                "with a markup of 50% of the list price over what the shop paid for it",
            ),
            (
                "50% above what the shop paid for it",
                "with a 50% margin on the selling price over what it paid for it",
            ),
            ("tax is added", "tax is added to what the shop paid"),
            ("tax is added", "tax is added on the original cost"),
            ("tax is added", "tax on the list price is added"),
        ],
    );
    stops(
        RUG,
        "200",
        &[
            (
                "tax at 10% is added",
                "tax at 10% of the clearance price is added",
            ),
            ("off the clearance price", "off what the rug was tagged at"),
            ("off the clearance price", "off the first price"),
            ("off the clearance price", "off the tag"),
            ("off the clearance price", "off the tag price"),
            ("off the clearance price", "off what the dealer pays"),
        ],
    );
}

#[test]
fn a_cut_of_the_markup_or_the_tax_is_not_one_of_the_price() {
    stops(
        COAT,
        "200",
        &[
            (
                "the list price is cut by 20%",
                "the shop cuts its markup by 20%",
            ),
            ("the list price is cut by 20%", "the markup is cut by 20%"),
            (
                "the list price is cut by 20%",
                "the shop trims its margin by 20%",
            ),
            ("the list price is cut by 20%", "the tax is cut by 20%"),
        ],
    );
    stops(
        RUG,
        "200",
        &[(
            "the tag price is reduced by 10%",
            "the dealer reduces the mark-up by 10%",
        )],
    );
}

#[test]
fn a_sum_that_is_not_the_price_of_one_article_gives_no_cost() {
    stops(
        COAT,
        "200",
        &[
            (
                "The buyer pays $252 in total",
                "The buyer saves $252 in total",
            ),
            (
                "The buyer pays $252 in total",
                "The shop makes $252 in total",
            ),
            ("The buyer pays $252 in total", "The discount comes to $252"),
            ("The buyer pays $252 in total", "The tax comes to $252"),
            ("$252 in total", "$252 for a pair of coats"),
            ("$252 in total", "$252 for both coats"),
            ("$252 in total", "$252 for the coats"),
        ],
    );
    stops(
        RUG,
        "200",
        &[
            ("The member pays $198", "The member gets a discount of $198"),
            ("$198 in total", "$198 for a set of rugs"),
        ],
    );
}

#[test]
fn a_fact_about_something_else_is_not_applied() {
    stops(
        COAT,
        "200",
        &[
            (
                "In a sale the list price",
                "In a sale the list price of a hat",
            ),
            (
                "In a sale the list price",
                "In a rival store the list price",
            ),
            (
                "The buyer pays $252 in total",
                "The buyer pays $252 for a hat",
            ),
        ],
    );
    stops(
        VAN,
        "102",
        &[
            ("It burns", "A lorry burns"),
            ("It burns", "A bus burns"),
            ("diesel costs", "petrol costs"),
            ("The driver is paid", "The guard is paid"),
        ],
    );
    stops(
        LORRY,
        "96",
        &[("It uses", "A van uses"), ("and petrol", "and diesel")],
    );
}

const MILL: &str = "A bakery's stocks of flour, sugar and butter are in the ratio 3 : 3 : 1 by weight. After 2 kg of flour have been delivered, 6 kg of sugar have been delivered and 6 kg of butter have been delivered, the stocks of flour, sugar and butter are in the ratio 7 : 9 : 5. How many kilograms of these three ingredients did the bakery have altogether at the start? Reply with the number only.";

#[test]
fn a_price_or_an_amount_that_belongs_elsewhere_is_not_used() {
    stops(
        COAT,
        "200",
        &[
            (
                "above what the shop paid for it",
                "above what a rival paid for it",
            ),
            ("is cut by 20%", "is cut by 20% for members"),
            ("tax is added", "tax is added to the discount"),
            ("the list price is cut", "the cost is cut"),
        ],
    );
    stops(MILL, "28", &[("2 kg of flour", "2 kg of flour a day")]);
    stops(
        CART,
        "18",
        &[("than 7 kg sacks", "than there were 7 kg sacks yesterday")],
    );
}

#[test]
fn a_change_made_on_several_days_is_not_made_once() {
    stops(
        COAT,
        "200",
        &[
            ("is cut by 20%", "is cut by 20% on Monday and on Tuesday"),
            ("is cut by 20%", "is cut by 20% on Friday and Saturday"),
            ("is cut by 20%", "is cut by 20% every day"),
            ("is cut by 20%", "is twice cut by 20%"),
        ],
    );
    stops(
        VAT,
        "11.25",
        &[
            ("Then 10", "On each of Monday and Tuesday 10"),
            ("Then 10", "On Monday and on Tuesday 10"),
            ("Then 10", "On both days 10"),
            ("Then 10", "Every hour 10"),
            ("10 litres of water", "10 litres of water, twice over"),
        ],
    );
}

#[test]
fn a_draw_and_a_refill_told_another_way_are_not_taken_for_a_swap() {
    stops(
        VAT,
        "11.25",
        &[
            (
                "drawn off and replaced with 10 litres of water",
                "drawn off once 10 litres of water have been stirred in",
            ),
            (
                "drawn off and replaced with 10 litres of water",
                "drawn off after 10 litres of water have been added",
            ),
            (
                "drawn off",
                "drawn off through a filter that holds back the syrup",
            ),
            ("are drawn off", "boil off"),
            ("are drawn off", "of water are drawn off"),
            ("are drawn off", "of the syrup are drawn off"),
            (
                "replaced with 10 litres of water",
                "added to 10 litres of water in a jug",
            ),
            (
                "replaced with 10 litres of water",
                "poured into 10 litres of water",
            ),
        ],
    );
    stops(
        TANK,
        "20",
        &[
            (
                "Then 12 litres are removed and replaced by 12 litres of water",
                "Then 12 litres are removed once 12 litres of water have been mixed in",
            ),
            (
                "12 litres are removed and replaced by",
                "12 litres are removed and mixed with",
            ),
            ("12 litres are removed", "12 litres evaporate"),
        ],
    );
}

#[test]
fn what_a_vessel_can_hold_is_not_what_it_holds() {
    stops(
        VAT,
        "11.25",
        &[
            (
                "A vat holds 40 litres of a drink",
                "A 40 litre vat is partly full of a drink",
            ),
            (
                "A vat holds 40 litres of a drink",
                "A 40-litre vat is half full of a drink",
            ),
            ("A vat holds", "A vat can hold"),
            ("A vat holds", "A vat has room for"),
            (
                "A vat holds 40 litres of",
                "A vat with a capacity of 40 litres contains",
            ),
        ],
    );
}

#[test]
fn a_question_about_part_of_a_trip_gets_no_total() {
    let asked = "What do the fuel and the driver cost together, in crowns?";
    stops(
        VAN,
        "102",
        &[
            (
                asked,
                "How many litres of diesel does the van burn in an hour?",
            ),
            (
                asked,
                "How many litres of diesel does the van burn per hour?",
            ),
            (
                asked,
                "How many hours does the van take to burn a litre of diesel?",
            ),
            (asked, "How many hours does the van take to drive a mile?"),
            (asked, "How many hours does the van take to go halfway?"),
            (
                asked,
                "What do the fuel and the driver cost per km, in crowns?",
            ),
            (
                asked,
                "What do the fuel and the driver cost for an hour, in crowns?",
            ),
        ],
    );
    stops(
        LORRY,
        "96",
        &[
            ("on this trip", "in an hour"),
            ("on this trip", "in the first hour"),
            ("on this trip", "for each mile"),
        ],
    );
}

#[test]
fn a_qualified_rate_is_not_a_plain_one() {
    stops(
        VAN,
        "102",
        &[
            ("per 100 km", "per 100 km and as much for the trailer"),
            ("per 100 km", "per 100 km, and as much again when loaded"),
            (
                "each hour of driving",
                "each hour of driving past the first",
            ),
            (
                "each hour of driving",
                "each hour of driving after the first",
            ),
            ("each hour of driving", "each hour after the opening hour"),
            (
                "each hour of driving",
                "each hour of driving, counted from an hour ahead of departure",
            ),
            ("each hour of driving", "each hour of driving at night"),
            ("each hour of driving", "every hour but one"),
        ],
    );
    stops(
        LORRY,
        "96",
        &[
            ("per 100 km", "per 100 km with half as much for the trailer"),
            (
                "per hour of driving",
                "per hour of driving beyond the first",
            ),
        ],
    );
}

#[test]
fn a_step_before_the_test_is_not_one_of_its_branches() {
    let rule = "add those two terms; if the sum is even, the new term is half the sum, and if the sum is odd, the new term is the sum plus 1";
    stops(
        HALVED,
        "18",
        &[
            (rule, "add 2 to their sum; if the result is even, the new term is half the result, and if it is odd, the new term is the result"),
            (rule, "add those two terms, plus 3; if the total is even, the new term is half the total, and if it is odd, the new term is the total"),
            (rule, "take 1 more than their sum; if the result is even, the new term is half the result, and otherwise the new term is the result"),
            (rule, "double their sum and add 3; if the result is even, the new term is half the result, and if it is odd, the new term is the result"),
        ],
    );
    stops(
        PAIRED,
        "13",
        &[(
            "add the last two terms: an even sum is halved, while an odd sum has 3 added to it",
            "add the last two terms and add 3 to the sum: an even result is halved, while an odd result is kept",
        )],
    );
}

#[test]
fn other_earlier_terms_than_the_last_two_are_not_taken_for_them() {
    let from = "the two terms immediately before it";
    stops(
        HALVED,
        "18",
        &[
            (from, "the 2nd and 3rd terms before it"),
            (from, "the 1st and 3rd terms before it"),
            (from, "the second and third terms before it"),
            (from, "the first and third terms back"),
            (from, "the two terms before the last"),
            (
                "A sequence begins 4, 2",
                "Terms 0 and 1 of a sequence are 4 and 2",
            ),
        ],
    );
    stops(
        PAIRED,
        "13",
        &[
            ("the last two terms", "the first and third terms before it"),
            (
                "A sequence starts with 5 and 8",
                "A sequence is numbered from 0 and starts with 5 and 8",
            ),
        ],
    );
}

#[test]
fn money_or_weight_compared_is_not_a_comparison_of_counts() {
    let told = "The number of youth tickets was twice the number of senior tickets";
    stops(FAIR, r#"{"adult":60,"youth":40,"senior":20}"#, &[]);
    for other in [
        "The income from adult tickets was twice the income from youth tickets",
        "The money from adult tickets was twice the money from youth tickets",
        "Youth tickets brought in twice as much as senior tickets",
        "The takings from youth tickets were twice those from senior tickets",
        "The youth tickets cost twice as much altogether as the senior tickets",
    ] {
        let text = FAIR.replace(told, other);
        assert_eq!(solve(&text), None, "{text}");
    }
    stops(
        CART,
        "18",
        &[
            (
                "more 11 kg sacks than 7 kg",
                "more kilograms of 11 kg sacks than of 7 kg",
            ),
            (
                "There are more 11 kg sacks than 7 kg sacks",
                "The 11 kg sacks weigh more than the 7 kg sacks",
            ),
            (
                "There are more 11 kg sacks than 7 kg sacks",
                "The 11 kg sacks cost more than the 7 kg sacks",
            ),
            (
                "Together the sacks weigh",
                "Together the sacks and the straw weigh",
            ),
            (
                "Together the sacks weigh",
                "Together the sacks and the cart weigh",
            ),
        ],
    );
    stops(
        LIFT,
        "10",
        &[
            ("more 8 kg crates", "more kilos of 8 kg crates"),
            (
                "There are more 8 kg crates than 12 kg crates",
                "The 8 kg crates are heavier in all than the 12 kg crates",
            ),
            ("The crates weigh", "The crates with the lift weigh"),
        ],
    );
}

#[test]
fn a_second_ratio_is_read_in_the_order_it_names() {
    for (story, answer) in [
        ("A bakery's stocks of flour, sugar and butter are in the ratio 3 : 3 : 1 by weight. After 2 kg of flour have been delivered, 6 kg of sugar have been delivered and 6 kg of butter have been delivered, the stocks of butter, sugar and flour are in the ratio 5 : 9 : 7. How many kilograms of these three ingredients did the bakery have altogether at the start? Reply with the number only.", "28"),
        ("A cafe's stocks of tea, coffee and cocoa are in the ratio 2 : 3 : 1 by weight. After 5 kg of tea have been delivered, 5 kg of coffee have been used and 5 kg of cocoa have been delivered, the stocks of cocoa, tea and coffee are in the ratio 2 : 3 : 2. How many kilograms of these three did the cafe have altogether at the start? Reply with the number only.", "30"),
        ("A yard's stocks of sand, gravel and lime are in the ratio 4 : 2 : 1 by weight. After 10 kg of sand have been used, 10 kg of gravel have been delivered and 5 kg of lime have been delivered, the stocks of lime, gravel and sand are in the ratio 1 : 2 : 2. How many kilograms of these three did the yard have altogether at the start? Reply with the number only.", "70"),
        ("A shop's stocks of rice, beans and oats are in the ratio 2 : 1 : 9 by weight. After 12 kg of rice have been delivered, 8 kg of beans have been delivered and 8 kg of oats have been delivered, the stocks of oats, beans and rice are in the ratio 11 : 3 : 5. How many kilograms of these three did the shop have altogether at the start? Reply with the number only.", "48"),
    ] {
        assert_eq!(solve(story).as_deref(), Some(answer), "{story}");
    }
}

/// Answered wrongly once; what turns each of them is tested above in other
/// words.
#[test]
fn stories_that_were_once_misread_are_left_alone() {
    for story in [
        "A shop buys a coat and adds 40% to the cost to get the list price. In a sale the price is reduced to 80% of the list price. Then 5% tax is added. The buyer pays $176.40 in total. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A shop sells a coat with a markup of 20% of the list price over what the shop paid for it. In a sale the list price is cut by 25%. The buyer pays $225 in total. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A dealer buys a rug and adds 30% to the cost to get the list price. In a sale the list price is cut by 15%. A club member gets a further 20% off the sale price, and then tax at 20% of the sale price is added to the member's price. The member pays $99.45 in total. How many dollars did the dealer pay for the rug? Reply with the number only.",
        "A shop sets the list price of a coat 20% above what the shop paid for it. In a sale the list price is cut by 10%. Finally 25% tax is added to what the shop paid. The buyer pays $359.10 in total. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A shop sets the list price of a coat 20% above what the shop paid for it. In a sale the list price is cut by 10%. A club member then gets a further 20% off what the coat was listed at. The member pays $151.20 in total. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A shop sets the list price of a coat 20% above what the shop paid for it. In a sale the shop cuts its markup by 20%. Finally 5% tax is added. The buyer pays $438.48 in total. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A shop sets the list price of a coat 50% above what the shop paid for it. In a sale the list price is cut by 20%. The buyer saves $60 in total. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A shop sets the list price of a coat 50% above what the shop paid for it. In a sale the list price is cut by 20%. The buyer pays $480 for a pair of coats. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A shop sets the list price of a coat 50% above what the shop paid for it. In a sale the list price of a hat is cut by 20%. The buyer pays $300 in total for the coat. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A shop sets the list price of a coat 50% above what the shop paid for it. In a sale the list price is cut by 20% on Monday and on Tuesday. The buyer pays $192.00 in total on Wednesday. How many dollars did the shop pay for the coat? Reply with digits only.",
        "A van drives 200 km at a steady 50 km/h. A lorry burns 10 litres of diesel per 100 km, and diesel costs 1.50 crowns per litre. The driver is paid 18 crowns for each hour of driving. What do the fuel and the driver cost together, in crowns? Reply with the number only.",
        "A vat holds 40 litres of a drink that is 15% syrup by volume, the rest water. On each of Monday and Tuesday 20 litres are drawn off and replaced with 20 litres of water. What percentage of the vat's contents is syrup now? Reply with the number only.",
        "A vat holds 40 litres of a drink that is 15% syrup by volume, the rest water. Then 10 litres are drawn off once 10 litres of water have been stirred in. What percentage of the vat's contents is syrup now? Reply with the number only.",
        "A vat holds 40 litres of a drink that is 15% syrup by volume, the rest water. Then 10 litres are drawn off through a filter that holds back the syrup and replaced with 10 litres of water. What percentage of the vat's contents is syrup now? Reply with the number only.",
        "A vat holds 40 litres of a drink that is 15% syrup by volume, the rest water. Then 10 litres are drawn off and added to 10 litres of water in a jug. What percentage of the vat's contents is syrup now? Reply with the number only.",
        "A 40 litre vat is partly full of a drink that is 15% syrup by volume, the rest water. Then 10 litres are drawn off and replaced with 10 litres of water. What percentage of the vat's contents is syrup now? Reply with the number only.",
        "A van drives 200 km at a steady 50 km/h. It burns 10 litres of diesel per 100 km, and diesel costs 1.50 crowns per litre. The driver is paid 18 crowns for each hour of driving. How many litres of diesel does the van burn in an hour? Reply with the number only.",
        "A van drives 200 km at a steady 50 km/h. It burns 10 litres of diesel per 100 km, and diesel costs 1.50 crowns per litre. The driver is paid 18 crowns for each hour of driving. How many hours does the van take to burn a litre of diesel? Reply with the number only.",
        "A van drives 200 km at a steady 50 km/h. It burns 10 litres of diesel per 100 km and as much for the trailer, and diesel costs 1.50 crowns per litre. The driver is paid 18 crowns for each hour of driving. What do the fuel and the driver cost together, in crowns? Reply with the number only.",
        "A van drives 200 km at a steady 50 km/h. It burns 10 litres of diesel per 100 km, and diesel costs 1.50 crowns per litre. The driver is paid 18 crowns for each hour of driving past the first. What do the fuel and the driver cost together, in crowns? Reply with the number only.",
        "A sequence begins 4, 2. Every later term is made from the two terms immediately before it: add 2 to their sum; if the result is even, the new term is half the result, and if it is odd, the new term is the result. What is the 8th term? Reply with digits only.",
        "A sequence begins 3, 4. Every later term is made from the 2nd and 3rd terms before it: add those two terms; if the sum is even, the new term is half the sum, and if the sum is odd, the new term is the sum plus 1. What is the 9th term? Reply with digits only.",
        "A fair sold 120 tickets of three kinds: adult at $9, youth at $5 and senior at $6. The takings came to $825. The income from adult tickets was twice the income from youth tickets. How many tickets of each kind were sold? Reply with only a JSON object with the keys \"adult\", \"youth\" and \"senior\" and whole-number values.",
        "A handcart carries exactly 30 sacks. Each sack weighs 4 kg, 7 kg or 11 kg, and there is at least one sack of each weight. Together the sacks weigh exactly 200 kg. There are more kilograms of 11 kg sacks than of 7 kg sacks. How many 4 kg sacks are on the cart? Answer with digits only.",
    ] {
        assert_eq!(solve(story), None, "{story}");
    }
}

#[test]
fn plain_stories_in_other_words_are_still_answered() {
    for (story, answer) in [
        ("A trader marks a lamp up by 60% on what it cost him. During a clearance, the marked price drops by 25%. A student then takes a further 10% off the clearance price, and pays $86.40. What did the lamp cost the trader, in dollars? Reply with the number only.", "80"),
        ("A barrel is filled with 50 litres of a solution that is 40% acid. A worker draws off 10 litres and pours in 10 litres of water. What percentage of the barrel is acid now? Reply with the number only.", "32"),
        ("A truck covers 300 km at a constant 60 km/h. It uses 12 litres of petrol per 100 km. Petrol costs 2 dollars per litre. The driver earns 15 dollars per hour. What is the total cost of the trip in dollars? Reply with the number only.", "147"),
    ] {
        assert_eq!(solve(story).as_deref(), Some(answer), "{story}");
    }
}
