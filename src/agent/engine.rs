//! The loop. It owns the plan, asks for one small reply at a time, tries
//! several where one is not enough, and believes only the checks.
use super::{
    atlas::{Atlas, Page},
    backend::Backend,
    cage::{self, Cage, Secrets},
    egress::Gate,
    graph::{self, Graph, State, Step},
    hash, home,
    memory::Memory,
    pace::Pace,
    private,
    profile::{self, Fit},
    record::Record,
    save,
    search::Search,
    space::Space,
    tools::{self, Kit},
    Result,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod attempt;
mod focus;
mod model;
mod planning;
mod prompt;
mod reading;
mod standing;
mod step;
mod visit;

use standing::Standing;

/// How a step goes on after a change that did not solve it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Retry {
    /// Take the change back and ask anew when the other steps had their turn.
    #[default]
    Fresh,
    /// Show the change and its result, and ask for a correction.
    Repair,
}

/// Parts of the loop that can be switched off, to see what each is worth.
const PARTS: [&str; 7] = [
    "places", "layout", "probe", "gaps", "cards", "stream", "whole",
];

/// What a person asked for.
#[derive(Clone, Debug, Default)]
pub struct Job {
    /// Chosen by a client that wants to follow the run from its start.
    pub id: Option<String>,
    pub project: PathBuf,
    pub goal: String,
    /// Commands that must all exit with 0.
    pub checks: Vec<String>,
    pub plan: Option<PathBuf>,
    pub base: String,
    pub model: String,
    /// Other models by role: planner, reviewer, coder, writer, escalate.
    /// Each is `ROLE=MODEL` or `ROLE=MODEL@BASE`.
    pub roles: Vec<String>,
    pub window: Option<usize>,
    pub only: Vec<String>,
    pub allow_tests: bool,
    pub share: Vec<String>,
    pub allow: Vec<String>,
    pub net: Vec<String>,
    pub sandbox: Option<String>,
    pub samples: Option<usize>,
    pub tries: Option<usize>,
    /// Seconds for one check.
    pub limit: u64,
    /// Seconds for the whole run. What is proven by then is kept.
    pub budget: Option<u64>,
    /// Send work back when the reviewer finds a fault, also when checks pass.
    pub strict: bool,
    pub skip_profile: bool,
    /// Leave no lessons, fixes or pairs behind.
    pub forget: bool,
    pub quiet: bool,
    /// For steps made from tests. All others go on as `Repair` says.
    pub retry: Retry,
    /// Parts to leave out, by the names in `PARTS`.
    pub without: Vec<String>,
    /// A limit that is the same on every machine: a reply costs 100 and its tokens.
    pub units: Option<usize>,
    /// Added to the seed of the first request.
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Every check exits with 0, and did not before.
    Verified,
    /// Finished, but nothing proves it: no checks, or they passed before.
    Unverified,
    /// Some steps hold. The checks do not all pass.
    Partial,
    Failed,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Unverified => "unverified",
            Self::Partial => "partial",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug)]
pub struct Report {
    pub run: String,
    pub dir: PathBuf,
    pub verdict: Verdict,
    pub changed: Vec<String>,
    pub diff: String,
    pub risks: Vec<String>,
    /// What still fails.
    pub left: String,
    pub calls: usize,
}

struct Role {
    backend: Arc<Backend>,
    fit: Fit,
}

pub struct Engine<'a> {
    job: &'a Job,
    record: &'a Record,
    space: &'a Space,
    cage: &'a Cage,
    kit: Kit<'a>,
    memory: &'a Memory,
    roles: HashMap<String, Role>,
    graph: Graph,
    calls: usize,
    /// What the replies have cost so far, in units.
    spent: usize,
    /// The code files. The ones changed last are at the end.
    order: Vec<String>,
    /// Whether all code stands at the front of each prompt, once decided.
    steady: OnceLock<bool>,
    seed: u64,
    learned: Vec<String>,
    deadline: Option<Instant>,
    /// Whether the last change that landed came as a code block.
    landed: Option<bool>,
    /// The share of the time that the current step may use.
    turn_ends: Option<Instant>,
    /// How things stood after the last gain that was kept in this step.
    kept: Option<Standing>,
    /// How fast each model reads and writes, by its name.
    paces: HashMap<String, Pace>,
    /// What the visits to steps made from tests have shown.
    search: Search,
}

/// How often steps that failed are taken up again, the first time included.
const ROUNDS: usize = 3;

/// Commands that check a project, from the files it has.
pub fn detect_checks(project: &Path) -> Vec<String> {
    let has = |f: &str| project.join(f).exists();
    let read = |f: &str| std::fs::read_to_string(project.join(f)).unwrap_or_default();
    if has("Cargo.toml") {
        return vec!["cargo test --offline --quiet".into()];
    }
    if has("go.mod") {
        return vec!["go test ./...".into()];
    }
    let package: Value = serde_json::from_str(&read("package.json")).unwrap_or_default();
    if package["scripts"]["test"]
        .as_str()
        .is_some_and(|t| !t.contains("no test specified"))
    {
        return vec!["npm test --silent".into()];
    }
    let python = |dir: &str| {
        std::fs::read_dir(project.join(dir))
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                e.file_name().to_string_lossy().ends_with(".py")
                    && tools::is_test(&e.file_name().to_string_lossy())
            })
    };
    if python("tests") || python("test") || python(".") {
        return vec!["python3 -m pytest -q".into()];
    }
    if read("Makefile").lines().any(|l| l.starts_with("test:")) {
        return vec!["make test".into()];
    }
    Vec::new()
}

pub fn new_id(goal: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{}-{:04x}",
        now.as_secs(),
        hash(&[goal, &now.as_nanos().to_string()]) as u16
    )
}

/// Run a job from start to end.
pub async fn run(job: &Job) -> Result<Report> {
    if let Some(name) = job.without.iter().find(|w| !PARTS.contains(&w.as_str())) {
        return Err(format!(
            "Unknown part {name}. Use one of these: {}.",
            PARTS.join(", ")
        )
        .into());
    }
    let project = job.project.canonicalize()?;
    let id = job.id.clone().unwrap_or_else(|| new_id(&job.goal));
    let dir = home()?.join("runs").join(&id);
    private(&dir)?;
    let space = Space::open(&project, &dir, &job.share)?;
    let mut secrets = Secrets::gather(&project, &space.withheld);
    let gate = Gate::new(&job.net, &mut secrets)?;
    let checks = if job.checks.is_empty() {
        detect_checks(&project)
    } else {
        job.checks.clone()
    };
    let mut job = job.clone();
    job.project = project.clone();
    job.checks = checks;
    let allow = job
        .allow
        .iter()
        .map(|a| cage::words(a).ok_or("An allowed command has an open quote"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let cage = Cage {
        kind: cage::detect(job.sandbox.as_deref())?,
        allow,
        limit: Duration::from_secs(job.limit.max(1)),
        hide: Some(project.clone()),
        secrets: secrets.clone(),
    };
    let record = Record::open(&dir, secrets, !job.quiet)?;
    save(
        &dir.join("job.json"),
        &serde_json::to_string_pretty(&json!({
            "id":id,"project":project,"goal":job.goal,"checks":job.checks,"model":job.model,"allow_tests":job.allow_tests,"only":job.only
        }))?,
    )?;
    record.event(
        "start",
        json!({"run":id,"goal":job.goal,"checks":job.checks,"withheld":space.withheld}),
    );
    let memory = Memory::open(&project)?;
    let start = Instant::now();
    let result = drive(&job, &record, &space, &cage, &gate, &memory).await;
    let report = match result {
        Ok((verdict, left, calls)) => {
            let diff = space.diff("start")?;
            let changed = space.changed("start")?;
            save(&dir.join("change.patch"), &diff)?;
            Report {
                risks: tools::risks(&diff, &changed),
                run: id,
                dir,
                verdict,
                changed,
                diff,
                left,
                calls,
            }
        }
        Err(why) => {
            record.event("error", json!({"text":why.to_string()}));
            record.event(
                "end",
                json!({"result":"stopped","ms":start.elapsed().as_millis() as u64}),
            );
            return Err(why);
        }
    };
    record.event("end", json!({
        "result":report.verdict.name(),"calls":report.calls,"changed":report.changed,"risks":report.risks,"left":report.left,
        "ms":start.elapsed().as_millis() as u64
    }));
    Ok(report)
}

async fn role(job: &Job, record: &Record, base: &str, model: &str) -> Result<Role> {
    let backend = Backend::connect(base, model, job.window).await?;
    record.event("model", json!({"model":model,"server":backend.kind.name(),"window":backend.window,"known":backend.known}));
    if !backend.known && job.window.is_none() {
        record.event("error", json!({"text":"This server does not tell its context window. Set --window to what it was started with."}));
    }
    let fit = if job.skip_profile {
        Fit::default()
    } else {
        let (fit, new) = profile::of(&backend, Duration::from_secs(45), false).await?;
        if new {
            record.event("profile", fit.json());
        }
        fit
    };
    Ok(Role {
        backend: Arc::new(backend),
        fit,
    })
}

async fn drive(
    job: &Job,
    record: &Record,
    space: &Space,
    cage: &Cage,
    gate: &Gate,
    memory: &Memory,
) -> Result<(Verdict, String, usize)> {
    let mut roles = HashMap::new();
    roles.insert(
        "worker".to_owned(),
        role(job, record, &job.base, &job.model).await?,
    );
    for entry in &job.roles {
        let (name, model) = entry
            .split_once('=')
            .ok_or("A role looks like planner=MODEL or planner=MODEL@http://127.0.0.1:PORT/v1")?;
        if !["planner", "reviewer", "coder", "writer", "escalate"].contains(&name) {
            return Err(format!(
                "Unknown role {name}. Use planner, reviewer, coder, writer or escalate."
            )
            .into());
        }
        let (model, base) = match model.split_once("@http") {
            Some((model, rest)) => (model, format!("http{rest}")),
            None => (model, job.base.clone()),
        };
        roles.insert(name.into(), role(job, record, &base, model).await?);
    }
    let files = space.files()?;
    let mut kit = Kit::new(space, cage, gate, Atlas::scan(&space.tree, &files));
    kit.only = job
        .only
        .iter()
        .filter_map(|p| super::space::inside(p))
        .collect();
    kit.fixed = tools::fixed(&job.checks, &files, job.allow_tests);
    let mut engine = Engine::new(job, record, space, cage, kit, memory, roles);
    let result = engine.work().await;
    result.map(|(verdict, left)| (verdict, left, engine.calls))
}

/// Whether a file holds code that a step may be about.
fn is_code(page: &Page) -> bool {
    !page.symbols.is_empty() && !tools::is_test(&page.path)
}

impl<'a> Engine<'a> {
    /// An engine before its first step.
    fn new(
        job: &'a Job,
        record: &'a Record,
        space: &'a Space,
        cage: &'a Cage,
        kit: Kit<'a>,
        memory: &'a Memory,
        roles: HashMap<String, Role>,
    ) -> Self {
        let code = kit.atlas.pages.iter().filter(|p| is_code(p));
        Self {
            order: code.map(|p| p.path.clone()).collect(),
            steady: OnceLock::new(),
            job,
            record,
            space,
            cage,
            kit,
            memory,
            roles,
            graph: Graph::single(&job.goal),
            calls: 0,
            spent: 0,
            seed: job.seed.wrapping_add(1),
            learned: Vec::new(),
            deadline: job.budget.map(|s| Instant::now() + Duration::from_secs(s)),
            landed: None,
            turn_ends: None,
            kept: None,
            paces: HashMap::new(),
            search: Search::default(),
        }
    }
}

impl Engine<'_> {
    /// Whether a part of the loop is in use. The names are in `PARTS`.
    pub(super) fn on(&self, part: &str) -> bool {
        !self.job.without.iter().any(|w| w == part)
    }

    fn pick(&self, names: &[&str]) -> (String, Arc<Backend>, Fit) {
        let name = names
            .iter()
            .find(|n| self.roles.contains_key(**n))
            .unwrap_or(&"worker");
        let role = &self.roles[*name];
        ((*name).into(), role.backend.clone(), role.fit.clone())
    }

    /// The worker for a step: prose and code may have different models.
    fn worker(&self, step: &Step) -> (String, Arc<Backend>, Fit) {
        let prose = !step.files.is_empty()
            && step
                .files
                .iter()
                .all(|f| [".md", ".txt", ".rst"].iter().any(|e| f.ends_with(e)));
        self.pick(if prose { &["writer"] } else { &["coder"] })
    }

    async fn work(&mut self) -> Result<(Verdict, String)> {
        let before = self.check(None)?;
        let has_checks = !self.job.checks.is_empty();
        self.record.event(
            "baseline",
            json!({"ok":before.ok,"checks":has_checks,"cause":before.cause}),
        );
        self.graph = self.plan(&before).await?;
        self.save_plan()?;
        self.record.event(
            "plan",
            json!({"steps":self.graph.steps.len(),"plan":self.graph.json()}),
        );
        for round in 1..=ROUNDS {
            let mut gained = false;
            while let Some(at) = self.search.next(&self.graph) {
                if self.over() || self.search.over() {
                    break;
                }
                if self.by_visits(&self.graph.steps[at]) {
                    self.visit(at).await?;
                } else {
                    self.step(at, round).await?;
                }
                gained |= self.graph.steps[at].state == State::Done;
                self.save_plan()?;
            }
            // What failed may work now that other parts are in place.
            // Steps that are taken up in visits had other chances.
            let again =
                |s: &Step| s.state == State::Failed && !s.tests.is_empty() && !self.by_visits(s);
            let steps = &self.graph.steps;
            let again: Vec<usize> = (0..steps.len()).filter(|i| again(&steps[*i])).collect();
            let open = again.len();
            if open == 0 || round == ROUNDS || self.late() || !gained && round > 1 {
                break;
            }
            self.record
                .event("round", json!({"round":round + 1,"open":open}));
            for at in again {
                self.graph.steps[at].state = State::Todo;
            }
        }
        self.turn_ends = None;
        // The last word belongs to the whole set of checks, not to a step.
        let mut last = self.check(None)?;
        self.reached(&last)?;
        if has_checks
            && !last.ok
            && !self.search.over()
            && self.graph.finished()
            && self.graph.steps.len() > 1
            && self.graph.steps.len() < graph::MOST
        {
            let id = self.graph.steps.iter().map(|s| s.id).max().unwrap_or(0) + 1;
            let mut step = Graph::single(&format!(
                "Make the checks pass. They fail with: {}",
                last.cause
            ))
            .steps
            .remove(0);
            step.id = id;
            step.needs = self.graph.steps.iter().map(|s| s.id).collect();
            self.graph.steps.push(step);
            self.step(self.graph.steps.len() - 1, 1).await?;
            self.save_plan()?;
            last = self.check(None)?;
        }
        let changed = !self.space.changed("start")?.is_empty();
        let finished = self.graph.finished();
        let own = self.graph.steps.iter().any(|s| s.check.is_some());
        let verdict = match (changed, finished, last.ok) {
            (false, ..) => Verdict::Failed,
            (true, true, true) if has_checks && !before.ok || own => Verdict::Verified,
            (true, true, true) => Verdict::Unverified,
            _ => Verdict::Partial,
        };
        let left = if last.ok {
            self.graph
                .steps
                .iter()
                .filter(|s| s.state != State::Done)
                .map(|s| {
                    format!(
                        "Step {} is open: {}",
                        s.id,
                        s.goal.lines().next().unwrap_or("")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            last.cause
        };
        Ok((verdict, left))
    }

    fn save_plan(&self) -> Result<()> {
        self.graph.save(&self.record.dir.join("plan.json"))
    }
}

// Their checks are shell scripts.
#[cfg(all(test, unix))]
pub(crate) mod tests;

#[cfg(test)]
mod parts {
    use super::{prompt::place_in, standing::failing, *};
    use crate::agent::space::tests::Scratch;

    #[test]
    fn small_helpers() {
        assert_eq!(failing("== 3 failed, 9 passed in 1s =="), Some(3));
        assert_eq!(failing("FAILED (failures=2)"), Some(2));
        assert_eq!(failing("test result: FAILED. 7 passed; 1 failed;"), Some(1));
        assert_eq!(failing("ok"), None);
        assert_eq!(place_in("KeyError\nat src/a.py:31", "src/a.py"), Some(31));
        let s = Scratch::new();
        assert!(detect_checks(&s.project()).is_empty());
        s.file("tests/test_a.py", "");
        assert_eq!(detect_checks(&s.project()), ["python3 -m pytest -q"]);
        s.file("Cargo.toml", "");
        assert_eq!(
            detect_checks(&s.project()),
            ["cargo test --offline --quiet"]
        );
    }
}
