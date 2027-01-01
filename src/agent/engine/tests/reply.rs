//! Replies that are good but not in the form that was asked for.
use super::*;
use axum::{
    routing::{get, post},
    Json, Router,
};
use std::sync::{Arc, Mutex};

const HALF: &str = "It is too low.\n```python\ndef high():\n    return 9";

/// A server that gives these replies in turn. A `true` says that the reply
/// ended at the limit. Also the prompts it got.
async fn limited(replies: &[(&str, bool)]) -> (String, Arc<Mutex<Vec<String>>>) {
    let list = replies.iter().rev().map(|(t, cut)| (t.to_string(), *cut));
    let left: Arc<Mutex<Vec<(String, bool)>>> = Arc::new(Mutex::new(list.collect()));
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = seen.clone();
    let answer = move |Json(body): Json<serde_json::Value>| async move {
        let user = &body["messages"].as_array().unwrap().last().unwrap()["content"];
        log.lock().unwrap().push(user.as_str().unwrap().into());
        let (text, cut) = left.lock().unwrap().pop().unwrap_or_default();
        let ended = if cut { "length" } else { "stop" };
        Json(
            json!({"choices":[{"message":{"content":text},"finish_reason":ended}],"usage":{"completion_tokens":1}}),
        )
    };
    let props = json!({"default_generation_settings":{"n_ctx":8192},"total_slots":1});
    let app = Router::new()
        .route("/props", get(move || async move { Json(props) }))
        .route("/v1/chat/completions", post(answer));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, seen)
}

/// Two small files, a check that wants a 9 in both, and a model that is asked
/// for code blocks.
fn two_files(s: &Scratch) {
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
    s.file("app/high.py", "def high():\n    return 5\n");
    s.file("app/low.py", "def low():\n    return 1\n");
    s.file(
        "check.sh",
        "for n in high low; do\n  grep -q 'return 9' app/$n.py || { echo \"error: app/$n.py is not 9\"; exit 1; }\ndone\n",
    );
}

fn two_files_job(s: &Scratch, base: &str) -> Job {
    Job {
        goal: "Let high in app/high.py and low in app/low.py return 9".into(),
        skip_profile: false,
        ..job(s, base)
    }
}

#[tokio::test]
async fn one_block_can_hold_several_files() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    two_files(&s);
    s.file("app/same.py", "def same():\n    return 1\n");
    let reply = "Both are wrong.\n```python\n== app/high.py (all 2 lines)\ndef high():\n    return 9\n\n# app/same.py (2 lines) same:1\ndef same():\n    return 1\n\n# app/low.py\ndef low():\n    return 9\n```";
    let (base, _) = limited(&[(reply, false)]).await;
    let report = run(&two_files_job(&s, &base)).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let tree = |p: &str| std::fs::read_to_string(report.dir.join("tree").join(p)).unwrap();
    assert_eq!(tree("app/high.py"), "def high():\n    return 9\n");
    assert_eq!(tree("app/low.py"), "def low():\n    return 9\n");
    assert_eq!(tree("app/same.py"), "def same():\n    return 1\n");
}

#[tokio::test]
async fn a_cut_reply_changes_nothing_and_the_next_prompt_says_why() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    two_files(&s);
    let both = "```python\n# app/high.py\ndef high():\n    return 9\n# app/low.py\ndef low():\n    return 9\n```";
    let (base, seen) = limited(&[(HALF, true), (both, false)]).await;
    let report = run(&Job {
        without: vec!["whole".into()],
        ..two_files_job(&s, &base)
    })
    .await
    .unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(!seen[0].contains("cut off"));
    assert!(
        seen[1]
            .contains("Important: The reply was cut off.\nWrite only the function that changes."),
        "{}",
        seen[1]
    );
    assert!(seen[1].contains("def high():\n    return 5"), "{}", seen[1]);
}

#[tokio::test]
async fn a_setter_alone_leaves_the_getter_in_the_file() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    two_files(&s);
    let old = "export class Box {\n  get size() {\n    return this.v;\n  }\n\n  set size(v) {\n    this.v = v;\n  }\n}\n";
    s.file("app/box.js", old);
    s.file(
        "check.sh",
        "grep -q 'v + 1' app/box.js || { echo 'error: app/box.js does not add'; exit 1; }\n",
    );
    let reply = "```js\nset size(v) {\n  this.v = v + 1;\n}\n```";
    let (base, _) = limited(&[(reply, false)]).await;
    let set = Job {
        goal: "Let the setter of size in app/box.js add 1".into(),
        ..two_files_job(&s, &base)
    };
    let report = run(&set).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let got = std::fs::read_to_string(report.dir.join("tree/app/box.js")).unwrap();
    assert_eq!(got, old.replace("= v;", "= v + 1;"));
}
