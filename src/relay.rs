//! The reply side of an assisted call: the one reply of the model is read
//! whole, handed to the lane that asked for it, and answered under a label
//! that says who computed it.
use crate::{metrics::Trace, proxy};
use axum::{
    body::Body,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use lash::harness::assist::{Finish, Outcome, Reply};
use serde_json::{json, Map, Value};

/// Who made the answer: `tool`, `model`, `checked`, `computed` or `unsolved`.
pub const ANSWER: &str = "x-lash-answer";

pub fn labelled(mut response: Response, by: &'static str) -> Response {
    response
        .headers_mut()
        .insert(ANSWER, HeaderValue::from_static(by));
    response
}

/// One finished message in the event form of a streamed reply. `head` holds
/// the fields that every event repeats, `close` those of the last one only.
pub fn events(mut head: Value, delta: Value, reason: Value, close: Map<String, Value>) -> Response {
    head["object"] = json!("chat.completion.chunk");
    head["choices"] = json!([{"index":0,"delta":delta,"finish_reason":null}]);
    let start = head.to_string();
    head["choices"] = json!([{"index":0,"delta":{},"finish_reason":reason}]);
    for (key, value) in close {
        head[key] = value;
    }
    (
        [(header::CONTENT_TYPE, "text/event-stream")],
        format!("data: {start}\n\ndata: {head}\n\ndata: [DONE]\n\n"),
    )
        .into_response()
}

/// The one reply, read whole, finished by the lane and answered as JSON or
/// as events. A reply the lane cannot read is relayed as it came, or as
/// events when the client waits for those. The read stays in this future, so
/// a client that leaves cancels the model call.
pub async fn finish(
    lane: &'static str,
    finish: Finish,
    mut response: reqwest::Response,
    mut trace: Trace,
    sse: bool,
) -> Response {
    let status = response.status();
    let kind = response.headers().get(header::CONTENT_TYPE).cloned();
    let mut bytes = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => bytes.extend_from_slice(&chunk),
            Ok(None) => break,
            Err(_) => {
                trace.finish(502, "read");
                return proxy::error(
                    StatusCode::BAD_GATEWAY,
                    "The local model stopped in the middle of its reply.",
                );
            }
        }
    }
    let (outcome, stage, answer) = if !status.is_success() {
        (None, "upstream", "model")
    } else {
        match completion(&bytes) {
            Some(data) if readable(&data) => settle(lane, finish, data, sse).await,
            Some(data) if sse => (Some(replay(data)), "done", "model"),
            _ => (None, "done", "model"),
        }
    };
    let result = outcome.unwrap_or_else(|| {
        let mut result = Response::new(Body::from(bytes));
        *result.status_mut() = status;
        if let Some(kind) = kind {
            result.headers_mut().insert(header::CONTENT_TYPE, kind);
        }
        result
    });
    trace.first_byte();
    trace.finish(status.as_u16(), stage);
    labelled(result, answer)
}

/// The body as JSON, when it holds a message.
fn completion(bytes: &[u8]) -> Option<Value> {
    let data: Value = serde_json::from_slice(bytes).ok()?;
    data["choices"][0]["message"].is_object().then_some(data)
}

/// Whether the message is a text without tool calls.
fn readable(data: &Value) -> bool {
    let message = &data["choices"][0]["message"];
    let calls = message["tool_calls"]
        .as_array()
        .is_some_and(|c| !c.is_empty());
    message["content"].is_string() && !calls
}

/// Let the lane read the reply. Gives the new response, or `None` when the
/// upstream bytes stand, with the stage for the log and the answer label.
async fn settle(
    lane: &'static str,
    finish: Finish,
    mut data: Value,
    sse: bool,
) -> (Option<Response>, &'static str, &'static str) {
    let choice = &data["choices"][0];
    let cut = choice["finish_reason"] == "length";
    let work = choice["message"]["content"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let text = work.clone();
    // A lane that fails leaves the reply as the model wrote it.
    let read = move || finish(&Reply { text: &text, cut });
    let outcome = proxy::aside(lane != "form", read)
        .await
        .unwrap_or(Outcome::Kept);
    let (content, label) = match outcome {
        Outcome::Kept if !sse => return (None, "done", "model"),
        Outcome::Kept => (None, "model"),
        Outcome::Shaped(s) => (Some(s), "model"),
        Outcome::Checked(s) => (Some(s), "checked"),
        Outcome::Computed(s) => (Some(s), "computed"),
        Outcome::Unsolved(s) => (Some(s.to_owned()), "unsolved"),
    };
    let choice = &mut data["choices"][0];
    if let Some(content) = content {
        choice["message"]["content"] = Value::String(content);
    }
    if label != "model" {
        choice["finish_reason"] = json!("stop");
    }
    if matches!(label, "checked" | "computed") {
        // A person can see here what was computed.
        data["lash"] = json!({"answer": label, "work": work});
    }
    let response = if sse {
        replay(data)
    } else {
        Json(data).into_response()
    };
    let stage = if label == "model" { "done" } else { label };
    (Some(response), stage, label)
}

/// A whole completion as the events a streaming client waits for.
fn replay(mut data: Value) -> Response {
    let mut choice = data["choices"][0].take();
    // A client puts the parts of a streamed call together by its number.
    if let Some(calls) = choice
        .pointer_mut("/message/tool_calls")
        .and_then(Value::as_array_mut)
    {
        for (n, call) in calls.iter_mut().enumerate() {
            if let Some(call) = call.as_object_mut() {
                call.entry("index").or_insert_with(|| json!(n));
            }
        }
    }
    let mut close = Map::new();
    if let Some(fields) = data.as_object_mut() {
        for key in ["usage", "lash"] {
            if let Some(value) = fields.remove(key) {
                close.insert(key.into(), value);
            }
        }
    }
    events(
        data,
        choice["message"].clone(),
        choice["finish_reason"].clone(),
        close,
    )
}
