//! What outlasts a run. Rules come from the project, in the size a model can
//! follow and only those for the files at hand. Lessons, fixes that worked,
//! slips in tool calls and training pairs are written by the harness.
use super::{atlas::words, format::Call, hash, home, private, save, Result};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub struct Memory {
    pub dir: PathBuf,
}

/// How much of the rules a model gets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tier {
    Nano,
    Mini,
    Full,
}

impl Tier {
    pub fn of(window: usize) -> Self {
        match window {
            0..=8192 => Self::Nano,
            8193..=32_768 => Self::Mini,
            _ => Self::Full,
        }
    }
    /// Characters.
    fn room(self) -> usize {
        match self {
            Self::Nano => 700,
            Self::Mini => 2400,
            Self::Full => 16_000,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Nano => "nano",
            Self::Mini => "mini",
            Self::Full => "full",
        }
    }
}

const TOPICS: &[(&str, &[&str])] = &[
    ("python", &["py", "pyi"]),
    ("rust", &["rs", "toml"]),
    ("javascript", &["js", "jsx", "mjs", "cjs"]),
    ("typescript", &["ts", "tsx"]),
    (
        "frontend",
        &["css", "scss", "html", "tsx", "jsx", "vue", "svelte"],
    ),
    ("golang", &["go"]),
    ("java", &["java", "kt"]),
    ("docs", &["md", "rst", "txt"]),
    ("documentation", &["md", "rst", "txt"]),
    ("sql", &["sql"]),
    ("shell", &["sh", "bash", "ps1"]),
];

/// Whether a section of rules is about files like these. A heading that
/// names no kind of file is for all of them.
fn applies(heading: &str, files: &[String]) -> bool {
    let lower = heading.to_lowercase();
    let ends: Vec<&str> = files
        .iter()
        .filter_map(|f| f.rsplit_once('.').map(|p| p.1))
        .collect();
    let mut named = false;
    for word in
        lower.split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '*' | '/' | '_' | '-')))
    {
        if let Some(end) = word.strip_prefix("*.").or(word.strip_prefix('.')) {
            named = true;
            if ends.contains(&end) {
                return true;
            }
        } else if word.contains('/') && word.len() > 1 {
            named = true;
            if files
                .iter()
                .any(|f| f.starts_with(word.trim_end_matches(['*', '/'])))
            {
                return true;
            }
        } else if let Some((_, kinds)) = TOPICS.iter().find(|t| t.0 == word) {
            named = true;
            if kinds.iter().any(|k| ends.contains(k)) {
                return true;
            }
        }
    }
    !named
}

fn sections(text: &str) -> Vec<(String, String)> {
    let mut out = vec![(String::new(), String::new())];
    let mut fenced = false;
    for line in text.lines() {
        fenced ^= line.trim_start().starts_with("```");
        if line.starts_with('#') && !fenced {
            out.push((line.trim_start_matches('#').trim().into(), String::new()));
        } else if let Some(last) = out.last_mut() {
            last.1 += line;
            last.1.push('\n');
        }
    }
    out.retain(|(_, body)| !body.trim().is_empty());
    out
}

impl Memory {
    pub fn open(project: &Path) -> Result<Self> {
        Self::at(&home()?, project)
    }

    pub fn at(home: &Path, project: &Path) -> Result<Self> {
        let path = project.canonicalize()?.to_string_lossy().into_owned();
        let name = path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("project")
            .to_owned();
        let dir = home
            .join("projects")
            .join(format!("{name}-{:08x}", hash(&[&path]) as u32));
        private(&dir)?;
        Ok(Self { dir })
    }

    /// The project's own rules for these files, cut to the tier. A file such
    /// as `AGENTS.nano.md` is used as it is.
    pub fn rules(&self, tree: &Path, files: &[String], tier: Tier) -> String {
        for name in ["AGENTS", "CLAUDE"] {
            if let Ok(text) = fs::read_to_string(tree.join(format!("{name}.{}.md", tier.name()))) {
                return super::trim::clip(&text, tier.room()).text;
            }
            let Ok(text) = fs::read_to_string(tree.join(format!("{name}.md"))) else {
                continue;
            };
            let fitting: Vec<(String, String)> = sections(&text)
                .into_iter()
                .filter(|(h, _)| applies(h, files))
                .collect();
            let mut out = String::new();
            let mut add = |line: &str| {
                if out.len() + line.len() < tier.room() && !line.trim().is_empty() {
                    out += line.trim_end();
                    out.push('\n');
                }
            };
            for (heading, body) in &fitting {
                if tier == Tier::Full {
                    add(&format!("## {heading}"));
                    body.lines().for_each(&mut add);
                } else {
                    // Small models follow short orders, not explanations.
                    body.lines()
                        .filter(|l| l.trim_start().starts_with(['-', '*']))
                        .filter(|l| tier == Tier::Mini || l.len() < 160)
                        .for_each(&mut add);
                }
            }
            return out;
        }
        String::new()
    }

    fn lessons_file(&self) -> PathBuf {
        self.dir.join("LESSONS.md")
    }

    pub fn lessons(&self) -> Vec<String> {
        fs::read_to_string(self.lessons_file())
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.strip_prefix("- "))
            .map(String::from)
            .collect()
    }

    fn put_lessons(&self, list: &[String]) -> Result<()> {
        save(
            &self.lessons_file(),
            &list.iter().map(|l| format!("- {l}\n")).collect::<String>(),
        )
    }

    /// Keep one line. Returns whether it was new.
    pub fn learn(&self, text: &str) -> Result<bool> {
        let line: String = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(300)
            .collect();
        let mut list = self.lessons();
        if line.is_empty() || list.contains(&line) {
            return Ok(false);
        }
        list.push(line);
        let extra = list.len().saturating_sub(200);
        self.put_lessons(&list[extra..])?;
        Ok(true)
    }

    pub fn forget(&self, number: usize) -> Result<String> {
        let mut list = self.lessons();
        if number == 0 || number > list.len() {
            return Err("There is no lesson with that number.".into());
        }
        let gone = list.remove(number - 1);
        self.put_lessons(&list)?;
        Ok(gone)
    }

    /// The lessons that share the most with the work at hand. The project may
    /// bring its own in LESSONS.md.
    pub fn relevant(&self, tree: &Path, about: &str, most: usize) -> Vec<String> {
        let mut all = self.lessons();
        let own = fs::read_to_string(tree.join("LESSONS.md")).unwrap_or_default();
        all.extend(
            own.lines()
                .filter_map(|l| l.trim_start().strip_prefix("- "))
                .map(String::from),
        );
        let about = words(about);
        let mut scored: Vec<(usize, String)> = all
            .into_iter()
            .map(|l| (words(&l).intersection(&about).count(), l))
            .filter(|(n, _)| *n > 0)
            .collect();
        scored.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        scored.into_iter().take(most).map(|(_, l)| l).collect()
    }

    fn append(&self, file: &str, value: &Value) -> Result<()> {
        let mut out = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(file))?;
        writeln!(out, "{value}")?;
        Ok(())
    }

    fn list(&self, file: &str) -> Vec<Value> {
        fs::read_to_string(self.dir.join(file))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    /// Keep the edits that solved a failure, to try them first next time.
    pub fn keep_recipe(&self, goal: &str, signature: &str, calls: &[Call]) -> Result<()> {
        let calls: Vec<Value> = calls
            .iter()
            .map(|c| json!({"tool":c.tool,"args":c.args}))
            .collect();
        let recipe = json!({"goal":goal,"signature":signature,"calls":calls});
        if calls.is_empty() || self.list("recipes.jsonl").contains(&recipe) {
            return Ok(());
        }
        self.append("recipes.jsonl", &recipe)
    }

    /// Fixes for the same failure or nearly the same goal, newest first.
    pub fn recipes(&self, goal: &str, signature: &str) -> Vec<(String, Vec<Call>)> {
        let wanted = words(goal);
        self.list("recipes.jsonl")
            .into_iter()
            .rev()
            .filter(|r| {
                let other = words(r["goal"].as_str().unwrap_or(""));
                let shared = wanted.intersection(&other).count();
                let close = shared >= 3 && shared * 10 >= wanted.union(&other).count() * 6;
                close || !signature.is_empty() && r["signature"] == signature
            })
            .take(3)
            .map(|r| {
                let calls = r["calls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| {
                        Some(Call {
                            tool: c["tool"].as_str()?.into(),
                            args: c["args"].as_object()?.clone(),
                        })
                    })
                    .collect();
                (r["goal"].as_str().unwrap_or("").to_owned(), calls)
            })
            .collect()
    }

    /// Count a slip in a tool call. The third time it becomes a note beside
    /// that tool.
    pub fn slip(&self, model: &str, tool: &str, note: &str) -> Result<()> {
        let path = self.dir.join("slips.json");
        let mut all: Value = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| json!({}));
        let count = &mut all[model][tool][note];
        *count = json!(count.as_u64().unwrap_or(0) + 1);
        save(&path, &serde_json::to_string_pretty(&all)?)
    }

    pub fn tool_notes(&self, model: &str, tool: &str) -> String {
        let all: Value = fs::read_to_string(self.dir.join("slips.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut notes: Vec<(u64, &String)> = all[model][tool]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(note, n)| Some((n.as_u64()?, note)))
            .filter(|(n, _)| *n >= 3)
            .collect();
        notes.sort_by(|a, b| b.cmp(a));
        notes
            .into_iter()
            .take(2)
            .map(|(_, note)| format!(" {note}"))
            .collect()
    }

    /// A losing and a proven reply to one prompt, for later fine-tuning.
    pub fn pair(
        &self,
        system: &str,
        user: &str,
        chosen: &str,
        rejected: &str,
        model: &str,
    ) -> Result<()> {
        if chosen == rejected {
            return Ok(());
        }
        self.append(
            "pairs.jsonl",
            &json!({
                "prompt":[{"role":"system","content":system},{"role":"user","content":user}],
                "chosen":[{"role":"assistant","content":chosen}],
                "rejected":[{"role":"assistant","content":rejected}],
                "model":model
            }),
        )
    }

    pub fn pairs(&self) -> PathBuf {
        self.dir.join("pairs.jsonl")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::space::tests::Scratch;

    fn memory(s: &Scratch) -> Memory {
        Memory::at(&s.0.join("home"), &s.project()).unwrap()
    }

    #[test]
    fn a_small_model_gets_short_rules_for_its_files() {
        let s = Scratch::new();
        s.file("AGENTS.md", "Intro prose.\n\n# General\nWhy we do it.\n- Keep functions short\n## Python\n- Use pathlib\n## Rust files\n- No unwrap\n## web/\n- Use rem\n");
        let (m, tree) = (memory(&s), s.project());
        let py = m.rules(&tree, &["a.py".into()], Tier::Nano);
        assert_eq!(py, "- Keep functions short\n- Use pathlib\n");
        assert_eq!(
            m.rules(&tree, &["web/x.rs".into()], Tier::Mini),
            "- Keep functions short\n- No unwrap\n- Use rem\n"
        );
        assert!(m
            .rules(&tree, &["a.py".into()], Tier::Full)
            .contains("Why we do it."));
        s.file("AGENTS.nano.md", "- Only this\n");
        assert_eq!(m.rules(&tree, &["a.py".into()], Tier::Nano), "- Only this");
        assert_eq!(
            (Tier::of(4096), Tier::of(16_384), Tier::of(131_072)),
            (Tier::Nano, Tier::Mini, Tier::Full)
        );
    }

    #[test]
    fn lessons_return_when_they_fit() {
        let s = Scratch::new();
        let m = memory(&s);
        assert!(m.learn("Run pytest through venv/bin/pytest").unwrap());
        assert!(!m.learn("Run  pytest through venv/bin/pytest").unwrap());
        m.learn("Dates in the ledger are UTC").unwrap();
        assert_eq!(
            m.relevant(&s.project(), "the ledger dates are off", 3),
            ["Dates in the ledger are UTC"]
        );
        assert!(m.relevant(&s.project(), "paint the shed", 3).is_empty());
        assert!(m.forget(1).unwrap().contains("pytest"));
        assert!(m.forget(9).is_err());
    }

    #[test]
    fn slips_recipes_and_pairs_add_up() {
        let s = Scratch::new();
        let m = memory(&s);
        for _ in 0..2 {
            m.slip("q", "read_file", "The field is path, not file.")
                .unwrap();
        }
        assert_eq!(m.tool_notes("q", "read_file"), "");
        m.slip("q", "read_file", "The field is path, not file.")
            .unwrap();
        assert_eq!(
            m.tool_notes("q", "read_file"),
            " The field is path, not file."
        );
        assert_eq!(m.tool_notes("other", "read_file"), "");
        let call = Call {
            tool: "edit_file".into(),
            args: json!({"path":"a"}).as_object().unwrap().clone(),
        };
        m.keep_recipe(
            "repair the ledger date rounding",
            "keyerror: #",
            std::slice::from_ref(&call),
        )
        .unwrap();
        m.keep_recipe(
            "repair the ledger date rounding",
            "keyerror: #",
            std::slice::from_ref(&call),
        )
        .unwrap();
        assert_eq!(m.recipes("something else", "keyerror: #").len(), 1);
        assert_eq!(m.recipes("repair ledger date rounding", "")[0].1, [call]);
        assert!(m.recipes("something else", "").is_empty());
        m.pair("s", "u", "good", "bad", "q").unwrap();
        m.pair("s", "u", "same", "same", "q").unwrap();
        assert_eq!(fs::read_to_string(m.pairs()).unwrap().lines().count(), 1);
    }
}
