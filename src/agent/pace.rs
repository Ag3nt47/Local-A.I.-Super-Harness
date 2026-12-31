//! How long a reply will take, told from the ones before it. A server reads a
//! prompt at one speed and writes at another, and it need not read again what
//! the last prompt began with. There is no clock in here, only arithmetic.

/// A prompt with less new text than this tells nothing about reading.
const LEAST: usize = 400;
/// Older replies than this many do not count.
const RECENT: usize = 5;
/// A reply is worth its time only if at least this much of it can come.
const USEFUL: f64 = 60.0;

/// The speed of one model.
#[derive(Clone, Debug, Default)]
pub struct Pace {
    /// The last prompt the model read.
    last: String,
    /// Milliseconds for each new character, one entry a reply.
    reading: Vec<f64>,
    /// Milliseconds for each token written, one entry a reply.
    writing: Vec<f64>,
}

/// The middle value. Of two, the smaller: a reply that was held up by
/// something else must not make the model look slow.
fn middle(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(sorted.len().checked_sub(1)? / 2).copied()
}

fn keep(values: &mut Vec<f64>, next: f64) {
    values.push(next);
    if values.len() > RECENT {
        values.remove(0);
    }
}

impl Pace {
    /// How much of a prompt the model has not just read.
    pub fn fresh(&self, prompt: &str) -> usize {
        let same = prompt
            .bytes()
            .zip(self.last.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        prompt.len() - same
    }

    /// Remember a prompt whose reply was not timed.
    pub fn read(&mut self, prompt: String) {
        self.last = prompt;
    }

    /// Learn from a reply to a prompt: when its first piece came, when it
    /// ended, and how many tokens it had.
    pub fn learn(&mut self, prompt: String, first_ms: u64, ms: u64, tokens: usize) {
        let fresh = self.fresh(&prompt);
        self.read(prompt);
        if first_ms == 0 || fresh < LEAST {
            return;
        }
        if let Some(steps) = tokens.checked_sub(1).filter(|n| *n > 0) {
            keep(&mut self.reading, first_ms as f64 / fresh as f64);
            let writing = ms.saturating_sub(first_ms) as f64;
            keep(&mut self.writing, writing / steps as f64);
        }
    }

    /// Milliseconds for a reply of `tokens` to a prompt. None before two
    /// replies were timed.
    pub fn forecast(&self, prompt: &str, tokens: usize) -> Option<u64> {
        let (reading, writing) = self.speeds()?;
        Some((reading * self.fresh(prompt) as f64 + writing * tokens as f64) as u64)
    }

    /// Milliseconds that a reply to a prompt needs before it can be of use.
    pub fn least(&self, prompt: &str) -> Option<u64> {
        let (reading, writing) = self.speeds()?;
        Some((1.25 * reading * self.fresh(prompt) as f64 + USEFUL * writing) as u64)
    }

    fn speeds(&self) -> Option<(f64, f64)> {
        if self.reading.len() < 2 {
            return None;
        }
        Some((middle(&self.reading)?, middle(&self.writing)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompt(name: char, len: usize) -> String {
        name.to_string().repeat(len)
    }

    #[test]
    fn two_replies_tell_how_long_the_next_one_takes() {
        let mut pace = Pace::default();
        assert_eq!(pace.forecast(&prompt('a', 1000), 100), None);
        // 2 ms a character, 100 ms a token.
        pace.learn(prompt('a', 1000), 2000, 3000, 11);
        assert_eq!(pace.least(&prompt('b', 1000)), None, "one is not enough");
        pace.learn(prompt('b', 2000), 4000, 14_000, 101);
        assert_eq!(pace.forecast(&prompt('c', 1000), 100), Some(12_000));
        assert_eq!(pace.least(&prompt('c', 1000)), Some(8500));
    }

    #[test]
    fn what_the_last_prompt_began_with_costs_nothing() {
        let mut pace = Pace::default();
        for name in ['a', 'b'] {
            pace.learn(prompt(name, 1000), 1000, 2000, 11);
        }
        let longer = prompt('b', 1000) + &prompt('c', 500);
        assert_eq!(pace.fresh(&longer), 500);
        assert_eq!(pace.forecast(&longer, 0), Some(500));
        pace.read(longer.clone());
        assert_eq!(pace.forecast(&longer, 0), Some(0));
    }

    #[test]
    fn replies_that_tell_nothing_are_not_counted() {
        let mut pace = Pace::default();
        // Not timed, hardly anything to read, nothing written.
        pace.learn(prompt('a', 1000), 0, 9000, 50);
        pace.learn(prompt('a', 1100), 900, 9000, 50);
        pace.learn(prompt('b', 1000), 900, 900, 0);
        pace.learn(prompt('c', 1000), 900, 900, 1);
        pace.learn(prompt('d', 1000), 1000, 2000, 11);
        assert_eq!(pace.least(&prompt('e', 1000)), None);
    }

    #[test]
    fn one_slow_reply_does_not_count() {
        let mut pace = Pace::default();
        // The first one waited until the model was loaded.
        pace.learn(prompt('a', 1000), 60_000, 61_000, 11);
        pace.learn(prompt('b', 1000), 1000, 2000, 11);
        assert_eq!(pace.forecast(&prompt('c', 1000), 0), Some(1000));
        for name in ['c', 'd', 'e', 'f', 'g'] {
            pace.learn(prompt(name, 1000), 3000, 4000, 11);
        }
        // A machine that became slower is seen as slower.
        assert_eq!(pace.forecast(&prompt('h', 1000), 0), Some(3000));
    }
}
