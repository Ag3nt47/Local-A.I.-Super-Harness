//! A shadow copy of the project. All work happens there. Every checked step
//! is a checkpoint, and the real files change only when a run is applied,
//! which can be undone.
use super::{private, Result};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

const MAX_FILES: usize = 20_000;
const MAX_BYTES: u64 = 512 * 1024 * 1024;

/// Build output and caches. They stay usable between checks and are never
/// part of a change.
const CACHES: &str = "__pycache__/\n*.pyc\n.pytest_cache/\n.mypy_cache/\n.ruff_cache/\ntarget/\nnode_modules/\n.venv/\nvenv/\ndist/\nbuild/\n.tox/\ncoverage/\n.DS_Store\n";

pub struct Space {
    /// The shadow copy.
    pub tree: PathBuf,
    /// Its history, kept outside the tree so nothing in it can touch it.
    history: PathBuf,
    /// Files left out because they look like secrets.
    pub withheld: Vec<String>,
}

/// Names that commonly hold credentials.
pub fn secretive(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let sample = [".example", ".sample", ".template", ".dist"];
    if sample.iter().any(|s| name.ends_with(s)) {
        return false;
    }
    name == ".env"
        || name.starts_with(".env.")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || [
            ".npmrc",
            ".netrc",
            ".pypirc",
            ".git-credentials",
            "credentials",
            "credentials.json",
            "secrets.json",
            "secrets.yaml",
            "secrets.yml",
            "secrets.toml",
        ]
        .contains(&name.as_str())
        || [".pem", ".key", ".p12", ".pfx", ".keystore", ".jks", ".kdbx"]
            .iter()
            .any(|s| name.ends_with(s))
}

/// A relative path that stays inside, in one spelling.
pub fn inside(path: &str) -> Option<String> {
    let path = path.trim().replace('\\', "/");
    let mut parts = Vec::new();
    for part in Path::new(path.trim_start_matches("./")).components() {
        match part {
            Component::Normal(name) => parts.push(name.to_str()?),
            Component::CurDir => {}
            _ => return None,
        }
    }
    let joined = parts.join("/");
    let hidden = parts.first().is_some_and(|p| *p == ".git");
    (!parts.is_empty() && !hidden).then_some(joined)
}

fn git() -> Command {
    let mut git = Command::new("git");
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        git.env_remove(name);
    }
    git.env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.quotePath=false",
        ])
        .args([
            "-c",
            "user.name=SwitchBlade",
            "-c",
            "user.email=agent@localhost",
            "-c",
            "commit.gpgSign=false",
        ])
        .args(["-c", "gc.auto=0", "-c", "core.fsmonitor=false"]);
    git
}

fn output(command: &mut Command) -> Result<String> {
    let out = command
        .output()
        .map_err(|e| format!("git is needed for the shadow workspace: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .trim()
            .to_owned()
            .into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Files of a project: what git tracks or would add, or a plain walk.
fn files(project: &Path) -> Result<Vec<String>> {
    let listed = git()
        .arg("-C")
        .arg(project)
        .args(["ls-files", "-co", "--exclude-standard", "-z"])
        .output();
    if let Ok(out) = listed {
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout)
                .split('\0')
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect());
        }
    }
    let skip: BTreeSet<&str> = CACHES
        .lines()
        .filter_map(|l| l.strip_suffix('/'))
        .chain([".git"])
        .collect();
    let (mut found, mut left) = (Vec::new(), vec![PathBuf::new()]);
    while let Some(dir) = left.pop() {
        for entry in fs::read_dir(project.join(&dir))?.flatten() {
            let name = entry.file_name();
            let path = dir.join(&name);
            let kind = entry.file_type()?;
            if kind.is_dir() && !skip.contains(name.to_string_lossy().as_ref()) {
                left.push(path);
            } else if kind.is_file() {
                found.push(path.to_string_lossy().replace('\\', "/"));
            }
            if found.len() > MAX_FILES {
                break;
            }
        }
    }
    found.sort();
    Ok(found)
}

impl Space {
    /// Copy a project into `run`. `share` names folders, such as
    /// `node_modules`, that are linked rather than copied.
    pub fn open(project: &Path, run: &Path, share: &[String]) -> Result<Self> {
        let project = project.canonicalize()?;
        let tree = run.join("tree");
        private(&tree)?;
        let list = files(&project)?;
        if list.len() > MAX_FILES {
            return Err(format!(
                "The project has more than {MAX_FILES} files. Choose a smaller folder."
            )
            .into());
        }
        let (mut withheld, mut bytes) = (Vec::new(), 0);
        for path in list {
            let from = project.join(&path);
            let Ok(meta) = fs::symlink_metadata(&from) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            if secretive(&path) {
                withheld.push(path);
                continue;
            }
            bytes += meta.len();
            if bytes > MAX_BYTES {
                return Err(
                    "The project has more than 512 MiB of files. Choose a smaller folder.".into(),
                );
            }
            let to = tree.join(&path);
            fs::create_dir_all(to.parent().unwrap_or(&tree))?;
            fs::copy(from, to)?;
        }
        for name in share {
            let name = inside(name).ok_or("--share takes a folder inside the project")?;
            let (from, to) = (project.join(&name), tree.join(&name));
            if from.is_dir() && !to.exists() {
                #[cfg(unix)]
                std::os::unix::fs::symlink(from, to)?;
                #[cfg(windows)]
                std::os::windows::fs::symlink_dir(from, to)?;
            }
        }
        let out = Self {
            tree,
            history: run.join("history"),
            withheld,
        };
        output(git().args(["init", "-q", "--bare"]).arg(&out.history))?;
        fs::create_dir_all(out.history.join("info"))?;
        let shared: String = share
            .iter()
            .map(|s| format!("/{}\n", s.trim_matches('/')))
            .collect();
        fs::write(
            out.history.join("info/exclude"),
            format!("{CACHES}{shared}"),
        )?;
        out.checkpoint("start")?;
        output(out.git().args(["tag", "start"]))?;
        Ok(out)
    }

    /// A workspace made by an earlier process.
    pub fn reopen(run: &Path) -> Result<Self> {
        let out = Self {
            tree: run.join("tree"),
            history: run.join("history"),
            withheld: Vec::new(),
        };
        if !out.history.is_dir() {
            return Err("This run has no workspace.".into());
        }
        Ok(out)
    }

    fn git(&self) -> Command {
        let mut git = git();
        git.current_dir(&self.tree)
            .env("GIT_DIR", &self.history)
            .env("GIT_WORK_TREE", &self.tree);
        git
    }

    /// Record the tree as it is.
    pub fn checkpoint(&self, note: &str) -> Result<String> {
        output(self.git().args(["add", "-A"]))?;
        output(
            self.git()
                .args(["commit", "-q", "--allow-empty", "--no-verify", "-m", note]),
        )?;
        self.head()
    }

    /// The latest checkpoint with this note.
    pub fn find(&self, note: &str) -> Result<String> {
        let log = output(self.git().args(["log", "--format=%H %s"]))?;
        let found = log
            .lines()
            .find_map(|l| l.split_once(' ').filter(|(_, n)| *n == note));
        Ok(found.ok_or("There is no such checkpoint.")?.0.into())
    }

    /// Every file in the workspace, without caches.
    pub fn files(&self) -> Result<Vec<String>> {
        output(self.git().args(["add", "-A"]))?;
        let list = output(self.git().args(["ls-files", "-z"]))?;
        Ok(list
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect())
    }

    /// Copy the files as they were at a checkpoint into a folder.
    pub fn export(&self, from: &str, to: &Path) -> Result<()> {
        fs::create_dir_all(to)?;
        let index = self.history.join("export-index");
        let done = output(
            git()
                .current_dir(to)
                .env("GIT_DIR", &self.history)
                .env("GIT_WORK_TREE", to)
                .env("GIT_INDEX_FILE", &index)
                .args(["checkout", "-f", from, "--", "."]),
        );
        let _ = fs::remove_file(index);
        done.map(|_| ())
    }

    pub fn head(&self) -> Result<String> {
        Ok(output(self.git().args(["rev-parse", "HEAD"]))?
            .trim()
            .into())
    }

    /// Put every file back to a checkpoint. Build caches stay.
    pub fn rollback(&self, to: &str) -> Result<()> {
        output(self.git().args(["reset", "-q", "--hard", to]))?;
        output(self.git().args(["clean", "-qfd"]))?;
        Ok(())
    }

    /// A name for the current contents of all files.
    pub fn state(&self) -> Result<String> {
        output(self.git().args(["add", "-A"]))?;
        Ok(output(self.git().arg("write-tree"))?.trim().into())
    }

    /// The change since a checkpoint, or since the start of the run.
    pub fn diff(&self, from: &str) -> Result<String> {
        output(self.git().args(["add", "-A"]))?;
        output(self.git().args([
            "diff",
            "--cached",
            "--binary",
            "--no-color",
            "--no-ext-diff",
            from,
        ]))
    }

    pub fn changed(&self, from: &str) -> Result<Vec<String>> {
        output(self.git().args(["add", "-A"]))?;
        let list = output(
            self.git()
                .args(["diff", "--cached", "--name-only", "-z", from]),
        )?;
        Ok(list
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect())
    }

    /// Bring the run's change into the project. Refuses, and changes
    /// nothing, when the files there have moved on.
    pub fn apply(&self, project: &Path, run: &Path) -> Result<Vec<String>> {
        output(self.git().args(["add", "-A"]))?;
        let patch = self.diff("start")?;
        if patch.is_empty() {
            return Ok(Vec::new());
        }
        let file = run.join("applied.patch");
        if file.exists() {
            return Err("This run is applied already.".into());
        }
        fs::write(&file, patch)?;
        let done = self
            .patch(project, &file, &["--check"])
            .and_then(|()| self.patch(project, &file, &[]));
        if let Err(why) = done {
            let _ = fs::remove_file(&file);
            return Err(format!(
                "The project changed since the run started, so nothing was applied.\n{why}"
            )
            .into());
        }
        self.changed("start")
    }

    pub fn undo(&self, project: &Path, run: &Path) -> Result<()> {
        let file = run.join("applied.patch");
        if !file.exists() {
            return Err("This run is not applied.".into());
        }
        self.patch(project, &file, &["-R", "--check"])
            .and_then(|()| self.patch(project, &file, &["-R"]))
            .map_err(|why| {
                format!(
                    "The files changed after the run was applied, so nothing was undone.\n{why}"
                )
            })?;
        fs::remove_file(file)?;
        Ok(())
    }

    fn patch(&self, project: &Path, file: &Path, flags: &[&str]) -> Result<()> {
        // The project counts as the whole work tree, also when it is a
        // folder inside a larger repository.
        let project = project.canonicalize()?;
        output(
            git()
                .current_dir(&project)
                .env("GIT_DIR", &self.history)
                .env("GIT_WORK_TREE", &project)
                .args(["apply", "--whitespace=nowarn"])
                .args(flags)
                .arg(file),
        )
        .map(|_| ())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A scratch folder that is removed when the test ends.
    pub(crate) struct Scratch(pub PathBuf);
    impl Scratch {
        pub(crate) fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("lash-agent-{}-{n}", std::process::id()));
            fs::create_dir_all(dir.join("project/src")).unwrap();
            Self(dir)
        }
        pub(crate) fn project(&self) -> PathBuf {
            self.0.join("project")
        }
        pub(crate) fn file(&self, path: &str, text: &str) {
            let to = self.project().join(path);
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::write(to, text).unwrap();
        }
        pub(crate) fn space(&self) -> Space {
            Space::open(&self.project(), &self.0.join("run"), &[]).unwrap()
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn work_stays_in_the_shadow_until_applied_and_can_be_undone() {
        let s = Scratch::new();
        s.file("src/a.txt", "one\n");
        s.file(".env", "TOKEN=abc12345\n");
        let space = s.space();
        assert_eq!(space.withheld, [".env"]);
        assert!(!space.tree.join(".env").exists());
        let start = space.state().unwrap();
        fs::write(space.tree.join("src/a.txt"), "two\n").unwrap();
        fs::write(space.tree.join("new.txt"), "x").unwrap();
        assert_ne!(space.state().unwrap(), start);
        assert_eq!(space.changed("start").unwrap(), ["new.txt", "src/a.txt"]);
        space.checkpoint("step 1").unwrap();
        fs::write(space.tree.join("src/a.txt"), "broken\n").unwrap();
        fs::write(space.tree.join("junk"), "x").unwrap();
        space.rollback("HEAD").unwrap();
        assert_eq!(
            fs::read_to_string(space.tree.join("src/a.txt")).unwrap(),
            "two\n"
        );
        assert!(!space.tree.join("junk").exists());
        let real = s.project().join("src/a.txt");
        assert_eq!(fs::read_to_string(&real).unwrap(), "one\n");
        let run = s.0.join("run");
        space.apply(&s.project(), &run).unwrap();
        assert_eq!(fs::read_to_string(&real).unwrap(), "two\n");
        assert!(space.apply(&s.project(), &run).is_err());
        space.undo(&s.project(), &run).unwrap();
        assert_eq!(fs::read_to_string(&real).unwrap(), "one\n");
        assert!(!s.project().join("new.txt").exists());
    }

    #[test]
    fn a_project_that_moved_on_is_left_alone() {
        let s = Scratch::new();
        s.file("src/a.txt", "one\n");
        s.file("src/b.txt", "one\n");
        let space = s.space();
        for f in ["a", "b"] {
            fs::write(space.tree.join(format!("src/{f}.txt")), "two\n").unwrap();
        }
        s.file("src/b.txt", "mine\n");
        assert!(space.apply(&s.project(), &s.0.join("run")).is_err());
        assert_eq!(
            fs::read_to_string(s.project().join("src/a.txt")).unwrap(),
            "one\n"
        );
        assert_eq!(
            fs::read_to_string(s.project().join("src/b.txt")).unwrap(),
            "mine\n"
        );
    }

    #[test]
    fn paths_stay_inside() {
        assert_eq!(inside("./src//a.rs").as_deref(), Some("src/a.rs"));
        for bad in [
            "../x",
            "/etc/passwd",
            "a/../../b",
            "",
            ".",
            ".git/config",
            "..\\x",
        ] {
            assert_eq!(inside(bad), None, "{bad}");
        }
    }
}
