//! Tests of the assisted call with a scripted upstream and a lane of their
//! own, so that they depend on none of the real ones.
use super::*;
use assist::{Finish, Outcome};
use futures_util::StreamExt;
use std::path::Path;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::mpsc::{channel, Receiver},
};

const TASK: &str = "Mira packs jars into a crate. Which jar goes in last?";
const REMINDER: &str = "\nOne word only.";

fn chat(task: &str) -> Value {
    json!({"model":"tiny","messages":[{"role":"user","content":task}]})
}

fn completion(content: &str, reason: &str) -> Value {
    json!({"id":"up-1","created":7,"model":"tiny","object":"chat.completion",
        "choices":[{"index":0,"message":{"role":"assistant","content":content},"finish_reason":reason}],
        "usage":{"prompt_tokens":9,"completion_tokens":4,"total_tokens":13}})
}

/// A model server that gives one fixed reply and hands over what it was sent.
async fn upstream(status: u16, reply: String) -> (String, Receiver<Value>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tx, rx) = channel(8);
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| async move {
            tx.send(body).await.unwrap();
            (
                StatusCode::from_u16(status).unwrap(),
                [(header::CONTENT_TYPE, "application/json")],
                reply,
            )
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, rx)
}

/// A server whose only lane is `make`. It must be given the bare question.
/// A panic in a lane only leaves the request as it was, so a test that
/// asserts there must also see that the lane's text went out.
fn assisted(url: &str, make: impl Fn(Option<u32>) -> Ask + Send + Sync + 'static) -> Server {
    let mut server = Server::new(url, None, None).unwrap();
    server.lanes = Lanes {
        form: true,
        ..Lanes::default()
    };
    server.offer = Arc::new(move |task, lanes, room| {
        assert!(lanes.form);
        assert!(!task.contains("Answer only."), "{task}");
        Some(make(room))
    });
    server
}

fn ask(lane: &'static str, text: Text, finish: Finish) -> Ask {
    Ask {
        lane,
        text,
        stop: &[],
        tokens: None,
        finish,
    }
}

fn after(lane: &'static str) -> Ask {
    ask(
        lane,
        Text::After(REMINDER.into()),
        Box::new(|_| Outcome::Kept),
    )
}

async fn read(response: Response) -> String {
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn log() -> PathBuf {
    std::env::temp_dir().join(format!("lash-relay-{}.jsonl", Trace::new(None).id))
}

/// The one row a request left. It holds fixed labels and numbers only.
fn row(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.len() < 1024);
    for private in ["Mira", "jar", "tiny", "word only", "plum", "127.0.0.1"] {
        assert!(!text.contains(private), "{text}");
    }
    let row: Value = serde_json::from_str(&text).unwrap();
    let keys = row.as_object().unwrap().keys().collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            "id",
            "unix_ms",
            "route",
            "routing_us",
            "first_byte_ms",
            "total_ms",
            "added_chars",
            "location",
            "status",
            "stage"
        ]
    );
    row
}

#[tokio::test]
async fn a_lane_rewrites_the_one_request() {
    let noted = format!("{TASK}{REMINDER}");
    let concise = "Which jar did Mira pack last, the red or the blue? Give just the name.";
    let hinted = format!("{concise}\nAnswer only. No explanation.");
    type Make = fn() -> Ask;
    let cases: [(&str, &str, Make, Option<&str>, usize); 5] = [
        (TASK, &noted, || after("own"), None, 15),
        (&noted, &noted, || after("own"), None, 0),
        (
            concise,
            &hinted,
            || {
                ask(
                    "form",
                    Text::After("\nAnswer only. No explanation.".into()),
                    Box::new(|_| Outcome::Kept),
                )
            },
            None,
            29,
        ),
        (
            concise,
            "Name the jar.",
            || {
                ask(
                    "own",
                    Text::Whole("Name the jar.".into()),
                    Box::new(|_| Outcome::Kept),
                )
            },
            None,
            0,
        ),
        (
            TASK,
            &noted,
            || Ask {
                stop: &["\n\n"],
                ..after("gap")
            },
            Some("\n\n"),
            15,
        ),
    ];
    for (task, sent, make, stop, added) in cases {
        let (url, mut rx) = upstream(200, completion("plum", "stop").to_string()).await;
        let mut server = assisted(&url, move |_| make());
        let path = log();
        server.log = Some(path.clone());
        let mut body = chat(task);
        body["temperature"] = json!(0);
        assert_eq!(server.respond(Some(body.clone())).await.status(), 200);
        body["messages"][0]["content"] = json!(sent);
        if let Some(stop) = stop {
            body["stop"] = json!([stop]);
        }
        assert_eq!(rx.recv().await.unwrap(), body);
        assert!(rx.try_recv().is_err());
        let row = row(&path);
        assert_eq!(row["added_chars"], added);
        let lane = make().lane;
        assert_eq!(row["route"] == lane, lane != "form", "{row}");
        assert_eq!(row["stage"], "done");
    }
}

#[tokio::test]
async fn each_outcome_has_its_label() {
    type Make = fn() -> Outcome;
    let cases: [(Make, &str, &str, &str); 5] = [
        (|| Outcome::Kept, "It is plum.", "done", "model"),
        (|| Outcome::Shaped("plum".into()), "plum", "done", "model"),
        (|| Outcome::Checked("7".into()), "7", "checked", "checked"),
        (
            || Outcome::Computed("8".into()),
            "8",
            "computed",
            "computed",
        ),
        (
            || Outcome::Unsolved("No answer."),
            "No answer.",
            "unsolved",
            "unsolved",
        ),
    ];
    // Spaces show whether the bytes were touched.
    let reply = format!("  {}\n", completion("It is plum.", "length"));
    for (make, content, stage, label) in cases {
        for sse in [false, true] {
            let (url, mut rx) = upstream(200, reply.clone()).await;
            let mut server = assisted(&url, move |_| {
                ask(
                    "own",
                    Text::After(REMINDER.into()),
                    Box::new(move |reply| {
                        assert!(reply.cut);
                        assert_eq!(reply.text, "It is plum.");
                        make()
                    }),
                )
            });
            let path = log();
            server.log = Some(path.clone());
            let mut body = chat(TASK);
            if sse {
                body["stream"] = json!(true);
            }
            let response = server.respond(Some(body)).await;
            assert_eq!(response.headers()[relay::ANSWER], label);
            assert!(response.headers().contains_key("x-lash-id"));
            let kind = if sse {
                "text/event-stream"
            } else {
                "application/json"
            };
            assert_eq!(response.headers()[header::CONTENT_TYPE], kind);
            let text = read(response).await;
            let sent = rx.recv().await.unwrap();
            assert_eq!(sent.get("stream"), sse.then_some(&json!(false)));
            assert!(rx.try_recv().is_err());
            if label == "model" && content == "It is plum." && !sse {
                assert_eq!(text, reply);
            }
            let reason = if label == "model" { "length" } else { "stop" };
            let (message, last) = if sse {
                let events = text
                    .split_terminator("\n\n")
                    .map(|e| e.strip_prefix("data: ").unwrap())
                    .collect::<Vec<_>>();
                assert_eq!((events.len(), events[2]), (3, "[DONE]"));
                let first: Value = serde_json::from_str(events[0]).unwrap();
                assert_eq!(first["object"], "chat.completion.chunk");
                assert_eq!(first["id"], "up-1");
                let last: Value = serde_json::from_str(events[1]).unwrap();
                (first["choices"][0]["delta"].clone(), last)
            } else {
                let data: Value = serde_json::from_str(&text).unwrap();
                (data["choices"][0]["message"].clone(), data)
            };
            assert_eq!(message, json!({"role":"assistant","content":content}));
            assert_eq!(last["choices"][0]["finish_reason"], reason);
            assert_eq!(last["usage"]["total_tokens"], 13);
            let shown = matches!(label, "checked" | "computed")
                .then(|| json!({"answer":label,"work":"It is plum."}));
            assert_eq!(last.get("lash"), shown.as_ref());
            let row = row(&path);
            assert_eq!(
                (&row["route"], &row["stage"]),
                (&json!("own"), &json!(stage))
            );
            assert_eq!(row["status"], 200);
        }
    }
}

#[tokio::test]
async fn limits_are_never_lowered_and_only_raised_by_flag() {
    // Only in a message that went out when the lane was told the right room.
    let noted = format!("{TASK}{REMINDER}");
    // Client's limit, --work-tokens, --strict-limit, the lane's wish; then
    // the room the lane is told and the limit that is sent.
    for (client, work, strict, wish, room, sent) in [
        (None, 0, false, None, None, None),
        (None, 0, false, Some(160), None, Some(160)),
        (None, 400, false, Some(160), None, Some(160)),
        (None, 400, true, Some(160), None, Some(160)),
        (Some(64), 0, false, None, Some(64), Some(64)),
        (Some(64), 0, false, Some(160), Some(64), Some(64)),
        (Some(64), 400, false, None, Some(400), Some(64)),
        (Some(64), 400, false, Some(160), Some(400), Some(160)),
        (Some(64), 100, false, Some(160), Some(100), Some(100)),
        (Some(64), 400, true, Some(160), Some(64), Some(64)),
        (Some(900), 400, false, Some(160), Some(900), Some(900)),
        (Some(64), 400, false, Some(16), Some(400), Some(64)),
    ] {
        for key in ["max_tokens", "max_completion_tokens"] {
            let (url, mut rx) = upstream(200, completion("plum", "stop").to_string()).await;
            let mut server = assisted(&url, move |given| {
                assert_eq!(given, room);
                Ask {
                    tokens: wish,
                    ..after("own")
                }
            });
            server.work_tokens = work;
            server.strict_limit = strict;
            let mut body = chat(TASK);
            if let Some(client) = client {
                body[key] = json!(client);
            }
            server.respond(Some(body.clone())).await;
            let got = rx.recv().await.unwrap();
            assert_eq!(got["messages"][0]["content"], noted);
            let used = if client.is_some() { key } else { "max_tokens" };
            assert_eq!(got.get(used), sent.map(|n: u32| json!(n)).as_ref());
            assert_eq!(
                got.as_object().unwrap().len(),
                2 + usize::from(sent.is_some())
            );
        }
    }
    // A count in another notation is a limit too, and goes out as written.
    for given in [json!(64.0), json!("64")] {
        let (url, mut rx) = upstream(200, completion("plum", "stop").to_string()).await;
        let server = assisted(&url, |room| {
            assert_eq!(room, Some(64));
            after("own")
        });
        let mut body = chat(TASK);
        body["max_tokens"] = given.clone();
        server.respond(Some(body)).await;
        let sent = rx.recv().await.unwrap();
        assert_eq!(sent["messages"][0]["content"], noted, "{given}");
        assert_eq!(sent["max_tokens"], given);
    }
    // A limit that is no count means what the model server says it means.
    let (url, mut rx) = upstream(200, completion("plum", "stop").to_string()).await;
    let mut server = assisted(&url, |room| {
        assert_eq!(room, None);
        Ask {
            tokens: Some(160),
            ..after("own")
        }
    });
    server.work_tokens = 400;
    let mut body = chat(TASK);
    body["max_tokens"] = json!(-1);
    server.respond(Some(body)).await;
    let sent = rx.recv().await.unwrap();
    assert_eq!(sent["messages"][0]["content"], noted);
    assert_eq!(sent["max_tokens"], -1);
}

#[tokio::test]
async fn protected_requests_go_out_as_they_came() {
    let reply = format!(" {}", completion("It is plum.", "stop"));
    let review = "Review this code: jar = crate.pop()";
    let set = |key: &str, value: Value| {
        let mut body = chat(TASK);
        body[key] = value;
        body
    };
    let mut history = chat(TASK);
    history["messages"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({"role":"system","content":"Be brief."}));
    let folder = std::env::temp_dir().join(format!("lash-index-{}", Trace::new(None).id));
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("notes.md"), "Mira labels a jar.\n").unwrap();
    type Change = Box<dyn Fn(&mut Server)>;
    let keep = || -> Change { Box::new(|_| ()) };
    let indexed = folder.clone();
    let cases: Vec<(Value, Change)> = vec![
        (set("tools", json!([])), keep()),
        (
            set("response_format", json!({"type":"json_object"})),
            keep(),
        ),
        (history, keep()),
        (set("stop", json!("jar")), keep()),
        (set("stream_options", json!({"include_usage":true})), keep()),
        (chat(TASK), Box::new(|s| s.lean = true)),
        (
            chat(TASK),
            Box::new(move |s| s.index = Some(Index::build(&indexed).unwrap())),
        ),
        (
            chat(review),
            Box::new(|s| {
                s.skills.insert("review".into(), "Check races.".into());
            }),
        ),
        (chat(TASK), Box::new(|s| s.lanes = Lanes::default())),
    ];
    for (n, (body, change)) in cases.into_iter().enumerate() {
        let (url, mut rx) = upstream(200, reply.clone()).await;
        let mut server = assisted(&url, |_| {
            ask(
                "own",
                Text::Whole("Changed.".into()),
                Box::new(|_| Outcome::Unsolved("Changed.")),
            )
        });
        change(&mut server);
        // What goes out is what planning alone makes of the body.
        let mut expected = body.clone();
        server.prepare(&mut expected);
        let response = server.respond(Some(body)).await;
        assert_eq!(response.headers()[relay::ANSWER], "model", "case {n}");
        assert_eq!(read(response).await, reply, "case {n}");
        assert_eq!(rx.recv().await.unwrap(), expected, "case {n}");
        assert!(rx.try_recv().is_err());
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// The next bytes from a bare socket. None at its end.
async fn receive(socket: &TcpStream) -> Vec<u8> {
    loop {
        socket.readable().await.unwrap();
        let mut part = [0; 1024];
        match socket.try_read(&mut part) {
            Ok(n) => return part[..n].to_vec(),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => (),
            Err(_) => return Vec::new(),
        }
    }
}

async fn send(socket: &TcpStream, part: &str) {
    socket.writable().await.unwrap();
    assert_eq!(socket.try_write(part.as_bytes()).unwrap(), part.len());
}

/// Accept one request on a bare socket and read it whole, for replies that a
/// proper server would not give.
async fn accept(listener: &TcpListener) -> (TcpStream, Value) {
    let (socket, _) = listener.accept().await.unwrap();
    let mut seen = Vec::new();
    loop {
        let part = receive(&socket).await;
        assert!(!part.is_empty());
        seen.extend(part);
        let text = std::str::from_utf8(&seen).unwrap();
        if let Some((_, body)) = text.split_once("\r\n\r\n") {
            if let Ok(body) = serde_json::from_str(body) {
                return (socket, body);
            }
        }
    }
}

async fn bare() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    (listener, url)
}

#[tokio::test]
async fn a_streaming_form_request_is_relayed_live() {
    let (listener, url) = bare().await;
    let (go, gate) = tokio::sync::oneshot::channel::<()>();
    let upstream = tokio::spawn(async move {
        let (socket, body) = accept(&listener).await;
        let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\ndata: plum\n\n";
        send(&socket, head).await;
        gate.await.unwrap();
        send(&socket, "data: [DONE]\n\n").await;
        body
    });
    let mut server = assisted(&url, |_| {
        ask(
            "form",
            Text::After(REMINDER.into()),
            Box::new(|_| panic!("a stream is not finished by the lane")),
        )
    });
    let path = log();
    server.log = Some(path.clone());
    let mut body = chat(TASK);
    body["stream"] = json!(true);
    let response = server.respond(Some(body.clone())).await;
    assert_eq!(response.headers()[relay::ANSWER], "model");
    let mut chunks = response.into_body().into_data_stream();
    // The upstream cannot finish before this chunk is here.
    assert_eq!(chunks.next().await.unwrap().unwrap(), "data: plum\n\n");
    go.send(()).unwrap();
    assert_eq!(chunks.next().await.unwrap().unwrap(), "data: [DONE]\n\n");
    assert!(chunks.next().await.is_none());
    drop(chunks);
    body["messages"][0]["content"] = json!(format!("{TASK}{REMINDER}"));
    assert_eq!(upstream.await.unwrap(), body);
    let row = row(&path);
    assert_eq!(row["stage"], "done");
    assert_ne!(row["route"], "form");
}

#[tokio::test]
async fn a_tool_answer_never_reaches_the_seam() {
    let mut server = Server::new("http://127.0.0.1:9/v1", None, None).unwrap();
    server.lanes = Lanes::read("all").unwrap();
    server.offer = Arc::new(|_, _, _| panic!("a tool has answered"));
    let path = log();
    server.log = Some(path.clone());
    let response = server.respond(Some(chat("17 * 23"))).await;
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()[relay::ANSWER], "tool");
    assert!(read(response).await.contains("\"391\""));
    assert_eq!(row(&path)["stage"], "direct");
}

#[tokio::test]
async fn failures_are_relayed() {
    let never = |_| {
        ask(
            "own",
            Text::After(REMINDER.into()),
            Box::new(|_| Outcome::Unsolved("There was no reply to finish.")),
        )
    };
    let mut calls = completion("", "tool_calls");
    calls["choices"][0]["message"]["tool_calls"] = json!([{"id":"a"}]);
    for (status, reply, stage) in [
        (500, "{\"error\":\"no memory\"}".to_owned(), "upstream"),
        (404, completion("plum", "stop").to_string(), "upstream"),
        (200, "not JSON".to_owned(), "done"),
        (200, "{\"choices\":[]}".to_owned(), "done"),
        (200, calls.to_string(), "done"),
    ] {
        let (url, mut rx) = upstream(status, reply.clone()).await;
        let mut server = assisted(&url, never);
        let path = log();
        server.log = Some(path.clone());
        let response = server.respond(Some(chat(TASK))).await;
        assert_eq!(response.status(), status);
        assert_eq!(read(response).await, reply);
        assert!(rx.recv().await.is_some() && rx.try_recv().is_err());
        let row = row(&path);
        assert_eq!(
            (&row["status"], &row["stage"]),
            (&json!(status), &json!(stage))
        );
    }

    // A lane that fails leaves the reply as it is.
    let reply = completion("plum", "stop").to_string();
    let (url, _rx) = upstream(200, reply.clone()).await;
    let fails = |_| {
        ask(
            "own",
            Text::After(REMINDER.into()),
            Box::new(|_| panic!("a lane with a fault")),
        )
    };
    let response = assisted(&url, fails).respond(Some(chat(TASK))).await;
    assert_eq!(read(response).await, reply);

    // The reply ends in the middle, then nobody listens at all.
    let (listener, url) = bare().await;
    let cut = tokio::spawn(async move {
        let (socket, _) = accept(&listener).await;
        let part = "HTTP/1.1 200 OK\r\ncontent-length: 900\r\n\r\n{\"choices\":[";
        send(&socket, part).await;
    });
    let mut server = assisted(&url, never);
    for stage in ["read", "connect"] {
        let path = log();
        server.log = Some(path.clone());
        let response = server.respond(Some(chat(TASK))).await;
        assert_eq!(response.status(), 502);
        assert!(read(response).await.contains("lash_error"));
        let row = row(&path);
        assert_eq!(
            (&row["status"], &row["stage"]),
            (&json!(502), &json!(stage))
        );
    }
    cut.await.unwrap();
}

#[tokio::test]
async fn a_streaming_client_gets_events_for_a_reply_without_text() {
    let mut thought = completion("", "stop");
    thought["choices"][0]["message"] =
        json!({"role":"assistant","content":null,"reasoning_content":"hm"});
    let mut calls = completion("", "tool_calls");
    calls["choices"][0]["message"]["tool_calls"] = json!([{"id":"a"},{"id":"b"}]);
    let mut numbered = calls["choices"][0]["message"].clone();
    // A client puts the parts of a streamed call together by this number.
    numbered["tool_calls"] = json!([{"index":0,"id":"a"},{"index":1,"id":"b"}]);
    let message = thought["choices"][0]["message"].clone();
    for (reply, delta, reason) in [(thought, message, "stop"), (calls, numbered, "tool_calls")] {
        let (url, _rx) = upstream(200, reply.to_string()).await;
        let server = assisted(&url, |_| {
            ask(
                "own",
                Text::After(REMINDER.into()),
                Box::new(|_| Outcome::Unsolved("There was no text to read.")),
            )
        });
        let mut body = chat(TASK);
        body["stream"] = json!(true);
        let response = server.respond(Some(body)).await;
        assert_eq!(response.headers()[relay::ANSWER], "model");
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/event-stream"
        );
        let text = read(response).await;
        let events = text
            .split_terminator("\n\n")
            .map(|e| e.strip_prefix("data: ").unwrap())
            .collect::<Vec<_>>();
        assert_eq!((events.len(), events[2]), (3, "[DONE]"));
        let first: Value = serde_json::from_str(events[0]).unwrap();
        assert_eq!(first["choices"][0]["delta"], delta);
        let last: Value = serde_json::from_str(events[1]).unwrap();
        assert_eq!(last["choices"][0]["finish_reason"], reason);
        assert_eq!(last["usage"]["total_tokens"], 13);
    }
}

#[tokio::test]
async fn only_a_lane_that_may_run_code_waits_for_the_sandbox() {
    let (url, mut rx) = upstream(200, completion("plum", "stop").to_string()).await;
    let mut server = assisted(&url, |_| after("form"));
    let turn = SLOT.acquire().await.unwrap();
    let response = tokio::time::timeout(Duration::from_secs(5), server.respond(Some(chat(TASK))))
        .await
        .expect("the lane form needs no sandbox");
    assert_eq!(response.status(), 200);
    assert!(rx.recv().await.is_some());
    server.lanes.own = true;
    let waiting = server.respond(Some(chat(TASK)));
    assert!(tokio::time::timeout(Duration::from_millis(100), waiting)
        .await
        .is_err());
    assert!(rx.try_recv().is_err());
    drop(turn);
    assert_eq!(server.respond(Some(chat(TASK))).await.status(), 200);
}

#[tokio::test]
async fn a_client_that_leaves_cancels_the_call() {
    let (listener, url) = bare().await;
    let mut server = assisted(&url, |_| after("own"));
    let path = log();
    server.log = Some(path.clone());
    let client = tokio::spawn(async move { server.respond(Some(chat(TASK))).await });
    let (socket, _) = accept(&listener).await;
    // Leave in the middle of the reply, the later of the two places to wait.
    let part = "HTTP/1.1 200 OK\r\ncontent-length: 900\r\n\r\n{";
    send(&socket, part).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    client.abort();
    assert!(client.await.unwrap_err().is_cancelled());
    // The model server sees the connection close.
    assert!(receive(&socket).await.is_empty());
    let row = row(&path);
    assert_eq!(
        (&row["status"], &row["stage"]),
        (&json!(0), &json!("dropped"))
    );
}
