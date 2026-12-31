//! Commands run here, and only here. Code a model has touched is treated as
//! hostile: no network, no home folder, no environment, nothing writable but
//! the shadow copy. Without a sandbox nothing runs unless the user said so.
use super::Result;
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Bubblewrap on Linux.
    Bwrap,
    /// A container image, without network.
    Docker(String),
    /// The sandbox built into macOS.
    Seatbelt,
    /// Straight on the host. Only when asked for by name.
    Off,
}

pub struct Cage {
    pub kind: Kind,
    /// Commands the model may start, each as the words it must begin with.
    pub allow: Vec<Vec<String>>,
    pub limit: Duration,
    /// The real project, hidden from sandboxed programs.
    pub hide: Option<PathBuf>,
    pub secrets: Secrets,
}

#[derive(Debug)]
pub struct Outcome {
    pub code: Option<i32>,
    pub output: String,
    pub ms: u64,
    pub timed_out: bool,
}

impl Outcome {
    pub fn ok(&self) -> bool {
        self.code == Some(0) && !self.timed_out
    }
}

/// Split a command line into words. Quotes group, nothing expands.
pub fn words(line: &str) -> Option<Vec<String>> {
    let (mut out, mut word, mut quote, mut any) = (Vec::new(), String::new(), None, false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('\''), c) => word.push(c),
            (_, '\\') if !cfg!(windows) => word.push(chars.next()?),
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            (None, c) => word.push(c),
        }
    }
    if any || !word.is_empty() {
        out.push(word);
    }
    (quote.is_none() && !out.is_empty()).then_some(out)
}

fn shell(line: &str) -> bool {
    line.contains(['|', '&', ';', '<', '>', '$', '`', '*', '\n'])
}

pub fn detect(choice: Option<&str>) -> Result<Kind> {
    match choice {
        Some("off") => return Ok(Kind::Off),
        Some(image) if image.starts_with("docker:") => return Ok(Kind::Docker(image[7..].into())),
        Some("auto") | None => {}
        Some(other) => {
            return Err(format!("Unknown sandbox {other}. Use auto, docker:IMAGE or off.").into())
        }
    }
    let works = |program: &str, args: &[&str]| {
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    if cfg!(target_os = "linux")
        && works(
            "bwrap",
            &[
                "--ro-bind",
                "/",
                "/",
                "--unshare-all",
                "--dev",
                "/dev",
                "--proc",
                "/proc",
                "true",
            ],
        )
    {
        return Ok(Kind::Bwrap);
    }
    if cfg!(target_os = "macos")
        && works(
            "sandbox-exec",
            &["-p", "(version 1)(allow default)", "true"],
        )
    {
        return Ok(Kind::Seatbelt);
    }
    Err("No sandbox was found for the checks. Install bubblewrap (Linux), use --sandbox docker:IMAGE, or accept the risk with --sandbox off.".into())
}

const PASSED: [&str; 12] = [
    "PATH",
    "LANG",
    "LC_ALL",
    "TZ",
    "SYSTEMROOT",
    "TEMP",
    "TMP",
    "JAVA_HOME",
    "GOROOT",
    "RUSTUP_TOOLCHAIN",
    "VIRTUAL_ENV",
    "PATHEXT",
];
/// Folders below home that hold tools rather than personal files.
const TOOLS: [&str; 12] = [
    ".cargo/bin",
    ".cargo/registry",
    ".cargo/git",
    ".rustup",
    ".pyenv",
    ".nvm",
    ".local/bin",
    ".local/lib",
    ".local/share/uv",
    ".bun/bin",
    "go/pkg",
    ".deno/bin",
];

impl Cage {
    /// Run a command the user chose. It may use shell syntax.
    pub fn check(&self, line: &str, tree: &Path) -> Result<Outcome> {
        let argv = if shell(line) {
            if cfg!(windows) {
                vec!["cmd".into(), "/C".into(), line.into()]
            } else {
                vec!["sh".into(), "-c".into(), line.into()]
            }
        } else {
            words(line).ok_or("The check command has an open quote.")?
        };
        self.run(&argv, tree)
    }

    /// Whether the model may start this command, and its words if so.
    pub fn permitted(&self, line: &str) -> std::result::Result<Vec<String>, String> {
        let menu = || {
            let all: Vec<String> = self.allow.iter().map(|a| a.join(" ")).collect();
            if all.is_empty() {
                "No commands are allowed in this run.".to_string()
            } else {
                format!("Allowed: {}.", all.join(", "))
            }
        };
        if shell(line) {
            return Err(format!("Shell syntax is not available.\n{}", menu()));
        }
        let argv = words(line).ok_or("The command has an open quote.")?;
        const NEVER: [&str; 14] = [
            "rm", "sudo", "su", "dd", "mkfs", "shutdown", "reboot", "curl", "wget", "ssh", "scp",
            "chmod", "chown", "kill",
        ];
        let program = argv[0].rsplit('/').next().unwrap_or("");
        let listed = self.allow.iter().any(|a| argv.starts_with(a));
        if !listed || NEVER.contains(&program) {
            return Err(format!("{} is not allowed.\n{}", argv[0], menu()));
        }
        Ok(argv)
    }

    pub fn run(&self, argv: &[String], tree: &Path) -> Result<Outcome> {
        let tree = tree.canonicalize()?;
        let home =
            std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        let mut command = match &self.kind {
            Kind::Off => {
                let mut c = Command::new(&argv[0]);
                c.args(&argv[1..]);
                c
            }
            Kind::Bwrap => {
                let mut c = Command::new("bwrap");
                c.args([
                    "--unshare-all",
                    "--die-with-parent",
                    "--new-session",
                    "--ro-bind",
                    "/",
                    "/",
                ])
                .args([
                    "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", "/run",
                ]);
                let mut hide: Vec<&Path> = ["/home", "/root", "/mnt", "/media"]
                    .iter()
                    .map(Path::new)
                    .filter(|p| p.is_dir())
                    .collect();
                hide.extend(home.as_deref().filter(|h| h.is_dir()));
                hide.extend(
                    self.hide
                        .as_deref()
                        .filter(|h| !tree.starts_with(h) && h.is_dir()),
                );
                hide.sort();
                for dir in hide {
                    c.arg("--tmpfs").arg(dir);
                }
                if let Some(home) = &home {
                    for tool in TOOLS.map(|t| home.join(t)).iter().filter(|t| t.is_dir()) {
                        c.arg("--ro-bind").arg(tool).arg(tool);
                    }
                }
                // Shared folders are links out of the tree. Show them read-only.
                for entry in std::fs::read_dir(&tree)?.flatten() {
                    if let Ok(real) = std::fs::read_link(entry.path()) {
                        if real.is_dir() {
                            c.arg("--ro-bind").arg(&real).arg(&real);
                        }
                    }
                }
                c.arg("--bind")
                    .arg(&tree)
                    .arg(&tree)
                    .arg("--chdir")
                    .arg(&tree)
                    .arg("--")
                    .args(argv);
                c
            }
            Kind::Docker(image) => {
                let mut c = Command::new("docker");
                c.args([
                    "run",
                    "--rm",
                    "--network",
                    "none",
                    "--cap-drop",
                    "ALL",
                    "--security-opt",
                    "no-new-privileges",
                ])
                .args(["--pids-limit", "512", "--memory", "4g", "-w", "/work", "-v"])
                .arg(format!("{}:/work", tree.display()))
                .arg(image)
                .args(argv);
                c
            }
            Kind::Seatbelt => {
                let mut rules =
                    String::from("(version 1)(allow default)(deny network*)(deny file-write*)");
                rules += &format!("(allow file-write* (subpath {:?}) (subpath \"/private/tmp\") (subpath \"/private/var/folders\") (literal \"/dev/null\"))", tree.display().to_string());
                if let Some(home) = &home {
                    for private in [
                        ".ssh",
                        ".aws",
                        ".config",
                        ".gnupg",
                        ".netrc",
                        ".npmrc",
                        ".cargo/credentials.toml",
                        "Library/Keychains",
                        "Documents",
                        "Desktop",
                        "Downloads",
                    ] {
                        rules += &format!(
                            "(deny file-read* (subpath {:?}))",
                            home.join(private).display().to_string()
                        );
                    }
                }
                let mut c = Command::new("sandbox-exec");
                c.arg("-p").arg(rules).args(argv);
                c
            }
        };
        command.env_clear();
        for name in PASSED {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        if let Some(home) = &home {
            command.env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, home);
        }
        command
            .envs([
                ("CI", "1"),
                ("TERM", "dumb"),
                ("NO_COLOR", "1"),
                ("CARGO_NET_OFFLINE", "true"),
                ("PYTHONDONTWRITEBYTECODE", "1"),
                ("CARGO_TERM_COLOR", "never"),
            ])
            .current_dir(&tree);
        {
            let mut out = self.watch(command, &argv[0])?;
            out.output = out.output.replace(&format!("{}/", tree.display()), "");
            Ok(out)
        }
    }

    fn watch(&self, mut command: Command, name: &str) -> Result<Outcome> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let start = Instant::now();
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start {name}: {e}"))?;
        const MOST: u64 = 4 * 1024 * 1024;
        fn drain(from: Option<impl Read + Send + 'static>) -> std::sync::mpsc::Receiver<Vec<u8>> {
            let (send, got) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut kept = Vec::new();
                if let Some(mut from) = from {
                    let _ = from.by_ref().take(MOST).read_to_end(&mut kept);
                    // Keep reading so that a chatty program does not block.
                    let _ = std::io::copy(&mut from, &mut std::io::sink());
                }
                let _ = send.send(kept);
            });
            got
        }
        let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
        let mut timed_out = false;
        let code = loop {
            if let Some(status) = child.try_wait()? {
                break status.code();
            }
            if start.elapsed() > self.limit {
                timed_out = true;
                #[cfg(unix)]
                end_group(child.id());
                let _ = child.kill();
                break child.wait()?.code();
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let wait = Duration::from_secs(2);
        let mut bytes = out.recv_timeout(wait).unwrap_or_default();
        bytes.extend(err.recv_timeout(wait).unwrap_or_default());
        let mut output = self.secrets.scrub(&String::from_utf8_lossy(&bytes));
        if timed_out {
            output += &format!("\nerror: stopped after {} seconds", self.limit.as_secs());
        }
        Ok(Outcome {
            code,
            output,
            ms: start.elapsed().as_millis() as u64,
            timed_out,
        })
    }
}

/// End a program and all that it started. The program must lead a process
/// group of its own and must not have been waited for yet.
///
/// This is a system call on purpose. The `kill` program of many Linux systems
/// reads `kill -9 -12345` as process -1, which stands for every process.
#[cfg(unix)]
fn end_group(leader: u32) {
    match libc::pid_t::try_from(leader) {
        // Safety: the call takes two numbers and touches no memory. A group
        // of 0 or 1 would reach beyond the program.
        Ok(group) if group > 1 => unsafe {
            libc::killpg(group, libc::SIGKILL);
        },
        _ => {}
    }
}

/// Values that must never reach a model or a log.
#[derive(Clone, Default)]
pub struct Secrets(Vec<(String, String)>);

impl Secrets {
    /// From the environment and from the files left out of the workspace.
    pub fn gather(project: &Path, withheld: &[String]) -> Self {
        let telling = |name: &str| {
            let name = name.to_ascii_uppercase();
            [
                "KEY",
                "TOKEN",
                "SECRET",
                "PASSWORD",
                "PASSWD",
                "CREDENTIAL",
                "PRIVATE",
            ]
            .iter()
            .any(|w| name.contains(w))
        };
        let mut out = Self::default();
        for (name, value) in std::env::vars().filter(|(n, _)| telling(n)) {
            out.add(&name, &value);
        }
        for path in withheld {
            let Ok(text) = std::fs::read_to_string(project.join(path)) else {
                continue;
            };
            for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
                if let Some((name, value)) = line.split_once(['=', ':']) {
                    out.add(
                        name.trim().trim_matches('"'),
                        value.trim().trim_matches([',', '"', '\'']),
                    );
                }
            }
        }
        // The longest first, so that no part of one is left over.
        out.0.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
        out
    }

    pub fn add(&mut self, name: &str, value: &str) {
        // Short values are words like "true" and would blot out the text.
        if value.len() >= 8 {
            self.0.push((name.into(), value.into()));
        }
    }

    pub fn scrub(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (name, value) in &self.0 {
            if out.contains(value.as_str()) {
                out = out.replace(value.as_str(), &format!("[secret {name}]"));
            }
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::agent::space::tests::Scratch;

    pub(crate) fn cage(kind: Kind) -> Cage {
        Cage {
            kind,
            allow: vec![vec!["cargo".into(), "tree".into()]],
            limit: Duration::from_secs(20),
            hide: None,
            secrets: Secrets::default(),
        }
    }

    #[test]
    fn words_follow_quotes() {
        assert_eq!(
            words(r#"a "b c" 'd "e' "" f"#).unwrap(),
            ["a", "b c", "d \"e", "", "f"]
        );
        // A backslash joins words, except on Windows, where it parts folders.
        let escaped = words(r"venv\python f\ g").unwrap();
        if cfg!(windows) {
            assert_eq!(escaped, [r"venv\python", r"f\", "g"]);
        } else {
            assert_eq!(escaped, ["venvpython", "f g"]);
        }
        assert!(words("a 'b").is_none());
        assert!(words("  ").is_none());
    }

    #[test]
    fn the_model_gets_an_allowlist_and_no_shell() {
        let cage = cage(Kind::Off);
        assert!(cage.permitted("cargo tree -d").is_ok());
        for bad in [
            "cargo publish",
            "rm -rf .",
            "cargo tree; rm x",
            "cargo tree && ls",
            "cargo tree $(id)",
            "/bin/rm x",
        ] {
            assert!(cage.permitted(bad).is_err(), "{bad}");
        }
    }

    /// `kill` once took every program of the machine with it, so nothing may
    /// be stopped here but the group of the program.
    #[cfg(unix)]
    #[test]
    fn the_end_of_time_ends_the_program_and_what_it_started_only() {
        let s = Scratch::new();
        let mut bystander = Command::new("sleep").arg("30").spawn().unwrap();
        let mut cage = cage(Kind::Off);
        cage.limit = Duration::from_millis(300);
        let late = "(sleep 1.2; echo late > late.txt) & sleep 30";
        let out = cage
            .run(&["sh".into(), "-c".into(), late.into()], &s.project())
            .unwrap();
        assert!(out.timed_out && !out.ok());
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!s.project().join("late.txt").exists());
        assert!(bystander.try_wait().unwrap().is_none());
        bystander.kill().unwrap();
        bystander.wait().unwrap();
        // No number that stands for more than one group is ever used.
        for wide in [0, 1, u32::MAX] {
            end_group(wide);
        }
        let own = include_str!("cage.rs");
        assert!(!own.contains(&["Command::new(", "\"kill\")"].concat()));
    }

    #[test]
    fn secrets_are_blotted_out() {
        let s = Scratch::new();
        s.file(".env", "# note\nAPI_KEY=\"sk-123456789\"\nDEBUG=true\n");
        let secrets = Secrets::gather(&s.project(), &[".env".into()]);
        assert_eq!(
            secrets.scrub("got sk-123456789 true"),
            "got [secret API_KEY] true"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_sandbox_holds() {
        // Skipped where no sandbox can run, such as inside some containers.
        let Ok(Kind::Bwrap) = detect(None) else {
            return;
        };
        let s = Scratch::new();
        s.file("src/a.txt", "one\n");
        let space = s.space();
        let mut cage = cage(Kind::Bwrap);
        cage.hide = Some(s.project());
        let run = |line: &str| cage.check(line, &space.tree).unwrap();
        assert!(run("sh -c 'echo two > src/a.txt'").ok());
        assert_eq!(
            std::fs::read_to_string(space.tree.join("src/a.txt")).unwrap(),
            "two\n"
        );
        let real = s.project().join("src/a.txt");
        assert!(
            !run(&format!("cat {}", real.display())).ok(),
            "the real project is hidden"
        );
        assert!(
            !run("touch /usr/lash-was-here").ok(),
            "the system is read-only"
        );
        let home = run("sh -c 'ls -A $HOME'").output;
        for name in home.lines() {
            assert!(
                TOOLS.iter().any(|t| t.starts_with(name)),
                "home shows {name}"
            );
        }
        let net = run("cat /proc/net/dev").output;
        assert!(
            !net.contains("eth0") && !net.contains("ens"),
            "no network: {net}"
        );
        cage.limit = Duration::from_millis(300);
        let slow = cage.check("sleep 30", &space.tree).unwrap();
        assert!(slow.timed_out && slow.ms < 5000);
    }
}
