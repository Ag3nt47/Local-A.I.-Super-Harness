//! The questions that showed each gap must stay declined, and every question
//! of the completed levels must stay clear of the rules here.
use super::*;

type Check = fn(&str) -> bool;

fn prompts(file: &str) -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("evals");
    let text = std::fs::read_to_string(root.join(file)).unwrap();
    let cases: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    let field = |case: &serde_json::Value, name: &str| case[name].as_str().unwrap().to_owned();
    cases
        .iter()
        .map(|case| (field(case, "id"), field(case, "prompt")))
        .collect()
}

#[test]
fn known_gaps_are_seen() {
    let traps = prompts("traps/questions.json");
    let groups: [(Check, &str, &[u8]); 4] = [
        (records, "sheets", &[1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 23, 24]),
        (
            sheets,
            "sheets",
            &[10, 11, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22],
        ),
        (symbolic, "forms", &[1, 2, 3, 4, 5, 6, 7, 8, 9]),
        (
            forms,
            "forms",
            &[
                10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
            ],
        ),
    ];
    let mut missed = Vec::new();
    for (check, family, numbers) in groups {
        for n in numbers {
            let id = format!("trap-{family}-{n:02}");
            let (_, prompt) = traps.iter().find(|(name, _)| *name == id).unwrap();
            if !check(prompt) {
                missed.push(id);
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn completed_levels_keep_every_answer() {
    for level in ["gauntlet", "crucible", "rewrites", "restated"] {
        for kind in ["reasoning", "general"] {
            for (id, prompt) in prompts(&format!("{level}/{kind}.json")) {
                let route = crate::harness::plan(&prompt).route;
                assert!(
                    route != "concise" && route != "pass",
                    "{level} {id}: {route}"
                );
            }
        }
    }
}

#[test]
fn the_same_questions_without_the_twist_pass() {
    for (check, text) in [
        (
            forms as Check,
            "If a shift is longer than 6 hours, take off an unpaid 30-minute break.",
        ),
        (
            forms,
            "An account becomes locked at the moment its three most recent attempts are all FAIL.",
        ),
        (
            forms,
            "Each job runs from its start date through its end date, both included.",
        ),
        (
            records,
            "The first 3 nights cost $300 each. Remaining nights cost $90 each.",
        ),
        (
            records,
            "Provider A outages: 10:00-10:40\nProvider B outages: 10:20-11:00",
        ),
        (
            records,
            "Order the codes by date.\n\nL  30 Dec 2027 23:50\nM  1 Jan 2028 03:30",
        ),
        (
            sheets,
            "An order with goods value of $80 or more ships free.",
        ),
        (sheets, "Express orders pay 1.5 times the sum."),
        (
            symbolic,
            "A four-digit code uses the digits 1, 2, 3 and 6 exactly once each.",
        ),
        (
            symbolic,
            "An open hatch stops the fan. A loose cable sounds the alarm.",
        ),
    ] {
        assert!(!check(text), "{text}");
    }
}
