//! Better use of the one model call a question may cost. A lane rewrites the
//! message for a question that no exact tool answered, and reads the reply.
//! Whatever a lane returns had the model's reply, so it is never `direct`.

#[path = "assist/form.rs"]
pub mod form;
#[path = "assist/own.rs"]
mod own;

/// The lanes that are switched on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lanes {
    /// Remind the model of the reply form and unwrap its reply.
    pub form: bool,
    /// Show the model what the question's own program gives.
    pub own: bool,
}

impl Lanes {
    /// Read `form,own`, `all` or `off`. An unknown name is an error that
    /// lists the names.
    pub fn read(list: &str) -> Result<Self, String> {
        let mut lanes = Self::default();
        match list.trim() {
            "off" => return Ok(lanes),
            "all" => {
                return Ok(Self {
                    form: true,
                    own: true,
                });
            }
            _ => (),
        }
        for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "form" => lanes.form = true,
                "own" => lanes.own = true,
                _ => {
                    return Err(format!(
                        "unknown lane {name:?}: give form, own or both with a comma between, or all or off alone"
                    ));
                }
            }
        }
        Ok(lanes)
    }

    /// Whether any lane is on.
    pub fn any(self) -> bool {
        self != Self::default()
    }
}

/// What becomes of the user's message.
pub enum Text {
    /// Put at the end of the message as it stands, hint included.
    After(String),
    /// Replaces the message, hint included.
    Whole(String),
}

/// What the model wrote.
pub struct Reply<'a> {
    pub text: &'a str,
    /// Stopped by the token limit.
    pub cut: bool,
}

/// What the client gets.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Relay what the model wrote, unchanged.
    Kept,
    /// The model's own answer without its wrapping.
    Shaped(String),
    /// Computed from the model's rules, which passed every check and allow
    /// one answer.
    Checked(String),
    /// Computed in the sandbox. Nothing proves that the model asked for the
    /// right thing.
    Computed(String),
    /// Nothing usable came back. The client gets this fixed sentence.
    Unsolved(&'static str),
}

pub type Finish = Box<dyn FnOnce(&Reply<'_>) -> Outcome + Send>;

/// One model call as a lane wants it made.
pub struct Ask {
    /// The route label in the log: `form`, `own` or `gap`.
    pub lane: &'static str,
    pub text: Text,
    /// Only ever set by lanes that are off by default.
    pub stop: &'static [&'static str],
    /// `None` leaves the client's limit alone.
    pub tokens: Option<u32>,
    /// May run the sandbox: call it off the runtime thread.
    pub finish: Finish,
}

/// The longest task a lane reads, the same as for the exact tools.
const LONGEST: usize = 4096;

/// The first lane that fits the question: `own`, then `form`. `room` is the
/// most tokens this call may generate, `None` when the client set no limit.
pub fn offer(task: &str, lanes: Lanes, room: Option<u32>) -> Option<Ask> {
    let task = task.trim();
    if task.len() > LONGEST || !lanes.any() {
        return None;
    }
    let form = form::read(task)?;
    let own = || own::offer(task, &form, room);
    let shape = || form::offer(task, &form, room);
    lanes
        .own
        .then(own)
        .flatten()
        .or_else(|| lanes.form.then(shape).flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Lanes = Lanes {
        form: true,
        own: true,
    };

    #[test]
    fn lanes_are_read_from_a_list() {
        let form = Lanes {
            form: true,
            own: false,
        };
        for (list, lanes) in [
            ("form", form),
            ("form,own", ALL),
            (" own , form ", ALL),
            ("form,,", form),
            ("all", ALL),
            (" off ", Lanes::default()),
            ("", Lanes::default()),
        ] {
            assert_eq!(Lanes::read(list), Ok(lanes), "{list:?}");
            assert_eq!(lanes.any(), lanes.form || lanes.own);
        }
        for list in ["form,shape", "form,off", "Own"] {
            let error = Lanes::read(list).unwrap_err();
            for name in ["form", "own", "all", "off"] {
                assert!(error.contains(name), "{error}");
            }
        }
    }

    #[test]
    fn nothing_is_offered_without_a_lane() {
        let task = "How many oars do six boats need? Reply with the whole number only.";
        assert!(offer(task, Lanes::default(), None).is_none());
    }

    #[test]
    fn an_over_long_task_is_left_alone() {
        let task = format!("{}Reply with the whole number only.", "oar ".repeat(1100));
        assert!(offer(&task, ALL, None).is_none());
    }
}
