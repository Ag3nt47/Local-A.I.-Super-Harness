//! The flight recorder and the controls. Every prompt, reply, tool result
//! and check goes to one file per run, one JSON object a line. Any client
//! can follow that file, and pause, steer or stop the run through small
//! files beside it, from another process too.
use super::{cage::Secrets, private, Result};
use serde_json::{json, Map, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

pub struct Record {
    pub dir: PathBuf,
    file: Mutex<(File, usize)>,
    start: Instant,
    secrets: Secrets,
    /// Print a line per event for a person watching.
    pub talk: bool,
}

impl Record {
    pub fn open(dir: &Path, secrets: Secrets, talk: bool) -> Result<Self> {
        private(dir)?;
        let path = dir.join("trace.jsonl");
        let seen = fs::read_to_string(&path).map_or(0, |t| t.lines().count());
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            dir: dir.into(),
            file: Mutex::new((file, seen)),
            start: Instant::now(),
            secrets,
            talk,
        })
    }

    pub fn event(&self, kind: &str, data: Value) {
        let mut line = Map::new();
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        line.insert("n".into(), json!(file.1));
        line.insert("ms".into(), json!(self.start.elapsed().as_millis() as u64));
        line.insert("kind".into(), json!(kind));
        if let Value::Object(data) = data {
            line.extend(data);
        }
        let line = Value::Object(line);
        if self.talk {
            if let Some(said) = tell(&line, false) {
                eprintln!("{}", self.secrets.scrub(&said));
            }
        }
        // A full disk must not take the run down with it.
        if writeln!(file.0, "{}", self.secrets.scrub(&line.to_string())).is_ok() {
            file.1 += 1;
        }
    }

    /// Wait while paused. Returns new instructions, or an error to stop.
    pub async fn control(&self) -> Result<Option<String>> {
        let mut told = false;
        loop {
            if self.dir.join("stop").exists() {
                self.event("stopped", json!({}));
                return Err("The run was stopped.".into());
            }
            if !self.dir.join("pause").exists() {
                break;
            }
            if !told {
                self.event("paused", json!({}));
                told = true;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        if told {
            self.event("resumed", json!({}));
        }
        let (from, to) = (self.dir.join("steer"), self.dir.join("steer.taken"));
        if fs::rename(&from, &to).is_err() {
            return Ok(None);
        }
        let text = fs::read_to_string(&to)?.trim().to_owned();
        self.event("steered", json!({ "text": text }));
        Ok(Some(text).filter(|t| !t.is_empty()))
    }
}

/// The controls as another process uses them.
pub fn command(run: &Path, order: &str, text: &str) -> Result<()> {
    if !run.is_dir() {
        return Err("There is no such run.".into());
    }
    match order {
        "pause" | "stop" => fs::write(run.join(order), "")?,
        "resume" => {
            let _ = fs::remove_file(run.join("pause"));
        }
        "steer" => {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(run.join("steer"))?;
            writeln!(file, "{text}")?;
        }
        other => return Err(format!("Unknown order {other}.").into()),
    }
    Ok(())
}

pub fn read(run: &Path) -> Result<Vec<Value>> {
    let text = fs::read_to_string(run.join("trace.jsonl")).map_err(|_| "This run has no trace.")?;
    // The last line may be half written while a run is live.
    Ok(text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect())
}

fn short(text: &str, most: usize) -> String {
    let line = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut out: String = line.chars().take(most).collect();
    if out.len() < text.trim().len() {
        out.push('…');
    }
    out
}

/// One event as a line for a person. `full` adds prompts and replies.
pub fn tell(e: &Value, full: bool) -> Option<String> {
    let s = |key: &str| e[key].as_str().unwrap_or("");
    let n = |key: &str| e[key].as_u64().unwrap_or(0);
    let line = match s("kind") {
        "start" => format!("Run {}: {}", s("run"), short(s("goal"), 100)),
        "model" => format!(
            "{} on {}, {} tokens{}",
            s("model"),
            s("server"),
            n("window"),
            if e["known"] == true { "" } else { " (assumed)" }
        ),
        "baseline" => format!(
            "Checks before any change: {}",
            if e["ok"] == true {
                "passing"
            } else {
                "failing"
            }
        ),
        "plan" => format!(
            "Plan: {} step{}",
            n("steps"),
            if n("steps") == 1 { "" } else { "s" }
        ),
        "step" => format!("Step {}: {}", n("step"), short(s("goal"), 100)),
        "visit" => format!(
            "  visit {} to step {}{}",
            n("visit"),
            n("step"),
            if s("lead").is_empty() {
                String::new()
            } else {
                format!(", {} first", s("lead"))
            }
        ),
        "attempt" => format!(
            "  attempt {} with {}{}",
            n("attempt"),
            s("model"),
            if n("samples") > 1 {
                format!(", best of {}", n("samples"))
            } else {
                String::new()
            }
        ),
        "reply" if full => format!(
            "    model, {} in / {} out tokens, {} ms:\n{}",
            n("prompt_tokens"),
            n("output_tokens"),
            n("took"),
            s("text")
        ),
        "prompt" if full => format!("    prompt:\n{}\n{}", s("system"), s("user")),
        "misread" => format!("    unreadable reply: {}", short(s("hint"), 100)),
        "tool" => format!(
            "    {} {} → {}",
            s("tool"),
            s("about"),
            short(s("result"), 90)
        ),
        "check" => format!(
            "    check {}: {}",
            if e["ok"] == true { "passed" } else { "failed" },
            short(s("cause"), 100)
        ),
        "probe" => format!("    watched {}: {}", s("test"), short(s("calls"), 90)),
        "supplied" => format!("    added a missing import: {}", s("import")),
        "kept" => format!("    kept: {} tests still fail", n("failing")),
        "round" => format!("Round {}: {} open steps", n("round"), n("open")),
        "stuck" => format!("    stuck: {}", s("why")),
        "review" => format!("  review: {}", short(s("why"), 120)),
        "recipe" => format!(
            "  a known fix {}",
            if e["ok"] == true {
                "worked, no model needed"
            } else {
                "did not fit"
            }
        ),
        "escalate" => format!("  handing this step to {}", s("model")),
        "step_done" => format!("  step {} done", n("step")),
        "step_failed" => format!("  step {} not solved", n("step")),
        "parked" => format!("  step {} set aside: {}", n("step"), short(s("why"), 120)),
        "learned" => format!("  learned: {}", short(s("text"), 120)),
        "error" => format!("    error: {}", short(s("text"), 160)),
        "steered" => format!("  you said: {}", short(s("text"), 100)),
        "paused" => "  paused".into(),
        "resumed" => "  resumed".into(),
        "stopped" => "Stopped.".into(),
        "end" => format!(
            "Result: {} ({} model calls, {:.1} s)",
            s("result"),
            n("calls"),
            n("ms") as f64 / 1000.0
        ),
        _ => return None,
    };
    Some(line)
}

/// Whether a run's trouble came from the model, the server or the harness.
pub fn blame(events: &[Value]) -> Value {
    let count = |kind: &str, test: fn(&Value) -> bool| {
        events
            .iter()
            .filter(|e| e["kind"] == kind && test(e))
            .count()
    };
    json!({
        "calls": count("reply", |_| true),
        "unreadable_replies": count("misread", |_| true),
        "refused_tool_calls": count("tool", |e| e["ok"] == false),
        "failed_checks": count("check", |e| e["ok"] == false),
        "stuck": count("stuck", |_| true),
        "cut_prompts": count("reply", |e| e["truncated"] == true),
        "server_errors": count("error", |_| true),
        "prompt_tokens": events.iter().filter_map(|e| e["prompt_tokens"].as_u64()).sum::<u64>(),
        "cached_tokens": events.iter().filter_map(|e| e["cached_tokens"].as_u64()).sum::<u64>(),
        "output_tokens": events.iter().filter_map(|e| e["output_tokens"].as_u64()).sum::<u64>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::space::tests::Scratch;

    #[test]
    fn a_person_reads_a_line_about_each_visit() {
        let line = |event: Value| tell(&event, false).unwrap();
        assert_eq!(
            line(json!({"kind":"probe","test":"t.T.test_a","calls":"a(1) -> 2\nb(1) -> 3"})),
            "    watched t.T.test_a: a(1) -> 2…"
        );
        assert_eq!(
            line(json!({"kind":"supplied","import":"a.py: import re"})),
            "    added a missing import: a.py: import re"
        );
        assert_eq!(
            line(json!({"kind":"visit","step":3,"visit":2,"lead":"Parser.atom"})),
            "  visit 2 to step 3, Parser.atom first"
        );
        assert_eq!(
            line(json!({"kind":"visit","step":3,"visit":1})),
            "  visit 1 to step 3"
        );
        assert_eq!(
            line(json!({"kind":"parked","step":3,"why":"no place is left"})),
            "  step 3 set aside: no place is left"
        );
        assert!(tell(&json!({"kind":"prompt","shown":{}}), false).is_none());
    }

    #[tokio::test]
    async fn a_run_can_be_followed_paused_steered_and_stopped() {
        let s = Scratch::new();
        let mut secrets = Secrets::default();
        secrets.add("TOKEN", "abcdefgh1234");
        let record = Record::open(&s.0.join("run"), secrets, false).unwrap();
        record.event(
            "tool",
            json!({"tool":"read_file","result":"has abcdefgh1234 in it","ok":true}),
        );
        let seen = read(&record.dir).unwrap();
        assert_eq!(seen[0]["result"], "has [secret TOKEN] in it");
        assert!(tell(&seen[0], false).unwrap().contains("read_file"));
        command(&record.dir, "steer", "use the cache").unwrap();
        command(&record.dir, "pause", "").unwrap();
        let dir = record.dir.clone();
        let resume = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            command(&dir, "resume", "").unwrap();
        });
        assert_eq!(
            record.control().await.unwrap().as_deref(),
            Some("use the cache")
        );
        resume.await.unwrap();
        assert_eq!(record.control().await.unwrap(), None);
        command(&record.dir, "stop", "").unwrap();
        assert!(record.control().await.is_err());
        assert!(command(&s.0.join("none"), "stop", "").is_err());
        let kinds: Vec<_> = read(&record.dir)
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(kinds, ["tool", "paused", "resumed", "steered", "stopped"]);
    }
}
