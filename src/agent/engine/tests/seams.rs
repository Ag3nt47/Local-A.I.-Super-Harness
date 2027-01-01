//! What the parts of the loop hand to each other.
use super::{
    super::{attempt::Form, prompt::View},
    *,
};
use crate::agent::{
    needs::Gap,
    place::{Aim, Place},
};

const CODE: &str =
    "def scan(text):\n    return text\n\n\nclass Parser:\n    def atom(self):\n        return 1\n";

fn named(names: &[&str]) -> Aim {
    let place = |name: &&str| Place {
        path: "app.py".into(),
        name: (*name).into(),
    };
    Aim {
        ask: names.iter().map(place).collect(),
        tried: Vec::new(),
    }
}

/// The prompt for a block of code in `app.py`.
fn shown(engine: &Engine, aim: &Aim, gaps: &[Gap], only_code: bool) -> String {
    let role = &engine.roles["worker"];
    let form = Form {
        offer: Vec::new(),
        code: true,
        new: Vec::new(),
        all_shown: true,
        may_finish: false,
        only_code,
        schema: None,
    };
    let view = View {
        at: 0,
        backend: &role.backend,
        fit: &role.fit,
        form: &form,
        focus: &["app.py".to_owned()],
        turns: &[],
        now: &Standing {
            cause: "error: 1 is not 2".into(),
            ..Standing::default()
        },
        gaps,
        aim,
        failed: &[],
        pivot: None,
        room: 400,
    };
    engine.prompt(&view).user
}

#[tokio::test]
async fn an_aim_names_the_functions_to_write() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("app.py", CODE);
    let (base, _) = scripted(&[], 8192).await;
    with_engine(&parted(&s, &base), |engine| {
        let free = shown(engine, &Aim::default(), &[], false);
        let (front, last) = free.rsplit_once('\n').unwrap();
        assert_eq!(last, "Say in one sentence what is wrong. Then write each function you change, in full, in one ```python block.");
        let aimed = shown(engine, &named(&["scan", "Parser.atom"]), &[], false);
        let (same, last) = aimed.rsplit_once('\n').unwrap();
        assert!(same.starts_with(front), "nothing before it changes");
        assert!(last.contains("Most likely: `scan` (app.py), `Parser.atom` (app.py)."));
        // A model that only talked is still told not to.
        assert!(shown(engine, &named(&["scan"]), &[], true)
            .ends_with(" Write only code, no other text."));
    })
    .await;
}

#[tokio::test]
async fn a_gap_is_told_in_a_line() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("app.py", CODE);
    let (base, _) = scripted(&[], 8192).await;
    let gap = Gap {
        name: "scan".into(),
        place: None,
        line: "The test gives scan a second argument.".into(),
    };
    with_engine(&parted(&s, &base), |engine| {
        let text = shown(engine, &Aim::default(), std::slice::from_ref(&gap), false);
        assert!(text.contains(&format!("does not have yet:\n- {}\n", gap.line)));
    })
    .await;
}

#[tokio::test]
async fn a_part_can_be_switched_off() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("app.py", CODE);
    s.file(
        ".lash/craft/ours.md",
        "## Our limits\nwhen: limits!\nCount from one.\n",
    );
    let (base, _) = scripted(&[], 8192).await;
    let all = parted(&s, &base);
    let less = Job {
        without: vec!["cards".into(), "whole".into()],
        ..job(&s, &base)
    };
    let text = |engine: &mut Engine| shown(engine, &Aim::default(), &[], false);
    let with = with_engine(&all, text).await;
    let (front, rest) = with.split_once("\n# A way that works: ").unwrap();
    let (cards, back) = rest.split_once("\n# Now\n").unwrap();
    assert!(cards.contains("Our limits\nCount from one."), "{cards}");
    let without = with_engine(&less, text).await;
    assert_eq!(without, format!("{front}\n# Now\n{back}"));

    let unknown = Job {
        without: vec!["cards".into(), "luck".into()],
        ..job(&s, &base)
    };
    let why = run(&unknown).await.unwrap_err().to_string();
    assert!(why.contains("Unknown part luck") && why.contains("places, layout"));
}

#[tokio::test]
async fn a_run_ends_when_its_units_are_used_up() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let (base, seen) = scripted(&["I cannot do this."; 20], 16_384).await;
    let job = Job {
        goal: "Every get function of the shop returns 1.".into(),
        units: Some(150),
        ..job(&s, &base)
    };
    let report = run(&job).await.unwrap();
    assert_eq!(seen.lock().unwrap().len(), 2, "a reply costs 101 units");
    assert_eq!((report.verdict, report.calls), (Verdict::Failed, 2));
    let kinds = kinds(&report);
    let steps = kinds.iter().filter(|k| *k == "step").count();
    assert_eq!(steps, 2, "no step is taken up that has no reply left");
}

#[tokio::test]
async fn units_end_a_turn_between_two_batches_of_replies() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    for samples in [8, 16] {
        let (base, seen) = scripted(&["I cannot do this."; 80], 16_384).await;
        let job = Job {
            units: Some(450),
            samples: Some(samples),
            tries: Some(4),
            forget: true,
            ..job(&s, &base)
        };
        run(&job).await.unwrap();
        // Four single replies leave 46 units, which one batch of two uses up.
        assert_eq!(seen.lock().unwrap().len(), 6, "{samples} samples");
    }
}

#[tokio::test]
async fn units_end_planning_between_two_batches_of_plans() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    for n in 0..8 {
        s.file(&format!("part{n}.py"), "def part():\n    return 1\n");
    }
    let (base, seen) = scripted(&["I cannot do this."; 20], 8192).await;
    let job = Job {
        goal: "Raise the high limit to nine and keep the low limit as it is, then stop. Do not touch any other file in there.".into(),
        units: Some(150),
        ..job(&s, &base)
    };
    run(&job).await.unwrap();
    assert_eq!(
        seen.lock().unwrap().len(),
        2,
        "the third plan is not asked for"
    );
}

#[tokio::test]
async fn the_largest_seed_is_as_good_as_any() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    let (base, seen) = scripted(&["I cannot do this."; 20], 8192).await;
    let job = Job {
        seed: u64::MAX,
        samples: Some(2),
        tries: Some(2),
        forget: true,
        ..job(&s, &base)
    };
    run(&job).await.unwrap();
    let seeds: std::collections::BTreeSet<u64> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|sent| {
            serde_json::from_str::<Value>(sent).unwrap()["seed"]
                .as_u64()
                .unwrap()
        })
        .collect();
    assert_eq!(
        seeds.len(),
        seen.lock().unwrap().len(),
        "no seed comes twice"
    );
}

#[tokio::test]
async fn a_seed_moves_the_seeds_of_all_requests() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    for (seed, first) in [(0, 2), (40, 42)] {
        let (base, seen) = scripted(&[&edit("high = 5", "high = 9")], 8192).await;
        let job = Job {
            seed,
            forget: true,
            ..job(&s, &base)
        };
        run(&job).await.unwrap();
        let sent: Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        assert_eq!(sent["seed"], first);
    }
}

#[tokio::test]
async fn the_file_changed_last_is_the_last_in_order() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let (base, _) = scripted(&[], 8192).await;
    with_engine(&job(&s, &base), |engine| {
        let start = engine.space.checkpoint("before").unwrap();
        // The test, the check and the texts are not code to work on.
        assert_eq!(
            engine.order,
            ["shop/a.py", "shop/b.py", "shop/c.py", "shop/d.py"]
        );
        let tree = &engine.space.tree;
        for (path, text) in [
            ("shop/b.py", "def get_b():\n    return 1\n"),
            ("shop/a.py", "def get_a():\n    return 1\n"),
            ("shop/new.py", "def fresh():\n    return 1\n"),
            ("notes.txt", "done\n"),
        ] {
            std::fs::write(tree.join(path), text).unwrap();
            engine.kit.atlas.refresh(tree, path);
        }
        std::fs::remove_file(tree.join("shop/c.py")).unwrap();
        engine.kit.atlas.refresh(tree, "shop/c.py");
        engine.settle(&start).unwrap();
        assert_eq!(
            engine.order,
            ["shop/d.py", "shop/a.py", "shop/b.py", "shop/new.py"]
        );
    })
    .await;
}

#[tokio::test]
async fn the_trace_says_what_a_prompt_holds_only_where_it_was_noted() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    let (base, _) = scripted(&[], 8192).await;
    let job = job(&s, &base);
    let dir = with_engine(&job, |engine| {
        let backend = engine.roles["worker"].backend.clone();
        let mut prompt = super::super::model::Prompt::default();
        engine.asked(&backend, &prompt, "samples", json!(2));
        prompt.shown = json!({"files":["app.py"]});
        engine.asked(&backend, &prompt, "samples", json!(2));
        engine.record.dir.clone()
    })
    .await;
    let events = record::read(&dir).unwrap();
    let noted: Vec<_> = events.iter().filter(|e| e["kind"] == "prompt").collect();
    assert!(noted[0].get("shown").is_none());
    assert_eq!(noted[1]["shown"]["files"][0], "app.py");
}

#[tokio::test]
async fn a_small_project_is_shown_and_written_in_whole_files() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("app.py", CODE);
    let (base, _) = scripted(&[], 8192).await;
    let job = job(&s, &base);
    let text = with_engine(&job, |engine| {
        assert!(engine.whole(0));
        shown(engine, &named(&["scan"]), &[], false)
    })
    .await;
    assert!(text.starts_with("Goal: Set high to 9 in limits.txt\n\napp.py\n```\n"));
    assert!(text.contains("\n\nother.txt\n```\nnothing here\n```\n"));
    for part in ["# A way that works", "# Goal", "Important", "Most likely"] {
        assert!(!text.contains(part), "{part}");
    }
    s.file("app.py", &"def f():\n    return 1\n".repeat(200));
    assert!(!with_engine(&job, |engine| engine.whole(0)).await);
}
