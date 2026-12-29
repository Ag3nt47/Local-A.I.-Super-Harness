//! One engine, many clients. A run is a folder, so a terminal, an editor or
//! a dashboard can all follow and steer the same one. This serves those
//! folders as JSON-RPC and as a stream of events, on loopback, behind a
//! token.
use super::{engine::new_id, home, memory::Memory, private, record, space::Space, Result};
use axum::{
    body::Body,
    extract::{Path as Part, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};

fn runs() -> Result<PathBuf> {
    let dir = home()?.join("runs");
    private(&dir)?;
    Ok(dir)
}

/// The folder of a run. `last` is the newest.
pub fn find(id: &str) -> Result<PathBuf> {
    let dir = runs()?;
    let id = if id == "last" {
        newest(&dir).ok_or("There are no runs yet.")?
    } else {
        id.to_owned()
    };
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let dir = dir.join(&id);
    if !plain || !dir.is_dir() {
        return Err(format!("There is no run {id}. See lash runs.").into());
    }
    Ok(dir)
}

fn newest(dir: &Path) -> Option<String> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .max()
}

fn about(dir: &Path) -> Value {
    let read = |f: &str| -> Value {
        fs::read_to_string(dir.join(f))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    };
    let events = record::read(dir).unwrap_or_default();
    let end = events.iter().rev().find(|e| e["kind"] == "end");
    json!({
        "run":dir.file_name().map(|n| n.to_string_lossy()),
        "job":read("job.json"),
        "plan":read("plan.json"),
        "state":end.and_then(|e| e["result"].as_str()).unwrap_or(if dir.join("pause").exists() { "paused" } else { "running" }),
        "applied":dir.join("applied.patch").exists(),
        "events":events.len(),
        "summary":record::blame(&events),
        "end":end,
    })
}

pub fn list() -> Result<Vec<Value>> {
    let mut names: Vec<PathBuf> = fs::read_dir(runs()?)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    names.sort();
    Ok(names.iter().rev().take(50).map(|d| about(d)).collect())
}

fn project(dir: &Path) -> Result<PathBuf> {
    let job: Value = serde_json::from_str(&fs::read_to_string(dir.join("job.json"))?)?;
    Ok(job["project"]
        .as_str()
        .ok_or("This run has no project.")?
        .into())
}

/// Bring a run into its project. Changes that deserve a look, and results
/// nothing has proven, need `sure`.
pub fn apply(dir: &Path, sure: bool) -> Result<Vec<String>> {
    let end = about(dir)["end"].clone();
    let result = end["result"].as_str().ok_or("This run has not finished.")?;
    if !sure {
        if result != "verified" {
            return Err(format!("This run is {result}. Look at its diff with lash show, then use --yes to apply it anyway.").into());
        }
        let risks: Vec<&str> = end["risks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !risks.is_empty() {
            return Err(format!(
                "This change {}. Look at its diff with lash show, then use --yes.",
                risks.join("; ")
            )
            .into());
        }
    }
    Space::reopen(dir)?.apply(&project(dir)?, dir)
}

pub fn undo(dir: &Path) -> Result<()> {
    Space::reopen(dir)?.undo(&project(dir)?, dir)
}

struct Bus {
    token: String,
    base: String,
}

/// The token clients send, made once and readable only by its owner.
pub fn token() -> Result<String> {
    let path = home()?.join("bus.token");
    if let Ok(token) = fs::read_to_string(&path) {
        if token.trim().len() >= 32 {
            return Ok(token.trim().into());
        }
    }
    // Seeded by the operating system for every new state.
    use std::hash::{BuildHasher, RandomState};
    let token: String = (0..4)
        .map(|n| format!("{:016x}", RandomState::new().hash_one(n)))
        .collect();
    let mut open = fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    std::io::Write::write_all(&mut open.open(path)?, token.as_bytes())?;
    Ok(token)
}

pub fn router(token: String, base: String) -> Router {
    Router::new()
        .route("/rpc", post(rpc))
        .route("/runs/{id}/events", get(events))
        .with_state(Arc::new(Bus { token, base }))
}

fn welcome(bus: &Bus, headers: &HeaderMap) -> std::result::Result<(), StatusCode> {
    let text = |name| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    let host = text(header::HOST).split(':').next().unwrap_or("");
    // A web page must not reach this, not even through a renamed host.
    if headers.contains_key(header::ORIGIN) || !matches!(host, "127.0.0.1" | "localhost") {
        return Err(StatusCode::FORBIDDEN);
    }
    let given = text(header::AUTHORIZATION)
        .strip_prefix("Bearer ")
        .unwrap_or("");
    let same = given.len() == bus.token.len()
        && given
            .bytes()
            .zip(bus.token.bytes())
            .fold(0, |d, (a, b)| d | (a ^ b))
            == 0;
    if same {
        Ok(())
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

async fn rpc(State(bus): State<Arc<Bus>>, headers: HeaderMap, Json(call): Json<Value>) -> Response {
    if let Err(status) = welcome(&bus, &headers) {
        return status.into_response();
    }
    let id = call["id"].clone();
    let method = call["method"].as_str().unwrap_or("").to_owned();
    let params = call["params"].clone();
    // Files and processes, so off the threads that serve requests.
    let result = tokio::task::spawn_blocking(move || handle(&bus, &method, &params)).await;
    Json(match result {
        Ok(Ok(result)) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Ok(Err(why)) => {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":why.to_string()}})
        }
        Err(_) => {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"The request failed."}})
        }
    })
    .into_response()
}

fn handle(bus: &Bus, method: &str, p: &Value) -> Result<Value> {
    let run = || find(p["run"].as_str().ok_or("run is missing")?);
    Ok(match method {
        "runs.list" => json!(list()?),
        "run.get" => {
            let dir = run()?;
            let mut out = about(&dir);
            out["diff"] = json!(fs::read_to_string(dir.join("change.patch")).unwrap_or_default());
            out
        }
        "run.start" => start(bus, p)?,
        "run.pause" | "run.resume" | "run.stop" | "run.steer" => {
            record::command(&run()?, &method[4..], p["text"].as_str().unwrap_or(""))?;
            json!(true)
        }
        "run.apply" => json!({"changed":apply(&run()?, p["yes"] == true)?}),
        "run.undo" => {
            undo(&run()?)?;
            json!(true)
        }
        _ => return Err(format!("Unknown method {method}.").into()),
    })
}

/// Start a run as a process of its own, so that it outlives this one.
fn start(bus: &Bus, p: &Value) -> Result<Value> {
    let text = |key: &str| p[key].as_str().ok_or(format!("{key} is missing"));
    let (project, goal) = (text("project")?, text("goal")?);
    let id = new_id(goal);
    let mut c = Command::new(std::env::current_exe()?);
    c.arg("work").args([
        "--id",
        &id,
        "--quiet",
        "--project",
        project,
        "--base",
        p["base"].as_str().unwrap_or(&bus.base),
    ]);
    for (key, flag) in [("model", "--model"), ("plan", "--plan")] {
        if let Some(value) = p[key].as_str() {
            c.arg(format!("{flag}={value}"));
        }
    }
    for (key, flag) in [
        ("checks", "--check"),
        ("only", "--only"),
        ("roles", "--role"),
        ("allow", "--allow"),
        ("share", "--share"),
    ] {
        for value in p[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            c.arg(format!("{flag}={value}"));
        }
    }
    // Running unsandboxed, network access and applying stay with a person.
    let mut child = c
        .arg("--")
        .arg(goal)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(json!({"run":id}))
}

/// The events of a run as they happen, from any point on.
async fn events(
    State(bus): State<Arc<Bus>>,
    headers: HeaderMap,
    Part(id): Part<String>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if let Err(status) = welcome(&bus, &headers) {
        return status.into_response();
    }
    let Ok(dir) = find(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let from: usize = q.get("from").and_then(|n| n.parse().ok()).unwrap_or(0);
    let stream =
        futures_util::stream::unfold((dir, from, false), |(dir, from, ended)| async move {
            if ended {
                return None;
            }
            loop {
                let new: Vec<Value> = record::read(&dir)
                    .unwrap_or_default()
                    .into_iter()
                    .skip(from)
                    .collect();
                if new.is_empty() {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    continue;
                }
                let ended = new.iter().any(|e| e["kind"] == "end");
                let text: String = new
                    .iter()
                    .map(|e| format!("id: {}\ndata: {e}\n\n", e["n"]))
                    .collect();
                return Some((
                    Ok::<_, std::convert::Infallible>(text),
                    (dir, from + new.len(), ended),
                ));
            }
        });
    (
        [
            (header::CONTENT_TYPE, "text/event-stream"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

/// Lessons, fixes and pairs of the project a run belongs to.
pub fn memory(dir: &Path) -> Result<Memory> {
    Memory::open(&project(dir)?)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::agent::{
        backend::tests::scripted,
        engine::{
            self,
            tests::{bench, job},
        },
        space::tests::Scratch,
    };

    #[tokio::test]
    async fn a_second_client_can_follow_apply_and_undo() {
        let s = Scratch::new();
        let _lock = bench(&s).await;
        let good =
            r#"{"tool":"edit_file","path":"limits.txt","find":"high = 5","replace":"high = 9"}"#;
        let (base, _) = scripted(&[good], 8192).await;
        let report = engine::run(&job(&s, &base)).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        let key = token().unwrap();
        assert_eq!((key.len(), token().unwrap()), (64, key.clone()));
        let app = router(key.clone(), base);
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let rpc = |method: &str, params: Value| {
            let request = client
                .post(format!("{at}/rpc"))
                .bearer_auth(&key)
                .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}));
            async move { request.send().await.unwrap().json::<Value>().await.unwrap() }
        };
        let run = report.run.as_str();
        assert_eq!(rpc("runs.list", json!({})).await["result"][0]["run"], run);
        let got = rpc("run.get", json!({"run":run})).await;
        assert_eq!(got["result"]["state"], "verified");
        assert!(got["result"]["diff"]
            .as_str()
            .unwrap()
            .contains("+high = 9"));
        let text = client
            .get(format!("{at}/runs/{run}/events?from=2"))
            .bearer_auth(&key)
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(text.starts_with("id: 2\ndata: {") && text.contains("\"kind\":\"end\""));
        let file = s.project().join("limits.txt");
        rpc("run.apply", json!({"run":run})).await;
        assert!(fs::read_to_string(&file).unwrap().contains("high = 9"));
        rpc("run.undo", json!({"run":run})).await;
        assert!(fs::read_to_string(&file).unwrap().contains("high = 5"));
        assert!(
            rpc("run.get", json!({"run":"../x"})).await["error"]["message"]
                .as_str()
                .unwrap()
                .contains("no run")
        );
        // Without the token, or from a web page, nothing.
        let bare = client
            .post(format!("{at}/rpc"))
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(bare.status(), 401);
        let page = client
            .post(format!("{at}/rpc"))
            .bearer_auth(&key)
            .header("origin", "http://x.org")
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(page.status(), 403);
    }

    #[tokio::test]
    async fn an_unproven_or_risky_change_waits_for_a_person() {
        let s = Scratch::new();
        let _lock = bench(&s).await;
        s.file(
            "check.sh",
            "grep -q 9 build.sh || { echo error: no; exit 1; }\n",
        );
        let (base, _) = scripted(
            &[r#"{"tool":"write_file","path":"build.sh","content":"echo 9"}"#],
            8192,
        )
        .await;
        let mut j = job(&s, &base);
        j.goal = "Create build.sh that prints 9".into();
        let plan = s.project().join("plan.json");
        fs::write(&plan, r#"{"steps":[{"goal":"Create build.sh that prints 9","files":["build.sh"],"needs":[]}]}"#).unwrap();
        j.plan = Some(plan);
        let report = engine::run(&j).await.unwrap();
        assert_eq!(report.verdict, engine::Verdict::Verified);
        assert!(apply(&report.dir, false)
            .unwrap_err()
            .to_string()
            .contains("script"));
        assert_eq!(apply(&report.dir, true).unwrap(), ["build.sh"]);
    }
}
