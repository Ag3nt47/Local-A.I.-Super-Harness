//! Steps made from tests are taken up in visits, by turns.
use super::*;

/// A change of one shop file from `return 0`, or from another number.
fn give(name: &str, was: u8, now: u8) -> String {
    json!({"tool":"edit_file","path":format!("shop/{name}.py"),"find":format!("return {was}"),"replace":format!("return {now}")}).to_string()
}

/// A run on a suite of four without memory. No goal, no rules.
fn shop(s: &Scratch, base: &str) -> Job {
    Job {
        goal: "Every get function of the shop returns 1.".into(),
        forget: true,
        ..job(s, base)
    }
}

fn events(report: &Report, kind: &str) -> Vec<Value> {
    let all = record::read(&report.dir).unwrap();
    all.into_iter().filter(|e| e["kind"] == kind).collect()
}

/// The steps in the order in which they were visited.
fn order(report: &Report) -> Vec<u64> {
    let visits = events(report, "visit");
    visits.iter().map(|e| e["step"].as_u64().unwrap()).collect()
}

/// The prompt and the heat of a request.
fn asked(seen: &str) -> (String, f64) {
    let sent: Value = serde_json::from_str(seen).unwrap();
    let text = sent["messages"][1]["content"].as_str().unwrap().to_owned();
    (text, sent["temperature"].as_f64().unwrap())
}

#[tokio::test]
async fn a_useless_edit_is_never_shown_again() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let script = [
        give("a", 0, 7),
        give("b", 0, 1),
        give("c", 0, 1),
        give("d", 0, 1),
        give("a", 0, 1),
    ];
    let script: Vec<&str> = script.iter().map(String::as_str).collect();
    let (base, seen) = scripted(&script, 16_384).await;
    let report = run(&shop(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert_eq!(order(&report), [1, 2, 3, 4, 1]);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 5);
    let (later, heat) = asked(&seen[4]);
    let (_, files) = later.split_once("# Current content").unwrap();
    assert!(files.contains("def get_a():\n") && files.contains("return 0"));
    assert!(!later.contains("return 7") && !later.contains("# So far"));
    assert!(heat > 0.0 && asked(&seen[0]).1 == 0.0);
}

#[tokio::test]
async fn every_step_is_seen_before_any_is_seen_twice() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let (base, _) = scripted(&["I cannot do this."; 40], 16_384).await;
    let report = run(&shop(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Failed);
    assert_eq!(order(&report), [1, 2, 3, 4].repeat(5));
    assert_eq!(events(&report, "parked").len(), 4);
}

#[tokio::test]
async fn a_run_without_a_time_limit_ends() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let good = ["a", "c", "d"].map(|n| give(n, 0, 1));
    let wrong: Vec<String> = (2..9).map(|n| give("b", 0, n)).collect();
    let mut script = vec![&good[0], &wrong[0], &good[1], &good[2]];
    script.extend(&wrong[1..]);
    let script: Vec<&str> = script.into_iter().map(String::as_str).collect();
    let (base, seen) = scripted(&script, 16_384).await;
    let report = run(&shop(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Partial);
    assert_eq!(order(&report), [1, 2, 3, 4, 2, 2, 2, 2]);
    assert_eq!(events(&report, "parked")[0]["step"], 2);
    assert_eq!(seen.lock().unwrap().len(), 8);
    assert!(!report.diff.contains("shop/b.py"));
}

#[tokio::test]
async fn a_gain_is_kept_and_gets_a_follow_up() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let script = [
        // The step about a makes b pass. It goes on from there.
        give("b", 0, 1),
        give("a", 0, 1),
        give("c", 0, 1),
        give("d", 0, 1),
    ];
    let script: Vec<&str> = script.iter().map(String::as_str).collect();
    let (base, seen) = scripted(&script, 16_384).await;
    let report = run(&shop(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert_eq!(events(&report, "kept").len(), 1);
    // The step about b was reached along the way and costs no reply.
    assert_eq!(order(&report), [1, 3, 4]);
    let (second, heat) = asked(&seen.lock().unwrap()[1]);
    assert!(second.contains("# So far") && second.contains("This change is kept."));
    assert_eq!(heat, 0.0);
}

#[tokio::test]
async fn a_failure_that_moves_gets_a_follow_up_and_leaves_nothing() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    // The test about a stops one line later once the function returns 5.
    s.file("check.sh", "bad=0\nfor n in a b c d; do\n  if ! grep -q 'return 1' shop/$n.py; then\n    bad=1\n    line=5\n    grep -q 'return 5' shop/$n.py && line=6\n    echo \"FAIL: test_$n (tests.test_shop.T.test_$n)\"\n    echo \"  File \\\"$PWD/tests/test_shop.py\\\", line $line, in test_$n\"\n    echo \"AssertionError: get_$n is not 1\"\n    echo ======\n  fi\ndone\necho 'Ran 4 tests in 0.1s'\nexit $bad\n");
    let good = ["b", "c", "d"].map(|n| give(n, 0, 1));
    let (moved, useless) = (give("a", 0, 5), give("a", 5, 7));
    let script = [&moved, &useless, &good[0], &good[1], &good[2]];
    let (base, seen) = scripted(&script.map(String::as_str), 16_384).await;
    let job = Job {
        tries: Some(1),
        ..shop(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(order(&report), [1, 2, 3, 4]);
    let seen = seen.lock().unwrap();
    assert!(asked(&seen[1]).0.contains("return 5") && seen.len() == 5);
    assert_eq!(report.verdict, Verdict::Partial);
    assert_eq!(report.changed, ["shop/b.py", "shop/c.py", "shop/d.py"]);
}

#[tokio::test]
async fn a_parked_step_wakes_when_its_file_changes_for_good() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let good = ["a", "b", "c", "d"].map(|n| give(n, 0, 1));
    let script = ["no", &good[0], &good[1], &good[2], &good[3]];
    let (base, _) = scripted(&script, 16_384).await;
    let job = Job {
        tries: Some(1),
        ..shop(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(events(&report, "parked").len(), 1);
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
}

#[tokio::test]
async fn a_form_that_does_not_land_is_swapped_from_visit_to_visit() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let good = ["b", "c", "d"].map(|n| give(n, 0, 1));
    let miss = [3, 4, 5].map(|n| give("a", n, 1));
    let code = "```python\ndef get_a():\n    return 1\n```";
    let script = [
        &miss[0], &good[0], &good[1], &good[2], &miss[1], &miss[2], code,
    ];
    let (base, seen) = scripted(&script, 16_384).await;
    let report = run(&shop(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    let seen = seen.lock().unwrap();
    assert!(seen[5].contains("response_format") && !seen[6].contains("response_format"));
}

/// Like `scripted`, but the server refuses once the script is used up.
async fn mortal(replies: &[String]) -> String {
    use axum::{
        http::StatusCode,
        routing::{get, post},
        Json, Router,
    };
    let left = Arc::new(std::sync::Mutex::new(replies.to_vec()));
    let answer = move |Json(_): Json<Value>| async move {
        let mut left = left.lock().unwrap();
        if left.is_empty() {
            let gone = json!({"error":{"message":"gone"}});
            return (StatusCode::SERVICE_UNAVAILABLE, Json(gone));
        }
        let text = left.remove(0);
        let reply = json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":0,"completion_tokens":1}});
        (StatusCode::OK, Json(reply))
    };
    let props = json!({"default_generation_settings":{"n_ctx":16_384},"total_slots":2});
    let app = Router::new()
        .route("/props", get(move || async move { Json(props) }))
        .route("/v1/chat/completions", post(answer));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    base
}

#[tokio::test]
async fn a_lost_server_keeps_what_was_proven() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let base = mortal(&[give("a", 0, 1)]).await;
    let report = run(&shop(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Partial);
    assert_eq!(report.changed, ["shop/a.py"]);
    assert_eq!(order(&report), [1, 2, 3], "two calls in a row end the run");
    // A server that never answered is an error, as before.
    let base = mortal(&[]).await;
    assert!(run(&shop(&s, &base)).await.is_err());
}

#[tokio::test]
async fn repair_is_the_old_loop() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let script = [
        give("a", 0, 7),
        give("a", 7, 1),
        give("b", 0, 1),
        give("c", 0, 1),
        give("d", 0, 1),
    ];
    let script: Vec<&str> = script.iter().map(String::as_str).collect();
    let (base, seen) = scripted(&script, 16_384).await;
    let repair = Job {
        retry: Retry::Repair,
        ..shop(&s, &base)
    };
    let report = run(&repair).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert!(order(&report).is_empty());
    let (second, _) = asked(&seen.lock().unwrap()[1]);
    assert!(second.contains("return 7") && second.contains("# So far"));

    // A step without tests is repaired under both.
    for retry in [Retry::Fresh, Retry::Repair] {
        let (base, seen) = scripted(
            &[&edit("high = 5", "high = 8"), &edit("high = 8", "high = 9")],
            8192,
        )
        .await;
        s.file(
            "check.sh",
            "grep -q 'high = 9' limits.txt || { echo 'error: high is not 9'; exit 1; }\n",
        );
        let job = Job {
            retry,
            forget: true,
            ..job(&s, &base)
        };
        let report = run(&job).await.unwrap();
        assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
        assert!(order(&report).is_empty());
        assert!(seen.lock().unwrap()[1].contains("# So far"));
    }
}

#[tokio::test]
async fn a_change_that_was_judged_is_not_checked_again() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let same = give("a", 0, 7);
    let script = [
        &same,
        "I cannot do this.",
        "I cannot do this.",
        "I cannot do this.",
        &same,
    ];
    let (base, _) = scripted(&script, 16_384).await;
    let job = Job {
        units: Some(500),
        ..shop(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(order(&report), [1, 2, 3, 4, 1]);
    assert_eq!(events(&report, "tool").len(), 1);
    assert_eq!(events(&report, "stuck").len(), 1);
    // One before the run and one after it, one for each visit, one change.
    assert_eq!(events(&report, "check").len(), 8);
}

#[tokio::test]
async fn a_look_at_a_file_does_not_end_a_visit() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let look = |word: &str| json!({"tool":"search","text":word}).to_string();
    let good = ["a", "b", "c", "d"].map(|n| give(n, 0, 1));
    let script = [
        &look("get_a"),
        &look("get_b"),
        &good[0],
        &good[1],
        &good[2],
        &good[3],
    ];
    let script = script.map(String::as_str);
    let (base, _) = scripted(&script, 16_384).await;
    let mut job = shop(&s, &base);
    job.goal = "Every get function of the shop returns 1. See get_a.".into();
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    assert_eq!(order(&report), [1, 2, 3, 4]);
}

#[tokio::test]
async fn a_bigger_model_comes_before_a_step_is_parked() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let good = ["b", "c", "d"].map(|n| give(n, 0, 1));
    let wrong = [give("a", 0, 6), give("a", 0, 7)];
    let script = [&wrong[0], &good[0], &good[1], &good[2], &wrong[1]];
    let (base, _) = scripted(&script.map(String::as_str), 16_384).await;
    let (big, seen) = scripted(&[&give("a", 0, 1)], 16_384).await;
    let job = Job {
        tries: Some(2),
        roles: vec![format!("escalate=big@{big}")],
        forget: false,
        ..shop(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert_eq!(order(&report), [1, 2, 3, 4, 1, 1]);
    assert_eq!(seen.lock().unwrap().len(), 1);
    // The first replies of both earlier visits are there to learn from.
    let pairs = std::fs::read_to_string(Memory::open(&s.project()).unwrap().pairs()).unwrap();
    for wrong in ["return 6", "return 7"] {
        assert!(pairs.contains(wrong), "{pairs}");
    }
}

/// The check of the suite of four, for a runner that also counts tests in the
/// files that the model may change.
const OWN_TESTS: &str = "bad=0\nfor n in a b c d; do\n  if ! grep -q 'return 1' shop/$n.py; then\n    bad=1\n    echo \"FAIL: test_$n (tests.test_shop.T.test_$n)\"\n    echo \"AssertionError: get_$n is not 1\"\n    echo ======\n  fi\ndone\nk=$(cat shop/*.py | grep -c 'def test_')\necho \"Ran $((4+k)) tests in 0.1s\"\nexit $bad\n";

#[tokio::test]
async fn a_test_that_the_change_brings_along_is_no_gain() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    s.file("check.sh", OWN_TESTS);
    let script: Vec<String> = (0..60)
        .map(|i| {
            let name = ["a", "b", "c", "d"][i % 4];
            json!({"tool":"edit_file","path":format!("shop/{name}.py"),"find":"    return 0","replace":format!("    return 0\n\ndef test_{i}():\n    pass\n")}).to_string()
        })
        .collect();
    let script: Vec<&str> = script.iter().map(String::as_str).collect();
    let (base, seen) = scripted(&script, 16_384).await;
    let report = run(&shop(&s, &base)).await.unwrap();
    assert_eq!(order(&report), [1, 2, 3, 4].repeat(5));
    assert_eq!(events(&report, "parked").len(), 4);
    assert_eq!(seen.lock().unwrap().len(), 20);
    // Nothing useless is kept.
    assert!(events(&report, "kept").is_empty() && report.changed.is_empty());
}

/// A run under --strict in which the reviewer finds one fault, in step d.
async fn sent_back(s: &Scratch, after: &[&str]) -> Report {
    suite_of_four(s);
    let fine = "{\"bug\":false,\"why\":\"\"}";
    let bug = "{\"bug\":true,\"why\":\"what of None?\"}";
    let (reviewer, _) = scripted(&[fine, fine, fine, bug, fine], 16_384).await;
    let good = ["a", "b", "c", "d"].map(|n| give(n, 0, 1));
    let mut script: Vec<&str> = good.iter().map(String::as_str).collect();
    script.extend(after);
    script.push(&good[3]);
    let (base, _) = scripted(&script, 16_384).await;
    let job = Job {
        strict: true,
        roles: vec![format!("reviewer=r@{reviewer}")],
        ..shop(s, &base)
    };
    run(&job).await.unwrap()
}

#[tokio::test]
async fn work_that_was_sent_back_outlasts_an_unreadable_reply() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    let report = sent_back(&s, &["sorry"]).await;
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert_eq!(order(&report), [1, 2, 3, 4]);
}

#[tokio::test]
async fn a_passing_change_that_was_sent_back_may_come_again() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    // So many that the visit ends and the work is taken back.
    let report = sent_back(&s, &["sorry"; 4]).await;
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert_eq!(order(&report), [1, 2, 3, 4, 4]);
    assert!(events(&report, "stuck").is_empty());
}

#[tokio::test]
async fn a_lost_reply_is_not_paired_with_an_answer_for_other_files() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    // Two of the functions share a file.
    s.file(
        "shop/a.py",
        "def get_b():\n    return 'b0'\n\ndef get_a():\n    return 'a0'\n",
    );
    s.file("check.sh", "bad=0\nfor n in a b c d; do\n  case $n in\n    a|b) grep -q \"'${n}1'\" shop/a.py ;;\n    *) grep -q 'return 1' shop/$n.py ;;\n  esac\n  if [ $? != 0 ]; then\n    bad=1\n    echo \"FAIL: test_$n (tests.test_shop.T.test_$n)\"\n    echo \"AssertionError: get_$n of shop/a.py is wrong\"\n    echo ======\n  fi\ndone\necho 'Ran 4 tests in 0.1s'\nexit $bad\n");
    let edit = |find: &str, new: &str| {
        json!({"tool":"edit_file","path":"shop/a.py","find":find,"replace":new}).to_string()
    };
    let script = [
        edit("'a0'", "'a7'"),
        edit("'b0'", "'b1'"),
        give("c", 0, 1),
        give("d", 0, 1),
        // This one fails on the files that the answer is for.
        edit("'a0'", "'a8'"),
        edit("'a0'", "'a1'"),
    ];
    let (base, _) = scripted(&script.each_ref().map(String::as_str), 16_384).await;
    let job = Job {
        forget: false,
        ..shop(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert_eq!(order(&report), [1, 2, 3, 4, 1, 1]);
    let pairs = std::fs::read_to_string(Memory::open(&s.project()).unwrap().pairs()).unwrap();
    assert!(pairs.contains("'a8'") && !pairs.contains("'a7'"), "{pairs}");
    assert!(!pairs.contains("return 'b0'"), "{pairs}");
    assert_eq!(events(&report, "learned").len(), 1);
}

/// The worth of a change after which the checks stand like this.
fn worth_of(now: Standing, before: &Standing) -> i64 {
    use super::super::attempt::{worth, Trial};
    let trial = Trial {
        raw: String::new(),
        call: crate::agent::format::Call {
            tool: "edit_file".into(),
            args: serde_json::Map::new(),
        },
        outcome: tools::Outcome {
            text: String::new(),
            ok: true,
            changed: None,
        },
        standing: Some(now),
    };
    worth(&trial, before)
}

#[test]
fn damage_is_worse_than_no_effect() {
    let standing = |failing, signature: &str| Standing {
        failing: Some(failing),
        signature: signature.into(),
        ..Standing::default()
    };
    let before = standing(3, "a");
    let worth = |failing, signature: &str| worth_of(standing(failing, signature), &before);
    assert!(worth(2, "a") > worth(3, "b") && worth(3, "b") > worth(3, "a"));
    assert!(worth(3, "a") > worth(4, "b") && worth(4, "b") > worth(5, "b"));
}

/// How the checks stand after this output.
fn standing(output: &str) -> Standing {
    use crate::agent::{suite, trim};
    Standing {
        failing: super::super::standing::failing(output),
        signature: trim::signature(&trim::cause(output)),
        tally: suite::read(output),
        ..Standing::default()
    }
}

fn cargo(red: &[&str], passed: usize) -> Standing {
    let lines: String = red
        .iter()
        .map(|r| format!("test {r} ... FAILED\n"))
        .collect();
    standing(&format!(
        "running 9 tests\n{lines}\ntest result: FAILED. {passed} passed; {} failed; 0 ignored\n",
        red.len()
    ))
}

#[test]
fn a_proven_gain_is_worth_more_than_fewer_failures() {
    let before = cargo(&["a", "b", "c", "d"], 5);
    let worth = |now| worth_of(now, &before);
    let gain = worth(cargo(&["a", "b", "c"], 6));
    let none = worth(before.clone());
    let own_test = worth(cargo(&["a", "b", "c", "d"], 6));
    let trade = worth(cargo(&["a", "z"], 7));
    let gone = worth(standing(
        "error[E0425]: cannot find value `x` in this scope\nerror: could not compile `p` (lib test) due to 1 previous error\n",
    ));
    assert!(worth(cargo(&["a"], 8)) > gain && gain > none);
    assert!(own_test == none && none > trade && trade > gone);
    // All tests pass and the next check fails: that is further, not unknown.
    let mut later = standing("error: line too long");
    later.passed = 1;
    assert!(worth_of(later.clone(), &before) > none);
    assert!(worth_of(before.clone(), &later) < worth_of(later.clone(), &later));
}

#[test]
fn tests_that_do_not_load_are_damage_and_loading_them_is_progress() {
    // One failure stands for the whole file.
    let node = |cases: &str, pass: usize, fail: usize| {
        standing(&format!("{cases}# pass {pass}\n# fail {fail}\n"))
    };
    let case = |n: &str| {
        format!("not ok 1 - get {n}\n  ---\n  location: '/w/tests/shop.test.js:1:1'\n  ...\n")
    };
    let four = node(&["a", "b", "c", "d"].map(case).concat(), 0, 4);
    let whole = node(
        "not ok 1 - tests/shop.test.js\n  ---\n  exitCode: 1\n  ...\n",
        0,
        1,
    );
    let gain = node(&["a", "c", "d"].map(case).concat(), 1, 3);
    let none = worth_of(four.clone(), &four);
    assert!(worth_of(gain, &four) > none && none > worth_of(whole.clone(), &four));
    // The other way around more failures are to be seen, and that is progress.
    let whole = standing("ERROR tests/test_shop.py\n==== 1 error in 0.1s ====\n");
    let loads = standing("FAILED tests/test_shop.py::test_a\nFAILED tests/test_shop.py::test_b\n==== 2 failed in 0.1s ====\n");
    assert!(worth_of(loads, &whole) > worth_of(whole.clone(), &whole));
}

#[tokio::test]
async fn a_proven_gain_wins_over_a_sample_that_loads_no_tests() {
    // The runner reports one failure for a file that does not load.
    let check = "if grep -q nothing shop/a.py; then\n  echo 'not ok 1 - tests/shop.test.js'\n  echo '  ---'\n  echo '  exitCode: 1'\n  echo '  ...'\n  echo '# pass 0'\n  echo '# fail 1'\n  exit 1\nfi\nr=0\nfor n in a b c d; do\n  if ! grep -q 'return 1' shop/$n.py; then\n    r=$((r+1))\n    echo \"not ok 1 - test_$n\"\n    echo '  ---'\n    echo \"  error: 'get_$n is not 1'\"\n    echo '  ...'\n  fi\ndone\necho \"# pass $((4-r))\"\necho \"# fail $r\"\n[ $r = 0 ]\n";
    let gain = give("b", 0, 1);
    let damage = edit_shop("import nothing\n\ndef get_a():");
    for script in [[&gain, &damage], [&damage, &gain]] {
        let s = Scratch::new();
        let _lock = bench(&s).await;
        suite_of_four(&s);
        s.file("check.sh", check);
        let (base, _) = scripted(&script.map(String::as_str), 16_384).await;
        let job = Job {
            samples: Some(2),
            tries: Some(1),
            ..shop(&s, &base)
        };
        let report = run(&job).await.unwrap();
        assert_eq!(report.changed, ["shop/b.py"], "{:?}", kinds(&report));
        assert_eq!(report.verdict, Verdict::Partial);
    }
}

fn edit_shop(head: &str) -> String {
    json!({"tool":"edit_file","path":"shop/a.py","find":"def get_a():","replace":head}).to_string()
}
