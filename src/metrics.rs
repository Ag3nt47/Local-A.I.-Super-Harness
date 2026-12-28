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
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if size(path)?.is_some_and(|n| n > LIMIT - line.len() as u64) {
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

#[derive(Default)]
struct Summary {
    total: Vec<u64>,
    routing: Vec<u64>,
    first: Vec<u64>,
    failures: usize,
    added: u64,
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
        self.added = self
            .added
            .saturating_add(row["added_chars"].as_u64().unwrap_or_default());
    }

    fn report(&mut self, name: &str) -> String {
        format!("{name}  requests={}  failed={}  added_chars={}  routing_us={}  first_byte_ms={}  total_ms={}\n",
            self.total.len(), self.failures, self.added,
            percentiles(&mut self.routing), percentiles(&mut self.first), percentiles(&mut self.total))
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

pub fn stats(path: &Path) -> io::Result<String> {
    let mut total = Summary::default();
    let mut by_route = BTreeMap::<String, Summary>::new();
    let mut recent = VecDeque::new();
    for name in [previous(path), path.to_owned()] {
        if size(&name)?.is_none() {
            continue;
        }
        let mut data = Vec::new();
        fs::File::open(&name)?.take(LIMIT).read_to_end(&mut data)?;
        for line in data.split(|c| *c == b'\n') {
            if line.len() > 1024 {
                continue;
            }
            let Ok(row) = serde_json::from_slice::<Value>(line) else {
                continue;
            };
            let (Some(route), Some(elapsed), Some(status)) = (
                row["route"].as_str(),
                row["total_ms"].as_u64(),
                row["status"].as_u64(),
            ) else {
                continue;
            };
            let route = label(route);
            let failed = !(200..300).contains(&status);
            total.push(&row, elapsed, failed);
            by_route
                .entry(route.to_owned())
                .or_default()
                .push(&row, elapsed, failed);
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
        }
    }
    if total.total.is_empty() {
        return Ok("No completed or dropped requests recorded.\n".into());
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
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_path() -> PathBuf {
        std::env::temp_dir().join(format!("lash-{}.jsonl", Trace::new(None).id))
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
        fs::write(&path, "untouched").unwrap();
        std::os::unix::fs::symlink(&path, &linked).unwrap();
        drop(Trace::new(Some(linked.clone())));
        assert_eq!(fs::read_to_string(&path).unwrap(), "untouched");
        assert!(stats(&linked).is_err());
        fs::remove_file(linked).unwrap();
        fs::remove_file(path).unwrap();
    }
}
