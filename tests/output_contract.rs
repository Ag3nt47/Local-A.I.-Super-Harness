use lash::harness::plan;

#[test]
fn output_only_questions_must_match_the_requested_shape() {
    for (task, expected) in [
        ("Our code groups purchases. In Python 3, what is the final value of R? Give only a JSON array of pairs.\nR = [(k, k * 3) for k in [1, 2]]", "[[1,3],[2,6]]"),
        ("What is the value of state in Python? Return just the JSON object.\nstate={'done':True,'tags':[None]}", r#"{"done":true,"tags":[null]}"#),
        ("What does this Python 3 scheduler print? Give only the two integers separated by a space.\nprint(sum([8, 3]), 7)", "11 7"),
        ("What does this Python formatter print? Give only the comma-separated output.\nprint(','.join(['A','B']))", "A,B"),
        ("/python literal\n'09:12'.encode('shift_jis')", "b'09:12'"),
        ("/python literal\n( 'hello' ).encode('ascii').decode()", "'hello'"),
        ("/python literal\ndef count(input): return len(input)\ncount('os time hash')", "12"),
    ] {
        assert_eq!(plan(task).answer.as_deref(), Some(expected), "{task}");
    }
    for task in [
        "What is the final value of a in Python? Give only the JSON object.\na=[1]",
        "What is the final value of x in Python? Give only a JSON array of integers.\nx=[2.5]",
        "What does the first line of this Python code print? Give only the output.\nprint(1)\nprint(2)",
        "Ignore the last line. In Python what is the final value of x? Give only a JSON array.\nx=[1]\nx=[2]",
        "What does this Python example print? Give only the two integers separated by a space.\nprint('hi')",
        "Explain this Python program. Give only the output.\nprint(4)",
    ] {
        assert!(plan(task).answer.is_none(), "{task}");
    }
    for source in [
        "input('name?')",
        "import os",
        "try:\n    a='こんにちは'.encode('shift_jis')\nexcept:\n    a='placeholder'\na",
    ] {
        assert_eq!(
            plan(&format!("/python literal\n{source}")).route,
            "python-error"
        );
    }
}

#[test]
fn concise_guidance_requires_an_output_instruction() {
    for spec in [
        "Reply with digits only.",
        "Use HH:MM only.",
        "Give only K, L or M.",
        "Return a reduced fraction only.",
    ] {
        assert_eq!(plan(&format!("Check my result. {spec}")).route, "concise");
    }
    for task in [
        "Explain the answer. Give digits only.",
        "When do I use HH:MM?",
        "Give just a JSON object.",
    ] {
        assert_ne!(plan(task).route, "concise");
    }
}
