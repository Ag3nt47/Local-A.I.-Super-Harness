//! Optional, read-only project snapshot. No model, shell, embedding service or disk cache.
//! Use only on a trusted tree. File and content filters are best effort, not a secret scanner.
//! Restart to pick up changes. Searches never touch the filesystem.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::Path;

const MAX_FILE: usize = 256 * 1024;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FILES: usize = 4096;
const MAX_ENTRIES: usize = 20_000;
const MAX_PASSAGES: usize = 64_000;
const MAX_POSTINGS: usize = 600_000;
const MAX_RESULTS: usize = 5;

struct Passage {
    file: usize,
    line: usize,
    body: String,
}

#[derive(Default)]
pub struct Index {
    paths: Vec<String>,
    passages: Vec<Passage>,
    // One hit per term per passage. Repeated references shouldn't outrank a definition.
    hits: HashMap<String, Vec<(u32, u8)>>,
    postings: usize,
}

struct Budget {
    entries: usize,
    bytes: usize,
}

impl Index {
    /// Reject a missing, redirected or unreadable root. Skip unreadable descendants.
    pub fn build(root: &Path) -> io::Result<Self> {
        let meta = fs::symlink_metadata(root)?;
        if !meta.is_dir() || redirected_or_hidden(&meta) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a real project directory",
            ));
        }
        let mut budget = Budget {
            entries: MAX_ENTRIES,
            bytes: MAX_BYTES,
        };
        let mut index = Self::default();
        index.visit(root, root, 0, &mut budget)?;
        Ok(index)
    }

    /// Number of files with indexed passages.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    fn visit(
        &mut self,
        root: &Path,
        dir: &Path,
        depth: usize,
        budget: &mut Budget,
    ) -> io::Result<()> {
        let mut entries: Vec<_> = fs::read_dir(dir)?.take(budget.entries).collect();
        budget.entries -= entries.len();
        entries.sort_by_key(|e| e.as_ref().ok().map(|e| e.file_name()));
        for entry in entries.into_iter().flatten() {
            if self.len() >= MAX_FILES
                || self.passages.len() >= MAX_PASSAGES
                || self.postings >= MAX_POSTINGS
                || budget.bytes == 0
            {
                break;
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if !allowed_name(name) {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if redirected_or_hidden(&meta) {
                continue;
            }
            if meta.is_dir() {
                if depth < 12 && budget.entries > 0 {
                    let _ = self.visit(root, &path, depth + 1, budget);
                }
            } else if meta.is_file()
                && source(name)
                && meta.len() <= MAX_FILE.min(budget.bytes) as u64
            {
                let Some(relative) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
                    continue;
                };
                if relative.len() > 300 {
                    continue;
                }
                let Ok(file) = File::open(path.as_path()) else {
                    continue;
                };
                let mut data = Vec::new();
                // The file may have grown since metadata(). Account even for rejected input.
                let limit = MAX_FILE.min(budget.bytes);
                let read = file.take(limit as u64 + 1).read_to_end(&mut data);
                budget.bytes = budget.bytes.saturating_sub(data.len());
                if read.is_err() || data.len() > limit {
                    continue;
                }
                if let Ok(text) = std::str::from_utf8(&data) {
                    if safe_text(text) {
                        self.add(relative.replace('\\', "/"), text);
                    }
                }
            }
        }
        Ok(())
    }

    fn add(&mut self, path: String, text: &str) {
        let file = self.len();
        let mut body = String::new();
        let mut start = 1;
        for (n, line) in text.lines().enumerate() {
            let line = line.trim_end();
            // Avoid minified bundles and encoded payloads. Keep real line numbers.
            if line.len() > 1024
                || body.len() + line.len() > 1024
                || n + 1 - start >= 14
                || definition(line)
            {
                self.flush(file, &path, start, std::mem::take(&mut body));
                if self.passages.len() >= MAX_PASSAGES || self.postings >= MAX_POSTINGS {
                    break;
                }
            }
            if line.len() > 1024 || (body.is_empty() && line.is_empty()) {
                continue;
            }
            if body.is_empty() {
                start = n + 1;
            } else {
                body.push('\n');
            }
            body.push_str(line);
        }
        self.flush(file, &path, start, body);
        if self.passages.last().is_some_and(|p| p.file == file) {
            self.paths.push(path);
        }
    }

    fn flush(&mut self, file: usize, path: &str, line: usize, body: String) {
        if body.is_empty() {
            return;
        }
        let id = self.passages.len() as u32;
        let mut record = |word: String, weight: u8| {
            if self.postings >= MAX_POSTINGS {
                return;
            }
            let hits = self.hits.entry(word).or_default();
            if let Some((last, score)) = hits.last_mut() {
                if *last == id {
                    *score = (*score).max(weight);
                    return;
                }
            }
            hits.push((id, weight));
            self.postings += 1;
        };
        for word in terms(path) {
            record(word, 2);
        }
        for (n, row) in body.lines().enumerate() {
            let weight = if n == 0 && definition(row) { 4 } else { 1 };
            for word in terms(row) {
                record(word, weight);
            }
        }
        self.passages.push(Passage { file, line, body });
    }

    /// Up to five excerpts, including project-relative paths and 1-based line numbers.
    /// The limit covers headers and separators too. No raw query is echoed.
    pub fn search(&self, query: &str, max_chars: usize) -> String {
        let mut remaining = max_chars.min(8192);
        if remaining == 0 || self.is_empty() {
            return String::new();
        }
        let mut scores = vec![0u32; self.passages.len()];
        let mut seen = HashSet::new();
        let query: String = query.chars().take(4096).collect();
        for term in terms(&query).take(64) {
            if !seen.insert(term.clone()) {
                continue;
            }
            let Some(hits) = self.hits.get(&term) else {
                continue;
            };
            // A rare symbol like parse_header matters more than a common word like header.
            let rarity = 1 + (self.passages.len() / hits.len()).ilog2();
            for &(id, weight) in hits {
                scores[id as usize] += rarity * u32::from(weight);
            }
        }
        let mut best: Vec<_> = scores
            .into_iter()
            .enumerate()
            .filter(|(_, score)| *score > 0)
            .collect();
        let order = |a: &(usize, u32), b: &(usize, u32)| b.1.cmp(&a.1).then(a.0.cmp(&b.0));
        if best.len() > MAX_RESULTS {
            best.select_nth_unstable_by(MAX_RESULTS, order);
            best.truncate(MAX_RESULTS);
        }
        best.sort_by(order);
        let mut result = String::new();
        for (id, _) in best {
            let p = &self.passages[id];
            let gap = if result.is_empty() { "" } else { "\n\n" };
            let header = format!("{gap}{}:{}\n", self.paths[p.file], p.line);
            let chars = header.chars().count();
            if remaining <= chars {
                break;
            }
            result.push_str(&header);
            let body: String = p.body.trim_end().chars().take(remaining - chars).collect();
            result.push_str(&body);
            remaining -= chars + body.chars().count();
        }
        result
    }
}

fn redirected_or_hidden(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Skip Hidden, System and Reparse Point (including junctions and cloud placeholders).
        if meta.file_attributes() & (0x2 | 0x4 | 0x400) != 0 {
            return true;
        }
    }
    meta.is_symlink()
}

fn allowed_name(name: &str) -> bool {
    if name.starts_with('.') || name.chars().any(char::is_control) {
        return false;
    }
    let name = name.to_ascii_lowercase();
    ![
        "node_modules",
        "vendor",
        "dist",
        "build",
        "target",
        "coverage",
        "venv",
        "__pycache__",
        "out",
        "bin",
        "obj",
        "generated",
        "private",
        "keys",
        "auth.json",
    ]
    .contains(&name.as_str())
        && ![
            "secret",
            "password",
            "credential",
            "keychain",
            "access_token",
            "api_key",
            "apikey",
            "private_key",
            "id_rsa",
            "id_ed25519",
            ".min.",
            ".generated.",
        ]
        .iter()
        .any(|key| name.contains(key))
}

fn source(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(name.as_str(), "readme" | "makefile" | "dockerfile")
        || name.rsplit_once('.').is_some_and(|(_, ext)| {
            [
                "rs", "ts", "tsx", "mts", "js", "jsx", "mjs", "cjs", "vue", "svelte", "py", "pyi",
                "rb", "go", "c", "h", "hpp", "cc", "cpp", "cs", "java", "kt", "swift", "php",
                "scala", "lua", "dart", "ex", "exs", "html", "css", "scss", "sh", "ps1", "md",
                "mdx", "rst", "txt", "adoc",
            ]
            .contains(&ext)
        })
}

fn safe_text(text: &str) -> bool {
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
    {
        return false;
    }
    let low = text.to_ascii_lowercase();
    ![
        "private key-----",
        "authorization: bearer ",
        "github_pat_",
        "ghp_",
        "sk-proj-",
        "akia",
        "xoxb-",
    ]
    .iter()
    .any(|needle| low.contains(needle))
        && !low.lines().any(|line| {
            let Some((left, _)) = line.split_once(['=', ':']) else {
                return false;
            };
            [
                "password",
                "passwd",
                "api_key",
                "api-key",
                "apikey",
                "access_token",
                "auth_token",
                "authtoken",
                "secret",
            ]
            .iter()
            .any(|marker| left.contains(marker))
        })
}

fn definition(line: &str) -> bool {
    let mut line = line.trim_start();
    for prefix in [
        "export ", "default ", "pub ", "public ", "private ", "static ", "async ",
    ] {
        line = line.strip_prefix(prefix).unwrap_or(line);
    }
    [
        "fn ",
        "def ",
        "function ",
        "func ",
        "class ",
        "struct ",
        "trait ",
        "impl ",
        "enum ",
        "type ",
        "interface ",
        "const ",
        "# ",
        "## ",
        "### ",
    ]
    .iter()
    .any(|word| line.starts_with(word))
}

// Keep full identifiers while also indexing their snake_case and camelCase components.
fn terms(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| (2..=96).contains(&s.len()))
        .flat_map(|s| {
            let mut parts = vec![s.to_lowercase()];
            let mut start = 0;
            let mut lower = false;
            for (i, ch) in s.char_indices() {
                if ch == '_' || (lower && ch.is_uppercase()) {
                    if start < i {
                        parts.push(s[start..i].to_lowercase());
                    }
                    start = i + usize::from(ch == '_');
                }
                lower = ch.is_lowercase();
            }
            if start != 0 && start < s.len() {
                parts.push(s[start..].to_lowercase());
            }
            parts
        })
        .filter(|s| {
            s.len() >= 2
                && ![
                    "an", "as", "at", "by", "is", "in", "it", "of", "on", "or", "to", "we", "and",
                    "are", "can", "for", "how", "the", "this", "that", "with", "what", "where",
                    "why", "from", "does", "please", "show", "find", "fix", "code", "file", "my",
                    "me", "explain", "function", "class", "fn", "def", "const", "let", "return",
                    "pub", "import", "export", "rs", "ts", "js", "py", "md",
                ]
                .contains(&s.as_str())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Project(PathBuf);

    impl Project {
        fn new() -> Self {
            // Concurrent Windows tests can observe the same clock tick.
            use std::sync::atomic::{AtomicUsize, Ordering};
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "lash-search-{}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }

        fn write(&self, name: &str, data: impl AsRef<[u8]>) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ranks_declarations_over_calls_and_indexes_identifier_parts() {
        let project = Project::new();
        project.write("a.py", "decode_packet()\ndecode_packet()");
        project.write(
            "src/parser.py",
            "import base64\r\n\r\ndef decode_packet():\r\n    pass",
        );
        project.write("src/view.ts", "export function redrawSpinner() {}");
        let index = Index::build(&project.0).unwrap();
        assert_eq!(index.len(), 3);
        for query in ["How does decode_packet work?", "packet", "decodePacket"] {
            assert!(index
                .search(query, 500)
                .starts_with("src/parser.py:3\ndef decode_packet():"));
        }
        assert!(index
            .search("Fix Spinner", 200)
            .starts_with("src/view.ts:1"));
        assert!(index.search("path/irrelevant", 500).is_empty());
        assert!(index.search("How does the function work?", 500).is_empty());
    }

    #[test]
    fn snapshots_documents_and_counts_characters_including_headers() {
        let project = Project::new();
        project.write("notes/guide.md", "# Welcome\n\n## Café\nOrder 🍉 here.");
        let index = Index::build(&project.0).unwrap();
        project.write("notes/guide.md", "changed");
        let result = "notes/guide.md:3\n## Café\nOrder 🍉 here.";
        assert_eq!(index.search("café", 500), result);
        for n in 0..500 {
            let found = index.search("Café", n);
            assert!(found.chars().count() <= n);
            assert!(result.starts_with(&found));
        }
        assert!(Index::build(&project.0)
            .unwrap()
            .search("Café", 500)
            .is_empty());
    }

    #[test]
    fn filters_sensitive_generated_binary_and_large_files() {
        let project = Project::new();
        for path in [
            ".env",
            ".hidden/app.py",
            "vendor/foo.ts",
            "node_modules/lib/index.js",
            "PASSWORDS.TXT",
            "credentials/notes.md",
            "secrets.rs",
            "key.pem",
            "ACCESS_TOKEN.txt",
            "huge.min.js",
        ] {
            project.write(path, "hidden");
        }
        project.write("config.py", "API_KEY='example'");
        project.write("binary.txt", "hidden\0");
        project.write("too-big.md", vec![b'x'; MAX_FILE + 1]);
        project.write("long.txt", "hidden".repeat(512));
        assert!(Index::build(&project.0).unwrap().is_empty());
        assert!(Index::build(&project.0.join("long.txt")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_links() {
        use std::os::unix::fs::symlink;
        let project = Project::new();
        let elsewhere = Project::new();
        elsewhere.write("notes.md", "excluded");
        symlink(elsewhere.0.join("notes.md"), project.0.join("mirror.md")).unwrap();
        symlink(&elsewhere.0, project.0.join("tree")).unwrap();
        assert!(Index::build(&project.0).unwrap().is_empty());
        assert!(Index::build(&project.0.join("tree")).is_err());
    }
}
