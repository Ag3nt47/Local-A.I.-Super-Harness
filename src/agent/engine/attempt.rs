//! One attempt at a step: turn after turn, one small reply at a time.
//!
//! `Attempt` holds what is known so far. Each phase of a turn is one of its
//! methods, and `Engine::attempt` calls them in order. A new phase is a method,
//! here or in a file of its own, and a line in that loop.
use super::{
    focus::FOCUS, model::Prompt, prompt::View, standing::Standing, step::change_line, Engine,
};
use crate::agent::{
    backend::Backend,
    format::{self, call_schema, Call, Fields},
    graph::Step,
    needs::Gap,
    place::Aim,
    profile::Fit,
    search, space,
    suite::Case,
    tools::{self, Moment},
    trim,
    watch::{Stuck, Watch},
    Result,
};
use serde_json::{json, Value};
use std::sync::Arc;

/// What an attempt starts from. It stays as it is to the end.
#[derive(Clone, Copy)]
pub(super) struct Given<'a> {
    /// Where the step is in the plan.
    pub(super) at: usize,
    pub(super) backend: &'a Arc<Backend>,
    pub(super) fit: &'a Fit,
    /// Replies to ask for on each turn.
    pub(super) samples: usize,
    /// Which attempt at the step this is. The first is 1.
    pub(super) number: usize,
    /// Whether the checks alone can prove the step.
    pub(super) proof: bool,
    /// How the checks stand before the first change.
    pub(super) before: &'a Standing,
    /// What came of the attempts before this one.
    pub(super) failed: &'a [String],
}

/// What an attempt has done and learned so far.
pub(super) struct Attempt<'a, 'j> {
    pub(super) engine: &'a mut Engine<'j>,
    pub(super) given: Given<'a>,
    /// Prompts with a reply that led nowhere, to learn from when one wins.
    pub(super) lost: &'a mut Vec<(Prompt, String)>,
    pub(super) step: Step,
    pub(super) turn: usize,
    /// The files to show, the most important first.
    pub(super) focus: Vec<String>,
    pub(super) turns: Vec<Turn>,
    pub(super) watch: Watch,
    /// How the checks stand now.
    pub(super) now: Standing,
    /// How they stood at the last gain that was kept, or before the first change.
    pub(super) base: Standing,
    /// A name for the files as they are now. Equal files have equal names.
    pub(super) state: String,
    /// The state that was probed last.
    pub(super) probed: Option<String>,
    /// A word on the last turn, for the next prompt alone.
    pub(super) pivot: Option<String>,
    pub(super) must_edit: bool,
    /// The changes that led from clean files to these.
    pub(super) changes: Vec<Call>,
    /// The prompt and the reply of the first of them.
    pub(super) first: Option<(Prompt, String)>,
    /// What was changed last, in a line.
    pub(super) idea: String,
    pub(super) reviewed: bool,
    /// Turns on which no reply could be used.
    pub(super) misread: usize,
    /// Changes in a row that did not land in the form asked for.
    pub(super) missed: usize,
    /// Ask for the form that the profile does not prefer.
    pub(super) other_form: bool,
    /// A reply held no code when a block of code was asked for.
    pub(super) codeless: bool,
    pub(super) dead_ends: usize,
    /// Set for a visit, which goes on by rules of its own.
    pub(super) visit: Option<Visit>,
    /// Where the next reply is pointed.
    pub(super) aim: Aim,
    /// What the test asks for and the code does not offer.
    pub(super) gaps: Vec<Gap>,
}

/// What a visit adds to an attempt.
#[derive(Default)]
pub(super) struct Visit {
    /// Replies that build on the one before.
    pub(super) follow: usize,
    /// No usable reply is left, since the model said it all before.
    pub(super) stale: bool,
}

pub(super) struct Turn {
    pub(super) call: String,
    pub(super) result: String,
    pub(super) short: String,
}

/// One reply, tried in the workspace.
pub(super) struct Trial {
    pub(super) raw: String,
    pub(super) call: Call,
    pub(super) outcome: tools::Outcome,
    pub(super) standing: Option<Standing>,
}

/// What a reply should look like on this turn.
pub(super) struct Form {
    pub(super) offer: Vec<&'static tools::Tool>,
    /// A code block instead of a tool call.
    pub(super) code: bool,
    /// Files that are still to be written.
    pub(super) new: Vec<String>,
    pub(super) all_shown: bool,
    pub(super) may_finish: bool,
    /// Earlier replies held no usable code, so ask for nothing else.
    pub(super) only_code: bool,
    /// What a tool call must look like. A code block has no schema.
    pub(super) schema: Option<Value>,
}

impl Form {
    /// The tools on offer, as a call is checked against them.
    fn fields(&self) -> Vec<(&'static str, Fields)> {
        self.offer.iter().map(|t| (t.name, t.fields)).collect()
    }
}

pub(super) struct Solved {
    pub(super) calls: Vec<Call>,
    pub(super) prompt: Prompt,
    pub(super) raw: String,
}

/// How a note with the word of a person begins.
pub(super) const USER_SAYS: &str = "The user says:";

const REVIEWER: &str = "Find the bug in this diff. Someone else wrote it. Reply with JSON only.\n\
bug is true only if you can name an input or case that goes wrong. Style is not a bug.";

impl Engine<'_> {
    /// Try a step until it is solved, or say why it is not.
    pub(super) async fn attempt(
        &mut self,
        given: Given<'_>,
        lost: &mut Vec<(Prompt, String)>,
    ) -> Result<std::result::Result<Solved, String>> {
        let mut attempt = Attempt::begin(self, given, lost)?;
        while attempt.goes_on() {
            attempt.controls().await?;
            attempt.probe();
            let form = attempt.form();
            let prompt = attempt.prompt(&form);
            if !attempt.engine.worth_asking(&prompt) {
                break;
            }
            let (trials, hint) = attempt.replies(&form, &prompt).await?;
            if trials.is_empty() {
                if attempt.unreadable(&form, hint) {
                    return Ok(Err("the replies could not be read".into()));
                }
                continue;
            }
            let mut pick = attempt.choose(trials, &prompt)?;
            let repeated = attempt.repeated(&pick);
            attempt.swap(&pick);
            attempt.add_change(&form, &prompt, &pick)?;
            attempt.refocus(&pick);
            let mut result = attempt.judge(&mut pick)?;
            if attempt.finished(&pick, &mut result).await? {
                return Ok(Ok(attempt.solved(prompt, pick)));
            }
            attempt.write_down(&pick, result);
            if attempt.stuck(&pick, repeated)? {
                break;
            }
        }
        Ok(Err(attempt.out_of_turns()))
    }

    /// A pass with no memory of the work, looking only for a fault.
    async fn review(&mut self, step: &Step) -> Result<Option<String>> {
        let (_, backend, _) = self.pick(&["reviewer"]);
        let start = self.space.find(&format!("before step {}", step.id))?;
        let diff = trim::clip(&self.space.diff(&start)?, backend.chars(backend.window / 2)).text;
        let schema = json!({"type":"object","required":["bug","why"],"additionalProperties":false,"properties":{"bug":{"type":"boolean"},"why":{"type":"string"}}});
        let prompt = Prompt {
            system: REVIEWER.into(),
            user: format!("# Goal of the change\n{}\n\n# Diff\n{diff}", step.goal),
            ..Prompt::default()
        };
        let Ok(reply) = self.ask(&backend, &prompt, Some(&schema), 0.0, 200).await else {
            return Ok(None);
        };
        let said = format::value(&reply.text).unwrap_or_default();
        let bug = said["bug"] == true;
        let why = said["why"].as_str().unwrap_or("").to_owned();
        self.record.event(
            "review",
            json!({"bug":bug,"why":if bug { why.clone() } else { "no fault found".into() }}),
        );
        Ok(Some(why).filter(|w| bug && !w.trim().is_empty()))
    }
}

impl<'a, 'j> Attempt<'a, 'j> {
    /// An attempt before its first turn.
    pub(super) fn begin(
        engine: &'a mut Engine<'j>,
        given: Given<'a>,
        lost: &'a mut Vec<(Prompt, String)>,
    ) -> Result<Self> {
        let step = engine.graph.steps[given.at].clone();
        let focus = engine.focus(&step, given.before);
        let state = engine.space.state()?;
        let mut watch = Watch::default();
        watch.after(&state, None);
        engine.kit.notes.clear();
        Ok(Self {
            // Begin with the form that worked last.
            other_form: engine.landed == Some(!given.fit.code),
            engine,
            given,
            lost,
            step,
            turn: 0,
            focus,
            turns: Vec::new(),
            watch,
            now: given.before.clone(),
            base: given.before.clone(),
            state,
            probed: None,
            pivot: None,
            must_edit: false,
            changes: Vec::new(),
            first: None,
            idea: "no change was made".into(),
            reviewed: false,
            misread: 0,
            missed: 0,
            codeless: false,
            dead_ends: 0,
            visit: None,
            aim: Aim::default(),
            gaps: Vec::new(),
        })
    }

    /// Whether there is another turn, by count and by time.
    fn goes_on(&mut self) -> bool {
        let more = self.turn < self.given.fit.turns && !self.engine.late();
        self.turn += usize::from(more);
        more
    }

    /// Whether a person wants the run to wait, to stop or to heed a word.
    pub(super) async fn controls(&mut self) -> Result<()> {
        if let Some(word) = self.engine.record.control().await? {
            self.engine.kit.notes.push(format!("{USER_SAYS} {word}"));
        }
        Ok(())
    }

    /// Whether to watch the failing test at work. The same files are watched once.
    pub(super) fn probe(&mut self) {
        if !self.now.ok && self.probed.as_ref().is_none_or(|p| *p != self.state) {
            self.now.calls = self.engine.probe(&self.step, &self.now);
            self.probed = Some(self.state.clone());
        }
    }

    /// What the reply has to look like: one of these tools, or a block of code.
    pub(super) fn form(&self) -> Form {
        let Given {
            backend,
            fit,
            proof,
            ..
        } = self.given;
        let kit = &self.engine.kit;
        let new = self.engine.unwritten(&self.step, &self.now);
        let all_shown = self.engine.all_shown(&self.focus, backend, fit);
        let changed = !self.changes.is_empty();
        let may_finish = changed && !proof;
        let offer = kit.surface(&Moment {
            changed,
            clipped_log: self.now.clipped,
            may_finish,
            rewrite: fit.rewrite
                && self
                    .focus
                    .first()
                    .and_then(|f| kit.atlas.page(f))
                    .is_some_and(|p| p.text.lines().count() <= 80),
            new_file: !new.is_empty() || self.focus.is_empty(),
            all_shown,
            must_edit: self.must_edit || self.turn == fit.turns && !changed,
            figures: self.step.goal.contains(|c: char| c.is_ascii_digit()) && fit.tools > 3,
            most: fit.tools,
        });
        let has_code = |f: &String| {
            kit.may_change(f) && kit.atlas.page(f).is_some_and(|p| !p.symbols.is_empty())
        };
        let mut form = Form {
            // Whole files mend a broken one, so there is no need for a way out.
            code: if fit.code && self.engine.whole(self.given.at) {
                true
            } else {
                fit.code != self.other_form && (!new.is_empty() || self.focus.iter().any(has_code))
            },
            offer,
            new,
            all_shown,
            may_finish,
            only_code: self.codeless,
            schema: None,
        };
        if !form.code {
            let paths = |tool: &str| self.engine.paths(tool, &form.new);
            form.schema = Some(call_schema(&form.fields(), paths));
        }
        form
    }

    /// Tokens a reply may take.
    fn room(&self) -> usize {
        (self.given.backend.window / 3).clamp(256, 1600)
    }

    /// What the model reads. A word on the last turn is said only once.
    pub(super) fn prompt(&mut self, form: &Form) -> Prompt {
        let pivot = self.pivot.take();
        self.engine.prompt(&View {
            at: self.given.at,
            backend: self.given.backend,
            fit: self.given.fit,
            form,
            focus: &self.focus,
            turns: &self.turns,
            now: &self.now,
            gaps: &self.gaps,
            aim: &self.aim,
            failed: self.given.failed,
            pivot: pivot.as_deref(),
            room: self.room(),
        })
    }

    /// How far each sample may stray. Only the very first reply is a best guess.
    fn heats(&self, form: &Form) -> Vec<f64> {
        if form.code && self.visit.is_none() && self.engine.whole(self.given.at) {
            // The same small prompt comes again, so each reply must be another.
            let first = self.turn == 1 && self.given.number == 1;
            let warm = (0.5 + 0.2 * self.dead_ends as f64).min(1.0);
            let heat = |i| if first && i == 0 { 0.0 } else { warm };
            return (0..self.given.samples).map(heat).collect();
        }
        if let Some(visit) = &self.visit {
            let heat = |i| search::heat(self.given.number, visit.follow > 0, i);
            return (0..self.given.samples).map(heat).collect();
        }
        let earlier = self.given.number - 1 + self.dead_ends;
        (0..self.given.samples)
            .map(|i| match earlier + i {
                0 => 0.0,
                n => (0.3 + 0.15 * n as f64).min(1.0),
            })
            .collect()
    }

    /// Which replies can be used, and else what was wrong with the last one.
    pub(super) async fn replies(
        &mut self,
        form: &Form,
        prompt: &Prompt,
    ) -> Result<(Vec<Trial>, Option<String>)> {
        let Given {
            backend,
            samples,
            proof,
            ..
        } = self.given;
        let (fields, room, heats) = (form.fields(), self.room(), self.heats(form));
        let start = self.engine.space.checkpoint("turn")?;
        let mut trials: Vec<Trial> = Vec::new();
        let mut hint = None;
        // Try replies in small batches and stop at the first that passes.
        for heats in heats.chunks(backend.slots.max(1)) {
            if self.engine.used_up() {
                break;
            }
            let replies = match self
                .engine
                .sample(backend, prompt, form.schema.as_ref(), heats, room)
                .await
            {
                Ok(replies) => replies,
                Err(why) if self.gives_up() && trials.is_empty() && !self.engine.late() => {
                    return Err(why)
                }
                Err(why) => {
                    self.engine
                        .record
                        .event("error", json!({"text":why.to_string()}));
                    if self.visit.is_some() {
                        self.engine.search.call_failed();
                    }
                    break;
                }
            };
            self.engine.search.answered();
            for reply in replies {
                let call = match self
                    .engine
                    .parse(&reply, &fields, form, &self.focus, backend)
                {
                    Ok(call) => call,
                    Err(why) => {
                        hint = Some(why);
                        continue;
                    }
                };
                if trials.iter().any(|t| t.call == call) {
                    continue;
                }
                if self.judged_before(&call) {
                    continue;
                }
                let (outcome, standing) = self.attempt_call(&call)?;
                let won = standing.as_ref().is_some_and(|s| s.ok);
                self.note_judged(&call, won);
                trials.push(Trial {
                    raw: reply.text,
                    call,
                    outcome,
                    standing,
                });
                if samples == 1 || won && proof {
                    return Ok((trials, hint));
                }
                self.engine.back(&start)?;
            }
        }
        Ok((trials, hint))
    }

    /// Whether a failed model call ends the run without a verdict. A visit
    /// keeps what other steps have proven, if the model ever answered.
    fn gives_up(&self) -> bool {
        match self.visit {
            Some(_) => self.engine.calls == 0,
            None => self.turns.is_empty(),
        }
    }

    /// Whether an earlier visit made this change to the same files. Its result
    /// is known, so it is not checked again.
    fn judged_before(&mut self, call: &Call) -> bool {
        let Some(visit) = self.visit.as_mut().filter(|_| changes(call)) else {
            return false;
        };
        let trail = self.engine.search.trail(self.step.id);
        let known = trail.knows(&written(call), &self.state);
        visit.stale |= known;
        known
    }

    /// Remember a change that did not pass. One that passed may be right, even
    /// if a reviewer sent it back.
    fn note_judged(&mut self, call: &Call, won: bool) {
        if self.visit.is_some() && changes(call) && !won {
            let trail = self.engine.search.trail(self.step.id);
            trail.note(&written(call), &self.state);
        }
    }

    /// Do a call in the workspace. A change is followed by the checks.
    fn attempt_call(&mut self, call: &Call) -> Result<(tools::Outcome, Option<Standing>)> {
        let backend = self.given.backend;
        let kit = &mut self.engine.kit;
        let focus = format!("{}\n{}", self.step.goal, kit.notes.join("\n"));
        let mut outcome = kit.act(call, &focus, backend.chars(backend.window / 6).min(6000));
        let Some(path) = outcome.changed.clone() else {
            return Ok((outcome, None));
        };
        let (standing, added) = self.engine.supplied(&self.step, &self.base.tally, &path)?;
        for line in added {
            outcome.text += &format!("\nThe harness added a missing import in {line}");
        }
        Ok((outcome, Some(standing)))
    }

    /// Whether to give up because no reply could be used once more.
    pub(super) fn unreadable(&mut self, form: &Form, hint: Option<String>) -> bool {
        // A reply nobody can read costs a turn, not the attempt.
        self.misread += 1;
        if self.misread > 3 {
            return true;
        }
        self.pivot = hint;
        self.codeless |= form.code;
        if self.may_swap() {
            (self.missed, self.other_form) = swap_form(self.missed + 1, self.other_form);
        }
        false
    }

    /// Edits as JSON are no way out for a model that cannot do them.
    fn may_swap(&self) -> bool {
        !self.given.fit.code || self.given.fit.edits.unwrap_or(0) >= 50
    }

    /// Which reply counts. One that was taken back is now done for real.
    pub(super) fn choose(&mut self, mut trials: Vec<Trial>, prompt: &Prompt) -> Result<Trial> {
        let best = (0..trials.len())
            .max_by_key(|i| (worth(&trials[*i], &self.now), std::cmp::Reverse(*i)))
            .unwrap_or(0);
        let mut pick = trials.swap_remove(best);
        let proven = self.given.proof && pick.standing.as_ref().is_some_and(|s| s.ok);
        if proven {
            let loses = |t: &&Trial| {
                t.outcome.changed.is_some() && t.standing.as_ref().is_some_and(|s| !s.ok)
            };
            let lost = trials.iter().filter(loses);
            self.lost
                .extend(lost.map(|t| (prompt.clone(), t.raw.clone())));
        } else if self.given.samples > 1 {
            (pick.outcome, pick.standing) = self.attempt_call(&pick.call)?;
        }
        self.engine.record.event("tool", json!({"tool":pick.call.tool,"about":about(&pick.call),"ok":pick.outcome.ok,"result":pick.outcome.text,"args":pick.call.args}));
        Ok(pick)
    }

    /// Whether the call leads nowhere: it was made before, or asks for what is there.
    pub(super) fn repeated(&mut self, pick: &Trial) -> Option<Stuck> {
        let stuck = self.watch.call(&written(&pick.call), &self.state);
        if pick.outcome.text != tools::SAME_FILE || self.changes.is_empty() {
            return stuck;
        }
        // It insists on a change that did not help.
        if let Some(at) = self.focus.iter().position(|f| f == pick.call.text("path")) {
            let path = self.focus.remove(at);
            self.focus.push(path);
        }
        Some(Stuck::Same)
    }

    /// Whether to ask for the other form from now on.
    pub(super) fn swap(&mut self, pick: &Trial) {
        if changes(&pick.call) {
            self.missed = if pick.outcome.ok { 0 } else { self.missed + 1 };
            if self.may_swap() {
                (self.missed, self.other_form) = swap_form(self.missed, self.other_form);
            }
        }
    }

    /// What counts as changed so far, and which form the model can use.
    pub(super) fn add_change(&mut self, form: &Form, prompt: &Prompt, pick: &Trial) -> Result<()> {
        if pick.outcome.changed.is_none() {
            return Ok(());
        }
        self.engine.landed = Some(form.code);
        self.changes.push(pick.call.clone());
        let start = self.engine.space_start(self.given.at)?;
        self.idea = change_line(&self.engine.space.diff(&start)?);
        if self.first.is_none() {
            self.first = Some((prompt.clone(), pick.raw.clone()));
        }
        Ok(())
    }

    /// Which files are shown from now on: first the one that was changed or read.
    pub(super) fn refocus(&mut self, pick: &Trial) {
        let read = pick.call.tool == "read_file" && pick.outcome.ok;
        let opened = read.then(|| space::inside(pick.call.text("path")).unwrap_or_default());
        if let Some(path) = pick.outcome.changed.clone().or(opened) {
            self.focus.retain(|f| *f != path);
            self.focus.insert(0, path);
        }
        self.focus.truncate(FOCUS);
    }

    /// How things stand now, in words for the model, and whether a gain is kept.
    pub(super) fn judge(&mut self, pick: &mut Trial) -> Result<String> {
        let mut result = pick.outcome.text.clone();
        if let Some(next) = pick.standing.take() {
            result += &if next.ok {
                "\nThe check passes.".to_owned()
            } else {
                format!("\nThe check fails: {}", next.cause)
            };
            self.now = next;
            let now = &self.now;
            let gain = match self.visit {
                Some(_) => mended(&self.base, now),
                None => now.tally.gains(&self.base.tally),
            };
            if !now.ok && self.given.proof && gain {
                // Not there yet, but further. Never fall back behind this.
                let start = self.engine.space_start(self.given.at)?;
                self.engine.settle(&start)?;
                self.engine
                    .space
                    .checkpoint(&format!("before step {}", self.step.id))?;
                self.engine.record.event(
                    "kept",
                    json!({"passed":now.tally.passed,"failing":now.tally.red.len()}),
                );
                result += "\nMore tests pass than before. This change is kept.";
                self.base = now.clone();
                self.engine.kept = Some(now.clone());
            }
        }
        self.state = self.engine.space.state()?;
        Ok(result)
    }

    /// Whether the step is solved: done, no worse than before, and no fault found.
    pub(super) async fn finished(&mut self, pick: &Trial, result: &mut String) -> Result<bool> {
        let Given { proof, before, .. } = self.given;
        let now = &self.now;
        let done = if proof {
            now.ok && !self.changes.is_empty()
        } else {
            pick.call.tool == "done"
        };
        if !done {
            return Ok(false);
        }
        let worse =
            !now.ok && (before.ok || now.failing.zip(before.failing).is_some_and(|(a, b)| a > b));
        if worse {
            *result = format!(
                "Not done. Before your change this did not fail: {}",
                now.cause
            );
            return Ok(false);
        }
        // Checks that prove a step need no second opinion, unless one was
        // asked for.
        let strict = self.engine.job.strict;
        let wanted = !proof || strict || self.engine.roles.contains_key("reviewer");
        let bug = if self.reviewed || !wanted {
            None
        } else {
            self.engine.review(&self.step).await?
        };
        // A second opinion may send unproven work back once.
        let Some(bug) = bug.filter(|_| !proof || strict) else {
            return Ok(true);
        };
        self.reviewed = true;
        *result =
            format!("A reviewer found a fault: {bug}\nFix it, or finish if the reviewer is wrong.");
        Ok(false)
    }

    /// What solved the step. A single change goes with the prompt that led to it.
    pub(super) fn solved(self, prompt: Prompt, pick: Trial) -> Solved {
        let (prompt, raw) = match self.first {
            Some(first) if self.changes.len() == 1 => first,
            _ => (prompt, pick.raw),
        };
        Solved {
            calls: self.changes,
            prompt,
            raw,
        }
    }

    /// What later prompts tell of this turn, in full or in a line.
    pub(super) fn write_down(&mut self, pick: &Trial, result: String) {
        self.turns.push(Turn {
            call: written(&pick.call),
            short: format!(
                "{} {}: {}",
                pick.call.tool,
                about(&pick.call),
                result.lines().next().unwrap_or("")
            ),
            result,
        });
    }

    /// Whether to give up. A turn that led nowhere may also start the work over.
    fn stuck(&mut self, pick: &Trial, repeated: Option<Stuck>) -> Result<bool> {
        let now = &self.now;
        let failed = !now.ok && !now.signature.is_empty() && self.given.proof;
        let failure = (failed && pick.outcome.changed.is_some()).then_some(now.signature.as_str());
        let stuck = self.watch.after(&self.state, failure).or(repeated);
        self.must_edit = false;
        let Some(kind) = stuck else {
            return Ok(false);
        };
        self.engine.record.event("stuck", json!({"why":kind.why()}));
        self.pivot = Some(kind.pivot().into());
        self.dead_ends += 1;
        if self.dead_ends > 3 {
            return Ok(true);
        }
        self.must_edit = kind == Stuck::Idle;
        if matches!(kind, Stuck::Same | Stuck::Circle) {
            self.start_over(kind)?;
        }
        Ok(false)
    }

    /// Drop the noise and start from clean files.
    fn start_over(&mut self, kind: Stuck) -> Result<()> {
        let start = self.engine.space_start(self.given.at)?;
        self.engine.back(&start)?;
        self.changes.clear();
        self.turns.clear();
        self.now = self.base.clone();
        self.engine.kit.log = self.now.log.clone();
        self.state = self.engine.space.state()?;
        self.watch.back(&self.state);
        self.first = None;
        self.pivot = Some(format!(
            "{}\nTried without success: {}. The files are back as they were.",
            kind.pivot(),
            self.idea
        ));
        Ok(())
    }

    /// What the next attempt is told about this one.
    fn out_of_turns(self) -> String {
        self.lost.extend(self.first);
        let end = if self.now.ok {
            "it was never finished"
        } else {
            self.now.cause.lines().next().unwrap_or("")
        };
        format!("{} → {end}", self.idea)
    }
}

/// What a call is about, for people and for later prompts.
fn about(call: &Call) -> String {
    call.args
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "path" | "text" | "command" | "address"))
        .filter_map(|(_, v)| v.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a call is meant to change a file.
pub(super) fn changes(call: &Call) -> bool {
    matches!(
        call.tool.as_str(),
        "edit_file" | "write_file" | "write_files"
    )
}

/// A call as one line, equal for equal calls.
fn written(call: &Call) -> String {
    json!({"tool":call.tool,"args":call.args}).to_string()
}

/// How good a trial is compared with where the turn began.
pub(super) fn worth(trial: &Trial, before: &Standing) -> i64 {
    let Some(now) = &trial.standing else {
        return if trial.outcome.ok { 40 } else { 0 };
    };
    if now.ok {
        return 1000;
    }
    if mended(before, now) {
        let fewer = before.tally.red.len().saturating_sub(now.tally.red.len());
        return 400 + fewer.min(99) as i64;
    }
    if now.passed != before.passed {
        // Another check fails now: a later one is progress, an earlier one not.
        return if now.passed > before.passed { 300 } else { 30 };
    }
    let rise = now.failing.zip(before.failing).map_or(0, |(now, was)| {
        now.min(1 << 20) as i64 - was.min(1 << 20) as i64
    });
    // Damage is worse than no effect. Fewer failures may only mean that the
    // tests do not load any more, so what is known of each test counts first.
    if before.tally.known {
        if !now.tally.known {
            return 30;
        }
        if !now.tally.broken(&before.tally).is_empty() {
            return 49 - rise.clamp(0, 9);
        }
        let loads = |c: &Case| c.whole && now.tally.case(&c.id).is_none();
        if before.tally.red.iter().any(loads) {
            return 100;
        }
    } else if rise < 0 {
        return 100 - rise * 10;
    }
    if rise > 0 {
        50 - rise.min(9)
    } else if now.signature != before.signature {
        90
    } else {
        50
    }
}

/// `search::mended`, for how the checks stand.
fn mended(was: &Standing, now: &Standing) -> bool {
    search::mended((&was.tally, was.failing), (&now.tally, now.failing))
}

/// After two changes that did not land, ask for the other form: a code block
/// instead of a tool call, or the other way around.
fn swap_form(missed: usize, other: bool) -> (usize, bool) {
    if missed >= 2 {
        (0, !other)
    } else {
        (missed, other)
    }
}
