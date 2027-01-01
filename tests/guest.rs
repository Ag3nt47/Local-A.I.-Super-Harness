use lash::harness::{plan, plan_with_guest};

#[test]
fn isolated_python_handles_calls_and_bounded_output() {
    // Production permits one active interpreter, so exercise it sequentially.
    python_compatibility_preserves_operands_and_checks_types();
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
    for (prompt, expected) in [
        ("Python: What does price(2) return? Answer only.\ntax = 7\ndef price(n):\n    return n*tax", "14"),
        // The two full-set answers that the first 0.6.4 candidate lost.
        ("Python: What does f([1, 2, 1, 1], 3) return? Return only the Python literal.\n```python\ndef f(keys, value):\n    d = dict.fromkeys(keys, value)\n    for i, k in enumerate(d.copy(), 1):\n        if d[k] == d[i]:\n            del d[i]\n    return d\n```", "{}"),
        ("Python: What does f(['1', '2', '44']) return? Return only the Python literal.\n```python\ndef f(nums):\n    return ['{0:{fill}>{width}}'.format(val, **{'fill': '0', 'width': nums[0]}) for val in nums[1:]]\n```", "['2', '44']"),
        ("Python: What does last('café') return? Return only the Python literal.\ndef last(s):\n    return s[-1]", "'é'"),
    ] {
        assert_eq!(plan(prompt).answer.as_deref(), Some(expected), "{prompt}");
    }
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

fn python_compatibility_preserves_operands_and_checks_types() {
    for (expr, expected) in [
        ("items = [9, 8, 7]\ndel items[-2]\nitems", "[9, 7]"),
        ("data={'OK': 1}\ndel data[str.upper('ok')]\ndata", "{}"),
        ("str.isascii('øñabc'[2:])", "True"),
        ("'str.upper(x)' # del a[b]", "'str.upper(x)'"),
    ] {
        let result = plan(&format!("/python literal\n{expr}"));
        assert_eq!(result.answer.as_deref(), Some(expected), "{expr}");
    }
    for expr in ["del (1,2)[0]", "str.upper(b'abc')", "data={}\ndel data[0]"] {
        assert_eq!(
            plan(&format!("/python literal\n{expr}")).route,
            "python-error"
        );
    }
}
