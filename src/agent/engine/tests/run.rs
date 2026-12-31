use super::*;

#[tokio::test]
async fn a_plan_runs_step_by_step_with_its_own_checks() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("plan.json", r#"{"steps":[{"goal":"Set high to 9 in limits.txt","check":"sh check.sh","needs":[2]},{"goal":"Set low to 0 in limits.txt","files":["limits.txt"],"check":"grep -q 'low = 0' limits.txt"}]}"#);
    let ok = "{\"bug\":false,\"why\":\"\"}";
    let (base, seen) = scripted(
        &[
            &edit("low = 1", "low = 0"),
            ok,
            &edit("high = 5", "high = 9"),
            ok,
        ],
        8192,
    )
    .await;
    let mut j = job(&s, &base);
    j.plan = Some(s.project().join("plan.json"));
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let seen = seen.lock().unwrap();
    assert!(seen[0].contains("[>] 2. Set low to 0"));
    assert!(
        seen[2].contains("[x] 2. Set low to 0") && !seen[2].contains("\\\"replace\\\":\\\"low = 0"),
        "a step starts without the last one's turns"
    );
    assert!(std::fs::read_to_string(report.dir.join("plan.json"))
        .unwrap()
        .contains("\"done\""));
}

#[tokio::test]
async fn failing_tests_become_steps_and_every_gain_is_kept() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let set = |n: &str, v: &str| {
        json!({"tool":"edit_file","path":format!("shop/{n}.py"),"find":"return 0","replace":format!("return {v}")}).to_string()
    };
    let (base, seen) = scripted(
        &[
            &set("a", "1"),
            // The step about b first makes c pass. That is not lost.
            &set("c", "1"),
            "I cannot do this.",
            "I cannot do this.",
            "I cannot do this.",
            "I cannot do this.",
            "I cannot do this.",
            "I cannot do this.",
            "I cannot do this.",
            "I cannot do this.",
            &set("d", "1"),
            // The second round comes back to what is left.
            &set("b", "1"),
        ],
        16384,
    )
    .await;
    let job = Job {
        goal: "Every get function of the shop returns 1. get_b is the second.".into(),
        tries: Some(2),
        samples: Some(1),
        forget: true,
        ..job(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    assert_eq!(report.changed.len(), 4);
    let kinds = kinds(&report);
    assert_eq!(kinds.iter().filter(|k| *k == "kept").count(), 1);
    assert_eq!(kinds.iter().filter(|k| *k == "round").count(), 1);
    let asked = seen.lock().unwrap();
    let first = asked[0].to_string();
    assert!(
        first.contains("Make the test test_a pass")
            && first.contains("self.assertEqual(get_a(), 1)")
    );
    assert!(!first.contains("get_b is not 1"), "only its own failure");
    assert!(asked[1].to_string().contains("get_b is the second."));
}
