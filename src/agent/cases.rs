//! Runs worth repeating. A case is a goal, its checks and the files as they
//! were. All cases run again before a model, a setting or a prompt is
//! changed for good, and each is compared with its last result.
use super::{
    engine::{self, Job, Verdict},
    memory::Memory,
    private, save, Result,
};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

fn folder(memory: &Memory) -> PathBuf {
    memory.dir.join("cases")
}

/// Keep a run as a case.
pub fn promote(memory: &Memory, run: &Path, name: Option<&str>) -> Result<String> {
    let job: Value = serde_json::from_str(&fs::read_to_string(run.join("job.json"))?)?;
    if job["checks"].as_array().is_none_or(Vec::is_empty) {
        return Err("This run had no checks, so a repeat could not be judged.".into());
    }
    let wanted = name.or(job["goal"].as_str()).unwrap_or("case");
    let name: String = wanted
        .chars()
        .take(48)
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let name = name
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let dir = folder(memory).join(&name);
    if name.is_empty() || dir.exists() {
        return Err(format!(
            "A case named {name:?} cannot be created. Choose another name with --name."
        )
        .into());
    }
    private(&dir)?;
    super::space::Space::reopen(run)?.export("start", &dir.join("tree"))?;
    save(
        &dir.join("case.json"),
        &serde_json::to_string_pretty(&json!({
            "goal":job["goal"],"checks":job["checks"],"allow_tests":job["allow_tests"],"only":job["only"],"from":job["id"]
        }))?,
    )?;
    Ok(name)
}

pub fn list(memory: &Memory) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(folder(memory))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("case.json").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

pub struct Outcome {
    pub name: String,
    pub solved: bool,
    /// The result before this one, by any model.
    pub before: Option<bool>,
    pub calls: usize,
    pub seconds: f64,
}

/// Run every case with the given settings.
pub async fn run(memory: &Memory, settings: &Job) -> Result<Vec<Outcome>> {
    let past = fs::read_to_string(folder(memory).join("results.jsonl")).unwrap_or_default();
    let past: Vec<Value> = past
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let texts = |v: &Value| {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t.as_str().map(String::from))
            .collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    for name in list(memory) {
        let dir = folder(memory).join(&name);
        let case: Value = serde_json::from_str(&fs::read_to_string(dir.join("case.json"))?)?;
        let job = Job {
            project: dir.join("tree"),
            goal: case["goal"].as_str().unwrap_or("").into(),
            checks: texts(&case["checks"]),
            only: texts(&case["only"]),
            allow_tests: case["allow_tests"] == true,
            plan: None,
            // A known answer would prove nothing about the model.
            forget: true,
            ..settings.clone()
        };
        let start = Instant::now();
        let (solved, calls) = match engine::run(&job).await {
            Ok(report) => (report.verdict == Verdict::Verified, report.calls),
            Err(_) => (false, 0),
        };
        let before = past
            .iter()
            .rev()
            .find(|r| r["case"] == name.as_str())
            .and_then(|r| r["solved"].as_bool());
        let seconds = start.elapsed().as_secs_f64();
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder(memory).join("results.jsonl"))?;
        writeln!(
            file,
            "{}",
            json!({"case":name,"model":settings.model,"solved":solved,"calls":calls,"seconds":(seconds * 10.0).round() / 10.0})
        )?;
        out.push(Outcome {
            name,
            solved,
            before,
            calls,
            seconds,
        });
    }
    Ok(out)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::agent::{
        backend::tests::scripted,
        engine::tests::{bench, job},
        space::tests::Scratch,
    };

    #[tokio::test]
    async fn a_fixed_run_becomes_a_test_of_the_next_model() {
        let s = Scratch::new();
        let _lock = bench(&s).await;
        let good =
            r#"{"tool":"edit_file","path":"limits.txt","find":"high = 5","replace":"high = 9"}"#;
        let (base, _) = scripted(&[good, good], 8192).await;
        let j = job(&s, &base);
        let report = engine::run(&j).await.unwrap();
        let memory = Memory::open(&s.project()).unwrap();
        let name = promote(&memory, &report.dir, None).unwrap();
        assert_eq!(name, "set-high-to-9-in-limits-txt");
        assert!(promote(&memory, &report.dir, None).is_err());
        let first = run(&memory, &j).await.unwrap();
        assert_eq!(
            (first[0].solved, first[0].before, first[0].calls),
            (true, None, 1)
        );
        // Another model gets it wrong: a regression.
        let (base, _) = scripted(&[], 8192).await;
        let next = run(&memory, &Job { base, ..j }).await.unwrap();
        assert_eq!((next[0].solved, next[0].before), (false, Some(true)));
    }
}
