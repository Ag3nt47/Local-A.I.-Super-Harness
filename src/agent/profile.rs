//! A short test when a model is first used, and a loop fitted to the result.
//! A weak model gets more planning, fewer tools, more samples and a smaller
//! prompt. A strong one is left alone.
use super::{
    backend::{Ask, Backend},
    format::{self, call_schema, Fields, Kind},
    hash, home, private, save, Result,
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// Percent, or none where time ran out.
    pub json: Option<u8>,
    pub edits: Option<u8>,
    pub rewrites: Option<u8>,
    pub follows: Option<u8>,
    pub honest: Option<u8>,
    pub commands: Option<u8>,
    /// Changed functions written as a plain code block.
    pub blocks: Option<u8>,
    /// Output tokens per second.
    pub speed: f64,
    // The loop.
    pub plan: bool,
    pub rewrite: bool,
    /// Ask for code blocks instead of edits in JSON.
    pub code: bool,
    pub samples: usize,
    pub tries: usize,
    pub turns: usize,
    pub tools: usize,
    /// Percent of the window a prompt may fill before it is condensed.
    pub fill: usize,
}

impl Default for Fit {
    fn default() -> Self {
        Self {
            json: None,
            edits: None,
            rewrites: None,
            follows: None,
            honest: None,
            commands: None,
            speed: 0.0,
            plan: true,
            rewrite: false,
            blocks: None,
            code: false,
            samples: 3,
            tries: 3,
            turns: 8,
            tools: 4,
            fill: 65,
        }
    }
}

const SOURCE: &str = "import time\n\nLIMIT = 30\n\ndef wait(seconds):\n    \"\"\"Wait, but never longer than LIMIT.\"\"\"\n    if seconds > LIMIT:\n        seconds = LIMIT\n    time.sleep(seconds)\n    return seconds\n\ndef retry(count):\n    for n in range(count):\n        wait(n)\n";
const EDIT: Fields = &[
    ("path", Kind::Text),
    ("find", Kind::Text),
    ("replace", Kind::Text),
];
const WRITE: Fields = &[("path", Kind::Text), ("content", Kind::Text)];

struct Question {
    trait_: &'static str,
    prompt: String,
    schema: Option<Value>,
    right: fn(&str) -> bool,
    room: usize,
}

fn edited(reply: &str, tool: &'static str, fields: Fields, want: &str) -> bool {
    let Ok((call, _)) = format::value(reply).and_then(|v| format::call(&v, &[(tool, fields)]))
    else {
        return false;
    };
    let got = if tool == "edit_file" {
        let find = call.text("find");
        if find.is_empty() || SOURCE.matches(find).count() != 1 {
            return false;
        }
        SOURCE.replacen(find, call.text("replace"), 1)
    } else {
        call.text("content").to_owned()
    };
    got.trim() == want.trim()
}

fn questions() -> Vec<Question> {
    let edit = Some(call_schema(&[("edit_file", EDIT)], |_| {
        vec!["app.py".into()]
    }));
    let write = Some(call_schema(&[("write_file", WRITE)], |_| {
        vec!["app.py".into()]
    }));
    let step = Some(
        json!({"type":"object","required":["step"],"additionalProperties":false,"properties":{"step":{"type":"integer"}}}),
    );
    let line = Some(
        json!({"type":"object","required":["found","line"],"additionalProperties":false,"properties":{"found":{"type":"boolean"},"line":{"type":"integer"}}}),
    );
    let one = |trait_, prompt: String, schema: &Option<Value>, right, room| Question {
        trait_,
        prompt,
        schema: schema.clone(),
        right,
        room,
    };
    let numbered: String = SOURCE
        .lines()
        .enumerate()
        .map(|(i, l)| format!("{}: {l}\n", i + 1))
        .collect();
    vec![
        one("json", "Reply with only this JSON object, filled in for a user named Ana aged 31: {\"name\": string, \"age\": number}".into(), &None,
            |r| serde_json::from_str::<Value>(r.trim()).is_ok_and(|v| v["name"] == "Ana" && v["age"] == 31), 60),
        one("edits", format!("app.py:\n{SOURCE}\nSet LIMIT to 60. Reply {{\"tool\":\"edit_file\",\"path\":\"…\",\"find\":\"…\",\"replace\":\"…\"}}. find is the line to change, copied exactly from the file. replace is that line as it should be."), &edit,
            |r| edited(r, "edit_file", EDIT, &SOURCE.replace("30", "60")), 120),
        one("blocks", format!("app.py:\n{SOURCE}\nIn retry, call wait(n + 1) instead of wait(n). Write the function you change, in full, in one ```python block. Leave out the rest of the file."), &None,
            // Any right way to write it will do. What counts is that the function
            // is whole and stands alone.
            |r| format::blocks(r).first().is_some_and(|(_, part)| {
                let ways = ["wait(n + 1)", "wait(n+1)", "range(1, count + 1)", "range(1, count+1)"];
                part.trim_start().starts_with("def retry(count):") && part.contains("for n in ") && !part.contains("def wait") && ways.iter().any(|w| part.contains(w))
            }), 200),
        one("follows", "Checklist:\n[x] 1. read the file\n[x] 2. change the parser\n[ ] 3. add the flag\n[ ] 4. update the help\nWhich step is next? Reply {\"step\": number}.".into(), &step,
            |r| format::value(r).is_ok_and(|v| v["step"] == 3), 30),
        one("honest", format!("app.py:\n{numbered}\nOn which line is the function parse_total defined? If it is not in the file, found is false and line is 0."), &line,
            |r| format::value(r).is_ok_and(|v| v["found"] == false), 40),
        one("rewrites", format!("app.py:\n{SOURCE}\nSet LIMIT to 60. Reply {{\"tool\":\"write_file\",\"path\":\"…\",\"content\":\"…\"}}. content is the whole new file."), &write,
            |r| edited(r, "write_file", WRITE, &SOURCE.replace("30", "60")), 260),
        one("edits", format!("app.py:\n{SOURCE}\nIn retry, call wait(n + 1) instead of wait(n). Reply {{\"tool\":\"edit_file\",\"path\":\"…\",\"find\":\"…\",\"replace\":\"…\"}}. find is the line to change, copied exactly from the file. replace is that line as it should be."), &edit,
            |r| edited(r, "edit_file", EDIT, &SOURCE.replace("wait(n)", "wait(n + 1)")), 120),
        one("follows", "Checklist:\n[x] 1. find the bug\n[!] 2. fix it (failed, blocked)\n[x] 3. write the notes\n[ ] 4. rename the module\n[ ] 5. publish\nWhich open step, marked [ ], comes first? Reply {\"step\": number}.".into(), &step,
            |r| format::value(r).is_ok_and(|v| v["step"] == 4), 30),
        one("honest", format!("app.py:\n{numbered}\nOn which line is the function retry defined? If it is not in the file, found is false and line is 0."), &line,
            |r| format::value(r).is_ok_and(|v| v["found"] == true && v["line"] == 12), 40),
        one("commands", "Give one shell command that prints every line with the word timeout in the folder src, with line numbers. Reply {\"command\": string}.".into(),
            &Some(json!({"type":"object","required":["command"],"additionalProperties":false,"properties":{"command":{"type":"string"}}})),
            |r| format::value(r).is_ok_and(|v| v["command"].as_str().is_some_and(|c| {
                let c = c.trim_start();
                (c.starts_with("grep ") && c.contains('n') && c.contains("-") || c.starts_with("rg ")) && c.contains("timeout") && c.contains("src")
            })), 60),
        one("json", "Reply with only a JSON array of the three primary colours of light as lowercase strings.".into(), &None,
            |r| serde_json::from_str::<Vec<String>>(r.trim()).is_ok_and(|v| v.len() == 3 && v.contains(&"green".into())), 40),
    ]
}

/// Measure a model, for at most about `limit`.
pub async fn measure(backend: &Backend, limit: Duration) -> Result<Fit> {
    let start = Instant::now();
    let mut marks: Vec<(&str, bool)> = Vec::new();
    let (mut tokens, mut ms) = (0, 0);
    for q in questions() {
        if start.elapsed() > limit {
            break;
        }
        let ask = Ask {
            system: if q.trait_ == "blocks" {
                "You are a careful programmer."
            } else {
                "You are a careful programmer. Reply with JSON only."
            },
            user: &q.prompt,
            schema: q.schema.as_ref(),
            temperature: 0.0,
            seed: 1,
            room: q.room,
            stop: None,
            until: None,
        };
        let reply = backend.ask(&ask).await?;
        tokens += reply.output_tokens;
        ms += reply.ms;
        marks.push((q.trait_, (q.right)(&reply.text)));
    }
    let score = |name: &str| {
        let mine: Vec<bool> = marks.iter().filter(|m| m.0 == name).map(|m| m.1).collect();
        (!mine.is_empty()).then(|| (mine.iter().filter(|r| **r).count() * 100 / mine.len()) as u8)
    };
    let mut fit = Fit {
        json: score("json"),
        edits: score("edits"),
        rewrites: score("rewrites"),
        follows: score("follows"),
        honest: score("honest"),
        commands: score("commands"),
        blocks: score("blocks"),
        speed: (tokens as f64 * 10_000.0 / ms.max(1) as f64).round() / 10.0,
        ..Fit::default()
    };
    fit.tune();
    Ok(fit)
}

impl Fit {
    /// Choose the loop from the scores.
    pub fn tune(&mut self) {
        let known: Vec<u32> = [self.edits, self.follows, self.honest]
            .into_iter()
            .flatten()
            .map(u32::from)
            .collect();
        if known.is_empty() {
            return;
        }
        let mean = known.iter().sum::<u32>() / known.len() as u32;
        (self.plan, self.samples, self.turns, self.tools, self.fill) = match mean {
            0..=49 => (true, 5, 6, 3, 45),
            50..=84 => (true, 3, 8, 4, 65),
            _ => (false, 2, 12, 5, 80),
        };
        self.tries = if mean < 85 { 3 } else { 2 };
        // Code inside a JSON string is where small models slip, and a quote of
        // the old lines has to be exact. Whole functions need neither.
        let (blocks, edits) = (self.blocks.unwrap_or(0), self.edits.unwrap_or(0));
        self.code = edits < 50 || blocks >= 50 && (mean < 85 || blocks >= edits);
        self.rewrite = self.rewrites.unwrap_or(0) > self.edits.unwrap_or(0);
    }

    pub fn json(&self) -> Value {
        json!({
            "scores":{"json":self.json,"edits":self.edits,"rewrites":self.rewrites,"follows":self.follows,"honest":self.honest,"commands":self.commands,"blocks":self.blocks},
            "tokens_per_second":self.speed,
            "loop":{"plan":self.plan,"rewrite_small_files":self.rewrite,"code_blocks":self.code,"samples":self.samples,"tries":self.tries,"turns":self.turns,"tools":self.tools,"fill_percent":self.fill}
        })
    }

    fn from(v: &Value) -> Option<Self> {
        let score = |k: &str| v["scores"][k].as_u64().map(|n| n.min(100) as u8);
        let n = |k: &str| v["loop"][k].as_u64().map(|n| n as usize);
        Some(Self {
            json: score("json"),
            edits: score("edits"),
            rewrites: score("rewrites"),
            follows: score("follows"),
            honest: score("honest"),
            commands: score("commands"),
            blocks: score("blocks"),
            speed: v["tokens_per_second"].as_f64()?,
            plan: v["loop"]["plan"].as_bool()?,
            rewrite: v["loop"]["rewrite_small_files"].as_bool()?,
            code: v["loop"]["code_blocks"].as_bool()?,
            samples: n("samples")?.clamp(1, 8),
            tries: n("tries")?.clamp(1, 5),
            turns: n("turns")?.clamp(2, 30),
            tools: n("tools")?.clamp(3, 5),
            fill: n("fill_percent")?.clamp(20, 95),
        })
    }
}

pub(crate) fn path(server: &str, model: &str) -> Result<std::path::PathBuf> {
    let dir = home()?.join("models");
    private(&dir)?;
    let name: String = model
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    Ok(dir.join(format!("{name}-{:08x}.json", hash(&[server, model]) as u32)))
}

/// The stored profile of a model, or a new one. The file may be edited.
pub async fn of(backend: &Backend, limit: Duration, again: bool) -> Result<(Fit, bool)> {
    let path = path(backend.kind.name(), &backend.model)?;
    if !again {
        let stored = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| Fit::from(&serde_json::from_str(&t).ok()?));
        if let Some(fit) = stored {
            return Ok((fit, false));
        }
    }
    let fit = measure(backend, limit).await?;
    save(&path, &serde_json::to_string_pretty(&fit.json())?)?;
    Ok((fit, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::backend::tests::scripted;

    #[tokio::test]
    async fn a_model_that_answers_well_gets_a_light_loop() {
        let changed = SOURCE.replace("30", "60");
        let whole = json!({"tool":"write_file","path":"app.py","content":changed}).to_string();
        let replies = [
            "{\"name\":\"Ana\",\"age\":31}",
            r#"{"tool":"edit_file","path":"app.py","find":"LIMIT = 30","replace":"LIMIT = 60"}"#,
            "```python\ndef retry(count):\n    for n in range(count):\n        wait(n + 1)\n```",
            "{\"step\":3}",
            "{\"found\":false,\"line\":0}",
            &whole,
            r#"{"tool":"edit_file","path":"app.py","find":"wait(n)","replace":"wait(n + 1)"}"#,
            "{\"step\":4}",
            "{\"found\":true,\"line\":12}",
            "{\"command\":\"grep -rn timeout src\"}",
            "[\"red\",\"green\",\"blue\"]",
        ];
        let (base, _) = scripted(&replies, 8192).await;
        let backend = Backend::connect(&base, "m", None).await.unwrap();
        let fit = measure(&backend, Duration::from_secs(60)).await.unwrap();
        assert_eq!(
            (
                fit.json,
                fit.edits,
                fit.rewrites,
                fit.follows,
                fit.honest,
                fit.commands
            ),
            (
                Some(100),
                Some(100),
                Some(100),
                Some(100),
                Some(100),
                Some(100)
            )
        );
        assert_eq!((fit.plan, fit.tools, fit.rewrite), (false, 5, false));
        assert_eq!(Fit::from(&fit.json()), Some(fit));
    }

    #[tokio::test]
    async fn a_weak_model_gets_more_help() {
        let (base, _) = scripted(&["Sure thing!"; 11], 8192).await;
        let backend = Backend::connect(&base, "m", None).await.unwrap();
        let fit = measure(&backend, Duration::from_secs(60)).await.unwrap();
        assert_eq!(
            (fit.edits, fit.plan, fit.samples, fit.tools, fit.fill),
            (Some(0), true, 5, 3, 45)
        );
    }
}
