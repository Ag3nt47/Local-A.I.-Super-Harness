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
use std::{collections::BTreeSet, fs, path::Path};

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
            if !done.ok && !done.text.starts_with("That is what the file holds") {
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
        Outcome {
            ok: changed.is_some(),
            text: said.join("\n"),
            changed,
        }
    }

    /// Turn code blocks into file changes. A block belongs to the file it
    /// names, or to the files that define its functions.
    pub fn from_blocks(
        &self,
        blocks: &[(Option<String>, String)],
        focus: &[String],
        new: &[String],
    ) -> std::result::Result<Call, String> {
        let mut parts: Vec<(String, String)> = Vec::new();
        let mut put = |path: &str, text: &str| match parts.iter_mut().find(|p| p.0 == path) {
            Some(part) => part.1 += &format!("\n{text}"),
            None => parts.push((path.into(), text.into())),
        };
        let open = |p: &String| self.may_change(p);
        for (name, body) in blocks {
            let named = name.as_ref().filter(|n| {
                self.atlas.page(n).is_some()
                    || new.contains(n)
                    || n.contains('/')
                    || new.is_empty() && !focus.iter().any(|f| f.ends_with(n.as_str()))
            });
            let named = named.cloned().or_else(|| {
                focus
                    .iter()
                    .find(|f| name.as_ref().is_some_and(|n| f.ends_with(&format!("/{n}"))))
                    .cloned()
            });
            let known = |n: &String| self.atlas.page(n).is_some() || new.contains(n);
            if let Some(path) = named.filter(known) {
                if open(&path) {
                    put(&path, body);
                }
                continue;
            }
            let lines: Vec<&str> = body.lines().collect();
            let list = super::atlas::symbols(body);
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
            let owners: Vec<Option<String>> = outer.iter().map(|s| owner(&s.name)).collect();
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
        if let Some(gap) = placeholder(&content, old.as_deref().unwrap_or("")) {
            return refused(format!("The file has a gap: {gap}\nWrite out every line."));
        }
        let mut kept = String::new();
        if let Some((whole, names)) = old
            .as_deref()
            .and_then(|old| super::atlas::splice(old, &content))
        {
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
                if let Some(gap) = placeholder(replace, &old) {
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
    body.trim_end().strip_suffix("```").unwrap_or(text)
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
