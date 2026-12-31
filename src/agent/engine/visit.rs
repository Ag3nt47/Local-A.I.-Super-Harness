//! One visit to a step made from a test: one fresh reply from clean files,
//! and another only where the last one helped. Then other steps have their
//! turn. What a visit leaves for the next one is in `search`.
use super::{
    attempt::{changes, Attempt, Given, Solved, Visit, USER_SAYS},
    model::Prompt,
    Engine, Retry,
};
use crate::agent::{
    graph::{State, Step},
    hash, needs,
    place::{self, Clues, Place},
    search::{self, Habit, Kind, Miss, Stop, FOLLOW, LOOKS, VISITS},
    suite,
    watch::Stuck,
    Result,
};
use serde_json::json;
use std::collections::BTreeMap;

/// How a visit ended.
#[derive(Default)]
struct Left {
    solved: Option<Solved>,
    /// A gain was kept, even if the step is still open.
    gained: bool,
    /// The function that the first reply was led to, if a reply came and
    /// changed nothing.
    unmoved: Option<Place>,
}

impl Engine<'_> {
    /// Whether a step is taken up in visits, by turns with the others.
    pub(super) fn by_visits(&self, step: &Step) -> bool {
        self.job.retry == Retry::Fresh
            && !step.tests.is_empty()
            && step.check.is_none()
            && self.graph.steps.len() > 1
    }

    pub(super) async fn visit(&mut self, at: usize) -> Result<()> {
        let step = self.graph.steps[at].clone();
        self.turn_ends = None;
        self.kept = None;
        self.record
            .event("step", json!({"step":step.id,"goal":step.goal}));
        // Other steps may have changed files since the last visit.
        self.space.checkpoint(&format!("before step {}", step.id))?;
        let before = self.stand(&step, None)?;
        if before.ok {
            return self.finish(at, "reached along the way");
        }
        let first = self.search.trail(step.id).visits == 0;
        if first && !self.job.forget && self.known_fix(&step, &before)? {
            return self.finish(at, "known fix");
        }
        let most = self.job.tries.unwrap_or(VISITS).max(1);
        let kind = self.search.begin(step.id, most);
        self.graph.steps[at].tries += 1;
        self.save_plan()?;
        let atlas = &self.kit.atlas;
        let trail = self.search.trail(step.id);
        trail.reopen(|path| atlas.page(path).map_or("", |p| p.text.as_str()));
        let visits = trail.visits;
        let (backend, fit) = if kind == Kind::HandedOn {
            let (_, backend, fit) = self.pick(&["escalate"]);
            self.record
                .event("escalate", json!({"model":backend.model,"step":step.id}));
            (backend, fit)
        } else {
            let (_, backend, fit) = self.worker(&step);
            (backend, fit)
        };
        let given = Given {
            at,
            backend: &backend,
            fit: &fit,
            samples: self.job.samples.unwrap_or(1),
            // The bigger model has not strayed yet: it begins with its best guess.
            number: if kind == Kind::HandedOn { 1 } else { visits },
            proof: true,
            before: &before,
            failed: &[],
        };
        let mut lost: Vec<(Prompt, String)> = Vec::new();
        // An attempt drops all notes. What a person said must outlast a visit.
        let mut said = self.kit.notes.clone();
        said.retain(|n| n.starts_with(USER_SAYS));
        let shown = self.names(self.focus(&step, &before));
        let earlier = self.search.trail(step.id).lost.iter();
        let earlier = earlier.flat_map(|m| m.files.keys().cloned()).collect();
        let start = self.names(earlier);
        let attempt = Attempt::begin(self, given, &mut lost)?;
        attempt.engine.kit.notes = said;
        let left = attempt.stay(kind).await?;
        if let Some(solved) = left.solved {
            if !self.job.forget {
                let earlier = std::mem::take(&mut self.search.trail(step.id).lost);
                let changed = self.space.changed(&self.space_start(at)?)?;
                // Other steps may have changed the files since an earlier visit.
                let fit = earlier
                    .iter()
                    .filter(|m| m.fits(&changed, &start))
                    .map(|m| {
                        let prompt = Prompt {
                            system: m.system.clone(),
                            user: m.user.clone(),
                            ..Prompt::default()
                        };
                        (prompt, m.reply.clone())
                    });
                let lost: Vec<_> = fit.chain(lost).collect();
                self.remember(&step, &before, &solved, &lost, &backend.model, true)?;
                if lost.is_empty() && !earlier.is_empty() {
                    self.draw_lesson(&step, &before)?;
                }
            }
            return self.finish(at, &format!("step {}", step.id));
        }
        self.take_back(at, left.unmoved)?;
        let misses = lost.into_iter().map(|(prompt, reply)| Miss {
            system: prompt.system,
            user: prompt.user,
            reply,
            files: shown.clone(),
        });
        self.search.trail(step.id).lost.extend(misses);
        let bigger = self.roles.contains_key("escalate");
        if self.search.end(step.id, left.gained, most, bigger) {
            self.graph.steps[at].state = State::Failed;
            self.record.event(
                "parked",
                json!({"step":step.id,"why":format!("visits without a gain: {most}")}),
            );
        }
        Ok(())
    }

    /// Files with a name for the text of each.
    fn names(&self, paths: Vec<String>) -> BTreeMap<String, u64> {
        let text = |path: &str| self.kit.atlas.page(path).map_or("", |p| p.text.as_str());
        let name = |path: String| {
            let name = hash(&[text(&path)]);
            (path, name)
        };
        paths.into_iter().map(name).collect()
    }

    /// Back to the start of the visit or the last gain, with a note of the
    /// functions that were changed in vain.
    fn take_back(&mut self, at: usize, unmoved: Option<Place>) -> Result<()> {
        let start = self.space_start(at)?;
        let text = |engine: &Self, path: &str| {
            let page = engine.kit.atlas.page(path);
            page.map_or(String::new(), |p| p.text.clone())
        };
        let paths = self.space.changed(&start)?;
        let new: Vec<String> = paths.iter().map(|p| text(self, p)).collect();
        self.back(&start)?;
        let step = self.graph.steps[at].id;
        for (path, new) in paths.iter().zip(new) {
            let old = text(self, path);
            for place in place::changed(path, &old, &new) {
                self.search.trail(step).failed_at(place, &old);
            }
        }
        if let Some(place) = unmoved {
            let now = text(self, &place.path);
            self.search.trail(step).unmoved_at(place, &now);
        }
        Ok(())
    }

    /// Close steps whose tests pass by the work on others.
    pub(super) fn reached(&mut self, now: &super::Standing) -> Result<()> {
        for at in 0..self.graph.steps.len() {
            let step = &self.graph.steps[at];
            let red = now.tally.red.iter().any(|c| step.proves(&c.id));
            let green = now.ok || now.tally.known && !red;
            if step.state != State::Done && self.by_visits(step) && green {
                self.record.event("step_done", json!({"step":step.id}));
                self.graph.steps[at].state = State::Done;
            }
        }
        self.save_plan()
    }
}

impl Attempt<'_, '_> {
    /// Ask until a reply does not help any more.
    async fn stay(mut self, kind: Kind) -> Result<Left> {
        let model = self.given.backend.model.clone();
        if let Some(habit) = self.engine.search.habits.get(&model) {
            self.missed = habit.missed;
            self.other_form = habit.other_form;
            self.codeless = habit.codeless;
        }
        self.visit = Some(Visit::default());
        let mut left = Left::default();
        let mut lead = None;
        let mut replied = false;
        let (mut looks, mut follow) = (0, 0);
        while !self.engine.late() {
            self.turn += 1;
            self.controls().await?;
            self.probe();
            self.point(if follow == 0 {
                kind
            } else {
                kind.after_a_gain()
            });
            if self.turn == 1 {
                lead = self.aim.ask.first().cloned();
                self.record_visit(lead.as_ref());
            }
            let form = self.form();
            let prompt = self.prompt(&form);
            if !self.engine.worth_asking(&prompt) {
                self.engine.search.late = true;
                self.engine.record.event(
                    "error",
                    json!({"text":"No further reply can come in the time that is left."}),
                );
                break;
            }
            let (tally, stop) = (self.now.tally.clone(), self.stop());
            let (trials, hint) = self.replies(&form, &prompt).await?;
            if trials.is_empty() {
                let stale = self.visit.as_ref().is_some_and(|v| v.stale);
                if stale {
                    let why = Stuck::Repeat.why();
                    self.engine.record.event("stuck", json!({"why":why}));
                } else if hint.is_some() {
                    let over = self.unreadable(&form, hint.clone());
                    // Work that passes is not dropped for one such reply.
                    if self.now.ok && !over {
                        continue;
                    }
                }
                replied |= stale || hint.is_some();
                break;
            }
            replied = true;
            let mut pick = self.choose(trials, &prompt)?;
            let repeated = self.repeated(&pick);
            self.swap(&pick);
            self.add_change(&form, &prompt, &pick)?;
            self.refocus(&pick);
            let mut result = self.judge(&mut pick)?;
            if self.finished(&pick, &mut result).await? {
                self.keep_habit(model);
                left.solved = Some(self.solved(prompt, pick));
                return Ok(left);
            }
            self.write_down(&pick, result);
            if pick.outcome.changed.is_none() {
                if changes(&pick.call) || repeated.is_some() || looks == LOOKS {
                    break;
                }
                looks += 1;
                self.must_edit = looks == LOOKS;
                continue;
            }
            self.must_edit = false;
            let kept = self.engine.kept.take().is_some();
            left.gained |= kept;
            let stop = (stop, self.stop());
            let further = match &stop {
                (Some(was), Some(now)) => search::moved((&tally, was), (&self.now.tally, now)),
                _ => false,
            };
            // Work that passes and was sent back by a reviewer goes on, too.
            if follow == FOLLOW || !(kept || further || self.now.ok) {
                break;
            }
            follow += 1;
            self.visit = Some(Visit {
                follow,
                ..Visit::default()
            });
        }
        if replied && self.changes.is_empty() {
            left.unmoved = lead;
        }
        self.keep_habit(model);
        self.lost.extend(self.first);
        Ok(left)
    }

    fn record_visit(&mut self, lead: Option<&Place>) {
        let trail = self.engine.search.trail(self.step.id);
        trail.files.extend(self.focus.iter().cloned());
        let visit = trail.visits;
        let lead = lead.map(|p| p.name.as_str());
        self.engine.record.event(
            "visit",
            json!({"step":self.step.id,"visit":visit,"lead":lead}),
        );
    }

    fn keep_habit(&mut self, model: String) {
        let habit = Habit {
            missed: self.missed,
            other_form: self.other_form,
            codeless: self.codeless && self.changes.is_empty(),
        };
        self.engine.search.habits.insert(model, habit);
    }

    /// Where the step's own test stops now.
    fn stop(&self) -> Option<Stop> {
        let mut red = self.now.tally.red.iter();
        let case = red.find(|c| self.step.proves(&c.id))?;
        Some(search::stop(&self.engine.kit.atlas, case))
    }

    /// Work out what the test misses, and where the next reply should go.
    fn point(&mut self, kind: Kind) {
        let engine = &self.engine;
        let atlas = &engine.kit.atlas;
        let mut red = self.now.tally.red.iter();
        let source = red
            .find(|c| self.step.proves(&c.id))
            .and_then(|case| suite::source(atlas, case));
        self.gaps = match source.filter(|_| engine.on("gaps")) {
            Some(source) => needs::gaps(atlas, &source, &suite::subject(atlas, &source)),
            None => Vec::new(),
        };
        if !engine.on("places") {
            return;
        }
        let may = |f: &&String| engine.kit.may_change(f);
        let open: Vec<String> = self.focus.iter().filter(may).cloned().collect();
        let clues = Clues {
            // The first line only names the test.
            rule: self.step.goal.split_once('\n').map_or("", |(_, rule)| rule),
            cause: &self.now.cause,
            log: &self.now.log,
            gaps: &self.gaps,
            ran: self.now.calls.as_ref().map_or(&[], |seen| &seen.ran[..]),
        };
        let ranked = place::rank(atlas, &open, &clues);
        self.aim = self.engine.search.trail(self.step.id).aim(&ranked, kind);
    }
}
