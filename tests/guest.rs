use lash::harness::{plan, plan_with_guest};

#[test]
fn isolated_python_handles_calls_and_bounded_output() {
    let task = "Python: What does totals([2, 5, 1]) return? Return only the Python literal.\n```python\ndef totals(nums):\n    out = []\n    for v in nums:\n        out.append(v + sum(out))\n    return out\n```";
    let reply = plan(task);
    assert_eq!(reply.route, "python");
    assert_eq!(reply.answer.as_deref(), Some("[2, 7, 10]"));
    assert!(plan_with_guest(task, false).answer.is_none());
    assert_eq!(
        plan("What does this Python code print?\nprint({x:x*x for x in range(3)})")
            .answer
            .as_deref(),
        Some("{0: 0, 1: 1, 2: 4}")
    );
    assert_eq!(
        plan("/python literal\n'|'.join(str(x*x) for x in range(3))")
            .answer
            .as_deref(),
        Some("'0|1|4'")
    );
    for query in [
        "What does the last line print? Answer only.\nprint(1)\nprint(2)",
        "Explain this Python code.\nprint(2**4)",
        "What does this print? Explain.\nprint(2**4)",
        "/python\nprint('REMEMBER: buy')",
        "/python\nprint('ADD_AI: test')",
        "/python\nprint('x'*100000000)",
        "/python literal\nimport random\nrandom.random()",
        "Python: What does this print? Number only.\nprint('3.4 kg')",
    ] {
        let p = plan(query);
        if query.starts_with("/python") {
            assert_eq!(p.route, "python-error", "{query}");
        } else {
            assert!(p.answer.is_none(), "{query}");
        }
    }
}
