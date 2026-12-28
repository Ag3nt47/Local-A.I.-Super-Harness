//! Exercise the public router with generated ledgers and independent answers.
use lash::harness::plan;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

fn check(query: &str, data: &str, expected: &str) {
    let question = format!("{query}\n{data}");
    let result = plan(&question);
    assert_eq!(result.answer.as_deref(), Some(expected), "{question}");
    assert_eq!(result.route, "table");
    assert!(result.hint.is_empty());
}

fn abstain(query: &str, data: &str) {
    let question = format!("{query}\n{data}");
    assert_eq!(plan(&question).answer, None, "{question}");
}

#[test]
fn read_ledgers_with_varying_sizes_order_and_filters() {
    for seed in 0..24 {
        let mut csv = String::from("Id,Depot,Delta,Price\r\n");
        let mut records = Vec::new();
        let mut totals = BTreeMap::new();
        let mut depots = BTreeSet::new();
        let mut active = Vec::new();
        let mut price_cents = 0;
        let n = 7 + seed;
        let cutoff = seed % 13 - 6;
        for i in 0..n {
            let id = (i + seed) % n + 1;
            let depot = ["Kyoto", "Lima", "Accra", "Oslo"][(id * 3 % 4) as usize];
            let delta = (id * 17 + seed) % 15 - 7;
            let cents = (id * 79 + seed * 23) % 250;
            let open = id % 3 != 0;
            write!(
                csv,
                "{id},{depot},{delta},{}.{:02}\r\n",
                cents / 100,
                cents % 100
            )
            .unwrap();
            records.push(json!({"id": id, "depot": depot, "delta": delta, "open": open}));
            *totals.entry(depot).or_insert(0) += delta;
            if delta >= cutoff {
                price_cents += cents;
                depots.insert(depot);
            }
            if open && delta < cutoff {
                active.push((delta, id));
            }
        }
        let data = serde_json::to_string(&records).unwrap();
        // Work in integer cents so the oracle has no floating-point tolerance.
        let price = format!("{}.{:02}", price_cents / 100, price_cents % 100);
        check(
            &format!("What is the sum of price where delta is at least {cutoff}?"),
            &csv,
            price.trim_end_matches('0').trim_end_matches('.'),
        );
        check(
            &format!("How many distinct depots have delta >= {cutoff}?"),
            &csv,
            &depots.len().to_string(),
        );
        check(
            "/table group by depot sum delta | sort depot | object",
            &csv,
            &json!(totals).to_string(),
        );
        check(
            &format!("Count records where open=true and delta < {cutoff}."),
            &data,
            &active.len().to_string(),
        );
        let expected = |rows: &[(i32, i32)]| {
            serde_json::to_string(&rows.iter().map(|r| r.1).collect::<Vec<_>>()).unwrap()
        };
        check(
            &format!("/table where open=true and delta < {cutoff} | select id | json"),
            &data,
            &expected(&active),
        );
        active.sort_unstable();
        active.truncate(3);
        check(
            &format!("Return the first 3 ids where open=true and delta < {cutoff} sorted by delta then id as a JSON array."),
            &data,
            &expected(&active),
        );
    }
}

#[test]
fn resolve_ties_only_when_the_request_allows_it() {
    let data = "branch,name,score\nN,Ben,9\nS,Ivy,10\nN,Ana,9\nS,Rae,8";
    check("Which name has the highest score?", data, "Ivy");
    check("/table top 2 by score | select name", data, "Ivy, Ben");
    check(
        "Return the top 2 names by score, then name ascending.",
        data,
        "Ivy, Ana",
    );
    for query in [
        "Return the top 2 names by score.",
        "Which name has the highest score where branch=N?",
        "Which branch has the greatest total score?",
        "Which branch has the most rows?",
        "Return names ordered by score.",
        "/table select branch,score | object",
    ] {
        abstain(query, data);
    }
}

#[test]
fn reject_invalid_schemas_before_selecting_or_filtering() {
    for data in [
        "id,label\n1,A\n2,4",
        "id,Id\n1,2",
        "id,\n1,A",
        "id,label\n1,A,B",
        "id,label\n1,A\n2",
        r#"[{"id":1,"label":true},{"id":2,"label":"true"}]"#,
        r#"[{"id":1,"label":1},{"id":2,"label":false}]"#,
        r#"[{"id":1,"label":"a"},{"id":2,"group":"b"}]"#,
        r#"[{"id":1,"label":"a","\u006cabel":"b"}]"#,
        r#"[{"id":1,"label":null}]"#,
    ] {
        abstain("/table where id=1 | select id | json", data);
        abstain("How many rows?", data);
    }
}

#[test]
fn distinguish_quoted_data_from_missing_values_and_column_references() {
    let data = "name,status\nAna,\nBo,open\nLee,name\nYu,missing";
    check("Count rows where status is 'missing'.", data, "1");
    check("Count rows where status is ''.", data, "1");
    check("/table where status=missing | select name", data, "Yu");
    check("/table where status='name' | select name", data, "Lee");
    for query in [
        "Count rows where status is empty.",
        "Count rows where status is NOT blank.",
        "Count rows where status is missing.",
        "Count rows where status is null.",
        "Count rows where status is not set.",
        "Count rows where status is non-empty.",
        "Count rows where status is present.",
        "Count rows where status is name.",
        "Count rows where status is open or missing.",
        "Return names where status is open and category is paid.",
        "/table where status=name | count",
        "/table where status=open and name | count",
        "/table where status=open | select category",
    ] {
        abstain(query, data);
    }
}

#[test]
fn respect_output_shape_and_extra_instructions() {
    let data = "name,units\nTeo,7\nAli,5";
    check(
        "Return names where units > 6. Return a single name.",
        data,
        "Teo",
    );
    for query in [
        "Return names. Return a single name.",
        "Sum units by name. Return a JSON array of names.",
        "What is the sum of units? Return only the count.",
        "How many rows? Explain the calculation.",
        "Return names as a JSON array. Then list the units.",
        "Return names in reverse order.",
    ] {
        abstain(query, data);
    }
}
