//! A task cut into its tables and the lines around them.

use super::exact::{dec, whole};
use super::talk;

/// A table: a header line and rows with the same number of cells.
pub(super) struct Grid<'a> {
    /// The short line above the header, in lower case; empty when there is none.
    pub title: String,
    /// Lower case, underscores read as spaces.
    pub head: Vec<String>,
    pub rows: Vec<Vec<&'a str>>,
}

impl<'a> Grid<'a> {
    pub(super) fn cells(&self, col: usize) -> impl Iterator<Item = &'a str> + '_ {
        self.rows
            .iter()
            .map(move |r| r.get(col).copied().unwrap_or(""))
    }

    pub(super) fn is_number(&self, col: usize) -> bool {
        self.cells(col).all(|c| dec(c).is_some())
    }

    pub(super) fn is_whole(&self, col: usize) -> bool {
        self.cells(col).all(|c| whole(c).is_some())
    }

    pub(super) fn is_flag(&self, col: usize) -> bool {
        self.cells(col).all(|c| flag(c).is_some())
    }

    /// The different values of a column, in the order they first appear.
    pub(super) fn distinct(&self, col: usize) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        for v in self.cells(col) {
            if !out.contains(&v) {
                out.push(v);
            }
        }
        out
    }

    /// True when every cell of the column is a word or two, none empty.
    pub(super) fn is_text(&self, col: usize) -> bool {
        self.cells(col).all(|c| {
            !c.is_empty() && dec(c).is_none() && c.bytes().any(|b| b.is_ascii_alphabetic())
        })
    }
}

pub(super) fn flag(cell: &str) -> Option<bool> {
    match cell.to_ascii_lowercase().as_str() {
        "yes" | "y" | "true" => Some(true),
        "no" | "n" | "false" => Some(false),
        _ => None,
    }
}

/// The task cut into tables and the lines around them.
pub(super) struct Page<'a> {
    pub grids: Vec<Grid<'a>>,
    /// Lines outside the tables, in order.
    pub lines: Vec<&'a str>,
}

fn cells_of(line: &str, sep: char) -> Vec<&str> {
    let mut line = line.trim();
    // A table drawn with outer bars loses them.
    if sep == '|' && line.starts_with('|') {
        line = line.strip_prefix('|').unwrap_or(line);
        line = line.strip_suffix('|').unwrap_or(line);
    }
    line.split(sep).map(str::trim).collect()
}

fn header(line: &str) -> Option<(char, Vec<String>)> {
    let sep = ['|', '\t', ','].into_iter().find(|&c| line.contains(c))?;
    let head: Vec<String> = cells_of(line, sep)
        .iter()
        .map(|c| c.to_ascii_lowercase().replace('_', " "))
        .collect();
    let named = |h: &String| {
        h.starts_with(|c: char| c.is_ascii_lowercase())
            && h.len() <= 24
            && h.split(' ').count() <= 3
            && h.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' ')
    };
    let distinct = head
        .iter()
        .enumerate()
        .all(|(i, h)| !head.iter().skip(i + 1).any(|o| o == h));
    ((2..=12).contains(&head.len()) && head.iter().all(named) && distinct).then_some((sep, head))
}

impl<'a> Page<'a> {
    pub(super) fn read(task: &'a str) -> Option<Page<'a>> {
        let all: Vec<&str> = task.lines().map(str::trim).collect();
        let mut grids = Vec::new();
        let mut lines: Vec<&str> = Vec::new();
        let mut i = 0;
        while let Some(line) = all.get(i).copied() {
            i += 1;
            if line.is_empty() {
                // An empty line keeps what follows from being read as a title's table.
                lines.push("");
                continue;
            }
            let Some((sep, head)) = header(line) else {
                lines.push(line);
                continue;
            };
            let mut rows: Vec<Vec<&str>> = Vec::new();
            let mut j = i;
            while let Some(next) = all.get(j).copied() {
                let ruled = !next.is_empty()
                    && next.bytes().all(|b| matches!(b, b'-' | b':' | b'|' | b' '));
                if ruled {
                    j += 1;
                    continue;
                }
                let mut cells = cells_of(next, sep);
                // Trimming the line took the tab before an empty last cell.
                if sep == '\t' && cells.len() + 1 == head.len() {
                    cells.push("");
                }
                let short = cells
                    .iter()
                    .all(|c| c.len() <= 48 && c.split(' ').count() <= 5);
                if next.is_empty() || cells.len() != head.len() || !short {
                    break;
                }
                rows.push(cells);
                j += 1;
            }
            if rows.len() < 2 || rows.len() > 200 {
                lines.push(line);
                continue;
            }
            i = j;
            // A short line right above the header names the table.
            let title = match lines.last().copied() {
                Some(t)
                    if !t.is_empty()
                        && t.split(' ').count() <= 4
                        && !t.contains(['.', '?', '!', ',', '|', '='])
                        && !talk::turning(t) =>
                {
                    lines.pop();
                    t.trim_end_matches(':').to_ascii_lowercase()
                }
                _ => String::new(),
            };
            grids.push(Grid { title, head, rows });
            lines.push("");
        }
        (grids.len() <= 4 && lines.len() <= 400).then_some(Page { grids, lines })
    }
}

/// The task in plain ASCII: the usual typographic dashes, quotes, crosses and
/// currency signs are rewritten; any other character outside ASCII defers.
pub(super) fn ascii(task: &str) -> Option<std::borrow::Cow<'_, str>> {
    if task.is_ascii() {
        return Some(std::borrow::Cow::Borrowed(task));
    }
    let mut out = String::with_capacity(task.len());
    for c in task.chars() {
        match c {
            '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2212}' => {
                out.push('-');
            }
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            '\u{00d7}' => out.push('x'),
            '\u{00a0}' | '\u{2009}' | '\u{202f}' => out.push(' '),
            '\u{2026}' => out.push_str("..."),
            '\u{00a3}' | '\u{20ac}' => out.push('$'),
            '\u{2265}' => out.push_str(">="),
            '\u{2264}' => out.push_str("<="),
            '\u{2192}' => out.push_str("->"),
            '\u{21d2}' => out.push_str("=>"),
            '\u{2022}' => out.push('-'),
            c if c.is_ascii() => out.push(c),
            _ => return None,
        }
    }
    Some(std::borrow::Cow::Owned(out))
}
