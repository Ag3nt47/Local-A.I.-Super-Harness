//! Which step to take up next, and which functions to point the model at.
//!
//! A small model that sees its own failed try writes it again. So a step made
//! from a test gets one fresh reply per visit, and then it is the turn of the
//! next step. What is remembered between the visits is here, as plain data.
use super::{
    atlas::Atlas,
    graph::{Graph, State},
    hash, pattern,
    place::{Aim, Place},
    suite::{Case, Tally},
    tools,
};
use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

/// Visits without a gain before a step is set aside.
pub const VISITS: usize = 5;
/// Replies in a row that may build on the one before them.
pub const FOLLOW: usize = 2;
/// Turns of a visit that may only read or search.
pub const LOOKS: usize = 4;

/// What a run knows of its search.
#[derive(Clone, Debug, Default)]
pub struct Search {
    trails: BTreeMap<usize, Trail>,
    /// How each model replies, by its name.
    pub habits: BTreeMap<String, Habit>,
    /// Model calls in a row that failed.
    failures: usize,
    /// No further reply can come in time.
    pub late: bool,
}

/// The form that a model's replies take, as its earlier visits showed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Habit {
    /// Changes in a row that did not land in the form asked for.
    pub missed: usize,
    /// Ask for the form that the profile does not prefer.
    pub other_form: bool,
    /// The last reply held no code when a block of code was asked for.
    pub codeless: bool,
}

/// What earlier visits to a step have left behind.
#[derive(Clone, Debug, Default)]
pub struct Trail {
    pub visits: usize,
    /// Visits since the last gain that was kept.
    barren: usize,
    /// The bigger model had its visit.
    handed_on: bool,
    parked: bool,
    woken: bool,
    /// Files that were on show.
    pub files: BTreeSet<String>,
    /// Changes that were judged, each with the files it was made to.
    calls: BTreeSet<u64>,
    /// Changed without any progress.
    tried: Vec<Mark>,
    /// Asked for first, and nothing came of it.
    asked: Vec<Mark>,
    /// First replies that failed, to learn from when one wins.
    pub lost: Vec<Miss>,
}

/// A place, and a name for the text of its file at that time.
#[derive(Clone, Debug, PartialEq)]
struct Mark {
    place: Place,
    file: u64,
}

#[derive(Clone, Debug)]
pub struct Miss {
    pub system: String,
    pub user: String,
    pub reply: String,
    /// The files on show, each with a name for its text.
    pub files: BTreeMap<String, u64>,
}

impl Miss {
    /// Whether a change of these files answers this prompt too: they were on
    /// show, and all that was on show is the same in `start`, from where the
    /// change was made.
    pub fn fits(&self, changed: &[String], start: &BTreeMap<String, u64>) -> bool {
        changed.iter().all(|f| self.files.contains_key(f))
            && self
                .files
                .iter()
                .all(|(path, text)| start.get(path) == Some(text))
    }
}

/// What the visit about to start is like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    First,
    Later,
    /// The model chooses where to work.
    Last,
    /// For the bigger model.
    HandedOn,
}

impl Kind {
    /// The failure is another one now, so its likeliest places are open.
    pub fn after_a_gain(self) -> Self {
        match self {
            Self::First | Self::Later => Self::First,
            last => last,
        }
    }
}

impl Search {
    /// The open step with the fewest visits. Among equals the plan decides.
    pub fn next(&self, graph: &Graph) -> Option<usize> {
        graph
            .ready()
            .min_by_key(|at| self.visits(graph.steps[*at].id))
    }

    fn visits(&self, step: usize) -> usize {
        self.trails.get(&step).map_or(0, |t| t.visits)
    }

    pub fn trail(&mut self, step: usize) -> &mut Trail {
        self.trails.entry(step).or_default()
    }

    /// Count a visit. `most` is how many may pass without a gain.
    pub fn begin(&mut self, step: usize, most: usize) -> Kind {
        let trail = self.trail(step);
        trail.visits += 1;
        trail.barren += 1;
        if trail.barren > most {
            trail.handed_on = true;
            Kind::HandedOn
        } else if trail.visits == 1 {
            Kind::First
        } else if trail.barren == most {
            Kind::Last
        } else {
            Kind::Later
        }
    }

    /// After a visit that did not solve the step: whether to set it aside.
    /// With `bigger` there is another model that has not seen it.
    pub fn end(&mut self, step: usize, gained: bool, most: usize, bigger: bool) -> bool {
        let trail = self.trail(step);
        if gained {
            trail.barren = 0;
        }
        trail.parked = trail.barren >= most && (trail.handed_on || !bigger);
        trail.parked
    }

    /// Files changed for good. A step that was set aside and rests on one of
    /// them gets another chance, but only one.
    pub fn wake(&mut self, graph: &mut Graph, changed: &[String]) {
        for step in &mut graph.steps {
            let Some(trail) = self.trails.get_mut(&step.id) else {
                continue;
            };
            let touched = changed
                .iter()
                .any(|f| trail.files.contains(f) || step.files.contains(f));
            if trail.parked && !trail.woken && touched {
                (trail.parked, trail.woken) = (false, true);
                trail.barren = 0;
                step.state = State::Todo;
            }
        }
    }

    pub fn answered(&mut self) {
        self.failures = 0;
    }

    pub fn call_failed(&mut self) {
        self.failures += 1;
    }

    /// Whether asking again is of no use: the server is gone, or the time.
    pub fn over(&self) -> bool {
        self.late || self.failures >= 2
    }
}

impl Trail {
    /// Whether this change was judged before on the same files.
    pub fn knows(&self, call: &str, state: &str) -> bool {
        self.calls.contains(&hash(&[call, state]))
    }

    pub fn note(&mut self, call: &str, state: &str) {
        self.calls.insert(hash(&[call, state]));
    }

    /// Places in files that have changed since are open again. `text` gives
    /// a file as it is now.
    pub fn reopen<'a>(&mut self, text: impl Fn(&str) -> &'a str) {
        let same = |m: &Mark| m.file == hash(&[text(&m.place.path)]);
        self.tried.retain(same);
        self.asked.retain(same);
    }

    /// `place` was changed in vain. `text` is its file after the way back.
    pub fn failed_at(&mut self, place: Place, text: &str) {
        mark(&mut self.tried, place, text);
    }

    /// The model was led to `place` and changed nothing.
    pub fn unmoved_at(&mut self, place: Place, text: &str) {
        mark(&mut self.asked, place, text);
    }

    /// Where to point the next reply. `ranked` has the likeliest place first.
    pub fn aim(&self, ranked: &[Place], kind: Kind) -> Aim {
        let was = |list: &[Mark], p: &Place| list.iter().any(|m| m.place == *p);
        let ask = match kind {
            Kind::First => ranked.iter().take(3).cloned().collect(),
            Kind::Later => {
                let fresh = |p: &&Place| !was(&self.tried, p) && !was(&self.asked, p);
                ranked.iter().filter(fresh).take(2).cloned().collect()
            }
            Kind::Last | Kind::HandedOn => Vec::new(),
        };
        Aim {
            ask,
            tried: self.tried.iter().map(|m| m.place.clone()).collect(),
        }
    }
}

fn mark(list: &mut Vec<Mark>, place: Place, text: &str) {
    list.retain(|m| m.place != place);
    let file = hash(&[text]);
    list.push(Mark { place, file });
}

/// Whether a test that failed before passes now, and none is broken. That more
/// tests pass is not enough, since a change can bring tests of its own. One
/// name may stand for several cases, so their number counts too.
pub fn mended(was: (&Tally, Option<usize>), now: (&Tally, Option<usize>)) -> bool {
    let gone = was.0.red.iter().any(|c| now.0.case(&c.id).is_none());
    let fewer = was.1.zip(now.1).is_some_and(|(was, now)| now < was);
    now.0.gains(was.0) && (gone || fewer)
}

/// How far the reply to a sample may stray. The best guess comes first, and
/// again when a reply builds on one that helped.
pub fn heat(visit: usize, builds_on: bool, sample: usize) -> f64 {
    let earlier = if builds_on {
        0
    } else {
        visit.saturating_sub(1)
    };
    match earlier + sample {
        0 => 0.0,
        n => (0.3 + 0.15 * n as f64).min(0.8),
    }
}

/// Where a failing test stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// The test did not even load.
    whole: bool,
    spot: Option<Spot>,
}

#[derive(Clone, Debug, PartialEq)]
struct Spot {
    /// The line of the test's own body, and a name for the text of its file.
    line: usize,
    test: u64,
    /// The innermost function of the project that was at work.
    inner: Option<Place>,
}

/// A line of a traceback.
struct Frame {
    path: String,
    line: usize,
    name: Option<String>,
}

/// Where the test stopped, as far as its runner tells. `atlas` has the files
/// that it ran on.
pub fn stop(atlas: &Atlas, case: &Case) -> Stop {
    Stop {
        whole: case.whole,
        spot: spot(atlas, case),
    }
}

fn spot(atlas: &Atlas, case: &Case) -> Option<Spot> {
    let frames = frames(&case.text);
    // The path of a page may stand behind the folder that the test ran in.
    let page_of = |f: &Frame| {
        let ends = |p: &&super::atlas::Page| {
            f.path
                .strip_suffix(p.path.as_str())
                .is_some_and(|root| root.is_empty() || root.ends_with('/'))
        };
        let pages = atlas.pages.iter().filter(ends);
        pages.max_by_key(|p| p.path.len())
    };
    let name = case.name.split('[').next().unwrap_or("");
    let own = |f: &Frame| {
        let page = page_of(f)?;
        let is = match &f.name {
            Some(n) if n.contains("<anonymous>") => tools::is_test(&page.path),
            Some(n) => n == name,
            None if script(&f.path) => tools::is_test(&page.path),
            None => page
                .symbols
                .iter()
                .any(|s| s.kind == "fn" && s.name == name && (s.from..=s.to).contains(&f.line)),
        };
        is.then_some(page)
    };
    // In a script this is the outermost one, since those are printed last.
    let at = frames.iter().rposition(|f| own(f).is_some())?;
    let test = own(&frames[at])?;
    let root = frames[at].path.strip_suffix(test.path.as_str())?;
    let deeper: Vec<&Frame> = if script(&frames[at].path) {
        frames[..at].iter().collect()
    } else {
        frames[at + 1..].iter().rev().collect()
    };
    let inner = deeper.into_iter().find_map(|f| {
        let page = atlas.page(f.path.strip_prefix(root)?)?;
        if page.path == test.path || tools::is_test(&page.path) {
            return None;
        }
        let around = page
            .symbols
            .iter()
            .filter(|s| s.kind == "fn" && (s.from..=s.to).contains(&f.line));
        let name = f
            .name
            .clone()
            .or_else(|| Some(around.max_by_key(|s| s.from)?.name.clone()))?;
        Some(Place {
            path: page.path.clone(),
            name,
        })
    });
    Some(Spot {
        line: frames[at].line,
        test: hash(&[&test.text]),
        inner,
    })
}

fn script(path: &str) -> bool {
    [".js", ".mjs", ".cjs", ".ts", ".mts", ".cts", ".jsx", ".tsx"]
        .iter()
        .any(|end| path.ends_with(end))
}

/// The lines of a traceback, in the order in which they are printed.
fn frames(text: &str) -> Vec<Frame> {
    static PYTHON: LazyLock<Regex> =
        LazyLock::new(|| pattern(r#"^\s*File "([^"]+)", line (\d+), in (\S+)"#));
    static PYTEST: LazyLock<Regex> = LazyLock::new(|| pattern(r"^([^\s:]+\.py):(\d+):(?:\s|$)"));
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"^\s*(?:at\s+)?(?:async\s+)?(?:(\S.*?)\s+\()?(?:file://)?([^\s():']+\.[cm]?[jt]sx?):(\d+):\d+\)?$",
        )
    });
    let frame = |path: &str, line: &str, name: Option<&str>| {
        Some(Frame {
            path: path.into(),
            line: line.parse().ok()?,
            name: name.map(String::from),
        })
    };
    text.lines()
        .filter_map(|l| {
            if let Some(c) = PYTHON.captures(l) {
                frame(&c[1], &c[2], Some(&c[3]))
            } else if let Some(c) = PYTEST.captures(l) {
                frame(&c[1], &c[2], None)
            } else {
                let c = SCRIPT.captures(l)?;
                frame(&c[2], &c[3], c.get(1).map(|m| m.as_str()))
            }
        })
        .collect()
}

/// Whether a change brought a failing test further without breaking another.
/// Where the runner does not tell, the answer is no.
pub fn moved(was: (&Tally, &Stop), now: (&Tally, &Stop)) -> bool {
    if !was.0.known || !now.0.known || !now.0.broken(was.0).is_empty() {
        return false;
    }
    if was.1.whole {
        return !now.1.whole;
    }
    let (Some(a), Some(b)) = (&was.1.spot, &now.1.spot) else {
        return false;
    };
    let elsewhere = a.inner.is_some() && b.inner.is_some() && a.inner != b.inner;
    // A test that was changed itself has other lines.
    a.test == b.test && (b.line > a.line || b.line == a.line && elsewhere)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::{space::tests::Scratch, suite};

    fn plan(steps: usize) -> Graph {
        let mut graph = Graph::single("all");
        let one = graph.steps.remove(0);
        for id in 1..=steps {
            graph.steps.push(crate::agent::graph::Step {
                id,
                files: vec![format!("{id}.py")],
                ..one.clone()
            });
        }
        graph
    }

    fn place(name: &str) -> Place {
        Place {
            path: "a.py".into(),
            name: name.into(),
        }
    }

    #[test]
    fn steps_take_turns_and_hopeless_ones_are_parked() {
        let (mut search, mut graph) = (Search::default(), plan(3));
        let mut order = Vec::new();
        // Step 2 has a gain on its third visit, step 3 is solved on its sixth.
        // Step 1 rests on what step 3 changes then.
        while let Some(at) = search.next(&graph) {
            let id = graph.steps[at].id;
            search.begin(id, VISITS);
            order.push(id);
            let visit = search.trail(id).visits;
            if id == 3 && visit == 5 {
                graph.steps[at].state = State::Done;
                search.trail(1).files.insert("3.py".into());
                search.wake(&mut graph, &["3.py".into()]);
            } else if search.end(id, id == 2 && visit == 3, VISITS, false) {
                graph.steps[at].state = State::Failed;
            }
        }
        let first: Vec<usize> = [1, 2, 3].repeat(5);
        assert_eq!(order[..15], first);
        // Then 2 has three visits left after its gain, and 1 is awake.
        assert_eq!(order[15..], [1, 2, 1, 2, 1, 2, 1, 1]);
        // It is awake only once.
        search.wake(&mut graph, &["3.py".into()]);
        assert_eq!(search.next(&graph), None);
        // Without a step that rests on the file, nobody wakes.
        assert_eq!(graph.steps[1].state, State::Failed);
    }

    #[test]
    fn a_bigger_model_has_one_visit_before_a_step_is_parked() {
        let mut search = Search::default();
        let mut kinds = Vec::new();
        loop {
            kinds.push(search.begin(1, 3));
            if search.end(1, false, 3, true) {
                break;
            }
        }
        assert_eq!(
            kinds,
            [Kind::First, Kind::Later, Kind::Last, Kind::HandedOn]
        );
    }

    #[test]
    fn a_later_visit_leads_with_a_function_not_yet_tried() {
        let ranked = ["a", "b", "c", "d"].map(place);
        let mut trail = Trail::default();
        assert_eq!(trail.aim(&ranked, Kind::First).ask, ranked[..3]);
        trail.failed_at(place("a"), "text");
        let aim = trail.aim(&ranked, Kind::Later);
        assert_eq!(
            (&aim.ask[..], &aim.tried[..]),
            (&ranked[1..3], &ranked[..1])
        );
        // One that was handed back as it was does not lead again, but nobody
        // claims that it was changed.
        trail.unmoved_at(place("b"), "text");
        let aim = trail.aim(&ranked, Kind::Later);
        assert_eq!((&aim.ask[..], &aim.tried[..]), (&ranked[2..], &ranked[..1]));
        for last in [Kind::Last, Kind::HandedOn] {
            let aim = trail.aim(&ranked, last);
            assert!(aim.ask.is_empty() && aim.tried == ranked[..1]);
        }
        // The same text keeps a place closed, another one opens it.
        trail.reopen(|_| "text");
        assert_eq!(trail.aim(&ranked, Kind::Later).ask, ranked[2..]);
        trail.reopen(|_| "other");
        let aim = trail.aim(&ranked, Kind::Later);
        assert!(aim.ask == ranked[..2] && aim.tried.is_empty());
        assert!(Trail::default().aim(&[], Kind::First).ask.is_empty());
    }

    #[test]
    fn a_change_is_known_only_on_the_files_it_was_made_to() {
        let mut trail = Trail::default();
        trail.note("call", "state");
        assert!(trail.knows("call", "state"));
        assert!(!trail.knows("call", "other") && !trail.knows("other", "state"));
    }

    #[test]
    fn a_gain_is_a_test_that_failed_and_now_passes() {
        let red = |ids: &[&str], passed| Tally {
            known: true,
            passed: Some(passed),
            red: ids
                .iter()
                .map(|id| Case {
                    id: (*id).into(),
                    name: (*id).into(),
                    text: String::new(),
                    whole: false,
                })
                .collect(),
        };
        let was = red(&["a", "b"], 3);
        let gain = |now: &Tally, fail| mended((&was, Some(3)), (now, fail));
        assert!(gain(&red(&["a"], 4), None));
        assert!(!gain(&red(&["a", "b"], 4), Some(3)), "only a new test");
        assert!(!gain(&red(&["a", "c"], 4), Some(2)), "c is broken");
        assert!(!gain(&red(&["a"], 3), Some(2)), "b is gone, not solved");
        // One of the cases behind the name b.
        assert!(gain(&red(&["a", "b"], 4), Some(2)));
    }

    #[test]
    fn a_lost_reply_goes_with_an_answer_for_the_same_files() {
        let files = |list: &[(&str, u64)]| -> BTreeMap<String, u64> {
            list.iter().map(|(f, n)| ((*f).into(), *n)).collect()
        };
        let miss = Miss {
            system: String::new(),
            user: String::new(),
            reply: String::new(),
            files: files(&[("a.py", 1), ("b.py", 2)]),
        };
        let a = ["a.py".to_owned()];
        assert!(miss.fits(&a, &files(&[("a.py", 1), ("b.py", 2), ("c.py", 3)])));
        assert!(!miss.fits(&a, &files(&[("a.py", 1), ("b.py", 9)])));
        assert!(!miss.fits(&a, &files(&[("a.py", 1)])));
        // The model was not shown what it should have changed.
        let c = ["a.py".to_owned(), "c.py".to_owned()];
        assert!(!miss.fits(&c, &files(&[("a.py", 1), ("b.py", 2)])));
    }

    #[test]
    fn heat_rises_with_the_visits_and_falls_for_a_follow_up() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(heat(1, false, 0), 0.0) && near(heat(1, false, 1), 0.45));
        assert!(near(heat(2, false, 0), 0.45) && near(heat(3, false, 0), 0.6));
        assert!(near(heat(9, false, 0), 0.8) && near(heat(9, true, 0), 0.0));
    }

    const APP: &str =
        "def scan(text):\n    return text[9]\n\n\ndef parse(text):\n    return scan(text)\n";
    const TEST: &str = "import unittest\nfrom app import parse\n\n\nclass T(unittest.TestCase):\n    def check(self, text):\n        self.assertEqual(parse(text), 1)\n        self.assertEqual(parse(text), 2)\n\n    def test_x(self):\n        self.check('a')\n        self.check('b')\n        parse('c')\n";

    fn atlas(s: &Scratch) -> Atlas {
        s.file("app.py", APP);
        s.file("tests/test_app.py", TEST);
        Atlas::scan(
            &s.project(),
            &["app.py".to_owned(), "tests/test_app.py".to_owned()],
        )
    }

    /// The output of unittest for one failing test. A frame is a file, a line
    /// and a function.
    fn unittest(frames: &[(&str, usize, &str)]) -> Tally {
        let lines = frames.iter().map(|(path, line, name)| {
            format!("  File \"/tmp/w/{path}\", line {line}, in {name}\n    code\n")
        });
        suite::read(&format!(
            "======\nERROR: test_x (tests.test_app.T.test_x)\n------\nTraceback (most recent call last):\n{}ValueError: no\n\n------\nRan 3 tests in 0.1s\n",
            lines.collect::<String>()
        ))
    }

    const OWN: &str = "tests/test_app.py";

    #[test]
    fn a_failure_moves_when_the_test_gets_further() {
        let s = Scratch::new();
        let atlas = atlas(&s);
        let went = |a: &Tally, b: &Tally| {
            let (x, y) = (stop(&atlas, &a.red[0]), stop(&atlas, &b.red[0]));
            moved((a, &x), (b, &y))
        };
        let at = |line| unittest(&[(OWN, line, "test_x")]);
        assert!(went(&at(11), &at(12)), "a later line of its own body");
        assert!(!went(&at(12), &at(12)) && !went(&at(12), &at(11)));

        let raised = |line, inner| {
            unittest(&[
                (OWN, 13, "test_x"),
                ("app.py", 6, "parse"),
                ("app.py", line, inner),
            ])
        };
        assert!(went(&raised(2, "scan"), &raised(6, "parse")));
        assert!(!went(&raised(2, "scan"), &raised(1, "scan")));
        assert!(
            !went(&at(13), &raised(2, "scan")),
            "what only failed to be equal now crashes"
        );

        let helper = |line| unittest(&[(OWN, 11, "test_x"), (OWN, line, "check")]);
        assert!(
            !went(&helper(7), &helper(8)),
            "a helper alone is not enough"
        );

        // A library is not the project, even where a file has the same name.
        let library = |name| {
            let mut t = unittest(&[(OWN, 13, "test_x")]);
            t.red[0].text += &format!("\n  File \"/usr/lib/app.py\", line 2, in {name}");
            t
        };
        assert!(!went(&library("one"), &library("two")));
    }

    #[test]
    fn a_broken_neighbor_is_never_progress() {
        let s = Scratch::new();
        let atlas = atlas(&s);
        let (was, mut now) = (
            unittest(&[(OWN, 11, "test_x")]),
            unittest(&[(OWN, 12, "test_x")]),
        );
        let stops = (stop(&atlas, &was.red[0]), stop(&atlas, &now.red[0]));
        assert!(moved((&was, &stops.0), (&now, &stops.1)));
        now.red.push(Case {
            id: "tests.test_app.T.test_y".into(),
            name: "test_y".into(),
            text: String::new(),
            whole: false,
        });
        assert!(!moved((&was, &stops.0), (&now, &stops.1)));
    }

    #[test]
    fn without_a_line_there_is_no_claim() {
        let s = Scratch::new();
        let atlas = atlas(&s);
        let plain = unittest(&[]);
        let line = unittest(&[(OWN, 12, "test_x")]);
        let of = |t: &Tally| stop(&atlas, &t.red[0]);
        for (a, b) in [(&plain, &plain), (&plain, &line), (&line, &plain)] {
            assert!(!moved((a, &of(a)), (b, &of(b))));
        }
        // But a file that did not load and now does has come further.
        let mut whole = plain.clone();
        (whole.red[0].id, whole.red[0].whole) = ("tests.test_app".into(), true);
        assert!(moved((&whole, &of(&whole)), (&plain, &of(&plain))));
        assert!(!moved((&whole, &of(&whole)), (&whole, &of(&whole))));
    }

    #[test]
    fn other_runners_tell_where_a_test_stops_too() {
        let s = Scratch::new();
        let python = atlas(&s);
        s.file("lib/app.js", "function scan(t) {\n  throw 1;\n}\nclass Parser {\n  atom() {\n    return scan();\n  }\n}\n");
        s.file(
            "tests/app.test.js",
            "test('x', () => {\n  a();\n  b();\n});\n",
        );
        let script = Atlas::scan(
            &s.project(),
            &["lib/app.js".to_owned(), "tests/app.test.js".to_owned()],
        );
        let see = |atlas: &Atlas, name: &str, text: &str| {
            let case = Case {
                id: name.into(),
                name: name.into(),
                text: text.into(),
                whole: false,
            };
            let spot = stop(atlas, &case).spot.unwrap();
            (
                spot.line,
                spot.inner.map(|p| format!("{}:{}", p.path, p.name)),
            )
        };
        let pytest = "____ T.test_x ____\n\n    def test_x(self):\n>       parse('c')\n\ntests/test_app.py:13: \n_ _ _ _\napp.py:6: in parse\n    return scan(text)\n_ _ _\n\n    def scan(text):\n>       return text[9]\nE       IndexError: string index out of range\n\napp.py:2: IndexError";
        assert_eq!(
            see(&python, "test_x", pytest),
            (13, Some("app.py:scan".into()))
        );
        let node = "not ok 1 - x\n  ---\n  location: '/w/tests/app.test.js:1:1'\n  stack: |-\n    scan (file:///w/lib/app.js:2:3)\n    Parser.atom (file:///w/lib/app.js:6:12)\n    TestContext.<anonymous> (file:///w/tests/app.test.js:3:3)\n    Test.runInAsyncScope (node:async_hooks:206:9)\n  ...";
        assert_eq!(see(&script, "x", node), (3, Some("lib/app.js:scan".into())));
        let spec = "✖ x (1ms)\n  Error: no\n      at Parser.atom (/w/lib/app.js:6:12)\n      at async TestContext.<anonymous> (/w/tests/app.test.js:2:3)";
        assert_eq!(
            see(&script, "x", spec),
            (2, Some("lib/app.js:Parser.atom".into()))
        );
    }
}
