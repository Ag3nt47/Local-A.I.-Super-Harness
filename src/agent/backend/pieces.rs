//! A reply that comes in pieces: server-sent events in the OpenAI form, one
//! JSON object a line from Ollama. It is read until it is complete, until the
//! model ends it, or until the time is over.
use super::{fault, Ask, Backend, Counts, Kind, Reply, MUSES, NEVER, OVER};
use crate::agent::{stop::Seen, Result};
use serde_json::Value;
use std::{
    future::Future,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

/// How long to wait for the counts once the model has ended its reply.
const LINGER: Duration = Duration::from_secs(1);

/// Wait for something, but only until then.
pub(super) async fn by<T>(until: Option<Instant>, work: impl Future<Output = T>) -> Result<T> {
    match until {
        None => Ok(work.await),
        Some(at) => tokio::time::timeout_at(at.into(), work)
            .await
            .map_err(|_| OVER.into()),
    }
}

fn millis(time: Duration) -> u64 {
    // Zero says that nobody looked.
    (time.as_millis() as u64).max(1)
}

/// What has come of a reply so far.
#[derive(Default)]
struct Heard {
    text: String,
    /// Some servers send all text of a model under this name.
    thoughts: String,
    pieces: usize,
    first_ms: u64,
    counts: Counts,
    /// Why the model stopped writing.
    reason: Option<String>,
    /// The server has nothing more to send.
    over: bool,
}

impl Heard {
    /// Read one line. Says whether it brought a piece of the text.
    fn line(&mut self, line: &[u8], ollama: bool) -> std::result::Result<bool, String> {
        let line = line.trim_ascii();
        let data = if ollama {
            line
        } else if let Some(data) = line.strip_prefix(b"data:") {
            data.trim_ascii()
        } else if line.starts_with(b"error:") {
            return Err(String::from_utf8_lossy(line).into_owned());
        } else {
            // Names of events, and comments that keep the line open.
            return Ok(false);
        };
        if data.is_empty() {
            return Ok(false);
        }
        if data == b"[DONE]" {
            self.over = true;
            return Ok(false);
        }
        let raw: Value = serde_json::from_slice(data)
            .map_err(|_| "a piece of the reply could not be read".to_owned())?;
        if let Some(why) = fault(&raw) {
            return Err(why);
        }
        let find = |paths: &[&str]| {
            let mut texts = paths.iter().filter_map(|p| raw.pointer(p)?.as_str());
            texts.find(|t| !t.is_empty()).unwrap_or("").to_owned()
        };
        let reason = find(&["/done_reason", "/choices/0/finish_reason"]);
        if !reason.is_empty() {
            self.reason = Some(reason);
        }
        if raw["done"] == true {
            self.over = true;
            self.reason.get_or_insert_with(|| "stop".into());
        }
        self.counts.update(&raw);
        let text = find(&["/message/content", "/choices/0/delta/content"]);
        let thought = find(&[
            "/choices/0/delta/reasoning_content",
            "/choices/0/delta/reasoning",
            "/message/thinking",
        ]);
        self.pieces += usize::from(!text.is_empty() || !thought.is_empty());
        self.text += &text;
        self.thoughts += &thought;
        Ok(!text.is_empty())
    }

    fn reply(self, cut: bool, stopped: bool) -> Reply {
        Reply {
            cut: cut || self.reason.as_deref() == Some("length"),
            stopped,
            text: if self.text.is_empty() && !cut {
                self.thoughts
            } else {
                self.text
            },
            prompt_tokens: self.counts.prompt,
            cached_tokens: self.counts.cached,
            output_tokens: match self.counts.output {
                0 => self.pieces,
                n => n,
            },
            first_ms: self.first_ms,
            ..Reply::default()
        }
    }

    /// What there is when the time is over.
    fn so_far(self) -> Result<Reply> {
        if self.reason.is_some() {
            return Ok(self.reply(false, false));
        }
        if self.text.trim().is_empty() {
            return Err(OVER.into());
        }
        Ok(self.reply(true, false))
    }
}

impl Backend {
    /// Whether a reply that looks complete can be left. The code may still be
    /// a draft in the thoughts, or a quote from the prompt.
    fn may_leave(&self, seen: &Seen, text: &str, prompt: &str) -> bool {
        let muses = self.muses.load(Ordering::Relaxed);
        let answers = muses == NEVER || (muses == MUSES && text.contains("</think>"));
        seen.circles || (answers && (seen.copies() || seen.is_new_to(prompt)))
    }

    /// Read a reply piece by piece. The inner error is a refusal: the server
    /// found a fault before it sent any text. Whoever returns early drops the
    /// connection, which tells the server to stop writing.
    pub(super) async fn listen(
        &self,
        mut response: reqwest::Response,
        ask: &Ask<'_>,
        start: Instant,
    ) -> Result<std::result::Result<Reply, String>> {
        let mut heard = Heard::default();
        // Lines and characters may be split between two chunks.
        let mut bytes: Vec<u8> = Vec::new();
        let mut until = ask.until;
        loop {
            let Ok(chunk) = by(until, response.chunk()).await else {
                return heard.so_far().map(Ok);
            };
            let chunk = match chunk {
                // The model was done before the line broke.
                Err(_) if heard.reason.is_some() => return heard.so_far().map(Ok),
                chunk => chunk?,
            };
            let (ended, before) = (heard.reason.is_some(), heard.pieces);
            match &chunk {
                Some(chunk) => bytes.extend_from_slice(chunk),
                None => bytes.push(b'\n'),
            }
            let mut from = 0;
            while let Some(len) = bytes[from..].iter().position(|b| *b == b'\n') {
                let line = &bytes[from..from + len];
                from += len + 1;
                let piece = match heard.line(line, self.kind == Kind::Ollama) {
                    Ok(piece) => piece,
                    Err(why) if heard.pieces == 0 => return Ok(Err(why)),
                    Err(why) => {
                        return Err(format!("The model server broke off its reply: {why}").into())
                    }
                };
                if heard.first_ms == 0 && heard.pieces > 0 {
                    heard.first_ms = millis(start.elapsed());
                }
                if piece && ask.stop.is_some_and(|stop| stop(&heard.text)) {
                    let seen = Seen::of(&heard.text);
                    if self.may_leave(&seen, &heard.text, ask.user) {
                        // Whoever goes in circles has not finished.
                        let cut = seen.circles;
                        return Ok(Ok(heard.reply(cut, true)));
                    }
                }
                if heard.over {
                    // Without a reason it was the server that ended the reply,
                    // as one does when another client waits.
                    let cut = heard.reason.is_none();
                    return Ok(Ok(heard.reply(cut, false)));
                }
            }
            bytes.drain(..from);
            if chunk.is_none() {
                if heard.reason.is_none() {
                    return Err("The model server broke off its reply.".into());
                }
                return Ok(Ok(heard.reply(false, false)));
            }
            if heard.reason.is_some() && (!ended || heard.pieces > before) {
                let soon = Instant::now() + LINGER;
                until = Some(ask.until.map_or(soon, |at| at.min(soon)));
            }
            // A check may have kept the timer from running.
            if until.is_some_and(|at| Instant::now() >= at) {
                return heard.so_far().map(Ok);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ask, dripping, events, serve, Watched};
    use super::*;
    use crate::agent::stop::complete;
    use axum::{response::IntoResponse, Json};
    use serde_json::json;

    const CODE: &str = "Here it is.\n```python\ndef a():\n    return 1\n```\n";
    const EVENTS: &str = "text/event-stream";

    /// A model that is known to answer without thoughts.
    async fn connect(base: &str) -> Backend {
        let backend = Backend::connect(base, "m", None).await.unwrap();
        backend.muses.store(NEVER, Ordering::Relaxed);
        backend
    }

    fn code() -> Ask<'static> {
        Ask {
            stop: Some(complete),
            ..ask("hi", None)
        }
    }

    fn soon(ms: u64) -> Option<Instant> {
        Some(Instant::now() + Duration::from_millis(ms))
    }

    /// A server that sends these bytes as they are, whatever it is asked.
    async fn raw(kind: &'static str, chunks: Vec<Vec<u8>>) -> (Backend, Watched) {
        let watched = Watched::default();
        let log = watched.clone();
        let base = serve(Some(8192), move |_| log.drip(kind, chunks.clone(), 1)).await;
        (connect(&base).await, watched)
    }

    #[tokio::test]
    async fn a_reply_ends_where_its_code_ends() {
        let talk = "This is why it was wrong.\n".repeat(200);
        let (base, watched) = dripping(&[&format!("{CODE}\n{talk}")], 1, Some(8192)).await;
        let reply = connect(&base).await.ask(&code()).await.unwrap();
        assert!(reply.stopped && !reply.cut && reply.first_ms > 0);
        assert!(reply.text.starts_with(CODE) && reply.text.len() < CODE.len() + 100);
        assert!(watched.was_left().await, "the server saw the client leave");
        assert!(watched.sent() < 200, "{} of 1000 pieces", watched.sent());
    }

    #[tokio::test]
    async fn a_second_block_is_waited_for() {
        let two = format!("{CODE}\n**b.py**\n```python\nNAME = \"\u{fc}\u{20ac}\u{1f600}\"\n```\n");
        let whole = events(
            &format!("{two}That is all.\nReally.\nTrust me.\nIt is."),
            None,
        )
        .concat();
        // Every size splits fences, lines and characters at other places.
        for size in [1, 2, 3, 7, 64, 100_000] {
            let chunks = whole.chunks(size).map(<[u8]>::to_vec).collect();
            let (backend, _) = raw(EVENTS, chunks).await;
            let reply = backend.ask(&code()).await.unwrap();
            assert!(reply.stopped, "chunks of {size}");
            assert!(
                reply
                    .text
                    .starts_with(&format!("{two}That is all.\nReally.\nTrust me.\n")),
                "chunks of {size}"
            );
        }
    }

    #[tokio::test]
    async fn a_server_without_streaming_is_asked_the_old_way() {
        let watched = Watched::default();
        let log = watched.clone();
        let base = serve(Some(8192), move |body| {
            log.seen.lock().unwrap().push(body.to_string());
            if body.get("stream_options").is_some() {
                let why = json!({"error":{"message":"unknown field"}});
                return (axum::http::StatusCode::BAD_REQUEST, Json(why)).into_response();
            }
            Json(json!({"choices":[{"message":{"content":"ok"},"finish_reason":"stop"}]}))
                .into_response()
        })
        .await;
        let backend = connect(&base).await;
        for _ in 0..2 {
            assert_eq!(backend.ask(&code()).await.unwrap().text, "ok");
        }
        backend.ask(&ask("hi", None)).await.unwrap();
        let seen = watched.seen.lock().unwrap();
        assert_eq!(seen.len(), 4, "one refusal in all");
        assert!(seen[0].contains("\"stream\":true"));
        assert_eq!(
            seen[1], seen[3],
            "today's request, and only that from then on"
        );
        assert_eq!(seen[2], seen[3]);
    }

    #[tokio::test]
    async fn a_refused_schema_does_not_end_streaming() {
        let watched = Watched::default();
        let log = watched.clone();
        let base = serve(Some(8192), move |body| {
            log.seen.lock().unwrap().push(body.to_string());
            if body["response_format"]["type"] == "json_schema" {
                return axum::http::StatusCode::UNPROCESSABLE_ENTITY.into_response();
            }
            log.drip(EVENTS, events("{\"a\":1}", None), 1)
        })
        .await;
        let backend = connect(&base).await;
        let schema = json!({"type":"object"});
        let held = Ask {
            until: soon(60_000),
            ..ask("hi", Some(&schema))
        };
        let reply = backend.ask(&held).await.unwrap();
        assert!(reply.held && !reply.stopped && reply.text == "{\"a\":1}");
        backend.ask(&held).await.unwrap();
        let seen = watched.seen.lock().unwrap();
        let streamed: Vec<bool> = seen.iter().map(|s| s.contains("\"stream\":true")).collect();
        assert_eq!(streamed, [true, false, true, true]);
    }

    #[tokio::test]
    async fn a_server_that_sends_the_whole_reply_anyway_is_understood() {
        let base = serve(Some(8192), |_| {
            Json(json!({"choices":[{"message":{"content":"ok"},"finish_reason":"length"}],"usage":{"prompt_tokens":9}})).into_response()
        })
        .await;
        let reply = connect(&base).await.ask(&code()).await.unwrap();
        assert_eq!(
            (reply.text.as_str(), reply.prompt_tokens, reply.cut),
            ("ok", 9, true)
        );
    }

    #[tokio::test]
    async fn counts_come_from_the_server_or_from_the_pieces() {
        let (backend, _) = raw(EVENTS, events("ten little", Some(300))).await;
        let reply = backend.ask(&code()).await.unwrap();
        assert_eq!((reply.prompt_tokens, reply.output_tokens), (300, 77));

        let (backend, _) = raw(EVENTS, events("ten little", None)).await;
        let long = "word ".repeat(2000);
        let reply = backend
            .ask(&Ask {
                user: &long,
                ..code()
            })
            .await
            .unwrap();
        assert_eq!((reply.prompt_tokens, reply.output_tokens), (0, 2));
        assert!(
            !reply.truncated,
            "nothing was counted, so nothing is missing"
        );

        // llama.cpp counts in every piece, so a reply that is left has a count.
        let piece = json!({"choices":[{"delta":{"content":format!("{CODE}So.\nIt.\nIs.\n")}}],"timings":{"prompt_n":40,"cache_n":60,"predicted_n":12}});
        let (backend, _) = raw(EVENTS, vec![format!("data: {piece}\n\n").into_bytes()]).await;
        let reply = backend.ask(&code()).await.unwrap();
        assert!(reply.stopped);
        assert_eq!(
            (
                reply.prompt_tokens,
                reply.cached_tokens,
                reply.output_tokens
            ),
            (100, 60, 12)
        );
    }

    #[test]
    fn the_lines_of_ollama_are_read() {
        let mut heard = Heard::default();
        for line in [
            r#"{"message":{"role":"assistant","content":""},"done":false}"#,
            r#"{"message":{"role":"assistant","content":"","thinking":"Hm."},"done":false}"#,
            r#"{"message":{"role":"assistant","content":"data: "},"done":false}"#,
            r#"{"message":{"role":"assistant","content":"x"},"done":false}"#,
        ] {
            heard.line(line.as_bytes(), true).unwrap();
        }
        assert!(!heard.over && heard.pieces == 3);
        let end = br#"{"message":{"content":""},"done":true,"done_reason":"length","prompt_eval_count":30,"eval_count":5}"#;
        heard.line(end, true).unwrap();
        assert!(heard.over);
        let reply = heard.reply(false, false);
        assert_eq!((reply.text.as_str(), reply.cut), ("data: x", true));
        assert_eq!((reply.prompt_tokens, reply.output_tokens), (30, 5));
        let mut heard = Heard::default();
        assert_eq!(
            heard.line(br#"{"error":"no memory"}"#, true).unwrap_err(),
            "no memory"
        );
    }

    #[tokio::test]
    async fn an_unknown_window_is_learned_from_a_whole_reply_first() {
        let (base, watched) = dripping(&["a", "b", "c"], 1, None).await;
        let backend = connect(&base).await;
        for text in ["a", "b", "c"] {
            assert_eq!(backend.ask(&code()).await.unwrap().text, text);
        }
        let seen = watched.seen.lock().unwrap();
        let streamed: Vec<bool> = seen.iter().map(|s| s.contains("\"stream\":true")).collect();
        // It counts nothing in the first reply either. Asking again is no use.
        assert_eq!(streamed, [false, true, true]);
    }

    #[tokio::test]
    async fn what_came_before_the_deadline_is_kept() {
        let long = format!(
            "{CODE}\n**b.py**\n```python\n{}",
            "x = 1\ny = 2\n".repeat(200)
        );
        let (base, watched) = dripping(&[&long, &long], 10, Some(8192)).await;
        let backend = connect(&base).await;
        let reply = backend
            .ask(&Ask {
                until: soon(700),
                ..code()
            })
            .await
            .unwrap();
        assert!(reply.cut && !reply.stopped);
        assert!(
            long.starts_with(&reply.text)
                && !reply.text.is_empty()
                && reply.text.len() < long.len()
        );
        assert!(watched.was_left().await);
        // A check that blocks the only thread also blocks the timer.
        let blocked = Ask {
            until: soon(300),
            ..code()
        };
        let (reply, ()) = tokio::join!(backend.ask(&blocked), async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            std::thread::sleep(Duration::from_millis(300));
        });
        assert!(reply.unwrap().cut);
    }

    #[tokio::test]
    async fn nothing_before_the_deadline_is_an_error() {
        let (base, watched) = dripping(&["late"], 400, Some(8192)).await;
        let backend = connect(&base).await;
        let why = backend
            .ask(&Ask {
                until: soon(100),
                ..code()
            })
            .await
            .unwrap_err();
        assert_eq!(why.to_string(), OVER);
        assert!(watched.was_left().await);
        let why = backend
            .ask(&Ask {
                until: soon(0),
                ..code()
            })
            .await
            .unwrap_err();
        assert_eq!(why.to_string(), OVER);
        assert_eq!(watched.seen.lock().unwrap().len(), 1, "no time, no request");
    }

    #[tokio::test]
    async fn an_error_in_the_middle_is_not_a_short_reply() {
        let begin: Vec<Vec<u8>> = events("def a():\n    return 1\n", None)[..4].to_vec();
        let broken: [&[u8]; 4] = [
            b"",
            b"data: {\"error\":{\"message\":\"out of memory\"}}\n\n",
            b"error: {\"code\":500}\n\n",
            b"data: {\"choices\":[{\"del\n\n",
        ];
        for end in broken {
            let mut chunks = begin.clone();
            chunks.push(end.to_vec());
            let (backend, _) = raw(EVENTS, chunks).await;
            let why = backend.ask(&code()).await.unwrap_err().to_string();
            assert!(why.contains("broke off"), "{why}");
        }
    }

    #[tokio::test]
    async fn a_reply_the_server_gave_up_is_cut() {
        // One Python server does this when another client waits.
        let mut chunks: Vec<Vec<u8>> = events("def a():\n", None)[..3].to_vec();
        chunks.push(b"data: [DONE]\n\n".to_vec());
        let (backend, _) = raw(EVENTS, chunks).await;
        let reply = backend.ask(&code()).await.unwrap();
        assert!(reply.cut && reply.text == "def a():\n");
    }

    #[tokio::test]
    async fn thoughts_are_no_code_but_count_as_writing() {
        let thought = |t: &str| {
            let v = json!({"choices":[{"delta":{"content":null,"reasoning_content":t}}]});
            format!(": ping\r\n\r\nevent: x\r\ndata:{v}\r\n\r\n").into_bytes()
        };
        let mut chunks = vec![thought(CODE), thought("No.\n")];
        let alone = [chunks.clone(), events("", None)].concat();
        chunks.extend(events("yes", None));
        let (backend, _) = raw(EVENTS, chunks).await;
        let reply = backend.ask(&code()).await.unwrap();
        assert_eq!((reply.text.as_str(), reply.output_tokens), ("yes", 3));
        // Where nothing else comes, this is the reply.
        let (backend, _) = raw(EVENTS, alone).await;
        assert!(backend.ask(&code()).await.unwrap().text.ends_with("No.\n"));
    }

    #[tokio::test]
    async fn a_whole_reply_tells_first_whether_thoughts_come_unopened() {
        let talk = "So.\nIt.\nIs.\nReally.\n";
        let plain = format!("{CODE}{talk}");
        let draft = format!("{plain}</think>\n{CODE}");
        let muses = format!("{draft}{talk}");
        // Only the last reply of each row can be left early, if any.
        for (replies, stopped) in [
            ([&plain, &plain], [false, true]),
            ([&muses, &muses], [false, true]),
            ([&draft, &draft], [false, false]),
        ] {
            let (base, _) = dripping(&replies.map(String::as_str), 0, Some(8192)).await;
            let backend = Backend::connect(&base, "m", None).await.unwrap();
            for (text, stopped) in replies.into_iter().zip(stopped) {
                let reply = backend.ask(&code()).await.unwrap();
                assert_eq!(reply.stopped, stopped, "{text}");
                assert!(stopped || reply.text == *text);
                assert_eq!(reply.text.contains("</think>"), text.contains("</think>"));
            }
        }
    }

    #[tokio::test]
    async fn a_quote_from_the_prompt_is_not_the_answer() {
        let talk = "It is wrong.\nIt gives 1.\nIt has to give 2.\n";
        let fixed = CODE.replace("return 1", "return 2");
        let text = format!("{CODE}{talk}{fixed}");
        let (base, _) = dripping(&[&text], 0, Some(8192)).await;
        let quoted = Ask {
            user: "== a.py\ndef a():\n    return 1\n",
            ..code()
        };
        let reply = connect(&base).await.ask(&quoted).await.unwrap();
        assert!(!reply.stopped && reply.text == text);
    }

    #[tokio::test]
    async fn a_reply_that_goes_in_circles_is_half() {
        let circle = format!(
            "```python\ndef high():\n{}    return 9\n```\n",
            "    total += 1\n".repeat(300)
        );
        for (text, cut) in [
            (circle, true),
            (
                format!("{CODE}So it is.\nReally.\nTrust me.\nIt is.\n"),
                false,
            ),
        ] {
            let (base, _) = dripping(&[&text], 0, Some(8192)).await;
            let backend = connect(&base).await;
            let reply = backend.ask(&code()).await.unwrap();
            assert!(reply.stopped && reply.text.len() < text.len());
            assert_eq!(reply.cut, cut, "{text}");
        }
    }

    #[tokio::test]
    async fn a_reply_the_model_has_ended_is_whole() {
        // The server says that the model is done, and keeps the line open.
        let mut chunks = events(CODE, None);
        chunks.pop();
        chunks.extend(vec![b": ping\n\n".to_vec(); 3000]);
        for ms in [None, Some(300), Some(20_000)] {
            let (backend, _) = raw(EVENTS, chunks.clone()).await;
            let ask = Ask {
                until: ms.and_then(soon),
                ..code()
            };
            let start = Instant::now();
            let reply = backend.ask(&ask).await.unwrap();
            assert!(!reply.cut && reply.text == CODE, "{ms:?}");
            assert!(start.elapsed() < Duration::from_secs(2), "{ms:?}");
        }
    }
}
