//! Generated invariants cover ranges of inputs, including boundary cases.
//! These are regression tests and are excluded from benchmark scores.
use lash::harness::plan;

fn check(question: String, expected: String) {
    let output = plan(&question);
    assert_eq!(output.answer, Some(expected), "{question}");
    assert!(output.hint.is_empty());
    let extra = format!("{question}\nExplain the result.");
    assert!(plan(&extra).answer.is_none(), "{extra}");
}

#[test]
fn closed_tools_generalize_over_inputs() {
    for i in 1..=48 {
        let x = i - 21;
        let n = i * 7;
        let offset = n + 30;
        check(
            format!("Solve for x: {i}x + 8 = {}", i * x + 8),
            x.to_string(),
        );
        check(
            format!("What time is {n} minutes after 23:30?"),
            format!("{:02}:{:02}", (23 + offset / 60) % 24, offset % 60),
        );
        check(
            format!("A van carries {i} items per trip. How many trips to move 103 items?"),
            (102 / i + 1).to_string(),
        );
        check(
            format!("What does this Python code print? Output only.\nprint(sum(range({i})))"),
            (i * (i - 1) / 2).to_string(),
        );
        check(
            format!("What does this JS code log? Output only.\nconsole.log({x} * {x} + 3);"),
            (x * x + 3).to_string(),
        );
        check(
            format!("Sort numbers in descending order: {n}, {i}, -{i}"),
            format!("{n}, {i}, -{i}"),
        );
    }
}

#[test]
fn ambiguous_inputs_and_extra_instructions_are_preserved() {
    for s in [
        "The time is 23:05. What time will it be in 60 minutes? Give the answer in Japanese.",
        "What does this Python function print? Output only.\nprint(sum(range(2**60)))",
        "What does the following JavaScript print? Output only.\nconsole.log(window.name)",
        "What does this Python code print? Output only.\nprint(input())",
        "Find the least integer x such that x*x > 2",
        "A van carries 2 dogs per trip. How many trips to carry 9 turtles?",
        "Sort names alphabetically: Eve, Alex. Remove names that start with E.",
        "Today is Monday. What day will it be in 8 days? Describe in French.",
        "The box has 4 red balls. How many more do we need?",
    ] {
        assert_eq!(plan(s).answer, None, "{s}");
    }
}
