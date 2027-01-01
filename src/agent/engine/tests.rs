//! Runs with a scripted model. What the tests share is here. The tests of an
//! area are in the file of its name.
use super::*;
use crate::agent::{backend::tests::scripted, record, space::tests::Scratch};

mod attempt;
mod planning;
mod probe;
mod prompt;
mod reply;
mod rules;
mod run;
mod seams;
mod search;
mod standing;
mod step;
mod stream;

static HOME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A project whose check is a shell script, so tests need no language.
pub(crate) async fn bench(s: &Scratch) -> tokio::sync::MutexGuard<'static, ()> {
    let lock = HOME.lock().await;
    std::env::set_var("LASH_HOME", s.0.join("home"));
    s.file("limits.txt", "low = 1\nhigh = 5\n");
    s.file("other.txt", "nothing here\n");
    s.file(
        "check.sh",
        "grep -q 'high = 9' limits.txt || { echo 'error: high is not 9'; exit 1; }\n",
    );
    lock
}

pub(crate) fn job(s: &Scratch, base: &str) -> Job {
    Job {
        project: s.project(),
        goal: "Set high to 9 in limits.txt".into(),
        checks: vec!["sh check.sh".into()],
        base: base.into(),
        model: "m".into(),
        sandbox: Some("off".into()),
        limit: 20,
        skip_profile: true,
        quiet: true,
        ..Job::default()
    }
}

/// A job whose prompts are those of a larger project.
fn parted(s: &Scratch, base: &str) -> Job {
    Job {
        without: vec!["whole".into()],
        ..job(s, base)
    }
}

/// An engine before its first step, for tests of a single method.
async fn with_engine<T>(job: &Job, see: impl FnOnce(&mut Engine) -> T) -> T {
    driven(job, async |engine| see(engine)).await
}

/// The same for a method that waits.
async fn driven<T>(job: &Job, see: impl AsyncFnOnce(&mut Engine) -> T) -> T {
    let dir = home().unwrap().join("runs").join(new_id(&job.goal));
    private(&dir).unwrap();
    let space = Space::open(&job.project, &dir, &[]).unwrap();
    let cage = Cage {
        kind: cage::detect(job.sandbox.as_deref()).unwrap(),
        allow: Vec::new(),
        limit: Duration::from_secs(job.limit),
        hide: None,
        secrets: Secrets::default(),
    };
    let gate = Gate::new(&[], &mut Secrets::default()).unwrap();
    let record = Record::open(&dir, Secrets::default(), false).unwrap();
    let memory = Memory::open(&job.project).unwrap();
    let worker = role(job, &record, &job.base, &job.model).await.unwrap();
    let kit = Kit::new(
        &space,
        &cage,
        &gate,
        Atlas::scan(&space.tree, &space.files().unwrap()),
    );
    let roles = HashMap::from([("worker".to_owned(), worker)]);
    see(&mut Engine::new(
        job, &record, &space, &cage, kit, &memory, roles,
    ))
    .await
}

fn edit(find: &str, replace: &str) -> String {
    json!({"tool":"edit_file","path":"limits.txt","find":find,"replace":replace}).to_string()
}

fn kinds(report: &Report) -> Vec<String> {
    record::read(&report.dir)
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap().to_owned())
        .collect()
}

/// A check that reports like unittest: one test per file `a` to `d`.
fn suite_of_four(s: &Scratch) {
    for name in ["a", "b", "c", "d"] {
        s.file(
            &format!("shop/{name}.py"),
            &format!("def get_{name}():\n    return 0\n"),
        );
    }
    let tests = ["a", "b", "c", "d"].map(|n| {
        format!("    def test_{n}(self):\n        from shop.{n} import get_{n}\n        self.assertEqual(get_{n}(), 1)\n")
    });
    s.file(
        "tests/test_shop.py",
        &format!(
            "import unittest\n\nclass T(unittest.TestCase):\n{}",
            tests.join("\n")
        ),
    );
    s.file("check.sh", "bad=0\nfor n in a b c d; do\n  if ! grep -q 'return 1' shop/$n.py; then\n    bad=1\n    echo \"FAIL: test_$n (tests.test_shop.T.test_$n)\"\n    echo \"AssertionError: get_$n is not 1\"\n    echo ======\n  fi\ndone\necho 'Ran 4 tests in 0.1s'\nexit $bad\n");
}
