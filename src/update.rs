//! `lash update`: the installer, carried along, so that an installed copy can
//! find and install a newer release by itself. It contacts GitHub only when it
//! is asked to, or once a day after `--auto`.
use std::{error::Error, process::Command};

#[derive(clap::Args)]
pub struct Options {
    /// Only say whether a newer release exists
    #[arg(long, conflicts_with_all = ["auto", "manual"])]
    check: bool,
    /// Also look once a day from now on, and install what is new
    #[arg(long, conflicts_with = "manual")]
    auto: bool,
    /// Stop the daily updates. The program stays
    #[arg(long)]
    manual: bool,
}

/// The switch of the installer for these options.
fn switch(options: &Options, windows: bool) -> Option<&'static str> {
    let (unix, power) = match options {
        Options { check: true, .. } => ("--check", "-Check"),
        Options { auto: true, .. } => ("--auto-update", "-AutoUpdate"),
        Options { manual: true, .. } => ("--disable-auto-update", "-DisableAutoUpdate"),
        _ => return None,
    };
    Some(if windows { power } else { unix })
}

pub fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let windows = cfg!(windows);
    let folder = std::env::temp_dir().join(format!("lash-update-{}", std::process::id()));
    // A folder that is there already is not ours.
    std::fs::create_dir(&folder)?;
    let (name, text) = if windows {
        ("install.ps1", include_str!("../install.ps1"))
    } else {
        ("install.sh", include_str!("../install.sh"))
    };
    let script = folder.join(name);
    let done = std::fs::write(&script, text).and_then(|()| {
        let mut command = if windows {
            let mut command = Command::new("powershell.exe");
            command.args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ]);
            command
        } else {
            Command::new("bash")
        };
        command.arg(&script).args(switch(options, windows)).status()
    });
    std::fs::remove_dir_all(&folder)?;
    match done? {
        status if status.success() => Ok(()),
        _ => Err("The update did not finish. The installed program was not changed.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_has_a_switch_the_installers_know() {
        let options = |check, auto, manual| Options {
            check,
            auto,
            manual,
        };
        assert_eq!(switch(&options(false, false, false), false), None);
        for o in [
            options(true, false, false),
            options(false, true, false),
            options(false, false, true),
        ] {
            let unix = format!("    {})", switch(&o, false).unwrap());
            assert!(include_str!("../install.sh").contains(&unix), "{unix}");
            let power = format!("[switch]${}", &switch(&o, true).unwrap()[1..]);
            assert!(include_str!("../install.ps1").contains(&power), "{power}");
        }
    }
}
