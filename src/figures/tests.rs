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

/// Both the whole reader and the reader that works clause by clause alone.
fn reads(cases: &[(&str, &str)]) {
    for (prompt, want) in cases {
        assert_eq!(solve(prompt).as_deref(), Some(*want), "{prompt}");
        let loose = super::answers(prompt).and_then(|both| both.1);
        assert_eq!(loose.as_deref(), Some(*want), "{prompt}");
    }
}

#[test]
fn counts_of_kinds_are_read_in_other_words() {
    reads(&[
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
    reads(&[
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
    reads(&[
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
    reads(&[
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
    reads(&[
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
    reads(&[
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
