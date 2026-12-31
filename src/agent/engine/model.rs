//! Calls of a model, one or several at a time, and the time they may take.
use super::Engine;
use crate::agent::{
    backend::{Ask, Backend, Reply, Stop, OVER},
    stop, Result,
};
use serde_json::{json, Value};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// What a reply costs in units, besides its tokens. Units stand in for time
/// where a run must end at the same place on every machine.
const UNITS_EACH: usize = 100;

#[derive(Clone, Default)]
pub(super) struct Prompt {
    pub(super) system: String,
    pub(super) user: String,
    /// What the text holds, for the trace. Null where nothing was noted.
    pub(super) shown: Value,
}

/// A prompt as the server reads it, from its start.
fn read_by(prompt: &Prompt) -> String {
    format!("{}\n{}", prompt.system, prompt.user)
}

impl Engine<'_> {
    pub(super) async fn ask(
        &mut self,
        backend: &Arc<Backend>,
        prompt: &Prompt,
        schema: Option<&Value>,
        temperature: f64,
        room: usize,
    ) -> Result<Reply> {
        let seed = self.next_seed();
        let (stop, until) = self.waits(schema);
        let ask = Ask {
            system: &prompt.system,
            user: &prompt.user,
            schema,
            temperature,
            seed,
            room,
            stop,
            until,
        };
        self.asked(backend, prompt, "temperature", json!(temperature));
        let reply = self.within(backend.ask(&ask)).await?;
        let text = read_by(prompt);
        let pace = self.paces.entry(backend.model.clone()).or_default();
        let forecast = pace.forecast(&text, reply.output_tokens);
        pace.learn(text, reply.first_ms, reply.ms, reply.output_tokens);
        self.note(&reply, forecast);
        self.usable(reply, schema)
    }

    /// What ends a reply before the model does. Only code shows by itself
    /// where it is complete.
    fn waits(&self, schema: Option<&Value>) -> (Option<Stop>, Option<Instant>) {
        if !self.on("stream") {
            return (None, None);
        }
        let stop = schema.is_none().then_some(stop::complete as Stop);
        (stop, self.deadline)
    }

    /// Half a block of code may hold a whole function. Half an object says
    /// nothing that can be relied on.
    fn usable(&self, reply: Reply, schema: Option<&Value>) -> Result<Reply> {
        let until = self.waits(schema).1;
        let late = until.is_some_and(|d| Instant::now() >= d);
        if late
            && reply.cut
            && schema.is_some()
            && serde_json::from_str::<Value>(&reply.text).is_err()
        {
            return Err(OVER.into());
        }
        Ok(reply)
    }

    /// A seed no earlier request had. After the largest comes zero.
    fn next_seed(&mut self) -> u64 {
        self.seed = self.seed.wrapping_add(1);
        self.seed
    }

    /// Write down a prompt, and with it one setting of the request.
    pub(super) fn asked(&self, backend: &Backend, prompt: &Prompt, key: &str, value: Value) {
        let mut event =
            json!({"model":backend.model,"system":prompt.system,"user":prompt.user,key:value});
        if !prompt.shown.is_null() {
            event["shown"] = prompt.shown.clone();
        }
        self.record.event("prompt", event);
    }

    /// `forecast` is how long the reply should have taken, by the ones before.
    fn note(&mut self, reply: &Reply, forecast: Option<u64>) {
        self.calls += 1;
        self.spent += UNITS_EACH + reply.output_tokens;
        let mut event = json!({
            "text":reply.text,"prompt_tokens":reply.prompt_tokens,"cached_tokens":reply.cached_tokens,"output_tokens":reply.output_tokens,
            "took":reply.ms,"held":reply.held,"cut":reply.cut,"truncated":reply.truncated,
            "first_ms":reply.first_ms,"stopped":reply.stopped
        });
        if let Some(forecast) = forecast {
            event["forecast"] = json!(forecast);
        }
        self.record.event("reply", event);
        if reply.truncated {
            self.record.event("error", json!({"text":"The server cut the front of the prompt. Restart it with a larger context, or set --window to its real size."}));
        }
    }

    /// Several replies to one prompt, as many at a time as the server takes.
    pub(super) async fn sample(
        &mut self,
        backend: &Arc<Backend>,
        prompt: &Prompt,
        schema: Option<&Value>,
        heat: &[f64],
        room: usize,
    ) -> Result<Vec<Reply>> {
        if let [one] = heat {
            return Ok(vec![self.ask(backend, prompt, schema, *one, room).await?]);
        }
        self.asked(backend, prompt, "samples", json!(heat.len()));
        let (stop, until) = self.waits(schema);
        let mut tasks = Vec::new();
        for heat in heat {
            let seed = self.next_seed();
            let (backend, system, user, schema, heat) = (
                backend.clone(),
                prompt.system.clone(),
                prompt.user.clone(),
                schema.cloned(),
                *heat,
            );
            tasks.push(tokio::spawn(async move {
                backend
                    .ask(&Ask {
                        system: &system,
                        user: &user,
                        schema: schema.as_ref(),
                        temperature: heat,
                        seed,
                        room,
                        stop,
                        until,
                    })
                    .await
            }));
        }
        let (mut out, mut late) = (Vec::new(), None);
        for task in tasks {
            let reply = self.within(async { task.await? }).await;
            if let Ok(reply) = &reply {
                self.note(reply, None);
            }
            match reply.and_then(|r| self.usable(r, schema)) {
                Ok(reply) => out.push(reply),
                // One that came to nothing in time does not spoil the others.
                Err(why) if until.is_some_and(|d| Instant::now() >= d) => late = Some(why),
                Err(why) => return Err(why),
            }
        }
        // Replies that came side by side do not tell how long one takes.
        let pace = self.paces.entry(backend.model.clone()).or_default();
        pace.read(read_by(prompt));
        match late {
            Some(why) if out.is_empty() => Err(why),
            _ => Ok(out),
        }
    }

    /// Wait for a reply, but no longer than the run may take.
    async fn within(
        &self,
        reply: impl std::future::Future<Output = Result<Reply>>,
    ) -> Result<Reply> {
        let Some(deadline) = self.deadline else {
            return reply.await;
        };
        // A last reply may overrun a little, so that nearly done work counts.
        match tokio::time::timeout_at((deadline + Duration::from_secs(5)).into(), reply).await {
            Ok(reply) => reply,
            Err(_) => Err(OVER.into()),
        }
    }

    /// Whether the run as a whole has used up its time or its units.
    pub(super) fn over(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d) || self.used_up()
    }

    /// Whether the units are used up. Asked between two batches of replies,
    /// where `within` looks after the time.
    pub(super) fn used_up(&self) -> bool {
        self.job.units.is_some_and(|most| self.spent >= most)
    }

    /// Whether the run is over, or the current step had its share.
    pub(super) fn late(&self) -> bool {
        self.over() || self.turn_ends.is_some_and(|d| Instant::now() >= d)
    }

    /// Whether a reply to this prompt can still come in time, as far as the
    /// replies before it tell.
    pub(super) fn worth_asking(&self, prompt: &Prompt) -> bool {
        let Some(deadline) = self.deadline.filter(|_| self.on("stream")) else {
            return true;
        };
        let left = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u64;
        let text = read_by(prompt);
        // The prompt does not say who will read it. It is sent if any model
        // that works on steps may be fast enough.
        let mut least = None;
        for role in ["worker", "coder", "writer", "escalate"] {
            let Some(role) = self.roles.get(role) else {
                continue;
            };
            let pace = self.paces.get(&role.backend.model);
            let Some(need) = pace.and_then(|p| p.least(&text)) else {
                return true;
            };
            least = Some(least.map_or(need, |least: u64| least.min(need)));
        }
        let Some(need) = least.filter(|need| *need > left) else {
            return true;
        };
        self.record
            .event("too_late", json!({"left":left,"needs":need}));
        false
    }
}
