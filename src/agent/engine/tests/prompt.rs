//! What a model is shown and asked for.
use super::{
    super::{attempt::Form, model::Prompt, prompt::View},
    *,
};
use crate::agent::{
    needs::Gap,
    place::{Aim, Place},
};

#[tokio::test]
async fn code_blocks_do_the_work_for_models_that_break_json() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file(
        "app.py",
        "def low():\n    return 1\n\n\ndef high():\n    return 5\n",
    );
    s.file("check.sh", "grep -q 'return 9' app.py && grep -q 'def low' app.py && test -f extra.py || { echo \"error: No module named 'extra'\"; exit 1; }\n");
    let (base, seen) = scripted(
        &[
            "The file is missing.\n```python\nX = 1\n```",
            "high is wrong.\n```python\ndef high():\n    return 9\n```",
        ],
        8192,
    )
    .await;
    std::fs::create_dir_all(s.0.join("home/models")).unwrap();
    let fit = Fit {
        code: true,
        speed: 1.0,
        ..Fit::default()
    };
    std::fs::write(
        profile::path("llama.cpp", "m").unwrap(),
        fit.json().to_string(),
    )
    .unwrap();
    let mut j = parted(&s, &base);
    (j.goal, j.skip_profile) = ("Make high return 9 in app.py".into(), false);
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    assert_eq!(report.changed, ["app.py", "extra.py"]);
    assert!(
        report.diff.contains("-    return 5\n+    return 9") && !report.diff.contains("-def low")
    );
    let seen = seen.lock().unwrap();
    assert!(
        seen[0].contains("extra.py does not exist yet") && !seen[0].contains("response_format")
    );
    assert!(
        !seen[0].contains("# Files"),
        "no map of files that are shown anyway"
    );
}

#[tokio::test]
async fn a_model_that_only_talks_is_asked_for_one_named_function() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file(
        "app.py",
        "def low():\n    return 1\n\n\ndef high():\n    return 5\n",
    );
    s.file(
        "check.sh",
        "grep -q 'return 9' app.py || { echo 'error: high() is 5'; exit 1; }\n",
    );
    let (base, seen) = scripted(
        &[
            "It should be higher.",
            "Still too low.",
            "```python\ndef high():\n    return 9\n```",
        ],
        8192,
    )
    .await;
    std::fs::create_dir_all(s.0.join("home/models")).unwrap();
    let fit = Fit {
        code: true,
        edits: Some(0),
        speed: 1.0,
        ..Fit::default()
    };
    std::fs::write(
        profile::path("llama.cpp", "m").unwrap(),
        fit.json().to_string(),
    )
    .unwrap();
    let mut j = parted(&s, &base);
    (j.goal, j.skip_profile) = ("Return a larger number".into(), false);
    let report = run(&j).await.unwrap();
    assert_eq!(report.verdict, Verdict::Verified, "{:?}", kinds(&report));
    let seen = seen.lock().unwrap();
    assert!(!seen[0].contains("Write only code"));
    assert!(
        seen[2].contains("the whole corrected function high")
            && !seen[2].contains("response_format")
    );
}

/// The functions named, all in one file.
fn places(path: &str, names: &[&str]) -> Vec<Place> {
    let place = |name: &&str| Place {
        path: path.into(),
        name: (*name).into(),
    };
    names.iter().map(place).collect()
}

/// What a test varies of a prompt. The rest is a first turn.
struct Ask<'a> {
    at: usize,
    focus: &'a [&'a str],
    now: Standing,
    aim: Aim,
    gaps: Vec<Gap>,
    new: &'a [&'a str],
    only_code: bool,
}

impl Default for Ask<'_> {
    fn default() -> Self {
        Self {
            at: 0,
            focus: &[],
            now: Standing {
                cause: "AssertionError: 0 != 1".into(),
                signature: "x".into(),
                ..Standing::default()
            },
            aim: Aim::default(),
            gaps: Vec::new(),
            new: &[],
            only_code: false,
        }
    }
}

fn asked(engine: &Engine, ask: &Ask) -> Prompt {
    let role = &engine.roles["worker"];
    let texts = |list: &[&str]| -> Vec<String> { list.iter().map(|t| (*t).into()).collect() };
    let focus = texts(ask.focus);
    let form = Form {
        offer: Vec::new(),
        code: true,
        new: texts(ask.new),
        all_shown: engine.all_shown(&focus, &role.backend, &role.fit),
        may_finish: false,
        only_code: ask.only_code,
        schema: None,
    };
    engine.prompt(&View {
        at: ask.at,
        backend: &role.backend,
        fit: &role.fit,
        form: &form,
        focus: &focus,
        turns: &[],
        now: &ask.now,
        gaps: &ask.gaps,
        aim: &ask.aim,
        failed: &[],
        pivot: None,
        room: 1600,
    })
}

/// Steps made from the tests of `suite_of_four`, each with its rule.
fn plan_of_four(engine: &mut Engine, goal: &str, rule: impl Fn(&str) -> String) {
    let steps = ["a", "b", "c", "d"].map(|n| Step {
        goal: format!("Make the test test_{n} pass.\n{}", rule(n)),
        files: vec![format!("shop/{n}.py")],
        tests: vec![format!("tests.test_shop.T.test_{n}")],
        ..Graph::single("").steps.remove(0)
    });
    engine.graph = Graph {
        goal: goal.into(),
        steps: steps.into(),
    };
}

fn rule_of(name: &str) -> String {
    format!("- `get_{name}` returns 1.")
}

/// The text up to the end of the files.
fn front(text: &str) -> &str {
    text.split_once("\n# Your part now\n").unwrap().0
}

fn last_line(text: &str) -> &str {
    text.lines().last().unwrap()
}

#[tokio::test]
async fn two_steps_share_the_front_of_their_prompts() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let (base, _) = scripted(&[], 16_384).await;
    with_engine(&job(&s, &base), |engine| {
        plan_of_four(engine, "Every get function returns 1.", rule_of);
        let ask = |at, focus| Ask {
            at,
            focus,
            ..Ask::default()
        };
        let first = asked(engine, &ask(0, &["shop/a.py"])).user;
        let second = asked(engine, &ask(1, &["shop/b.py", "shop/a.py"])).user;
        assert_eq!(front(&first), front(&second));
        assert!(
            front(&first).contains("return 0\n== shop/d.py\n"),
            "{first}"
        );
        assert!(first.contains("\nThis step is about shop/a.py.\n"));
        assert!(second.contains("\nPart 2 of 4. Done: 0.\n") && !second.contains("Checklist"));

        // A change moves its file to the end. What stood before it stays.
        let start = engine.space.checkpoint("before").unwrap();
        let tree = &engine.space.tree;
        std::fs::write(tree.join("shop/b.py"), "def get_b():\n    return 1\n").unwrap();
        engine.kit.atlas.refresh(tree, "shop/b.py");
        engine.settle(&start).unwrap();
        let third = asked(engine, &ask(2, &["shop/c.py"]));
        let order = ["shop/a.py", "shop/c.py", "shop/d.py", "shop/b.py"];
        assert_eq!(third.shown["files"], json!(order));
        let same = first.split("== shop/b.py").next().unwrap();
        assert!(third.user.starts_with(same));
    })
    .await;
}

#[tokio::test]
async fn a_text_the_step_is_about_follows_the_code() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("app.py", "def low():\n    return 1\n");
    let (base, _) = scripted(&[], 8192).await;
    with_engine(&parted(&s, &base), |engine| {
        let ask = Ask {
            focus: &["limits.txt", "app.py"],
            ..Ask::default()
        };
        let prompt = asked(engine, &ask);
        assert_eq!(prompt.shown["files"], json!(["app.py", "limits.txt"]));
        assert!(prompt
            .user
            .contains("\n# Other files\n== limits.txt\nlow = 1\nhigh = 5\n"));
    })
    .await;
}

#[tokio::test]
async fn a_large_project_keeps_its_order_and_shows_the_aimed_file() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    for n in 0..30 {
        let body = "    total = total + 1\n".repeat(60);
        let text = format!("def part_{n}(total):\n{body}    return total\n");
        s.file(&format!("shop/part{n}.py"), &text);
    }
    let (base, _) = scripted(&[], 8192).await;
    with_engine(&job(&s, &base), |engine| {
        plan_of_four(engine, "Every get function returns 1.", rule_of);
        let ask = Ask {
            focus: &["shop/a.py"],
            aim: Aim {
                ask: places("shop/c.py", &["get_c"]),
                tried: Vec::new(),
            },
            ..Ask::default()
        };
        let prompt = asked(engine, &ask);
        assert_eq!(prompt.shown["files"], json!(["shop/c.py", "shop/a.py"]));
        let at = |title: &str| prompt.user.find(title).unwrap();
        assert!(at("# The whole request") < at("# Your part now"));
        assert!(at("# Your part now") < at("# Files"));
        assert!(at("# Files") < at("# Current content"));
        assert!(!prompt.user.contains("This step is about"));
    })
    .await;
}

#[tokio::test]
async fn the_choice_of_a_layout_holds_while_files_grow_a_little() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    let code = |lines: usize| format!("def low():\n{}    return 1\n", "    pass\n".repeat(lines));
    s.file("app.py", &code(700));
    let (base, _) = scripted(&[], 8192).await;
    let grow = |engine: &mut Engine, lines| {
        let tree = &engine.space.tree;
        std::fs::write(tree.join("app.py"), code(lines)).unwrap();
        engine.kit.atlas.refresh(tree, "app.py");
        let role = &engine.roles["worker"];
        engine.steady(&role.backend, &role.fit)
    };
    // The limit is 40% of a budget of some 17,000 characters.
    with_engine(&job(&s, &base), |engine| {
        assert!(grow(engine, 700));
        assert!(grow(engine, 900), "a little more is no reason to move");
        assert!(!grow(engine, 1500));
    })
    .await;
    with_engine(&job(&s, &base), |engine| {
        assert!(!grow(engine, 900));
        assert!(!grow(engine, 700), "a little less is none either");
    })
    .await;
}

#[tokio::test]
async fn the_last_line_names_what_to_write() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    s.file("app.py", "def scan(text):\n    return text\n\n\nclass Parser(Base):\n    def atom(self, at):\n        return 1\n");
    s.file(
        "web.js",
        "class Cart {\n  total(tax) {\n    return 0;\n  }\n}\n",
    );
    let (base, _) = scripted(&[], 8192).await;
    with_engine(&parted(&s, &base), |engine| {
        let text = |path, names: &[&str], tried: &[&str], only_code| {
            let ask = Ask {
                focus: &["app.py"],
                aim: Aim { ask: places(path, names), tried: places(path, tried) },
                only_code,
                ..Ask::default()
            };
            asked(engine, &ask).user
        };
        let several = text("app.py", &["scan", "Parser.atom"], &[], false);
        assert_eq!(last_line(&several), "Say in one sentence what is wrong. Then write only the functions that change, at most two, each whole. Most likely: `scan` (app.py), `Parser.atom` (app.py). Begin the block with `def` or `class`, never with the start of the file.");
        let one = text("app.py", &["scan"], &[], false);
        assert_eq!(last_line(&one), "Say in one sentence what is wrong. Write the whole corrected function `scan` (app.py). If another function must change with it, write that one too. Begin the block with `def` or `class`, never with the start of the file.");
        assert!(!one.contains("like this"));
        let method = text("app.py", &["Parser.atom"], &["scan", "Parser.atom"], false);
        assert!(method.contains("\nA change to scan or Parser.atom alone did not help.\nWrite the method `Parser.atom` like this:\nclass Parser(Base):\n    def atom(self, at):\nSay in"), "{method}");
        let script = text("web.js", &["Cart.total"], &[], false);
        assert!(script.contains("like this:\nclass Cart {\n  total(tax) {\n"));
        assert!(last_line(&script).contains("with `function` or `class`, never"));
        // A model that only talked is not asked to talk.
        let only = text("app.py", &["scan"], &[], true);
        assert!(last_line(&only).starts_with("Write the whole") && only.ends_with("no other text."));

        let none = text("app.py", &[], &[], false);
        assert_eq!(last_line(&none), "Say in one sentence what is wrong. Then write each function you change, in full, in one ```python block.");
        let new = Ask {
            focus: &["app.py"],
            aim: Aim { ask: places("app.py", &["scan"]), tried: Vec::new() },
            new: &["extra.py"],
            ..Ask::default()
        };
        assert_eq!(last_line(&asked(engine, &new).user), "The file extra.py does not exist yet. Write all of it in one ```python block.");
    })
    .await;
}

#[tokio::test]
async fn a_long_rule_is_shown_to_its_end() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let (base, _) = scripted(&[], 16_384).await;
    with_engine(&job(&s, &base), |engine| {
        let rule = format!("1. {}END OF RULE", "long ".repeat(50));
        plan_of_four(engine, &format!("{rule}\n2. Short."), rule_of);
        let ask = Ask {
            now: Standing {
                digest: format!("first\n{}END OF LOG", "x".repeat(300)),
                ..Ask::default().now
            },
            ..Ask::default()
        };
        let prompt = asked(engine, &ask);
        assert!(prompt.user.contains(&rule));
        assert!(prompt.user.contains("first\nxxx") && !prompt.user.contains("END OF LOG"));
        assert_eq!(prompt.shown["rules"], 2);
    })
    .await;
}

#[tokio::test]
async fn a_failure_word_calls_up_no_card() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let (base, _) = scripted(&[], 16_384).await;
    with_engine(&job(&s, &base), |engine| {
        plan_of_four(engine, "Every get function returns 1.", |n| match n {
            "b" => "- `get_b` raises ValueError for an invalid name.".into(),
            n => rule_of(n),
        });
        let mut ask = Ask {
            now: Standing {
                cause: "AssertionError: ValueError not raised, error: invalid".into(),
                ..Standing::default()
            },
            ..Ask::default()
        };
        assert_eq!(asked(engine, &ask).shown["cards"], json!([]));
        ask.at = 1;
        assert_eq!(asked(engine, &ask).shown["cards"], json!(["Errors"]));
        // The functions to change also tell what the work is about.
        ask.at = 2;
        ask.aim.ask = places("shop/c.py", &["tokenize"]);
        assert_eq!(asked(engine, &ask).shown["cards"], json!(["Tokenizer"]));
    })
    .await;
}

/// A prompt that has something of every part, with these parts left out.
async fn without(s: &Scratch, base: &str, parts: &[&str]) -> Prompt {
    let job = Job {
        without: parts.iter().map(|p| (*p).into()).collect(),
        ..job(s, base)
    };
    with_engine(&job, |engine| {
        plan_of_four(engine, "Every get function returns 1.", |_| {
            "- `get_a` raises ValueError for an invalid name.".into()
        });
        let line = "    self.assertEqual(get_a(), 1)";
        let ask = Ask {
            focus: &["shop/a.py"],
            now: Standing {
                digest: format!("Traceback (most recent call last):\n  File \"/w/tests/test_shop.py\", line 6, in test_a\n{line}\n    ~~~~~~~~~~~~~~~~^^^^^^^^^^^^\nAssertionError: 0 != 1"),
                ..Ask::default().now
            },
            gaps: vec![Gap { name: "get_a".into(), place: None, line: "get_a takes no name.".into() }],
            aim: Aim { ask: places("shop/a.py", &["get_a"]), tried: Vec::new() },
            ..Ask::default()
        };
        asked(engine, &ask)
    })
    .await
}

#[tokio::test]
async fn each_switch_changes_only_its_part() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let (base, _) = scripted(&[], 16_384).await;
    let all = without(&s, &base, &[]).await.user;

    let gap = "What the test needs and the project does not have yet:\n- get_a takes no name.\n";
    assert!(all.contains(&format!("```\n{gap}")), "after the test");
    let less = without(&s, &base, &["gaps"]).await.user;
    assert_eq!(less, all.replace(gap, ""));

    let (before, card) = all.split_once("\n# A way that works: Errors\n").unwrap();
    let after = &card[card.find("\n# ").unwrap()..];
    let less = without(&s, &base, &["cards"]).await.user;
    assert_eq!(less, format!("{before}{after}"));

    let less = without(&s, &base, &["places"]).await.user;
    let (front, _) = all.rsplit_once('\n').unwrap();
    let free = "Say in one sentence what is wrong. Then write each function you change, in full, in one ```python block.";
    assert_eq!(less, format!("{front}\n{free}"));

    // The other layout has the same parts with the same words.
    let less = without(&s, &base, &["layout"]).await.user;
    assert!(less.find("# Your part now") < less.find("# Current content"));
    assert!(less.contains(gap) && less.contains("# A way that works: Errors\n"));
    assert_eq!(last_line(&less), last_line(&all));

    let none = without(&s, &base, &["places", "layout", "gaps", "cards"]).await;
    assert_eq!(none.user, "# The whole request
Every get function returns 1.

# Your part now
Make the test test_a pass.
- `get_a` raises ValueError for an invalid name.
The test, from tests/test_shop.py:
```
    def test_a(self):
        from shop.a import get_a
        self.assertEqual(get_a(), 1)
```

# Files
- shop/a.py (2 lines) get_a:1
- shop/b.py (2 lines) get_b:1
- shop/c.py (2 lines) get_c:1
- shop/d.py (2 lines) get_d:1

# Current content
== shop/a.py
def get_a():
    return 0

# Now
Checklist (kept by the harness):
[>] 1. Make the test test_a pass.
[ ] 1. Make the test test_b pass.
[ ] 1. Make the test test_c pass.
[ ] 1. Make the test test_d pass.
The check fails: AssertionError: 0 != 1
Its output:
Traceback (most recent call last):
  File \"/w/tests/test_shop.py\", line 6, in test_a
    self.assertEqual(get_a(), 1)
    ~~~~~~~~~~~~~~~~^^^^^^^^^^^^
AssertionError: 0 != 1
Say in one sentence what is wrong. Then write each function you change, in full, in one ```python block.");
}

#[tokio::test]
async fn the_trace_says_what_was_shown() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    s.file("shop/a.py", "def get_a():\n    return 'é'\n");
    let (base, _) = scripted(&[], 16_384).await;
    for parts in [&[][..], &["layout"]] {
        let Prompt { user, shown, .. } = without(&s, &base, parts).await;
        let sections = shown["sections"].as_array().unwrap();
        let sizes: u64 = sections.iter().map(|s| s[1].as_u64().unwrap()).sum();
        assert_eq!(sizes, user.chars().count() as u64);
        for section in sections {
            assert!(user.contains(section[0].as_str().unwrap()));
        }
        assert_eq!(shown["places"], json!(["shop/a.py:get_a"]));
        assert_eq!(shown["cards"], json!(["Errors"]));
        assert!(!shown.to_string().contains("return"), "{shown}");
    }
}

#[tokio::test]
async fn a_long_request_leaves_room_for_a_file() {
    let s = Scratch::new();
    let _lock = bench(&s).await;
    suite_of_four(&s);
    let entry = |n| format!("{n}. Keep what part {n} does now, also for texts with blanks.\n");
    let long: String = (1..=500).map(entry).collect();
    assert!(long.len() > 30_000);
    for window in [8192, 16_384] {
        let (base, _) = scripted(&[], window).await;
        for off in [None, Some("layout".to_owned())] {
            let job = Job {
                without: off.into_iter().collect(),
                ..job(&s, &base)
            };
            with_engine(&job, |engine| {
                let ask = Ask {
                    focus: &["shop/a.py"],
                    ..Ask::default()
                };
                engine.graph = Graph::single(&long);
                let single = asked(engine, &ask);
                plan_of_four(engine, &long, rule_of);
                for prompt in [single, asked(engine, &ask)] {
                    let most = (window - 1600 - 64) * 65 / 100 * 32 / 10;
                    assert!(prompt.user.len() <= most, "{} {most}", prompt.user.len());
                    assert!(prompt.user.contains("def get_a():\n    return 0"));
                }
            })
            .await;
        }
    }
}
