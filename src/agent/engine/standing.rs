//! How the checks stand: for the whole run, for one step, and after a change.
use super::Engine;
use crate::agent::{
    graph::Step,
    pattern, probe,
    suite::{self, Tally},
    trim, Result,
};
use serde_json::json;

/// How the checks stand.
#[derive(Clone, Debug, Default)]
pub(super) struct Standing {
    pub(super) ok: bool,
    /// Checks that passed before the one that failed.
    pub(super) passed: usize,
    pub(super) cause: String,
    pub(super) signature: String,
    pub(super) digest: String,
    pub(super) log: String,
    pub(super) clipped: bool,
    /// Failing cases, where the output counts them.
    pub(super) failing: Option<usize>,
    /// What each test says.
    pub(super) tally: Tally,
    /// What the failing test called, and what came back.
    pub(super) calls: Option<probe::Seen>,
}

impl Engine<'_> {
    /// Run the checks of the job, or a step's own.
    pub(super) fn check(&mut self, own: Option<&str>) -> Result<Standing> {
        let list: Vec<String> = own.map_or_else(|| self.job.checks.clone(), |c| vec![c.into()]);
        let mut out = Standing {
            ok: true,
            ..Standing::default()
        };
        for (passed, line) in list.into_iter().enumerate() {
            let ran = self.cage.check(&line, &self.space.tree)?;
            self.record.event("check", json!({
                "command":line,"ok":ran.ok(),"exit":ran.code,"ms":ran.ms,"cause":if ran.ok() { String::new() } else { trim::cause(&ran.output) },"output":trim::clip(&ran.output, 20_000).text
            }));
            if !ran.ok() {
                let clip = trim::clip(&ran.output, 1800);
                out = Standing {
                    ok: false,
                    passed,
                    cause: trim::cause(&ran.output),
                    signature: trim::signature(&trim::cause(&ran.output)),
                    failing: failing(&ran.output),
                    tally: suite::read(&ran.output),
                    clipped: clip.cut > 0,
                    digest: clip.text,
                    log: ran.output,
                    ..Standing::default()
                };
                break;
            }
        }
        self.kit.log = out.log.clone();
        std::fs::write(self.record.dir.join("last-check.log"), &out.log)?;
        Ok(out)
    }

    /// How the checks stand for one step. A step that names its tests is about
    /// those alone, as long as it breaks none that passed.
    pub(super) fn stand(&mut self, step: &Step, before: Option<&Tally>) -> Result<Standing> {
        let mut now = self.check(step.check.as_deref())?;
        if now.ok || step.tests.is_empty() || !now.tally.known {
            return Ok(now);
        }
        let open = now.tally.red.iter().find(|c| own(step, c));
        let broken = before.and_then(|b| now.tally.broken(b).first().copied());
        let Some(case) = open.or(broken) else {
            now.ok = true;
            now.cause.clear();
            return Ok(now);
        };
        let clip = trim::clip(&case.text, 1500);
        let mut cause = trim::cause(&case.text);
        if open.is_none() {
            cause = format!(
                "The change breaks {}, which passed before: {cause}",
                case.name
            );
        }
        now.signature = trim::signature(&cause);
        now.cause = cause;
        now.clipped = false;
        now.digest = clip.text;
        now.log = case.text.clone();
        Ok(now)
    }

    /// The checks after a change. Imports it forgot are added first.
    pub(super) fn supplied(
        &mut self,
        step: &Step,
        before: &Tally,
        path: &str,
    ) -> Result<(Standing, Vec<String>)> {
        let mut added = Vec::new();
        let mut now = self.stand(step, Some(before))?;
        while !now.ok && added.len() < 4 {
            let Some(line) = self.kit.supply(Some(path), &now.log) else {
                break;
            };
            self.record.event("supplied", json!({"import":line}));
            added.push(line);
            now = self.stand(step, Some(before))?;
        }
        Ok((now, added))
    }

    /// What the failing test of a step calls, and what comes back.
    pub(super) fn probe(&self, step: &Step, now: &Standing) -> Option<probe::Seen> {
        if !self.on("probe") {
            return None;
        }
        // Where the step's own tests pass, the log is of one the change broke.
        let red = &now.tally.red;
        let case = red
            .iter()
            .find(|c| own(step, c))
            .or_else(|| red.iter().find(|c| c.text == now.log))
            .or_else(|| red.first().filter(|_| step.tests.is_empty()))?;
        let checks = match &step.check {
            Some(own) => std::slice::from_ref(own),
            None => &self.job.checks[..],
        };
        let seen = probe::calls(self.cage, &self.space.tree, checks, case)?;
        let ran = seen.ran.iter().map(|r| &r.place);
        let ran: Vec<String> = ran.map(|p| format!("{}:{}", p.path, p.name)).collect();
        self.record
            .event("probe", json!({"test":case.id,"calls":seen.text,"ran":ran}));
        Some(seen)
    }
}

/// Whether a failing test is one of a step's own, or part of one.
fn own(step: &Step, case: &suite::Case) -> bool {
    step.tests.iter().any(|t| {
        let rest = case.id.strip_prefix(t.as_str());
        rest.is_some_and(|r| r.is_empty() || r.starts_with('.') || r.starts_with("::"))
    })
}

/// Failing cases as test runners count them.
pub(super) fn failing(output: &str) -> Option<usize> {
    static COUNT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        pattern(r"(?i)\b(\d+) (?:failed|failing|failures?)\b|\bfail(?:ures|ed)?[ :=]+(\d+)\b")
    });
    COUNT
        .captures_iter(output)
        .filter_map(|c| c.get(1).or(c.get(2))?.as_str().parse().ok())
        .max()
}
