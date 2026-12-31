//! Which rule of the request a step shows.
use super::*;

/// The part of a prompt that speaks of the step alone.
fn step(asked: &Value) -> String {
    let text = asked["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["content"].as_str().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    let (_, part) = text.split_once("# Your part now\n").unwrap();
    part.split("\n#").next().unwrap().to_owned()
}

#[tokio::test]
async fn each_step_shows_the_rule_of_its_own_test() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let set = |n: &str| {
        json!({"tool":"edit_file","path":format!("shop/{n}.py"),"find":"return 0","replace":"return 1"}).to_string()
    };
    let (base, seen) = scripted(&[&set("a"), &set("b"), &set("c"), &set("d")], 16384).await;
    let job = Job {
        goal: "Finish the shop.\n\n1. `get_a` counts apples.\n2. `get_b` counts bread.\n3. `get_c` counts corn.\n4. `get_d` counts dates.\n".into(),
        samples: Some(1),
        forget: true,
        ..job(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{}", report.left);
    let seen = seen.lock().unwrap();
    let things = ["apples", "bread", "corn", "dates"];
    for (n, own) in things.iter().enumerate() {
        let asked: Value = serde_json::from_str(&seen[n].to_string()).unwrap();
        let text = step(&asked);
        for thing in things {
            assert_eq!(text.contains(thing), thing == *own, "step {n}: {text}");
        }
    }
}
