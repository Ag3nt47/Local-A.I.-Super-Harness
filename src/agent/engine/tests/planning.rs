use super::*;

#[tokio::test]
async fn plans_are_sampled_judged_and_pruned() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    // More files than one prompt should show, so that a plan pays off.
    for n in 0..8 {
        s.file(
            &format!("part{n}.py"),
            &format!("def part{n}():\n    return {n}\n"),
        );
    }
    let plan = |a: &str, f: &str| {
        json!({"steps":[{"goal":a,"files":[f,"other.txt"],"needs":[]}]}).to_string()
    };
    let replies = [
        plan("Understand the project", "none.txt"),
        plan("Set high to 9 in limits.txt", "limits.txt"),
        plan("Change the high limit in limits.txt to 9", "limits.txt"),
        "{\"score\":3,\"why\":\"\"}".into(),
        "{\"score\":9,\"why\":\"\"}".into(),
        edit("high = 5", "high = 9"),
        "{\"bug\":false,\"why\":\"\"}".into(),
    ];
    let replies: Vec<&str> = replies.iter().map(String::as_str).collect();
    let (base, _) = scripted(&replies, 8192).await;
    let mut j = job(&s, &base);
    j.goal = "Raise the high limit to nine and keep the low limit as it is, then stop. Do not touch any other file in there.".into();
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let plan = std::fs::read_to_string(report.dir.join("plan.json")).unwrap();
    assert!(plan.contains("Change the high limit"), "{plan}");
}
