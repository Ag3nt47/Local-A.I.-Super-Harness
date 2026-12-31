use super::*;

#[tokio::test]
async fn code_blocks_do_the_work_for_models_that_break_json() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file(
        "app.py",
        "def low():\n    return 1\n\n\ndef high():\n    return 5\n",
    );
    s.file("check.sh", "grep -q 'return 9' app.py && grep -q 'def low' app.py && test -f extra.py || { echo \"error: No module named 'extra'\"; exit 1; }\n");
    let (base, seen) = scripted(
        &[
            "The file is missing.\n```python\nX = 1\n```",
            "high is wrong.\n```python\ndef high():\n    return 9\n```",
        ],
        8192,
    )
    .await;
    std::fs::create_dir_all(s.0.join("home/models")).unwrap();
    let fit = Fit {
        code: true,
        speed: 1.0,
        ..Fit::default()
    };
    std::fs::write(
        profile::path("llama.cpp", "m").unwrap(),
        fit.json().to_string(),
    )
    .unwrap();
    let mut j = job(&s, &base);
    (j.goal, j.skip_profile) = ("Make high return 9 in app.py".into(), false);
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    assert_eq!(report.changed, ["app.py", "extra.py"]);
    assert!(
        report.diff.contains("-    return 5\n+    return 9") && !report.diff.contains("-def low")
    );
    let seen = seen.lock().unwrap();
    assert!(
        seen[0].contains("extra.py does not exist yet") && !seen[0].contains("response_format")
    );
    assert!(
        !seen[0].contains("# Files"),
        "no map of files that are shown anyway"
    );
}

#[tokio::test]
async fn a_model_that_only_talks_is_asked_for_one_named_function() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file(
        "app.py",
        "def low():\n    return 1\n\n\ndef high():\n    return 5\n",
    );
    s.file(
        "check.sh",
        "grep -q 'return 9' app.py || { echo 'error: high() is 5'; exit 1; }\n",
    );
    let (base, seen) = scripted(
        &[
            "It should be higher.",
            "Still too low.",
            "```python\ndef high():\n    return 9\n```",
        ],
        8192,
    )
    .await;
    std::fs::create_dir_all(s.0.join("home/models")).unwrap();
    let fit = Fit {
        code: true,
        edits: Some(0),
        speed: 1.0,
        ..Fit::default()
    };
    std::fs::write(
        profile::path("llama.cpp", "m").unwrap(),
        fit.json().to_string(),
    )
    .unwrap();
    let mut j = job(&s, &base);
    (j.goal, j.skip_profile) = ("Return a larger number".into(), false);
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let seen = seen.lock().unwrap();
    assert!(!seen[0].contains("Write only code"));
    assert!(
        seen[2].contains("the whole corrected function high")
            && !seen[2].contains("response_format")
    );
}
