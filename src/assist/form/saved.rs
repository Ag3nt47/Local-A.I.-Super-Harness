//! What the reader does with the saved questions and replies under `evals`.
//! It only reads them, and nothing here reaches the product.
use super::{super::Reply, offer, read, Form, Outcome};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf};

const SUITES: [&str; 9] = [
    "",
    "replication",
    "independent",
    "gauntlet",
    "crucible",
    "rewrites",
    "restated",
    "fourth",
    "forge",
];

struct Case {
    prompt: String,
    kind: String,
    expect: Value,
}

fn evals() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("evals")
}

fn word(value: &Value, name: &str) -> String {
    value[name].as_str().unwrap_or_default().to_owned()
}

fn cases(suite: &str) -> BTreeMap<String, Case> {
    let mut out = BTreeMap::new();
    for group in ["code", "reasoning", "general", "planning"] {
        let file = evals().join(suite).join(format!("{group}.json"));
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for item in serde_json::from_str::<Vec<Value>>(&text).unwrap() {
            let case = Case {
                prompt: word(&item, "prompt"),
                kind: word(&item, "kind"),
                expect: item["expect"].clone(),
            };
            out.insert(word(&item, "id"), case);
        }
    }
    out
}

/// The expected answer as a model would write it.
fn written(expect: &Value) -> String {
    match expect {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The scoring rule of `evals/compare.py`.
fn right(case: &Case, reply: &str) -> bool {
    let reply = reply.trim();
    let fence = re!(r"\A```[\w+-]*\s*\n([\s\S]*?)\n?```\z").captures(reply);
    let reply = fence
        .as_ref()
        .map_or(reply, |c| c.get(1).unwrap().as_str().trim());
    let plain = |text: &str| {
        let text = text.trim();
        let text = text.strip_suffix('.').unwrap_or(text).trim_matches('`');
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    match case.kind.as_str() {
        "json" => serde_json::from_str(reply).is_ok_and(|v| same(&v, &case.expect)),
        "regex" => regex::Regex::new(&format!("(?i)\\A(?:{})\\z", written(&case.expect)))
            .unwrap()
            .is_match(&plain(reply)),
        _ => plain(reply) == plain(&written(&case.expect)),
    }
}

/// Equal as in Python, where `1` and `1.0` are the same number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a == b || a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

#[test]
#[ignore = "reads every saved question; prints counts"]
fn the_form_of_a_saved_question_admits_its_answer() {
    let mut excluded = 0;
    for suite in SUITES {
        let mut forms = BTreeMap::<String, usize>::new();
        for (id, case) in cases(suite) {
            let form = read(&case.prompt);
            let name = format!("{form:?}");
            let name = name.split('(').take(2).collect::<Vec<_>>().join("(");
            let name = if name.contains("Letter") {
                "Letter".to_owned()
            } else {
                name
            };
            *forms.entry(name).or_default() += 1;
            let Some(form) = form else {
                println!("   none {id}");
                continue;
            };
            let answer = written(&case.expect);
            if case.kind != "regex" && !form.fits(&answer) {
                excluded += 1;
                println!("   EXCLUDES {id} {form:?} {answer}");
            }
            if form == Form::Line && case.kind == "json" {
                println!("   loose {id} {answer}");
            }
        }
        println!("{suite:12} {forms:?}");
    }
    assert_eq!(excluded, 0);
}

#[test]
#[ignore = "replays every saved forwarded reply; prints counts"]
fn no_right_reply_becomes_wrong() {
    let mut runs: Vec<(&str, String, bool)> = ["fourth", "crucible", "restated"]
        .map(|s| (s, format!("{s}/first.jsonl"), true))
        .into();
    for model in ["qwen", "llama", "phi"] {
        for suite in ["gauntlet", "crucible", "rewrites", "restated"] {
            runs.push((suite, format!("models/{model}-{suite}-alone.jsonl"), false));
        }
    }
    let mut count = BTreeMap::<&str, usize>::new();
    let mut lost = 0;
    for (suite, file, ours) in runs {
        let cases = cases(suite);
        for line in fs::read_to_string(evals().join(&file)).unwrap().lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            if ours && (row["path"] != "SwitchBlade" || row["stage"] == "direct") {
                continue;
            }
            let (id, reply) = (word(&row, "id"), word(&row, "answer"));
            let case = &cases[&id];
            let was = right(case, &reply);
            let mut add = |name| *count.entry(name).or_default() += 1;
            add("replies");
            if was {
                add("right before");
            }
            let form = read(&case.prompt);
            if form.is_some() {
                add("with a form");
            }
            if matches!(form, Some(Form::Letter(_))) {
                add("letters asked for");
            }
            if row["finish"] == "length" {
                add("cut");
                continue;
            }
            let Some(ask) = form.as_ref().and_then(|f| offer(&case.prompt, f, None)) else {
                continue;
            };
            let whole = Reply {
                text: &reply,
                cut: false,
            };
            let Outcome::Shaped(bare) = (ask.finish)(&whole) else {
                continue;
            };
            add("shaped");
            match (was, right(case, &bare)) {
                (true, false) => {
                    lost += 1;
                    println!("   LOST {file} {id} {reply:?} -> {bare:?}");
                }
                (false, true) if matches!(form, Some(Form::Letter(_))) => add("gained, letters"),
                (false, true) => {
                    add("gained, others");
                    println!("   gained {file} {id} {reply:?} -> {bare:?}");
                }
                _ => (),
            }
        }
    }
    println!("{count:#?}");
    assert_eq!(lost, 0);
}

#[test]
#[ignore = "prints how long a long question takes"]
fn the_time_to_read_a_long_question() {
    let story = "The ferry carries nine crates to the north pier and returns with six empty ones. ";
    let long = format!("{}Reply with the number of crates only.", story.repeat(48));
    let saved = SUITES.iter().flat_map(|s| cases(s).into_values());
    let mut times: Vec<_> = saved
        .map(|c| c.prompt)
        .chain([long.clone()])
        .map(|task| {
            read(&task);
            let start = std::time::Instant::now();
            for _ in 0..5 {
                std::hint::black_box(read(&task));
            }
            (start.elapsed().as_micros() / 5, task.len(), task == long)
        })
        .collect();
    times.sort_unstable();
    let made = times.iter().find(|t| t.2).unwrap();
    println!("made-up question of {} bytes: {} us", made.1, made.0);
    for (name, at) in [("median", 50), ("95 of 100", 95), ("worst", 100)] {
        let (micros, bytes, _) = times[(times.len() - 1) * at / 100];
        println!("{name}: {micros} us for {bytes} bytes");
    }
}
