//! Notice a model that is going nowhere: the same call again, a file state
//! that was there before, or the same failure after several edits.
use super::hash;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Watch {
    calls: HashMap<u64, usize>,
    states: Vec<String>,
    failures: HashMap<String, HashSet<String>>,
    idle: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stuck {
    /// The same call on the same files.
    Repeat,
    /// Back at files that were tried before.
    Circle,
    /// Different edits, one and the same failure.
    Same,
    /// Turn after turn without a change.
    Idle,
}

impl Stuck {
    pub fn why(self) -> &'static str {
        match self {
            Self::Repeat => "the same call twice with nothing changed",
            Self::Circle => "back at a version that failed before",
            Self::Same => "three different edits, the same failure",
            Self::Idle => "several turns without a change",
        }
    }
    /// What the model is told instead of its noisy past turns.
    pub fn pivot(self) -> &'static str {
        match self {
            Self::Repeat => "You already did exactly that. Its result is above. Do something different now.",
            Self::Circle => "That version was tried before and failed. Do not go back to it. Try a different idea.",
            Self::Same => "Your edits did not change this failure. The cause is somewhere else. Look at the place the failure names, or search for who calls it.",
            Self::Idle => "You have read enough. Make an edit now.",
        }
    }
}

impl Watch {
    /// A tool call about to run on files in `state`.
    pub fn call(&mut self, call: &str, state: &str) -> Option<Stuck> {
        let seen = self.calls.entry(hash(&[call, state])).or_default();
        *seen += 1;
        (*seen > 1).then_some(Stuck::Repeat)
    }

    /// The files after a turn, and how the check failed if it ran.
    pub fn after(&mut self, state: &str, failure: Option<&str>) -> Option<Stuck> {
        if self.states.last().is_some_and(|s| s == state) {
            self.idle += 1;
            return self.idle.is_multiple_of(3).then_some(Stuck::Idle);
        }
        self.idle = 0;
        let circle = self.states.iter().any(|s| s == state);
        self.states.push(state.into());
        if circle {
            return Some(Stuck::Circle);
        }
        let edits = self.failures.entry(failure?.into()).or_default();
        edits.insert(state.into());
        (edits.len() >= 3 && edits.len().is_multiple_of(3)).then_some(Stuck::Same)
    }

    /// The harness took the files back to `state`. That is no doing of the
    /// model, so the next turn without a change is no circle.
    pub fn back(&mut self, state: &str) {
        self.idle = 0;
        self.states.push(state.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_back_is_no_circle() {
        let mut w = Watch::default();
        w.after("a", None);
        w.after("b", Some("e"));
        w.back("a");
        assert_eq!(w.after("a", None), None, "only looked around");
        assert_eq!(w.after("b", Some("e")), Some(Stuck::Circle));
    }

    #[test]
    fn going_nowhere_is_noticed() {
        let mut w = Watch::default();
        assert_eq!(w.after("a", None), None);
        assert_eq!(w.call("read x", "a"), None);
        assert_eq!(w.call("read x", "a"), Some(Stuck::Repeat));
        assert_eq!(w.call("read x", "b"), None);
        assert_eq!(w.after("b", Some("e")), None);
        assert_eq!(w.after("a", Some("e")), Some(Stuck::Circle));
        assert_eq!(w.after("c", Some("e")), None);
        assert_eq!(w.after("d", Some("e")), Some(Stuck::Same));
        let idle: Vec<_> = (0..3).map(|_| w.after("d", None)).collect();
        assert_eq!(idle, [None, None, Some(Stuck::Idle)]);
    }
}
