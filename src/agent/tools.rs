//! What a model may do. It sees three to five of these at a time, those that
//! make sense now. Limits are enforced here and never only asked for.
use super::{
    atlas::Atlas,
    cage::{words, Cage},
    egress::Gate,
    format::{Call, Fields, Kind},
    space::{inside, secretive, Space},
    trim, Result,
};
use std::{
    collections::{BTreeSet, HashSet},
    fs,
    path::Path,
};

pub struct Tool {
    pub name: &'static str,
    pub fields: Fields,
    pub line: &'static str,
}

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "edit_file",
        fields: &[
            ("path", Kind::Text),
            ("find", Kind::Text),
            ("replace", Kind::Text),
        ],
        line: "change part of a file. find is copied exactly from the file and appears once in it",
    },
    Tool {
        name: "write_file",
        fields: &[("path", Kind::Text), ("content", Kind::Text)],
        line: "write a file. For an existing file, write out each function you change in full",
    },
    Tool {
        name: "read_file",
        fields: &[("path", Kind::Text), ("line", Kind::MaybeNumber)],
        line: "show a file, or the part around a line",
    },
    Tool {
        name: "search",
        fields: &[("text", Kind::Text)],
        line: "find a name or text in all files",
    },
    Tool {
        name: "read_log",
        fields: &[("text", Kind::Maybe), ("line", Kind::MaybeNumber)],
        line: "show more of the last check's output, around a text or line",
    },
    Tool {
        name: "run_code",
        fields: &[("code", Kind::Text)],
        line: "run Python to compute something. Print the result. It cannot see the project",
    },
    Tool {
        name: "run",
        fields: &[("command", Kind::Text)],
        line: "run one of the allowed commands",
    },
    Tool {
        name: "fetch",
        fields: &[("address", Kind::Text)],
        line: "read a page from an allowed host",
    },
    Tool {
        name: "note",
        fields: &[("text", Kind::Text)],
        line: "keep a short note for later turns",
    },
    Tool {
        name: "done",
        fields: &[("summary", Kind::Maybe)],
        line: "say that this step is complete",
    },
];

pub fn tool(name: &str) -> &'static Tool {
    TOOLS.iter().find(|t| t.name == name).expect("a known tool")
}

/// What is going on, as far as the choice of tools is concerned.
#[derive(Default)]
pub struct Moment {
    pub changed: bool,
    pub clipped_log: bool,
    pub may_finish: bool,
    /// The files the step is about are small and the model copies badly.
    pub rewrite: bool,
    pub new_file: bool,
    pub must_edit: bool,
    /// Every file that matters is in the prompt already.
    pub all_shown: bool,
    pub figures: bool,
    pub most: usize,
}

pub struct Kit<'a> {
    pub space: &'a Space,
    pub cage: &'a Cage,
    pub gate: &'a Gate,
    pub atlas: Atlas,
    /// Files and folders that may change. Empty means all.
    pub only: Vec<String>,
    /// Files that may not: tests, and what the checks run.
    pub fixed: Vec<String>,
    pub notes: Vec<String>,
    pub log: String,
    cells: String,
    printed: String,
}

pub struct Outcome {
    pub ok: bool,
    pub text: String,
    /// The file that changed.
    pub changed: Option<String>,
}

pub const SAME_FILE: &str = "That is what the file holds already.";
pub const CUT_OFF: &str = "The reply was cut off.\nWrite only the function that changes.";

/// Whether `new` defines all that `old` does, so that it stands in its place.
fn again(old: &str, new: &str) -> bool {
    let names = |text: &str| -> HashSet<String> {
        let list = super::atlas::outline(text);
        list.into_iter().map(|s| s.name).collect()
    };
    let old = names(old);
    !old.is_empty() && old.is_subset(&names(new))
}

fn said(text: impl Into<String>) -> Outcome {
    Outcome {
        ok: true,
        text: text.into(),
        changed: None,
    }
}

fn refused(text: impl Into<String>) -> Outcome {
    Outcome {
        ok: false,
        text: text.into(),
        changed: None,
    }
}

pub fn is_test(path: &str) -> bool {
    let lower = path.to_lowercase();
    let name = lower.rsplit('/').next().unwrap_or("");
    let stem = name.split('.').next().unwrap_or("");
    lower.split('/').rev().skip(1).any(|d| {
        matches!(
            d,
            "test" | "tests" | "__tests__" | "spec" | "specs" | "testdata" | "fixtures"
        )
    }) || stem == "conftest"
        || stem == "tests"
        || stem.starts_with("test_")
        || stem.ends_with("_test")
        || stem.ends_with("_spec")
        || name.contains(".test.")
        || name.contains(".spec.")
}

/// Each file with the code that is meant for it, and the file that the end of
/// the reply is in.
type Placed = (Vec<(String, String)>, Option<String>);

impl<'a> Kit<'a> {
    pub fn new(space: &'a Space, cage: &'a Cage, gate: &'a Gate, atlas: Atlas) -> Self {
        Self {
            space,
            cage,
            gate,
            atlas,
            only: Vec::new(),
            fixed: Vec::new(),
            notes: Vec::new(),
            log: String::new(),
            cells: String::new(),
            printed: String::new(),
        }
    }

    /// The tools on offer now.
    pub fn surface(&self, now: &Moment) -> Vec<&'static Tool> {
        let mut names = Vec::new();
        if now.may_finish {
            names.push("done");
        }
        names.push(if now.rewrite || now.new_file {
            "write_file"
        } else {
            "edit_file"
        });
        if !now.must_edit {
            if now.clipped_log {
                names.push("read_log");
            }
            if !now.all_shown {
                names.extend(["read_file", "search"]);
            }
            if !self.cage.allow.is_empty() {
                names.push("run");
            }
            if !self.gate.rules.is_empty() {
                names.push("fetch");
            }
            if now.figures {
                names.push("run_code");
            }
            if now.new_file || now.rewrite {
                names.push("edit_file");
            }
            if !now.all_shown {
                names.push("note");
            }
        }
        names.truncate(now.most.clamp(3, 5));
        names.into_iter().map(tool).collect()
    }

    fn writable(&self, path: &str) -> std::result::Result<String, String> {
        let path = inside(path).ok_or("Use a path inside the project, such as src/main.py.")?;
        if secretive(&path) {
            return Err(format!("{path} may hold secrets and is not available."));
        }
        let under = |list: &[String]| {
            list.iter()
                .any(|p| path == *p || path.starts_with(&format!("{}/", p.trim_end_matches('/'))))
        };
        if !self.only.is_empty() && !under(&self.only) {
            return Err(format!(
                "{path} may not change in this run.\nYou may change: {}.",
                self.only.join(", ")
            ));
        }
        if self.fixed.contains(&path) {
            return Err(format!(
                "{path} defines what is right and may not change.\nChange the code it tests."
            ));
        }
        // A link must not lead out of the workspace.
        let mut at = self.space.tree.clone();
        for part in Path::new(&path).components() {
            at.push(part);
            if fs::symlink_metadata(&at).is_ok_and(|m| m.is_symlink()) {
                return Err(format!(
                    "{path} is a link to somewhere else and may not change."
                ));
            }
        }
        Ok(path)
    }

    pub fn may_change(&self, path: &str) -> bool {
        self.writable(path).is_ok()
    }

    /// The nearest real path to a wrong one.
    fn near(&self, path: &str) -> String {
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut near: Vec<(usize, &str)> = self
            .atlas
            .pages
            .iter()
            .map(|p| {
                (
                    super::format::distance(p.path.rsplit('/').next().unwrap_or(""), name),
                    p.path.as_str(),
                )
            })
            .filter(|(d, _)| *d <= 3)
            .collect();
        near.sort();
        let near: Vec<&str> = near.into_iter().take(3).map(|n| n.1).collect();
        if near.is_empty() {
            format!("There is no file {path}.")
        } else {
            format!(
                "There is no file {path}.\nDid you mean {}?",
                near.join(" or ")
            )
        }
    }

    pub fn act(&mut self, call: &Call, focus: &str, room: usize) -> Outcome {
        match call.tool.as_str() {
            "read_file" => {
                let path = inside(call.text("path")).unwrap_or_default();
                match self.atlas.view(&path, focus, call.number("line"), room) {
                    Some(text) => said(text),
                    None => refused(self.near(&path)),
                }
            }
            "search" => match self.atlas.search(call.text("text")) {
                Ok(text) => said(trim::clip(&text, room).text),
                Err(hint) => refused(hint),
            },
            "edit_file" => self.edit(call.text("path"), call.text("find"), call.text("replace")),
            "write_file" => self.write(call.text("path"), call.text("content")),
            "write_files" => self.write_all(call),
            "read_log" => {
                let lines: Vec<&str> = self.log.lines().collect();
                let text = call.text("text").to_lowercase();
                let at = call
                    .number("line")
                    .map(|n| n.saturating_sub(1))
                    .or_else(|| {
                        (!text.is_empty())
                            .then(|| lines.iter().position(|l| l.to_lowercase().contains(&text)))
                            .flatten()
                    });
                let Some(at) = at.filter(|a| *a < lines.len()) else {
                    return refused(format!(
                        "The log has {} lines and that is not in it.",
                        lines.len()
                    ));
                };
                let part = lines[at.saturating_sub(10)..(at + 30).min(lines.len())].join("\n");
                said(trim::clip(&part, room).text)
            }
            "run_code" => self.compute(call.text("code"), room),
            "run" => match self.cage.permitted(call.text("command")) {
                Err(hint) => refused(hint),
                Ok(argv) => match self.cage.run(&argv, &self.space.tree) {
                    Err(why) => refused(why.to_string()),
                    Ok(out) => Outcome {
                        ok: out.ok(),
                        text: trim::clip(&out.output, room).text,
                        changed: None,
                    },
                },
            },
            "fetch" => match self.gate.fetch(call.text("address"), &self.cage.secrets) {
                Ok(text) => said(trim::clip(&text, room).text),
                Err(hint) => refused(hint),
            },
            "note" => {
                let note: String = call.text("text").chars().take(300).collect();
                self.notes.push(note);
                if self.notes.len() > 5 {
                    self.notes.remove(0);
                }
                said("Noted.")
            }
            _ => said(""),
        }
    }

    /// Exact computing in the built-in Python. Earlier cells stay defined.
    fn compute(&mut self, code: &str, room: usize) -> Outcome {
        // The last line shows that the program got to its end.
        let whole = format!("{}{}\n", self.cells, code.trim_end());
        let plan = crate::harness::plan(&format!("/python\n{whole}print('~')"));
        let printed = plan
            .answer
            .as_deref()
            .filter(|_| plan.route != "python-error" && whole.len() < 20_000);
        let Some(printed) = printed.and_then(|t| t.trim_end().strip_suffix('~')) else {
            return refused(
                "That code failed or cannot run here.\nUse plain Python without files or packages.",
            );
        };
        let printed = printed.trim_end();
        let new = printed
            .strip_prefix(self.printed.as_str())
            .unwrap_or(printed)
            .trim_start_matches('\n')
            .to_owned();
        self.cells = whole;
        self.printed = printed.into();
        if new.is_empty() {
            said("It ran and printed nothing. Use print().")
        } else {
            said(trim::clip(&new, room).text)
        }
    }

    /// Several files from one reply. All of them, or none.
    fn write_all(&mut self, call: &Call) -> Outcome {
        let old: Vec<(String, Option<String>)> = call
            .args
            .keys()
            .map(|p| (p.clone(), self.atlas.page(p).map(|page| page.text.clone())))
            .collect();
        let (mut said, mut changed) = (Vec::new(), None);
        for (path, content) in &call.args {
            let done = self.write(path, content.as_str().unwrap_or(""));
            if !done.ok && done.text == SAME_FILE {
                continue;
            }
            if !done.ok {
                for (path, text) in old {
                    let at = self.space.tree.join(&path);
                    let _ = text.map_or_else(|| fs::remove_file(&at), |text| fs::write(&at, text));
                    self.atlas.refresh(&self.space.tree, &path);
                }
                return refused(format!("{path}: {}", done.text));
            }
            changed = changed.or(done.changed);
            said.push(done.text);
        }
        if changed.is_none() {
            return refused(SAME_FILE);
        }
        Outcome {
            ok: true,
            text: said.join("\n"),
            changed,
        }
    }

    /// The file a reply means by a name: its path, or a name without the
    /// folder that only one of the open or new files has.
    pub fn file(&self, name: &str, focus: &[String], new: &[String]) -> Option<String> {
        if self.atlas.page(name).is_some() || new.iter().any(|n| n == name) {
            return Some(name.into());
        }
        let end = format!("/{name}");
        let mut found = focus.iter().chain(new).filter(|f| f.ends_with(&end));
        let first = found.next()?;
        found.all(|f| f == first).then(|| first.clone())
    }

    /// Turn code blocks into file changes. A block belongs to the file it
    /// names, or to the files that define its functions.
    pub fn from_blocks(
        &self,
        blocks: &[(Option<String>, String)],
        focus: &[String],
        new: &[String],
    ) -> std::result::Result<Call, String> {
        self.call_of(self.placed(blocks, focus, new)?, false)
    }

    /// The same for a reply that was cut off inside of its last block. The
    /// last definition begun there is not whole, and neither is a new file.
    pub fn from_cut(
        &self,
        blocks: &[(Option<String>, String)],
        focus: &[String],
        new: &[String],
    ) -> std::result::Result<Call, String> {
        self.call_of(self.placed(blocks, focus, new)?, true)
    }

    /// Each file with the code that is meant for it, and the file that the end
    /// of the last block is in.
    fn placed(
        &self,
        blocks: &[(Option<String>, String)],
        focus: &[String],
        new: &[String],
    ) -> std::result::Result<Placed, String> {
        let mut parts: Vec<(String, String)> = Vec::new();
        let mut end = None;
        let mut put = |path: &str, text: &str| {
            end = Some(path.to_owned());
            match parts.iter_mut().find(|p| p.0 == path) {
                // A draft, and further down the file as it should be.
                Some(part) if again(&part.1, text) => part.1 = text.into(),
                Some(part) => part.1 += &format!("\n{text}"),
                None => parts.push((path.into(), text.into())),
            }
        };
        let open = |p: &String| self.may_change(p);
        for (name, body) in blocks {
            if let Some(path) = name.as_ref().and_then(|n| self.file(n, focus, new)) {
                put(&path, body);
                continue;
            }
            let lines: Vec<&str> = body.lines().collect();
            let list = super::atlas::outline(body);
            let outer: Vec<_> = list
                .iter()
                .filter(|s| !list.iter().any(|o| o.from < s.from && s.to <= o.to))
                .collect();
            let owner = |name: &str| {
                let has = |p: &&super::atlas::Page| {
                    open(&p.path) && p.symbols.iter().any(|s| s.name == name)
                };
                focus
                    .iter()
                    .filter_map(|f| self.atlas.page(f))
                    .find(has)
                    .or_else(|| self.atlas.pages.iter().find(has))
                    .map(|p| p.path.clone())
            };
            let mut owners: Vec<Option<String>> = outer.iter().map(|s| owner(&s.name)).collect();
            // The tests, shown once more beside the code, are not part of it.
            if blocks.len() > 1 && owners.iter().all(Option::is_none) && self.shows_tests(body) {
                continue;
            }
            // Many classes have an `__init__`. One file that has all of the
            // names is meant before several that have some.
            let all = |f: &&String| {
                let has = |name: &str| {
                    let page = self.atlas.page(f);
                    page.is_some_and(|p| p.symbols.iter().any(|s| s.name == name))
                };
                let mut known = outer.iter().zip(&owners).filter(|(_, o)| o.is_some());
                open(f) && known.all(|(s, _)| has(&s.name))
            };
            let fits: Vec<String> = focus.iter().filter(all).cloned().collect();
            if let Some(one) = fits.first() {
                for owner in owners.iter_mut().flatten() {
                    owner.clone_from(one);
                }
            }
            // A method without its class may belong to several of them.
            let near = if fits.is_empty() { focus } else { &fits };
            for (s, owner) in outer.iter().zip(&mut owners) {
                let mut homes: Vec<(&String, bool)> = Vec::new();
                for path in near.iter().filter(|p| open(p)) {
                    let page = self.atlas.page(path);
                    let named = page.and_then(|p| super::atlas::bare_method(&p.text, body, s.from));
                    if let Some(named) = named.filter(|_| !homes.iter().any(|h| h.0 == path)) {
                        homes.push((path, named));
                    }
                }
                if homes.len() < 2 || !homes.iter().any(|h| Some(h.0) == owner.as_ref()) {
                    continue;
                }
                let mut said = homes.iter().filter(|h| h.1);
                let (Some(one), None) = (said.next(), said.next()) else {
                    let paths: Vec<&str> = homes.iter().map(|h| h.0.as_str()).collect();
                    return Err(format!(
                        "{} is a method in {}.\nWrite it again below the line of its class.",
                        s.name,
                        paths.join(" and in ")
                    ));
                };
                *owner = Some(one.0.clone());
            }
            let main = owners
                .iter()
                .flatten()
                .next()
                .cloned()
                .filter(|_| new.is_empty() || owners.iter().all(Option::is_some))
                .or_else(|| new.first().cloned())
                .or_else(|| focus.iter().find(|f| open(f)).cloned());
            let Some(main) = main else { continue };
            if owners.iter().all(|o| o.as_ref().is_none_or(|o| *o == main)) {
                put(&main, body);
                continue;
            }
            // One block for several files.
            for (s, owner) in outer.iter().zip(owners) {
                put(
                    &owner.unwrap_or_else(|| main.clone()),
                    &(lines[s.from - 1..s.to].join("\n") + "\n"),
                );
            }
        }
        Ok((parts, end))
    }

    /// Whether most lines of a block stand in one file that may not change.
    fn shows_tests(&self, body: &str) -> bool {
        let full = |l: &&str| l.chars().filter(|c| c.is_alphanumeric()).count() > 3;
        let lines: Vec<&str> = body.lines().map(str::trim).filter(full).collect();
        let mut pages = self.atlas.pages.iter();
        !lines.is_empty()
            && pages.any(|p| {
                let held: HashSet<&str> = p.text.lines().map(str::trim).collect();
                !self.may_change(&p.path)
                    && lines.iter().filter(|l| held.contains(*l)).count() * 2 > lines.len()
            })
    }

    /// The call that writes these parts. `cut` says that the reply has no end.
    fn call_of(&self, (placed, end): Placed, cut: bool) -> std::result::Result<Call, String> {
        let mut parts: Vec<(String, String)> = Vec::new();
        for (path, text) in placed {
            let cut = cut && end.as_ref() == Some(&path);
            let prose = super::format::is_prose(&path);
            // Before anything is put together, or lines could come in twice.
            let shown = self.atlas.page(&path).map_or("", |p| p.text.as_str());
            let text = filled(&text, shown)
                .map_err(|gap| format!("The file has a gap: {gap}\nWrite out every line."))?;
            let old = self.atlas.page(&path).filter(|_| !prose);
            let fitted = match old {
                _ if !self.may_change(&path) => continue,
                Some(page) => super::atlas::fit(&page.text, &text, cut)?
                    .filter(|new| !cut || new.trim_end() != page.text.trim_end()),
                None => None,
            };
            match fitted {
                Some(whole) => parts.push((path, whole)),
                None if cut => {}
                None => parts.push((path, text)),
            }
        }
        // What is left of a cut reply may be only what the files hold already.
        let same = |(path, text): &(String, String)| {
            let old = self.atlas.page(path).map(|p| p.text.as_str());
            old.is_some_and(|old| {
                old == text || super::atlas::splice(old, text).is_some_and(|new| new.0 == old)
            })
        };
        if cut && parts.iter().all(same) {
            return Err(CUT_OFF.into());
        }
        match parts.len() {
            0 => Err(
                "There was no code to use.\nWrite the changed functions in one ``` block.".into(),
            ),
            1 => {
                let (path, content) = parts.remove(0);
                let args = serde_json::json!({"path":path,"content":content});
                Ok(Call {
                    tool: "write_file".into(),
                    args: args.as_object().cloned().unwrap_or_default(),
                })
            }
            _ => Ok(Call {
                tool: "write_files".into(),
                args: parts.into_iter().map(|(p, c)| (p, c.into())).collect(),
            }),
        }
    }

    fn write(&mut self, path: &str, content: &str) -> Outcome {
        let path = match self.writable(path) {
            Ok(path) => path,
            Err(hint) => return refused(hint),
        };
        let old = self.atlas.page(&path).map(|p| p.text.clone());
        let mut content = unfenced(content).to_owned();
        if !content.ends_with('\n') {
            content.push('\n');
        }
        content = match filled(&content, old.as_deref().unwrap_or("")) {
            Ok(whole) => whole,
            Err(gap) => {
                return refused(format!("The file has a gap: {gap}\nWrite out every line."))
            }
        };
        if let Some(gap) = placeholder(&content, old.as_deref().unwrap_or("")) {
            return refused(format!("The file has a gap: {gap}\nWrite out every line."));
        }
        let mut kept = String::new();
        let joined = old
            .as_deref()
            .map_or(Ok(None), |old| super::atlas::joined(old, &content));
        let joined = match joined {
            Ok(joined) => joined,
            Err(hint) => return refused(hint),
        };
        if let Some((whole, names)) = joined {
            content = whole;
            let outer: Vec<&str> = names
                .iter()
                .map(String::as_str)
                .filter(|n| !n.contains('.'))
                .take(6)
                .collect();
            kept = format!(
                " Only the definitions you wrote changed. The rest was kept{}.",
                if outer.is_empty() {
                    String::new()
                } else {
                    format!(": {}", outer.join(", "))
                }
            );
        }
        if let Some(old) = &old {
            if *old == content {
                return refused(SAME_FILE);
            }
            let (was, now) = (old.lines().count(), content.lines().count());
            if was > 30 && now * 5 < was * 2 {
                return refused(format!(
                    "That would drop {} of {was} lines.\nUse edit_file to change a part.",
                    was - now
                ));
            }
        }
        let mut done = self.put(&path, old.as_deref(), &content, None);
        if done.ok {
            done.text += &kept;
        }
        done
    }

    fn edit(&mut self, path: &str, find: &str, replace: &str) -> Outcome {
        let path = match self.writable(path) {
            Ok(path) => path,
            Err(hint) => return refused(hint),
        };
        let Some(old) = self.atlas.page(&path).map(|p| p.text.clone()) else {
            return if find.trim().is_empty() {
                self.write(&path, replace)
            } else {
                refused(self.near(&path))
            };
        };
        if find == replace {
            return refused("find and replace are the same, so nothing would change.");
        }
        match place(&old, find, replace) {
            Err(hint) => refused(hint),
            Ok(new) if new == old => refused("That edit changes nothing."),
            Ok(new) => {
                let gap = placeholder(replace, &old).or_else(|| {
                    replace
                        .lines()
                        .find(|l| hidden(l).is_some())
                        .map(str::to_owned)
                });
                if let Some(gap) = gap {
                    return refused(format!(
                        "The new text has a gap: {gap}\nWrite out every line."
                    ));
                }
                let at = old
                    .bytes()
                    .zip(new.bytes())
                    .take_while(|(a, b)| a == b)
                    .count();
                let line = old[..old.floor_char_boundary(at)].lines().count().max(1);
                self.put(&path, Some(&old), &new, Some(line))
            }
        }
    }

    /// Write a file, unless that breaks its syntax.
    /// Add an import that a check found missing, in the file that changed or
    /// one the failure names.
    pub fn supply(&mut self, changed: Option<&str>, log: &str) -> Option<String> {
        for name in super::supply::missing(log) {
            let named = self.atlas.pages.iter().map(|p| p.path.as_str());
            let named = named.filter(|p| log.contains(p) && !is_test(p) && self.may_change(p));
            let paths: Vec<String> = changed.into_iter().chain(named).map(Into::into).collect();
            for path in paths {
                let Some((line, text)) = super::supply::import(&self.atlas, &path, &name) else {
                    continue;
                };
                let old = self.atlas.page(&path).map(|p| p.text.clone());
                if self.put(&path, old.as_deref(), &text, None).ok {
                    return Some(format!("{path}: {line}"));
                }
            }
        }
        None
    }

    fn put(&mut self, path: &str, old: Option<&str>, new: &str, line: Option<usize>) -> Outcome {
        let at = self.space.tree.join(path);
        let write = |text: &str| -> Result<()> {
            fs::create_dir_all(at.parent().ok_or("no folder")?)?;
            Ok(fs::write(&at, text)?)
        };
        if let Err(why) = write(new) {
            return refused(format!("{path} could not be written: {why}"));
        }
        if let Some(why) = self.broken(path) {
            // A file that was broken before may take several edits to mend.
            let _ = old.map(write);
            let before = old.and_then(|_| self.broken(path));
            if before.is_none() {
                if old.is_none() {
                    let _ = fs::remove_file(&at);
                }
                return refused(format!(
                    "Not saved, because the file would no longer parse.\n{why}"
                ));
            }
            let _ = write(new);
        }
        self.atlas.refresh(&self.space.tree, path);
        let text = match line {
            Some(line) => format!("Changed {path} at line {line}."),
            None => format!("Wrote {path}, {} lines.", new.lines().count()),
        };
        Outcome {
            ok: true,
            text,
            changed: Some(path.into()),
        }
    }

    /// A syntax error in a file, where the language can be parsed cheaply.
    fn broken(&self, path: &str) -> Option<String> {
        let argv: Vec<&str> = match path.rsplit('.').next()? {
            "json" => {
                let text = fs::read_to_string(self.space.tree.join(path)).ok()?;
                return serde_json::from_str::<serde_json::Value>(&text).err().map(|e| format!("{path}: {e}"));
            }
            "py" => vec!["python3", "-I", "-c", "import ast,sys\ntry: ast.parse(open(sys.argv[1],encoding='utf8').read())\nexcept SyntaxError as e: print(f'SyntaxError: {e.msg}, line {e.lineno}: {(e.text or str()).strip()}')", path],
            "js" | "mjs" | "cjs" => vec!["node", "--check", path],
            _ => return None,
        };
        let argv: Vec<String> = argv.into_iter().map(String::from).collect();
        let out = self.cage.run(&argv, &self.space.tree).ok()?;
        out.output
            .lines()
            .rev()
            .find(|l| l.contains("SyntaxError"))
            .map(|l| l.trim().chars().take(200).collect())
    }
}

/// A reply that wraps a whole file in a code fence.
fn unfenced(text: &str) -> &str {
    let inner = text.trim();
    let Some(rest) = inner.strip_prefix("```") else {
        return text;
    };
    let Some(body) = rest.split_once('\n').map(|p| p.1) else {
        return text;
    };
    // A bare line of backticks further in ends the first block, so the file
    // only begins with a block of its own.
    let Some(body) = body.trim_end().strip_suffix("```") else {
        return text;
    };
    let mut marks = body.lines().map(str::trim).filter(|l| l.starts_with("```"));
    if marks.next() == Some("```") {
        return text;
    }
    body
}

/// The lines that `[lines 3-9 not shown]` stands for, as a prompt says it of a
/// long file.
fn hidden(line: &str) -> Option<(usize, usize)> {
    let range = line
        .trim()
        .strip_prefix("[lines ")?
        .strip_suffix(" not shown]")?;
    let (from, to) = range.split_once('-')?;
    Some((from.parse().ok()?, to.parse().ok()?))
}

/// A text in which the lines that the prompt left out are back in their
/// place. The mark may stand within a function, so it cannot just go. Marks
/// that do not fit the file are a gap, and the first one is the error.
fn filled(new: &str, old: &str) -> std::result::Result<String, String> {
    if !new.lines().any(|l| hidden(l).is_some()) {
        return Ok(new.to_owned());
    }
    let lines: Vec<&str> = old.lines().collect();
    let (mut out, mut last) = (String::with_capacity(old.len()), 0);
    for line in new.lines() {
        if let Some((from, to)) = hidden(line) {
            if from <= last || to < from || to > lines.len() {
                return Err(line.trim().to_owned());
            }
            for line in &lines[from - 1..to] {
                out += line;
                out.push('\n');
            }
            last = to;
        } else {
            out += line;
            out.push('\n');
        }
    }
    Ok(out)
}

/// "… rest of the code …" in place of the code.
fn placeholder(new: &str, old: &str) -> Option<String> {
    new.lines()
        .map(str::trim)
        .find(|l| {
            let bare = l
                .trim_start_matches(['#', '/', '*', '<', '!', '-', ' ', '(', '['])
                .to_lowercase();
            let gap = l.len() < 90
                && l.starts_with(['#', '/', '<', '.', '(', '[', '*'])
                && (bare.starts_with("...")
                    || bare.starts_with('…')
                    || bare.ends_with("...")
                    || bare.ends_with('…'));
            let words = [
                "rest of",
                "existing code",
                "remaining code",
                "same as before",
                "unchanged",
                "other code",
                "your code here",
            ];
            gap && words.iter().any(|w| bare.contains(w)) && !old.contains(*l)
        })
        .map(String::from)
}

/// Where a text stands that is in a file more than once, ready to be copied
/// together with its neighbors.
fn several(source: &str, starts: Vec<usize>, rows: usize) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let names = super::atlas::symbols(source);
    let mut out = format!(
        "find appears {} times. Copy one of these places, with the lines around it:",
        starts.len()
    );
    for at in starts.iter().take(4) {
        let owner = names
            .iter()
            .rev()
            .find(|s| s.kind == "fn" && s.from <= at + 1 && at < &s.to);
        out += &match owner {
            Some(s) => format!("\nIn {}:\n", s.name),
            None => format!("\nLine {}:\n", at + 1),
        };
        let end = (at + rows.clamp(1, 6) + 1).min(lines.len());
        out += &lines[at.saturating_sub(1)..end].join("\n");
    }
    out
}

/// Replace the one place `find` stands for. Whole lines may differ in
/// indentation or trailing space. The replacement is shifted to fit.
fn place(source: &str, find: &str, replace: &str) -> std::result::Result<String, String> {
    if find.trim().is_empty() {
        return Err("find is empty.\nCopy the lines to change from the file.".into());
    }
    match source.matches(find).count() {
        1 => return Ok(source.replacen(find, replace, 1)),
        0 => {}
        _ => {
            let starts = source
                .match_indices(find)
                .map(|(at, _)| source[..at].matches('\n').count());
            return Err(several(source, starts.collect(), find.lines().count()));
        }
    }
    let source_lines: Vec<&str> = source.lines().collect();
    // Line numbers copied along with the text.
    let numbered = |text: &str| {
        let strip = |l: &str| {
            let rest = l
                .trim_start()
                .trim_start_matches(|c: char| c.is_ascii_digit());
            let had = rest.len() < l.trim_start().len();
            had.then(|| {
                rest.strip_prefix([':', '|', '\t'])
                    .map(|r| r.strip_prefix(' ').unwrap_or(r).to_owned())
            })
            .flatten()
        };
        text.lines()
            .map(strip)
            .collect::<Option<Vec<_>>>()
            .map(|l| l.join("\n"))
    };
    let clean = numbered(find);
    let (find, replace) = match &clean {
        Some(find) => (
            find.as_str(),
            numbered(replace).unwrap_or_else(|| replace.into()),
        ),
        None => (find, replace.to_owned()),
    };
    let wanted: Vec<&str> = find.trim_matches('\n').lines().collect();
    // Brackets escaped as in a pattern.
    let bare = |t: &str| {
        let mut out = String::new();
        let mut chars = t.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\\' || !chars.peek().is_some_and(|n| "()[]{}.*+?|^$".contains(*n)) {
                out.push(c);
            }
        }
        out
    };
    if find.contains('\\') && source.matches(&bare(find)).count() == 1 {
        return Ok(source.replacen(&bare(find), &bare(&replace), 1));
    }
    let same = |test: &dyn Fn(&str, &str) -> bool| -> Vec<usize> {
        if wanted.len() > source_lines.len() {
            return Vec::new();
        }
        (0..=source_lines.len() - wanted.len())
            .filter(|at| {
                wanted
                    .iter()
                    .zip(&source_lines[*at..])
                    .all(|(a, b)| test(a, b))
            })
            .collect()
    };
    let mut found = same(&|a, b| a.trim_end() == b.trim_end());
    if found.is_empty() {
        found = same(&|a, b| a.split_whitespace().eq(b.split_whitespace()));
    }
    let at = match found[..] {
        [at] => at,
        [] => {
            let first = wanted
                .iter()
                .find(|l| !l.trim().is_empty())
                .unwrap_or(&"")
                .trim();
            let score = |l: &str| {
                let (a, b) = (super::atlas::words(first), super::atlas::words(l));
                a.intersection(&b).count() * 100 / a.union(&b).count().max(1)
            };
            let best = source_lines
                .iter()
                .enumerate()
                .max_by_key(|(at, l)| (score(l), std::cmp::Reverse(*at)));
            return Err(match best.filter(|(_, l)| score(l) > 0) {
                Some((at, _)) => format!(
                    "find is not in the file. The closest place reads:\n{}",
                    source_lines[at..(at + wanted.len().clamp(1, 6)).min(source_lines.len())]
                        .join("\n")
                ),
                None => "find is not in the file.\nCopy the lines exactly as shown.".into(),
            });
        }
        _ => return Err(several(source, found, wanted.len())),
    };
    let lead = |l: &str| l[..l.len() - l.trim_start().len()].to_owned();
    let row = wanted
        .iter()
        .position(|l| !l.trim().is_empty())
        .unwrap_or(0);
    let (given, real) = (lead(wanted[row]), lead(source_lines[at + row]));
    let shifted: Vec<String> = replace
        .trim_matches('\n')
        .lines()
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else if let Some(rest) = l.strip_prefix(given.as_str()) {
                format!("{real}{rest}")
            } else {
                format!("{real}{}", l.trim_start())
            }
        })
        .collect();
    let mut out: Vec<&str> = source_lines[..at].to_vec();
    if !replace.trim().is_empty() {
        out.extend(shifted.iter().map(String::as_str));
    }
    out.extend(&source_lines[at + wanted.len()..]);
    let mut text = out.join("\n");
    if source.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

/// Files a check command names, which must not be edited to make it pass.
pub fn fixed(checks: &[String], paths: &[String], allow_tests: bool) -> Vec<String> {
    let named: BTreeSet<String> = checks
        .iter()
        .filter_map(|c| words(c))
        .flatten()
        .filter_map(|w| inside(&w))
        .collect();
    let config = |p: &str| {
        matches!(
            p,
            "Makefile" | "tox.ini" | "pytest.ini" | "jest.config.js" | "vitest.config.ts"
        )
    };
    paths
        .iter()
        .filter(|p| named.contains(*p) || !allow_tests && (is_test(p) || config(p)))
        .cloned()
        .collect()
}

/// Changes a person should look at before they reach the project.
pub fn risks(diff: &str, changed: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let removed = diff
        .lines()
        .filter(|l| l.starts_with("deleted file mode"))
        .count();
    if removed > 0 {
        out.push(format!(
            "deletes {removed} file{}",
            if removed == 1 { "" } else { "s" }
        ));
    }
    if diff
        .lines()
        .any(|l| l == "new file mode 100755" || l == "new mode 100755")
    {
        out.push("makes a file executable".into());
    }
    for path in changed {
        let name = path.rsplit('/').next().unwrap_or(path);
        let why =
            if path.starts_with(".github/") || matches!(name, ".gitlab-ci.yml" | "Jenkinsfile") {
                "changes the build pipeline"
            } else if matches!(
                name,
                "package.json"
                    | "Cargo.toml"
                    | "pyproject.toml"
                    | "requirements.txt"
                    | "go.mod"
                    | "setup.py"
                    | "build.rs"
                    | "Dockerfile"
                    | "Makefile"
            ) {
                "changes dependencies or build steps"
            } else if name.starts_with('.') || name.ends_with(".sh") || name.ends_with(".ps1") {
                "changes a script or hidden setting"
            } else {
                continue;
            };
        out.push(format!("{why}: {path}"));
    }
    let lost = diff
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("---"))
        .count();
    if lost > 200 {
        out.push(format!("removes {lost} lines"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{cage, space::tests::Scratch};
    use serde_json::json;

    fn call(value: serde_json::Value) -> Call {
        let mut args = value.as_object().unwrap().clone();
        let tool = args
            .shift_remove("tool")
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned();
        Call { tool, args }
    }

    #[test]
    fn an_edit_finds_its_one_place() {
        let src = "def f(x):\n    if x:\n        return 1\n    return 2\n";
        assert_eq!(
            place(src, "return 1", "return 9").unwrap(),
            src.replace("return 1", "return 9")
        );
        // Wrong indentation, shifted back.
        assert_eq!(
            place(src, "if x:\n    return 1", "if not x:\n    return 1").unwrap(),
            src.replace("if x", "if not x")
        );
        assert_eq!(
            place(
                src,
                "2: if x:\n3:     return 1",
                "2: if y:\n3:     return 1"
            )
            .unwrap(),
            src.replace("if x", "if y")
        );
        assert_eq!(
            place(src, "    return 2  \n", "").unwrap(),
            "def f(x):\n    if x:\n        return 1\n"
        );
        assert!(place(src, "return", "x")
            .unwrap_err()
            .contains("appears 2 times"));
        let hint = place(src, "def f(y):", "x").unwrap_err();
        assert!(hint.contains("def f(x):"), "{hint}");
        assert!(place(src, " ", "x").is_err());
        assert_eq!(
            place(src, "def f\\(x\\):", "def f(x, y):").unwrap(),
            src.replace("f(x)", "f(x, y)")
        );
    }

    #[test]
    fn limits_are_enforced_in_code() {
        let s = Scratch::new();
        s.file("src/a.py", "x = 1\n");
        s.file("src/b.json", "{}\n");
        s.file("tests/test_a.py", "import a\n");
        s.file("big.txt", &"line\n".repeat(100));
        s.file(".env", "K=longsecret1\n");
        let space = s.space();
        let cage = cage::tests::cage(cage::Kind::Off);
        let gate = Gate::default();
        let paths = vec![
            "src/a.py".into(),
            "src/b.json".into(),
            "tests/test_a.py".into(),
            "big.txt".into(),
        ];
        let mut kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &paths));
        kit.fixed = fixed(&["python3 -m pytest tests".into()], &paths, false);
        let mut go = |v: serde_json::Value| kit.act(&call(v), "", 1000);
        for (v, part) in [
            (
                json!({"tool":"edit_file","path":"tests/test_a.py","find":"import a","replace":""}),
                "defines what is right",
            ),
            (
                json!({"tool":"write_file","path":"../x","content":"y"}),
                "inside the project",
            ),
            (
                json!({"tool":"write_file","path":".env","content":"y"}),
                "secrets",
            ),
            (
                json!({"tool":"write_file","path":"src/b.json","content":"{"}),
                "no longer parse",
            ),
            (
                json!({"tool":"write_file","path":"big.txt","content":"line"}),
                "drop 99 of 100",
            ),
            (
                json!({"tool":"write_file","path":"src/a.py","content":"x = 2\n# ... rest of the code ..."}),
                "gap",
            ),
            (
                json!({"tool":"edit_file","path":"src/aa.py","find":"x","replace":"y"}),
                "Did you mean src/a.py?",
            ),
            (json!({"tool":"run","command":"rm -rf ."}), "not allowed"),
            (
                json!({"tool":"fetch","address":"https://example.org"}),
                "no network",
            ),
        ] {
            let got = go(v);
            assert!(
                !got.ok && got.changed.is_none() && got.text.contains(part),
                "{}",
                got.text
            );
        }
        assert_eq!(
            fs::read_to_string(space.tree.join("src/b.json")).unwrap(),
            "{}\n"
        );
        let got =
            go(json!({"tool":"edit_file","path":"src/a.py","find":"x = 1","replace":"x = 2"}));
        assert_eq!(got.changed.as_deref(), Some("src/a.py"), "{}", got.text);
        assert!(go(json!({"tool":"read_file","path":"src/a.py"}))
            .text
            .contains("x = 2"));
        kit.only = vec!["src".into()];
        assert!(kit.writable("big.txt").is_err() && kit.writable("src/new.py").is_ok());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/tmp", space.tree.join("src/out")).unwrap();
            assert!(kit.writable("src/out/x").unwrap_err().contains("link"));
        }
    }

    #[test]
    fn code_blocks_find_their_files() {
        let s = Scratch::new();
        s.file(
            "money.py",
            "SIGN = \"e\"\n\ndef show(x):\n    return SIGN\n",
        );
        s.file(
            "bill.py",
            "from money import show\n\ndef bill(x):\n    return show(x)\n",
        );
        s.file("tests/test_a.py", "class Test:\n    pass\n");
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let paths: Vec<String> = ["bill.py", "money.py", "tests/test_a.py"]
            .map(String::from)
            .into();
        let mut kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &paths));
        kit.fixed = vec!["tests/test_a.py".into()];
        let both = [(
            None,
            "def show(x, c):\n    return c\n\ndef bill(x, c):\n    return show(x, c)\n".to_owned(),
        )];
        let call = kit.from_blocks(&both, &["bill.py".into()], &[]).unwrap();
        assert_eq!(call.tool, "write_files");
        assert!(kit.act(&call, "", 500).ok);
        assert_eq!(
            fs::read_to_string(space.tree.join("money.py")).unwrap(),
            "SIGN = \"e\"\n\ndef show(x, c):\n    return c\n"
        );
        assert_eq!(
            fs::read_to_string(space.tree.join("bill.py")).unwrap(),
            "from money import show\n\ndef bill(x, c):\n    return show(x, c)\n"
        );
        let new = kit
            .from_blocks(
                &[(None, "def median(v):\n    pass\n".into())],
                &["bill.py".into()],
                &["stats.py".into()],
            )
            .unwrap();
        assert_eq!(new.text("path"), "stats.py");
        assert!(kit
            .from_blocks(
                &[(Some("tests/test_a.py".into()), "x\n".into())],
                &["bill.py".into()],
                &[]
            )
            .is_err());
        let broken = Call {
            tool: "write_files".into(),
            args: json!({"money.py":"def show(x):\n    return 5\n","../x":"1"})
                .as_object()
                .unwrap()
                .clone(),
        };
        assert!(!kit.act(&broken, "", 500).ok);
        assert!(
            !fs::read_to_string(space.tree.join("money.py"))
                .unwrap()
                .contains('5'),
            "all or none"
        );
    }

    #[test]
    fn a_later_version_replaces_a_draft_and_shown_tests_are_left_out() {
        let s = Scratch::new();
        let test = "import unittest\nfrom bill import due\n\nclass Test(unittest.TestCase):\n    def test_due(self):\n        self.assertEqual(due(2), 4)\n";
        s.file("bill.py", "def due(x):\n    return x\n");
        s.file("tests/test_a.py", test);
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let paths = ["bill.py", "tests/test_a.py"].map(String::from);
        let mut kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &paths));
        kit.fixed = vec!["tests/test_a.py".into()];
        let holds = |blocks: &[(Option<&str>, &str)]| {
            let own = |(n, t): &(Option<&str>, &str)| (n.map(String::from), t.to_string());
            let blocks: Vec<_> = blocks.iter().map(own).collect();
            let call = kit.from_blocks(&blocks, &["bill.py".into()], &[]).unwrap();
            call.text("content").to_owned()
        };
        let (draft, last) = (
            "def due(x):\n    return x + 2\n",
            "def due(x):\n    return x * 2\n",
        );
        let name = Some("bill.py");
        assert_eq!(holds(&[(name, draft), (name, last)]), last);
        assert_eq!(holds(&[(None, draft), (None, last)]), last);
        assert_eq!(holds(&[(None, last), (None, test)]), last);
        // What only adds to the code above it is kept with it.
        let more = "def total(x):\n    return due(x) + 1\n";
        let both = holds(&[(name, last), (name, more)]);
        assert!(both.contains("x * 2") && both.contains("def total"));
    }

    /// A file, a reply and what the file holds after it.
    fn reply(path: &str, old: &str, text: &str, cut: bool) -> std::result::Result<String, String> {
        let s = Scratch::new();
        s.file(path, old);
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let focus = vec![path.to_owned()];
        let mut kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &focus));
        let blocks = [(None, text.to_owned())];
        let call = if cut {
            kit.from_cut(&blocks, &focus, &[])
        } else {
            kit.from_blocks(&blocks, &focus, &[])
        }?;
        let done = kit.act(&call, "", 500);
        assert!(done.ok, "{}", done.text);
        Ok(fs::read_to_string(space.tree.join(path)).unwrap())
    }

    const READER: &str = "class Reader:\n    \"\"\"Words, one by one.\"\"\"\n    size = 3\n\n    @timed\n    def next(self):\n        return 1\n\n    def back(self):\n        return 2\n\nLIMIT = 3\n";

    #[test]
    fn a_bare_method_goes_back_into_its_class() {
        let go = |old: &str, text: &str| reply("a.py", old, text, false).unwrap();
        for text in [
            "def back(self):\n    return 7\n",
            "    def back(self):\n        return 7\n",
        ] {
            assert_eq!(go(READER, text), READER.replace("return 2", "return 7"));
        }
        // The only method of a class, and the inside of a string.
        let one = "class Note:\n    mark = 1\n    def text(self):\n        return ''\n";
        assert_eq!(
            go(one, "def text(self):\n    return \"\"\"a\nb\n    c\"\"\"\n"),
            one.replace("return ''", "return \"\"\"a\nb\n    c\"\"\"")
        );
        // A new method goes along with one that has a place.
        assert_eq!(
            go(
                READER,
                "def back(self):\n    return self.far()\n\ndef far(self):\n    return 7\n"
            ),
            READER.replace(
                "return 2\n",
                "return self.far()\n\n    def far(self):\n        return 7\n"
            )
        );
        let js = "class Reader {\n  constructor(a) {\n    this.a = a;\n  }\n\n  next(n) {\n    return n;\n  }\n}\n\nmodule.exports = { Reader };\n// end\n";
        for head in ["next(n)", "function next(n)"] {
            let text = format!("{head} {{\n  return n + 1;\n}}\n");
            assert_eq!(
                reply("a.js", js, &text, false).unwrap(),
                js.replace("return n;", "return n + 1;")
            );
        }
    }

    #[test]
    fn a_script_method_with_a_function_as_default_is_replaced() {
        for head in [
            "pop(now, ready = () => true)",
            "pop(now, ready = (a, b) => a > b)",
            "async pop(now = f(1), { ready = () => true } = {})",
            "pop(now, sep = ';')",
        ] {
            let old = format!(
                "class Queue {{\n  constructor() {{\n    this.all = [];\n  }}\n\n  {head} {{\n    return 1;\n  }}\n\n  size() {{\n    return 0;\n  }}\n}}\n\nmodule.exports = {{ Queue }};\n"
            );
            let want = old.replace("return 1;", "return 2;");
            let bare = format!("{head} {{\n  return 2;\n}}\n");
            assert_eq!(reply("a.js", &old, &bare, false).unwrap(), want, "{head}");
            // The class around it, with the other methods left out.
            let part = format!("class Queue {{\n  {head} {{\n    return 2;\n  }}\n}}\n");
            assert_eq!(reply("a.js", &old, &part, false).unwrap(), want, "{head}");
        }
    }

    #[test]
    fn an_arrow_function_with_a_call_as_default_is_replaced() {
        let old = "const pick = (a, now = Date.now(), ok = () => true) => {\n  return 1;\n};\n\nconst rest = 2;\nmodule.exports = { pick, rest };\n";
        let part = "const pick = (a, now = Date.now(), ok = () => true) => {\n  return 2;\n};\n";
        let want = old.replace("return 1;", "return 2;");
        assert_eq!(reply("a.js", old, part, false).unwrap(), want);
    }

    #[test]
    fn lines_that_were_not_shown_come_back() {
        let old = "import re\n\n\ndef a(x):\n    x += 1\n    x += 2\n    return x\n\n\ndef b():\n    return 1\n\n\ndef c():\n    return 3\n";
        // The first mark hides a part of a function.
        let text = "[lines 1-3 not shown]\ndef a(x):\n[lines 5-6 not shown]\n    return x\n\n\ndef b():\n    return 2\n[lines 12-15 not shown]\n";
        let want = old.replace("return 1", "return 2");
        assert_eq!(filled(text, old).unwrap(), want);
        assert_eq!(reply("a.py", old, text, false).unwrap(), want);
        for wrong in [
            "[lines 5-3 not shown]\n",
            "[lines 0-3 not shown]\n",
            "[lines 9-16 not shown]\n",
            "[lines 5-6 not shown]\n[lines 2-3 not shown]\n",
        ] {
            let text = format!("def b():\n    return 2\n{wrong}");
            assert!(filled(&text, old).is_err(), "{wrong}");
            // Refused before it gets to the file.
            assert!(reply("a.py", old, &text, false).is_err(), "{wrong}");
        }
        assert_eq!(filled("x = [1]\n", old).unwrap(), "x = [1]\n");
        // A mark in a class, around a method that changed.
        let class = "class A:\n    def a(self):\n        return 1\n\n    def b(self):\n        return 2\n\n    def c(self):\n        return 3\n";
        let text = "class A:\n[lines 2-4 not shown]\n    def b(self):\n        return 7\n[lines 7-9 not shown]\n";
        assert_eq!(
            reply("a.py", class, text, false).unwrap(),
            class.replace("return 2", "return 7")
        );
    }

    #[test]
    fn only_the_fence_around_a_whole_file_is_taken_off() {
        let own = "```sh\nnpm test\n```\nThen\n```sh\nnpm start\n```\n";
        assert_eq!(unfenced(own), own);
        assert_eq!(unfenced("```python\nx = 1\n```\n"), "x = 1\n");
        let doc = "# Use\n```sh\nnpm test\n```\n";
        assert_eq!(unfenced(&format!("```markdown\n{doc}```")), doc);
    }

    #[test]
    fn a_call_that_takes_a_function_is_no_method() {
        let text = "describe('x', () => {\n  it('a > b', function () {\n    run(1);\n  });\n  each((a) => a > 1, function (b) {\n    run(b);\n  });\n});\n";
        let found = crate::agent::atlas::outline(text);
        assert!(
            found.is_empty(),
            "{:?}",
            found.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_method_of_two_classes_is_not_placed_by_guess() {
        let two = format!(
            "{READER}\n\nclass Writer:\n    def next(self):\n        return 1\n\n\ndef free(x):\n    return x\n"
        );
        let bare = "def next(self):\n    return 7\n";
        let hint = reply("a.py", &two, bare, false).unwrap_err();
        assert_eq!(
            hint,
            "next is a method of Reader and of Writer.\nWrite it again below the line of its class."
        );
        // The block may say which one.
        let (front, back) = two.split_at(two.find("class Writer").unwrap());
        let want = format!("{front}{}", back.replace("return 1", "return 7"));
        for head in ["# Writer\n", "class Writer:\n"] {
            let got = reply("a.py", &two, &format!("{head}{bare}"), false).unwrap();
            assert_eq!(got, want);
        }
        // A function of that name comes first.
        let free = format!("{READER}\n\ndef back(self):\n    return 1\n");
        let got = reply("a.py", &free, "def back(self):\n    return 7\n", false).unwrap();
        assert_eq!(
            got,
            free.replace("return 1\n", "return 7\n")
                .replacen("return 7", "return 1", 1)
        );
    }

    #[test]
    fn a_cut_reply_gives_only_what_is_whole() {
        let old = "import os\n\n\ndef a(x):\n    return 1\n\n\ndef b(x):\n    y = 2\n    return y\n\n\nprint(a(1))\n";
        let go = |text: &str| reply("a.py", old, text, true);
        // The half one would parse, and the end of the file did not come.
        assert_eq!(
            go("import os\nimport re\n\n\ndef a(x):\n    return 7\n\n\n@timed\ndef b(x):\n    y = 3\n").unwrap(),
            format!("import re\n{}", old.replace("return 1", "return 7"))
        );
        for nothing in [
            "def a(x):\n    return 7\n",
            "import re\n",
            "def a(x):\n    return 1\n\n\ndef b(x):\n    y = 3\n",
            // Words of a string that has no end are no code.
            "def a(x):\n    \"\"\"Take\nclass of x\n",
            "def a(x):\n    def in_a():\n        return 1\n    y = 3\n",
        ] {
            assert_eq!(go(nothing).unwrap_err(), CUT_OFF, "{nothing}");
        }
        assert_eq!(
            go("def c(x):\n    return 3\n\n\ndef a(x):\n    y = 3\n").unwrap(),
            format!("{old}\n\ndef c(x):\n    return 3\n")
        );
        // In a class, with its line and without.
        let want = READER.replace("return 1", "return 7");
        for text in [
            "class Reader:\n    def next(self):\n        return 7\n\n    def back(self):\n        x = 1\n",
            "def next(self):\n    return 7\n\ndef back(self):\n    x = 1\n",
        ] {
            assert_eq!(reply("a.py", READER, text, true).unwrap(), want);
        }
        assert_eq!(
            go("class New:\n    def a(self):\n        return 1\n\n    def b(self):\n        x\n")
                .unwrap(),
            format!("{old}\n\nclass New:\n    def a(self):\n        return 1\n")
        );
    }

    #[test]
    fn a_new_file_that_was_cut_is_refused_as_a_whole() {
        let s = Scratch::new();
        s.file("a.py", "def a():\n    return 1\n");
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let focus = vec!["a.py".to_owned()];
        let kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &focus));
        let new = ["new.py".to_owned()];
        let part = |name: &str, n: u8| {
            let text = format!("def a():\n    return {n}\n\n\ndef b():\n    x\n");
            (Some(name.to_owned()), text)
        };
        let cut = |blocks: &[_]| kit.from_cut(blocks, &focus, &new);
        assert_eq!(cut(&[part("new.py", 1)]).unwrap_err(), CUT_OFF);
        // What came whole before it is used.
        let call = cut(&[part("a.py", 7), part("new.py", 1)]).unwrap();
        assert_eq!(call.text("path"), "a.py");
        assert!(
            call.text("content").contains("def b"),
            "this one has its end"
        );
    }

    /// The same for a text with fences and several files. What each holds, or
    /// the hint of the refusal.
    fn answer(
        files: &[(&str, &str)],
        text: &str,
        cut: bool,
    ) -> std::result::Result<Vec<String>, String> {
        let s = Scratch::new();
        files.iter().for_each(|f| s.file(f.0, f.1));
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let focus: Vec<String> = files.iter().map(|f| f.0.to_owned()).collect();
        let mut kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &focus));
        let known = |path: &str| kit.file(path, &focus, &[]).is_some();
        let (blocks, open) = super::super::format::parts_and_end(text, &known);
        let call = if cut && open {
            kit.from_cut(&blocks, &focus, &[])
        } else {
            kit.from_blocks(&blocks, &focus, &[])
        }?;
        let done = kit.act(&call, "", 500);
        if !done.ok {
            return Err(done.text);
        }
        let read = |f: &(&str, &str)| fs::read_to_string(space.tree.join(f.0)).unwrap();
        Ok(files.iter().map(read).collect())
    }

    fn one(path: &str, old: &str, text: &str) -> std::result::Result<String, String> {
        answer(&[(path, old)], &format!("```\n{text}\n```"), false).map(|mut all| all.remove(0))
    }

    #[test]
    fn a_getter_and_a_setter_are_two_functions() {
        let js = "export class A {\n  get size() {\n    return 1;\n  }\n\n  set size(v) {\n    this.v = v;\n  }\n}\n";
        let set = "set size(v) {\n  this.v = v + 1;\n}";
        let want = js.replace("= v;", "= v + 1;");
        assert_eq!(one("a.js", js, set).unwrap(), want);
        let class = format!("class A {{\n  {}\n}}", set.replace('\n', "\n  "));
        assert_eq!(one("a.js", js, &class).unwrap(), want);
        assert_eq!(
            one("a.js", js, "get size() {\n  return 7;\n}").unwrap(),
            js.replace("return 1", "return 7")
        );
        // A setter that is new does not take the place of the getter.
        let only = "class A {\n  get size() {\n    return 1;\n  }\n}\n";
        assert_eq!(
            one("a.js", only, &class).unwrap(),
            only.replace(
                "1;\n  }\n",
                "1;\n  }\n\n  set size(v) {\n    this.v = v + 1;\n  }\n"
            )
        );
        let py = "import os\n\n\nclass A:\n    @property\n    def x(self):\n        return self._x\n\n    @x.setter\n    def x(self, v):\n        self._x = v\n\n\ndef g():\n    return 1\n";
        let get = py.replace("return self._x", "return 7");
        let set = py.replace("= v", "= v + 1");
        for (part, want) in [
            ("def x(self):\n    return 7", &get),
            ("def x(self, v):\n    self._x = v + 1", &set),
            ("@x.setter\ndef x(self, v):\n    self._x = v + 1", &set),
            (
                "class A:\n    @property\n    def x(self):\n        return 7",
                &get,
            ),
            (
                "class A:\n    def x(self, v):\n        self._x = v + 1",
                &set,
            ),
        ] {
            assert_eq!(&one("a.py", py, part).unwrap(), want, "{part}");
        }
        let only = "import os\n\n\nclass A:\n    @property\n    def x(self):\n        return 1\n";
        let set = "    @x.setter\n    def x(self, v):\n        pass\n";
        assert_eq!(
            one("a.py", only, &format!("class A:\n{set}")).unwrap(),
            format!("{only}\n{set}")
        );
    }

    #[test]
    fn a_function_beside_the_written_class_is_no_method_of_it() {
        let js = "class Cart {\n  total() {\n    return 0;\n  }\n\n  show() {\n    return this.total();\n  }\n}\n\nmodule.exports = { Cart };\n";
        let free = "function total(items) {\n  return items.length;\n}\n";
        let part =
            format!("{free}\nclass Cart {{\n  show() {{\n    return total(this.items);\n  }}\n}}");
        assert_eq!(
            one("a.js", js, &part).unwrap(),
            format!(
                "{}\n\n{free}",
                js.replace("this.total()", "total(this.items)")
            )
        );
        let py = "class A:\n    def run(self):\n        return 1\n\n    def go(self):\n        return self.run()\n";
        let part =
            "class A:\n    def go(self):\n        return run(self)\n\n\ndef run(self):\n    return 7";
        assert_eq!(
            one("a.py", py, part).unwrap(),
            format!(
                "{}\n\ndef run(self):\n    return 7\n",
                py.replace("self.run()", "run(self)")
            )
        );
    }

    #[test]
    fn a_call_that_takes_a_function_is_no_definition() {
        for (first, name) in [
            (
                "register('a', function (x) {",
                "register('b', function (x) {",
            ),
            ("on('a)', function () {", "on('b)', function () {"),
            ("setTimeout(function () {", "setTimeout(function () {"),
        ] {
            let old = format!("const r = 1;\n\n{first}\n  one(1);\n}});\n\n{name}\n  one(2);\n}});\n\nfunction y(q) {{\n  return q;\n}}\n\nfunction z(q) {{\n  return q;\n}}\n");
            let call = format!("```js\n{name}\n  one(9);\n}});\n\n");
            let half = format!("{call}function z(q) {{\n  ret");
            assert_eq!(answer(&[("a.js", &old)], &half, true).unwrap_err(), CUT_OFF);
            let more =
                format!("{call}function y(q) {{\n  return 7;\n}}\n\nfunction z(q) {{\n  ret");
            assert_eq!(
                answer(&[("a.js", &old)], &more, true).unwrap(),
                [old.replacen("return q", "return 7", 1)]
            );
        }
    }

    #[test]
    fn of_a_function_given_twice_the_last_one_counts() {
        let want = READER.replace("return 2", "return 7");
        let class = |n: u8| format!("class Reader:\n    def back(self):\n        return {n}");
        let bare = |n: u8| format!("def back(self):\n    return {n}");
        let twice = |write: &dyn Fn(u8) -> String| {
            let (before, after) = (write(2), write(7));
            format!("Before:\n```python\n{before}\n```\nAfter:\n```python\n{after}\n```")
        };
        for text in [twice(&class), twice(&bare)] {
            assert_eq!(answer(&[("a.py", READER)], &text, false).unwrap(), [&*want]);
        }
        // Each block has another method: both count.
        let two = "```python\nclass Reader:\n    def next(self):\n        return 8\n```\n```python\nclass Reader:\n    def back(self):\n        return 7\n```";
        assert_eq!(
            answer(&[("a.py", READER)], two, false).unwrap(),
            [want.replace("return 1", "return 8")]
        );
        // Two that differ in more than their body may both be meant.
        let hint = one(
            "a.py",
            READER,
            "@one\ndef back(self):\n    return 1\n\n@two\ndef back(self):\n    return 2",
        )
        .unwrap_err();
        assert!(hint.ends_with("each of them once."), "{hint}");
    }

    #[test]
    fn a_method_that_no_class_has_does_not_become_the_file() {
        let hint = one("a.py", READER, "def far(self):\n    return 7").unwrap_err();
        assert!(
            hint.ends_with("Write it again below the line of its class."),
            "{hint}"
        );
        let fixed = "class A:\n    @staticmethod\n    def run(x):\n        return 1\n\n    def go(self):\n        return 2\n";
        assert_eq!(
            one("a.py", fixed, "def run(x):\n    return 7").unwrap(),
            fixed.replace("return 1", "return 7")
        );
    }

    #[test]
    fn a_bare_method_of_two_files_is_not_placed_by_guess() {
        let class = |name: &str| {
            format!("class {name}:\n    k = 1\n    def run(self):\n        return 1\n")
        };
        let (a, b) = (class("A"), class("B"));
        let files = [("a.py", &*a), ("b.py", &*b)];
        let go = |head: &str| {
            let text = format!("```python\n{head}def run(self):\n    return 7\n```");
            answer(&files, &text, false)
        };
        assert_eq!(
            go("").unwrap_err(),
            "run is a method in a.py and in b.py.\nWrite it again below the line of its class."
        );
        let want = b.replace("return 1", "return 7");
        for head in ["# b.py\n", "# B\n", "class B:\n"] {
            assert_eq!(go(head).unwrap(), [a.clone(), want.clone()], "{head}");
        }
    }

    #[test]
    fn an_import_or_a_decorator_may_take_several_lines() {
        let old = "import os\n\n\ndef a(x):\n    return 1\n\n\ndef b(x):\n    return 2\n";
        let import = "from math import (  # both (\n    floor,\n    ceil,\n)\n";
        let whole = format!("{import}\n\ndef a(x):\n    return floor(x)\n");
        let want = format!("{import}{}", old.replace("return 1", "return floor(x)"));
        assert_eq!(one("a.py", old, &whole).unwrap(), want);
        let half = format!("```python\n{whole}\n\n@route(\n    1,\n)\ndef b(x):\n    y");
        assert_eq!(answer(&[("a.py", old)], &half, true).unwrap(), [want]);
        let class = "class N:\n    def a(self):\n        return 7\n";
        let half = format!(
            "```python\n{class}\n    @route(\n        1,\n    )\n    def b(self):\n        y"
        );
        assert_eq!(
            answer(&[("a.py", old)], &half, true).unwrap(),
            [format!("{old}\n\n{class}")]
        );
        let js = "const b = 1;\n\nfunction a() {\n  return b;\n}\n";
        let part = "const {\n  c,\n  d,\n} = require('./c');\n\nfunction a() {\n  return c(d);\n}";
        assert_eq!(
            one("a.js", js, part).unwrap(),
            format!(
                "const {{\n  c,\n  d,\n}} = require('./c');\n{}",
                js.replace("return b", "return c(d)")
            )
        );
    }

    #[test]
    fn a_backtick_in_a_pattern_does_not_hide_a_heading() {
        let one = |name: &str| format!("function {name}(s) {{\n  return s;\n}}\n");
        let a = one("a") + "\n" + &one("b");
        let files = [("a.js", &*a), ("b.js", &one("c"))];
        let first = "function a(s) {\n  return s.replace(/[/`]/g, '');\n}\n";
        let second = "function c(s) {\n  return `${s}!`;\n}\n";
        let text = format!("```js\n// a.js\n{first}\n// b.js\n{second}```");
        assert_eq!(
            answer(&files, &text, false).unwrap(),
            [first.to_owned() + "\n" + &one("b"), second.to_owned()]
        );
    }

    #[test]
    fn a_file_that_stays_the_same_does_not_hide_a_change() {
        let s = Scratch::new();
        s.file("a.py", "def a():\n    return 1\n");
        s.file("b.py", "def b():\n    return 1\n");
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let paths = ["a.py".to_owned(), "b.py".to_owned()];
        let mut kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &paths));
        let both = |b: u8| {
            call(
                json!({"tool":"write_files","a.py":"def a():\n    return 1\n","b.py":format!("def b():\n    return {b}\n")}),
            )
        };
        let got = kit.act(&both(1), "", 500);
        assert!(!got.ok && got.text == SAME_FILE, "{}", got.text);
        let got = kit.act(&both(2), "", 500);
        assert_eq!(
            (got.ok, got.text.as_str(), got.changed.as_deref()),
            (true, "Wrote b.py, 2 lines.", Some("b.py"))
        );
    }

    #[test]
    fn a_block_belongs_to_the_file_that_has_all_its_names() {
        let s = Scratch::new();
        let class = |name: &str, method: &str| {
            format!("class {name}:\n    def __init__(self):\n        self.x = 1\n\n    def {method}(self):\n        return 1\n")
        };
        s.file("a.py", &class("A", "one"));
        s.file("b.py", &class("B", "two"));
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let paths = ["a.py".to_owned(), "b.py".to_owned()];
        let kit = Kit::new(&space, &cage, &gate, Atlas::scan(&space.tree, &paths));
        let text =
            "def __init__(self):\n    self.x = 7\n\ndef two(self):\n    return 1\n".to_owned();
        let call = kit.from_blocks(&[(None, text)], &paths, &[]).unwrap();
        assert_eq!(call.text("path"), "b.py");
        assert_eq!(
            call.text("content"),
            class("B", "two").replace("x = 1", "x = 7")
        );
    }

    #[test]
    fn code_cells_build_on_each_other() {
        let s = Scratch::new();
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let mut kit = Kit::new(&space, &cage, &gate, Atlas::default());
        assert_eq!(
            kit.compute("def sq(x):\n    return x * x\nprint(sq(12))", 500)
                .text,
            "144"
        );
        assert_eq!(kit.compute("print(sq(5) + 1)", 500).text, "26");
        let bad = kit.compute("print(nope)", 500);
        assert!(!bad.ok, "{}", bad.text);
        assert_eq!(kit.compute("print(sq(2))", 500).text, "4");
    }

    #[test]
    fn a_model_sees_at_most_five_tools() {
        let s = Scratch::new();
        let (space, cage, gate) = (
            s.space(),
            cage::tests::cage(cage::Kind::Off),
            Gate::default(),
        );
        let kit = Kit::new(&space, &cage, &gate, Atlas::default());
        let names = |m: Moment| kit.surface(&m).iter().map(|t| t.name).collect::<Vec<_>>();
        assert_eq!(
            names(Moment {
                most: 3,
                ..Moment::default()
            }),
            ["edit_file", "read_file", "search"]
        );
        assert_eq!(
            names(Moment {
                most: 9,
                may_finish: true,
                clipped_log: true,
                ..Moment::default()
            }),
            ["done", "edit_file", "read_log", "read_file", "search"]
        );
        assert_eq!(
            names(Moment {
                most: 5,
                must_edit: true,
                ..Moment::default()
            }),
            ["edit_file"]
        );
    }

    #[test]
    fn risky_changes_are_named() {
        let got = risks(
            "deleted file mode 100644\n",
            &[
                "a.py".into(),
                ".github/workflows/ci.yml".into(),
                "package.json".into(),
            ],
        );
        assert_eq!(got.len(), 3, "{got:?}");
        assert!(risks("+x\n", &["src/a.py".into()]).is_empty());
        for (path, yes) in [
            ("tests/a.py", true),
            ("src/test_a.py", true),
            ("a.test.ts", true),
            ("src/contest.py", false),
            ("src/latest.rs", false),
            ("pkg/a_test.go", true),
        ] {
            assert_eq!(is_test(path), yes, "{path}");
        }
    }
}
