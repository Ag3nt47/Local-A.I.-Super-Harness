//! Fit the sandbox to the machine it runs on. The time a program may take
//! follows the measured speed of the interpreter, so a program that fits on
//! the reference machine fits on a slower one and a runaway program ends
//! sooner on a faster one. The number of prepared instances follows the
//! processors and the memory. Nothing here changes an answer.
use std::time::Duration;

/// Time allowed for one program on the reference machine.
pub(crate) const BASE: Duration = Duration::from_millis(300);
/// What the calibration loop takes on the reference machine, a shared
/// four-processor x86 host.
pub(crate) const REFERENCE: Duration = Duration::from_micros(REFERENCE_US);
const REFERENCE_US: u64 = 8_000;
/// A fixed loop for the Python guest and the value it must return.
pub(crate) const LOOP: (&str, &str) = ("t = 0\nfor i in range(20000):\n    t += i\nt", "199990000");

pub(crate) struct Machine {
    pub cores: usize,
    /// Memory this process may still take, in MiB, where the system says.
    pub memory: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    /// Prepared Python instances. Each holds tens of megabytes.
    pub heavy: usize,
    /// Prepared JavaScript and SQLite instances, per guest.
    pub light: usize,
    /// Keep instances prepared at all.
    pub prepare: bool,
}

/// `LASH_PACE=off` keeps the fixed settings of the reference machine.
pub(crate) fn enabled() -> bool {
    !std::env::var("LASH_PACE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("off"))
}

pub(crate) fn machine() -> Machine {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let field = |text: &str, key: &str| -> Option<u64> {
        let line = text.lines().find(|line| line.starts_with(key))?;
        line.split_whitespace().nth(1)?.parse().ok()
    };
    // Linux reports both. A container limit below the free memory wins.
    let free = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| field(&text, "MemAvailable:"))
        .map(|kib| kib / 1024);
    let limit = std::fs::read_to_string("/sys/fs/cgroup/memory.max")
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        .map(|bytes| bytes / (1024 * 1024));
    let memory = match (free, limit) {
        (Some(free), Some(limit)) => Some(free.min(limit)),
        (free, limit) => free.or(limit),
    };
    Machine { cores, memory }
}

/// The fixed settings, which are also what the reference machine gets.
pub(crate) const FIXED: Fit = Fit {
    heavy: 2,
    light: 4,
    prepare: true,
};

pub(crate) fn fit(machine: &Machine) -> Fit {
    let room = |each: u64| {
        machine
            .memory
            .map_or(usize::MAX, |mib| (mib / each) as usize)
    };
    Fit {
        heavy: (machine.cores / 2).clamp(1, 4).min(room(256)).max(1),
        light: machine.cores.clamp(2, 8).min(room(64)).max(1),
        prepare: machine.memory.is_none_or(|mib| mib >= 192),
    }
}

/// The allowance for a machine whose calibration loop took `measured`, or
/// the widest one when the loop did not finish.
pub(crate) fn allowance(measured: Option<Duration>) -> Duration {
    let Some(measured) = measured else {
        return BASE * 8;
    };
    let micros = (measured.as_micros() as u64).clamp(REFERENCE_US / 2, REFERENCE_US * 8);
    Duration::from_micros(BASE.as_micros() as u64 * micros / REFERENCE_US)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instances_follow_processors_and_memory() {
        let on = |cores, memory| fit(&Machine { cores, memory });
        assert_eq!(
            on(4, None),
            Fit {
                heavy: 2,
                light: 4,
                prepare: true
            }
        );
        assert_eq!(
            on(1, Some(8192)),
            Fit {
                heavy: 1,
                light: 2,
                prepare: true
            }
        );
        assert_eq!(
            on(32, Some(65536)),
            Fit {
                heavy: 4,
                light: 8,
                prepare: true
            }
        );
        assert_eq!(
            on(8, Some(400)),
            Fit {
                heavy: 1,
                light: 6,
                prepare: true
            }
        );
        assert_eq!(
            on(8, Some(100)),
            Fit {
                heavy: 1,
                light: 1,
                prepare: false
            }
        );
    }

    #[test]
    fn allowance_follows_measured_speed_within_bounds() {
        assert_eq!(allowance(Some(REFERENCE)), BASE);
        assert_eq!(allowance(Some(REFERENCE * 3)), BASE * 3);
        assert_eq!(allowance(Some(REFERENCE / 10)), BASE / 2);
        assert_eq!(allowance(Some(REFERENCE * 100)), BASE * 8);
        assert_eq!(allowance(None), BASE * 8);
    }
}
