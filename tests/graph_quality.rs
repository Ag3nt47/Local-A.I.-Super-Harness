//! Exhaustive small graph regressions through the public planner.
//! The reference calculations use no production graph code.
use lash::harness::plan;

fn check(question: &str, expected: Option<usize>) {
    let output = plan(question);
    assert_eq!(output.answer, expected.map(|n| n.to_string()), "{question}");
    if expected.is_some() {
        assert_eq!(output.route, "graph", "{question}");
        assert!(output.hint.is_empty(), "{question}");
    }
}

#[test]
fn directed_distances_match_floyd_warshall() {
    // Every nonempty subset of the 12 possible arcs. Query 0 -> 3 once
    // per topology, including graphs where either endpoint is isolated.
    let arcs: Vec<_> = (0..4)
        .flat_map(|i| (0..4).filter(move |&j| i != j).map(move |j| (i, j)))
        .collect();
    for mask in 1..(1usize << arcs.len()) {
        let mut dist = [[usize::MAX; 4]; 4];
        for (i, row) in dist.iter_mut().enumerate() {
            row[i] = 0;
        }
        let mut edges = Vec::new();
        for (bit, &(i, j)) in arcs.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                let weight = (mask + 7 * bit) % 11;
                dist[i][j] = weight;
                edges.push(format!("{i}->{j}:{weight}"));
            }
        }
        for k in 0..4 {
            for i in 0..4 {
                for j in 0..4 {
                    dist[i][j] = dist[i][j].min(dist[i][k].saturating_add(dist[k][j]));
                }
            }
        }
        let question = format!("/distance 0 3 {}", edges.join(","));
        check(&question, (dist[0][3] != usize::MAX).then_some(dist[0][3]));
    }
}

#[test]
fn five_task_makespans_match_exhaustive_chains() {
    // All 1,024 DAGs compatible with A < B < C < D < E, including
    // independent tasks. Deliberately declare tasks in a different order.
    let names = ['A', 'B', 'C', 'D', 'E'];
    let durations = [3, 7, 2, 5, 4];
    let arcs: Vec<_> = (0..5)
        .flat_map(|i| (i + 1..5).map(move |j| (i, j)))
        .collect();
    for mask in 0..(1usize << arcs.len()) {
        let mut question = String::from("Tasks: D=5, A=3, E=4, C=2, B=7.");
        let mut edges = Vec::new();
        for (bit, &(i, j)) in arcs.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                edges.push((i, j));
                question.push_str(&format!(" {} depends on {}.", names[j], names[i]));
            }
        }
        question.push_str(" Tasks can run in parallel. What is the makespan?");

        // Each subset has exactly one possible order along a path.
        let mut longest = 0;
        for subset in 1..32 {
            let chain: Vec<_> = (0..5).filter(|&i| subset & (1 << i) != 0).collect();
            if chain.windows(2).all(|w| edges.contains(&(w[0], w[1]))) {
                longest = longest.max(chain.iter().map(|&i| durations[i]).sum());
            }
        }
        check(&question, Some(longest));
    }
}

#[test]
fn ambiguous_or_unsupported_requests_get_no_direct_answer() {
    for question in [
        "Edges: A-B:1, B-D:2, A-C:2, C-D:1. What is the shortest path from A to D?",
        "Edges: A-B:2, B-C:2, A-C:7. Find the shortest distance from A to C avoiding B.",
        "Edges: A-B:2, B-C:2. Find the shortest distance from A to C and back.",
        "Edges: A-B:2, B-C:2. Find the shortest distance from A to C. Return JSON.",
        "A takes 2 days. B takes 3 days. C takes 4 days. Only two workers are available. What is the makespan?",
        "Tasks: A=3, B=3, C=5. C depends on A and B. What is the critical path?",
        "Tasks: A=4, B=2. B starts one day after A starts. What is the makespan?",
        "Tasks: A=4, B=2. B depends on A or C. What is the makespan?",
    ] {
        check(question, None);
    }
}
