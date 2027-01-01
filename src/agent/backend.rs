//! One interface to the servers local models run on. It asks each server for
//! its real context window, so nothing is cut off the front of a prompt
//! unseen, and holds the model to a schema by whatever means the server has.
use super::Result;
use serde_json::{json, Value};
use std::{
    sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
    time::{Duration, Instant},
};

mod pieces;

/// What a run is told when a reply did not come in time.
pub(crate) const OVER: &str = "The time for this run is over.";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ollama,
    LlamaCpp,
    LmStudio,
    Vllm,
    Other,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::LlamaCpp => "llama.cpp",
            Self::LmStudio => "lm-studio",
            Self::Vllm => "vllm",
            Self::Other => "openai-compatible",
        }
    }
}

/// How the server is asked to hold a reply to a schema.
const JSON_SCHEMA: u8 = 0;
const JSON_OBJECT: u8 = 1;
const UNHELD: u8 = 2;

/// What whole replies told about `muses`.
const UNKNOWN: u8 = 0;
const NEVER: u8 = 1;
const MUSES: u8 = 2;

pub struct Backend {
    pub kind: Kind,
    pub model: String,
    /// Tokens the server really keeps for one request.
    pub window: usize,
    /// Whether the server confirmed `window`.
    pub known: bool,
    /// Requests the server works on at once.
    pub slots: usize,
    base: String,
    root: String,
    key: Option<String>,
    client: reqwest::Client,
    hold: AtomicU8,
    /// Characters per token in thousandths, learned from replies.
    ratio: AtomicU64,
    /// The server refused to send a reply in pieces.
    whole: AtomicBool,
    /// A reply has come, so it is known whether the server counts tokens.
    heard: AtomicBool,
    /// Whether the text of this model begins with thoughts that no tag opens.
    muses: AtomicU8,
}

/// Tells from the text so far whether a reply is complete.
pub type Stop = fn(&str) -> bool;

pub struct Ask<'a> {
    /// The same for every request of a role, so the server can keep it.
    pub system: &'a str,
    /// Grows at its end from turn to turn for the same reason.
    pub user: &'a str,
    pub schema: Option<&'a Value>,
    pub temperature: f64,
    pub seed: u64,
    pub room: usize,
    /// When not to wait for the end of the reply.
    pub stop: Option<Stop>,
    /// When to stop reading. Where neither is set the reply comes as a whole.
    pub until: Option<Instant>,
}

#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub text: String,
    pub prompt_tokens: usize,
    pub cached_tokens: usize,
    pub output_tokens: usize,
    pub ms: u64,
    /// Until the first piece of the reply came. 0 where nobody looked.
    pub first_ms: u64,
    /// The server was asked to enforce the schema.
    pub held: bool,
    /// The output limit, the time or the server ended the reply, or it went in
    /// circles. Its last block may be half.
    pub cut: bool,
    /// Nobody waited for the model to end the reply.
    pub stopped: bool,
    /// The server saw far fewer tokens than were sent.
    pub truncated: bool,
}

fn number(value: &Value, path: &str) -> Option<usize> {
    value.pointer(path)?.as_u64().map(|n| n as usize)
}

/// What a server says went wrong, if anything did.
fn fault(raw: &Value) -> Option<String> {
    let error = &raw["error"];
    let why = error["message"].as_str().or(error.as_str());
    (error.is_string() || error.is_object()).then(|| why.unwrap_or("").to_owned())
}

/// Tokens as the server counted them. 0 where it did not say.
#[derive(Default)]
struct Counts {
    prompt: usize,
    cached: usize,
    output: usize,
}

impl Counts {
    /// Take over what a piece of a reply says. Most pieces say nothing.
    fn update(&mut self, raw: &Value) {
        let find = |paths: &[&str]| paths.iter().find_map(|p| number(raw, p));
        let set =
            |to: &mut usize, seen: Option<usize>| *to = seen.filter(|n| *n > 0).unwrap_or(*to);
        // llama.cpp tells what it read apart from what it had kept.
        let read = number(raw, "/timings/prompt_n").zip(number(raw, "/timings/cache_n"));
        set(
            &mut self.prompt,
            find(&["/usage/prompt_tokens", "/prompt_eval_count"])
                .or(read.map(|(new, old)| new + old)),
        );
        set(
            &mut self.cached,
            find(&[
                "/usage/prompt_tokens_details/cached_tokens",
                "/timings/cache_n",
            ]),
        );
        set(
            &mut self.output,
            find(&[
                "/usage/completion_tokens",
                "/eval_count",
                "/timings/predicted_n",
            ]),
        );
    }
}

/// A check of the project can hold up this client for longer than a server
/// keeps an idle connection, so each request opens its own.
fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .read_timeout(Duration::from_secs(900))
        .pool_max_idle_per_host(0)
        .build()
}

impl Backend {
    /// Find out what is listening at `base` and agree on a context window.
    /// `want` is the window to request where the server lets us choose.
    pub async fn connect(base: &str, model: &str, want: Option<usize>) -> Result<Self> {
        let mut url = reqwest::Url::parse(base)?;
        if url.scheme() != "http"
            || !matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))
            || url.query().is_some()
            || !url.username().is_empty()
        {
            return Err("The model server must be a loopback HTTP URL. Put a cloud model behind a local gateway.".into());
        }
        if url.host_str() == Some("localhost") {
            url.set_host(Some("127.0.0.1"))?;
        }
        let base = url.as_str().trim_end_matches('/').to_owned();
        let root = base.trim_end_matches("/v1").to_owned();
        let client = client()?;
        let mut out = Self {
            kind: Kind::Other,
            model: model.into(),
            window: want.unwrap_or(4096),
            known: false,
            slots: 1,
            base,
            root,
            key: std::env::var("LASH_UPSTREAM_KEY").ok(),
            client,
            hold: AtomicU8::new(JSON_SCHEMA),
            ratio: AtomicU64::new(3200),
            whole: AtomicBool::new(false),
            heard: AtomicBool::new(false),
            muses: AtomicU8::new(UNKNOWN),
        };
        out.handshake(want).await?;
        Ok(out)
    }

    async fn get(&self, url: String) -> Option<Value> {
        let request = self.client.get(url).timeout(Duration::from_secs(5));
        let request = match &self.key {
            Some(key) => request.bearer_auth(key),
            None => request,
        };
        let response = request.send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        response.json().await.ok()
    }

    async fn handshake(&mut self, want: Option<usize>) -> Result<()> {
        let at = reqwest::Url::parse(&self.root)?;
        let host = at
            .host_str()
            .unwrap_or("127.0.0.1")
            .trim_matches(['[', ']'])
            .to_owned();
        let port = at.port_or_known_default().unwrap_or(80);
        if let Some(about) = self.get(format!("{}/api/version", self.root)).await {
            if about["version"].is_string() {
                self.kind = Kind::Ollama;
                let shown: Value = self
                    .client
                    .post(format!("{}/api/show", self.root))
                    .json(&json!({"model":self.model}))
                    .send()
                    .await?
                    .json()
                    .await
                    .unwrap_or_default();
                if shown["error"].is_string() {
                    return Err(
                        format!("The server does not have the model {}.", self.model).into(),
                    );
                }
                let trained = shown["model_info"].as_object().and_then(|info| {
                    let (_, n) = info.iter().find(|(k, _)| k.ends_with(".context_length"))?;
                    n.as_u64().map(|n| n as usize)
                });
                // Ollama's own default is small and it drops the front of a
                // longer prompt, so the window goes with every request.
                let want = want.unwrap_or(16_384);
                self.window = trained.map_or(want, |n| n.min(want));
                self.known = true;
                return Ok(());
            }
        }
        if let Some(props) = self.get(format!("{}/props", self.root)).await {
            if let Some(n) = number(&props, "/default_generation_settings/n_ctx") {
                self.kind = Kind::LlamaCpp;
                self.window = want.map_or(n, |w| w.min(n));
                self.known = true;
                self.slots = number(&props, "/total_slots").unwrap_or(1).clamp(1, 8);
                return Ok(());
            }
        }
        if let Some(list) = self.get(format!("{}/api/v0/models", self.root)).await {
            let mine = list["data"]
                .as_array()
                .and_then(|all| all.iter().find(|m| m["id"] == self.model.as_str()));
            if let Some(mine) = mine {
                self.kind = Kind::LmStudio;
                let loaded = number(mine, "/loaded_context_length");
                self.known = loaded.is_some();
                self.window = match (loaded.or(number(mine, "/max_context_length")), want) {
                    (Some(n), Some(want)) => n.min(want),
                    (Some(n), None) => n.min(if self.known { n } else { 4096 }),
                    (None, want) => want.unwrap_or(4096),
                };
                return Ok(());
            }
        }
        // A server that is still busy with an earlier reply answers late.
        let mut list = None;
        for _ in 0..12 {
            list = self.get(format!("{}/models", self.base)).await;
            if list.is_some() || std::net::TcpStream::connect((host.as_str(), port)).is_err() {
                break;
            }
        }
        let list = list.ok_or(
            "Could not reach the model server. Check --base and that the server is running.",
        )?;
        let mine = list["data"]
            .as_array()
            .and_then(|all| all.iter().find(|m| m["id"] == self.model.as_str()));
        if let Some(n) = mine.and_then(|m| number(m, "/max_model_len")) {
            self.kind = Kind::Vllm;
            self.window = want.map_or(n, |w| w.min(n));
            self.known = true;
            self.slots = 4;
        }
        Ok(())
    }

    /// Tokens in a text, by the ratio seen in this model's own replies.
    pub fn tokens(&self, text: &str) -> usize {
        (text.len() as u64 * 1000 / self.ratio.load(Ordering::Relaxed).max(1)) as usize + 1
    }

    /// Characters that fit in a number of tokens.
    pub fn chars(&self, tokens: usize) -> usize {
        (tokens as u64 * self.ratio.load(Ordering::Relaxed) / 1000) as usize
    }

    fn learn(&self, sent: usize, seen: usize) -> bool {
        if seen < 64 {
            return false;
        }
        let now = sent as u64 * 1000 / seen as u64;
        let old = self.ratio.load(Ordering::Relaxed);
        // Text does not reach eight characters a token. The rest is missing.
        let truncated = now > 8000 && now > old * 2;
        if !truncated {
            // Lean to the careful side: denser text lowers the ratio at once.
            let next = if now < old { now } else { (old * 7 + now) / 8 };
            self.ratio.store(next.clamp(1200, 4500), Ordering::Relaxed);
        }
        truncated
    }

    /// Some chat templates open the thoughts in the prompt, so that a reply
    /// holds only their end. Only a whole reply can show that there is none.
    fn notice(&self, reply: &Reply) {
        if let Some((before, _)) = reply.text.split_once("</think>") {
            if !before.contains("<think>") {
                self.muses.store(MUSES, Ordering::Relaxed);
            }
        } else if !reply.cut && !reply.stopped && !reply.text.is_empty() {
            let _ =
                self.muses
                    .compare_exchange(UNKNOWN, NEVER, Ordering::Relaxed, Ordering::Relaxed);
        }
    }

    pub async fn ask(&self, ask: &Ask<'_>) -> Result<Reply> {
        let need = self.tokens(ask.system) + self.tokens(ask.user) + ask.room;
        if need > self.window {
            return Err(format!(
                "The prompt needs about {need} tokens and the server keeps {}.",
                self.window
            )
            .into());
        }
        let pieces = ask.stop.is_some() || ask.until.is_some();
        // Set when the server refused to send this reply in pieces.
        let mut refused = false;
        loop {
            let hold = self.hold.load(Ordering::Relaxed);
            // The window is a guess here, and only a count of the prompt can
            // show that the guess is wrong. Whole replies are likelier to
            // bring one.
            let first = !self.known && !self.heard.load(Ordering::Relaxed);
            let stream = pieces && !refused && !first && !self.whole.load(Ordering::Relaxed);
            let start = Instant::now();
            let (status, why) = match self.send(ask, hold, stream).await? {
                Ok(mut reply) => {
                    if refused {
                        self.whole.store(true, Ordering::Relaxed);
                    }
                    self.heard.store(true, Ordering::Relaxed);
                    if ask.schema.is_none() {
                        self.notice(&reply);
                    }
                    reply.ms = start.elapsed().as_millis() as u64;
                    reply.held = ask.schema.is_some() && hold < UNHELD;
                    reply.truncated =
                        self.learn(ask.system.len() + ask.user.len(), reply.prompt_tokens);
                    return Ok(reply);
                }
                Err(refusal) => refusal,
            };
            // An older server may not know this way of sending a reply.
            if stream && status.as_u16() < 502 {
                refused = true;
                continue;
            }
            // Or this way of holding it.
            if ask.schema.is_some() && hold < UNHELD && status.as_u16() < 502 {
                self.hold.store(hold + 1, Ordering::Relaxed);
                refused = false;
                continue;
            }
            return Err(format!("The model server refused: {status} {why}").into());
        }
    }

    /// Send a request once. The inner error is what the server had against it.
    async fn send(
        &self,
        ask: &Ask<'_>,
        hold: u8,
        stream: bool,
    ) -> Result<std::result::Result<Reply, (reqwest::StatusCode, String)>> {
        // Without pieces nothing could be kept, so whoever asks sets the limit.
        let until = ask.until.filter(|_| stream);
        if until.is_some_and(|at| Instant::now() >= at) {
            return Err(OVER.into());
        }
        let start = Instant::now();
        let (url, body) = self.request(ask, hold, stream);
        let request = self.client.post(url).json(&body);
        let request = match &self.key {
            Some(key) => request.bearer_auth(key),
            None => request,
        };
        let response = pieces::by(until, request.send()).await??;
        let status = response.status();
        // Some servers send the whole reply whatever they were asked for.
        let kind = response.headers().get(reqwest::header::CONTENT_TYPE);
        let whole = kind.is_some_and(|k| k.as_bytes().starts_with(b"application/json"));
        if stream && status.is_success() && !whole {
            let reply = self.listen(response, ask, start).await?;
            return Ok(reply.map_err(|why| (status, why)));
        }
        let raw: Value = pieces::by(until, response.json())
            .await?
            .unwrap_or_default();
        let why = fault(&raw);
        if !status.is_success() || why.is_some() {
            return Ok(Err((status, why.unwrap_or_default())));
        }
        self.read(&raw).map(Ok)
    }

    fn request(&self, ask: &Ask<'_>, hold: u8, stream: bool) -> (String, Value) {
        let messages = json!([
            {"role":"system","content":ask.system},
            {"role":"user","content":ask.user}
        ]);
        if self.kind == Kind::Ollama {
            let mut body = json!({
                "model":self.model, "messages":messages, "stream":stream, "keep_alive":"15m",
                "options":{"num_ctx":self.window,"num_predict":ask.room,"temperature":ask.temperature,"seed":ask.seed}
            });
            if let Some(schema) = ask.schema.filter(|_| hold < UNHELD) {
                body["format"] = if hold == JSON_SCHEMA {
                    schema.clone()
                } else {
                    json!("json")
                };
            }
            return (format!("{}/api/chat", self.root), body);
        }
        let mut body = json!({
            "model":self.model, "messages":messages, "stream":stream,
            "max_tokens":ask.room, "temperature":ask.temperature, "seed":ask.seed
        });
        if self.kind == Kind::LlamaCpp {
            body["cache_prompt"] = json!(true);
        }
        if stream {
            body["stream_options"] = json!({"include_usage":true});
            // The usage comes at the very end, which is often not waited for.
            if self.kind == Kind::LlamaCpp {
                body["timings_per_token"] = json!(true);
            }
        }
        if let Some(schema) = ask.schema {
            match hold {
                JSON_SCHEMA => {
                    body["response_format"] = json!({"type":"json_schema","json_schema":{"name":"reply","strict":true,"schema":schema}})
                }
                JSON_OBJECT => {
                    body["response_format"] = json!({"type":"json_object","schema":schema})
                }
                _ => {}
            }
        }
        (format!("{}/chat/completions", self.base), body)
    }

    fn read(&self, raw: &Value) -> Result<Reply> {
        let mut counts = Counts::default();
        counts.update(raw);
        let text = ["/message/content", "/choices/0/message/content"]
            .iter()
            .find_map(|p| raw.pointer(p)?.as_str())
            .or_else(|| {
                let message = raw.pointer("/choices/0/message")?;
                message["reasoning_content"]
                    .as_str()
                    .or(message["reasoning"].as_str())
            })
            .ok_or("The server sent no text.")?;
        let ended = ["/done_reason", "/choices/0/finish_reason"]
            .iter()
            .find_map(|p| raw.pointer(p)?.as_str());
        Ok(Reply {
            text: text.into(),
            prompt_tokens: counts.prompt,
            cached_tokens: counts.cached,
            output_tokens: counts.output,
            cut: ended == Some("length"),
            ..Reply::default()
        })
    }
}

/// The command that starts a llama.cpp server the way the agent uses it: a
/// kept prompt prefix, room for parallel samples and an optional draft model.
pub fn llama_server(
    gguf: &str,
    draft: Option<&str>,
    window: usize,
    slots: usize,
    port: u16,
) -> Vec<String> {
    let mut out: Vec<String> = ["llama-server", "-m", gguf, "--host", "127.0.0.1", "--port"]
        .map(String::from)
        .into();
    out.push(port.to_string());
    out.extend([
        "-c".into(),
        (window * slots).to_string(),
        "-np".into(),
        slots.to_string(),
    ]);
    out.extend(["--cache-reuse", "256", "--jinja"].map(String::from));
    if let Some(draft) = draft {
        out.extend(["-md", draft, "--draft-max", "16"].map(String::from));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use axum::{body::Body, response::IntoResponse, response::Response};
    use axum::{
        extract::State,
        routing::{get, post},
        Json, Router,
    };
    use std::sync::{atomic::AtomicUsize, Arc, Mutex};

    pub(crate) type Script = Arc<Mutex<Vec<String>>>;

    /// A server that answers from a script, in order, and records requests.
    pub(crate) async fn scripted(replies: &[&str], window: usize) -> (String, Script) {
        let left: Script = Arc::new(Mutex::new(
            replies.iter().rev().map(|r| r.to_string()).collect(),
        ));
        let seen: Script = Arc::default();
        let log = seen.clone();
        let app = Router::new()
            .route("/props", get(move || async move { Json(json!({"default_generation_settings":{"n_ctx":window},"total_slots":2})) }))
            .route("/v1/chat/completions", post(move |State(left): State<Script>, Json(body): Json<Value>| async move {
                log.lock().unwrap().push(body.to_string());
                let text = left.lock().unwrap().pop().unwrap_or_else(|| "{}".into());
                Json(json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":0,"completion_tokens":1}}))
            }))
            .with_state(left);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (base, seen)
    }

    /// Like uvicorn, this server closes a connection that is idle for a
    /// moment. A check that holds up the client hides that from it.
    #[tokio::test]
    async fn a_connection_closed_during_a_long_check_is_not_used_again() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                std::thread::spawn(move || {
                    stream
                        .set_read_timeout(Some(Duration::from_millis(100)))
                        .unwrap();
                    let mut space = [0; 4096];
                    while matches!(stream.read(&mut space), Ok(n) if n > 0) {
                        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\n\r\n{}");
                    }
                });
            }
        });
        let client = client().unwrap();
        for _ in 0..3 {
            let reply = client.post(&base).body("{}").send().await.unwrap();
            assert_eq!(reply.text().await.unwrap(), "{}");
            // Blocks the only thread, as a check of the project does.
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    /// What a server with a reply in pieces has noticed.
    #[derive(Clone, Default)]
    pub(crate) struct Watched {
        pub(crate) seen: Script,
        /// Pieces that were sent.
        pub(crate) sent: Arc<AtomicUsize>,
        /// Replies that nobody waited for.
        pub(crate) left: Arc<AtomicUsize>,
    }

    impl Watched {
        pub(crate) fn sent(&self) -> usize {
            self.sent.load(Ordering::SeqCst)
        }

        /// Whether a client left within a second. A server notices it late.
        pub(crate) async fn was_left(&self) -> bool {
            for _ in 0..100 {
                if self.left.load(Ordering::SeqCst) > 0 {
                    return true;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            false
        }

        /// Send these pieces one by one, with a pause before each.
        pub(crate) fn drip(&self, kind: &'static str, pieces: Vec<Vec<u8>>, gap: u64) -> Response {
            struct Rest(std::vec::IntoIter<Vec<u8>>, Watched);
            impl Drop for Rest {
                fn drop(&mut self) {
                    let left = usize::from(self.0.len() > 0);
                    self.1.left.fetch_add(left, Ordering::SeqCst);
                }
            }
            let rest = Rest(pieces.into_iter(), self.clone());
            let body = futures_util::stream::unfold(rest, move |mut rest| async move {
                tokio::time::sleep(Duration::from_millis(gap)).await;
                let piece = rest.0.next()?;
                rest.1.sent.fetch_add(1, Ordering::SeqCst);
                Some((Ok::<_, std::io::Error>(piece), rest))
            });
            ([("content-type", kind)], Body::from_stream(body)).into_response()
        }
    }

    /// A text as a server of the OpenAI form sends it, a few characters at a time.
    pub(crate) fn events(text: &str, usage: Option<usize>) -> Vec<Vec<u8>> {
        let event = |v: Value| format!("data: {v}\n\n").into_bytes();
        let letters: Vec<char> = text.chars().collect();
        let mut out = vec![event(
            json!({"choices":[{"delta":{"role":"assistant"},"finish_reason":null}]}),
        )];
        out.extend(letters.chunks(5).map(|c| {
            event(json!({"choices":[{"delta":{"content":c.iter().collect::<String>()},"finish_reason":null}]}))
        }));
        out.push(event(
            json!({"choices":[{"delta":{},"finish_reason":"stop"}]}),
        ));
        if let Some(prompt) = usage {
            out.push(event(
                json!({"choices":[],"usage":{"prompt_tokens":prompt,"completion_tokens":77}}),
            ));
        }
        out.push(b"data: [DONE]\n\n".to_vec());
        out
    }

    /// Like `scripted`, but a reply comes in pieces where a request allows it.
    pub(crate) async fn dripping(
        replies: &[&str],
        gap: u64,
        window: Option<usize>,
    ) -> (String, Watched) {
        let left: Script = Arc::new(Mutex::new(
            replies.iter().rev().map(|r| r.to_string()).collect(),
        ));
        let watched = Watched::default();
        let log = watched.clone();
        let base = serve(window, move |body| {
            log.seen.lock().unwrap().push(body.to_string());
            let text = left.lock().unwrap().pop().unwrap_or_else(|| "{}".into());
            if body["stream"] == true {
                return log.drip("text/event-stream", events(&text, None), gap);
            }
            Json(json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}]}))
                .into_response()
        })
        .await;
        (base, watched)
    }

    /// A server that answers a request as it is told. It tells its window if
    /// it has one.
    pub(crate) async fn serve(
        window: Option<usize>,
        answer: impl Fn(&Value) -> Response + Clone + Send + Sync + 'static,
    ) -> String {
        let mut app = Router::new()
            .route(
                "/v1/models",
                get(|| async { Json(json!({"data":[{"id":"m"}]})) }),
            )
            .route(
                "/v1/chat/completions",
                post(move |Json(body): Json<Value>| async move { answer(&body) }),
            );
        if let Some(window) = window {
            let props = json!({"default_generation_settings":{"n_ctx":window},"total_slots":2});
            app = app.route("/props", get(move || async move { Json(props) }));
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    pub(super) fn ask<'a>(user: &'a str, schema: Option<&'a Value>) -> Ask<'a> {
        Ask {
            system: "s",
            user,
            schema,
            temperature: 0.0,
            seed: 1,
            room: 100,
            stop: None,
            until: None,
        }
    }

    #[tokio::test]
    async fn the_window_comes_from_the_server_and_is_kept() {
        let (base, seen) = scripted(&["{\"a\":1}"], 2048).await;
        let backend = Backend::connect(&base, "m", None).await.unwrap();
        assert_eq!(
            (backend.kind, backend.window, backend.known, backend.slots),
            (Kind::LlamaCpp, 2048, true, 2)
        );
        let schema = json!({"type":"object"});
        let reply = backend.ask(&ask("hi", Some(&schema))).await.unwrap();
        assert!(reply.held && reply.text == "{\"a\":1}");
        let sent: Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        assert_eq!(sent["response_format"]["json_schema"]["schema"], schema);
        assert_eq!(sent["cache_prompt"], true);
        // Too long is an error here, never a silent cut at the server.
        let long = "word ".repeat(4000);
        assert!(backend
            .ask(&ask(&long, None))
            .await
            .unwrap_err()
            .to_string()
            .contains("2048"));
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn an_older_server_steps_down_to_plain_replies() {
        let app = Router::new()
            .route("/v1/models", get(|| async { Json(json!({"data":[{"id":"m"}]})) }))
            .route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
                if body.get("response_format").is_some() {
                    return (axum::http::StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"error":{"message":"no"}})));
                }
                (axum::http::StatusCode::OK, Json(json!({"choices":[{"message":{"content":"ok"},"finish_reason":"length"}]})))
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let backend = Backend::connect(&base, "m", None).await.unwrap();
        assert_eq!((backend.kind, backend.known), (Kind::Other, false));
        let reply = backend.ask(&ask("hi", Some(&json!({})))).await.unwrap();
        assert!(!reply.held && reply.cut);
    }

    #[tokio::test]
    async fn only_loopback() {
        for base in [
            "https://example.org/v1",
            "http://example.org/v1",
            "http://u@127.0.0.1/v1",
        ] {
            assert!(Backend::connect(base, "m", None).await.is_err());
        }
    }
}
