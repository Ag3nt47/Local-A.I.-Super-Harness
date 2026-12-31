use super::*;

#[tokio::test]
async fn a_forgotten_import_costs_no_turn() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("queue_.py", "def rows(items):\n    return items\n");
    s.file("check.sh", "grep -q 'deque(items)' queue_.py || { echo 'AssertionError: rows is no deque'; exit 1; }\ngrep -q '^from collections import deque' queue_.py || { echo \"NameError: name 'deque' is not defined\"; exit 1; }\n");
    let (base, seen) = scripted(
        &[
            &json!({"tool":"edit_file","path":"queue_.py","find":"return items","replace":"return deque(items)"}).to_string(),
            "{\"bug\":false,\"why\":\"\"}",
        ],
        8192,
    )
    .await;
    let mut job = job(&s, &base);
    job.goal = "rows in queue_.py returns a deque".into();
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    assert!(report.diff.contains("+from collections import deque"));
    assert!(kinds(&report).contains(&"supplied".to_owned()));
    assert!(seen.lock().unwrap().len() <= 2, "one change and its review");
}
