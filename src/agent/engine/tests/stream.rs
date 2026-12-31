//! Replies that come in pieces, in whole runs.
use super::*;
use crate::agent::{
    backend::tests::{dripping, events, serve, Watched},
    engine::model::Prompt,
};

const FIXED: &str = "```python\ndef high():\n    return 9\n```\n";

/// A project that asks for code: the check wants a function to return 9.
async fn code_bench(s: &Scratch) -> tokio::sync::MutexGuard<'static, ()> {
    let lock = bench(s).await;
    s.file("app.py", "def high():\n    return 5\n");
    s.file(
        "check.sh",
        "grep -q 'return 9' app.py || { echo 'error: high is not 9'; exit 1; }\n",
    );
    lock
}

fn code_job(s: &Scratch, base: &str) -> Job {
    Job {
        goal: "high in app.py returns 9".into(),
        forget: true,
        ..job(s, base)
    }
}

fn replies(report: &Report) -> Vec<Value> {
    let events = record::read(&report.dir).unwrap();
    events
        .into_iter()
        .filter(|e| e["kind"] == "reply")
        .collect()
}

/// What the worker replies to these prompts.
async fn asked(job: &Job, prompts: &[Prompt], schema: Option<&Value>) -> Vec<Result<String>> {
    driven(job, async |engine| {
        let backend = engine.roles["worker"].backend.clone();
        let mut out = Vec::new();
        for prompt in prompts {
            let reply = engine.ask(&backend, prompt, schema, 0.0, 200).await;
            out.push(reply.map(|r| r.text));
        }
        out
    })
    .await
}

fn prompt(user: &str) -> Prompt {
    Prompt {
        system: "s".into(),
        user: user.into(),
        ..Prompt::default()
    }
}

fn streamed(watched: &Watched) -> Vec<bool> {
    let seen = watched.seen.lock().unwrap();
    seen.iter().map(|s| s.contains("\"stream\":true")).collect()
}

#[tokio::test]
async fn talk_after_the_code_is_not_waited_for() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let talk = "This is why it was wrong.\n".repeat(200);
    let text = format!("{FIXED}{talk}");
    let (base, watched) = dripping(&["ok", &text], 1, Some(8192)).await;
    let got = asked(&code_job(&s, &base), &[prompt("hi"), prompt("hi")], None).await;
    assert!(got[1].as_ref().unwrap().len() < FIXED.len() + 100);
    assert!(watched.was_left().await);
}

#[tokio::test]
async fn an_object_is_read_to_its_end() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    // To the eye that looks for code this one is complete long before.
    let text = json!({"a": 1}).to_string() + "\n" + &"the same line\n".repeat(20);
    let (base, watched) = dripping(&[&text], 1, Some(8192)).await;
    let job = Job {
        budget: Some(60),
        ..code_job(&s, &base)
    };
    let got = asked(&job, &[prompt("hi")], Some(&json!({"type":"object"}))).await;
    assert_eq!(got[0].as_ref().unwrap(), &text);
    assert_eq!(streamed(&watched), [true]);
}

#[tokio::test]
async fn streaming_can_be_switched_off() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let text = format!("{FIXED}This is why.\nIt was wrong.\n");
    let (base, watched) = dripping(&[&text], 1, Some(8192)).await;
    let job = Job {
        budget: Some(60),
        without: vec!["stream".into()],
        ..code_job(&s, &base)
    };
    let got = asked(&job, &[prompt("hi")], None).await;
    assert_eq!(got[0].as_ref().unwrap(), &text);
    assert_eq!(streamed(&watched), [false]);
    assert!(!watched.seen.lock().unwrap()[0].contains("stream_options"));
}

#[tokio::test]
async fn the_time_ends_a_reply_and_code_is_kept_but_half_an_object_is_not() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let code = format!("```python\n{}", "x = 1\ny = 2\n".repeat(200));
    let object = format!("{{\"a\":\"{}\"}}", "word ".repeat(400));
    let (base, _) = dripping(&[&code, &object], 10, Some(8192)).await;
    let job = Job {
        budget: Some(1),
        ..code_job(&s, &base)
    };
    let got = asked(&job, &[prompt("hi")], None).await;
    assert!(code.starts_with(got[0].as_ref().unwrap()));
    let schema = json!({"type":"object"});
    let got = asked(&job, &[prompt("hi")], Some(&schema)).await;
    let why = got[0].as_ref().unwrap_err().to_string();
    assert_eq!(why, "The time for this run is over.");
}

#[tokio::test]
async fn a_reply_that_cannot_land_is_not_asked_for() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let (base, _) = scripted(&[], 8192).await;
    let next = prompt(&"c".repeat(1000));
    // Reading takes 8 s, or 10 s with the margin.
    let timed = |engine: &mut Engine, times: usize| {
        let pace = engine.paces.entry("m".into()).or_default();
        for name in ["a", "b"].iter().take(times) {
            pace.learn(name.repeat(1000), 8000, 8000, 11);
        }
    };
    for (budget, without, times, sent) in [
        (Some(3), None, 2, false),
        (Some(3), None, 1, true),
        (Some(3), Some("stream"), 2, true),
        (Some(300), None, 2, true),
        (None, None, 2, true),
    ] {
        let job = Job {
            budget,
            without: without.map(String::from).into_iter().collect(),
            ..code_job(&s, &base)
        };
        let (worth, dir) = with_engine(&job, |engine| {
            timed(engine, times);
            (engine.worth_asking(&next), engine.record.dir.clone())
        })
        .await;
        assert_eq!(worth, sent, "{budget:?} s, {times} replies, {without:?}");
        let told = record::read(&dir).unwrap();
        assert_eq!(told.iter().any(|e| e["kind"] == "too_late"), !sent);
    }
}

#[tokio::test]
async fn a_bigger_model_nobody_has_timed_may_still_be_asked() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let (base, _) = scripted(&[], 8192).await;
    let job = Job {
        budget: Some(3),
        ..code_job(&s, &base)
    };
    let big = Role {
        backend: Arc::new(Backend::connect(&base, "big", None).await.unwrap()),
        fit: Fit::default(),
    };
    with_engine(&job, |engine| {
        let pace = engine.paces.entry("m".into()).or_default();
        for name in ["a", "b"] {
            pace.learn(name.repeat(1000), 8000, 8000, 11);
        }
        let next = prompt(&"c".repeat(1000));
        assert!(!engine.worth_asking(&next));
        engine.roles.insert("escalate".into(), big);
        assert!(engine.worth_asking(&next));
    })
    .await;
}

#[tokio::test]
async fn a_run_ends_in_time_while_its_model_still_writes() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let long = format!("{FIXED}\n**notes.md**\n{}", "#\n".repeat(3000));
    let (base, watched) = dripping(&[&long], 5, Some(8192)).await;
    let start = Instant::now();
    let report = run(&Job {
        budget: Some(3),
        ..code_job(&s, &base)
    })
    .await
    .unwrap();
    assert!(start.elapsed() < Duration::from_secs(8));
    assert!(watched.was_left().await);
    let replies = replies(&report);
    assert_eq!(
        (&replies[0]["cut"], &replies[0]["stopped"]),
        (&json!(true), &json!(false))
    );
    assert!(replies[0]["first_ms"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn the_trace_sets_the_forecast_beside_the_real_time() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let (base, _) = dripping(
        &["one two three", "one two three", "one two three"],
        5,
        Some(8192),
    )
    .await;
    let job = Job {
        budget: Some(60),
        ..code_job(&s, &base)
    };
    let prompts = ["a", "b", "c"].map(|n| prompt(&n.repeat(1000)));
    asked(&job, &prompts, None).await;
    let runs = home().unwrap().join("runs");
    let dir = std::fs::read_dir(runs)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let events = record::read(&dir).unwrap();
    let replies: Vec<_> = events.iter().filter(|e| e["kind"] == "reply").collect();
    assert!(replies[0].get("forecast").is_none() && replies[1].get("forecast").is_none());
    assert!(
        replies[2]["forecast"].as_u64().unwrap() > 0 && replies[2]["took"].as_u64().unwrap() > 0
    );
}

#[tokio::test]
async fn a_sample_that_comes_too_late_does_not_spoil_the_others() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    for (slow, all) in [("\"seed\":2,", false), ("\"seed\":", true)] {
        let watched = Watched::default();
        let base = serve(Some(8192), move |body| {
            let late = (body.to_string() + ",").replace('}', ",").contains(slow);
            let gap = if late { 3000 } else { 1 };
            watched.drip("text/event-stream", events(FIXED, None), gap)
        })
        .await;
        let job = Job {
            budget: Some(1),
            ..code_job(&s, &base)
        };
        let got = driven(&job, async |engine| {
            let backend = engine.roles["worker"].backend.clone();
            engine
                .sample(&backend, &prompt("hi"), None, &[0.0, 0.5], 200)
                .await
        })
        .await;
        if all {
            let why = got.unwrap_err().to_string();
            assert_eq!(why, "The time for this run is over.");
        } else {
            let texts: Vec<_> = got.unwrap().into_iter().map(|r| r.text).collect();
            assert_eq!(texts, [FIXED]);
        }
    }
}

/// The verdict of a whole run whose model always gives this reply.
async fn verdict(reply: &str, without: Option<&str>) -> Verdict {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    let (base, _) = dripping(&[reply; 40], 0, Some(8192)).await;
    let job = Job {
        budget: Some(60),
        without: without.map(String::from).into_iter().collect(),
        ..code_job(&s, &base)
    };
    run(&job).await.unwrap().verdict
}

#[tokio::test]
async fn code_that_comes_late_in_a_reply_is_not_lost() {
    let board = |rows| {
        let rows = "    [0, 0, 0, 0, 0, 0, 0, 0],\n".repeat(rows);
        format!("```python\nBOARD = [\n{rows}]\n\ndef high():\n    return 9\n```\n")
    };
    let old = "```python\ndef high():\n    return 5\n```\n";
    let mut lost = Vec::new();
    for (name, reply) in [
        ("seven equal rows", board(7)),
        ("eight equal rows", board(8)),
        (
            "the present code first",
            format!("The function now is:\n{old}It has to give 9 instead.\n{FIXED}"),
        ),
        (
            "thoughts that nobody opened",
            format!("Let me see.\n```python\ndef high():\n    return 8\n```\nNo, that is wrong, it has to be 9.\n</think>\n{FIXED}"),
        ),
    ] {
        for without in [None, Some("stream")] {
            if verdict(&reply, without).await != Verdict::Verified {
                lost.push((name, without));
            }
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}

#[tokio::test]
async fn thoughts_are_not_time_spent_reading() {
    let s = Scratch::new();
    let _lock = code_bench(&s).await;
    for name in ["reasoning_content", "reasoning"] {
        let base = serve(Some(8192), move |_| {
            let mut pieces = events("yes", None);
            let thought = format!("data: {}\n\n", json!({"choices":[{"delta":{name:"hm "}}]}));
            pieces.splice(1..1, vec![thought.into_bytes(); 50]);
            Watched::default().drip("text/event-stream", pieces, 10)
        })
        .await;
        let reply = driven(&code_job(&s, &base), async |engine| {
            let backend = engine.roles["worker"].backend.clone();
            engine.ask(&backend, &prompt("hi"), None, 0.0, 200).await
        })
        .await
        .unwrap();
        assert_eq!(
            (reply.text.as_str(), reply.output_tokens),
            ("yes", 51),
            "{name}"
        );
        assert!(
            reply.first_ms * 3 < reply.ms,
            "{name}: {} of {}",
            reply.first_ms,
            reply.ms
        );
    }
}
