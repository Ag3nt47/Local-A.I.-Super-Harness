use super::*;

/// A gap question that lists its options from A on.
fn left(lang: &'static str, prose: &str, code: &str, options: &[&str]) -> Option<Vec<char>> {
    fitting(&Held {
        lang,
        prose: prose.to_owned(),
        code: code.to_owned(),
        options: ('A'..)
            .zip(options.iter().map(|o| (*o).to_owned()))
            .collect(),
    })
}

#[test]
fn examples_leave_the_fitting_options() {
    let evens = "def evens(row):\n    return [n for n in row if ___]";
    let evens = |prose: &str, options: &[&str]| left("python", prose, evens, options);
    assert_eq!(
        evens(
            "Pick the test. evens([4, 7, 10]) should return [4, 10], and evens([]) is [].",
            &["n % 2", "n % 2 == 0", "n > 4"]
        ),
        Some(vec!['B'])
    );
    // One example does not tell two of them apart.
    assert_eq!(
        evens(
            "Pick the test, given that `evens([4, 7, 10])` returns `[4, 10]`.",
            &["n % 2 == 0", "n % 2", "n != 7"]
        ),
        Some(vec!['A', 'C'])
    );
    // No example, and examples that every option meets or fails.
    let options = ["n % 2 == 0", "n % 2"];
    assert_eq!(
        evens("Pick the test that keeps even numbers.", &options),
        None
    );
    assert_eq!(evens("Note that evens([]) is [].", &options), None);
    assert_eq!(evens("Here evens([4, 7]) gives [9].", &options), None);
    // A name that the sandbox does not know decides nothing.
    assert_eq!(
        evens("Here evens([4, 7]) gives [4].", &["n % 2", "even(n)"]),
        None
    );
    assert_eq!(
        evens(
            "Here evens([4, 7]) gives [4].",
            &["n % 2", "even(n)", "n < 5"]
        ),
        Some(vec!['B', 'C'])
    );

    let mean = "const mean = (xs) => {\n  return ___;\n};";
    assert_eq!(
        left(
            "javascript",
            "The call mean([1, 2, 2]) should be 1.67 and mean([4]) must be 4.",
            mean,
            &[
                "xs.reduce((a, b) => a + b, 0) / xs.length",
                "xs.reduce((a, b) => a + b, 0)",
                "`xs[0].size.big`",
            ]
        ),
        Some(vec!['A'])
    );
    let pairs = "function pairs(n) {\n  return ___;\n}";
    assert_eq!(
        left(
            "javascript",
            "For example pairs(2) returns [[0, 0], [1, 1]].",
            pairs,
            &[
                "Array.from({length: n}, (_, i) => [i, i])",
                "Array.from({length: n}, (_, i) => i)",
            ]
        ),
        Some(vec!['A'])
    );
}

#[test]
fn an_example_is_read_only_when_it_is_plain() {
    let code = "def share(n, k=2):\n    return ___";
    let read = |prose: &str| examples(prose, code);
    let one = |call: &str, value: &str| vec![(call.to_owned(), value.to_owned())];
    assert_eq!(read("So share(9) is 4."), one("share(9)", "4"));
    assert_eq!(read("So share(9, k=3) -> 3"), one("share(9, k=3)", "3"));
    assert_eq!(
        read("`share('a)b')` gives 'x', yes."),
        one("share('a)b')", "'x'")
    );
    assert_eq!(
        read("So share(-1) has to be None."),
        one("share(-1)", "None")
    );
    for prose in [
        "So share(9) is 4 more than that.",
        "So 2 * share(9) is 8.",
        "So sum(share(9)) is 4.",
        "So share(n) is 4.",
        "So share(9) is not 4.",
        "So other(9) is 4.",
        "At the moment share(9) is 5.",
        "Which option is wrong, if share(9) is 4?",
        "So share(9 is 4.",
    ] {
        assert_eq!(read(prose), [], "{prose}");
    }
}

#[test]
fn an_example_in_doubt_names_no_option() {
    let code = "def longer(row):\n    return [n for n in row if ___]";
    let read = |prose: &str| examples(prose, code);
    for prose in [
        "longer([4, 7]) returns [7] but should return [4]. Which test fits?",
        "longer([4, 7]) returns [7]. It should return [4]. Which test fits?",
        "longer([4, 7]) returns [7], and the right result is [4].",
        "longer([4, 7]) returns [7], not [4].",
        "longer([4, 7]) returns [7]. longer([4, 7]) should return [4].",
        "The buggy version of longer([4, 7]) returns [7].",
        "It is a mistake that longer([4, 7]) returns [7].",
        "A colleague claims longer([4, 7]) returns [7], but that is false.",
        "My neighbour told me longer([4, 7]) returns [7] and longer([2]) is [].",
        "With option A longer([4, 7]) returns [7].",
        "With option A, longer([4, 7]) returns [7].",
        "Given choice B, longer([4, 7]) returns [7].",
        "If longer([4, 7]) is [7], the test is wrong.",
        "longer([4, 7]) is [7] when the gap holds n > 5.",
        "longer([4, 7]) is [4]. Which test violates this?",
        "longer([4, 7]) is [4]. Pick the test that does not do this.",
        "longer([4, 7]) is [4]. Choose the option that gives something different.",
    ] {
        assert_eq!(read(prose), [], "{prose}");
    }
    let one = ("longer([4, 7])".to_owned(), "[4]".to_owned());
    for prose in [
        "Which option makes longer([4, 7]) return [4]?",
        "The function keeps some numbers, so longer([4, 7]) returns [4]. Do not explain.",
        "Pick the test such that longer([4, 7]) should be [4]. Reply with the letter, no other text.",
        "Examples:\nlonger([4, 7]) == [4].\nWhich letter?",
        "longer([4, 7]) is [4], as longer([4, 7]) returns [4].",
    ] {
        assert_eq!(read(prose).first(), Some(&one), "{prose}");
    }
}

#[test]
fn options_without_a_verdict_end_the_search() {
    let code = "def odd(row):\n    return [n for n in row if ___]";
    let left = |options: &[&str]| left("python", "So odd([1, 2]) is [1].", code, options);
    assert_eq!(left(&["n % 2", "n > 1", "far(n)"]), Some(vec!['A', 'C']));
    assert_eq!(left(&["n % 2", "far(n)", "n > 1", "near(n)"]), None);
}

#[test]
fn a_letter_needs_the_models_word() {
    let letter = |l: &str| Some(l.to_owned());
    assert_eq!(
        chosen(letter("C"), &['C']),
        Outcome::Computed("C".to_owned())
    );
    assert_eq!(chosen(letter("A"), &['C']), Outcome::Shaped("A".to_owned()));
    assert_eq!(
        chosen(letter("A"), &['A', 'C']),
        Outcome::Shaped("A".to_owned())
    );
    assert_eq!(chosen(None, &['C']), Outcome::Kept);
}

#[test]
fn the_options_left_are_named() {
    let task = "Which Python test fits? So odd([1, 2]) is [1]. Letter only.\n```python\ndef odd(row):\n    return [n for n in row if ___]\n```\nA) n > 1\nB) n % 2\nC) n < 2\nD) n == 0";
    let held = crate::harness::programs::held(task).unwrap();
    let ask = |letters: &[char]| offer(task, &held, letters, &Form::Letter(letters.to_vec()));
    let offered = ask(&['A', 'B', 'C', 'D']).unwrap();
    assert_eq!(offered.lane, "gap");
    let Text::Whole(text) = offered.text else {
        panic!("the message is replaced");
    };
    assert_eq!(
        text.strip_prefix(task),
        Some("\n\n\nOf the options only B and C give the results stated in the question. Reply with one letter only.")
    );
    // The letters asked for are other ones than the options have.
    assert!(ask(&['A', 'B']).is_none());
    assert!(suffix(&['C'])
        .unwrap()
        .contains("\nOnly C gives the results"));
    assert!(suffix(&['A', 'B', 'D'])
        .unwrap()
        .contains("only A, B and D give"));
}
