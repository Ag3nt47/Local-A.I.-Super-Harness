use lash::harness::{plan, plan_waiting, plan_with_guest};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// A question that only the sandbox can answer, and its answer.
fn question(n: usize) -> (String, String) {
    let task = format!(
        "What does this Python code print? Give only the number.\n```python\nfrom functools import reduce\nclass Tide:\n    def __init__(self, n):\n        self.n = n\n    def rise(self, by):\n        return self.n * 3 + by\nprint(reduce(lambda a, b: Tide(a).rise(b), [{n}, 7, 2]))\n```"
    );
    (task, ((n * 3 + 7) * 3 + 2).to_string())
}

/// The sandbox takes one question at a time. This file is a process of its
/// own, so nothing else holds it.
#[test]
fn questions_that_arrive_together_are_all_answered() {
    let (task, answer) = question(5);
    // No native reader knows it, so what follows needs the sandbox.
    assert_eq!(plan_with_guest(&task, false).answer, None);
    // Without waiting, a free sandbox still answers.
    let alone = plan_waiting(&task, Duration::ZERO).answer;
    assert_eq!(alone.as_ref(), Some(&answer));

    std::thread::scope(|scope| {
        for client in 0..4 {
            scope.spawn(move || {
                for n in 0..4 {
                    let (task, answer) = question(10 * client + n);
                    assert_eq!(plan(&task).answer, Some(answer), "{task}");
                }
            });
        }
        // A program that never ends holds the others up, but not for good.
        scope.spawn(|| {
            let endless = plan("/python\nwhile True: pass");
            assert_eq!(endless.route, "python-error");
        });
    });

    // One who will not wait is sent away while the sandbox is taken.
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            plan("/python\nwhile True: pass");
            done.store(true, Ordering::SeqCst);
        });
        let mut refused = false;
        while !refused && !done.load(Ordering::SeqCst) {
            refused = plan_waiting(&task, Duration::ZERO).answer.is_none();
        }
        assert!(refused);
    });
}
