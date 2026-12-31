use super::solve;

fn answers(cases: &[(&str, &str)]) {
    for (prompt, want) in cases {
        assert_eq!(solve(prompt).as_deref(), Some(*want), "{prompt}");
    }
}

fn defers(cases: &[&str]) {
    for prompt in cases {
        assert_eq!(solve(prompt), None, "{prompt}");
    }
}

#[test]
fn defers_on_unrelated_text() {
    defers(&[
        "What is the capital of France?",
        "How many days are there in 3 weeks? Answer with digits only.",
        "What is 15% of 80? Reply with digits only.",
        "",
    ]);
}

#[test]
fn defers_on_text_it_does_not_read() {
    let long = format!(
        "A stall sold 60 candles. {}How many candles were sold? Answer with digits only.",
        "It was a fine day. ".repeat(250)
    );
    assert_eq!(solve(&long), None);
    assert_eq!(solve("A caf\u{e9} sold 60 cakes of two kinds: plain at $3 and iced at $4. The takings came to $200. How many iced cakes were sold? Answer with digits only."), None);
    assert_eq!(solve("A stall sold 60 cakes of two kinds: plain at $3 and iced at $4! The takings came to $200. How many iced cakes were sold? Answer with digits only."), None);
}

#[test]
fn counts_of_kinds_are_solved() {
    answers(&[
        (
            r#"A museum shop sold 90 souvenir mugs of four kinds: plain at $4, striped at $6, glazed at $9 and gilded at $15. The receipts totalled $763. There were twice as many plain mugs as glazed mugs. The number of gilded mugs was 5 fewer than the number of striped mugs. How many mugs of each kind were sold? Reply with only a JSON object with the keys "plain", "striped", "glazed" and "gilded" and integer values."#,
            r#"{"plain":22,"striped":31,"glazed":11,"gilded":26}"#,
        ),
        (
            r#"A museum shop sold 90 mugs. Plain mugs cost $4, striped mugs cost $6, glazed mugs cost $9 and gilded mugs cost $15. The shop took in exactly $763. The shop sold twice as many plain mugs as glazed mugs. There were five fewer gilded mugs than striped mugs. How many gilded mugs did the shop sell? Give just the number."#,
            r#"26"#,
        ),
        (
            r#"Each crate weighs 12 kg or 20 kg. A lorry carries 25 crates. In total the crates weigh 380 kg. How many 20 kg crates are on the lorry? Give just the digits."#,
            r#"10"#,
        ),
        (
            r#"A kiosk sold 40 hot drinks of three kinds: tea at $1.50, coffee at $2.25 and cocoa at $4. The takings came to $95. The kiosk sold more coffee drinks than cocoa drinks. There were four more tea drinks than cocoa drinks. How many cocoa drinks were sold? Answer with digits only."#,
            r#"8"#,
        ),
        (
            r#"A barge holds exactly 50 barrels. Every barrel weighs either 2 tonnes, 5 tonnes or 8 tonnes, and there are at least three barrels of each weight. The total weight of the barrels is 244 tonnes. There are fewer 5 tonne barrels than 2 tonne barrels. There are eight more 2 tonne barrels than 5 tonne barrels. How many 8 tonne barrels are on the barge? Reply with the number only."#,
            r#"18"#,
        ),
        (
            r#"A stall sold 60 candles of three types: small at $3, medium at $7 and large at $10. The number of small candles was two more than three times the number of large candles. The total came to exactly $331. How many candles of each type were sold? Reply with only a JSON object with the keys "large", "medium" and "small" and whole-number values."#,
            r#"{"large":9,"medium":22,"small":29}"#,
        ),
    ]);
}

#[test]
fn counts_of_kinds_defer_when_unsure() {
    defers(&[
        r#"A barge holds exactly 50 barrels. Every barrel weighs either 2 tonnes, 5 tonnes or 8 tonnes, and there are at least three barrels of each weight. The total weight of the barrels is 244 tonnes. There are fewer 5 tonne barrels than 2 tonne barrels. How many 8 tonne barrels are on the barge? Reply with the number only."#,
        r#"Each crate weighs 12 kg or 20 kg. A lorry carries 25 crates. In total the crates weigh 381 kg. How many 20 kg crates are on the lorry? Give just the digits."#,
        r#"A museum shop sold 90 souvenir mugs of four kinds: plain at $4, striped at $6, glazed at $9 and gilded at $15. The receipts totalled $763. There were twice as many plain mugs as glazed mugs. The number of gilded mugs was 5 fewer than the number of striped mugs. Three of the gilded mugs were returned the next day. How many mugs of each kind were sold? Reply with only a JSON object with the keys "plain", "striped", "glazed" and "gilded" and integer values."#,
        r#"A museum shop sold 90 souvenir mugs of four kinds: plain at $4, striped at $6, glazed at $9 and gilded at $15. Plain mugs brought in exactly $88. There were twice as many plain mugs as glazed mugs. The number of gilded mugs was 5 fewer than the number of striped mugs. How many mugs of each kind were sold? Reply with only a JSON object with the keys "plain", "striped", "glazed" and "gilded" and integer values."#,
        r#"A museum shop sold nearly 90 souvenir mugs of four kinds: plain at $4, striped at $6, glazed at $9 and gilded at $15. The receipts totalled $763. There were twice as many plain mugs as glazed mugs. The number of gilded mugs was 5 fewer than the number of striped mugs. How many mugs of each kind were sold? Reply with only a JSON object with the keys "plain", "striped", "glazed" and "gilded" and integer values."#,
        r#"A kiosk sold 40 hot drinks of three kinds: tea at $1.50, coffee at $2.25 and cocoa at $4. The takings came to $95. The kiosk sold more coffee drinks than cocoa drinks. There were four more tea drinks than cocoa drinks. How many cocoa drinks would have been sold if the takings had been $99? Answer with digits only."#,
        r#"A kiosk sold 40 hot drinks of three kinds: tea at $1.50, coffee at $2.25 and cocoa at $4. The takings came to $95. Last week the kiosk sold more coffee drinks than cocoa drinks. There were four more tea drinks than cocoa drinks. How many cocoa drinks were sold? Answer with digits only."#,
        r#"Each crate weighs 12 kg or 20 kg. A lorry carries 25 crates. In total the crates weigh 380 kg. How many 20 kg crates are on the lorry? Answer in a full sentence."#,
        r#"A museum shop sold 90 souvenir mugs of four kinds: plain at $4, striped at $6, glazed at $9 and gilded at $15. The receipts totalled $763. There were twice as many plain mugs as glazed mugs. The number of gilded mugs was 5 fewer than the number of striped mugs. How many mugs of each kind were sold? Answer with digits only."#,
        r#"A museum shop sold 90 souvenir mugs of four kinds: plain at $4, striped at $6, glazed at $9 and gilded at $15. The receipts totalled $763. There were twice as many plain mugs as glazed mugs. The number of gilded mugs was 5 fewer than the number of striped mugs. How many mugs were sold? Answer with digits only."#,
    ]);
}

#[test]
fn chained_percentages_are_solved() {
    answers(&[
        (
            r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. The patron pays $1247.40 in total. How many dollars did the gallery pay for the print? Reply with digits only."#,
            r#"1050"#,
        ),
        (
            r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. The patron pays $1247.40 in total. What is the asking price, in dollars? Reply with digits only."#,
            r#"1575"#,
        ),
        (
            r#"A stationer sets the shelf price of a pen 20% above what it paid. Later the shelf price is lowered by 15%. A customer pays $91.80. How much did the stationer pay for the pen? Give just the number."#,
            r#"90"#,
        ),
        (
            r#"A boutique sets the tag price of a scarf 25% above the wholesale price. At a spring event the tag price is marked down by 10%. A cardholder then gets a further 20% off, and a 12% sales tax is then added. The cardholder pays $302.40. What was the wholesale price, in dollars? Reply with digits only."#,
            r#"300"#,
        ),
        (
            r#"A grocer marks a hamper up 40% over its cost. During a clearance, the marked price is reduced by 25%. The final price is $84. What was the cost price? Answer with digits only."#,
            r#"80"#,
        ),
    ]);
}

#[test]
fn chained_percentages_defer_when_unsure() {
    defers(&[
        r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the asking price, and finally 10% tax is added to the patron's price. The patron pays $1247.40 in total. How many dollars did the gallery pay for the print? Reply with digits only."#,
        r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. A visitor pays $1247.40 in total. How many dollars did the gallery pay for the print? Reply with digits only."#,
        r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. A $15 framing fee is then added. The patron pays $1247.40 in total. How many dollars did the gallery pay for the print? Reply with digits only."#,
        r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. The patron pays $1247.45 in total. How many dollars did the gallery pay for the print? Reply with digits only."#,
        r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. The patron pays $1247.40 in total. How many dollars of tax did the patron pay? Reply with digits only."#,
        r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. The patron pays $1247.40 in total. Suppose the promotion cut were 30%. How many dollars did the gallery pay for the print? Reply with digits only."#,
        r#"A gallery sets the asking price of a print 50% above what the gallery paid for it. In a promotion the asking price is cut by 20%. A patron then gets 10% off the promotion price, and finally 10% tax is added to the patron's price. The patron pays $1247.40 in total. What is the original price, in dollars? Reply with digits only."#,
    ]);
}

#[test]
fn mixtures_are_solved() {
    answers(&[
        (
            r#"A tank holds 60 litres of a cordial that is 20% juice by volume, the rest water. First 15 litres are drawn off and replaced with 15 litres of a cordial that is 40% juice, and the tank is stirred thoroughly. Then 12 litres are drawn off and replaced with 12 litres of plain water. What percentage of the tank's contents is juice now? Reply with the number only, without a percent sign."#,
            r#"20"#,
        ),
        (
            r#"A barrel contains 50 gallons of a brine that is 30% salt, the rest water. First 10 gallons are drained and replaced with 10 gallons of pure water. Next 5 gallons are removed and replaced with 5 gallons of pure salt. Finally 20 gallons are poured out and replaced with 20 gallons of a brine that is 50% salt. What percent of the barrel's contents is salt now? Give just the number."#,
            r#"38.96"#,
        ),
        (
            r#"A drum holds 80 litres of a paint that is 25% pigment, the rest oil. First 20 litres are removed. Then 40 litres of a paint that is 10% pigment are added, and the drum is stirred well. How many litres of pigment are in the drum now? Answer with digits only."#,
            r#"19"#,
        ),
        (
            r#"A drum holds 80 litres of a paint that is 25% pigment, the rest oil. First 20 litres are removed. Then 40 litres of a paint that is 10% pigment are added, and the drum is stirred well. What percentage of the drum's contents is oil now? Answer with digits only."#,
            r#"81"#,
        ),
        (
            r#"A tank contains 60 litres of a 20% juice cordial. Someone draws off 15 litres and replaces them with 15 litres of a 40% juice cordial. The tank is stirred well. Then 12 litres are removed and replaced by the same volume of water. What is the percentage of juice in the tank now? Reply with the number only."#,
            r#"20"#,
        ),
    ]);
}

#[test]
fn what_is_replaced_goes_back_in_the_same_amount() {
    let story = |step: &str| {
        format!("A tank holds 40 litres of a solution that is 25% acid. {step} What percentage of the contents is acid now? Reply with the number only.")
    };
    for (step, answer) in [
        ("10 litres are drawn off and replaced with water.", "18.75"),
        ("10 litres are drained and then replaced by pure water.", "18.75"),
        ("20 litres are drawn off and replaced with water. Then 20 litres are removed and replaced with water.", "6.25"),
        ("Ten litres of the solution are removed and replaced with water.", "18.75"),
    ] {
        assert_eq!(solve(&story(step)).as_deref(), Some(answer), "{step}");
    }
    for step in [
        "10 litres are drawn off and partly replaced with water.",
        "10 litres are drawn off and replaced with water and acid.",
        "10 litres are drawn off and replaced with water softener.",
        "10 litres are drawn off and replaced with water twice.",
        "10 litres are drawn off and some is replaced with water.",
        "10 litres are drawn off and replaced with water. This is done again.",
        "10 litres of acid are drawn off and replaced with water.",
        "50 litres are drawn off and replaced with water.",
        "10 litres are drawn off and replaced with 5 litres of water.",
        "10 litres are drawn off and replaced with water, and 5 more litres evaporate.",
    ] {
        assert_eq!(solve(&story(step)), None, "{step}");
    }
}

#[test]
fn mixtures_defer_when_unsure() {
    defers(&[
        r#"A tank holds 60 litres of a cordial that is 20% juice by volume, the rest water. First 15 litres are drawn off and replaced with 15 litres of a cordial that is 40% juice, and the tank is stirred thoroughly. Then 12 litres are drawn off and replaced with 12 litres of plain water. A further 3 litres evaporate overnight. What percentage of the tank's contents is juice now? Reply with the number only, without a percent sign."#,
        r#"A tank holds 60 litres of a cordial that is 20% juice by volume, the rest water. First 15 litres are drawn off and replaced with 15 litres of a cordial that is 40% juice, and the tank is stirred thoroughly. Then 12 litres are drawn off and replaced with 12 litres of plain water. What percentage of the tank's contents was juice after the first step? Reply with the number only, without a percent sign."#,
        r#"A tank holds 60 litres of a cordial that is 20% juice by volume, the rest water. First 15 litres are drawn off and replaced with 15 litres of a cordial that is 40% honey, and the tank is stirred thoroughly. Then 12 litres are drawn off and replaced with 12 litres of plain water. What percentage of the tank's contents is juice now? Reply with the number only, without a percent sign."#,
        r#"A tank holds 60 litres of a cordial that is 20% juice by volume, the rest water. First 75 litres are drawn off and replaced with 15 litres of a cordial that is 40% juice, and the tank is stirred thoroughly. Then 12 litres are drawn off and replaced with 12 litres of plain water. What percentage of the tank's contents is juice now? Reply with the number only, without a percent sign."#,
        r#"A tank holds 60 litres of a cordial that is 20% juice by volume, the rest water. First 15 litres are drawn off and replaced with 15 litres of a cordial that is 40% juice, and the tank is stirred thoroughly. Then 9 litres are drawn off and replaced with 9 litres of plain water. What percentage of the tank's contents is juice now? Reply with digits only."#,
        r#"A tank holds 60 litres of a cordial that is 20% juice by volume, the rest water. First 15 litres are drawn off and replaced with 15 litres of a cordial that is 40% juice, and the tank is stirred thoroughly. Then 12 litres are drawn off and replaced with 12 gallons of plain water. What percentage of the tank's contents is juice now? Reply with the number only, without a percent sign."#,
    ]);
}

#[test]
fn worded_sequences_are_solved() {
    answers(&[
        (
            r#"A sequence starts with 5, 2. Each subsequent term is formed from the two terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum, and otherwise the new term is the sum plus 2. So the third term is 9 and the fourth term is 13. What is the 25th term? Reply with digits only."#,
            r#"729"#,
        ),
        (
            r#"A sequence begins 7. Every later term is made from the term immediately before it: if that term is even, the new term is half of it; if that term is odd, the new term is three times that term plus 1. What is the twelfth term? Give digits only."#,
            r#"5"#,
        ),
        (
            r#"The first three terms of a sequence are 1, 2 and 3. Every later term is the sum of the three terms before it, minus 1. Thus the fourth term is 5. What is the 15th term? Answer with digits only."#,
            r#"3737"#,
        ),
        (
            r#"A sequence begins 2, 3. Every later term is made from the two terms immediately before it: multiply those two terms; if the product is greater than 20, the new term is the product minus 10, and if the product is at most 20, the new term is the product plus 1. So the third term is 7 and the fourth term is 11. What is the ninth term? Reply with digits only."#,
            r#"1724147333927"#,
        ),
        (
            r#"The sequence opens with 5 and 2. Each new term is built from the previous two terms. Add them together. When the sum is a multiple of 3, the new term is the sum divided by 3; otherwise the new term is two more than the sum. Which number is the twenty-fifth term of the sequence? Reply with digits only."#,
            r#"729"#,
        ),
    ]);
}

#[test]
fn worded_sequences_defer_when_unsure() {
    defers(&[
        r#"A sequence starts with 5, 2. Each subsequent term is formed from the two terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum, and otherwise the new term is the sum plus 2. So the third term is 10 and the fourth term is 13. What is the 25th term? Reply with digits only."#,
        r#"A sequence starts with 5, 2. Each subsequent term is formed from the two terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum. What is the 25th term? Reply with digits only."#,
        r#"A sequence starts with 5, 2. Each subsequent term is formed from the two terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum, and otherwise the new term is the sum plus 2. Every fifth term is then doubled. What is the 25th term? Reply with digits only."#,
        r#"A sequence starts with 5, 2. Each subsequent term is formed from the two terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum, and otherwise the new term is the sum plus 2. What is the sum of the first 25 terms? Reply with digits only."#,
        r#"A sequence starts with 5, 2. Each subsequent term is formed from the two terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum, and if the sum is odd, the new term is the sum plus 2. What is the 25th term? Reply with digits only."#,
        r#"A sequence starts with 5, 2. Each subsequent term is formed from the three terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum, and otherwise the new term is the sum plus 2. What is the 25th term? Reply with digits only."#,
        r#"A sequence starts with 5, 2. Each subsequent term is formed from the two terms just before it: add those two terms; if the sum is divisible by 3, the new term is a third of the sum, and otherwise the new term is the sum plus 2. What is the 25th term? Reply with a sentence."#,
    ]);
}

#[test]
fn trip_costs_are_solved() {
    answers(&[
        (
            r#"A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. Taking 1 mile as exactly 1.6 km, what is the total cost of the petrol plus the driver's pay for this trip, in marks? Reply with digits only."#,
            r#"224"#,
        ),
        (
            r#"A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. Taking 1 mile as exactly 1.6 km, how many litres of petrol does the lorry use on this trip? Reply with digits only."#,
            r#"96"#,
        ),
        (
            r#"A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. How many hours does the trip take? Reply with digits only."#,
            r#"4"#,
        ),
        (
            r#"The pilot is paid 22 florins for each hour. A barge covers 300 km at a steady 75 km per hour. It burns 8 litres of oil per 100 km, and oil costs 2 florins per litre. What is the total cost of the oil plus the pilot's pay for this journey, in florins? Give just the digits."#,
            r#"136"#,
        ),
        (
            r#"A coach drives 200 km at a steady 50 miles per hour. It burns 12 litres of diesel per 100 km. Diesel costs 0.75 crowns per litre. The driver is paid 16 crowns per hour. Assume 1 mile is 1.6 km. What is the total cost of this trip, in crowns? Reply with digits only."#,
            r#"58"#,
        ),
        (
            r#"A lorry travels 240 miles at 60 mph. Its fuel consumption is 25 litres of petrol per 100 km. Petrol is $1.50 a litre. The driver earns $20 an hour. Use 1 mile = 1.6 km. How much do the petrol and the driver's pay cost in total, in dollars? Reply with digits only."#,
            r#"224"#,
        ),
    ]);
}

#[test]
fn trip_costs_defer_when_unsure() {
    defers(&[
        r#"A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. What is the total cost of the petrol plus the driver's pay for this trip, in marks? Reply with digits only."#,
        r#"A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. The lorry also pays a 12 mark bridge toll. Taking 1 mile as exactly 1.6 km, what is the total cost of the petrol plus the driver's pay for this trip, in marks? Reply with digits only."#,
        r#"A lorry travels 240 miles at a constant 60 miles per hour and then returns empty. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. Taking 1 mile as exactly 1.6 km, what is the total cost of the petrol plus the driver's pay for this trip, in marks? Reply with digits only."#,
        r#"A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per gallon. The driver earns 20 marks per hour of driving. Taking 1 mile as exactly 1.6 km, what is the total cost of the petrol plus the driver's pay for this trip, in marks? Reply with digits only."#,
        r#"A lorry travels 240 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. Taking 1 mile as exactly 1.6 km, what is the total cost of the petrol plus the driver's pay for this trip, in francs? Reply with digits only."#,
        r#"A lorry travels 250 miles at a constant 60 miles per hour. It uses 25 litres of petrol per 100 km, and petrol costs 1.5 marks per litre. The driver earns 20 marks per hour of driving. Taking 1 mile as exactly 1.6 km, what is the total cost of the petrol plus the driver's pay for this trip, in marks? Reply with digits only."#,
    ]);
}

#[test]
fn changing_ratios_are_solved() {
    answers(&[
        (
            r#"A workshop's stocks of oak and pine are in the ratio 5 : 3 by weight. After 20 kg of oak has been used up and 10 kg of pine has been delivered, the stocks of oak and pine are in the ratio 3 : 4. How many kilograms of these two timbers did the workshop have altogether at the start? Give digits only."#,
            r#"80"#,
        ),
        (
            r#"A depot's supplies of rice, beans, lentils and oats are in the ratio 7 : 5 : 3 : 1. After 2 kg of rice has been sold and 2 kg of beans, 14 kg of lentils and 18 kg of oats have been delivered, the supplies of rice, beans, lentils and oats are in the ratio 5 : 4 : 4 : 3. How many kg of these four foods does the depot have altogether now? Reply with digits only."#,
            r#"128"#,
        ),
        (
            r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea and 4 kg of coffee have been used and 3 kg of cocoa has been bought, the stocks of cocoa, coffee and tea are in the ratio 2 : 2 : 3. How many kilograms of tea did the cafe have at the start? Answer with digits only."#,
            r#"21"#,
        ),
        (
            r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea and 4 kg of coffee have been used and 3 kg of cocoa has been bought, the stocks of cocoa, coffee and tea are in the ratio 2 : 2 : 3. How many kilograms of cocoa does the cafe have now? Answer with digits only."#,
            r#"10"#,
        ),
        (
            r#"A workshop has oak and pine in the ratio 5 : 3 by weight. The workshop then uses up 20 kg of oak and takes delivery of 10 kg of pine. Now the ratio of oak to pine is 3 : 4. How many kg of pine does the workshop have now? Reply with digits only."#,
            r#"40"#,
        ),
    ]);
}

#[test]
fn changing_ratios_defer_when_unsure() {
    defers(&[
        r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea, 4 kg of coffee and 2 kg of cocoa have been used, the stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1. How many kilograms of tea did the cafe have at the start? Answer with digits only."#,
        r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea and 5 kg of coffee have been used and 3 kg of cocoa has been bought, the stocks of cocoa, coffee and tea are in the ratio 2 : 2 : 3. How many kilograms of tea did the cafe have at the start? Answer with digits only."#,
        r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea and 4 kg of coffee have been used and 3 kg of cocoa has been bought, the stocks of cocoa, coffee and tea are in the ratio 2 : 2 : 3. Half of the remaining cocoa is then spilled. How many kilograms of cocoa does the cafe have now? Answer with digits only."#,
        r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea and 4 kg of coffee have been used and 3 kg of cocoa has been bought, the stocks of cocoa, coffee and tea are in the ratio 2 : 2 : 3. How many pounds of tea did the cafe have at the start? Answer with digits only."#,
        r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea and 4 kg of coffee have been used and 3 kg of sugar has been bought, the stocks of cocoa, coffee and tea are in the ratio 2 : 2 : 3. How many kilograms of tea did the cafe have at the start? Answer with digits only."#,
        r#"A cafe's stocks of tea, coffee and cocoa are in the ratio 3 : 2 : 1 by weight. After 6 kg of tea and 4 kg of coffee have been used and 3 kg of cocoa has been bought, the stocks of cocoa, coffee and tea are in the ratio 2 : 2 : 3. How many kilograms of tea did the cafe have at the start? Give the answer as a fraction."#,
        r#"A workshop's stocks of oak and pine are in the ratio 5 : 3 by weight. After 20 kg of oak has been used up and 10 kg of pine has been delivered, the stocks of oak and pine are in the ratio 3 : 4. How many kilograms of these three timbers did the workshop have altogether at the start? Give digits only."#,
    ]);
}

#[test]
fn counts_of_kinds_are_read_in_other_words() {
    answers(&[
        (
            r#"A bakery sold 95 pies in three varieties: apple for $6, cherry for $8 and pecan for $11. It took exactly $742 in all. There were five more cherry pies sold than twice the number of pecan pies. How many pies of each variety were sold? Return only a JSON object whose keys are "apple", "cherry" and "pecan", with integer values."#,
            r#"{"apple":36,"cherry":41,"pecan":18}"#,
        ),
        (
            r#"A cinema sold 70 seats for one screening in three price bands: premium at $15, standard at $8 and economy at $4. The box office took in $776 altogether. Three times the number of economy seats, less two, equals the number of standard seats. How many seats were sold in each band? Answer with nothing but a JSON object using the keys "premium", "standard" and "economy", each with an integer value."#,
            r#"{"premium":36,"standard":25,"economy":9}"#,
        ),
        (
            r#"Fifty coins lie in a jar; every coin is worth 5 cents, 10 cents or 25 cents, and each of the three values appears at least once. The coins are worth exactly 410 cents in total. There are more 25 cent coins than 10 cent coins. How many 5 cent coins are in the jar? Digits only, please."#,
            r#"39"#,
        ),
        (
            r#"Three kinds of plant were sold at a garden fete: herbs at $5 each, ferns at $9 each and roses at $12 each. A total of 100 plants were sold, raising exactly $845. Eight fewer roses than herbs were sold. How many plants of each kind were sold? Reply with a JSON object with keys "herbs", "ferns" and "roses" whose values are integers; no other text."#,
            r#"{"herbs":31,"ferns":46,"roses":23}"#,
        ),
        (
            r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer."#,
            r#"{"child":60,"adult":50,"family":20}"#,
        ),
        (
            r#"A trailer is loaded with 31 bales weighing 5 kg, 8 kg or 20 kg apiece, with each weight appearing at least once. In all, the bales weigh 302 kg. There are more 20 kg bales than 8 kg bales. How many 5 kg bales are on the trailer? Reply with the number only."#,
            r#"18"#,
        ),
    ]);
}

#[test]
fn counts_of_kinds_defer_on_what_the_story_does_not_settle() {
    defers(&[
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. No more than 15 family tickets were sold. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than the square of the number of family tickets. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether to 45 visitors and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. If every price had been $2 higher, how many tickets of each kind would have been sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took roughly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer."#,
        r#"A zoo offers three kinds of ticket. Tickets bought online are not counted. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer."#,
        r#"A shelf holds 38 jars, and each jar weighs exactly 4 kg, 6 kg or 15 kg. At least one jar of every weight is on the shelf. The jars have a combined weight of 329 kg. There are more jars of 15 kg than jars of 6 kg. How many kg do the jars of 4 kg weigh? Give the answer as a single integer."#,
        r#"A shelf holds 38 jars, and each jar weighs exactly 4 kg, 6 kg or 15 kg. At least one jar of every weight is on the shelf. The jars have a combined weight of 329 kg. Two of the jars are empty. There are more jars of 15 kg than jars of 6 kg. How many jars of 4 kg are on the shelf? Give the answer as a single integer."#,
        r#"A shelf holds 38 jars, and each jar weighs exactly 4 kg, 6 kg or 15 kg. Usually at least one jar of every weight is on the shelf. The jars have a combined weight of 329 kg. There are more jars of 15 kg than jars of 6 kg. How many jars of 4 kg are on the shelf? Give the answer as a single integer."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets were sold in total on Sunday? Answer with digits only."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many kinds of ticket were sold on Sunday? Answer with digits only."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many child tickets were sold per adult ticket on Sunday? Answer with digits only."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many fewer family tickets than child tickets were sold on Sunday? Answer with digits only."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets other than adult tickets were sold on Sunday? Answer with digits only."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many adult tickets were left unsold on Sunday? Answer with digits only."#,
    ]);
}

#[test]
fn chained_percentages_are_read_in_other_words() {
    answers(&[
        (
            r#"A furniture store buys a desk and marks it up by 50% to get the ticket price. For a spring sale the ticket price is lowered by 20%. A staff member receives another 25% off the sale price, after which 10% VAT is added to the staff member's price. In the end the staff member pays $594. How much did the store pay for the desk, in dollars? Give digits only."#,
            r#"600"#,
        ),
        (
            r#"A dealer prices a painting 80% over the price she paid. At auction time the asking price drops by 30%. A collector with a membership card takes 10% off the reduced price and a 20% buyer's premium is then added on top. The collector's final bill is $2721.60. How many dollars did the dealer pay for the painting? Reply with a whole number only."#,
            r#"2000"#,
        ),
        (
            r#"An atlas goes on the shelf at a bookshop at 60% more than the bookshop paid the publisher. Then comes a clearance, in which the shelf price falls by 15%. Holders of a loyalty card get 20% off the clearance price. Sales tax of 5% is then charged on the amount a card holder pays. One card holder pays $199.92 in the end. In dollars, how much did the bookshop pay the publisher for the atlas? Answer with digits only."#,
            r#"175"#,
        ),
        (
            r#"The retail price of a lamp is set at 50% above the price the store paid. During a promotion the retail price is cut by 10%. A coupon then takes another 20% off the promotional price, and sales tax of 5% is charged on the coupon price. A shopper pays $113.40 in total. How much did the store pay for the lamp? Reply in dollars, digits only."#,
            r#"100"#,
        ),
        (
            r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much did the shop pay the supplier for the train set, in dollars? Answer with digits only."#,
            r#"200"#,
        ),
        (
            r#"A boutique buys a handbag and prices it at 80% more than it paid. In an end-of-season sale the price is cut by 50%. A loyalty card gives a further 10% off the sale price, and 20% VAT is then added to the card price. The final amount paid by a card holder is $486. What did the boutique pay for the handbag? Answer in dollars with digits only."#,
            r#"500"#,
        ),
    ]);
}

#[test]
fn chained_percentages_defer_on_what_the_story_does_not_settle() {
    defers(&[
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A $5 handling fee is then added. A club member pays $199.92. How much did the shop pay the supplier for the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the shelf price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much did the shop pay the supplier for the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a 3-day holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much did the shop pay the supplier for the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. If the tax had been 10% instead, how much would the shop have paid the supplier for the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down by up to 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much did the shop pay the supplier for the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added twice to the member's price. A club member pays $199.92. How much did the shop pay the supplier for the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Assume the discounts are not combined. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much did the shop pay the supplier for the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. What is the shelf price of the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much does a club member save compared with the shelf price, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much tax does a club member pay, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. What is the sale price of the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much profit does the shop make on the train set, in dollars? Answer with digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much did the shop pay the supplier for two train sets, in dollars? Answer with digits only."#,
    ]);
}

#[test]
fn mixtures_are_read_in_other_words() {
    answers(&[
        (
            r#"A cask is filled with 80 litres of punch, of which 25% is rum and the remainder is juice. To start, 20 litres are poured away and 20 litres of a 60% rum punch are added; the cask is then shaken. After that, 16 litres are drained and the same amount of pure juice goes in. What percentage of the punch in the cask is rum at the end? Give the number only, with no percent sign."#,
            r#"27"#,
        ),
        (
            r#"A drum starts with 120 litres of cleaning fluid that is 30% bleach, the rest being water. Initially 30 litres are siphoned off and swapped for 30 litres of fluid with 50% bleach. The drum is given a good stir. Then 24 litres are siphoned off and swapped for 24 litres of water. How strong is the fluid now, as a percentage of bleach? Number only."#,
            r#"28"#,
        ),
        (
            r#"There are 60 litres of squash in a tub, 20% cordial by volume with water making up the rest. In the first step 18 litres are removed and replaced by 18 litres of squash that is 70% cordial, and the mixture is stirred. In the second step 12 litres are removed and replaced by 12 litres of water. What percentage of what is in the tub is cordial after both steps? Reply with the number only, without a percent sign."#,
            r#"28"#,
        ),
        (
            r#"An urn contains 25 litres of tea concentrate that is 16% sugar by volume; the remainder is water. Five litres are drawn off and replaced by five litres of concentrate that is 56% sugar, and the urn is stirred well. Then ten litres are drawn off and replaced by ten litres of plain water. What percentage of the urn's contents is sugar after that? Reply with the number alone, no percent sign."#,
            r#"14.4"#,
        ),
        (
            r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum is detergent now? Give just the number, with no percent sign."#,
            r#"28"#,
        ),
        (
            r#"A tank contains 500 litres of fertiliser solution of which 18% is nitrate, the remainder being water. First 100 litres are pumped out and 100 litres of 48% nitrate solution are pumped in, and the tank is mixed. Second, 125 litres are pumped out and 125 litres of water are pumped in. What percentage of the tank's contents is nitrate now? Answer with the number only and no percent sign."#,
            r#"18"#,
        ),
    ]);
}

#[test]
fn mixtures_defer_on_what_the_story_does_not_settle() {
    defers(&[
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. Half of the drum is then spilled. What percentage of the mix in the drum is detergent now? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of salt water. What percentage of the mix in the drum is detergent now? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Over 5 minutes ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum is detergent now? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum would be detergent now if the second step were skipped? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. About ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum is detergent now? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out twice and replaced with eight litres of water. What percentage of the mix in the drum is detergent now? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix poured out was detergent? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum was detergent after the first step? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. How many litres of water were added in total? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. By how many percentage points did the detergent share change? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum is not detergent now? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the detergent in the drum is new? Give just the number, with no percent sign."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum was detergent at first? Give just the number, with no percent sign."#,
    ]);
}

#[test]
fn worded_sequences_are_read_in_other_words() {
    answers(&[
        (
            r#"Start a sequence with 5 and 8. To get each later term, add the two terms that come just before it. An even sum is halved to give the new term, while an odd sum has 3 added to it. This makes the third term 16 and the fourth term 12. Find the 15th term. Answer with digits only."#,
            r#"106"#,
        ),
        (
            r#"A sequence opens with 6 followed by 1. Each subsequent term is determined by the pair of terms preceding it: sum the pair, then take half of the sum when it is even or add 5 to the sum when it is odd. For instance, the third term is 12 and the fourth term is 18. Which number is the 25th term? Reply using only digits."#,
            r#"5784"#,
        ),
        (
            r#"A theatre has three seat categories: balcony seats are priced at $20, stalls seats at $35 and box seats at $50. For one show, 60 seats were sold and the revenue was exactly $2,235. There were three more balcony seats sold than twice the number of stalls seats. Determine the number of seats sold in each category. Output a JSON object with the keys "balcony", "stalls" and "box" (integer values) and nothing more."#,
            r#"{"balcony":21,"stalls":9,"box":30}"#,
        ),
        (
            r#"The first term of a sequence is 10 and the second term is 3. For every later term, add the previous two terms; halve the sum if it is even, and add 1 to the sum if it is odd. Hence the third term is 14 and the fourth term is 18. What is the sixteenth term? Give digits only."#,
            r#"313"#,
        ),
        (
            r#"A sequence starts with the terms 4 and 5. Each term after these is computed from the two terms just before it: if their sum is even, the term equals half of that sum; if their sum is odd, the term equals that sum plus 9. So the third term is 18 and the fourth term is 32. What is the 17th term? Answer with digits only."#,
            r#"2082"#,
        ),
        (
            r#"In a certain sequence the first term is 12 and the second term is 7. Each further term is built from the previous two terms. If the previous two terms add up to an even number, the new term is half that number. If they add up to an odd number, the new term is one more than that number. This makes the third term 20 and the fourth term 28. What is the 14th term? Digits only."#,
            r#"388"#,
        ),
    ]);
}

#[test]
fn worded_sequences_defer_on_what_the_story_does_not_settle() {
    defers(&[
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. From the tenth term on, 1 is added to every term. The third term is therefore 16 and the fourth term is 10. What is the 21st term? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this product is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What is the 21st term? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 11. What is the 21st term? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What would the 21st term be if the sequence began 9, 5? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find every other later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What is the 21st term? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it unless it is a multiple of 7. The third term is therefore 16 and the fourth term is 10. What is the 21st term? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What is the sum of the first 21 terms? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What is the sum of the first 21 terms? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. Which term is the first to exceed 100? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What is the 21st term minus the 20th term? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. How many of the first 21 terms are even? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What is the largest of the first 21 terms? Reply using digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. What is the 21st even term? Reply using digits only."#,
    ]);
}

#[test]
fn trip_costs_are_read_in_other_words() {
    answers(&[
        (
            r#"A coach makes a 150-mile run at a steady 60 mph. Its engine gets through 25 litres of diesel for every 100 km, and a litre of diesel costs 1.40 marks. The driver's wage is 24 marks an hour. Using 1 mile = 1.6 km, how much do the diesel and the driver's wages cost in total for the run, in marks? Reply with digits only."#,
            r#"144"#,
        ),
        (
            r#"Driving at a constant 50 miles per hour, a courier van covers 100 miles. The van uses 15 litres of diesel per 100 km. Diesel is sold at 1.50 pounds per litre and the courier earns 14 pounds for every hour on the road. Treat 1 mile as exactly 1.6 km. In pounds, what do the diesel and the courier's earnings for the trip add up to? Give just the digits."#,
            r#"64"#,
        ),
        (
            r#"A lorry goes 175 miles at a steady 50 miles an hour, using 20 litres of fuel per 100 km. Fuel costs 1.50 florins per litre. The driver's pay is 16 florins per hour at the wheel. With 1 mile counted as exactly 1.6 km, what is the total of the fuel cost and the driver's pay for this journey, in florins? Answer with digits only."#,
            r#"140"#,
        ),
        (
            r#"A bus travels 250 miles at a constant 50 miles per hour. Its fuel consumption is 35 litres per 100 km, and fuel costs 1.20 pounds per litre. The driver is paid 15 pounds per hour. Take 1 mile to be exactly 1.6 km. What is the total cost of fuel and driver pay for the journey, in pounds? Give digits only."#,
            r#"243"#,
        ),
        (
            r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
            r#"269"#,
        ),
        (
            r#"At a constant 40 miles per hour, a lorry covers 200 miles. Its diesel consumption is 30 litres per 100 km; diesel is priced at 1.50 kroner per litre. The driver receives 21 kroner for every hour of the drive. Take 1 mile as exactly 1.6 km. In kroner, what is the total of the diesel cost and the driver's pay for the drive? Answer with digits only."#,
            r#"249"#,
        ),
    ]);
}

#[test]
fn trip_costs_defer_on_what_the_story_does_not_settle() {
    defers(&[
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. The driver also waits 2 hours unpaid. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per day. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck with 6 axles is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, if the speed were halved, what would be the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at roughly 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel, the tolls and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. The return leg is also driven. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, how long does the trip take, in hours? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, how many litres of diesel does the trip burn? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the difference between the cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, how much more does the diesel cost than the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the average of the cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage per mile, in dollars? Answer with digits only."#,
    ]);
}

#[test]
fn changing_ratios_are_read_in_other_words() {
    answers(&[
        (
            r#"A florist keeps roses, tulips and lilies in the ratio 8 : 5 : 2. She sells 40 stems of roses and 10 stems of tulips, and 50 stems of lilies are delivered. The ratio of roses to tulips to lilies is now 4 : 3 : 3. How many stems of the three flowers did she have in total at the beginning? Digits only."#,
            r#"300"#,
        ),
        (
            r#"In a pantry the quantities of rice, lentils and oats stand in the ratio 5 : 3 : 2. After 16 kg of rice and 16 kg of lentils are eaten and 16 kg of oats are bought, the ratio becomes 3 : 1 : 4. How many kilograms of food (all three together) were in the pantry to begin with? Answer with digits only."#,
            r#"80"#,
        ),
        (
            r#"A paint shop has white, grey and blue paint in stock in the ratio 7 : 5 : 3 by volume. After 24 litres of white and 12 litres of grey have been sold and 9 litres of blue have arrived, the ratio of white to grey to blue is 9 : 7 : 6. How many litres of paint in total (all three colours) did the shop hold originally? Answer with digits only."#,
            r#"225"#,
        ),
        (
            r#"In a storeroom, the stocks of tea, coffee and cocoa are in the ratio 2 : 6 : 5 by weight. 4 kg of tea and 14 kg of cocoa are used, and 20 kg of coffee is bought. After these changes the stocks of tea, coffee and cocoa are in the ratio 1 : 7 : 2. How many kg of tea, coffee and cocoa were in the storeroom altogether before the changes? Reply with digits only."#,
            r#"78"#,
        ),
        (
            r#"A pet shop keeps bags of dog food, cat food and bird seed in the ratio 6 : 3 : 7 by weight. Over a month it sells 18 kg of dog food and 34 kg of bird seed and takes delivery of 24 kg of cat food. The ratio is then 7 : 9 : 6. How many kilograms of the three products did the shop have in total at the beginning of the month? Give digits only."#,
            r#"160"#,
        ),
        (
            r#"A cellar stores red, white and sparkling wine in the ratio 7 : 6 : 3 by volume. The cellar sells 32 litres of red, while 34 litres of white and 32 litres of sparkling are bought in. Now the ratio of red to white to sparkling is 1 : 7 : 5. How many litres of wine does the cellar hold in total now? Reply with digits only."#,
            r#"130"#,
        ),
    ]);
}

#[test]
fn changing_ratios_defer_on_what_the_story_does_not_settle() {
    defers(&[
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. A tenth of the oats then spoils. How many tonnes of grain (all three kinds together) were in the granary at first? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are set aside and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain (all three kinds together) were in the granary at first? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. Over 3 days, after 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain (all three kinds together) were in the granary at first? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain (all three kinds together) would have been in the granary at first if no barley had been removed? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of wheat were removed? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and nearly 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain (all three kinds together) were in the granary at first? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of oats and barley were in the granary at first? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many more tonnes of wheat than oats were in the granary at first? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain were removed in total? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. By how many tonnes did the total change? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain were in the granary on average? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain other than wheat were in the granary at first? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of wheat were not in the granary at first? Answer with digits only."#,
    ]);
}

#[test]
fn defers_on_reply_forms_and_scenery_it_cannot_trust() {
    defers(&[
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Do not answer with digits only."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water softener. What percentage of the mix in the drum is detergent now? Give just the number, with no percent sign."#,
        r#"The first seven terms of a sequence are 1, 2 and 3. Each later term is the sum of the three terms before it. What is the 10th term? Answer with digits only."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. Assume the figures are approximate. How many tonnes of grain (all three kinds together) were in the granary at first? Answer with digits only."#,
        r#"The sequence begins 9, 4. To find any later term, take the sum of the two terms that precede it; when this sum is even, divide it by 2, and when it is odd, add 3 to it. The third term is therefore 16 and the fourth term is 10. The rule changes after the tenth step. What is the 21st term? Reply using digits only."#,
        r#"A toy shop pays a supplier for a train set, then adds a 40% markup to set the shelf price. During a holiday sale the shelf price is marked down 15%. Members of the shop's club get a further 20% off the sale price. Finally, 5% sales tax is added to the member's price. A club member pays $199.92. How much did the shop pay the supplier for the train set, in cents? Answer with digits only."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "senior", each an integer."#,
        r#"A shelf holds 38 jars, and each jar weighs exactly 4 kg, 6 kg or 15 kg. At least one jar of every weight is on the shelf. The jars have a combined weight of 329 kg. There are more jars of 15 kg than jars of 6 kg. How many jars of 4 kg are on the shelf? Give the answer as a fraction."#,
        r#"A zoo offers three kinds of ticket. A child ticket costs $8, an adult ticket costs $12, and a family ticket costs $25. On Sunday the zoo sold 130 tickets altogether and took exactly $1,580. Ten more adult tickets were sold than twice the number of family tickets. How many tickets of each kind were sold on Sunday? Answer with a JSON object having the keys "child", "adult" and "family", each an integer, sorted from the largest count to the smallest."#,
        r#"A truck is driven 300 miles at a steady 60 miles per hour. It burns 20 litres of diesel per 100 km. Diesel costs 1.50 dollars per litre. The driver's wage is 25 dollars per hour. Taking 1 mile to be exactly 1.6 km, what is the combined cost of the diesel and the driver's wage for the trip, in dollars? Answer with digits only, rounded up to the next ten."#,
        r#"The amounts of oats, barley and wheat in a granary are in the ratio 3 : 2 : 6. After 4 tonnes of oats are added and 4 tonnes of barley and 37 tonnes of wheat are removed, the amounts of oats, barley and wheat are in the ratio 8 : 4 : 7. How many tonnes of grain (all three kinds together) were in the granary at first? Answer in words."#,
        r#"A 40-litre drum contains a cleaning mix that is 25% detergent and 75% water. Ten litres of the mix are poured out and replaced with ten litres of a mix that is 65% detergent; the drum is shaken well. Then eight litres are poured out and replaced with eight litres of water. What percentage of the mix in the drum is detergent now? Give the number to the nearest ten."#,
    ]);
}

#[test]
fn kinds_by_price_are_read_from_their_data() {
    answers(&[
        (
            r#"Hi team, quick reconciliation for the theatre. Last week 133 seats went through the system for a total of $2764. A matinee seat brings in $21, an evening seat $20 and a gala seat $24. According to Dana, evening seats came out at 7 above four times gala seats. Could someone let me have the split across the three seat types? A JSON object is fine, with keys "matinee", "evening" and "gala" and integers as values. No commentary please."#,
            r#"{"matinee":16,"evening":95,"gala":22}"#,
        ),
        (
            r#"Stock query from the furniture outlet. 164 items left the warehouse in March, bringing in $2627. Desks sell at $3, chairs at $23, lamps at $22. 9 more desks than chairs left the warehouse. What are the quantities for each item? Respond with JSON only, keys "desk", "chair", "lamp"."#,
            r#"{"desk":54,"chair":45,"lamp":65}"#,
        ),
        (
            r#"A balloon man sold 168 balloons at the harbour and counted $2730 that evening. His red balloons went for $17, his blue ones for $19 and his white ones for $13. The red and white balloons together numbered 101. How many balloons of each colour did he sell? Reply with just a JSON object, keys "red", "blue" and "white", integer values."#,
            r#"{"red":36,"blue":67,"white":65}"#,
        ),
        (
            r#"| pass | price |
|---|---|
| bronze | $14 |
| silver | $23 |
| gold | $17 |

A festival sold 224 passes and received $3763. Two times the number of bronze passes is 3 more than the number of gold passes. How many passes of each colour were sold? Output a JSON object with integer values under the keys "bronze", "silver" and "gold" and nothing besides."#,
            r#"{"bronze":67,"silver":26,"gold":131}"#,
        ),
        (
            r#"In one afternoon a flower barrow cleared 110 stems, for which it received $1540 in all. Lilies were $11 a stem, orchids $17 a stem and daisies $15 a stem. For every orchid sold there were four daisies sold. How many stems of each flower were cleared? Your reply must consist solely of a JSON object with keys "lilies", "orchids" and "daisies"."#,
            r#"{"lilies":35,"orchids":15,"daisies":60}"#,
        ),
        (
            r#"A shop sold 20 pens of three kinds: red at $1, blue at $2 and green at $5. The takings were exactly $64. It sold two more red pens than blue pens. How many of each kind were sold? Give a JSON object with keys "red", "blue" and "green"."#,
            r#"{"red":6,"blue":4,"green":10}"#,
        ),
    ]);
}

#[test]
fn kinds_by_price_defer_on_what_the_data_does_not_settle() {
    defers(&[
        r#"A shop sold 20 pens of three kinds: red at $1, blue at $2 and green at $5. Costs came to $64. It sold two more red pens than blue pens. How many of each kind were sold? Give a JSON object with keys "red", "blue" and "green"."#,
        r#"A shop sold 20 pens of three kinds: red at $1, blue at $2 and green at $5. The takings were exactly $64, tips included. It sold two more red pens than blue pens. How many of each kind were sold? Give a JSON object with keys "red", "blue" and "green"."#,
        r#"A shop sold 20 pens of three kinds: red at $1, blue at $2 and green at $5. The takings were exactly $64. It sold two more red pens than blue pens. A pupil pocketed a blue pen. How many of each kind were sold? Give a JSON object with keys "red", "blue" and "green"."#,
        r#"A shop sold 20 pens of three kinds: red at $1, blue at $2 and green at $5. The takings were exactly $64. It sold two more red pens than pencils. How many of each kind were sold? Give a JSON object with keys "red", "blue" and "green"."#,
        r#"A shop sold 20 pens of three kinds: red at $1, blue at $2 and green at $5. The takings were exactly $64. It sold two more red pens than blue pens. How many of each kind were left? Give a JSON object with keys "red", "blue" and "green"."#,
        r#"A shop sold 20 pens of three kinds: red at $1, blue at about $2 and green at $5. The takings were exactly $64. It sold two more red pens than blue pens. How many of each kind were sold? Give a JSON object with keys "red", "blue" and "green"."#,
    ]);
}

#[test]
fn kinds_by_weight_are_read_from_their_data() {
    answers(&[
        (
            r#"Loading note: the truck has 24 pallets on it. Pallets come in at 8 kg, 10 kg or 15 kg, and we have at least one of each on this load. Gross pallet weight is 297 kg. The 15 kg pallets outnumber the 10 kg ones. For the manifest I need the number of 8 kg pallets. Digits only, thanks."#,
            r#"4"#,
        ),
        (
            r#"For the audit: 20 gold bars sit in the vault, each weighing 7 oz, 11 oz or 15 oz. All three weights are in the vault. The bars weigh 284 oz combined, and the vault holds more bars of 15 oz than of 11 oz. State how many 15 oz bars there are, in digits only."#,
            r#"17"#,
        ),
        (
            r#"The giant strung 37 stones on a rope, and each stone weighed 12 kg, 14 kg or 19 kg. No kind was left out. Altogether the stones weighed 536 kg. He had used fewer of the 14 kg stones than of the 19 kg stones. How many 12 kg stones hung on the rope? Reply with digits only."#,
            r#"21"#,
        ),
        (
            r#"Find how many 9 kg blocks there are.
1. The blocks weigh 9 kg, 15 kg or 16 kg each.
2. There is a minimum of one block of each weight.
3. There are 26 blocks.
4. They weigh 349 kg in total.
5. The 16 kg blocks are more plentiful than the 15 kg blocks.
Digits only."#,
            r#"9"#,
        ),
        (
            r#"How many of the 27 fish in a tank weigh 2 g, if every fish weighs 2 g, 3 g or 13 g, all three weights occur, the fish weigh 286 g together, and the 13 g fish outnumber the 3 g fish? Digits only."#,
            r#"5"#,
        ),
        (
            r#"A lift is loaded with 24 crates. Each crate weighs 3 kg, 8 kg or 12 kg, and all three weights are present. The crates weigh 162 kg altogether. There are more 8 kg crates than 12 kg crates. How many 3 kg crates are there? Digits only."#,
            r#"10"#,
        ),
    ]);
}

#[test]
fn kinds_by_weight_defer_on_what_the_data_does_not_settle() {
    defers(&[
        r#"A lift is loaded with 24 crates. Each crate weighs 3 kg, 8 kg or 12 kg, and all three weights are present. The crates weigh 162 kg altogether, lift included. There are more 8 kg crates than 12 kg crates. How many 3 kg crates are there? Digits only."#,
        r#"A lift is loaded with 24 crates. Each crate weighs 3 kg, 8 kg or 12 kg, and all three weights are present. The crates weigh 162 kg altogether. There are more 8 kg crates than 12 kg crates. A porter removes a crate. How many 3 kg crates are there? Digits only."#,
        r#"A lift is loaded with 24 crates. Each crate weighs 3 kg, 8 kg or 12 kg, and all three weights are present. The crates weigh 162 kg altogether. There are more 8 kg crates than 12 kg crates. The heaviest crate breaks. How many 3 kg crates are there? Digits only."#,
        r#"A lift is loaded with 24 crates. Each crate weighs 3 kg, 8 kg or 12 kg, and all three weights are present. The crates weigh 162 kg altogether with their lids. There are more 8 kg crates than 12 kg crates. How many 3 kg crates are there? Digits only."#,
        r#"A lift is loaded with 24 crates. Each crate weighs 3 kg, 8 kg or 12 kg, and all three weights are present. The crates weigh 162 kg altogether. There are more 8 kg crates than 12 kg crates. The scale is faulty. How many 3 kg crates are there? Digits only."#,
    ]);
}

#[test]
fn chained_percentages_are_read_from_their_data() {
    answers(&[
        (
            r#"Hello, a pricing question from the outlet. We put a 50% markup on whatever a rug costs us. In the spring event the marked-up price was cut by 25%. Trade customers got 8% off the event price, and sales tax of 40% was charged on the trade price. One trade customer's invoice came to $840.42. What did the rug cost us, in dollars? Digits only, please."#,
            r#"580"#,
        ),
        (
            r#"Finance is asking what we originally paid for the espresso machine. What I know: it was marked up 10% over what we paid, the marked-up price was discounted by 40% for the anniversary sale, staff got a further 20% off the sale price, and tax at 35% was added to the staff price. The staff member who bought it was charged $463.32. How many dollars did we pay for it? Answer in digits only."#,
            r#"650"#,
        ),
        (
            r#"The saddle hung in the shop at a price 25% higher than its cost to the saddler. On fair day the price fell by 12%. Members of the guild had 20% taken off the fair-day price, and a tax of 50% was laid on the guild price. A guild member handed the saddler $1016.40. What had the saddle cost the saddler, in dollars? Answer with digits only."#,
            r#"770"#,
        ),
        (
            r#"How many dollars did a toyshop pay for a train set, given that it listed the set at 25% above that figure, dropped the list price by 60% in a sale, let teachers have 10% off the sale price, added 8% tax to the teacher's price, and received $148.23 from a teacher? Give digits only."#,
            r#"305"#,
        ),
        (
            r#"An antiques dealer acquires a mirror and attaches a price 40% in excess of what it cost him. When autumn arrives he reduces that price by 20%. A long-standing client is allowed a further 40% off the autumn price, and tax at 35% is levied on the sum the client is asked for. The client's outlay is $158.76. What did the mirror cost the dealer, in dollars? Supply digits only."#,
            r#"175"#,
        ),
        (
            r#"A dealer buys a clock and prices it 50% above cost. In a sale the price is cut by 20%. A collector takes 10% off the reduced price and 20% buyer's premium is then added. The collector pays $2592. What did the clock cost the dealer in dollars? Digits only."#,
            r#"2000"#,
        ),
    ]);
}

#[test]
fn chained_percentages_defer_on_what_the_data_does_not_settle() {
    defers(&[
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members get 10% off the sale price. Tax of 20% is added. A member pays $1296, delivery included. What did the clock cost the shop in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members get 10% off the sale price. Tax of 20% is removed. A member pays $1296. What did the clock cost the shop in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members get 10% off the sale price. Tax of 20% is included in the price. A member pays $1296. What did the clock cost the shop in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members get 10% off the sale price. Tax of 20% is added. A member pays $1296. What profit did the shop make in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members get 10% off the sale price. Tax of 20% is added. A member pays $1296 for two clocks. What did the clock cost the shop in dollars? Digits only."#,
        r#"The wholesale cost of a lamp is 20% below its shelf price. The shelf price is cut by 10% in a sale, to $180. What did the shop pay for the lamp in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by more than 20%. Members get 10% off the sale price. Tax of 20% is added. A member pays $1296. What did the clock cost the shop in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by up to 20%. Members get 10% off the sale price. Tax of 20% is added. A member pays $1296. What did the clock cost the shop in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members get 10% off the sale price, and then sales tax went on top of that. A member pays $1080. What did the clock cost the shop in dollars? Digits only."#,
        r#"A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members then get a further discount on the sale price, and 20% tax is added. A member pays $1440. What did the clock cost the shop in dollars? Digits only."#,
    ]);
}

#[test]
fn mixtures_are_read_from_their_data() {
    answers(&[
        (
            r#"Lab note: vessel A contains 20 litres of buffer that is 5% acid by volume, the rest being water. We withdrew 5 litres and topped up with 5 litres of a 55% acid buffer, then mixed. We next withdrew 4 litres and topped up with 4 litres of water, then mixed again. What is the acid percentage in vessel A now? Number only, please, no % sign."#,
            r#"14"#,
        ),
        (
            r#"Kitchen handover: the drinks dispenser holds 30 litres of squash, 28% of it concentrate and the remainder water. 5 litres were let out and 5 litres of squash at 85% concentrate went in. Once that had been stirred, 2 litres were let out and 2 litres of water went in. By volume, what percent of the dispenser is concentrate at this point? Only the number is needed."#,
            r#"35"#,
        ),
        (
            r#"The monks kept a vat of 50 litres of mead that was 20% honey by volume; all the rest was water. One night a novice drank 20 litres and made up the loss with 20 litres of a mead that was 45% honey. The vat was stirred well. The next night he drank 5 litres and made up the loss with 5 litres of water. What percentage of the vat was honey after the second night? Number only, no percent sign."#,
            r#"27"#,
        ),
        (
            r#"Tank record
Start: 60 litres, 9% dye by volume, rest water
Step 1: remove 10 litres, add 10 litres of 60% dye solution, mix
Step 2: remove 12 litres, add 12 litres of water, mix
What percentage of the tank is dye at the end? Number only."#,
            r#"14"#,
        ),
        (
            r#"A copper contains 150 litres of dye liquor, 45% of which by volume is indigo and the balance water. 65 litres are run off, and in their stead 65 litres of a liquor with 95% indigo are introduced; the copper is thoroughly stirred. Thereafter 69 litres are run off and 69 litres of water introduced instead. What percentage of the liquor in the copper is indigo at the finish? State the number alone."#,
            r#"36"#,
        ),
        (
            r#"A vat holds 200 litres of squash. Water is 40% of it, lime juice the rest. 20 litres are taken out and replaced with 20 litres of a drink that is 90% lime juice. Then 50 litres are taken out and replaced with 50 litres of water. What percentage of the drink is lime juice? Reply with the number only."#,
            r#"47.25"#,
        ),
    ]);
}

#[test]
fn mixtures_defer_on_what_the_data_does_not_settle() {
    defers(&[
        r#"A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres are removed and replaced with 20 litres of a drink that is 90% juice. The tank is topped up with ice. Then 10 litres are removed and replaced with 10 litres of water. What percentage is juice at the end? Number only."#,
        r#"A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres are removed and replaced with 20 litres of a drink that is 90% juice. Then 10 litres are removed and replaced with 10 litres of water. The whole procedure is carried out again. What percentage is juice at the end? Number only."#,
        r#"A tank holds 100 litres of a drink that is 40% juice by weight, the rest water. 20 litres are removed and replaced with 20 litres of a drink that is 90% juice by volume. Then 10 litres are removed and replaced with 10 litres of water. What percentage is juice at the end? Number only."#,
        r#"A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres are removed and replaced with 20 litres of a drink that is 90% juice. Then 10 litres are removed and replaced with 10 litres of water. What percentage of the original juice is left at the end? Number only."#,
        r#"A tank holds 100 litres of squash; the water in it comes to 40%, the juice is the rest. 20 litres are removed and replaced with 20 litres of a drink that is 90% juice. Then 10 litres are removed and replaced with 10 litres of water. What percentage is juice at the end? Number only."#,
        r#"A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres are added and 20 litres of a drink that is 90% juice are added. Then 10 litres are removed and replaced with 10 litres of water. What percentage is juice at the end? Number only."#,
        r#"A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres of water are removed and replaced with 20 litres of a drink that is 90% juice. Then 10 litres are removed and replaced with 10 litres of water. What percentage is juice at the end? Number only."#,
        r#"A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres are removed and replaced with 20 litres of a drink that is 90% juice. Then 10 litres are removed and replaced with 10 litres of lemonade and water. What percentage is juice at the end? Number only."#,
        r#"A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres are moved to a second tank and replaced with 20 litres of a drink that is 90% juice. Then 10 litres are removed from the second tank and replaced with 10 litres of water. What percentage of the second tank is juice at the end? Number only."#,
    ]);
}

#[test]
fn worded_sequences_are_read_from_their_data() {
    answers(&[
        (
            r#"Test data spec: the series begins with 6, 9. For each new entry, sum the previous two entries. Where the sum is even, the new entry is the sum divided by 2; where the sum is odd, the new entry is the sum plus 9. Check values: entry 3 is 24, entry 4 is 42. What is entry 18? Digits only."#,
            r#"4818"#,
        ),
        (
            r#"Ticket: verify sequence generator. Inputs: first value 9, second value 4. Rule: take the last two values and add them; if the result is even, output half of it, and if the result is odd, output the result plus 9. Expected third value 22, expected fourth value 13. What should the 23rd value be? Reply with digits alone."#,
            r#"3896"#,
        ),
        (
            r#"Two numbers, 10 and 6, stand at the head of a scroll. Beneath them each new number is born of the two above it. Their sum is taken; if the sum is even, the new number is half the sum, but if the sum is odd, the new number is the sum plus 5. The third number is thus 8, the fourth 7. What is the 19th number on the scroll? Reply with digits only."#,
            r#"1894"#,
        ),
        (
            r#"Let a1 = 2 and a2 = 4. For n > 2, form the sum of a(n-1) and a(n-2); a(n) equals half that sum if the sum is even and the sum plus 5 if it is odd. Thus a3 = 3 and a4 = 12. Find a16. Digits only."#,
            r#"153"#,
        ),
        (
            r#"In a certain sequence the first term equals 2 and the second equals 9. Let S denote the sum of any two consecutive terms. The term that follows them is S/2 when S is even and S+5 when S is odd. (Accordingly, the third term equals 16 and the fourth 30.) What does the 25th term equal? Digits only."#,
            r#"4608"#,
        ),
    ]);
}

#[test]
fn worded_sequences_defer_on_what_the_data_does_not_settle() {
    defers(&[
        r#"A sequence starts 4, 9. Each later term is the sum of the two terms before it, halved if that sum is even and increased by 3 if it is odd. What is the 12th term after the second? Digits only."#,
        r#"A sequence starts 4, 9. Each later term is the sum of the squares of the two terms before it, halved if that sum is even and increased by 3 if it is odd. What is the 12th term? Digits only."#,
        r#"A sequence starts 4, 9. Each later term is the sum of the two terms before it, halved if that sum is even and increased by 3 if it is odd. What is the 12th new term? Digits only."#,
        r#"A sequence starts 4, 9. Each later term is the sum of the two terms before it, halved if that sum is even and increased by 3 if it is odd. Is the 12th term even? Digits only."#,
        r#"A sequence starts 4, 9. Each later term is the sum of the two terms before it, halved if that sum is even and increased by 3 if it is odd. Every fifth term is skipped. What is the 12th term? Digits only."#,
        r#"A sequence starts 4, 9. Each later term is the sum of the two terms before it, halved if that sum is even and increased by 3 if it is odd. The list is then reversed. What is the 12th term? Digits only."#,
        r#"A sequence has a(1) = 4 and a(2) = 9. For n > 2, form the sum of a(n-1) and twice a(n-2); a(n) equals half that sum if it is even and that sum plus 3 if it is odd. What is a(12)? Digits only."#,
        r#"A sequence starts 4, 9. For each later term add the previous two terms and the position; halve the sum if it is even, otherwise add 3 to it. What is the 12th term? Digits only."#,
        r#"A sequence starts 4, 9. For each later term add the first two terms and the previous one; halve the sum if it is even, otherwise add 3 to it. What is the 12th term? Digits only."#,
        r#"A sequence starts 4, 9. For each later term add the previous two terms. If n is even, halve the sum, and if n is odd add 3 to the sum. The third term is 16 and the fourth term is 28. What is the 12th term? Digits only."#,
        r#"A sequence starts 4, 9. For each later term add the previous two terms. For an even term number, halve the sum; for an odd term number, add 3 to it. The third term is 16. What is the 12th term? Digits only."#,
        r#"A sequence starts 4, 9. For each later term add the previous two terms. When both of them are odd halve the sum, otherwise add 3 to it. The third term is 16 and the fourth term is 28. What is the 12th term? Digits only."#,
        r#"A sequence starts 4, 9. For every later term, add the first two terms; halve the sum if it is even, otherwise add 3 to it. What is the 12th term? Digits only."#,
    ]);
}

#[test]
fn trip_costs_are_read_from_their_data() {
    answers(&[
        (
            r#"Transport costing, please check. The route is 225 miles and the lorry averages exactly 45 miles per hour over it. Diesel consumption is 10 litres per 100 km; diesel is 2.00 euros per litre. Driver cost is 16 euros per hour. Convert at 1 mile = 1.6 km. What is the combined diesel and driver cost in euros? Digits only."#,
            r#"152"#,
        ),
        (
            r#"Quote request: one coach, 160 miles, constant speed of 40 miles per hour. The coach drinks 25 litres of fuel for each 100 km. We buy fuel at 1.75 francs per litre and pay the driver 18 francs for each hour behind the wheel. With a mile counted as exactly 1.6 km, what will fuel and driver cost us together, in francs? Digits only please."#,
            r#"184"#,
        ),
        (
            r#"Marta drove her bread van 150 miles over the hills at a steady 50 miles an hour. The van burned 15 litres of diesel per 100 km. Diesel was 1.75 crowns a litre that day, and Marta earned 12 crowns for each hour at the wheel. Reckon a mile as exactly 1.6 km. What did the diesel and Marta's pay come to in total, in crowns? Reply with digits only."#,
            r#"99"#,
        ),
        (
            r#"Trip sheet
Distance: 225 miles
Speed: 75 miles per hour, constant
Fuel use: 30 litres per 100 km
Fuel price: 1.75 euros per litre
Driver: 18 euros per hour
Conversion: 1 mile = 1.6 km exactly
What is the total cost of fuel and driver in euros? Digits only."#,
            r#"243"#,
        ),
        (
            r#"Leg details: 100 miles; speed held at 40 miles per hour. Vehicle: a tanker using 25 litres per 100 km. Rates: fuel 1.80 pounds a litre; driver 16 pounds an hour. 1 mile counts as 1.6 km exactly. State the total of fuel and driver costs for the leg in pounds, digits only."#,
            r#"112"#,
        ),
    ]);
}

#[test]
fn trip_costs_defer_on_what_the_data_does_not_settle() {
    defers(&[
        r#"A van drives 100 miles at a steady 50 miles per hour, and makes the trip daily. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver for the week, in dollars? Digits only."#,
        r#"A van drives 100 miles at a steady 50 miles per hour. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. A ferry crossing is part of the route. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver, in dollars? Digits only."#,
        r#"A van drives 100 miles at a steady 50 miles per hour. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. The driver takes a break halfway. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver, in dollars? Digits only."#,
        r#"A van drives 100 miles at a steady 50 miles per hour. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver there and back, in dollars? Digits only."#,
        r#"A van drives 100 miles at a steady 50 miles per hour. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. The company pays the fuel only. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver, in dollars? Digits only."#,
        r#"A van drives 100 miles at up to 50 miles per hour. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver, in dollars? Digits only."#,
        r#"A van drives 100 miles at a steady 50 miles per hour, then drives home. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver, in dollars? Digits only."#,
    ]);
}

#[test]
fn changing_ratios_are_read_from_their_data() {
    answers(&[
        (
            r#"Inventory update from the paint store. On Monday our stocks of primer, gloss and varnish stood in the ratio 9 : 12 : 10. Since then 21 litres of primer and 36 litres of gloss have gone out, and 14 litres of varnish have come in. The stocks now stand in the ratio 3 : 3 : 8. What was the total stock in litres on Monday? Digits only."#,
            r#"155"#,
        ),
        (
            r#"Note for the storeroom ledger. Copper, zinc and tin were held in the ratio 10 : 9 : 11 by weight when the month opened. During the month 8 kg of copper and 4 kg of zinc were issued to the foundry and 4 kg of tin was taken into store. When the month closed, copper, zinc and tin were in the ratio 12 : 11 : 14. What total weight, in kg, was in store when the month opened? Reply in digits only."#,
            r#"600"#,
        ),
        (
            r#"In the pirate's chest gold, silver and bronze coins lay in the ratio 3 : 4 : 2. He paid his crew 28 gold coins and 4 silver coins, and won 16 bronze coins at dice. After that the gold, silver and bronze coins were in the ratio 2 : 11 : 10. How many coins were in the chest at the beginning? Reply with digits only."#,
            r#"108"#,
        ),
        (
            r#"How many litres of oil did a garage have to start with, if its light, medium and heavy oils were then in the ratio 12 : 11 : 2, and after 3 litres of light and 10 litres of medium were used and 14 litres of heavy were delivered the ratio became 9 : 8 : 2? Digits only."#,
            r#"550"#,
        ),
        (
            r#"An apothecary holds camphor, borax and alum whose weights are in the ratio 11 : 10 : 2. Having dispensed 25 grams of camphor and 29 grams of borax, and having purchased 5 grams of alum, the apothecary finds the ratio of camphor to borax to alum to be 10 : 7 : 5. How many grams did the three weigh in total originally? Digits only."#,
            r#"115"#,
        ),
    ]);
}

#[test]
fn changing_ratios_defer_on_what_the_data_does_not_settle() {
    defers(&[
        r#"A silo stores wheat, maize and barley in the ratio 12 : 11 : 10 by mass. After 24 tonnes of wheat have been shipped out, 8 tonnes of maize have been shipped out and 12 tonnes of barley have been taken in, the ratio wheat : maize : barley is 6 : 9 : 13. How many tonnes were stored in total? Digits only."#,
        r#"A silo stores wheat, maize and barley in the ratio 12 : 11 : 10 by mass. After 24 tonnes of wheat have been shipped out, 8 tonnes of maize have been shipped out and 12 tonnes of barley have been taken in, the ratio wheat : maize : barley is 6 : 9 : 13. How many gallons were stored in total before these changes? Digits only."#,
        r#"Copper, zinc and tin were held in the ratio 10 : 9 : 11 by weight. Then 8 kg of copper and 4 kg of zinc were issued to the foundry and 4 kg of tin was taken into store, after which the ratio was 13 : 11 : 14. What total weight, in kg, was held at the start? Digits only."#,
        r#"Copper, zinc and tin were held in the ratio 10 : 9 : 11 by weight. Then 8 kg of copper and 6 kg of zinc were issued to the foundry and 4 kg of tin was taken into store, after which the ratio was 12 : 11 : 14. What total weight, in kg, was held at the start? Digits only."#,
        r#"At the end of the week the stocks of copper, zinc and tin were in the ratio 12 : 11 : 14 by weight. 8 kg of copper and 4 kg of zinc were moved and 4 kg of tin was moved. Originally the ratio was 10 : 9 : 11. What total weight, in kg, was held at the start? Digits only."#,
        r#"On Monday the stocks of primer, gloss and varnish stood in the ratio 9 : 12 : 10. Since then 21 litres of primer and 36 litres of gloss have gone out, and 14 litres of varnish have come in. The stocks now stand in the ratio 3 : 3 : 8. What was the total stock in litres later on Monday? Digits only."#,
    ]);
}

/// One question of each kind, from the tests above, with its answer.
const WHOLE: [(&str, &str); 6] = [
    ("A van drives 100 miles at a steady 50 miles per hour. It burns 10 litres of diesel per 100 km. Diesel costs $2 per litre. The driver earns $20 per hour. 1 mile is exactly 1.6 km. What is the total cost of fuel and driver, in dollars? Digits only.", "72"),
    ("A shop prices a clock 50% above cost. In a sale the price is cut by 20%. Members get 10% off the sale price. Tax of 20% is added. A member pays $1296. What did the clock cost the shop in dollars? Digits only.", "1000"),
    ("A tank holds 100 litres of a drink that is 40% juice, the rest water. 20 litres are removed and replaced with 20 litres of a drink that is 90% juice. The tank is stirred well. Then 10 litres are removed and replaced with 10 litres of water. What percentage is juice at the end? Number only.", "45"),
    ("A sequence starts 4, 9. For each later term add the previous two terms; halve the sum if it is even, otherwise add 3 to it. The third term is 16. What is the 5th term? Digits only.", "22"),
    ("A shop sold 20 pens of three kinds: red at $1, blue at $2 and green at $5. The takings were exactly $43. It sold two more red pens than blue pens. How many of each kind were sold? Give a JSON object with keys \"red\", \"blue\" and \"green\".", r#"{"red":9,"blue":7,"green":4}"#),
    ("A stable has hay, oats and straw in the ratio 6 : 4 : 5 by weight. It uses 20 kg of hay and 10 kg of oats and receives 30 kg of straw. The ratio of hay to oats to straw is now 4 : 3 : 8. How many kg of the three did it have at the start? Digits only.", "150"),
];

/// Every place a sentence can stand in, given sentences that end in a stop.
fn with(prompt: &str, extra: &str) -> Vec<String> {
    let mut out = vec![format!("{extra} {prompt}"), format!("{prompt} {extra}")];
    for (at, _) in prompt.match_indices(". ").chain(prompt.match_indices("? ")) {
        let (a, b) = prompt.split_at(at + 2);
        out.push(format!("{a}{extra} {b}"));
    }
    out
}

#[test]
fn a_plain_sentence_that_changes_the_question_is_not_passed_over() {
    let changes = [
        "One of them was broken on the way.",
        "The second line is a misprint.",
        "All of that was then undone.",
        "Whoever wrote this mixed up two of the names.",
        "The rest had gone by morning.",
        "It went on like this for a week.",
        "Sell the rest.",
        "Now remove the first.",
        "The names were swapped by mistake.",
        "The stocks ran out.",
        "Then the same again.",
        "Halve whatever comes out.",
        "The three kinds are mixed up.",
        "The price went down by 10% the week after.",
    ];
    for (prompt, _) in WHOLE {
        for change in changes {
            for text in with(prompt, change) {
                assert_eq!(solve(&text), None, "{text}");
            }
        }
    }
}

#[test]
fn a_clause_that_changes_the_question_is_not_passed_over() {
    let changes = [
        "the first of them was later returned",
        "the driver has a helper",
        "a thief came in the night",
        "the rest was lost",
        "there is a catch",
        "half of it is left out",
        "the labels were switched",
    ];
    for (prompt, _) in WHOLE {
        for (at, _) in prompt.match_indices(". ").chain(prompt.match_indices("? ")) {
            let (a, b) = prompt.split_at(at);
            for change in changes {
                for text in [
                    format!("{a}; {change}{b}"),
                    format!("{a}, and {change}{b}"),
                    format!("{a} ({change}){b}"),
                ] {
                    assert_eq!(solve(&text), None, "{text}");
                }
            }
        }
    }
}

#[test]
fn an_order_beside_the_reply_form_is_not_passed_over() {
    let (prompt, _) = WHOLE[4];
    for order in [
        "add one to the answer",
        "add this to the last",
        "swap the last two",
    ] {
        let text = format!("{}; {order}.", prompt.trim_end_matches('.'));
        assert_eq!(solve(&text), None, "{text}");
    }
    for (prompt, _) in WHOLE {
        for change in ["a pound is handed back", "everything else is given out"] {
            let text = format!("{}, and {change}.", prompt.trim_end_matches('.'));
            assert_eq!(solve(&text), None, "{text}");
        }
    }
}

#[test]
fn a_line_that_sets_the_scene_is_no_obstacle() {
    answers(&WHOLE);
    let scenes = [
        "Please help me with a question.",
        "Hello, I need help with my homework.",
        "Here are the facts.",
        "I'm working on a problem from our teacher.",
    ];
    for (prompt, want) in WHOLE {
        for scene in scenes {
            let text = format!("{scene} {prompt}");
            assert_eq!(solve(&text).as_deref(), Some(want), "{text}");
        }
    }
}

#[test]
fn a_comparison_without_a_number_is_data() {
    let (prompt, _) = WHOLE[4];
    let told = "It sold two more red pens than blue pens.";
    for (other, want) in [
        (
            "The number of blue pens was half the number of red pens.",
            r#"{"red":10,"blue":5,"green":5}"#,
        ),
        (
            "There were twice as many red pens as blue pens.",
            r#"{"red":10,"blue":5,"green":5}"#,
        ),
    ] {
        let text = prompt.replace(told, other).replace("$43", "$45");
        assert_eq!(solve(&text).as_deref(), Some(want), "{text}");
    }
    // Compared with something the text does not know.
    let text = prompt.replace(
        "Give a JSON",
        "There were twice as many red pens as pencils. Give a JSON",
    );
    assert_eq!(solve(&text), None);
}
