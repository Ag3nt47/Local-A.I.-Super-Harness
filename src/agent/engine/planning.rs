//! From a goal to steps. A model plans only where nothing better is at hand.
use super::{model::Prompt, standing::Standing, Engine};
use crate::agent::{
    format,
    graph::{self, Graph},
    suite, tools, Result,
};
use serde_json::json;

const PLANNER: &str = "You plan changes to a project. Reply with JSON only.\n\
Split the goal into the fewest steps, each one change to one or two files.\n\
Name files from the list. needs holds the numbers of earlier steps that a step depends on.\n\
No steps for reading, testing, reviewing or documentation unless the goal asks for it.";

const CRITIC: &str = "You judge a plan that someone else wrote. Reply with JSON only.\n\
Score 0 to 10. Take points off for missing parts of the goal, wrong files, wrong order and needless steps.";

impl Engine<'_> {
    pub(super) async fn plan(&mut self, before: &Standing) -> Result<Graph> {
        let goal = self.job.goal.clone();
        if let Some(path) = &self.job.plan {
            return Graph::load(
                path,
                Some(&goal).filter(|g| !g.is_empty()).map(String::as_str),
            );
        }
        // Failing tests say what is missing better than any plan in words.
        if let Some(steps) = suite::plan(&goal, &before.tally, &self.kit.atlas) {
            return Ok(Graph { goal, steps });
        }
        if let Some(list) = Graph::listed(&goal) {
            return Ok(list);
        }
        let single = Graph::single(&goal);
        let (_, backend, fit) = self.pick(&["planner"]);
        // Splitting pays off only when there is something to split.
        let parts = goal
            .split(['.', ';', '\n'])
            .filter(|p| p.split_whitespace().count() > 3)
            .count();
        let joined = [" and ", " then ", " also ", ", and "]
            .iter()
            .filter(|w| goal.contains(*w))
            .count();
        if !(fit.plan || self.roles.contains_key("planner"))
            || parts + joined < 3
            || self.kit.atlas.pages.len() < 2
        {
            return Ok(single);
        }
        // A small project fits into one prompt as a whole. One step that sees
        // everything beats several that each see a part.
        let pages = self
            .kit
            .atlas
            .pages
            .iter()
            .filter(|p| !p.symbols.is_empty() && !tools::is_test(&p.path));
        let (many, size) = pages.fold((0, 0), |(n, size), p| (n + 1, size + p.text.len()));
        if !self.roles.contains_key("planner")
            && many <= 6
            && size < backend.chars(backend.window * fit.fill / 100) / 4
        {
            return Ok(single);
        }
        let map = self
            .kit
            .atlas
            .map(&goal, backend.chars(backend.window / 5), |_| true);
        let failing = if before.ok {
            String::new()
        } else {
            format!("\n# The checks fail now\n{}\n", before.cause)
        };
        let prompt = Prompt {
            system: PLANNER.into(),
            user: format!("# Files\n{map}{failing}\n# Goal\n{goal}"),
            ..Prompt::default()
        };
        let schema = graph::schema(6);
        let heats = [0.0, 0.5, 0.8];
        let mut plans: Vec<Graph> = Vec::new();
        let known = self.kit.atlas.paths();
        for heats in heats.chunks(backend.slots) {
            if self.used_up() {
                break;
            }
            for reply in self
                .sample(&backend, &prompt, Some(&schema), heats, 600)
                .await?
            {
                match format::value(&reply.text).and_then(|v| Graph::read(&goal, &v)) {
                    Ok(plan) if !plans.iter().any(|p| p.json() == plan.json()) => plans.push(plan),
                    Ok(_) => {}
                    Err(hint) => self.record.event("misread", json!({"hint":hint})),
                }
            }
        }
        plans.retain(|p| !p.one_file());
        // Weed out unsound plans, then let a fresh pass judge what is left.
        plans.sort_by_key(|p| graph::flaws(p, &known));
        plans.truncate(2);
        if plans.len() < 2 {
            return Ok(plans.pop().unwrap_or(single));
        }
        let (_, critic, _) = self.pick(&["reviewer", "planner"]);
        let schema = json!({"type":"object","required":["score","why"],"additionalProperties":false,"properties":{"score":{"type":"integer"},"why":{"type":"string"}}});
        let mut best = (i64::MIN, 0);
        for (at, plan) in plans.iter().enumerate() {
            let text = serde_json::to_string_pretty(&plan.json()["steps"])?;
            let prompt = Prompt {
                system: CRITIC.into(),
                user: format!("# Files\n{map}\n# Goal\n{goal}\n\n# Plan\n{text}"),
                ..Prompt::default()
            };
            let reply = self.ask(&critic, &prompt, Some(&schema), 0.0, 160).await?;
            let score = format::value(&reply.text)
                .ok()
                .and_then(|v| v["score"].as_i64())
                .unwrap_or(5)
                .clamp(0, 10);
            let score = score * 2 - graph::flaws(plan, &known) as i64;
            if score > best.0 {
                best = (score, at);
            }
        }
        self.record.event(
            "critic",
            json!({"chosen":best.1,"score":best.0,"plans":plans.len()}),
        );
        Ok(plans.swap_remove(best.1))
    }
}
