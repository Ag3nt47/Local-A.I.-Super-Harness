//! What a failing test calls, from the run of a check to the order of tries.
use super::{super::standing::Standing, *};
use crate::agent::{
    graph::{State, Step},
    place::{rank, Clues},
    suite::{Case, Tally},
};

const PYTHON: &str = "python3 -m unittest -q";

/// `render` is right and `size` is not, but the test only calls `render`.
fn two_functions(s: &Scratch) {
    s.file(
        "app.py",
        "def render(items):\n    return f'{size(items)} items'\n\n\ndef size(items):\n    return len(items) - 1\n",
    );
    s.file(
        "test_app.py",
        "import unittest\nfrom app import render\n\n\nclass T(unittest.TestCase):\n    def test_render(self):\n        self.assertEqual(render('ab'), '2 items')\n\n    def test_render_none(self):\n        self.assertEqual(render(''), '0 items')\n",
    );
}

fn has_python() -> bool {
    let out = std::process::Command::new("python3")
        .arg("--version")
        .output();
    out.is_ok_and(|o| o.status.success())
}

fn step(test: &str) -> Step {
    Step {
        id: 1,
        goal: String::new(),
        files: Vec::new(),
        check: None,
        needs: Vec::new(),
        state: State::Todo,
        tries: 0,
        tests: vec![test.into()],
    }
}

#[tokio::test]
async fn the_calls_of_a_failing_test_lead_to_the_inner_function() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    two_functions(&s);
    if !has_python() {
        return;
    }
    let right =
        json!({"tool":"edit_file","path":"app.py","find":"len(items) - 1","replace":"len(items)"});
    let (base, seen) = scripted(
        &[&right.to_string(), "{\"bug\":false,\"why\":\"\"}"],
        16_384,
    )
    .await;
    let job = Job {
        goal: "render in app.py says how many items there are.".into(),
        checks: vec![PYTHON.into()],
        ..job(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let events = record::read(&report.dir).unwrap();
    let probe = events.iter().find(|e| e["kind"] == "probe").unwrap();
    assert_eq!(probe["test"], "test_app.T.test_render");
    let calls = "render('ab') -> '1 items'\n  size('ab') -> 1";
    assert_eq!(probe["calls"], calls);
    assert_eq!(probe["ran"], json!(["app.py:size", "app.py:render"]));
    let first: Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
    assert!(first["messages"].to_string().contains("size('ab') -> 1"));
}

#[tokio::test]
async fn a_test_is_not_mistaken_for_one_with_a_longer_name() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    two_functions(&s);
    if !has_python() {
        return;
    }
    let (base, _) = scripted(&[], 8192).await;
    let all = Job {
        checks: vec![PYTHON.into()],
        ..job(&s, &base)
    };
    let case = |name: &str, text: &str| Case {
        id: format!("test_app.T.{name}"),
        name: name.into(),
        text: text.into(),
        whole: false,
    };
    let now = |red: Vec<Case>, log: &str| Standing {
        log: log.into(),
        tally: Tally {
            known: true,
            passed: Some(0),
            red,
        },
        ..Standing::default()
    };
    let (long, short) = (case("test_render_none", "b"), case("test_render", "a"));
    let both = now(vec![long.clone(), short], "a");
    with_engine(&all, |engine| {
        let own = step("test_app.T.test_render");
        let seen = engine.probe(&own, &both).unwrap();
        assert!(seen.text.starts_with("render('ab')"), "{}", seen.text);
        let clues = Clues {
            rule: "",
            cause: "",
            log: "",
            gaps: &[],
            ran: &seen.ran,
        };
        let places = rank(&engine.kit.atlas, &["app.py".into()], &clues);
        let names: Vec<&str> = places.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["size", "render"]);
        // A whole class is as good a name for a test.
        assert!(engine.probe(&step("test_app.T"), &both).is_some());
        // The step's own test passes: only what the log is about is watched.
        assert!(engine.probe(&own, &now(vec![long.clone()], "c")).is_none());
        let seen = engine.probe(&own, &now(vec![long], "b")).unwrap();
        assert!(seen.text.starts_with("render('')"), "{}", seen.text);
    })
    .await;
    let off = Job {
        without: vec!["probe".into()],
        ..all
    };
    with_engine(&off, |engine| {
        let own = step("test_app.T.test_render");
        assert!(engine.probe(&own, &both).is_none());
    })
    .await;
}
