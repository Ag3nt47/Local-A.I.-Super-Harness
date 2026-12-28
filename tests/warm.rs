//! A warmed host keeps guests prepared and reuses Python instances. It must
//! give the same answers as a cold one, and no question may see another.
use lash::harness::{plan, warm};

const QUESTIONS: [(&str, &str, &str); 8] = [
    (
        "Python: What does squares([2, 3]) return? Return only the Python literal.\ndef squares(xs):\n    return {x: x*x for x in xs}",
        "python",
        "{2: 4, 3: 9}",
    ),
    (
        "Python: What does f('Level') return? Return only the Python literal.\ndef f(s):\n    t = s.lower()\n    return t == t[::-1], sorted(set(t))",
        "python",
        "(True, ['e', 'l', 'v'])",
    ),
    (
        "JavaScript: what does the last expression evaluate to? Return only the JSON array.\nconst xs = [1, 2, 3];\nxs.map(x => x * 2)",
        "javascript",
        "[2,4,6]",
    ),
    (
        "SQLite: what does this query return? Return only the JSON array.\nSELECT 1 UNION ALL SELECT 2 ORDER BY 1",
        "sqlite",
        "[1,2]",
    ),
    (
        "Python: which replacement makes every inner list independent and empty? Reply with the letter only.\ndef make(n): return ___\nA. [[]] * n\nB. [[] for _ in range(n)]\nC. [[None] for _ in range(n)]",
        "patch-check",
        "B",
    ),
    (
        "JavaScript: which replacement copies the object while preserving its meta nested object? Reply with the letter only.\nconst a = {id: 1, meta: {tags: [\"x\"]}};\nconst b = ___;\nA. a\nB. {...a}\nC. JSON.parse(JSON.stringify(a))",
        "patch-check",
        "C",
    ),
    ("/python\nkept = 5\nprint(kept * 2)", "python", "10"),
    ("/python literal\n[i * i for i in range(5)]", "python", "[0, 1, 4, 9, 16]"),
];

fn check(round: &str) {
    for (question, route, answer) in QUESTIONS {
        let p = plan(question);
        assert_eq!(
            (p.route, p.answer.as_deref()),
            (route, Some(answer)),
            "{round}: {question}"
        );
    }
    // A name bound by an earlier question does not exist in a later one.
    assert_eq!(
        plan("/python\nprint(kept)").route,
        "python-error",
        "{round}"
    );
    // Neither a snippet that outgrows its starting memory nor one stopped in
    // the middle of a call affects the next question.
    let big = plan("/python\nprint(len('ab' * 600000))");
    assert_eq!(big.answer.as_deref(), Some("1200000"), "{round}");
}

#[test]
fn warm_and_cold_hosts_agree() {
    check("cold");
    warm();
    warm();
    for round in ["warming", "warm", "reused", "reused again"] {
        check(round);
    }
    assert_eq!(plan("/python\nwhile True: pass").route, "python-error");
    check("after a stopped snippet");
}
