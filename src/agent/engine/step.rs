//! One step: known fixes first, then attempts, and what is learned from them.
use super::{
    attempt::{Given, Solved},
    is_code,
    model::Prompt,
    standing::Standing,
    Engine,
};
use crate::agent::{
    graph::{State, Step},
    Result,
};
use serde_json::json;
use std::time::Instant;

impl Engine<'_> {
    pub(super) async fn step(&mut self, at: usize, round: usize) -> Result<()> {
        let step = self.graph.steps[at].clone();
        let open = self
            .graph
            .steps
            .iter()
            .filter(|s| s.state == State::Todo)
            .count();
        // One hard step must not use up the time of all others.
        self.turn_ends = self.deadline.filter(|_| open > 1).map(|d| {
            let now = Instant::now();
            now + d.saturating_duration_since(now) * 2 / (open as u32 + 1)
        });
        self.kept = None;
        self.record
            .event("step", json!({"step":step.id,"goal":step.goal}));
        let mut start = self.space.checkpoint(&format!("before step {}", step.id))?;
        let mut before = self.stand(&step, None)?;
        if before.ok && !step.tests.is_empty() {
            return self.finish(at, "reached along the way");
        }
        // The checks can only prove a step that starts from red.
        let proof = !before.ok
            && (step.check.is_some()
                || !step.tests.is_empty()
                || self.graph.steps.len() == 1
                || at + 1 == self.graph.steps.len());
        if proof && !self.job.forget && self.known_fix(&step, &before)? {
            return self.finish(at, "known fix");
        }
        let (name, backend, fit) = self.worker(&step);
        let mut tries = self.job.tries.unwrap_or(fit.tries);
        if !step.tests.is_empty() && round == 1 {
            // First take what is easy. The rest gets another round.
            tries = tries.min(2);
        }
        let mut failed: Vec<String> = Vec::new();
        let mut lost: Vec<(Prompt, String)> = Vec::new();
        let bigger = self.roles.contains_key("escalate");
        for attempt in 1..=tries + usize::from(bigger) {
            if self.late() {
                self.record
                    .event("error", json!({"text":"The time for this run is over."}));
                break;
            }
            let (name, backend, fit) = if attempt > tries {
                let (_, backend, fit) = self.pick(&["escalate"]);
                self.record
                    .event("escalate", json!({"model":backend.model,"step":step.id}));
                ("escalate".to_owned(), backend, fit)
            } else {
                (name.clone(), backend.clone(), fit.clone())
            };
            self.graph.steps[at].tries += 1;
            self.save_plan()?;
            let samples = if attempt == 1 && round == 1 {
                1
            } else {
                self.job.samples.unwrap_or(fit.samples)
            };
            self.record.event(
                "attempt",
                json!({"attempt":attempt,"model":backend.model,"role":name,"samples":samples}),
            );
            let given = Given {
                at,
                backend: &backend,
                fit: &fit,
                samples,
                number: attempt,
                proof,
                before: &before,
                failed: &failed,
            };
            match self.attempt(given, &mut lost).await? {
                Ok(solved) => {
                    if !self.job.forget {
                        self.remember(&step, &before, &solved, &lost, &backend.model, proof)?;
                    }
                    return self.finish(at, &format!("step {}", step.id));
                }
                Err(why) => {
                    failed.push(why);
                    // Gains stay, even if the step as a whole does not hold.
                    if let Some(kept) = self.kept.take() {
                        start = self.space_start(at)?;
                        before = kept;
                    }
                    self.back(&start)?;
                }
            }
        }
        self.graph.steps[at].state = State::Failed;
        self.record.event("step_failed", json!({"step":step.id}));
        Ok(())
    }

    /// Files that changed since checkpoint `from` move to the end of the order,
    /// so that a prompt can begin with what stays the same.
    pub(super) fn settle(&mut self, from: &str) -> Result<()> {
        let mut changed = self.space.changed(from)?;
        changed.sort();
        self.search.wake(&mut self.graph, &changed);
        let atlas = &self.kit.atlas;
        self.order
            .retain(|p| !changed.contains(p) && atlas.page(p).is_some());
        changed.retain(|p| atlas.page(p).is_some_and(is_code));
        self.order.extend(changed);
        Ok(())
    }

    pub(super) fn finish(&mut self, at: usize, note: &str) -> Result<()> {
        self.settle(&self.space_start(at)?)?;
        self.space.checkpoint(note)?;
        self.graph.steps[at].state = State::Done;
        self.record
            .event("step_done", json!({"step":self.graph.steps[at].id}));
        Ok(())
    }

    pub(super) fn back(&mut self, to: &str) -> Result<()> {
        let changed = self.space.changed(to)?;
        self.space.rollback(to)?;
        for path in changed {
            self.kit.atlas.refresh(&self.space.tree, &path);
        }
        Ok(())
    }

    /// Replay edits that solved this before. The checks decide, as always.
    pub(super) fn known_fix(&mut self, step: &Step, before: &Standing) -> Result<bool> {
        for (_, calls) in self.memory.recipes(&step.goal, &before.signature) {
            let start = self.space.checkpoint("before a known fix")?;
            let mut last = None;
            let fits = calls.iter().all(|c| {
                last = self.kit.act(c, "", 500).changed;
                last.is_some()
            });
            let ok = match last.filter(|_| fits) {
                Some(path) => self.supplied(step, &before.tally, &path)?.0.ok,
                None => false,
            };
            if fits {
                self.record
                    .event("recipe", json!({"ok":ok,"edits":calls.len()}));
            }
            if ok {
                return Ok(true);
            }
            self.back(&start)?;
        }
        Ok(false)
    }

    pub(super) fn space_start(&self, at: usize) -> Result<String> {
        self.space
            .find(&format!("before step {}", self.graph.steps[at].id))
    }

    pub(super) fn remember(
        &mut self,
        step: &Step,
        before: &Standing,
        solved: &Solved,
        lost: &[(Prompt, String)],
        model: &str,
        proof: bool,
    ) -> Result<()> {
        if !proof {
            return Ok(());
        }
        self.memory
            .keep_recipe(&step.goal, &before.signature, &solved.calls)?;
        for (prompt, raw) in lost {
            let same = prompt.user == solved.prompt.user;
            // A reply that won from the same files also answers this prompt.
            if same || solved.calls.len() == 1 {
                self.memory
                    .pair(&prompt.system, &prompt.user, &solved.raw, raw, model)?;
            }
        }
        if !lost.is_empty() {
            self.draw_lesson(step, before)?;
        }
        Ok(())
    }

    /// Note what solved a step that had failed before.
    pub(super) fn draw_lesson(&mut self, step: &Step, before: &Standing) -> Result<()> {
        if !before.cause.is_empty() {
            let start = self.space.find(&format!("before step {}", step.id))?;
            let lesson = format!(
                "When \"{}\" came up, this solved it: {}",
                before.cause.lines().next().unwrap_or(""),
                change_line(&self.space.diff(&start)?)
            );
            if self.memory.learn(&lesson)? {
                self.record.event("learned", json!({"text":lesson}));
                self.learned.push(lesson);
            }
        }
        Ok(())
    }
}

/// A change in one line: its first removed and added lines.
pub(super) fn change_line(diff: &str) -> String {
    let squeeze = |start: char| {
        let lines = diff
            .lines()
            .filter(|l| l.starts_with(start) && !l.starts_with("---") && !l.starts_with("+++"));
        let text = lines
            .map(|l| l[1..].trim())
            .filter(|l| !l.is_empty())
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        if text.chars().count() > 100 {
            text.chars().take(100).chain("…".chars()).collect()
        } else {
            text
        }
    };
    let file = diff
        .lines()
        .find_map(|l| l.strip_prefix("+++ b/"))
        .unwrap_or("a file");
    match (squeeze('-').as_str(), squeeze('+').as_str()) {
        ("", new) => format!("in {file} add `{new}`"),
        (old, "") => format!("in {file} remove `{old}`"),
        (old, new) => format!("in {file} replace `{old}` with `{new}`"),
    }
}
