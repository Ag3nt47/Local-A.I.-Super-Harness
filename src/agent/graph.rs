//! The plan lives in a file, not in the conversation. A step waits for the
//! steps it needs, and its state changes only by what the checks report.
use super::{format, save, Result};
use serde_json::{json, Value};
use std::path::Path;

pub const MOST: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Todo,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub id: usize,
    pub goal: String,
    pub files: Vec<String>,
    /// A check of its own, besides those of the whole run.
    pub check: Option<String>,
    pub needs: Vec<usize>,
    pub state: State,
    pub tries: usize,
    /// Tests that prove it, by their name in the output of the checks.
    pub tests: Vec<String>,
}

impl Step {
    /// Whether the test with this name in the output is one of the step.
    pub fn proves(&self, id: &str) -> bool {
        self.tests.iter().any(|t| {
            id.strip_prefix(t.as_str()).is_some_and(|rest| {
                rest.is_empty() || rest.starts_with('.') || rest.starts_with("::")
            })
        })
    }
}

#[derive(Clone, Debug)]
pub struct Graph {
    pub goal: String,
    pub steps: Vec<Step>,
}

pub fn schema(most: usize) -> Value {
    json!({
        "type":"object","required":["steps"],"additionalProperties":false,
        "properties":{"steps":{"type":"array","minItems":1,"maxItems":most,"items":{
            "type":"object","required":["goal","files","needs"],"additionalProperties":false,
            "properties":{
                "goal":{"type":"string"},
                "files":{"type":"array","maxItems":4,"items":{"type":"string"}},
                "needs":{"type":"array","maxItems":6,"items":{"type":"integer"}}
            }}}}
    })
}

impl Graph {
    pub fn single(goal: &str) -> Self {
        let step = Step {
            id: 1,
            goal: goal.into(),
            files: Vec::new(),
            check: None,
            needs: Vec::new(),
            state: State::Todo,
            tries: 0,
            tests: Vec::new(),
        };
        Self {
            goal: goal.into(),
            steps: vec![step],
        }
    }

    /// A goal that is already a list needs no model to split it.
    pub fn listed(goal: &str) -> Option<Self> {
        let item = |line: &str| -> Option<String> {
            let line = line.trim_start();
            let rest = line.strip_prefix(['-', '*', '•']).or_else(|| {
                let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
                (rest.len() < line.len())
                    .then(|| rest.strip_prefix(['.', ')']))
                    .flatten()
            })?;
            let rest = rest.strip_prefix([' ', '\t'])?.trim();
            (!rest.is_empty()).then(|| rest.to_owned())
        };
        let intro: Vec<&str> = goal
            .lines()
            .take_while(|l| item(l).is_none())
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        let items: Vec<String> = goal.lines().filter_map(item).collect();
        let rest = goal
            .lines()
            .skip_while(|l| item(l).is_none())
            .filter(|l| !l.trim().is_empty() && item(l).is_none())
            .count();
        if !(2..=MOST).contains(&items.len()) || rest > 0 {
            return None;
        }
        let steps = items.into_iter().enumerate().map(|(i, text)| Step {
            id: i + 1,
            goal: if intro.is_empty() {
                text
            } else {
                format!("{text}\n({})", intro.join(" "))
            },
            files: Vec::new(),
            check: None,
            // The order is enough. An item that fails does not hold up the rest.
            needs: Vec::new(),
            state: State::Todo,
            tries: 0,
            tests: Vec::new(),
        });
        Some(Self {
            goal: goal.into(),
            steps: steps.collect(),
        })
    }

    /// Read a plan from a person, a model or an earlier run.
    pub fn read(goal: &str, plan: &Value) -> std::result::Result<Self, String> {
        let list = plan["steps"]
            .as_array()
            .or(plan.as_array())
            .ok_or("The plan needs a list called steps.")?;
        if list.is_empty() || list.len() > MOST {
            return Err(format!("A plan has 1 to {MOST} steps."));
        }
        let mut steps = Vec::new();
        for (i, item) in list.iter().enumerate() {
            let text = item["goal"].as_str().or(item.as_str()).unwrap_or("").trim();
            if text.is_empty() {
                return Err(format!("Step {} has no goal.", i + 1));
            }
            let id = item["id"].as_u64().map_or(i + 1, |n| n as usize);
            steps.push(Step {
                id,
                goal: text.into(),
                files: item["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|f| super::space::inside(f.as_str()?))
                    .collect(),
                check: item["check"].as_str().map(String::from),
                needs: item["needs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|n| n.as_u64().map(|n| n as usize))
                    .filter(|n| *n != id)
                    .collect(),
                state: match item["state"].as_str() {
                    Some("done") => State::Done,
                    Some("failed") => State::Failed,
                    _ => State::Todo,
                },
                tries: item["tries"].as_u64().unwrap_or(0) as usize,
                tests: item["tests"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|t| t.as_str().map(String::from))
                    .collect(),
            });
        }
        // Counting from 0 is a habit, not a mistake.
        if steps.iter().all(|s: &Step| s.id > 0) && steps.iter().any(|s| s.needs.contains(&0)) {
            steps
                .iter_mut()
                .for_each(|s| s.needs.iter_mut().for_each(|n| *n += 1));
            steps
                .iter_mut()
                .for_each(|s| s.needs.retain(|n| *n != s.id));
        }
        let graph = Self {
            goal: goal.into(),
            steps,
        };
        graph.validate()?;
        Ok(graph)
    }

    fn validate(&self) -> std::result::Result<(), String> {
        let mut settled: Vec<usize> = Vec::new();
        for step in &self.steps {
            if self.steps.iter().filter(|s| s.id == step.id).count() > 1 {
                return Err(format!("Two steps are numbered {}.", step.id));
            }
            if let Some(gone) = step
                .needs
                .iter()
                .find(|n| !self.steps.iter().any(|s| s.id == **n))
            {
                return Err(format!(
                    "Step {} needs step {gone}, which does not exist.",
                    step.id
                ));
            }
        }
        while settled.len() < self.steps.len() {
            let next = self
                .steps
                .iter()
                .find(|s| !settled.contains(&s.id) && s.needs.iter().all(|n| settled.contains(n)));
            settled.push(next.ok_or("The steps wait for each other in a circle.")?.id);
        }
        Ok(())
    }

    /// Whether every step is about one and the same file, so that splitting
    /// the work gains nothing.
    pub fn one_file(&self) -> bool {
        let files: std::collections::HashSet<&String> =
            self.steps.iter().flat_map(|s| &s.files).collect();
        files.len() <= 1
    }

    /// The open steps whose needs are met, in the order of the plan.
    pub fn ready(&self) -> impl Iterator<Item = usize> + '_ {
        let done = |id: &usize| {
            self.steps
                .iter()
                .any(|s| s.id == *id && s.state == State::Done)
        };
        let open = move |s: &Step| s.state == State::Todo && s.needs.iter().all(done);
        (0..self.steps.len()).filter(move |at| open(&self.steps[*at]))
    }

    pub fn finished(&self) -> bool {
        self.steps.iter().all(|s| s.state == State::Done)
    }

    /// The checklist the model sees on every turn.
    pub fn brief(&self, now: usize) -> String {
        if self.steps.len() == 1 {
            return String::new();
        }
        let mut out = String::from("Checklist (kept by the harness):\n");
        for (i, step) in self.steps.iter().enumerate() {
            let mark = match step.state {
                _ if i == now => ">",
                State::Done => "x",
                State::Failed => "!",
                State::Todo => " ",
            };
            let line: String = step
                .goal
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(100)
                .collect();
            out += &format!("[{mark}] {}. {line}\n", step.id);
        }
        out
    }

    pub fn json(&self) -> Value {
        let steps: Vec<Value> = self.steps.iter().map(|s| {
            let state = match s.state { State::Todo => "todo", State::Done => "done", State::Failed => "failed" };
            json!({"id":s.id,"goal":s.goal,"files":s.files,"check":s.check,"needs":s.needs,"state":state,"tries":s.tries,"tests":s.tests})
        }).collect();
        json!({"goal":self.goal,"steps":steps})
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        save(path, &serde_json::to_string_pretty(&self.json())?)
    }

    pub fn load(path: &Path, goal: Option<&str>) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        // People write plans as JSON or as a list.
        let Ok(plan) = format::value(&text) else {
            return Self::listed(&text).ok_or_else(|| "The plan must be JSON or a list.".into());
        };
        if let Some(list) = Self::listed(&text) {
            return Ok(Self {
                goal: goal.unwrap_or(&list.goal).into(),
                ..list
            });
        }
        Ok(Self::read(
            goal.or(plan["goal"].as_str()).unwrap_or("Follow the plan"),
            &plan,
        )?)
    }
}

/// How sound a proposed plan looks without asking anyone. Lower is better.
pub fn flaws(graph: &Graph, known: &[String]) -> usize {
    let vague = [
        "test",
        "verify",
        "review",
        "deploy",
        "commit",
        "document",
        "understand",
        "analyze",
        "analyse",
        "ensure",
        "run",
    ];
    graph
        .steps
        .iter()
        .map(|s| {
            let first = s
                .goal
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_lowercase();
            let missing = s.files.iter().filter(|f| !known.contains(f)).count();
            1 + usize::from(vague.contains(&first.as_str())) * 3
                + missing
                + usize::from(s.files.is_empty())
                + usize::from(graph.steps.iter().any(|o| o.id != s.id && o.goal == s.goal)) * 4
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_wait_for_what_they_need() {
        let mut g = Graph::read("g", &json!({"steps":[{"goal":"b","files":["./src/b.rs","../x"],"needs":[2]},{"goal":"a","needs":[]},{"goal":"c","needs":[1]}]})).unwrap();
        assert_eq!(g.steps[0].files, ["src/b.rs"]);
        assert_eq!(g.ready().next(), Some(1));
        g.steps[1].state = State::Done;
        assert_eq!(g.ready().next(), Some(0));
        g.steps[0].state = State::Failed;
        assert_eq!(
            g.ready().next(),
            None,
            "a step after a failure does not start"
        );
        assert!(!g.finished());
        assert!(g.brief(2).contains("[!] 1. b\n[x] 2. a\n[>] 3. c"));
        let again = Graph::read("g", &g.json()).unwrap();
        assert_eq!(
            (again.steps[0].state, again.steps[1].state),
            (State::Failed, State::Done)
        );
    }

    #[test]
    fn unsound_plans_are_refused() {
        for (plan, why) in [
            (json!({"steps":[]}), "1 to"),
            (
                json!({"steps":[{"goal":"a","needs":[2]},{"goal":"b","needs":[1]}]}),
                "circle",
            ),
            (
                json!({"steps":[{"goal":"a","needs":[9]}]}),
                "does not exist",
            ),
            (json!({"steps":[{"goal":" "}]}), "no goal"),
            (
                json!({"steps":[{"id":1,"goal":"a"},{"id":1,"goal":"b"}]}),
                "numbered 1",
            ),
            (json!({"x":1}), "list called steps"),
        ] {
            assert!(Graph::read("g", &plan).unwrap_err().contains(why), "{plan}");
        }
    }

    #[test]
    fn a_list_is_a_plan_already() {
        let mut g = Graph::listed("In the parser:\n1. accept tabs\n2) reject nulls\n").unwrap();
        assert_eq!(g.steps[1].goal, "reject nulls\n(In the parser:)");
        // In order, but an item that fails does not hold up the next.
        assert_eq!(g.ready().next(), Some(0));
        g.steps[0].state = State::Failed;
        assert_eq!((g.ready().next(), g.finished()), (Some(1), false));
        assert!(Graph::listed("- only one").is_none());
        let zero = Graph::read("g", &json!({"steps":[{"goal":"a","files":["x"],"needs":[]},{"goal":"b","files":["x"],"needs":[0]}]})).unwrap();
        assert_eq!(
            (zero.steps[1].needs.as_slice(), zero.one_file()),
            ([1].as_slice(), true)
        );
        assert!(Graph::listed("- a\n- b\nand more prose").is_none());
        assert!(Graph::listed("Fix the bug in 3. place").is_none());
    }

    #[test]
    fn a_plan_with_real_files_and_actions_wins() {
        let known = ["a.py".to_string()];
        let good =
            Graph::read("g", &json!([{"goal":"Add parse to a.py","files":["a.py"]}])).unwrap();
        let bad = Graph::read(
            "g",
            &json!([{"goal":"Understand the code","files":["zz.py"]},{"goal":"Verify"}]),
        )
        .unwrap();
        assert!(flaws(&good, &known) < flaws(&bad, &known));
    }
}
