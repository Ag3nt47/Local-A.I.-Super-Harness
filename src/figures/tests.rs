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
