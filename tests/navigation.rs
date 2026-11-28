use fast_explorer::navigation::{Direction, Generation, History};
use std::path::Path;

#[test]
fn tabs_keep_independent_histories_and_truncate_forward_entries() {
    let mut first = History::default();
    let mut second = History::default();
    first.visit("C:\\A".into());
    first.visit("C:\\B".into());
    second.visit("D:\\Different".into());
    first.step(Direction::Back);
    assert_eq!(first.current(), Some(Path::new("C:\\A")));
    assert_eq!(first.forward(), Some(Path::new("C:\\B")));
    first.visit("C:\\C".into());
    assert!(first.forward().is_none());
    assert_eq!(second.current(), Some(Path::new("D:\\Different")));
}

#[test]
fn late_results_are_rejected_per_tab() {
    let mut first = Generation::default();
    let mut second = Generation::default();
    let old = first.advance();
    let current = first.advance();
    let second_request = second.advance();
    assert!(!first.accepts(old));
    assert!(first.accepts(current));
    assert!(second.accepts(second_request));
}
