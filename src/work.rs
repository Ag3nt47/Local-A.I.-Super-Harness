//! The commands of the agent: work, follow, apply, undo, learn and test.
use clap::{Args, Subcommand};
use lash::agent::{
    atlas::Atlas,
    backend, bus, cases,
    engine::{self, Job, Retry, Verdict},
    home,
    memory::Memory,
    profile, record,
    space::Space,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// How a model works, shared by `work` and `cases run`.
#[derive(Args, Clone)]
pub struct Setup {
    #[arg(long, env = "LASH_MODEL", default_value = "local")]
    model: String,
    /// Another model for a role: planner, reviewer, coder, writer or
    /// escalate, as ROLE=MODEL or ROLE=MODEL@http://127.0.0.1:PORT/v1
    #[arg(long = "role", value_name = "ROLE=MODEL")]
    roles: Vec<String>,
    /// Context window in tokens, where the server does not tell or lets us choose
    #[arg(long)]
    window: Option<usize>,
    /// Replies to compare. Default: one for a step made from a test, else
    /// fitted to the model on later attempts
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=16))]
    samples: Option<u8>,
    /// Tries at a step before it is set aside or handed on. For a step made from
    /// a test, visits in a row without a gain. Default: 5 of those, else fitted
    /// to the model
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=5))]
    tries: Option<u8>,
    /// Seconds one check may take
    #[arg(long, default_value_t = 300)]
    limit: u64,
    /// Seconds for the whole run
    #[arg(long)]
    budget: Option<u64>,
    /// auto, docker:IMAGE, or off to run checks unprotected on this computer
    #[arg(long, default_value = "auto")]
    sandbox: String,
    /// Also send work back when only the reviewer objects
    #[arg(long)]
    strict: bool,
    /// Use standard settings instead of measuring a new model first
    #[arg(long)]
    skip_profile: bool,
    /// Print only the result
    #[arg(long)]
    quiet: bool,
    /// After a change that failed: take it back and ask anew, or have it corrected
    #[arg(long, value_parser = ["fresh", "repair"])]
    retry: Option<String>,
    /// Parts of the loop to leave out, to see what each is worth
    #[arg(long, hide = true, value_delimiter = ',', value_name = "PART")]
    without: Vec<String>,
    /// End the run after so many units: a reply costs 100 and its tokens
    #[arg(long, hide = true)]
    units: Option<usize>,
    /// Vary the replies of a run in a way that can be repeated
    #[arg(long, hide = true, default_value_t = 0)]
    seed: u32,
}

#[derive(Subcommand)]
pub enum Command {
    /// Reach a goal in a copy of the project, proven by your checks
    Work {
        #[command(flatten)]
        setup: Setup,
        /// A command that must exit with 0. Repeat for more. Default: the project's tests
        #[arg(long = "check", value_name = "COMMAND")]
        checks: Vec<String>,
        /// A plan to follow, as JSON or a list
        #[arg(long)]
        plan: Option<PathBuf>,
        /// Allow changes only here. Repeat for more
        #[arg(long)]
        only: Vec<String>,
        /// Allow changes to test files
        #[arg(long)]
        allow_tests: bool,
        /// Link a folder such as node_modules instead of leaving it out
        #[arg(long)]
        share: Vec<String>,
        /// A command the model may run, by the words it starts with
        #[arg(long)]
        allow: Vec<String>,
        /// A host the model may read, as HOST or HOST=VARIABLE_WITH_ITS_TOKEN
        #[arg(long)]
        net: Vec<String>,
        /// Keep no lessons, fixes or training pairs, and use none
        #[arg(long)]
        forget: bool,
        /// Bring a proven, unremarkable change into the project at once
        #[arg(long)]
        apply: bool,
        #[arg(long, hide = true)]
        id: Option<String>,
        goal: Option<String>,
    },
    /// List recent runs
    Runs,
    /// Replay a run: what was asked, answered, done and checked
    Show {
        /// With every prompt and reply
        #[arg(long)]
        full: bool,
        #[arg(default_value = "last")]
        run: String,
    },
    /// Bring a run's change into the project
    Apply {
        /// Also when it is unproven or touches build files
        #[arg(long)]
        yes: bool,
        #[arg(default_value = "last")]
        run: String,
    },
    /// Take an applied run back out of the project
    Undo {
        #[arg(default_value = "last")]
        run: String,
    },
    /// Pause, resume, stop or steer a run that is under way
    Tell {
        run: String,
        #[arg(value_parser = ["pause", "resume", "stop", "steer"])]
        order: String,
        #[arg(default_value = "")]
        text: String,
    },
    /// Measure a model and show the loop fitted to it
    Profile {
        #[arg(long, env = "LASH_MODEL", default_value = "local")]
        model: String,
        #[arg(long)]
        window: Option<usize>,
        /// Measure again
        #[arg(long)]
        again: bool,
    },
    /// Show, add or remove what was learned about the project
    Lesson {
        #[arg(long, value_name = "NUMBER")]
        forget: Option<usize>,
        text: Option<String>,
    },
    /// Keep runs as tests, and run them before you change a model or setting
    Cases {
        #[command(subcommand)]
        action: CaseAction,
    },
    /// Print the files and symbols a model would see
    Map {
        #[arg(default_value = "")]
        about: String,
    },
    /// Print where the project's training pairs are kept
    Pairs,
    /// Print a llama.cpp server command suited to the agent
    Launch {
        gguf: String,
        /// A small model of the same family, to speed up the large one
        #[arg(long)]
        draft: Option<String>,
        #[arg(long, default_value_t = 16_384)]
        window: usize,
        /// Replies at once. More need more memory
        #[arg(long, default_value_t = 1)]
        slots: usize,
        #[arg(long, default_value_t = 11_434)]
        port: u16,
    },
    /// Serve runs to other programs as JSON-RPC and an event stream
    Bus {
        #[arg(long, default_value_t = 17_983)]
        port: u16,
    },
}

#[derive(Subcommand)]
pub enum CaseAction {
    /// Keep a run
    Add {
        #[arg(long)]
        name: Option<String>,
        #[arg(default_value = "last")]
        run: String,
    },
    List,
    /// Run all, and fail if one that was solved no longer is
    Run {
        #[command(flatten)]
        setup: Setup,
    },
}

impl Setup {
    fn job(self, base: &str) -> Job {
        Job {
            base: base.into(),
            model: self.model,
            roles: self.roles,
            window: self.window,
            samples: self.samples.map(usize::from),
            tries: self.tries.map(usize::from),
            limit: self.limit,
            budget: self.budget,
            sandbox: Some(self.sandbox),
            strict: self.strict,
            skip_profile: self.skip_profile,
            quiet: self.quiet,
            retry: match self.retry.as_deref() {
                Some("fresh") => Retry::Fresh,
                Some("repair") => Retry::Repair,
                _ => Retry::default(),
            },
            without: self.without,
            units: self.units,
            seed: self.seed.into(),
            ..Job::default()
        }
    }
}

fn boxed<T>(result: lash::agent::Result<T>) -> Result<T> {
    result.map_err(|e| e as Box<dyn std::error::Error>)
}

/// Returns the exit code.
pub async fn run(command: Command, base: &str, project: Option<&Path>) -> Result<i32> {
    let project = project.unwrap_or(Path::new("."));
    match command {
        Command::Work {
            setup,
            checks,
            plan,
            only,
            allow_tests,
            share,
            allow,
            net,
            forget,
            apply,
            id,
            goal,
        } => {
            let goal = goal.unwrap_or_default();
            if goal.trim().is_empty() && plan.is_none() {
                return Err("Say what to do, or give a --plan".into());
            }
            let job = Job {
                id,
                project: project.into(),
                goal,
                checks,
                plan,
                only,
                allow_tests,
                share,
                allow,
                net,
                forget,
                ..setup.job(base)
            };
            let report = boxed(engine::run(&job).await)?;
            print!("{}", report.diff);
            eprintln!(
                "\n{}: {} file(s) changed in run {}",
                report.verdict.name(),
                report.changed.len(),
                report.run
            );
            if !report.left.is_empty() {
                eprintln!("Still open: {}", report.left);
            }
            for risk in &report.risks {
                eprintln!("Look at this: {risk}");
            }
            if report.verdict == Verdict::Unverified {
                eprintln!("Nothing proves this change. Give a --check that fails before it.");
            }
            if apply && report.verdict == Verdict::Verified && report.risks.is_empty() {
                let changed = boxed(bus::apply(&report.dir, false))?;
                eprintln!(
                    "Applied to {}. Take it back with: lash undo {}",
                    changed.join(", "),
                    report.run
                );
            } else if !report.changed.is_empty() {
                let yes = if report.verdict == Verdict::Verified && report.risks.is_empty() {
                    ""
                } else {
                    "--yes "
                };
                eprintln!(
                    "Your files are unchanged. Apply it with: lash apply {yes}{}",
                    report.run
                );
            }
            return Ok(match report.verdict {
                Verdict::Verified => 0,
                Verdict::Unverified => 3,
                Verdict::Partial | Verdict::Failed => 1,
            });
        }
        Command::Runs => {
            for run in boxed(bus::list())? {
                let goal: String = run["job"]["goal"]
                    .as_str()
                    .unwrap_or("")
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(70)
                    .collect();
                println!(
                    "{}  {:<10}{} {goal}",
                    run["run"].as_str().unwrap_or(""),
                    run["state"].as_str().unwrap_or(""),
                    if run["applied"] == true {
                        " applied"
                    } else {
                        ""
                    }
                );
            }
        }
        Command::Show { full, run } => {
            let dir = boxed(bus::find(&run))?;
            let events = boxed(record::read(&dir))?;
            for line in events.iter().filter_map(|e| record::tell(e, full)) {
                println!("{line}");
            }
            println!("{}", serde_json::to_string_pretty(&record::blame(&events))?);
            print!(
                "{}",
                std::fs::read_to_string(dir.join("change.patch")).unwrap_or_default()
            );
        }
        Command::Apply { yes, run } => {
            let changed = boxed(bus::apply(&boxed(bus::find(&run))?, yes))?;
            println!("Changed {}", changed.join(", "));
        }
        Command::Undo { run } => {
            boxed(bus::undo(&boxed(bus::find(&run))?))?;
            println!("Undone");
        }
        Command::Tell { run, order, text } => {
            boxed(record::command(&boxed(bus::find(&run))?, &order, &text))?
        }
        Command::Profile {
            model,
            window,
            again,
        } => {
            let backend = boxed(backend::Backend::connect(base, &model, window).await)?;
            let (fit, _) = boxed(profile::of(&backend, Duration::from_secs(90), again).await)?;
            println!(
                "{} on {}, {} tokens{}",
                backend.model,
                backend.kind.name(),
                backend.window,
                if backend.known { "" } else { " (assumed)" }
            );
            println!("{}", serde_json::to_string_pretty(&fit.json())?);
        }
        Command::Lesson { forget, text } => {
            let memory = boxed(Memory::open(project))?;
            if let Some(number) = forget {
                println!("Removed: {}", boxed(memory.forget(number))?);
            } else if let Some(text) = text {
                println!(
                    "{}",
                    if boxed(memory.learn(&text))? {
                        "Learned"
                    } else {
                        "Known already"
                    }
                );
            } else {
                for (n, lesson) in memory.lessons().iter().enumerate() {
                    println!("{}. {lesson}", n + 1);
                }
            }
        }
        Command::Cases { action } => return self::cases(action, base, project).await,
        Command::Map { about } => {
            let dir = boxed(home())?.join("map");
            let _ = std::fs::remove_dir_all(&dir);
            let space = boxed(Space::open(project, &dir, &[]))?;
            print!(
                "{}",
                Atlas::scan(&space.tree, &boxed(space.files())?).map(&about, 12_000, |_| true)
            );
            std::fs::remove_dir_all(dir)?;
        }
        Command::Pairs => println!("{}", boxed(Memory::open(project))?.pairs().display()),
        Command::Launch {
            gguf,
            draft,
            window,
            slots,
            port,
        } => {
            println!(
                "{}",
                backend::llama_server(&gguf, draft.as_deref(), window, slots.clamp(1, 8), port)
                    .join(" ")
            );
        }
        Command::Bus { port } => {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
            let token = boxed(bus::token())?;
            eprintln!(
                "Runs on http://{}/rpc. The token is in {}",
                listener.local_addr()?,
                boxed(home())?.join("bus.token").display()
            );
            axum::serve(listener, bus::router(token, base.into()))
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
    }
    Ok(0)
}

async fn cases(action: CaseAction, base: &str, project: &Path) -> Result<i32> {
    match action {
        CaseAction::Add { name, run } => {
            let dir = boxed(bus::find(&run))?;
            println!(
                "Kept as {}",
                boxed(cases::promote(
                    &boxed(bus::memory(&dir))?,
                    &dir,
                    name.as_deref()
                ))?
            );
        }
        CaseAction::List => boxed(Memory::open(project))
            .map(|m| cases::list(&m).iter().for_each(|c| println!("{c}")))?,
        CaseAction::Run { setup } => {
            let memory = boxed(Memory::open(project))?;
            let all = boxed(cases::run(&memory, &setup.job(base)).await)?;
            if all.is_empty() {
                return Err("There are no cases yet. Keep a run with: lash cases add".into());
            }
            for c in &all {
                let was = match (c.before, c.solved) {
                    (Some(true), false) => "  REGRESSION",
                    (Some(false), true) => "  newly solved",
                    _ => "",
                };
                println!(
                    "{} {}  {} calls, {:.1} s{was}",
                    if c.solved { "ok  " } else { "FAIL" },
                    c.name,
                    c.calls,
                    c.seconds
                );
            }
            println!(
                "{} of {} solved",
                all.iter().filter(|c| c.solved).count(),
                all.len()
            );
            return Ok(i32::from(
                all.iter().any(|c| c.before == Some(true) && !c.solved),
            ));
        }
    }
    Ok(0)
}
