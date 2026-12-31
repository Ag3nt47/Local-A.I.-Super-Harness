//! Which files and functions a step is about.
use super::{is_code, standing::Standing, Engine};
use crate::agent::{atlas::Page, backend::Backend, graph::Step, pattern, profile::Fit, tools};

/// Files a step may show, and how much text small ones may add up to.
pub(super) const FOCUS: usize = 5;
const ALONG: usize = 8000;

impl Engine<'_> {
    /// The function a change is most likely about: one the goal names, else one
    /// a failing check calls.
    pub(super) fn target(&self, goal: &str, digest: &str, focus: &[String]) -> Option<String> {
        let words = |text: &str| -> Vec<String> {
            let split = text.split(|c: char| !c.is_alphanumeric() && c != '_');
            split.map(str::to_owned).collect()
        };
        let open = focus.iter().filter(|f| self.kit.may_change(f));
        let pages: Vec<_> = open.filter_map(|f| self.kit.atlas.page(f)).collect();
        let known = |word: &String| {
            word.len() > 2
                && pages.iter().any(|p| {
                    p.symbols
                        .iter()
                        .any(|s| s.name == *word && s.kind != "value")
                })
        };
        let named = words(goal).into_iter().find(&known);
        named.or_else(|| words(digest).into_iter().find(&known))
    }

    /// Files the step names, or a failing import asks for, that do not exist.
    pub(super) fn unwritten(&self, step: &Step, now: &Standing) -> Vec<String> {
        static MODULE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| pattern(r"No module named '([\w.]+)'"));
        let mut out: Vec<String> = step.files.clone();
        // A step made from a test names its files. Its text quotes the request.
        let named = if step.tests.is_empty() {
            step.goal.as_str()
        } else {
            ""
        };
        for word in named.split_whitespace() {
            let word = word
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '/' && c != '_')
                .trim_end_matches('.');
            let code = [
                "py", "js", "ts", "tsx", "jsx", "mjs", "rs", "go", "java", "rb", "c", "h", "cpp",
                "css", "html", "json", "md", "toml", "yaml", "yml", "sh", "sql", "txt",
            ];
            if word
                .rsplit_once('.')
                .is_some_and(|(name, end)| !name.is_empty() && code.contains(&end))
            {
                out.push(word.into());
            }
        }
        if let Some(m) = MODULE.captures(&now.cause) {
            let path = format!("{}.py", m[1].replace('.', "/"));
            if !self.space.tree.join(m[1].replace('.', "/")).is_dir()
                && !out.iter().any(|o| o.ends_with(&path))
            {
                out.push(path);
            }
        }
        // A name without its folder may stand for a file that is there.
        let there = |p: &String| {
            self.kit
                .atlas
                .pages
                .iter()
                .any(|page| page.path == *p || page.path.ends_with(&format!("/{p}")))
        };
        let mut seen = std::collections::HashSet::new();
        out.retain(|p| !there(p) && self.kit.may_change(p) && seen.insert(p.clone()));
        out
    }

    /// Whether all code is small enough to stand at the front of each prompt.
    /// This is decided once per run: a server keeps what it has read only as
    /// long as the front does not move. Files may grow a little after that.
    pub(super) fn steady(&self, backend: &Backend, fit: &Fit) -> bool {
        let code = self.kit.atlas.pages.iter().filter(|p| is_code(p));
        let size: usize = code.map(|p| p.text.len()).sum();
        if size == 0 || !self.on("layout") {
            return false;
        }
        let budget = backend.chars(backend.window * fit.fill / 100);
        *self.steady.get_or_init(|| size < budget * 2 / 5) && size < budget * 3 / 5
    }

    /// Whether the prompt will hold every file the model could want to see.
    pub(super) fn all_shown(&self, focus: &[String], backend: &Backend, fit: &Fit) -> bool {
        if self.steady(backend, fit) {
            return true;
        }
        let size: usize = focus
            .iter()
            .filter_map(|f| self.kit.atlas.page(f))
            .map(|p| p.text.len())
            .sum();
        let hidden = self.kit.atlas.pages.iter().filter(|p| {
            !p.symbols.is_empty() && !tools::is_test(&p.path) && !focus.contains(&p.path)
        });
        size < backend.chars(backend.window * fit.fill / 100) * 2 / 5 && hidden.count() == 0
    }

    /// The files a tool can name, if they are few enough to list.
    pub(super) fn paths(&self, tool: &str, new: &[String]) -> Vec<String> {
        let all = self.kit.atlas.paths();
        let list: Vec<String> = match tool {
            "read_file" => all,
            "edit_file" => all.into_iter().filter(|p| self.kit.may_change(p)).collect(),
            // A new file may need a name nobody mentioned.
            "write_file" if !new.is_empty() => new
                .iter()
                .cloned()
                .chain(all.into_iter().filter(|p| self.kit.may_change(p)))
                .collect(),
            _ => Vec::new(),
        };
        if list.len() > 60 {
            Vec::new()
        } else {
            list
        }
    }

    /// The files a step is about: named, failing, or most related.
    pub(super) fn focus(&self, step: &Step, now: &Standing) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut add = |path: &str| {
            if !out.iter().any(|p| p == path) && self.kit.atlas.page(path).is_some() {
                out.push(path.into());
            }
        };
        step.files.iter().for_each(|f| add(f));
        if !step.tests.is_empty() {
            let code = |p: &&Page| !tools::is_test(&p.path) && self.kit.may_change(&p.path);
            for page in self.kit.atlas.pages.iter().filter(code) {
                if now.log.contains(page.path.as_str()) {
                    add(&page.path);
                }
            }
            if out.is_empty() {
                let about = format!("{}\n{}", step.goal, now.cause);
                let list = self.kit.atlas.related(&about);
                list.into_iter()
                    .filter(code)
                    .take(2)
                    .for_each(|p| out.push(p.path.clone()));
            }
            out.truncate(3);
            // The cause often sits in a file these rest on: a parser fails
            // because its tokenizer drops a character. Small ones come along.
            let mut size: usize = out
                .iter()
                .filter_map(|f| self.kit.atlas.page(f))
                .map(|p| p.text.len())
                .sum();
            let mut at = 0;
            while at < out.len() {
                for page in self.kit.atlas.imports(&out[at]) {
                    if out.len() < FOCUS
                        && size + page.text.len() <= ALONG
                        && !page.symbols.is_empty()
                        && !tools::is_test(&page.path)
                        && !out.contains(&page.path)
                    {
                        size += page.text.len();
                        out.push(page.path.clone());
                    }
                }
                at += 1;
            }
            return out;
        }
        for page in &self.kit.atlas.pages {
            if step.goal.contains(page.path.as_str())
                || page
                    .path
                    .rsplit('/')
                    .next()
                    .is_some_and(|n| n.len() > 4 && step.goal.contains(n))
            {
                add(&page.path);
            }
        }
        for page in self
            .kit
            .atlas
            .pages
            .iter()
            .filter(|p| now.log.contains(p.path.as_str()) && !tools::is_test(&p.path))
        {
            add(&page.path);
        }
        let about = format!("{}\n{}", step.goal, now.cause);
        for page in self
            .kit
            .atlas
            .related(&about)
            .into_iter()
            .take(2)
            .filter(|p| !tools::is_test(&p.path))
        {
            add(&page.path);
        }
        // A failing test shows what is expected.
        if let Some(test) = self
            .kit
            .atlas
            .pages
            .iter()
            .find(|p| tools::is_test(&p.path) && now.log.contains(p.path.as_str()))
        {
            if out.len() >= 2 {
                out.truncate(2);
            }
            out.push(test.path.clone());
        }
        out.truncate(3);
        out
    }
}
