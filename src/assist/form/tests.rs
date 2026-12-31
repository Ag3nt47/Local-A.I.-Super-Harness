use super::super::{offer, Lanes, Outcome, Reply, Text};
use super::*;
use Form::*;

fn letters(set: &str) -> Form {
    Letter(set.chars().collect())
}

/// Stories that name shapes and numbers without asking for them.
const STORIES: [&str; 3] = [
    "A kiln fires 14 pots an hour and rests on Mondays. How much does it fire in 3 days?",
    "The log below lists each lamp once, in the order it was lit.\nlamp,hour\nred,4\nblue,9\n\nWhat comes out?",
    "What does this print?\n\n```python\ndef only(x):\n    return x  # reply in JSON\nprint(only(3))\n```",
];

#[test]
fn the_reply_form_is_read_wherever_it_stands() {
    let forms = [
        ("Reply with digits only.", Integer),
        ("Answer in digits only, please.", Integer),
        ("Digits only.", Integer),
        ("Just the digits, nothing else.", Integer),
        ("Return only the integer.", Integer),
        ("Respond with a single integer and no explanation.", Integer),
        ("Answer with a whole number and nothing else.", Integer),
        ("Give the result as an integer only.", Integer),
        ("Reply with the number only.", Number),
        ("Give just the number.", Number),
        ("Answer with a number alone, no units.", Number),
        ("Just the total, please.", Number),
        ("The number alone is enough.", Number),
        ("I only need the total.", Number),
        ("Report the percentage only, with no percent sign.", Number),
        ("Send back only the count and no other text.", Number),
        (
            "Reply with the amount to two decimal places, no currency sign.",
            Decimal(2),
        ),
        ("Give only the number, with 1 decimal place.", Decimal(1)),
        (
            "Answer with exactly three decimals and nothing else.",
            Decimal(3),
        ),
        (
            "Reply with a number with two digits after the decimal point.",
            Decimal(2),
        ),
        ("Answer with a fraction in lowest terms only.", Fraction),
        (
            "Reply with a reduced fraction, a/b, and no words.",
            Fraction,
        ),
        ("Give the chance as a fraction and nothing more.", Fraction),
        ("Answer yes or no.", YesNo),
        ("Reply only yes or no.", YesNo),
        ("Just say yes or no.", YesNo),
        ("Reply with \"yes\" or \"no\" and no explanation.", YesNo),
        ("Reply as HH:MM only.", Clock),
        ("Use HH:MM and nothing else.", Clock),
        ("Give the time in 24-hour HH:MM form, nothing else.", Clock),
        ("Answer in the format HH:MM.", Clock),
        (
            "Write the clock time as HH:MM:SS, with no other text.",
            ClockSeconds,
        ),
        ("Reply with the date only, as YYYY-MM-DD.", Date),
        ("Write it as YYYY-MM-DD.", Date),
        ("Answer with a JSON array only.", Array),
        ("JSON array only.", Array),
        ("Reply with a JSON list of the names, nothing else.", Array),
        ("Return the names as a JSON array.", Array),
        (
            "Please send back the list in JSON and no other text.",
            Array,
        ),
        ("Reply in JSON, just the array.", Array),
        ("As a JSON array, give the lamps that are still lit.", Array),
        ("Return nothing but a JSON array of strings.", Array),
        (
            "Name the lamps as a JSON array. Send the array only.",
            Array,
        ),
        ("Reply with a JSON object and nothing else.", Object),
        (
            "Answer with only a JSON object {\"red\": hours, \"blue\": hours}.",
            Object,
        ),
        ("Turn the log into a JSON object from lamp to hour.", Object),
        (
            "Give both counts in a JSON object, and reply with that object only.",
            Object,
        ),
        ("Reply with a JSON object whose values are lists.", Object),
        ("Reply with JSON only.", Json),
        ("Send only the JSON, please.", Json),
        ("Answer as JSON and add nothing.", Json),
        ("Reply with the colour only.", Line),
        ("Give just the name of the lamp.", Line),
        ("Answer with one word.", Line),
        ("Return only the updated line.", Line),
        ("Just the surname, please.", Line),
        ("Reply with that line and nothing else.", Line),
        ("Answer only red, blue or green.", Line),
        (
            "Reply with the two numbers separated by a space, nothing else.",
            Line,
        ),
        (
            "Reply with the lamp's name and the hour, nothing else.",
            Line,
        ),
        ("Reply only with the opening hours as HH:MM-HH:MM.", Line),
        (
            "Reply with the weekday and time only, like Friday 08:15.",
            Line,
        ),
        ("Give the date only, as DD.MM.YYYY.", Line),
        ("Give only the price, with the dollar sign.", Line),
        ("Reply with the number only, or the word never.", Line),
        ("Reply with A, C or D only.", Line),
    ];
    assert!(forms.len() >= 60);
    for (ask, form) in forms {
        for story in STORIES {
            for task in [
                format!("{story}\n\n{ask}"),
                format!("{ask}\n\n{story}"),
                format!("Have a look at this. {ask} Thanks in advance!\n{story}"),
            ] {
                assert_eq!(read(&task).as_ref(), Some(&form), "{task}");
            }
        }
    }
}

#[test]
fn a_letter_needs_its_options() {
    let list = "Which knot holds?\nA) bowline\nB) granny\nC) slip\n\n";
    for ask in [
        "Reply with the letter only.",
        "Just the letter.",
        "One letter is enough.",
        "Answer with A, B or C.",
        "Give only the letter of the right option.",
    ] {
        assert_eq!(read(&format!("{list}{ask}")), Some(letters("ABC")), "{ask}");
    }
    assert_eq!(
        read("Does it hold? Answer with A or B only."),
        Some(letters("AB"))
    );
    for ask in [
        "Which letters fit? Reply with the letters only.",
        "Reply with the letters of all that apply, nothing else.",
        "Reply with the letter and the name of the knot only.",
        "Reply with the name of the knot only.",
    ] {
        assert_eq!(read(&format!("{list}{ask}")), Some(Line), "{ask}");
    }
    assert_eq!(read("Which quay? Give only the quay letter."), Some(Line));
    assert_eq!(read(&format!("{list}Which one is it?")), None);
}

#[test]
fn an_unclear_form_is_left_alone() {
    for task in [
        "",
        "Hi! How was your day?",
        "I was only joking, just ignore me.",
        "Reply to this mail politely and keep it warm.",
        "What is the tallest hill in Wales?",
        "Only adults may ride. Each ride takes a single coin. Who can ride?",
        // An explanation is wanted.
        "How many tiles fit? Reply with the number only, then explain how you got it.",
        "Give just the total and show your work.",
        "Why does the bell ring twice?",
        "Solve it step by step. Digits only at the end.",
        "Describe the harbour in one word only.",
        // Two forms.
        "Reply with a whole number only. Reply as HH:MM.",
        "Answer with a JSON array. Answer with a fraction only.",
        "Reply with JSON or with a single number.",
        "Reply with a JSON array. Then reply with a JSON object.",
        "Answer yes or no. Answer with digits only.",
        // Free text, code and other layouts.
        "List the steps to descale a kettle.",
        "Give only the steps, nothing else.",
        "Write a poem about rain, just one stanza of a poem.",
        "Write an essay on canals and nothing else.",
        "Return only the corrected code.",
        "Reply with the SQL query only.",
        "Reply with only CSV.",
        "Answer with a Markdown table only.",
        "Give the names only, one per line.",
        "Reply only in French.",
        "Reply with two JSON objects.",
        "Reply with the word only, in quotes.",
        "Give me just the gist of this article: Rivers rise in spring.",
        "Give me only three ideas for a birthday party.",
        "Write a function that returns only the even numbers.",
        "Write only the function body.",
        "Write a commit message only, nothing else.",
        "Fix the bug and return only the fixed file.",
        "I want a plan for a week in Rome, just the outline.",
        "Give an example of a JSON object.",
        "Convert this JSON array to CSV only.",
        // Shapes of the data or of a program.
        "The service returns a JSON object. Is it slow?",
        "The input is a JSON array of readings. How would you store it?",
        "Times are written as HH:MM. When does the shop open?",
        "What is wrong here?\n\n```python\n# reply with digits only\nprint('digits only')\n```",
        "What is wrong here?\n    return 'answer with digits only'\n    print(x)",
        "She wrote \"please reply with digits only to this number\" on the card. What did she mean?",
        "Spec: `merge` takes integer pairs. Return the merged pairs in order. Is it right?",
    ] {
        assert_eq!(read(task), None, "{task}");
    }
}

#[test]
fn the_shape_of_the_data_is_not_the_form() {
    for (task, form) in [
        ("Read the JSON below and reply with the number of keys only.\n{\"a\": 1}", Number),
        ("Count the objects in the JSON array and reply with the number alone.", Number),
        ("Give the missing JSON key only.", Line),
        ("Send only the invoice number.", Line),
        ("List the words without vowels as a JSON array and nothing else.", Array),
        ("If nothing fits, answer none. Otherwise reply with the number only.", Line),
        ("In this JSON, which key is longest? Reply with the key only.", Line),
        ("The list is in berth order. The service prints a JSON array. Reply with only the JSON object.", Object),
        ("Prices are rounded to the cent. Reply with digits only.", Number),
        ("Write dates as YYYY-MM-DD only. Reply with a JSON array of the new names.", Array),
    ] {
        assert_eq!(read(task), Some(form), "{task}");
    }
}

#[test]
fn a_reply_is_unwrapped_only_when_nothing_is_lost() {
    let abc = || letters("ABC");
    for (reply, form, bare) in [
        ("B", abc(), "B"),
        (" b\n", abc(), "B"),
        ("B.", abc(), "B"),
        ("(B)", abc(), "B"),
        ("**B**", abc(), "B"),
        ("B) a round turn", abc(), "B"),
        ("**B)** a round turn", abc(), "B"),
        ("B) x.lower() in seen", abc(), "B"),
        ("The correct answer is B", abc(), "B"),
        ("The correct answer is (B).", abc(), "B"),
        ("Answer: B", abc(), "B"),
        ("42", Integer, "42"),
        ("**42**", Integer, "42"),
        ("```\n42\n```", Integer, "42"),
        ("`-7`.", Integer, "-7"),
        ("The answer is 42.", Integer, "42"),
        ("<think>six sevens\n\n</think>\n\n42", Integer, "42"),
        ("\"3.50\"", Decimal(2), "3.50"),
        ("3 / 8", Fraction, "3/8"),
        ("Yes.", YesNo, "Yes"),
        ("'07:45'", Clock, "07:45"),
        ("`2031-02-09`", Date, "2031-02-09"),
        ("```text\nash 4\n```", Line, "ash 4"),
        ("\"ash\"", Line, "\"ash\""),
        ("```json\n[1, 2.50]\n```", Array, "[1, 2.50]"),
        ("Here is the array:\n\n[1, 2]", Array, "[1, 2]"),
        (
            "The result is: {\"b\":1, \"a\":2}.",
            Object,
            "{\"b\":1, \"a\":2}",
        ),
        (
            "Sure! Here is the JSON object:\n```json\n{\n  \"b\": 1\n}\n```\n",
            Json,
            "{\n  \"b\": 1\n}",
        ),
    ] {
        assert_eq!(
            form.bare(reply).as_deref(),
            Some(bare),
            "{reply:?} {form:?}"
        );
        assert_eq!(form.bare(bare).as_deref(), Some(bare), "{bare:?} twice");
    }
    for (reply, form) in [
        ("", Line),
        ("A or B", abc()),
        ("B is wrong", abc()),
        ("B, but C also works", abc()),
        ("B) a knot\nC) a hitch", abc()),
        ("B) this one is wrong", abc()),
        ("A close call", abc()),
        ("D", abc()),
        ("The answer is not B", abc()),
        ("<think>B", abc()),
        ("There are 42 boats.", Integer),
        ("42 boats", Integer),
        ("42.0", Integer),
        ("1,204", Integer),
        ("6 * 7 = 42", Number),
        ("$3.50", Decimal(2)),
        ("3.5", Decimal(2)),
        ("0.375", Fraction),
        ("Yes, it does", YesNo),
        ("7:45", Clock),
        ("07:45:10", Clock),
        ("9 February 2031", Date),
        ("2031-13-09", Date),
        ("ash\n\nIt is the first name.", Line),
        ("[1] [2]", Array),
        ("[1]\n[2]", Array),
        ("First [1], then\n[2]", Array),
        ("It is not [1, 2] at all", Array),
        ("[1, 2]\n\nWait, that is wrong.", Array),
        ("[1, 2", Array),
        ("['ash']", Array),
        ("{\"a\": 1}", Array),
        ("[1]", Object),
    ] {
        assert_eq!(form.bare(reply), None, "{reply:?} {form:?}");
    }
}

#[test]
fn a_computed_value_is_shown_in_the_form() {
    for (value, json, form, shown) in [
        ("55.0", true, Integer, "55"),
        ("55\n", false, Integer, "55"),
        ("-0.0", true, Integer, "0"),
        ("\"0416\"", true, Integer, "0416"),
        ("55.0", true, Number, "55.0"),
        ("12", true, Decimal(2), "12.00"),
        ("12.5", true, Decimal(2), "12.50"),
        ("12.500", false, Decimal(2), "12.50"),
        ("\"128.50\"", true, Decimal(2), "128.50"),
        ("-0.5", true, Decimal(1), "-0.5"),
        ("\"3/8\"", true, Fraction, "3/8"),
        ("\"07:45\"", true, Clock, "07:45"),
        ("07:45:09", false, ClockSeconds, "07:45:09"),
        ("\"2031-02-09\"", true, Date, "2031-02-09"),
        ("\"b\"", true, letters("AB"), "B"),
        ("\"no\"", true, YesNo, "no"),
        ("\"ash 4\"", true, Line, "ash 4"),
        ("true", true, Line, "true"),
        ("[128.50, \"a\"]", false, Array, "[128.50, \"a\"]"),
        ("{\"b\":1,\"a\":2}", true, Object, "{\"b\":1,\"a\":2}"),
        ("[1]", true, Json, "[1]"),
    ] {
        assert_eq!(
            form.show(value, json).as_deref(),
            Some(shown),
            "{value} {form:?}"
        );
        let again = form.show(shown, false);
        assert_eq!(again.as_deref(), Some(shown), "{shown} twice");
    }
    for (value, json, form) in [
        ("55.5", true, Integer),
        ("55 boats", false, Integer),
        ("1e3", true, Integer),
        ("12.345", true, Decimal(2)),
        ("0.30000000000000004", true, Decimal(1)),
        ("0.375", true, Fraction),
        ("3/0", false, Fraction),
        ("7:45", false, Clock),
        ("true", true, YesNo),
        ("\"C\"", true, letters("AB")),
        ("null", true, Line),
        ("[1]", true, Line),
        ("1\n2", false, Line),
        ("\"1\\n2\"", true, Line),
        (" \n", false, Line),
        ("(1, 2)", false, Array),
        ("['ash']", false, Array),
        ("\"[1]\"", true, Array),
        ("[1]", true, Object),
    ] {
        assert_eq!(form.show(value, json), None, "{value} {form:?}");
    }
}

#[test]
fn reading_twice_gives_the_same() {
    let odd = "Größe “x”: reply with digits only — nein, HH:MM!\n```\n| ñ | {\"é\": [1,\n\
               A) ½\nB) \u{1f600} or JSON, e.g. ```json\n[\"\u{1f600}\"]``` </think> **B)** `7`; why? 3 / 4.";
    let forms = [
        letters("AB"),
        YesNo,
        Integer,
        Number,
        Decimal(200),
        Fraction,
        Clock,
        ClockSeconds,
        Date,
        Line,
        Array,
        Object,
        Json,
    ];
    let cuts = || (0..=odd.len()).filter(|at| odd.is_char_boundary(*at));
    for text in cuts().flat_map(|at| [&odd[..at], &odd[at..]]) {
        assert_eq!(read(text), read(text));
        for form in &forms {
            for value in [
                form.bare(text),
                form.show(text, false),
                form.show(text, true),
            ]
            .into_iter()
            .flatten()
            {
                assert!(form.fits(&value), "{value:?} {form:?}");
            }
        }
    }
}

#[test]
fn a_cut_reply_is_kept_and_a_whole_one_is_unwrapped() {
    let lanes = Lanes {
        form: true,
        ..Lanes::default()
    };
    let task = "How many oars do six boats need? Reply with the whole number only.";
    let finish = |text: &str, cut: bool| {
        let ask = offer(task, lanes, Some(8)).unwrap();
        assert!(matches!(&ask.text, Text::After(t) if t == "\nAnswer only. No explanation."));
        assert_eq!((ask.lane, ask.stop.len(), ask.tokens), ("form", 0, None));
        (ask.finish)(&Reply { text, cut })
    };
    assert_eq!(finish("**12**", false), Outcome::Shaped("12".into()));
    assert_eq!(finish("**12**", true), Outcome::Kept);
    assert_eq!(finish("12", false), Outcome::Kept);
    assert_eq!(finish("Twelve oars.", false), Outcome::Kept);
    assert!(offer("Tell me about oars.", lanes, None).is_none());
}

#[test]
fn json_is_asked_for_on_one_line() {
    for form in [Array, Object, Json] {
        assert_eq!(
            form.reminder(),
            "\nAnswer with the JSON only, on one line. No explanation, no code fence."
        );
    }
}

#[test]
fn a_line_that_a_program_printed_keeps_its_marks() {
    for line in ["*****", "**3**", "`x`", "\"ash\"", "* * *"] {
        assert_eq!(Line.bare(line).as_deref(), Some(line));
        let fenced = format!("```\n{line}\n```");
        assert_eq!(Line.bare(&fenced).as_deref(), Some(line));
    }
    let task = "What does this program print?\n\n```python\nprint('*' * 5)\n```\n\nReply with the printed line only.";
    assert_eq!(finished(task, "*****"), Outcome::Kept);
}

/// What the client gets for a whole reply when only this lane is on.
fn finished(task: &str, text: &str) -> Outcome {
    let lanes = Lanes {
        form: true,
        ..Lanes::default()
    };
    (offer(task, lanes, None).unwrap().finish)(&Reply { text, cut: false })
}

#[test]
fn json_beside_other_content_is_not_the_answer() {
    let script = "```python\nimport csv, json, sys\nt = dict()\nprint(json.dumps(t))\n```\n\n";
    for reply in [
        &format!("{script}Example output:\n\n{{\"ann\": 3, \"bo\": 5}}\n"),
        &format!("{script}{{\"ann\": 3, \"bo\": 5}}"),
        "The input is:\n[3, 1, 2]\n\nSorted, that is 1, 2, 3.",
        "The input is:\n[3, 1, 2]",
        "[1, 2]\n\nis the input; the answer is 5",
        "Not this:\n[1, 2]\n",
        "For example:\n[1, 2]",
        "This is the list in the question:\n[1, 2]",
        "The list without the removed ones:\n[1, 2]",
        "The list of inputs:\n[1, 2]",
        "Here is the list with the duplicates:\n[1, 2]",
        "Here is the array you gave me:\n[1, 2]",
        "Here is the list, but not in order:\n[1, 2]",
        "```json\n[1, 2]\n```\n\nSorted the other way it is 2, 1.",
    ] {
        for form in [Array, Object, Json] {
            assert_eq!(form.bare(reply), None, "{reply:?} {form:?}");
        }
    }
    for lead in [
        "Here is the JSON array:",
        "Here's the final list of names in order:",
        "Certainly! The answer is:",
        "**Answer:**",
        "Result:",
        "json",
    ] {
        let reply = format!("{lead}\n\n[1, 2]");
        assert_eq!(Array.bare(&reply).as_deref(), Some("[1, 2]"), "{lead}");
    }
}

#[test]
fn a_letter_that_the_reply_rejects_is_not_chosen() {
    for reply in [
        "A) bowline is not the answer",
        "A) is false.",
        "A) cannot hold, so it must be the slip",
        "A. Bowline is eliminated because it slips.",
        "a) no\nthe answer is b",
        "A) bowline\nthe answer is option b",
        "A: no, it slips. It is b.",
        "A) bowline can't be it",
        "A) bowline\n\nIt slips.",
        "A) bowline or b",
        "A) is out",
        "A) bowline is out",
        "A) neither",
        "A) bowline is unsafe",
        "A) bowline, hmm, c)",
    ] {
        assert_eq!(letters("ABC").bare(reply), None, "{reply:?}");
    }
}

#[test]
fn a_letter_with_more_than_its_own_option_is_kept() {
    let task = "Which one is safe?\nA) the bowline\nB) neither one, so do not\n   climb\nC) `x` is not in seen\nD) slip\n\nReply with the letter only.";
    for (reply, letter) in [
        ("A) the bowline", "A"),
        ("The answer is **A) The bowline.**", "A"),
        ("**d)** slip", "D"),
        ("C. x is not in seen", "C"),
        ("(D)", "D"),
    ] {
        assert_eq!(
            finished(task, reply),
            Outcome::Shaped(letter.into()),
            "{reply}"
        );
    }
    for reply in [
        "A) the bowline slips",
        "A) slip",
        "A. That one fails",
        "B) neither one",
        "D",
    ] {
        assert_eq!(finished(task, reply), Outcome::Kept, "{reply}");
    }
}

#[test]
fn a_request_for_code_has_no_form() {
    for task in [
        "Write a Python function that parses a log line. Return the result as a JSON object.",
        "Build a Flask endpoint for user signup. Return errors as JSON.",
        "Can you help me write a Go handler? It takes an id. Return the user as JSON and a 404 if missing.",
        "Design a REST API for a library. Respond with JSON for every route.",
        "Write a function that counts vowels. Return just the count.",
        "Implement binary search in Rust. Return the index as an integer only.",
        "Implement a function merge(a, b) in Python. Return only the merged list.",
        "Write a Python script that reads a CSV of orders and totals them per customer. Print the totals as a JSON object.",
        "I need a small CLI tool for renaming photos. Print the new names as a JSON array.",
        "I'm building a web service in Kotlin. Reply with JSON only on errors.",
        "How would you write a parser for dates? Return only the date.",
        "Please add a method `total()` to the class. It should return only the integer.",
        "Create two unit tests for the parser. Output the integer only.",
        "Write code to sort the names. Reply with a JSON array.",
        "Write a haiku generator in JavaScript. Return the poem as a JSON array.",
        "Write a Python one-liner that reverses a string. Return only the reversed string.",
        "Give me a function in Python for primes. Return a JSON array.",
        "Show me how to parse dates in Go. Return the date only.",
        "Python function to sum a list. Return the sum only.",
        "Set up an Express route for login. Respond with JSON only.",
        "Could you code up a calculator? Output the result only.",
        "The handler crashes. Respond with JSON on errors.",
    ] {
        assert_eq!(read(task), None, "{task}");
    }
    // The question is about a program, or the word means something else.
    for (task, form) in [
        (
            "Ann ran a script that prints a word. Reply with the word only.",
            Line,
        ),
        (
            "What does the function return? Reply with the integer only.",
            Integer,
        ),
        ("Write the output of the program as a JSON array.", Array),
        ("Plan a route for the van. Reply with a JSON array.", Array),
        (
            "Which function is never called? Give me its name only.",
            Line,
        ),
        (
            "Write the value that the loop leaves in Python. Reply with the integer only.",
            Integer,
        ),
        (
            "Create a class timetable for the four pupils. Reply with a JSON object only.",
            Object,
        ),
    ] {
        assert_eq!(read(task), Some(form), "{task}");
    }
}

#[test]
fn only_in_the_subject_does_not_limit_the_reply() {
    for task in [
        "Give me a recipe that uses only eggs and flour.",
        "I only need the basics of photosynthesis.",
        "Tell me about the only king of Hawaii who visited Japan.",
        "How do I make my dog give the ball back? He will only give it to the neighbour.",
        "Help me name my bakery. Give me just a few options.",
        "Give me a list of only the best books about Rome.",
        "Review my essay. Just the grammar, please.",
        "Rewrite this so it sounds friendlier: Send me the report only when it is done.",
        "Rewrite this so it sounds friendlier:\nReply with the date only.",
        "My uncle is odd. He would only answer with a nod. Is that rude?",
        "Tell me the story of the only woman on the crew.",
        "Give me a plan for a garden with just one tree.",
        "I need a total change of scenery.",
        "I need a number of ideas for a party.",
        "Suggest a hike. I just want a quiet walk.",
        "I only want the best for my cat. What should it eat?",
        "Teach me knots. Give me just the basics.",
        "I just need a day off. Any ideas?",
    ] {
        assert_eq!(read(task), None, "{task}");
    }
    for task in [
        "Which lamp went out? Give me only its name.",
        "Which lamp went out? I only need the lamp's name.",
        "Which town is it? The name alone, please.",
        "Which town is it? Give the town and nothing else.",
        "Which town is it? Tell me the town, no explanation.",
        "Which way does it turn? Say only left, right or neither.",
        "The rope is too short. Return just the corrected knot table entry.",
    ] {
        assert_eq!(read(task), Some(Line), "{task}");
    }
}

#[test]
fn a_time_and_a_date_have_to_exist() {
    for (value, form) in [
        ("99:15", Clock),
        ("24:00", Clock),
        ("24:00:00", ClockSeconds),
        ("2031-02-31", Date),
        ("2031-02-29", Date),
        ("2100-02-29", Date),
        ("2031-04-31", Date),
        ("2031-00-10", Date),
    ] {
        assert_eq!(form.show(value, false), None, "{value}");
        assert_eq!(form.bare(value), None, "{value}");
    }
    for (value, form) in [
        ("23:59", Clock),
        ("00:00:00", ClockSeconds),
        ("2032-02-29", Date),
        ("2000-02-29", Date),
        ("2031-12-31", Date),
    ] {
        assert_eq!(form.show(value, false).as_deref(), Some(value));
    }
}
