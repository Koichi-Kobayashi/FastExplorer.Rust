//! 閉じたタブの履歴はウィンドウ単位、復元場所とグループはペイン単位。
use super::*;
use crate::app::groups::{Group, GroupAction};
use std::path::Path;
use std::time::{Duration, Instant};

fn close_grouped(pane: &mut Pane, path: &Path) {
    let app = &mut pane.explorer;
    app.tabs[0].history.visit(PathBuf::new());
    app.update(Message::AddTab, &pane.workers);
    let tab = &mut app.tabs[app.active];
    tab.history.visit(path.into());
    tab.group = Some(1);
    let id = tab.id;
    app.groups.insert(
        1,
        Group {
            expanded: false,
            ..Default::default()
        },
    );
    app.update(Message::CloseTab(id), &pane.workers);
}

fn reopen(pane: &mut Pane) {
    pane.explorer
        .update(Message::Keyboard(keyboard::Key::ReopenTab), &pane.workers);
}

fn settle(d: &mut Desktop) {
    let limit = Instant::now() + Duration::from_secs(10);
    while d.left.explorer.restoring_tab() {
        assert!(Instant::now() < limit, "閉じたタブを復元できませんでした");
        d.left.process();
        d.right.as_mut().unwrap().process();
        d.publish_closed_tab();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn shared_closed_tabs_follow_close_order_and_keep_groups_local_to_each_pane() {
    let mut d = split_desktop();
    close_grouped(&mut d.left, Path::new("tag:左"));
    close_grouped(d.right.as_mut().unwrap(), Path::new("tag:右"));
    assert!(d.left.explorer.can_restore());
    assert!(!Explorer::create(None).can_restore());
    // 同じ番号のグループを左だけで解除しても、右に属する項目は解除しない。
    d.left
        .explorer
        .update(Message::Group(GroupAction::Ungroup(1)), &d.left.workers);
    draw(
        &mut d,
        vec![press(
            egui::Key::T,
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
        )],
    );
    d.publish_closed_tab();
    assert!(d.right_active);
    let app = &d.active().explorer;
    assert_eq!(
        app.tabs[app.active].history.location(),
        Some(Path::new("tag:右"))
    );
    assert_eq!(app.tabs[app.active].group, Some(1));
    assert!(app.groups[&1].expanded);
    assert_eq!(app.tabs.len(), 2);
    reopen(d.active());
    d.publish_closed_tab();
    assert!(!d.right_active);
    let app = &d.left.explorer;
    assert_eq!(
        app.tabs[app.active].history.location(),
        Some(Path::new("tag:左"))
    );
    assert_eq!(app.tabs[app.active].group, None);
    assert!(!app.can_restore());
    assert!(!d.right.as_ref().unwrap().explorer.can_restore());
}

#[test]
fn closing_split_during_restore_routes_into_single_pane_without_aliasing_group_or_id() {
    let root = tempfile::tempdir().unwrap();
    let mut d = split_desktop();
    close_grouped(d.right.as_mut().unwrap(), root.path());
    d.right_active = true;
    reopen(d.active());
    assert!(d.left.explorer.restoring_tab());
    // 列挙を待つ間に分割を解除し、左側で元のタブ番号とグループ番号を使用。
    d.action(true, PaneAction::Toggle);
    let pane = &mut d.left;
    pane.explorer.tabs[0].history.visit(PathBuf::new());
    pane.explorer.tabs[0].group = Some(1);
    pane.explorer.groups.insert(1, Group::default());
    for _ in 0..2 {
        pane.explorer.update(Message::AddTab, &pane.workers);
    }
    settle(&mut d);
    let app = &d.left.explorer;
    assert_eq!(app.tabs.len(), 4);
    assert_eq!(app.tabs[app.active].history.current(), Some(root.path()));
    assert_eq!(app.tabs[app.active].group, None);
    assert_eq!(app.tabs[app.active].id, 3);
    assert!(!d.split && !d.right_active);
    let right = &d.right.as_ref().unwrap().explorer;
    assert!(right.groups.is_empty());
    assert_eq!(right.tabs.len(), 1);
}

#[test]
fn failed_cross_pane_restore_keeps_the_entry_and_ignores_unrelated_results() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("再試行");
    let mut d = split_desktop();
    close_grouped(d.right.as_mut().unwrap(), &path);
    reopen(&mut d.left);
    let right = d.right.as_mut().unwrap();
    // 別ペインの同じタブ番号と世代。こちらの失敗で復元待ちを終えない。
    right.explorer.update(
        Message::Loaded(1, 1, Arc::new(Err(std::io::Error::other("old")))),
        &right.workers,
    );
    assert!(right.explorer.restoring_tab());
    assert!(right.explorer.note.is_empty());
    settle(&mut d);
    assert!(!d.right_active);
    assert!(!d.left.explorer.note.is_empty());
    assert!(d.left.explorer.can_restore());
    std::fs::create_dir(&path).unwrap();
    reopen(&mut d.left);
    settle(&mut d);
    assert!(d.right_active);
    let app = &d.active().explorer;
    assert_eq!(app.tabs[app.active].history.current(), Some(path.as_path()));
    assert_eq!(app.tabs[app.active].group, Some(1));
    assert!(!app.can_restore());
}
