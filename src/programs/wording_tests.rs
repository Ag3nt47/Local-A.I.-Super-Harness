//! Questions one word away from a usual one. The tool may answer the
//! changed question or decline it, but never answer the usual one instead.
use super::solve;

fn reply(header: &str, code: &str) -> Option<String> {
    solve(&format!("{header}\n{code}")).map(|p| p.1)
}

fn declines(header: &str, code: &str) {
    assert_eq!(reply(header, code), None, "{header}\n{code}");
}

fn gives(header: &str, code: &str, expected: &str) {
    assert_eq!(
        reply(header, code).as_deref(),
        Some(expected),
        "{header}\n{code}"
    );
}

const PICK: &str = "Which replacement for ___ is correct? Answer A, B or C only.";

#[test]
fn a_qualified_requirement_is_not_taken_for_the_usual_one() {
    let distinct = "def pick(vs):\n    return [v for i, v in enumerate(vs) if ___]\nA) v not in vs[:i]\nB) v not in vs[i+1:]\nC) vs.count(v) == 1";
    let window = "def tops(xs, k):\n    return [___ for i in range(len(xs) - k + 1)]\nA) max(xs[i:i + k])\nB) max(xs[i:i + k]) - min(xs[i:i + k])\nC) sorted(xs[i:i + k])[-2]";
    let ordered = "def f(xs):\n    return ___\nA) [x for i, x in enumerate(xs) if x not in xs[:i]]\nB) sorted(set(xs))\nC) xs";
    let alone = "def f(xs):\n    return ___\nA) [x for i, x in enumerate(xs) if i == 0 or xs[i-1] != x]\nB) [x for i, x in enumerate(xs) if (i == 0 or xs[i-1] != x) and (i == len(xs)-1 or xs[i+1] != x)]\nC) xs[1:]";
    for (words, code) in [
        ("This Python 3 function drops duplicates but keeps the last occurrence of each value, in order: pick([4, 4, 7]) must return [4, 7].", distinct),
        ("This Python 3 function drops duplicates and keeps the final occurrence of each value: pick([8, 8, 3]) must return [8, 3].", distinct),
        ("Reading from the right, this Python 3 function drops duplicates and keeps the first occurrence of each value: pick([8, 8, 3]) must return [8, 3].", distinct),
        ("This Python 3 function must return only the values that occur only once in the list: pick([5, 8]) must return [5, 8].", distinct),
        ("This Python 3 function returns the unique values, meaning those that never repeat: pick([8, 2, 3]) must return [8, 2, 3].", distinct),
        ("This Python 3 function gives the maximum of every window of k items, where the maximum means the newest reading: tops([5, 5, 5], 2) must return [5, 5].", window),
        ("I need a Python 3 function that returns the distinct values in ascending order: f([1, 3, 3]) must return [1, 3].", ordered),
        ("I need a Python 3 function that returns unique values from smallest to largest: f([2, 6, 6]) must return [2, 6].", ordered),
        ("I need a Python 3 function that removes all values equal to a neighbour: f([1, 2, 3]) must return [1, 2, 3].", alone),
    ] {
        declines(&format!("{words} {PICK}"), code);
    }
    // The examples alone decide here.
    gives(&format!("This Python 3 function gives the maximum minus the lowest value of every window of k items: tops([4, 1, 6], 2) must return [3, 5]. {PICK}"), window, "B");
    gives(&format!("This Python 3 function drops duplicates and keeps the first occurrence of each value: pick([8, 8, 3]) must return [8, 3]. {PICK}"), distinct, "A");
}

#[test]
fn the_side_of_a_tie_and_of_a_limit_is_read_exactly() {
    let record = "def tops(vs):\n    out = []\n    for v in vs:\n        if not out or ___:\n            out.append(v)\n    return out\nA) v >= out[-1]\nB) v > out[-1]\nC) v < out[-1]";
    let share = "def share(n, d):\n    return ___\nA) (2 * n + d) // (2 * d)\nB) round(n / d)\nC) -((d - 2 * n) // (2 * d))";
    let tally = "def tally(vs, cut):\n    return sum(1 for v in vs if ___)\nA) v >= cut\nB) v > cut\nC) v <= cut";
    for (words, expected) in [
        ("is larger than all the values before it", Some("B")),
        (
            "is at least as large as all the values before it",
            Some("A"),
        ),
        (
            "is larger than all the values before it, or equal to the largest",
            None,
        ),
        (
            "is strictly larger than all the values before it, so ties are left out",
            None,
        ),
        (
            "is larger than all the values before it, and a tie is no record",
            None,
        ),
    ] {
        let header = format!("This Python 3 function returns every value that {words}: tops([4, 1, 7]) must return [4, 7]. {PICK}");
        assert_eq!(reply(&header, record).as_deref(), expected, "{header}");
    }
    for (ties, expected) in [
        ("going up", Some("A")),
        ("going down", Some("C")),
        ("going to the even neighbour", Some("B")),
        ("going down even for odd results", None),
        ("never going up", None),
        ("going up except for negative results", None),
    ] {
        let header = format!("This Python 3 function divides n by d and rounds to the nearest integer, with ties {ties}: share(7, 3) must return 2. {PICK}");
        assert_eq!(reply(&header, share).as_deref(), expected, "{header}");
    }
    for (limit, expected) in [
        ("at least cut", Some("A")),
        ("greater than cut", Some("B")),
        ("at most cut", Some("C")),
        ("not at least cut", None),
        ("nearly at least cut", None),
    ] {
        let header = format!("This Python 3 helper reports how many values of a sorted list are {limit}: tally([1, 4, 9, 12], 6) must return 2. {PICK}");
        assert_eq!(reply(&header, tally).as_deref(), expected, "{header}");
    }
}

#[test]
fn an_unknown_predicate_leaves_the_choice_open() {
    let code = "def last(xs, n):\n    return ___\nA) xs[-n:]\nB) xs[:n]";
    let ask = |question: &str| {
        reply(&format!("This Python 3 function gives the last n values: last([1, 2, 3, 4], 1) must return [4]. {question} Answer A or B only."), code)
    };
    for question in [
        "Which replacement for ___ violates that?",
        "Which replacement for ___ misses that?",
        "Which replacement for ___ would you reject?",
        "Which replacement for ___ is the impostor?",
        "Which replacement for ___ leaves the task undone?",
        "Which replacement for ___ goes off the rails?",
        "Which one flunks?",
        "Which option can go?",
        "Pick the loser.",
        "Give the letter of the culprit.",
        "My students must reject one. Which one?",
        "Which replacement for ___ is farthest from correct?",
        "Which replacement for ___ is correct? Name the other one.",
    ] {
        assert_eq!(ask(question), None, "{question}");
    }
    for question in [
        "Which replacement for ___ is correct?",
        "Which one works?",
        "Which option fills the gap?",
    ] {
        assert_eq!(ask(question).as_deref(), Some("A"), "{question}");
    }
}

const BOXES: &str = "boxes = [6, 1, 8, 3]\nweight = 0\nfor b in boxes:\n    if b > 2:\n        weight += b\nprint(weight)";
const CREW: &str = "CREATE TABLE crew (id INTEGER, age INTEGER);\nINSERT INTO crew VALUES (1, 40), (2, 25), (3, 61), (4, 33);\nSELECT age FROM crew WHERE age > 30 ORDER BY age;";

#[test]
fn a_run_on_other_data_is_another_question() {
    gives(
        "What does this Python 3 program print? Give only the integer.",
        BOXES,
        "17",
    );
    for question in [
        "What would this Python 3 program print on an empty list of boxes?",
        "What does weight hold on an empty boxes in this Python 3 program?",
        "What does this Python 3 program print once boxes is emptied?",
        "With an empty list, what does this Python 3 program print?",
        "What would this Python 3 program print for the doubled boxes?",
    ] {
        declines(&format!("{question} Give only the integer."), BOXES);
    }
    gives(
        "What does this SQLite query return? Reply with only a JSON array.",
        CREW,
        "[33,40,61]",
    );
    for question in [
        "What does this SQLite query return on an empty table?",
        "What does this SQLite query return for the other crew?",
    ] {
        declines(&format!("{question} Reply with only a JSON array."), CREW);
    }
}

#[test]
fn a_deed_that_is_not_the_output_is_not_answered_with_it() {
    for question in [
        "Which box does this Python 3 program not add?",
        "What does this Python 3 program add last?",
        "What does this Python 3 program refuse to add?",
        "What does this Python 3 program not print?",
        "What is one less than this Python 3 program prints?",
    ] {
        declines(&format!("{question} Give only the integer."), BOXES);
    }
    for question in [
        "Which rows does this SQLite query not return?",
        "Which rows does this SQLite query reject?",
        "What does this SQLite query hide?",
        "Which ages are missing from the result of this SQLite query?",
        "Which ids does this SQLite query return?",
    ] {
        declines(&format!("{question} Reply with only a JSON array."), CREW);
    }
}

#[test]
fn a_step_on_top_of_a_call_is_not_passed_over() {
    let toll = "def toll(n):\n    if n > 4:\n        return n * 3\n    return 2";
    gives(
        "What is toll(6) in Python 3? Give only the number.",
        toll,
        "18",
    );
    for question in [
        "What is one over toll(6) in Python 3?",
        "What is a third of toll(6) in Python 3?",
        "What is toll(6) squared in Python 3?",
        "What is ten less than toll(6) in Python 3?",
        "What is the opposite of toll(6) in Python 3?",
    ] {
        declines(&format!("{question} Give only the number."), toll);
    }
}

#[test]
fn somebody_who_touches_the_program_changes_the_task() {
    for story in [
        "A colleague types boxes.clear() ahead of the loop.",
        "A hacker slipped a line into our copy that empties boxes before the loop.",
        "A gremlin turns each plus in the listing into a minus.",
        "The intern swapped > for <.",
        "An editor plugin reversed every comparison.",
        "This interpreter treats > as >=.",
        "In this shop + means times.",
        "The code reviewer empties boxes before the loop.",
        "Sums in Python 3: a gremlin empties boxes first.",
    ] {
        declines(
            &format!("{story} What does this Python 3 program print? Give only the integer."),
            BOXES,
        );
    }
}

#[test]
fn a_named_foreign_runtime_is_not_replaced_by_ours() {
    for language in ["Ruby", "Lua", "Julia", "Zephyrlang", "Python 2", "awk"] {
        declines(&format!("A game studio wrote this script in {language}. What does this script print? Give only the number."), "x = 7\nprint(x / 2)");
        declines(&format!("This {language} script comes from a friend. What does it print? Give only the number."), "x = 7\nprint(x / 2)");
    }
    for engine in ["DuckDB", "MySQL", "Hive", "H2"] {
        declines(
            &format!("What does this {engine} query return? Give only the number."),
            "SELECT 7/2 AS v;",
        );
        declines(
            &format!(
                "Our {engine} server runs this query. What does it return? Give only the number."
            ),
            "SELECT 7/2 AS v;",
        );
    }
    gives(
        "What does this SQLite query return? Give only the number.",
        "SELECT 7/2 AS v;",
        "3",
    );
}

#[test]
fn an_answer_has_the_form_that_is_asked_for() {
    for form in [
        "Reply with only a JSON array of arrays.",
        "Reply with only a JSON array of objects.",
        "Reply with only a JSON array with one array per row.",
        "Reply with only a JSON array, no commas.",
    ] {
        declines(&format!("What does this SQLite query return? {form}"), CREW);
    }
    let pair = "p, q = 4, 9\nprint(p + q, p * q)";
    for form in [
        "Give only the two integers as a list.",
        "Give only the two integers, in a column.",
        "Give only the two integers as one number.",
        "Give only the two integers joined by a plus sign.",
        "Give only the exact output with no space.",
    ] {
        declines(
            &format!("What does this Python 3 program print? {form}"),
            pair,
        );
    }
    gives(
        "What does this Python 3 program print? Give only the exact output.",
        pair,
        "13 36",
    );
    declines(
        "What does this Python 3 program print? Give only the exact output, no brackets.",
        "x = [3, 4]\nprint(x)",
    );
    declines(
        "What does this Python 3 program print? Give only the exact output, no currency sign.",
        "x = 5\nprint(f'${x}')",
    );
}

const PRINTS: &str = "What does this JavaScript print? Give only the exact output.";

#[test]
fn the_wording_of_an_engine_error_never_reaches_an_answer() {
    for statement in [
        "null.x;",
        "const q = 1; q = 2;",
        "zed;",
        "new Array(-1);",
        "'a'.repeat(-1);",
        "JSON.parse('{x');",
    ] {
        declines(
            PRINTS,
            &format!("try {{\n  {statement}\n}} catch (e) {{\n  console.log(e.message);\n}}"),
        );
    }
    declines(
        PRINTS,
        "try {\n  zed;\n} catch (e) {\n  console.log(String(e));\n}",
    );
    declines(
        PRINTS,
        "try {\n  null.x;\n} catch ({message}) {\n  console.log(message);\n}",
    );
    // What the program itself words is certain.
    gives(
        PRINTS,
        "try {\n  throw new Error('full');\n} catch (e) {\n  console.log(e.message);\n}",
        "full",
    );
}

#[test]
fn text_is_compared_in_the_order_of_the_locale() {
    gives(PRINTS, "console.log('mango'.localeCompare('banana'));", "1");
    gives(PRINTS, "console.log('a'.localeCompare('B'));", "-1");
    gives(
        PRINTS,
        "console.log(['b', 'a', 'C'].sort((x, y) => x.localeCompare(y)).join(''));",
        "abC",
    );
    declines(PRINTS, "console.log('a'.localeCompare('\\u00e9'));");
}

#[test]
fn a_last_digit_that_depends_on_the_library_is_withheld() {
    for sum in [
        "1.05 ** 18",
        "Math.hypot(7.98, 1.3)",
        "Math.log10(7.3)",
        "Math.exp(2.3)",
        "Math.pow(1.07, 13)",
    ] {
        declines(PRINTS, &format!("console.log({sum});"));
    }
    gives(PRINTS, "console.log(Math.hypot(3, 4));", "5");
    gives(PRINTS, "console.log((1.1 ** 9).toFixed(2));", "2.36");
    let python = "What does this Python 3 program print? Give only the exact output.";
    for sum in [
        "gamma(4.46)",
        "lgamma(2.28)",
        "cbrt(7)",
        "log10(7.3)",
        "cos(0.7)",
    ] {
        declines(python, &format!("import math\nprint(math.{sum})"));
    }
    declines(
        python,
        "import math\nf = getattr(math, 'gamma')\nprint(f(4.46))",
    );
    gives(
        python,
        "import math\nprint(math.sqrt(2))",
        "1.4142135623730951",
    );
}

#[test]
fn a_story_about_the_program_itself_is_no_change() {
    let ask = "What does this Python 3 program print? Give only the integer";
    for (story, tail) in [
        ("This toy weight counter visits a shelf.", "."),
        ("Each of the four rounds adds one box to the total.", "."),
        ("A little set algebra with boxes and weights.", "."),
        ("", " - just that integer, no explanation."),
    ] {
        gives(format!("{story} {ask}{tail}").trim(), BOXES, "17");
    }
}

#[test]
fn whole_powers_are_exact_and_fractional_ones_are_not() {
    let ask = "What does this Python 3 program print? Give only the exact output.";
    gives(
        ask,
        "print(3 ** 40 % 1000, sum(n ** 2 for n in range(5)))",
        "801 30",
    );
    declines(ask, "print(sum(n / 7 for n in range(9)) ** 5)");
    declines(ask, "k = -7\nprint(3 ** k)");
}

#[test]
fn a_remark_that_touches_a_sign_a_number_or_a_name_leaves_the_result_open() {
    for story in [
        "Our linter rewrites > to >=.",
        "My cat walked over the keyboard and the 3 is now 33.",
        "By the time it runs, boxes holds nothing.",
        "The 8 should read 9.",
        "The boxes list has since lost an item, so boxes is missing one.",
        "This copy prints weight one line too soon.",
    ] {
        declines(
            &format!("{story} What does this Python 3 program print? Give only the integer."),
            BOXES,
        );
    }
}

#[test]
fn a_name_that_may_be_a_language_is_never_passed_over() {
    for header in [
        "I am learning Wren. What does this script print?",
        "Boo homework. What does this script print?",
        "A museum runs this script on J. What does the script print?",
    ] {
        declines(
            &format!("{header} Give only the number."),
            "x = 7\nprint(x / 2)",
        );
    }
    declines(
        "On Presto, what does this query return? Give only the number.",
        "SELECT 7/2 AS v;",
    );
    gives(
        "What does this script print? Give only the number.",
        "x = 7\nprint(x / 2)",
        "3.5",
    );
}

#[test]
fn a_question_for_the_rows_of_a_table_is_not_answered_with_bare_numbers() {
    let buses = "CREATE TABLE bus (id INTEGER, seats INTEGER);\nINSERT INTO bus VALUES (1, 30), (2, 12), (3, 55);\nSELECT seats FROM bus WHERE seats > 20 ORDER BY seats;";
    declines(
        "Which buses does this SQLite query return? Reply with only a JSON array.",
        buses,
    );
    declines(
        "What does this SQLite query leave behind? Reply with only a JSON array.",
        buses,
    );
    gives(
        "Which seats does this SQLite query return? Reply with only a JSON array.",
        buses,
        "[30,55]",
    );
}
