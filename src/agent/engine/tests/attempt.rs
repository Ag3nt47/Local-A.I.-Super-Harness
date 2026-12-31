use super::*;

#[tokio::test]
async fn a_step_is_done_when_the_check_passes_and_not_before() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    let (base, seen) = scripted(
        &[
            "I fixed it, all done!",
            &edit("high = 5", "high = 8"),
            &edit("high = 8", "high = 9"),
            "{\"bug\":false,\"why\":\"\"}",
        ],
        8192,
    )
    .await;
    let report = run(&job(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    assert!(
        report.diff.contains("+high = 9")
            && report.changed == ["limits.txt"]
            && report.risks.is_empty()
    );
    // The project itself is untouched until the run is applied.
    assert!(std::fs::read_to_string(s.project().join("limits.txt"))
        .unwrap()
        .contains("high = 5"));
    let prompts = seen.lock().unwrap();
    let text = |i: usize| {
        serde_json::from_str::<Value>(&prompts[i]).unwrap()["messages"][1]["content"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(text(0).contains("high = 5") && text(0).contains("error: high is not 9"));
    assert!(text(1).contains("Reply with one JSON object only."));
    assert!(
        text(2).contains("high = 8") && !text(2).contains("\"tool\":\"done\""),
        "the file is read again each turn, and no way to claim success"
    );
    let head = |t: &str| t.split("# Current content").next().unwrap().to_owned();
    assert_eq!(
        head(&text(0)),
        head(&text(2)),
        "the front stays the same for the server's cache"
    );
}

#[tokio::test]
async fn without_proof_the_result_says_so_and_a_reviewer_looks() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("check.sh", "true\n");
    let done = "{\"tool\":\"done\",\"summary\":\"ok\"}";
    let (base, seen) = scripted(
        &[
            &edit("high = 5", "high = 8"),
            done,
            "{\"bug\":true,\"why\":\"high is 8, not 9\"}",
            &edit("high = 8", "high = 9"),
            done,
        ],
        8192,
    )
    .await;
    let report = run(&job(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Unverified, "{:?}", kinds(&report));
    assert!(report.diff.contains("+high = 9"));
    assert!(seen.lock().unwrap()[3].contains("A reviewer found a fault: high is 8, not 9"));
}

#[tokio::test]
async fn a_form_that_does_not_land_is_swapped() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file(
        "app.py",
        "def low():\n    return 1\n\n\ndef high():\n    return 5\n",
    );
    s.file(
        "check.sh",
        "grep -q 'return 9' app.py || { echo 'error: high is 5'; exit 1; }\n",
    );
    let miss =
        |t: &str| json!({"tool":"edit_file","path":"app.py","find":t,"replace":"x"}).to_string();
    let (a, b) = (miss("nothing like it"), miss("or like this"));
    let (base, seen) = scripted(&[&a, &b, "```python\ndef high():\n    return 9\n```"], 8192).await;
    let mut j = job(&s, &base);
    j.goal = "Make high return 9 in app.py".into();
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let seen = seen.lock().unwrap();
    assert!(seen[1].contains("response_format") && !seen[2].contains("response_format"));
}
