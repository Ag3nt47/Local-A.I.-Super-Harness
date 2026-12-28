use super::solve;

#[test]
fn defers_on_unrelated_text() {
    assert_eq!(solve("What is the capital of France?"), None);
}
