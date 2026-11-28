use fast_explorer::navigation::{Direction, Generation, History, breadcrumbs};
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

#[test]
fn breadcrumbs_link_to_each_level_from_the_drive_root() {
    let path = Path::new(r"C:\資料\作業😀");
    let items = breadcrumbs(path);
    let labels: Vec<_> = items.iter().map(|item| item.label.as_str()).collect();
    assert_eq!(labels, [r"C:\", "資料", "作業😀"]);
    assert_eq!(items[1].path, Path::new(r"C:\資料"));
    assert_eq!(items[2].path, path);
}

#[test]
fn breadcrumbs_keep_unc_and_verbatim_roots() {
    for root in [r"\\server\share\", r"\\?\C:\", r"\\?\UNC\server\share\"] {
        let path = Path::new(root).join("作業");
        let items = breadcrumbs(&path);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].path, Path::new(root));
        assert_eq!(items[1].path, path);
    }
}

#[test]
fn repeated_breadcrumb_names_have_unique_labels_and_keep_their_paths() {
    let path = Path::new(r"C:\資料\資料\資料（階層3）");
    let items = breadcrumbs(path);
    assert_eq!(items[1].label, "資料");
    assert_ne!(items[2].label, items[1].label);
    assert_ne!(items[2].label, items[3].label);
    assert_eq!(items[2].path, Path::new(r"C:\資料\資料"));
    assert_eq!(items[3].label, "資料（階層3）");
}
