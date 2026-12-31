use super::*;
use crate::harness::vm::{patient, Language};

fn program(lang: &'static str, code: &str) -> Held {
    Held {
        lang,
        prose: "What does the program give?".to_owned(),
        code: code.to_owned(),
        options: Vec::new(),
    }
}

fn own(lang: &'static str, code: &str, form: Form) -> Own {
    Own::run(program(lang, code), &form).unwrap()
}

/// A program whose result is known without running it.
fn shown(given: &str, form: Form) -> Own {
    Own {
        held: program("python", "print(0)"),
        form,
        show: Some(Show::Output),
        given: Some(given.to_owned()),
    }
}

fn said(own: &Own, text: &str) -> Outcome {
    own.finish(&Reply { text, cut: false })
}

fn computed(value: &str) -> Outcome {
    Outcome::Computed(value.to_owned())
}

fn is_computed(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Computed(_))
}

#[test]
fn a_plain_question_accepts_the_result() {
    let own = shown("35", Form::Integer);
    for reply in [
        "answer = given",
        "given",
        "Given.",
        "Answer = given.",
        "`answer = given`",
        "**answer = given**",
        "answer = **given**",
        "\"given\"",
        "```python\nanswer = given\n```",
        "```\ngiven\n```",
        "<think>Is it 36? No.</think>\nanswer = given",
        "35",
        " 35.\n",
        "**35**",
        "'35'",
        "answer = 35",
        "```\n35\n```",
        "The answer is 35.",
        "The program prints **35**, which is what was asked.",
        "35 is the result.",
    ] {
        assert_eq!(said(&own, reply), computed("35"), "{reply:?}");
    }
    for reply in [
        "",
        "not 35",
        "It is not 35.",
        "36",
        "-35",
        "The answer is -35.",
        "The answer is 35.5.",
        "The answer is 135.",
        "35%",
        "35 plus one",
        "The answer is 35 or 36.",
        "Is it 35?",
        "The program prints 35. The question asks for something else.",
        "It isn't 35.",
        "answer = given + 1",
        "not given",
        "<think>answer = given",
        "The program has a loop.",
    ] {
        assert!(!is_computed(&said(&own, reply)), "{reply:?}");
    }

    // A short word stands in many sentences.
    let own = shown("no", Form::YesNo);
    assert_eq!(said(&own, "The answer is no."), computed("no"));
    assert!(!is_computed(&said(&own, "There is no way to tell.")));
    // A list is the same list with other spaces in it.
    let own = shown("[1, 2]", Form::Array);
    assert_eq!(said(&own, "[1,2]"), computed("[1, 2]"));
    assert!(!is_computed(&said(&own, "[2,1]")));

    // Nothing was shown, so there is nothing to accept.
    let mut own = shown("35", Form::Integer);
    own.given = None;
    assert!(!is_computed(&said(&own, "answer = given")));
}

const PYTHON: &str =
    "def stacks(cups, high):\n    return cups // high\n\ncups = 47\nhigh = 5\nprint(stacks(cups, high))";
const JAVASCRIPT: &str = "function rows(seeds, wide) {\n  return Math.ceil(seeds / wide);\n}\nconst seeds = 47;\nconst wide = 5;\nconsole.log(rows(seeds, wide));";
const SQL: &str = "WITH jars(shelf, grams) AS (VALUES ('top', 40), ('low', 75), ('top', 25))\nSELECT SUM(grams) FROM jars WHERE shelf = 'top';";

#[test]
fn an_edit_changes_the_program() {
    let python = own("python", PYTHON, Form::Integer);
    assert_eq!(python.given.as_deref(), Some("9"));
    for (body, value) in [
        ("edit(\"high = 5\", \"high = 4\")\nanswer = given", "11"),
        ("edit('high = 5', 'high = 4')", "11"),
        ("# Fewer cups.\nedit(\"cups = 47\", \"cups = 30\")\nedit(\"high = 5\", \"high = 4\")  # and lower\nanswer = given", "7"),
        ("answer = stacks(100, 8)", "12"),
        ("edit(\"cups // high\", \"cups % high\")\nanswer = stacks(100, 8)", "4"),
        ("best = 0\nfor h in range(2, 6):\n    best += stacks(12, h)\nanswer = best", "15"),
        ("answer = int(given) + 1", "10"),
        ("edit(\"high = 5\", \"high = 4\")\nanswer = int(given) + 1", "12"),
        // The two slips that are put right.
        ("print(stacks(100, 8))", "12"),
        ("time = stacks(100, 8)\nanswer = time * 2", "24"),
        ("id = 0\nfor id in range(3):\n    pass\nprint(stacks(id, 1))", "2"),
    ] {
        let reply = format!("```python\n{body}\n```");
        assert_eq!(said(&python, &reply), computed(value), "{body}");
        // A missing end fence and words before the block do no harm.
        let open = format!("The height changes.\n```python\n{body}");
        assert_eq!(said(&python, &open), computed(value), "{body}");
    }

    let javascript = own("javascript", JAVASCRIPT, Form::Integer);
    assert_eq!(javascript.given.as_deref(), Some("10"));
    for (body, value) in [
        ("edit(\"wide = 5\", \"wide = 6\");\nanswer = given;", "8"),
        (
            "edit(`seeds = 47`, `seeds = 61`)\nedit('ceil', 'floor')\nanswer = given",
            "12",
        ),
        ("const answer = rows(100, 8);", "13"),
        (
            "let sum = 0;\nfor (const w of [2, 3]) sum += rows(12, w);\nanswer = sum;",
            "10",
        ),
        ("answer = Number(given) + 1", "11"),
        ("console.log(rows(100, 8));", "13"),
    ] {
        let reply = format!("```js\n{body}\n```");
        assert_eq!(said(&javascript, &reply), computed(value), "{body}");
    }

    let sql = own("sqlite", SQL, Form::Integer);
    assert_eq!(sql.given.as_deref(), Some("65"));
    for body in [
        "edit(\"shelf = 'top'\", \"shelf = 'low'\")",
        "edit('shelf = ''top''', 'shelf = ''low''');\nanswer = given;",
    ] {
        let reply = format!("```sql\n{body}\n```");
        assert_eq!(said(&sql, &reply), computed("75"), "{body}");
    }
    // The host runs no query but the edited one.
    assert!(!is_computed(&said(
        &sql,
        "```sql\nanswer = (SELECT 3)\n```"
    )));

    // A program that shows nothing can still be called.
    let silent = own("python", "def twice(n):\n    return [n, n]", Form::Array);
    assert_eq!(silent.given, None);
    assert_eq!(
        said(&silent, "```python\nanswer = twice(4)\n```"),
        computed("[4, 4]")
    );
    // A change can also make it show something.
    let prints = "```python\nedit(\"return [n, n]\", \"return [n, n]\\nprint(twice(3))\")\n```";
    assert_eq!(said(&silent, prints), computed("[3, 3]"));
    // A variable shown by its value can be changed below the program.
    let mut value = own("python", "crew = [3, 1]\ncrew.append(2)", Form::Array);
    value.show = Some(Show::Value("crew".to_owned()));
    assert_eq!(
        said(&value, "```python\ncrew.sort()\n```"),
        computed("[1, 2, 3]")
    );
    assert_eq!(
        said(&value, "```python\nprint(crew[:1])\n```"),
        computed("[3]")
    );
    // An expression is not run a second time for lines that set nothing.
    value.show = Some(Show::Value("crew.pop()".to_owned()));
    assert!(!is_computed(&said(&value, "```python\ncrew.sort()\n```")));
}

#[test]
fn an_edit_must_name_one_place() {
    let own = own("python", PYTHON, Form::Integer);
    for body in [
        "edit(\"tall = 5\", \"tall = 4\")\nanswer = given",
        "edit(\"cups\", \"mugs\")\nanswer = given",
        "edit(\"\", \"x\")\nanswer = given",
        // The second change looks for what the first one removed.
        "edit(\"high = 5\", \"high = 4\")\nedit(\"high = 5\", \"high = 3\")\nanswer = given",
        // Lines that show nothing new must not bring back the old result.
        "stacks(100, 8)",
        "",
        "answer = missing",
    ] {
        let reply = format!("```python\n{body}\n```");
        assert!(!is_computed(&said(&own, &reply)), "{body}");
    }
    assert!(!is_computed(&said(&own, "```ruby\nanswer = 1 + 1\n```")));
    let two = "```python\nanswer = 1 + 1\n```\nor\n```python\nanswer = 1 + 2\n```";
    assert!(!is_computed(&said(&own, two)));
    // Overlapping places are two places.
    assert_eq!(edit::apply("aaa", &[("aa".into(), "b".into())]), None);
}

#[test]
fn a_value_written_out_is_the_models_own() {
    let own = shown("35", Form::Integer);
    for body in ["answer = 36", "edit(\"0\", \"1\")\nanswer = 36"] {
        let reply = format!("```python\n{body}\n```");
        assert_eq!(said(&own, &reply), Outcome::Shaped("36".to_owned()));
    }
}

#[test]
fn a_constant_is_the_models_own_however_it_is_written() {
    let python = own("python", PYTHON, Form::Line);
    let javascript = own("javascript", JAVASCRIPT, Form::Line);
    let shaped = |value: &str| Outcome::Shaped(value.to_owned());
    for (own, body, value) in [
        (&python, "print(36)", "36"),
        (&python, "answer = 36  # because", "36"),
        (&python, "answer = (36)", "36"),
        (&python, "x = 36\nanswer = x", "36"),
        (&python, "x = '36'\ny = x\nprint(int(y))", "36"),
        (&python, "stacks(100, 8)\nanswer = -3.5", "-3.5"),
        (
            &python,
            "edit(\"print(stacks(cups, high))\", \"print(36)\")",
            "36",
        ),
        (
            &python,
            "edit(\"return cups // high\", \"return cups\")\nedit(\"print(stacks(cups, high))\", \"x = 36; print(x)\")\nanswer = given",
            "36",
        ),
        (&javascript, "console.log(36);", "36"),
        (&javascript, "const x = 36; // so\nanswer = x;", "36"),
    ] {
        let reply = format!("```\n{body}\n```");
        assert_eq!(said(own, &reply), shaped(value), "{body}");
    }
    let list = own("python", "def twice(n):\n    return [n, n]", Form::Array);
    for (body, value) in [
        ("answer = ['a', 'b']", "[\"a\", \"b\"]"),
        ("answer = [\n  'a',  # first\n  \"b\",\n]", "[\"a\", \"b\"]"),
    ] {
        let reply = format!("```python\n{body}\n```");
        assert_eq!(said(&list, &reply), shaped(value), "{body}");
    }
    let object = own("python", "def twice(n):\n    return [n, n]", Form::Object);
    assert_eq!(
        said(&object, "```python\nanswer = {'a': 1}\n```"),
        shaped("{\"a\": 1}")
    );
    // Worked out, though from written values, or taken from the program.
    for (body, value) in [
        ("answer = 7 * 6", "42"),
        ("answer = 7 - 6", "1"),
        ("answer = [4, 5][1]", "5"),
        ("answer = int('101', 2)", "5"),
        ("answer = cups", "47"),
        ("x = 3\nx += cups\nanswer = x", "50"),
        ("n = 0\nfor h in [1, 2]:\n    n = h\nanswer = n", "2"),
        ("answer = len(f'{cups}')", "2"),
    ] {
        let reply = format!("```python\n{body}\n```");
        assert_eq!(said(&python, &reply), computed(value), "{body}");
    }
    // A program that shows a written value anyway.
    let plain = own("python", "kites = 6\nprint(kites)", Form::Integer);
    let reply = "```\nedit(\"kites = 6\", \"kites = 8\")\n```";
    assert_eq!(said(&plain, reply), computed("8"));
}

#[test]
fn lines_that_show_nothing_new_do_not_bring_back_the_old_result() {
    let mut python = own(
        "python",
        "crew = [3, 1]\ncrew.append(2)\ntotal = sum(crew)",
        Form::Line,
    );
    python.show = Some(Show::Value("total".to_owned()));
    python.given = Some("6".to_owned());
    let mut javascript = own(
        "javascript",
        "const crew = [3, 1, 2];\nlet total = 0;\nfor (const c of crew) total += c;",
        Form::Line,
    );
    javascript.show = Some(Show::Value("total".to_owned()));
    javascript.given = Some("6".to_owned());
    for (own, body) in [
        (&python, "result = total + 10"),
        (&python, "total + 10"),
        (&python, "len(crew)"),
        (&python, "crew.append(4)"),
        (&python, "pass"),
        (&python, "def f():\n    return 3"),
        (&python, "def f():\n    total = 3"),
        (&python, "if total > 100:\n    total = 3"),
        // The total changes, and something else is wanted of it.
        (&python, "total += 1\nresult = total * 2"),
        (&javascript, "const result = 4 + 6 + 9;"),
        (&javascript, "crew[2] = 9;"),
    ] {
        let reply = format!("```\n{body}\n```");
        assert!(!is_computed(&said(own, &reply)), "{body}");
    }
    for (own, body, value) in [
        (&python, "total = total + 10", "16"),
        (&python, "for c in crew:\n    total += c", "12"),
        // Set again, to the same value.
        (&python, "total = crew[0] * 2", "6"),
        (&javascript, "for (const c of crew) { total += c; }", "12"),
        (&javascript, "total *= 2;", "12"),
    ] {
        let reply = format!("```\n{body}\n```");
        assert_eq!(said(own, &reply), computed(value), "{body}");
    }

    let prints = own("python", PYTHON, Form::Line);
    for body in [
        "def show():\n    print(stacks(100, 8))",
        "if cups > 100:\n    print(cups)",
        "x = 'print(1)'",
        "# print(stacks(100, 8))\ncups = 100",
        "cups = 100\ndef show():\n    print(stacks(cups, 5))",
        "print()",
    ] {
        let reply = format!("```python\n{body}\n```");
        assert!(!is_computed(&said(&prints, &reply)), "{body}");
    }
    // The program has a variable `answer` of its own.
    let taken = own(
        "python",
        "seats = 47\nanswer = seats // 5\nprint(answer)",
        Form::Line,
    );
    let dead = "```python\nif seats > 100:\n    answer = seats\n```";
    assert!(!is_computed(&said(&taken, dead)));
    let same = "```python\nanswer = (seats - 1) // 5\n```";
    assert_eq!(said(&taken, same), computed("9"));

    // Two outputs on one line are not one result.
    let open = own(
        "python",
        "def stacks(c, h):\n    return c // h\nprint(stacks(47, 5), end='')",
        Form::Integer,
    );
    assert_eq!(
        said(&open, "```python\nprint(stacks(100, 8))\n```"),
        computed("12")
    );
}

#[test]
fn a_sentence_that_says_more_does_not_accept_the_result() {
    let own = shown("35", Form::Integer);
    for reply in [
        "35 is too high.",
        "35 is false.",
        "The old value is 35.",
        "35 would be the result with the old price.",
        "The unchanged program gives 35, the price has to be raised first.",
        "The program gives 35, doubled that is seventy.",
        "Subtract five from 35.",
        "The result should be greater than 35.",
        "The answer is - 35.",
        "The result is 35 * 2.",
        "The result is 35 %.",
    ] {
        assert!(!is_computed(&said(&own, reply)), "{reply}");
    }
    for reply in [
        "So the final answer is 35.",
        "The code returns `35`.",
        "35, as the program shows.",
    ] {
        assert_eq!(said(&own, reply), computed("35"), "{reply}");
    }
    let own = shown("no", Form::YesNo);
    for reply in [
        "The answer is yes, the old one was no.",
        "Yes, the answer is no.",
    ] {
        assert!(!is_computed(&said(&own, reply)), "{reply}");
    }
    // The variable asked for may be named.
    let mut own = shown("35", Form::Integer);
    own.show = Some(Show::Value("crates".to_owned()));
    assert_eq!(said(&own, "The value of `crates` is 35."), computed("35"));
    assert!(!is_computed(&said(&own, "The value of `jars` is 35.")));
}

#[test]
fn a_cut_reply_is_never_run() {
    let own = shown("35", Form::Integer);
    for text in [
        "answer = given",
        "35",
        "```python\nanswer = 7 * 6\n```",
        "```python\nedit(\"0\", \"1\")\nanswer = given",
    ] {
        assert_eq!(own.finish(&Reply { text, cut: true }), Outcome::Kept);
    }
}

#[test]
fn no_reply_reaches_the_host() {
    let own = shown("35", Form::Integer);
    for call in [
        "edit(open(\"x\"), \"y\")",
        "edit(\"a\" + \"b\", \"c\")",
        "edit(\"a\" \"b\", \"c\")",
        "edit(\"a\", \"b\").strip()",
        "edit(f\"a\", \"b\")",
        "edit(\"a\")",
        "edit(\"a\", \"b\"",
        "edit(\"\\x41\", \"b\")",
    ] {
        assert!(edit::read("python", call).is_none(), "{call}");
        let reply = format!("```python\n{call}\nanswer = 1 + 1\n```");
        assert!(!is_computed(&said(&own, &reply)), "{call}");
    }
    assert!(edit::read("javascript", "edit(`${a}`, \"b\")").is_none());
    assert!(edit::read("python", "edit(`a`, \"b\")").is_none());

    let (edits, rest) = edit::read(
        "python",
        "edit('''a\nb''', \"it's \\\"\\d\\\"\\n\",)\nanswer = 1",
    )
    .unwrap();
    assert_eq!(edits, [("a\nb".to_owned(), "it's \"\\d\"\n".to_owned())]);
    assert_eq!(rest, "answer = 1");
}

/// A program, the text that its twin changes, and what stands there instead.
const TWINS: [(&str, &str, &str, &str); 20] = [
    (
        "python",
        "kites = 6\nprint(kites * 7)",
        "kites = 6",
        "kites = 8",
    ),
    ("python", "print(sum(range(3, 12)))", "3, 12", "3, 15"),
    (
        "python",
        "ropes = [5, 8, 2]\nprint(max(ropes))",
        "max",
        "min",
    ),
    (
        "python",
        "ropes = [5, 8, 2]\nprint(sum(r for r in ropes if r > 4))",
        "r > 4",
        "r < 4",
    ),
    (
        "python",
        "tide = 1\nfor day in range(5):\n    tide = tide * 2 + day\nprint(tide)",
        "* 2 + day",
        "* 2 - day",
    ),
    (
        "python",
        "print(len({w[0] for w in ['fig', 'fir', 'oak']}))",
        "w[0]",
        "w[2]",
    ),
    (
        "python",
        "bins = {'a': 4, 'b': 9}\nprint(bins['a'])",
        "bins['a']",
        "bins['b']",
    ),
    (
        "python",
        "def step(n):\n    return n // 3\nprint(step(29))",
        "step(29)",
        "step(50)",
    ),
    ("python", "print(int('1101', 2))", "1101", "1011"),
    (
        "python",
        "a, b = 0, 1\nwhile b < 60:\n    a, b = b, a + b\nprint(b)",
        "< 60",
        "< 20",
    ),
    (
        "python",
        "print(sorted([31, 12, 23], key=lambda n: n % 10)[0])",
        "% 10",
        "// 10",
    ),
    (
        "javascript",
        "const lamps = 9;\nconsole.log(lamps * 4);",
        "lamps = 9",
        "lamps = 11",
    ),
    (
        "javascript",
        "console.log([4, 7, 1].reduce((a, b) => a + b, 0));",
        "a + b",
        "a - b",
    ),
    (
        "javascript",
        "const pegs = [3, 9, 4];\nconsole.log(Math.max(...pegs));",
        "max",
        "min",
    ),
    (
        "javascript",
        "console.log([2, 5, 8].filter(n => n >= 5).length);",
        ">= 5",
        "> 1",
    ),
    (
        "javascript",
        "console.log(parseInt('17', 8));",
        "'17'",
        "'25'",
    ),
    (
        "javascript",
        "let n = 40;\nlet steps = 0;\nwhile (n > 3) { n = n >> 1; steps++; }\nconsole.log(steps);",
        "n = 40",
        "n = 900",
    ),
    (
        "sqlite",
        "WITH t(x) AS (VALUES (4), (9), (2)) SELECT MAX(x) FROM t;",
        "MAX",
        "MIN",
    ),
    (
        "sqlite",
        "WITH t(x) AS (VALUES (4), (9), (2)) SELECT COUNT(*) FROM t WHERE x > 3;",
        "x > 3",
        "x > 5",
    ),
    (
        "sqlite",
        "WITH t(k, x) AS (VALUES (1, 6), (2, 3)) SELECT x FROM t WHERE k = 1;",
        "k = 1",
        "k = 2",
    ),
];

#[test]
fn changed_twins_differ() {
    for (lang, code, old, new) in TWINS {
        let plain = |code: &str| {
            let value = match lang {
                "python" => patient(Language::Python, code, 0),
                "javascript" => patient(Language::JavaScript, code, 1),
                _ => patient(Language::Sqlite, code, 0),
            };
            value.unwrap().trim_matches(['[', ']']).to_owned()
        };
        let (value, twin) = (plain(code), plain(&code.replace(old, new)));
        assert_ne!(value, twin, "{code}");
        let own = own(lang, code, Form::Integer);
        assert_eq!(said(&own, "answer = given"), computed(&value), "{code}");
        let reply = format!("```\nedit(\"{old}\", \"{new}\")\nanswer = given\n```");
        assert_eq!(said(&own, &reply), computed(&twin), "{code}");
    }
}

#[test]
fn the_message_shows_the_result_or_says_that_there_is_none() {
    let text = |ask: Option<Ask>| match ask.unwrap().text {
        Text::Whole(text) => text,
        Text::After(_) => panic!("the message is replaced"),
    };
    let ask = plain(
        "Q?",
        program("python", "print(6 * 7)"),
        &Form::Integer,
        Some(16),
    );
    assert_eq!(
        text(ask),
        "Q?\n\n\nRun exactly as written, the program gives:\n42\nIf that is what is asked for, reply only: answer = given\nOtherwise reply only with a ```python block. Change the program with edit(\"old text\", \"new text\"), then set answer."
    );
    let silent = || program("javascript", "const half = n => n / 2;");
    assert_eq!(
        text(plain("Q?", silent(), &Form::Integer, None)),
        "Q?\n\n\nThe program is loaded. It shows nothing by itself.\nReply only with a ```js block. Change the program with edit(\"old text\", \"new text\"), then set answer."
    );
    // With nothing to accept, the reply needs room for a change.
    assert!(plain("Q?", silent(), &Form::Integer, Some(127)).is_none());
    assert!(plain("Q?", silent(), &Form::Integer, Some(128)).is_some());
    let query = text(plain(
        "Q?",
        program("sqlite", "SELECT 6 * 7;"),
        &Form::Integer,
        None,
    ));
    assert!(query.contains("gives:\n42\n"));
    assert!(
        query.ends_with("```sql block. Change the query with edit(\"old text\", \"new text\").")
    );
}

#[test]
fn nothing_is_offered_when_unsure() {
    let code = "```python\nkegs = 6\nprint(kegs * 7)\n```";
    let ask = |task: &str, form: Form| super::offer(task, &form, None);
    let task = format!("What does this Python code print? Reply with the number only.\n{code}");
    let sure = ask(&task, Form::Integer).unwrap();
    assert_eq!(sure.lane, "own");
    // Being told not to explain is no request to explain.
    let task = format!("What does this print? Write the number, and do not explain it.\n{code}");
    assert!(ask(&task, Form::Integer).is_some());

    for words in [
        "Rewrite this function without a loop.",
        "Explain what this prints.",
        "Write a shorter version of the code, then fix the bug.",
    ] {
        assert!(
            ask(&format!("{words}\n{code}"), Form::Line).is_none(),
            "{words}"
        );
    }
    let two = format!("Which number do these print together?\n{code}\nand\n{code}");
    assert!(ask(&two, Form::Integer).is_none());
    assert!(ask("How many kegs are there?", Form::Integer).is_none());
    // Letters are asked for, and no gap says what they stand for.
    let task = format!("What does this print? Letter only.\n{code}");
    assert!(ask(&task, Form::Letter(vec!['A', 'B'])).is_none());
    let taken = program("python", "given = 4\nprint(given)");
    assert!(plain("Q?", taken, &Form::Integer, None).is_none());
    let long = program("python", "print('ab' * 200)");
    assert!(plain("Q?", long, &Form::Line, None).is_none());
}

/// How many saved questions the lane takes, and how long that needs. A
/// count to report, not a rule: the questions are open to everyone.
#[test]
#[ignore = "a measurement, run by hand"]
fn how_many_saved_questions_are_taken() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("evals/fourth");
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let forwarded = read("first.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|row| row["path"] == "SwitchBlade" && row["stage"] == "done")
        .filter_map(|row| row["id"].as_str().map(str::to_owned))
        .collect::<std::collections::BTreeSet<_>>();
    let questions = serde_json::from_str::<Vec<Value>>(&read("code.json")).unwrap();
    for question in questions {
        let id = question["id"].as_str().unwrap();
        if !forwarded.contains(id) {
            continue;
        }
        let task = question["prompt"].as_str().unwrap();
        // Any text will do as long as the reader of forms knows no better.
        let form = super::super::form::read(task).unwrap_or_else(|| {
            let options = held(task).map(|h| h.options).unwrap_or_default();
            match options.is_empty() {
                true => Form::Line,
                false => Form::Letter(options.iter().map(|(label, _)| *label).collect()),
            }
        });
        let offered = || {
            let start = std::time::Instant::now();
            let ask = super::offer(task, &form, Some(64));
            (ask, start.elapsed().as_millis())
        };
        let ((_, first), (ask, second)) = (offered(), offered());
        let wide = super::offer(task, &form, None).is_some();
        let lane = ask.map_or("-", |ask| ask.lane);
        println!("{id} {form:?} {lane} without-limit={wide} {first} ms, again {second} ms");
    }
}
