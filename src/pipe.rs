//! `lash engine`: the question engine for another program, over its standard
//! input and output. One JSON object per line each way. An app that carries an
//! older engine inside can start a newer release this way and keep its own as
//! the fallback. It reads no files, opens no connection and calls no model.
use lash::harness::{self, Plan};
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

/// Raised when a program written for the older form could misread a reply.
const PROTOCOL: u32 = 1;
/// More than the longest question the engine reads, with room for escapes.
const LINE: u64 = 1 << 20;

fn reply(line: &str) -> Value {
    let Ok(request) = serde_json::from_str::<Value>(line) else {
        return json!({"error": "not JSON"});
    };
    let Some(task) = request["task"].as_str() else {
        return json!({"id": request["id"], "error": "no task"});
    };
    let Plan {
        route,
        answer,
        hint,
        location,
    } = harness::plan(task);
    json!({"id": request["id"], "route": route, "answer": answer, "hint": hint, "location": location})
}

/// Answers until the input ends. A line that is too long ends it as well, since
/// what follows could not be told apart from its rest.
pub fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let hello = json!({"engine": lash::VERSION, "protocol": PROTOCOL});
    writeln!(output, "{hello}")?;
    output.flush()?;
    let mut line = String::new();
    loop {
        line.clear();
        let read = input.by_ref().take(LINE).read_line(&mut line)?;
        if read == 0 || !line.ends_with('\n') {
            return Ok(());
        }
        if !line.trim().is_empty() {
            writeln!(output, "{}", reply(&line))?;
            output.flush()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(input: &str) -> Vec<Value> {
        let mut out = Vec::new();
        serve(input.as_bytes(), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn each_line_gets_one_reply() {
        let out = run("{\"id\":7,\"task\":\"What is 17.5% of 360?\"}\n\nnonsense\n{\"id\":8}\n{\"id\":9,\"task\":\"Debug src/cache.rs:43:11\"}\n");
        assert_eq!(out[0], json!({"engine": lash::VERSION, "protocol": 1}));
        assert_eq!(
            (&out[1]["id"], &out[1]["answer"]),
            (&json!(7), &json!("63"))
        );
        assert_eq!(out[2], json!({"error": "not JSON"}));
        assert_eq!(out[3], json!({"id": 8, "error": "no task"}));
        assert_eq!(
            (&out[4]["answer"], &out[4]["location"]),
            (&Value::Null, &json!([43, 11]))
        );
        assert_eq!(out.len(), 5);
    }

    #[test]
    fn an_endless_line_ends_it() {
        let long = format!(
            "{{\"task\":\"{}\"}}\n{{\"task\":\"2 + 3\"}}\n",
            "a".repeat(LINE as usize)
        );
        assert_eq!(run(&long).len(), 1);
        assert_eq!(run("{\"task\":\"2 + 3\"}").len(), 1, "cut short");
    }
}
