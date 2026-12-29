//! One interface to the servers local models run on. It asks each server for
//! its real context window, so nothing is cut off the front of a prompt
//! unseen, and holds the model to a schema by whatever means the server has.
use super::Result;
use serde_json::{json, Value};
use std::{
    sync::atomic::{AtomicU64, AtomicU8, Ordering},
    time::{Duration, Instant},
};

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
}

pub struct Ask<'a> {
    /// The same for every request of a role, so the server can keep it.
    pub system: &'a str,
    /// Grows at its end from turn to turn for the same reason.
    pub user: &'a str,
    pub schema: Option<&'a Value>,
    pub temperature: f64,
    pub seed: u64,
    pub room: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub text: String,
    pub prompt_tokens: usize,
    pub cached_tokens: usize,
    pub output_tokens: usize,
    pub ms: u64,
    /// The server was asked to enforce the schema.
    pub held: bool,
    /// The reply ended at the output limit.
    pub cut: bool,
    /// The server saw far fewer tokens than were sent.
    pub truncated: bool,
}

fn number(value: &Value, path: &str) -> Option<usize> {
    value.pointer(path)?.as_u64().map(|n| n as usize)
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
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_secs(900))
            .build()?;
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

    pub async fn ask(&self, ask: &Ask<'_>) -> Result<Reply> {
        let need = self.tokens(ask.system) + self.tokens(ask.user) + ask.room;
        if need > self.window {
            return Err(format!(
                "The prompt needs about {need} tokens and the server keeps {}.",
                self.window
            )
            .into());
        }
        loop {
            let hold = self.hold.load(Ordering::Relaxed);
            let start = Instant::now();
            let (url, body) = self.request(ask, hold);
            let request = self.client.post(url).json(&body);
            let request = match &self.key {
                Some(key) => request.bearer_auth(key),
                None => request,
            };
            let response = request.send().await?;
            let status = response.status();
            let raw: Value = response.json().await.unwrap_or_default();
            if !status.is_success() || raw["error"].is_string() || raw["error"].is_object() {
                // An older server may not know this way of holding a reply.
                if ask.schema.is_some() && hold < UNHELD && status.as_u16() < 502 {
                    self.hold.store(hold + 1, Ordering::Relaxed);
                    continue;
                }
                let why = raw["error"]["message"].as_str().or(raw["error"].as_str());
                return Err(
                    format!("The model server refused: {status} {}", why.unwrap_or("")).into(),
                );
            }
            let ms = start.elapsed().as_millis() as u64;
            let mut reply = self.read(&raw)?;
            reply.ms = ms;
            reply.held = ask.schema.is_some() && hold < UNHELD;
            reply.truncated = self.learn(ask.system.len() + ask.user.len(), reply.prompt_tokens);
            return Ok(reply);
        }
    }

    fn request(&self, ask: &Ask<'_>, hold: u8) -> (String, Value) {
        let messages = json!([
            {"role":"system","content":ask.system},
            {"role":"user","content":ask.user}
        ]);
        if self.kind == Kind::Ollama {
            let mut body = json!({
                "model":self.model, "messages":messages, "stream":false, "keep_alive":"15m",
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
            "model":self.model, "messages":messages, "stream":false,
            "max_tokens":ask.room, "temperature":ask.temperature, "seed":ask.seed
        });
        if self.kind == Kind::LlamaCpp {
            body["cache_prompt"] = json!(true);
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
        let find = |paths: &[&str]| paths.iter().find_map(|p| number(raw, p)).unwrap_or(0);
        let text = ["/message/content", "/choices/0/message/content"]
            .iter()
            .find_map(|p| raw.pointer(p)?.as_str())
            .or_else(|| {
                raw.pointer("/choices/0/message/reasoning_content")?
                    .as_str()
            })
            .ok_or("The server sent no text.")?;
        let ended = ["/done_reason", "/choices/0/finish_reason"]
            .iter()
            .find_map(|p| raw.pointer(p)?.as_str());
        Ok(Reply {
            text: text.into(),
            prompt_tokens: find(&["/usage/prompt_tokens", "/prompt_eval_count"]),
            cached_tokens: find(&[
                "/usage/prompt_tokens_details/cached_tokens",
                "/timings/cache_n",
            ]),
            output_tokens: find(&["/usage/completion_tokens", "/eval_count"]),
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
    use axum::{
        extract::State,
        routing::{get, post},
        Json, Router,
    };
    use std::sync::{Arc, Mutex};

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

    fn ask<'a>(user: &'a str, schema: Option<&'a Value>) -> Ask<'a> {
        Ask {
            system: "s",
            user,
            schema,
            temperature: 0.0,
            seed: 1,
            room: 100,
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
