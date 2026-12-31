mod metrics;
mod patch;
mod pipe;
mod proxy;
mod relay;
mod update;
mod work;

use clap::{Parser, Subcommand};
use lash::{
    harness::{self, assist::Lanes},
    retrieval::Index,
};
use serde_json::json;
use std::{env, path::PathBuf, sync::Arc, time::Instant};

/// The lanes that are on unless `--assist` names others.
const ASSIST: &str = "form";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Parser)]
#[command(version, about = "SwitchBlade • offline routing for small models")]
struct Args {
    #[command(subcommand)]
    command: Command,
    /// Local OpenAI-compatible server including /v1
    #[arg(
        long,
        global = true,
        env = "LASH_BASE",
        default_value = "http://127.0.0.1:11434/v1"
    )]
    base: String,
    /// Index a trusted project or knowledge directory in memory
    #[arg(long, global = true)]
    project: Option<PathBuf>,
    /// Limit retrieved text per turn. Zero disables retrieval
    #[arg(long, global = true, default_value_t = 720)]
    context_chars: usize,
    /// Optional trusted JSON object mapping a route to a short custom skill
    #[arg(long, global = true)]
    skills: Option<PathBuf>,
    /// Privacy-preserving timing log
    #[arg(long, global = true, env = "LASH_LOG")]
    log: Option<PathBuf>,
    #[arg(long, global = true)]
    no_log: bool,
    /// Disable skill hints and retrieval, keep exact shortcuts
    #[arg(long, global = true)]
    lean: bool,
    /// Ask the model when a tool's answer is longer than the request's max_tokens
    #[arg(long, global = true)]
    strict_limit: bool,
    /// Better uses of the one model call: form, own or both with a comma
    /// between, or all or off alone
    #[arg(long, global = true, value_name = "LIST", default_value = ASSIST, value_parser = Lanes::read)]
    assist: Lanes,
    /// Let a lane that needs room raise a request's token limit up to N
    #[arg(long, global = true, value_name = "N", default_value_t = 0)]
    work_tokens: u32,
}

// Parsed once per run, so its size does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
enum Command {
    /// Ask a local model or solve a supported task without a model
    Ask {
        #[arg(long, env = "LASH_MODEL", default_value = "local")]
        model: String,
        /// Print the x-lash-id request ID to stderr for use with lash rate
        #[arg(long)]
        show_id: bool,
        task: String,
    },
    /// Print a candidate file after validating model edits. Never writes or runs code.
    Patch {
        #[arg(long, env = "LASH_MODEL", default_value = "local")]
        model: String,
        /// Allow one correction on an invalid edit
        #[arg(long)]
        retry: bool,
        file: PathBuf,
        task: String,
    },
    /// Serve the OpenAI chat API on 127.0.0.1
    Serve {
        #[arg(long, default_value_t = 17982)]
        port: u16,
    },
    /// Show routing, retrieval, and added text without contacting a model
    Inspect { task: String },
    /// Rate a successful request in the local log. The latest rating wins.
    Rate {
        request_id: String,
        #[arg(value_parser = metrics::OUTCOMES)]
        outcome: String,
    },
    /// Summarize local timings, failure stages and optional quality ratings
    Stats,
    /// Show notices for SwitchBlade and its embedded Python interpreter
    Licenses,
    /// Measure the warm router without inference
    Bench,
    /// Show the sandbox settings fitted to this machine
    Pace,
    /// Answer questions from another program: one JSON object per line
    Engine,
    /// Offer the exact tools and the sandbox to any MCP client
    Mcp,
    /// Find and install the newest release
    Update(update::Options),
    #[command(flatten)]
    Agent(work::Command),
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = Args::parse();
    if let Command::Agent(command) = args.command {
        let code = work::run(command, &args.base, args.project.as_deref()).await?;
        std::process::exit(code);
    }
    if matches!(args.command, Command::Pace) {
        println!("{}", harness::pace());
        return Ok(());
    }
    if matches!(args.command, Command::Engine) {
        harness::warm();
        // The process ends with its input, even while patterns are prepared.
        pipe::serve(std::io::stdin().lock(), std::io::stdout().lock())?;
        std::process::exit(0);
    }
    if matches!(args.command, Command::Mcp) {
        harness::warm();
        lash::mcp::serve(std::io::stdin().lock(), std::io::stdout().lock())?;
        std::process::exit(0);
    }
    if let Command::Update(options) = &args.command {
        return update::run(options);
    }
    if matches!(args.command, Command::Licenses) {
        println!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            include_str!("../LICENSE"),
            include_str!("../python-vm/MONTY-LICENSE"),
            include_str!("../python-vm/PYTHON-NOTICE"),
            include_str!("../python-vm/PYTHON-LICENSE"),
            include_str!("../code-vm/QUICKJS-LICENSE"),
            include_str!("../code-vm/SQLITE-NOTICE")
        );
        return Ok(());
    }
    let log = args.log.or_else(|| {
        env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|home| PathBuf::from(home).join(".lash").join("metrics.jsonl"))
    });
    if matches!(args.command, Command::Stats) {
        println!(
            "{}",
            metrics::stats(&log.ok_or("Set --log to a metrics file")?)?
        );
        return Ok(());
    }
    if let Command::Rate {
        request_id,
        outcome,
    } = &args.command
    {
        if args.no_log {
            return Err("Cannot record feedback with --no-log".into());
        }
        metrics::rate(
            &log.ok_or("Set --log to a metrics file")?,
            request_id,
            outcome,
        )?;
        return Ok(());
    }
    if matches!(args.command, Command::Bench) {
        for task in [
            "Hello",
            "What is 17 * 123?",
            "Fix src/cache.rs:43:11",
            "Summarize this brief",
        ] {
            let mut times = Vec::new();
            for _ in 0..10000 {
                let start = Instant::now();
                std::hint::black_box(harness::plan(std::hint::black_box(task)));
                times.push(start.elapsed().as_nanos());
            }
            times.sort_unstable();
            println!(
                "{}  p50 {} ns  p95 {} ns",
                harness::plan(task).route,
                times[5000],
                times[9500]
            );
        }
        return Ok(());
    }
    let token = env::var("LASH_TOKEN").ok().filter(|s| !s.trim().is_empty());
    let personal = args.project.is_some() || args.skills.is_some();
    if personal && matches!(args.command, Command::Serve { .. }) && token.is_none() {
        return Err("Set LASH_TOKEN before serving private project data or custom skills".into());
    }
    let index = args
        .project
        .as_deref()
        .filter(|_| !args.lean && args.context_chars > 0)
        .map(Index::build)
        .transpose()?;
    if let Some(i) = &index {
        eprintln!("Indexed {} files in memory.", i.len());
    }
    let mut state = proxy::Server::new(&args.base, token, log.filter(|_| !args.no_log))?;
    state.index = index;
    state.budget = args.context_chars.min(8192);
    state.lean = args.lean;
    state.strict_limit = args.strict_limit;
    state.lanes = args.assist;
    state.work_tokens = args.work_tokens;
    if let Some(path) = args.skills {
        if path.metadata()?.len() > 65536 {
            return Err("Skills file exceeds 64 KiB".into());
        }
        state.skills = serde_json::from_reader(std::fs::File::open(path)?)?;
        if state.skills.values().any(|s| s.chars().count() > 320) {
            return Err("Each skill must fit 320 characters".into());
        }
    }
    match args.command {
        Command::Inspect { task } => {
            let mut body = json!({"messages":[{"role":"user","content":task}]});
            let p = state.prepare(&mut body);
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &json!({"route":p.route,"direct":p.answer,"added":p.hint,"location":p.location})
                )?
            );
        }
        Command::Ask {
            model,
            task,
            show_id,
        } => {
            println!("{}", ask(&state, &model, &task, show_id).await?);
        }
        Command::Patch {
            file,
            task,
            retry,
            model,
        } => {
            if !file.is_file() || file.metadata()?.len() > 65536 {
                return Err("Choose a source file of at most 64 KiB".into());
            }
            let source = std::fs::read_to_string(&file)?;
            if source.contains('\0') {
                return Err("Expected UTF-8 source text".into());
            }
            // This has its own strict output shape. Never prepend a second skill.
            state.lean = true;
            let prompt = patch::prompt(&task, &source);
            let mut candidate = patch::apply(&source, &ask(&state, &model, &prompt, false).await?);
            if retry {
                if let Err(error) = &candidate {
                    let next = format!("Previous edit rejected: {error}\n{prompt}");
                    candidate = patch::apply(&source, &ask(&state, &model, &next, false).await?);
                }
            }
            print!("{}", candidate?);
        }
        Command::Serve { port } => {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
            if listener.local_addr()?.port() == state.port {
                return Err("Choose a port different from the upstream server".into());
            }
            // Translate the interpreters while the first client connects.
            harness::warm();
            eprintln!(
                "SwitchBlade listening on http://{}/v1",
                listener.local_addr()?
            );
            axum::serve(listener, proxy::router(Arc::new(state)))
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
        _ => unreachable!(),
    }
    Ok(())
}

async fn ask(state: &proxy::Server, model: &str, task: &str, show_id: bool) -> Result<String> {
    let body = json!({"model":model,"messages":[{"role":"user","content":task}],"stream":false});
    let (response, body) = state.respond(Some(body)).await.into_parts();
    let status = response.status;
    let bytes = axum::body::to_bytes(body, 8 * 1024 * 1024).await?;
    if show_id {
        if let Some(id) = response
            .headers
            .get("x-lash-id")
            .and_then(|v| v.to_str().ok())
        {
            eprintln!("x-lash-id: {id}");
        }
    }
    let data: serde_json::Value = serde_json::from_slice(&bytes)?;
    if !status.is_success() {
        return Err(format!("{status}: {}", data["error"]["message"]).into());
    }
    if response
        .headers
        .get(relay::ANSWER)
        .is_some_and(|by| by == "computed" || by == "checked")
    {
        eprintln!("Computed from the model's reading of the question. Check it.");
    }
    Ok(data["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("Expected a text completion")?
        .to_owned())
}
