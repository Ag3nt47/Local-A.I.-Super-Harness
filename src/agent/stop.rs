//! Whether a reply is complete, so that nobody waits for talk after the code.
use super::format::Copied;
use std::collections::HashSet;

/// Labels of blocks that show something and are not the code asked for.
const SHOWN: [&str; 11] = [
    "text",
    "txt",
    "plain",
    "plaintext",
    "output",
    "console",
    "log",
    "bash",
    "sh",
    "shell",
    "diff",
];

/// Endings of files a model may write.
const ENDINGS: [&str; 41] = [
    "py", "pyi", "js", "jsx", "mjs", "cjs", "ts", "tsx", "rs", "go", "c", "h", "cc", "cpp", "hpp",
    "cs", "java", "kt", "rb", "php", "swift", "scala", "lua", "sh", "sql", "html", "css", "scss",
    "vue", "json", "toml", "yaml", "yml", "ini", "cfg", "xml", "csv", "md", "txt", "rst", "lock",
];

/// A model that writes one line this often in a row does not find its way out.
const LOOP: usize = 24;
/// So many lines of talk after the code explain it. Fewer may lead to more.
const TALK: usize = 3;

/// The fence that opened a block.
struct Fence<'a> {
    ticks: usize,
    indent: &'a str,
    label: String,
}

impl<'a> Fence<'a> {
    fn read(line: &'a str) -> Option<Self> {
        let text = line.trim_start();
        let info = text.trim_start_matches('`');
        let ticks = text.len() - info.len();
        (ticks >= 3).then(|| Self {
            ticks,
            indent: &line[..line.len() - text.len()],
            label: info
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase(),
        })
    }

    /// A Markdown file has fences of its own. Which one ends it, only the end
    /// of the reply tells.
    fn closed_by(&self, other: &Self) -> bool {
        let label = self.label.as_str();
        !(label == "markdown" || label == "md" || label.ends_with(".md"))
            && other.label.is_empty()
            && other.ticks >= self.ticks
            && other.indent == self.indent
    }

    fn holds_code(&self) -> bool {
        !self.label.is_empty() && !SHOWN.contains(&self.label.as_str())
    }
}

/// Whether a line outside of a block may be the title of the next one.
fn announces(line: &str) -> bool {
    let line = line.trim();
    let file = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        word.rsplit_once('.')
            .is_some_and(|(name, end)| !name.is_empty() && ENDINGS.contains(&end))
    };
    line.starts_with('#')
        || line.starts_with("**")
        || line.starts_with("__")
        || line.ends_with(':')
        || line.split_whitespace().any(file)
}

/// Whether a line is nothing but the name of a file with code.
fn is_path(line: &str) -> bool {
    let line = line.trim_matches(|c: char| "#*`:".contains(c) || c.is_whitespace());
    !line.contains(char::is_whitespace)
        && line.rsplit_once('.').is_some_and(|(name, end)| {
            !name.is_empty() && ENDINGS.contains(&end) && !matches!(end, "md" | "txt" | "rst")
        })
}

/// Whether a line is a row of values. A board or a table may have any number
/// of equal ones.
fn is_data(line: &str) -> bool {
    line.ends_with(',') || !line.contains(char::is_alphabetic)
}

/// What the lines of a reply show that have ended.
#[derive(Default)]
pub struct Seen<'a> {
    open: Option<Fence<'a>>,
    /// A block of code has ended.
    code: bool,
    lines: Vec<&'a str>,
    /// Lines of talk since the last block or title.
    talk: usize,
    /// The model writes the same line over and over.
    pub circles: bool,
    /// How far the open block has come in a copy of the prompt.
    copied: Copied,
    /// The last line outside of a block was the path of a file, so the next
    /// block is that file, whatever its label says.
    titled: bool,
    /// Lines of the open block, and whether the last was the path of a file.
    body: (usize, bool),
    /// A block held only a path. The code may follow without a fence.
    bare: bool,
}

impl<'a> Seen<'a> {
    pub fn of(reply: &'a str) -> Self {
        let mut seen = Self::default();
        let text = reply
            .rfind("</think>")
            .map_or(reply, |at| &reply[at + "</think>".len()..]);
        if text.trim_start().starts_with("<think>") {
            return seen;
        }
        let (mut last, mut times) = ("", 0);
        for line in text.split_inclusive('\n') {
            let Some(line) = line.strip_suffix('\n') else {
                break;
            };
            let line = line.trim_end();
            times = if line == last { times + 1 } else { 1 };
            last = line;
            seen.circles |=
                times >= LOOP && line.trim_start().chars().count() >= 10 && !is_data(line);
            seen.line(line);
        }
        seen
    }

    fn line(&mut self, line: &'a str) {
        let fence = Fence::read(line);
        if self.bare && !line.is_empty() {
            self.bare = false;
            if fence.is_none() {
                self.begin(Fence {
                    ticks: 3,
                    indent: "",
                    label: String::new(),
                });
            }
        }
        match (fence, &self.open) {
            // A copy of the prompt has the tests in blocks of their own.
            (Some(_), Some(_)) if self.copied == Copied::Above => {}
            (Some(end), Some(start)) if start.closed_by(&end) => {
                if self.body == (1, true) {
                    (self.titled, self.bare) = (true, true);
                } else {
                    self.code |= start.holds_code();
                }
                self.open = None;
            }
            (Some(start), None) => self.begin(start),
            (_, Some(start)) => {
                if !line.is_empty() {
                    self.body = (self.body.0 + 1, is_path(line));
                }
                if start.holds_code() {
                    self.copied = self.copied.after(line);
                    self.lines.push(line.trim());
                }
            }
            (None, None) if line.is_empty() => {}
            (None, None) if announces(line) => (self.talk, self.titled) = (0, is_path(line)),
            (None, None) => (self.talk, self.titled) = (self.talk + 1, false),
        }
    }

    fn begin(&mut self, mut start: Fence<'a>) {
        if std::mem::take(&mut self.titled) && !start.holds_code() {
            start.label = "code".into();
        }
        self.open = Some(start);
        self.talk = 0;
        self.body = (0, false);
        self.copied = Copied::default();
    }

    /// Whether the model copies the prompt and is past the files in it.
    pub fn copies(&self) -> bool {
        self.open.is_some() && self.copied == Copied::Below
    }

    /// Whether any code differs from what the prompt shows. Some models quote
    /// the present code before they change it.
    pub fn is_new_to(&self, prompt: &str) -> bool {
        let shown: HashSet<&str> = prompt.lines().map(str::trim).collect();
        self.lines.iter().any(|line| !shown.contains(line))
    }
}

/// Whether the text so far holds all that was asked for: a block of code has
/// ended and the model talks on, or it writes the same line over and over, or
/// it copies the prompt and has the code behind it.
/// A line counts once it has ended.
pub fn complete(reply: &str) -> bool {
    let seen = Seen::of(reply);
    seen.circles || seen.copies() || (seen.code && seen.open.is_none() && seen.talk >= TALK)
}

#[cfg(test)]
mod tests {
    use super::{complete, Seen};

    const CODE: &str = "It is wrong.\n\n```python\ndef a():\n    return 1\n```\n";

    const TALK: &str = "This sets x.\nIt was wrong.\nThen look.\n";

    #[test]
    fn code_the_prompt_shows_is_not_new() {
        let shown = "== a.py\ndef a():\n    return 1\n\nNAME = 1\n";
        assert!(!Seen::of(CODE).is_new_to(shown));
        let changed = CODE.replace("return 1", "return 2");
        assert!(Seen::of(&changed).is_new_to(shown));
        // What is only shown, such as an error, is no code.
        assert!(!Seen::of("```text\nKeyError\n```\n").is_new_to(shown));
    }

    #[test]
    fn a_reply_is_complete_when_talk_follows_the_code() {
        for talk in [
            "\nIt returns 1.\nIt was 2.\nThat was wrong.\n",
            "It returns 1.\n\nIt was 2.\n\nThat was wrong.\nMore",
            "\n**Explanation:**\n\n- It returns 1.\n- Not 2.\n- Nor 3.\n",
        ] {
            assert!(complete(&format!("{CODE}{talk}")), "{talk}");
        }
    }

    #[test]
    fn a_reply_that_may_go_on_with_code_is_not_complete() {
        for more in [
            "",
            "\n\n",
            // Only a line that has ended is judged.
            "\nIt returns 1.\nIt was 2.\nThat was wrong.",
            "\nIt has to give 2 instead.\n",
            "\nIt is used below.\nThat needs a change.\n",
            "\nOne.\nTwo.\nThree.\n```python\ndef b():\n",
            "\n**shop/b.py**\n",
            "\n## The other file\n",
            "\nshop/b.py\n",
            "\nThe same in `shop/b.py`, which calls it.\n",
            "\nThe caller needs a change too:\n",
            "\n```python\ndef b():\n    return 2\n",
            "\n**shop/b.py**\n```python\ndef b():\n    return 2\n```\n",
        ] {
            assert!(!complete(&format!("{CODE}{more}")), "{more}");
        }
    }

    #[test]
    fn what_is_complete_and_what_is_not() {
        let same = |line: &str, n: usize| format!("```python\n{}", format!("{line}\n").repeat(n));
        let table = [
            (
                "no code",
                "I cannot do this.\nIt is too hard.\n".into(),
                false,
            ),
            ("no label", format!("```\nx = 1\n```\n{TALK}"), false),
            (
                "no label, but a path above",
                format!("a.py\n```\nx = 1\n```\n{TALK}"),
                true,
            ),
            (
                "a path in talk above",
                format!("It is in a.py now.\n```\nx = 1\n```\n{TALK}"),
                false,
            ),
            (
                "a text with blocks of its own",
                format!("README.md\n```\n# Use\n```\nrun()\n```\n{TALK}"),
                false,
            ),
            (
                "a path in a block, then bare code",
                "```python\na.py\n```\na = 1\nb = 2\nc = 3\nd = 4\n".into(),
                false,
            ),
            (
                "a path in a block, bare code and talk",
                format!("```python\na.py\n```\na = 1\nb = 2\nc = 3\nd = 4\n```\n{TALK}"),
                true,
            ),
            (
                "a path in a block, then a block",
                format!("```\na.py\n```\n\n```\na = 1\n```\n{TALK}"),
                true,
            ),
            ("no end", format!("```python\nx = 1\n{TALK}"), false),
            (
                "an error is shown first",
                format!("```text\nKeyError: 'a'\n```\n{TALK}"),
                false,
            ),
            (
                "an error is shown, then the code comes",
                format!("```text\nKeyError\n```\nNo key.\n```python\nx = 1\n```\n{TALK}"),
                true,
            ),
            ("three equal short lines", same("}", 3), false),
            ("many equal short lines", same("    }", 90), false),
            ("equal calls", same("    total += 1", 23), false),
            ("too many equal calls", same("    total += 1", 24), true),
            ("a board", same("    [0, 0, 0, 0],", 90), false),
            ("a board of names", same("    [None, None],", 90), false),
            ("a drawn board", same("##########", 90), false),
            (
                "equal lines with others between",
                same("    total += 1\n    count += 1", 40),
                false,
            ),
            (
                "a fence inside a Markdown file",
                format!("```markdown\n# Use\n```python\nrun()\n```\n{TALK}"),
                false,
            ),
            (
                "a fence inside a longer one",
                format!("````python\nA = '''\n```\nrun()\n```\n{TALK}"),
                false,
            ),
            (
                "a fence inside a docstring",
                format!("```python\ndef a():\n    '''\n    ```\n    a()\n    ```\n{TALK}"),
                false,
            ),
            (
                "a copy of the prompt, still at its files",
                "```python\n# Goal\nGo\n\n# Current content\n== a.py\nx = 1\n".into(),
                false,
            ),
            (
                "a copy of the prompt, past its files",
                "```python\n# Goal\nGo\n\n# Current content\n== a.py\nx = 1\n\n# Now\n".into(),
                true,
            ),
            (
                "a copy of a prompt that quotes a test",
                "```python\n# Goal\nGo\n```\nassert x\n```\n# Current content\n== a.py\nx = 1\n\n# Now\n"
                    .into(),
                true,
            ),
            (
                "code that goes on with the prompt",
                "```python\nx = 1\n\n# A way that works: Errors\n".into(),
                true,
            ),
            (
                "code that goes on with other files",
                "```python\nx = 1\n\n# Other files\n== a.py\n".into(),
                true,
            ),
            (
                "a comment about other files",
                "```python\nx = 1\n\n# Other files\ny = 1\n".into(),
                false,
            ),
            (
                "a comment like a heading",
                "```python\nx = 1\n# Current content\ny = 1\n# Now\n".into(),
                false,
            ),
            (
                "code in the thoughts",
                format!("<think>\n```python\nx = 1\n```\n{TALK}"),
                false,
            ),
            (
                "code after the thoughts",
                format!("<think>\nHm.\n</think>\n```python\nx = 1\n```\n{TALK}"),
                true,
            ),
            (
                "line ends of Windows",
                format!(
                    "```python\r\nx = 1\r\n```\r\n{}",
                    TALK.replace('\n', "\r\n")
                ),
                true,
            ),
        ];
        for (name, reply, want) in table {
            assert_eq!(complete(&reply), want, "{name}");
        }
    }
}
