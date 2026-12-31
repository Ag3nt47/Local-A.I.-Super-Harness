use super::*;

#[tokio::test]
async fn failures_lead_to_samples_then_a_bigger_model_then_a_lesson() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    let wrong: Vec<String> = (10..30)
        .map(|n| edit("high = 5", &format!("high = {n}")))
        .collect();
    let wrong: Vec<&str> = wrong.iter().map(String::as_str).collect();
    let (base, _) = scripted(&wrong, 8192).await;
    let (big, asked) = scripted(
        &[
            &edit("high = 5", "high = 9"),
            "{\"bug\":false,\"why\":\"\"}",
        ],
        32_768,
    )
    .await;
    let mut j = job(&s, &base);
    (j.tries, j.samples) = (Some(2), Some(3));
    j.roles = vec![format!("escalate=big@{big}")];
    let report = run(&j).await.unwrap();
    let kinds = kinds(&report);
    assert_eq!(report.verdict, Verdict::Verified, "{kinds:?}");
    assert_eq!(kinds.iter().filter(|k| *k == "attempt").count(), 3);
    assert!(
        kinds.contains(&"escalate".into())
            && kinds.contains(&"learned".into())
            && kinds.contains(&"stuck".into())
    );
    assert!(asked.lock().unwrap()[0].contains("Earlier attempts that failed"));
    let memory = Memory::open(&s.project()).unwrap();
    assert!(memory.lessons()[0].contains("high is not 9"));
    assert!(std::fs::read_to_string(memory.pairs())
        .unwrap()
        .contains("\"chosen\""));
    // The same failure again: the known fix runs without any model call.
    let (silent, asked) = scripted(&[], 8192).await;
    let report = run(&job(&s, &silent)).await.unwrap();
    assert_eq!((report.verdict, report.calls), (Verdict::Verified, 0));
    assert!(asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_unsolved_step_leaves_nothing_behind() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    let (base, _) = scripted(
        &[
            &edit("high = 5", "high = 6"),
            &edit("high = 6", "high = 5"),
            &edit("low = 1", "low = 2"),
        ],
        8192,
    )
    .await;
    let mut j = job(&s, &base);
    (j.tries, j.samples) = (Some(1), Some(1));
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Failed);
    assert!(report.diff.is_empty() && report.left.contains("high is not 9"));
    assert!(kinds(&report).contains(&"stuck".into()));
}

#[tokio::test]
async fn part_of_the_work_survives_a_run_that_fails() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    // This one breaks the test that the first step fixed.
    let harm =
        json!({"tool":"edit_file","path":"shop/a.py","find":"return 1","replace":"return 2"})
            .to_string();
    let good =
        json!({"tool":"edit_file","path":"shop/a.py","find":"return 0","replace":"return 1"})
            .to_string();
    let (base, _) = scripted(
        &[
            &good, &harm, "no", "no", "no", "no", "no", "no", "no", "no", "no", "no", "no", "no",
            "no", "no",
        ],
        16384,
    )
    .await;
    let job = Job {
        tries: Some(1),
        samples: Some(1),
        forget: true,
        ..job(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Partial);
    assert_eq!(report.changed, ["shop/a.py"]);
    assert!(report.diff.contains("+    return 1") && !report.diff.contains("return 2"));
}
