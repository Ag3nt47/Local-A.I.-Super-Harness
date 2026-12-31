//! Long output never reaches the model whole. It gets the start, the lines
//! that matter and the end. The full text stays on disk.
use super::pattern;
use regex::Regex;
use std::{collections::HashSet, sync::LazyLock};

static TROUBLE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(?:error|errors|failed|failure|fail|panicked|exception|traceback|assert\w*|undefined|unresolved|mismatch\w*|expected|cannot|not found|fatal)\b|^E\s{2,}",
    )
});

pub struct Clip {
    pub text: String,
    /// Lines left out.
    pub cut: usize,
}

fn narrow(line: &str) -> String {
    const WIDE: usize = 200;
    let line = line.trim_end();
    if line.chars().count() <= WIDE {
        return line.into();
    }
    line.chars().take(WIDE).chain(" …".chars()).collect()
}

/// The first and last lines and the ones that report trouble, within about
/// `room` characters.
pub fn clip(text: &str, room: usize) -> Clip {
    let lines: Vec<&str> = text.lines().collect();
    let whole: usize = lines.iter().map(|l| l.len() + 1).sum();
    if whole <= room && lines.iter().all(|l| l.len() <= 200) {
        return Clip {
            text: text.trim_end().into(),
            cut: 0,
        };
    }
    let mut ends = 20usize;
    loop {
        let mut keep = vec![false; lines.len()];
        for (at, line) in lines.iter().enumerate() {
            keep[at] = at < ends || at + ends >= lines.len() || TROUBLE.is_match(line);
        }
        // A burst of failures is told by its first lines.
        let mut middle = 0;
        let inner = lines.len().saturating_sub(2 * ends);
        for keep in keep.iter_mut().skip(ends).take(inner).filter(|k| **k) {
            middle += 1;
            *keep = middle <= ends;
        }
        let mut out = String::new();
        let (mut gap, mut cut) = (0usize, 0usize);
        for (line, keep) in lines.iter().zip(&keep) {
            if *keep {
                if gap > 0 {
                    out.push_str(&format!("[{gap} lines left out]\n"));
                    gap = 0;
                }
                out.push_str(&narrow(line));
                out.push('\n');
            } else {
                gap += 1;
                cut += 1;
            }
        }
        if out.len() <= room || ends <= 2 {
            let end = out.floor_char_boundary(room.min(out.len()));
            return Clip {
                text: out[..end].trim_end().into(),
                cut,
            };
        }
        ends = ends * 2 / 3;
    }
}

/// A text that a person wrote: as it is where it fits. In a log the end of a
/// long line hardly matters. In a rule it may hold the rule.
pub fn prose(text: &str, room: usize) -> String {
    if text.len() <= room {
        text.trim_end().into()
    } else {
        clip(text, room).text
    }
}

/// A failure without the lines that only repeat its test, for a reader who has
/// that test at hand. The line that failed stays, or nobody could tell which
/// of several asserts it was.
pub fn without_test(log: &str, path: &str, source: &str) -> String {
    let own: HashSet<&str> = source.lines().map(str::trim).collect();
    let repeats = |l: &str| !l.trim().is_empty() && own.contains(l.trim());
    let marks = |l: &str| !l.trim().is_empty() && l.trim().chars().all(|c| "~^ ".contains(c));
    let lines: Vec<&str> = log.lines().collect();
    let mut keep = vec![true; lines.len()];
    let mut last: Option<std::ops::Range<usize>> = None;
    for (at, line) in lines.iter().enumerate() {
        // Python names the place, then prints the code there and marks a part.
        if line.trim_start().starts_with("File \"") && line.contains(&format!("{path}\"")) {
            let size = lines[at + 1..]
                .iter()
                .take_while(|l| repeats(l) || marks(l))
                .count();
            if size > 0 {
                // Of several such places the last one failed.
                if let Some(earlier) = last.replace(at..at + 1 + size) {
                    keep[earlier].fill(false);
                }
                for (keep, line) in keep[at + 1..].iter_mut().zip(&lines[at + 1..]).take(size) {
                    *keep = !marks(line);
                }
            }
        }
        // pytest prints the test down to the line that failed.
        if line.starts_with('>') {
            let above = lines[..at].iter().rev();
            let size = above
                .take_while(|l| repeats(l) || l.trim().is_empty())
                .count();
            keep[at - size..at].fill(false);
        }
    }
    let kept = lines.iter().zip(keep).filter(|(_, keep)| *keep);
    kept.map(|(line, _)| *line).collect::<Vec<_>>().join("\n")
}

/// What went wrong and where, in at most two lines.
pub fn cause(output: &str) -> String {
    static PLACE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r#"File "([^"]+)", line (\d+)|--> ([^\s:]+):(\d+)|([\w./\\-]+\.[A-Za-z]{1,5}):(\d+)"#,
        )
    });
    static NAMED: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"^(?:E\s+)?(?:[\w.]*(?:Error|Exception|Warning|Interrupt|Exit)\b.*|assert .*)$")
    });
    static PLAIN: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)^\s*(?:[^\s:]+:\d+(?::\d+)?:\s*)?(?:error|fatal|fail(?:ed|ure)?)\b(?:\[\w+\])?[:\s].*|panicked at|\bnot ok\b|assertion .*failed",
        )
    });
    let lines: Vec<&str> = output.lines().collect();
    // Python ends with the reason. Compilers start with it.
    let last = lines.iter().rposition(|l| NAMED.is_match(l.trim()));
    let first = lines.iter().position(|l| PLAIN.is_match(l));
    let Some(at) = last.or(first) else {
        let end = lines.iter().rev().find(|l| !l.trim().is_empty());
        return end.map_or("The check failed without output.".into(), |l| {
            narrow(l.trim())
        });
    };
    let mut why = narrow(lines[at].trim().trim_start_matches("E ").trim());
    // A panic puts its message on the next line.
    if lines[at].contains("panicked at") {
        if let Some(next) = lines.get(at + 1).filter(|l| !l.trim().is_empty()) {
            why = narrow(next.trim());
        }
    }
    let spot = |line: &str| {
        PLACE.captures_iter(line).find_map(|c| {
            let get = |i: usize| c.get(i).map(|m| m.as_str());
            let (file, line) = [(1, 2), (3, 4), (5, 6)]
                .into_iter()
                .find_map(|(f, l)| Some((get(f)?, get(l)?)))?;
            let outside = [
                "site-packages",
                "/usr/",
                "/rustc/",
                "node:",
                "node_modules",
                "/lib/python",
            ];
            (!outside.iter().any(|o| file.contains(o)))
                .then(|| format!("{}:{line}", file.trim_start_matches("./")))
        })
    };
    let place = spot(lines[at])
        .or_else(|| lines[..at].iter().rev().take(40).find_map(|l| spot(l)))
        .or_else(|| lines[at..].iter().take(12).find_map(|l| spot(l)));
    match place {
        Some(place) if !why.contains(&place) => format!("{why}\nat {place}"),
        _ => why,
    }
}

/// The same failure in another run: numbers, paths and addresses removed.
pub fn signature(cause: &str) -> String {
    static VARIES: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"0x[0-9a-f]+|\d+(?:\.\d+)?|(?:/[\w.-]+)+/"));
    VARIES
        .replace_all(cause.lines().next().unwrap_or(""), "#")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_logs_keep_the_ends_and_the_failures() {
        let mut log: Vec<String> = (1..=5000).map(|n| format!("step {n} ok")).collect();
        log[2500] = "tests/test_a.py:12: AssertionError: assert 3 == 4".into();
        let got = clip(&log.join("\n"), 4000);
        assert!(got.text.len() <= 4000 && got.cut > 4900);
        for part in [
            "step 1 ok",
            "assert 3 == 4",
            "step 5000 ok",
            "lines left out",
        ] {
            assert!(got.text.contains(part), "{part}");
        }
        assert_eq!(clip("a\nb\n", 100).text, "a\nb");
        assert!(clip(&"x".repeat(100_000), 3000).text.len() <= 3000);
        assert!(clip(&"é\n".repeat(100_000), 301).text.len() <= 301);
    }

    #[test]
    fn a_traceback_becomes_two_lines() {
        let python = "Traceback (most recent call last):\n  File \"/usr/lib/python3/unittest.py\", line 9, in run\n  File \"tests/t.py\", line 4, in test\n    f(1)\n  File \"app/core.py\", line 31, in f\n    return d[k]\nKeyError: 'k'\n";
        assert_eq!(cause(python), "KeyError: 'k'\nat app/core.py:31");
        let rust = "   Compiling x\nerror[E0308]: mismatched types\n --> src/lib.rs:7:5\n  |\n";
        assert_eq!(
            cause(rust),
            "error[E0308]: mismatched types\nat src/lib.rs:7"
        );
        let panic =
            "thread 'a' panicked at src/lib.rs:9:5:\nassertion `left == right` failed\n  left: 1\n";
        assert_eq!(
            cause(panic),
            "assertion `left == right` failed\nat src/lib.rs:9"
        );
        assert_eq!(cause("\n\nboom\n"), "boom");
        assert_eq!(cause(""), "The check failed without output.");
        assert!(cause("a.c:3:4: error: expected ';'").contains("expected ';'"));
    }

    #[test]
    fn a_signature_ignores_numbers_and_places() {
        assert_eq!(
            signature("KeyError: 12 in /tmp/a/x.py\nat x:1"),
            signature("KeyError: 7 in /home/b/x.py\nat x:9")
        );
    }

    #[test]
    fn prose_that_fits_keeps_its_long_lines() {
        let rule = format!("{}end", "long ".repeat(52));
        assert_eq!(prose(&format!("{rule}\n"), 300), rule);
        assert!(prose(&rule, 250).len() <= 250);
        assert!(!clip(&rule, 300).text.contains("end"));
    }

    #[test]
    fn a_failure_does_not_repeat_its_test() {
        let source = "    def test_a(self):\n        x = f(1)\n        self.assertEqual(\n            x, 2)\n        g(x)";
        let own =
            |line: &str| format!("  File \"/w/tests/test_a.py\", line 4, in test_a\n{line}\n");
        let theirs = "  File \"/w/app.py\", line 9, in f\n    return d[k]\n           ~^^^\n";
        let log = format!(
            "Traceback (most recent call last):\n{}{theirs}KeyError: 'k'\n\nDuring handling:\n{}AssertionError: 1 != 2\n- 1\n+ 2",
            own("    x = f(1)\n        ^^^^"),
            own("    self.assertEqual(\n    ~~~~~~~~~~~~~~~~^\n        x, 2)\n        ^^^^^")
        );
        let want = format!(
            "Traceback (most recent call last):\n{theirs}KeyError: 'k'\n\nDuring handling:\n{}AssertionError: 1 != 2\n- 1\n+ 2",
            own("    self.assertEqual(\n        x, 2)")
        );
        assert_eq!(without_test(&log, "tests/test_a.py", source), want);
        let pytest = "____ test_a ____\n\n    def test_a(self):\n        x = f(1)\n>       g(x)\n\ntests/test_a.py:5: \nE   ValueError: x";
        assert_eq!(
            without_test(pytest, "tests/test_a.py", source),
            "____ test_a ____\n>       g(x)\n\ntests/test_a.py:5: \nE   ValueError: x"
        );
        // Values that happen to look like the test are no repetition.
        let values = "AssertionError\n        g(x)\n^^^";
        assert_eq!(without_test(values, "tests/test_a.py", source), values);
    }
}
