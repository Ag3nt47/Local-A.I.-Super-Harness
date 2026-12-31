//! An agent loop for small local models. The harness owns the plan, the
//! workspace, the checks and the memory. The model fills in one small,
//! schema-bound reply at a time and is never asked whether it is finished:
//! a step is done when the checks say so.
//!
//! ```text
//! backend   one interface to Ollama, llama.cpp, LM Studio, vLLM and others
//! format    reply schemas, tolerant parsing, short corrective hints
//! trim      long output to a short digest, with the full text on disk
//! space     a shadow copy of the project with checkpoints, apply and undo
//! cage      sandboxed commands, withheld secrets
//! egress    the only way out: named hosts, credentials the model never sees
//! atlas     a map of files and symbols, exact search, relevant excerpts
//! tools     what a model may do, a few at a time
//! place     which functions a failure points at, and which a change touched
//! graph     the plan on disk
//! suite     what each test says, and a plan made from the ones that fail
//! needs     what a test calls that the code does not offer
//! probe     what a failing test called, and what came back
//! craft     short cards on techniques, shown when one fits
//! watch     repeated calls, going in circles, no progress
//! memory    scoped rules, lessons, recipes, tool notes, training pairs
//! profile   a short test of a model and the loop fitted to it
//! record    the event log, and pausing or steering a run from outside
//! stop      whether a reply is complete before the model ends it
//! pace      how long a reply will take
//! search    which step to take up next, and where to look
//! engine    planning, sampling, checking, reviewing, escalating
//! cases     failed or fixed runs kept as regression tests
//! bus       JSON-RPC and an event stream for other clients
//! ```
pub mod atlas;
pub mod backend;
pub mod bus;
pub mod cage;
pub mod cases;
pub mod craft;
pub mod egress;
pub mod engine;
pub mod format;
pub mod graph;
pub mod memory;
pub mod needs;
pub mod pace;
pub mod place;
pub mod probe;
pub mod profile;
pub mod record;
pub mod search;
pub mod space;
pub mod stop;
pub mod suite;
pub mod supply;
pub mod tools;
pub mod trim;
pub mod watch;

use std::path::{Path, PathBuf};

pub type Failure = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Failure>;

/// A stable 64-bit hash (FNV-1a), for names and comparisons on disk.
pub(crate) fn hash(parts: &[&str]) -> u64 {
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    for part in parts {
        for byte in part.bytes().chain([0xff]) {
            sum = (sum ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    sum
}

/// Replace a file in one step, so that a reader never sees half of it.
pub(crate) fn save(path: &Path, text: &str) -> Result<()> {
    let part = path.with_extension("part");
    std::fs::write(&part, text)?;
    std::fs::rename(part, path)?;
    Ok(())
}

/// Where runs, lessons and profiles live. `LASH_HOME` overrides it.
pub fn home() -> Result<PathBuf> {
    let base = match std::env::var_os("LASH_HOME") {
        Some(home) => PathBuf::from(home),
        None => std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|home| PathBuf::from(home).join(".lash"))
            .ok_or("Set LASH_HOME to a private directory")?,
    };
    private(&base)?;
    Ok(base)
}

/// Create a directory only its owner can read.
pub(crate) fn private(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub(crate) fn pattern(text: &str) -> regex::Regex {
    regex::Regex::new(text).expect("a pattern fixed at build time")
}
