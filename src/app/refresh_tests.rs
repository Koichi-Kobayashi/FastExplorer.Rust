//! F5 の回帰試験。表示位置は再読み込み中に利用者が動かすこともある。
use super::*;
use std::fs;

fn wait(app: &mut Explorer, ctx: &Workers) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.current().loading || app.current().sort_task.is_some() {
        assert!(Instant::now() < deadline);
        if let Some(message) = ctx.next() {
            app.update(message, ctx);
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    assert!(app.current().error.is_none(), "{:?}", app.current().error);
}

fn index(tab: &Tab, name: &str) -> usize {
    tab.entries.iter().position(|e| e.name == name).unwrap()
}

#[test]
fn paste_respects_input_and_selection_during_transfer_and_reload() -> io::Result<()> {
    use egui::{Event, RawInput};
    // クリップボードや実ファイルの転送を使わず、転送完了通知と一覧の再読込を分けて検証する。
    let dir = tempfile::tempdir()?;
    for name in ["元.txt", "選び直し.txt", "貼付.txt"] {
        fs::write(dir.path().join(name), b"demo")?;
    }
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(dir.path().into(), &ctx);
    wait(&mut app, &ctx);
    let mut outcome = Outcome::failed(dir.path().into());
    outcome.result = Ok(());
    outcome.created = Arc::new(HashSet::from(["貼付.txt".into()]));
    let done = Message::DropDone(Arc::new(outcome));
    for during_reload in [false, true] {
        for action in [
            "入力なし",
            "行変更",
            "ウィンドウ外",
            "入力",
            "タブ切替",
            "絞り込み",
        ] {
            let tab = app.current();
            tab.select(index(tab, "元.txt"), false, false);
            app.transfer_target = Some(paste_wait::Target::new(tab, true));
            app.busy = true;
            if during_reload {
                app.update(done.clone(), &ctx);
            }
            match action {
                "行変更" => {
                    let tab = app.current();
                    tab.select(index(tab, "選び直し.txt"), false, false);
                }
                "ウィンドウ外" | "入力" => app.paste_input(
                    &RawInput {
                        events: vec![if action == "入力" {
                            Event::Text("追加入力".into())
                        } else {
                            Event::WindowFocused(false)
                        }],
                        ..Default::default()
                    },
                    false,
                ),
                "タブ切替" => {
                    app.tabs.push(Tab::new(1));
                    app.switch(1);
                    app.switch(0);
                    app.tabs.pop();
                }
                "絞り込み" => {
                    app.update(Message::Filter, &ctx);
                    let id = app.edit.as_ref().unwrap().id;
                    app.paste_input(&RawInput::default(), false);
                    app.update(Message::FilterText(id, "*.txt".into()), &ctx);
                }
                _ => {}
            }
            if !during_reload {
                app.update(done.clone(), &ctx);
            }
            wait(&mut app, &ctx);
            if action == "絞り込み" {
                assert!(app.edit.is_some());
                assert_eq!(app.current().order.filter, "*.txt");
                app.finish_filter_edit();
                app.current().filter.clear();
                app.current().request_order(&ctx);
                wait(&mut app, &ctx);
            } else {
                let expected = match action {
                    "入力なし" => "貼付.txt",
                    "行変更" => "選び直し.txt",
                    _ => "元.txt",
                };
                assert_eq!(
                    app.current().single_path(),
                    Some(dir.path().join(expected)),
                    "{action} / 再読込中={during_reload}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn first_listing_restores_and_clears_empty_filter_only_at_the_same_wpf_location() -> io::Result<()>
{
    use crate::{interop::Shared, session::Session};
    let root = tempfile::tempdir()?;
    let local = root.path().join("session-v1.txt");
    let shared = root.path().join("window_settings.json");
    let original = root.path().join("初回");
    let other = root.path().join("変更後");
    for folder in [&original, &other] {
        fs::create_dir(folder)?;
        fs::write(folder.join("資料.txt"), b"test")?;
    }
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(original.clone(), &ctx);
    wait(&mut app, &ctx);
    app.current().filter = "*.log".into();
    Session::capture(&app, None).save(&local)?;

    for folder in [&other, &original] {
        // WPF の共有設定は場所だけを持つ。別の場所に以前の検索条件を適用しない。
        let ctx = Workers::new(egui::Context::default());
        fs::write(
            &shared,
            serde_json::json!({"TabPaths":[folder],"SelectedTabIndex":0}).to_string(),
        )?;
        let mut store = Shared::open(root.path().into());
        let state = store.restore(&local)?.unwrap();
        let mut restored = Explorer::create(None);
        restored.restore_session(state);
        restored.activate_deferred(&ctx);
        wait(&mut restored, &ctx);
        let tab = restored.current();
        assert_eq!(tab.history.current(), Some(folder.as_path()));
        assert_eq!(tab.entries.len(), 1);
        if folder == &original {
            assert_eq!(tab.filter, "*.log");
            assert!(tab.order.visible.is_empty());
            restored.update(Message::ClearFilter, &ctx);
            wait(&mut restored, &ctx);
            let cleared = Session::capture(&restored, None);
            store.persist_session(&cleared, &local)?;
            assert!(store.restore(&local)?.unwrap().tabs[0].filter.is_empty());
        }
        assert!(restored.current().filter.is_empty());
        assert_eq!(restored.current().order.visible.len(), 1);
    }
    Ok(())
}

#[test]
fn filter_scope_combines_with_names_navigation_and_select_all() -> io::Result<()> {
    use sections::Scope;
    let root = tempfile::tempdir()?;
    let child = root.path().join("資料📁");
    fs::create_dir(&child)?;
    for name in ["資料A.txt", "別の名前.txt"] {
        fs::write(root.path().join(name), b"test")?;
    }
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(root.path().into(), &ctx);
    wait(&mut app, &ctx);
    app.update(Message::Filter, &ctx);
    let id = app.edit.as_ref().unwrap().id;
    app.update(Message::FilterText(id, "資料*".into()), &ctx);
    app.update(Message::Submit, &ctx);
    wait(&mut app, &ctx);
    assert_eq!(app.current().order.visible.len(), 2);

    app.update(Message::FilterScope(Scope::Folders), &ctx);
    app.update(Message::FilterScope(Scope::Files), &ctx);
    wait(&mut app, &ctx);
    let tab = app.current();
    assert_eq!(*tab.order.visible, [index(tab, "資料A.txt")]);
    tab.select_all();
    app.update(Message::FilterScope(Scope::All), &ctx);
    wait(&mut app, &ctx);
    assert_eq!(app.current().filter, "資料*");
    assert_eq!(app.current().order.visible.len(), 2);
    let tab = app.current();
    assert_eq!(tab.single_index(), Some(index(tab, "資料A.txt")));

    app.update(Message::Refresh, &ctx);
    app.update(Message::FilterScope(Scope::Folders), &ctx);
    wait(&mut app, &ctx);
    let tab = app.current();
    assert_eq!(*tab.order.visible, [index(tab, "資料📁")]);
    assert!(tab.single_index().is_none());
    app.navigate(child, &ctx);
    wait(&mut app, &ctx);
    assert_eq!(app.current().filter_scope(), Scope::Folders);
    app.update(Message::Up, &ctx);
    wait(&mut app, &ctx);
    assert_eq!(app.current().order.visible.len(), 1);
    app.update(Message::Filter, &ctx);
    app.update(Message::Cancel, &ctx);
    wait(&mut app, &ctx);
    assert!(!app.current().has_filter());
    assert_eq!(app.current().order.visible.len(), 3);
    Ok(())
}

#[test]
fn filter_entered_during_load_and_rename_out_of_results_keep_last_query() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let folder = root.path();
    for name in ["a.txt", "b.log", "c.txt", "検査　A.txt"] {
        fs::write(folder.join(name), b"demo")?;
    }
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(folder.into(), &ctx);
    wait(&mut app, &ctx);
    app.current().load(Destination::Refresh, &ctx);
    assert!(app.current().loading);
    app.update(Message::Filter, &ctx);
    let id = app.edit.as_ref().unwrap().id;
    for query in ["*.log", "検査　A", "*.txt"] {
        app.update(Message::FilterText(id, query.into()), &ctx);
    }
    wait(&mut app, &ctx);
    assert_eq!(app.current().order.visible.len(), 3);
    app.finish_filter_edit();
    fs::rename(folder.join("a.txt"), folder.join("a.log"))?;
    app.current().load(
        Destination::Reveal(ItemChange::Renamed(
            "a.txt".into(),
            "a.log".into(),
            Default::default(),
        )),
        &ctx,
    );
    wait(&mut app, &ctx);
    let tab = app.current();
    assert_eq!(tab.filter, "*.txt");
    assert_eq!(tab.order.visible.len(), 2);
    assert!(!tab.selection.contains(index(tab, "a.log")));
    Ok(())
}

#[test]
fn filter_preserves_only_matching_rows_and_watch_does_not_expand_an_old_selection() -> io::Result<()>
{
    let root = tempfile::tempdir()?;
    for name in ["a.txt", "b.log", "c.txt", "d.txt"] {
        fs::write(root.path().join(name), b"file")?;
    }
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(root.path().into(), &ctx);
    wait(&mut app, &ctx);
    app.watch_folder(1, &ctx);
    let tab = app.current();
    let a = index(tab, "a.txt");
    let b = index(tab, "b.log");
    let c = index(tab, "c.txt");
    tab.select(a, false, false);
    tab.select(b, true, false);
    tab.select(c, true, false);
    tab.filter = "*.log".into();
    tab.request_order(&ctx);
    fs::write(root.path().join("新着.txt"), b"new")?;
    tab.filter = "*.txt".into();
    tab.request_order(&ctx);
    wait(&mut app, &ctx);
    let end = Instant::now() + Duration::from_secs(10);
    while app.current().entries.len() != 5 {
        assert!(Instant::now() < end);
        app.watch_folder(1, &ctx);
        while let Some(message) = ctx.next() {
            app.update(message, &ctx);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let paths = |tab: &Tab| tab.selected_paths(root.path().into()).collect();
    let expected = [root.path().join("a.txt"), root.path().join("c.txt")];
    let tab = app.current();
    assert_eq!(tab.order.filter, "*.txt");
    assert_eq!(tab.order.visible.len(), 4);
    assert_eq!(paths(tab), expected);
    tab.offset = 22.;
    tab.filter.clear();
    tab.request_order(&ctx);
    wait(&mut app, &ctx);
    let tab = app.current();
    assert_eq!(paths(tab), expected);
    assert_eq!(tab.cursor, Some(index(tab, "c.txt")));
    assert_eq!(tab.offset, 22.);
    assert_eq!(tab.reveal_position, Some(2));
    Ok(())
}

#[test]
fn group_keys_reopen_and_select_only_the_focused_heading() -> io::Result<()> {
    use eframe::egui::{Event, Key as K, Modifiers};
    let dir = tempfile::tempdir()?;
    for name in ["a.log", "b.txt", "c.txt", "d.zip"] {
        fs::write(dir.path().join(name), b"file")?;
    }
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(dir.path().into(), &ctx);
    wait(&mut app, &ctx);
    app.current().grouping.by = sections::By::Kind;
    app.current().request_order(&ctx);
    wait(&mut app, &ctx);
    let first = index(app.current(), "a.log");
    app.current().select(first, false, false);
    let send = |app: &mut Explorer, key| {
        let event = Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL | Modifiers::SHIFT,
        };
        let key = crate::keyboard::command(&event, 5, 0).unwrap();
        app.update(Message::Keyboard(key), &ctx);
        wait(app, &ctx);
    };
    send(&mut app, K::ArrowDown);
    assert_eq!(app.current().section_focus.as_ref().unwrap().index, 1);
    assert_eq!(app.current().single_index(), Some(first));
    send(&mut app, K::ArrowLeft);
    assert!(app.current().order.sections[1].folded);
    send(&mut app, K::Enter);
    let tab = app.current();
    assert!(!tab.order.sections[1].folded);
    assert_eq!(tab.selection.count(4), 2);
    assert!(tab.selection.contains(index(tab, "b.txt")));
    assert!(tab.selection.contains(index(tab, "c.txt")));
    send(&mut app, K::ArrowUp);
    send(&mut app, K::ArrowUp);
    send(&mut app, K::ArrowRight);
    assert_eq!(app.current().section_focus.as_ref().unwrap().index, 0);
    app.update(Message::Keyboard(Key::ClearSelection), &ctx);
    assert!(app.current().section_focus.is_none());
    Ok(())
}

#[test]
fn f5_preserves_selection_primary_shift_anchor_and_scroll_without_revealing_first() -> io::Result<()>
{
    let dir = tempfile::tempdir()?;
    let path = |s: &str| dir.path().join(s);
    for name in ["1.txt", "2.txt", "3.txt", "別.log"] {
        fs::write(path(name), b"abc")?;
    }
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(dir.path().into(), &ctx);
    wait(&mut app, &ctx);
    app.current().filter = "*.txt".into();
    app.current().request_order(&ctx);
    wait(&mut app, &ctx);
    let tab = app.current();
    tab.select(index(tab, "2.txt"), false, false);
    tab.move_cursor(crate::keyboard::Movement::By(1), true);
    tab.reveal_position = None;
    tab.offset = 412.5;
    tab.horizontal_offset = 98.;
    tab.locked = true;
    fs::write(path("0.txt"), b"new")?;
    fs::write(path("3.txt"), b"updated")?;
    app.update(Message::Keyboard(Key::Refresh), &ctx);
    wait(&mut app, &ctx);
    let tab = app.current();
    assert_eq!(tab.filter, "*.txt");
    assert_eq!(tab.order.visible.len(), 4);
    assert_eq!(tab.selection.count(4), 2);
    assert_eq!(tab.selection.file_bytes(), Some(10));
    assert_eq!(tab.cursor, Some(index(tab, "3.txt")));
    assert_eq!(tab.anchor, Some(index(tab, "2.txt")));
    assert!(tab.selection.contains(index(tab, "3.txt")));
    assert!(tab.selection.contains(index(tab, "2.txt")));
    assert_eq!((tab.offset, tab.horizontal_offset), (412.5, 98.));
    assert!(tab.reveal_position.is_none());
    tab.move_cursor(crate::keyboard::Movement::By(-1), true);
    assert_eq!(tab.single_path(), Some(path("2.txt")));
    Ok(())
}

#[test]
fn f5_honors_newer_escape_select_all_and_scrolling_while_loading() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("A.txt"), b"a")?;
    fs::write(dir.path().join("B.txt"), b"b")?;
    let ctx = Workers::new(egui::Context::default());
    let mut app = Explorer::create(None);
    app.navigate(dir.path().to_owned(), &ctx);
    wait(&mut app, &ctx);
    let tab = app.current();
    tab.select(index(tab, "B.txt"), false, false);
    app.update(Message::Refresh, &ctx);
    app.update(Message::Keyboard(Key::ClearSelection), &ctx);
    app.current().offset = 42.;
    app.current().horizontal_offset = 5.;
    wait(&mut app, &ctx);
    let tab = app.current();
    assert_eq!(tab.selection.count(2), 0);
    assert_eq!(tab.cursor, Some(index(tab, "B.txt")));
    assert_eq!(tab.anchor, tab.cursor);
    assert_eq!((tab.offset, tab.horizontal_offset), (42., 5.));

    fs::write(dir.path().join("C.txt"), b"new")?;
    app.update(Message::Keyboard(Key::Refresh), &ctx);
    app.update(Message::Keyboard(Key::SelectAll), &ctx);
    wait(&mut app, &ctx);
    let tab = app.current();
    assert_eq!(tab.order.visible.len(), 3);
    assert_eq!(tab.selection.count(3), 2);
    assert!(!tab.selection.contains(index(tab, "C.txt")));
    assert_eq!(tab.selection.file_bytes(), Some(2));
    Ok(())
}

#[test]
fn f5_drops_missing_rows_and_matches_case_changes_without_expanding_filter() {
    let mut tab = Tab::new(1);
    let row = |s: &str| Entry::new(s.into(), 0, 10, 0);
    let order = |entries: &[Entry]| {
        ListOrder::new(
            entries,
            Arc::new((0..entries.len()).collect()),
            Sort::default(),
            "*.txt".into(),
            || false,
        )
    };
    tab.entries = Arc::new(vec![row("Résumé.txt"), row("削除.txt"), row("項目.log")]);
    tab.order = Arc::new(order(&tab.entries));
    tab.select(0, false, false);
    tab.select(1, false, true);
    let entries = vec![row("項目.log"), row("追加.txt"), row("RÉSUMÉ.txt")];
    let new_order = order(&entries);
    let result = RefreshedRows::capture(&tab)(&entries, &new_order, &Task::default()).unwrap();
    assert_eq!(result.after.cursor, Some(2));
    assert_eq!(result.after.anchor, Some(2));
    assert_eq!(result.after.selection.count(2), 1);
    assert!(result.after.selection.contains(2));
    let cancelled = Task::default();
    cancelled.cancel();
    assert!(RefreshedRows::capture(&tab)(&entries, &new_order, &cancelled).is_none());
}

#[test]
fn f5_keeps_large_selections_compact_and_limits_them_to_previously_visible_names() {
    const COUNT: usize = 100_000;
    let mut tab = Tab::new(1);
    tab.entries = Arc::new(
        (0..=COUNT)
            .map(|i| Entry::new(format!("row{i}.txt").into(), 0, 2, 1))
            .collect(),
    );
    let order = |visible: Vec<usize>| {
        ListOrder::new(
            &tab.entries,
            Arc::new(visible),
            Sort::default(),
            String::new(),
            || false,
        )
    };
    tab.order = Arc::new(order((0..COUNT).collect()));
    let refreshed = order((0..=COUNT).rev().collect());
    tab.select_all();
    let selection = RefreshedRows::capture(&tab)(&tab.entries, &refreshed, &Task::default())
        .unwrap()
        .after
        .selection;
    assert!(selection.all);
    assert_eq!(selection.exceptions, HashSet::from([COUNT]));
    assert_eq!(selection.file_bytes(), Some((2 * COUNT) as u128));
}
