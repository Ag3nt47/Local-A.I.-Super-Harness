//! Local, process-local metrics. Record fixed labels, numeric timing and counts only.
//! Avoid routing user strings, filenames, model names or error messages into this module.
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static PREFIX: LazyLock<u64> = LazyLock::new(|| RandomState::new().hash_one(std::process::id()));
static SERIAL: AtomicU64 = AtomicU64::new(0);
static WRITER: Mutex<()> = Mutex::new(());
const LIMIT: u64 = 1024 * 1024;
pub const OUTCOMES: [&str; 4] = ["correct", "wrong", "format", "incomplete"];

/// Stages that say where an answer came from. A plain reply of the model is
/// `done`.
const ANSWERED: [&str; 4] = ["direct", "checked", "computed", "unsolved"];

pub struct Trace {
    pub id: String,
    path: Option<PathBuf>,
    started: Instant,
    unix_ms: u128,
    route: &'static str,
    location: Option<(u32, u32)>,
    added_chars: usize,
    routing_us: Option<u128>,
    first_byte_ms: Option<u128>,
    finished: Option<(u16, &'static str, u128)>,
}

fn label(s: &str) -> &str {
    if (1..=32).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        s
    } else {
        "unknown"
    }
}

impl Trace {
    pub fn new(path: Option<PathBuf>) -> Self {
        let started = Instant::now();
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let n = SERIAL.fetch_add(1, Ordering::Relaxed);
        Self {
            id: format!("{:016x}{n:016x}", *PREFIX),
            path,
            started,
            unix_ms: time.as_millis(),
            route: "unrouted",
            location: None,
            added_chars: 0,
            routing_us: None,
            first_byte_ms: None,
            finished: None,
        }
    }

    pub fn routed(
        &mut self,
        route: &'static str,
        location: Option<(u32, u32)>,
        added_chars: usize,
    ) {
        self.routing_us = Some(self.started.elapsed().as_micros());
        self.route = label(route);
        self.location = location;
        self.added_chars = added_chars;
    }

    pub fn first_byte(&mut self) {
        if self.first_byte_ms.is_none() {
            self.first_byte_ms = Some(self.started.elapsed().as_millis());
        }
    }

    pub fn finish(&mut self, status: u16, stage: &'static str) {
        if self.finished.is_none() {
            self.finished = Some((status, label(stage), self.started.elapsed().as_millis()));
        }
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        let Some(path) = &self.path else { return };
        let (status, stage, total_ms) = self
            .finished
            .unwrap_or_else(|| (0, "dropped", self.started.elapsed().as_millis()));
        let row = json!({
            "id": label(&self.id), "unix_ms": self.unix_ms, "route": self.route,
            "routing_us": self.routing_us, "first_byte_ms": self.first_byte_ms,
            "total_ms": total_ms, "added_chars": self.added_chars,
            "location": self.location.map(|(line,column)| json!({"line": line, "column": column})),
            "status": status, "stage": stage,
        });
        // Metrics failures must never affect the response or expose a local path.
        let _ = append(path, &format!("{row}\n"));
    }
}

fn previous(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    name.into()
}

// Neither read nor write a symlink, device, pipe or directory.
fn size(path: &Path) -> io::Result<Option<u64>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some(m.len())),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular metrics file",
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn append(path: &Path, line: &str) -> io::Result<()> {
    let _writer = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    append_locked(path, line)
}

fn rotates(path: &Path, line: &str) -> io::Result<bool> {
    Ok(size(path)?.is_some_and(|n| n > LIMIT - line.len() as u64))
}

fn append_locked(path: &Path, line: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if rotates(path, line)? {
        let old = previous(path);
        size(&old)?;
        fs::rename(path, old)?;
    }
    let mut open = OpenOptions::new();
    open.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600);
    }
    open.open(path)?.write_all(line.as_bytes())
}

fn read_rows(path: &Path, mut visit: impl FnMut(&Value)) -> io::Result<()> {
    if size(path)?.is_none() {
        return Ok(());
    }
    let mut data = Vec::new();
    fs::File::open(path)?.take(LIMIT).read_to_end(&mut data)?;
    for line in data.split(|c| *c == b'\n') {
        if line.len() <= 1024 {
            if let Ok(row) = serde_json::from_slice(line) {
                visit(&row);
            }
        }
    }
    Ok(())
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn outcome(name: &str) -> Option<&'static str> {
    OUTCOMES.into_iter().find(|&allowed| allowed == name)
}

struct Request<'a> {
    route: &'a str,
    elapsed: u64,
    status: u64,
    rateable_id: Option<&'a str>,
}

fn request(row: &Value) -> Option<Request<'_>> {
    if row.get("outcome").is_some() {
        return None;
    }
    let route = row["route"].as_str()?;
    let elapsed = row["total_ms"].as_u64()?;
    let status = row["status"].as_u64()?;
    let rateable_id = row["id"]
        .as_str()
        .filter(|id| valid_id(id) && (200..300).contains(&status) && label(route) == route);
    Some(Request {
        route: label(route),
        elapsed,
        status,
        rateable_id,
    })
}

pub fn rate(path: &Path, id: &str, name: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected a 32-digit lowercase hexadecimal request ID",
        ));
    }
    let name = outcome(name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unknown outcome"))?;
    let line = format!("{}\n", json!({"id": id, "outcome": name}));
    let _writer = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let mut found = false;
    let mut check = |row: &Value| {
        found |= request(row).and_then(|r| r.rateable_id) == Some(id);
    };
    // A rotation would evict the previous file, leaving its ratings orphaned.
    if !rotates(path, &line)? {
        read_rows(&previous(path), &mut check)?;
    }
    read_rows(path, check)?;
    if !found {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No retained successful request with that ID",
        ));
    }
    append_locked(path, &line)
}

#[derive(Default)]
struct Summary {
    total: Vec<u64>,
    routing: Vec<u64>,
    first: Vec<u64>,
    failures: usize,
    /// Successful answers by stage, in the order of [`ANSWERED`].
    answered: [usize; ANSWERED.len()],
    added: u64,
    outcomes: BTreeMap<&'static str, usize>,
}

impl Summary {
    fn push(&mut self, row: &Value, elapsed: u64, failed: bool) {
        self.total.push(elapsed);
        if let Some(t) = row["first_byte_ms"].as_u64() {
            self.first.push(t);
        }
        if let Some(t) = row["routing_us"].as_u64() {
            self.routing.push(t);
        }
        self.failures += usize::from(failed);
        for (stage, count) in ANSWERED.iter().zip(&mut self.answered) {
            *count += usize::from(!failed && row["stage"] == *stage);
        }
        self.added = self
            .added
            .saturating_add(row["added_chars"].as_u64().unwrap_or_default());
    }

    fn report(&mut self, name: &str) -> String {
        let mut text = format!("{name}  requests={}  failed={}  added_chars={}  routing_us={}  first_byte_ms={}  total_ms={}",
            self.total.len(), self.failures, self.added,
            percentiles(&mut self.routing), percentiles(&mut self.first), percentiles(&mut self.total));
        for (stage, count) in ANSWERED.iter().zip(self.answered) {
            text.push_str(&format!("  {stage}={count}"));
        }
        text.push_str(&format!(
            "  rated={}",
            self.outcomes.values().sum::<usize>()
        ));
        for name in OUTCOMES {
            text.push_str(&format!(
                "  {name}={}",
                self.outcomes.get(name).unwrap_or(&0)
            ));
        }
        text.push('\n');
        text
    }
}

// Nearest-rank percentiles. Missing timestamps are excluded rather than counted as zero.
fn percentiles(values: &mut [u64]) -> String {
    if values.is_empty() {
        return "-".into();
    }
    values.sort_unstable();
    let at = |p: usize| values[(values.len() * p).div_ceil(100) - 1];
    format!("{}/{}", at(50), at(95))
}

struct SuccessfulRequest {
    route: String,
    latest: Option<(usize, &'static str)>,
}

fn rating(row: &Value) -> Option<(&str, &'static str)> {
    if row.as_object()?.len() != 2 {
        return None;
    }
    Some((row["id"].as_str()?, outcome(row["outcome"].as_str()?)?))
}

pub fn stats(path: &Path) -> io::Result<String> {
    let mut total = Summary::default();
    let mut by_route = BTreeMap::<String, Summary>::new();
    let mut recent = VecDeque::new();
    let mut successful = BTreeMap::<String, SuccessfulRequest>::new();
    let mut position = 0;
    for name in [previous(path), path.to_owned()] {
        read_rows(&name, |row| {
            let Some(Request {
                route,
                elapsed,
                status,
                rateable_id,
            }) = request(row)
            else {
                if let Some((id, name)) = rating(row) {
                    if let Some(entry) = successful.get_mut(id) {
                        position += 1;
                        entry.latest = Some((position, name));
                    }
                }
                return;
            };
            let failed = !(200..300).contains(&status);
            total.push(row, elapsed, failed);
            by_route
                .entry(route.to_owned())
                .or_default()
                .push(row, elapsed, failed);
            if let Some(id) = rateable_id {
                successful.insert(
                    id.to_owned(),
                    SuccessfulRequest {
                        route: route.to_owned(),
                        latest: None,
                    },
                );
            }
            if failed {
                let id = label(row["id"].as_str().unwrap_or_default());
                let stage = label(row["stage"].as_str().unwrap_or_default());
                let line = row["location"]["line"].as_u64();
                let column = row["location"]["column"].as_u64().unwrap_or(0);
                let loc = line
                    .map(|l| format!(" line={l} column={column}"))
                    .unwrap_or_default();
                if recent.len() == 5 {
                    recent.pop_front();
                }
                recent.push_back(format!(
                    "{id}  {route}  status={status}  stage={stage}{loc}\n"
                ));
            }
        })?;
    }
    if total.total.is_empty() {
        return Ok("No completed or dropped requests recorded.\n".into());
    }
    let mut misses = Vec::new();
    for (id, SuccessfulRequest { route, latest }) in successful {
        let Some((position, name)) = latest else {
            continue;
        };
        *total.outcomes.entry(name).or_default() += 1;
        *by_route
            .get_mut(&route)
            .unwrap()
            .outcomes
            .entry(name)
            .or_default() += 1;
        if name != "correct" {
            misses.push((position, id, route, name));
        }
    }
    let mut text = String::from("Timings show p50/p95. Missing observations are excluded.\n");
    text.push_str(&total.report("All"));
    for (route, mut summary) in by_route {
        text.push_str(&summary.report(&route));
    }
    if !recent.is_empty() {
        text.push_str("Recent failures (newest first)\n");
        for row in recent.into_iter().rev() {
            text.push_str(&row);
        }
    }
    if !misses.is_empty() {
        text.push_str("Recent quality misses (newest first)\n");
        misses.sort_unstable_by_key(|m| std::cmp::Reverse(m.0));
        for (_, id, route, name) in misses.into_iter().take(5) {
            text.push_str(&format!("{id}  {route}  outcome={name}\n"));
        }
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_path() -> PathBuf {
        std::env::temp_dir().join(format!("lash-{}.jsonl", Trace::new(None).id))
    }

    fn record(path: &Path, route: &'static str, status: u16) -> String {
        let mut trace = Trace::new(Some(path.to_owned()));
        trace.routed(route, None, 0);
        trace.finish(status, if status == 200 { "done" } else { "upstream" });
        trace.id.clone()
    }

    #[test]
    fn rating_requires_a_successful_request_and_fixed_labels() {
        let path = test_path();
        let unknown = Trace::new(None).id.clone();
        assert!(rate(&path, &unknown, "correct").is_err());
        assert!(!path.exists());
        let ok = record(&path, "math", 200);
        let failed = record(&path, "math", 502);
        let dropped = Trace::new(Some(path.clone())).id.clone();
        let before = fs::read(&path).unwrap();
        for id in [
            &unknown,
            &failed,
            &dropped,
            &"A".repeat(32),
            &"z".repeat(32),
            &"a".repeat(33),
        ] {
            assert!(rate(&path, id, "wrong").is_err());
        }
        assert!(rate(&path, &ok[..31], "wrong").is_err());
        assert!(rate(&path, &ok, "wrong\nprivate text").is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        rate(&path, &ok, "correct").unwrap();
        let after = fs::read(&path).unwrap();
        assert!(after.starts_with(&before));
        let row: Value = serde_json::from_slice(&after[before.len()..]).unwrap();
        assert_eq!(row, json!({"id": ok, "outcome": "correct"}));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        }
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn latest_ratings_are_distinct_from_request_failures_and_timings() {
        let path = test_path();
        let a = record(&path, "math", 200);
        let b = record(&path, "math", 200);
        let c = record(&path, "code", 200);
        let d = record(&path, "code", 200);
        let failed = record(&path, "code", 502);
        let before = stats(&path).unwrap();
        rate(&path, &a, "wrong").unwrap();
        rate(&path, &b, "format").unwrap();
        rate(&path, &c, "incomplete").unwrap();
        rate(&path, &d, "wrong").unwrap();
        rate(&path, &a, "correct").unwrap();
        rate(&path, &b, "format").unwrap();
        for row in [
            json!({"id":failed,"outcome":"wrong"}),
            json!({"id":Trace::new(None).id.clone(),"outcome":"wrong"}),
            json!({"id":a,"outcome":"private text"}),
            json!({"id":a,"outcome":"wrong","route":"code","total_ms":999,"status":200}),
        ] {
            append(&path, &format!("{row}\n")).unwrap();
        }
        let report = stats(&path).unwrap();
        for line in before.lines().filter(|s| s.contains("requests=")) {
            assert!(report.contains(line.split_once("  rated=").unwrap().0));
        }
        for (route, counts) in [
            ("All", "rated=4  correct=1  wrong=1  format=1  incomplete=1"),
            (
                "math",
                "rated=2  correct=1  wrong=0  format=1  incomplete=0",
            ),
            (
                "code",
                "rated=2  correct=0  wrong=1  format=0  incomplete=1",
            ),
        ] {
            assert!(report
                .lines()
                .any(|line| line.starts_with(route) && line.ends_with(counts)));
        }
        assert!(report.contains(&format!("{failed}  code  status=502  stage=upstream\n")));
        assert!(report.ends_with(&format!(
            "Recent quality misses (newest first)\n{b}  math  outcome=format\n{d}  code  outcome=wrong\n{c}  code  outcome=incomplete\n"
        )));
        assert!(!report.contains("private text"));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rating_survives_rotation_only_while_the_request_is_retained() {
        let path = test_path();
        let id = record(&path, "code", 200);
        rate(&path, &id, "wrong").unwrap();
        let fill = || {
            OpenOptions::new()
                .write(true)
                .open(&path)
                .unwrap()
                .set_len(LIMIT)
                .unwrap()
        };
        fill();
        rate(&path, &id, "correct").unwrap();
        assert!(stats(&path).unwrap().contains("rated=1  correct=1"));
        fill();
        assert!(rate(&path, &id, "wrong").is_err());
        record(&path, "math", 200);
        assert!(rate(&path, &id, "wrong").is_err());
        let report = stats(&path).unwrap();
        assert!(report.contains("rated=0  correct=0"));
        assert!(!report.contains("Recent quality misses"));
        fs::remove_file(previous(&path)).unwrap();
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn stats_count_who_answered_by_route() {
        let path = test_path();
        for (route, status, stage) in [
            ("math", 200, "direct"),
            ("own", 200, "computed"),
            ("own", 200, "computed"),
            ("own", 200, "unsolved"),
            ("own", 200, "done"),
            ("own", 502, "checked"),
            ("gap", 200, "checked"),
        ] {
            let mut trace = Trace::new(Some(path.clone()));
            trace.routed(route, None, 0);
            trace.finish(status, stage);
        }
        let report = stats(&path).unwrap();
        for (route, counts) in [
            ("All", "direct=1  checked=1  computed=2  unsolved=1"),
            ("math", "direct=1  checked=0  computed=0  unsolved=0"),
            ("own", "direct=0  checked=0  computed=2  unsolved=1"),
            ("gap", "direct=0  checked=1  computed=0  unsolved=0"),
        ] {
            assert!(report
                .lines()
                .any(|line| line.starts_with(route) && line.contains(counts)));
        }
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn drops_once_without_logging_private_text() {
        let path = test_path();
        let mut t = Trace::new(Some(path.clone()));
        let id = t.id.clone();
        t.routed("debug", Some((4, 20)), 53);
        t.first_byte();
        t.finish(502, "/private/example");
        t.finish(200, "ok");
        drop(t);
        let other = Trace::new(Some(path.clone()));
        assert_ne!(id, other.id);
        drop(other);
        let data = fs::read_to_string(&path).unwrap();
        assert!(!data.contains("private"));
        let rows: Vec<Value> = data
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["id"], id);
        assert_eq!(rows[0]["status"], 502);
        assert_eq!(rows[0]["route"], "debug");
        assert_eq!(rows[0]["location"]["line"], 4);
        assert_eq!(rows[0]["added_chars"], 53);
        assert!(rows[0]["first_byte_ms"].is_number());
        assert_eq!(rows[1]["stage"], "dropped");
        assert!(rows[1]["first_byte_ms"].is_null());
        assert!(stats(&path).unwrap().contains("failed=2"));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rotation_and_per_route_stats_skip_incomplete_records() {
        let path = test_path();
        assert!(stats(&path).unwrap().starts_with("No completed"));
        let mut data = String::from("{\"route\":\"math\",\"total_ms\":12,\"status\":200}\n");
        data.push_str(&"x".repeat(LIMIT as usize - data.len()));
        fs::write(&path, data).unwrap();
        let mut t = Trace::new(Some(path.clone()));
        t.routed("code", None, 0);
        t.finish(503, "upstream");
        drop(t);
        let report = stats(&path).unwrap();
        assert!(report.contains("All  requests=2  failed=1"));
        assert!(report.contains("code  requests=1  failed=1"));
        assert!(report.contains("math  requests=1  failed=0"));
        assert!(report.contains("stage=upstream"));
        assert_eq!(percentiles(&mut [3, 2, 1, 4]), "2/4");
        fs::remove_file(previous(&path)).unwrap();
        fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn skips_redirected_logs() {
        let path = test_path();
        let linked = test_path();
        let id = record(&path, "code", 200);
        let before = fs::read(&path).unwrap();
        std::os::unix::fs::symlink(&path, &linked).unwrap();
        drop(Trace::new(Some(linked.clone())));
        assert!(rate(&linked, &id, "correct").is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(stats(&linked).is_err());
        fs::remove_file(linked).unwrap();
        std::os::unix::fs::symlink(&path, previous(&path)).unwrap();
        assert!(rate(&path, &id, "correct").is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        fs::remove_file(previous(&path)).unwrap();
        fs::remove_file(path).unwrap();
    }
}
