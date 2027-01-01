//! 環境変数、通常の設定先、場所一覧に触れず、設定スレッドとの受け渡しを検査する。
use super::*;
use serde_json::json;
use std::{fs, os::windows::fs::OpenOptionsExt, rc::Rc, sync::mpsc};

fn load(
    root: &Path,
    initial: Option<PathBuf>,
    late_restore: bool,
    workers: &Workers,
) -> io::Result<Explorer> {
    let mut app = Explorer::create(initial);
    app.probe.path = None;
    assert_eq!(app.waiting_session, app.initial.is_none());
    // 起動先の列挙・ドライブ検出は行わず、指定先が既に開いた状態を作る。
    let path = app.initial.take().unwrap_or_default();
    app.tabs[0].history.visit(path);
    app.waiting_preferences = true;
    app.store = Some(Rc::new(Store::start_in(
        workers.for_pane(),
        app.waiting_session || late_restore,
        root.into(),
        root.into(),
    )?));
    let end = Instant::now() + Duration::from_secs(10);
    while app.waiting_for_appearance() || !app.library_ready {
        assert!(Instant::now() < end, "設定読み込み待ち {}", app.note);
        app.poll_settings(workers);
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(app)
}

#[test]
fn tag_path_survives_pane_sync_tab_recreation_and_settings_restart() -> io::Result<()> {
    use crate::columns::PathChange;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::write(root.join("window_settings.json"), "{}")?;
    let workers = Workers::new(egui::Context::default());
    let open = || load(root, Some("tag:品質".into()), false, &workers);
    let mut app = open()?;
    app.sync_tag_view(&workers);
    let mut right = app.other_pane(&workers);
    for change in [
        PathChange::Width(297.25),
        PathChange::After(Column::Kind),
        PathChange::Visible(false),
    ] {
        app.update(Message::Columns(Change::TagPath(change)), &workers);
    }
    right.sync_settings(&app, &workers);
    let expected = app.columns.layout.tag_path;
    assert_eq!(right.columns.layout.tag_path, expected);
    assert!(!expected.visible);
    assert_eq!(expected.after, Column::Kind);
    assert_eq!(expected.width, 297.25);
    drop(right);
    drop(app);
    let mut reopened = open()?;
    reopened.sync_tag_view(&workers);
    assert_eq!(reopened.columns.layout.tag_path, expected);
    reopened.current().history.visit(root.into());
    reopened.sync_tag_view(&workers);
    assert!(reopened.tag_view.is_none());
    reopened.current().history.visit("tag:別のタグ".into());
    reopened.sync_tag_view(&workers);
    assert!(reopened.tag_view.is_some());
    assert_eq!(reopened.columns.layout.tag_path, expected);
    assert!(!root.join("folder_column_widths.db").exists());
    Ok(())
}

#[test]
fn startup_preserves_the_saved_filter_sort_and_view_in_the_first_listing() -> io::Result<()> {
    let workers = Workers::new(egui::Context::default());
    for explorer_order in [false, true] {
        let profile = tempfile::tempdir()?;
        let root = profile.path();
        let folder = root.join("一覧");
        fs::create_dir_all(folder.join("資料フォルダー"))?;
        fs::write(folder.join("資料1.txt"), b"1")?;
        fs::write(folder.join("資料2.txt"), b"22")?;
        fs::write(folder.join("対象外.txt"), b"333")?;
        fs::write(
            root.join("window_settings.json"),
            json!({
                "TabPaths": [folder], "SelectedTabIndex": 0,
                "FolderSortMode": u8::from(explorer_order)
            })
            .to_string(),
        )?;
        fs::write(
            root.join("session-v1.txt"),
            format!(
                "0 false true\n-\nTiles/3\ttrue\t13\t{}\t資料*\n",
                folder.display()
            ),
        )?;
        let mut app = load(root, None, false, &workers)?;
        // activate_deferred を呼ぶ前に、先読みのみで結果が揃うこと。
        assert!(!app.current().deferred);
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.current().loading {
            assert!(Instant::now() < deadline);
            app.poll_settings(&workers);
            std::thread::sleep(Duration::from_millis(2));
        }
        let tab = app.current();
        assert_eq!(tab.mode, view::grid::Mode::Tiles);
        assert_eq!(tab.order.filter, "資料*");
        assert_eq!(tab.order.sort.column, Column::Size);
        assert!(tab.order.sort.descending);
        assert_eq!(tab.order.files_first, explorer_order);
        assert!(tab.sort_task.is_none());
        let names: Vec<_> = tab
            .order
            .visible
            .iter()
            .map(|&i| tab.entries[i].name.to_string_lossy())
            .collect();
        let expected = if explorer_order {
            ["資料2.txt", "資料1.txt", "資料フォルダー"]
        } else {
            ["資料フォルダー", "資料2.txt", "資料1.txt"]
        };
        assert_eq!(names, expected);
    }
    Ok(())
}

#[test]
fn startup_reads_only_the_selected_tab_of_a_visible_right_pane() -> io::Result<()> {
    let workers = Workers::new(egui::Context::default());
    for visible in [false, true] {
        let profile = tempfile::tempdir()?;
        let root = profile.path();
        let left = root.join("左");
        let right = root.join("右");
        let other = root.join("未選択");
        for path in [&left, &right, &other] {
            fs::create_dir(path)?;
        }
        fs::write(left.join("左の一覧.txt"), b"left")?;
        fs::write(right.join("右の一覧.txt"), b"right")?;
        fs::write(
            root.join("window_settings.json"),
            json!({
                "TabPaths": [left], "SelectedTabIndex": 0,
                "IsSplitPaneEnabled": visible,
                "LeftPaneTabPaths": [left], "SelectedLeftPaneTabIndex": 0,
                "RightPaneTabPaths": [other, right], "SelectedRightPaneTabIndex": 1
            })
            .to_string(),
        )?;
        let mut app = load(root, None, false, &workers)?;
        let (state, list) = app.restored_split.take().unwrap();
        assert_eq!(state.visible, visible);
        assert_eq!(list.is_some(), visible);
        let right_workers = workers.for_pane();
        let mut pane = app.other_pane(&right_workers);
        pane.restore_with_prefetch(*state.right, list, None);
        assert_eq!(pane.active, 1);
        assert!(pane.tabs[0].deferred && !pane.tabs[0].loading);
        if !visible {
            assert!(pane.current().deferred && !pane.current().loading);
            continue;
        }
        let ticket = pane.current().request;
        assert!(pane.current().loading && !pane.current().deferred);
        pane.activate_deferred(&right_workers);
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.current().loading || pane.current().loading {
            assert!(Instant::now() < deadline);
            app.poll_settings(&workers);
            pane.poll_startup(&right_workers);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(pane.current().request == ticket);
        assert_eq!(app.current().entries[0].name, "左の一覧.txt");
        assert_eq!(pane.current().entries[0].name, "右の一覧.txt");
        assert!(app.startup.is_none() && pane.startup.is_none());
        assert!(pane.tabs[0].deferred && pane.tabs[0].entries.is_empty());
    }
    Ok(())
}

#[test]
fn explicit_folder_and_extra_tab_never_overwrite_normal_session_even_with_late_restore()
-> io::Result<()> {
    let profile = tempfile::tempdir()?;
    let root = profile.path();
    let workers = Workers::new(egui::Context::default());
    let shared = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    let target = root.join("明示😀");
    fs::create_dir(&target)?;
    let saved = json!({
        "TabPaths": [root.join("元A"), "", root.join("元B")],
        "SelectedTabIndex": 1, "KeepRunningInBackground": true, "Other": "残す"
    })
    .to_string();
    let state = "0 true false\n-\n0\tfalse\t13\t\t\n";
    fs::write(&shared, &saved)?;
    fs::write(&local, state)?;
    // 本来は復元要求を出さない。遅れて通常の復元結果が届いても受け付けない。
    for late in [false, true] {
        let mut app = load(root, Some(target.clone()), late, &workers)?;
        assert!(app.preferences.resident);
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].history.current(), Some(target.as_path()));
        app.update(Message::OpenInTab(PathBuf::new()), &workers);
        assert_eq!(app.tabs.len(), 2);
        assert!(!app.saves_session() && !app.can_repair_session);
        app.save_session(Session::capture(&app, None));
        drop(app);
        assert_eq!(fs::read(&shared)?, saved.as_bytes());
        assert_eq!(fs::read(&local)?, state.as_bytes());
    }
    let app = load(root, None, false, &workers)?;
    assert!(app.saves_session());
    assert_eq!((app.tabs.len(), app.active), (3, 1));
    assert!(app.tabs[1].history.is_home());
    Ok(())
}

#[test]
fn dropping_last_window_drains_queued_session_and_releases_profile_handles() -> io::Result<()> {
    let profile = tempfile::tempdir()?;
    let root = profile.path();
    let shared = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    let workers = Workers::new(egui::Context::default());
    let mut app = load(root, None, false, &workers)?;
    assert!(app.saves_session());
    app.save_session(Session::capture(&app, None));
    let folder = root.join("最後の状態");
    app.tabs[0].history.visit(folder.clone());
    let (tx, rx) = mpsc::channel();
    app.queue_setting(Save::FinishSession(Session::capture(&app, None), tx));
    // 保存結果を先に待たない。最後の参照を手放した直後に保存が完了していること。
    drop(app);
    rx.try_recv().unwrap()?;
    let latest = Session::read(&local)?.unwrap();
    assert_eq!(latest.tabs[0].path, folder);
    let json = crate::interop::file::read(&shared, json!({}))?;
    assert_eq!(json["TabPaths"], json!([folder]));
    for path in [&shared, &local] {
        drop(fs::File::options().read(true).share_mode(0).open(path)?);
    }
    profile.close()
}

#[test]
fn session_end_persists_the_last_visible_state_and_keeps_the_tray_snapshot() -> io::Result<()> {
    use crate::view::title::{session_message, take_session_save};
    use windows::Win32::UI::WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION};
    let workers = Workers::new(egui::Context::default());
    for hidden in [false, true] {
        let profile = tempfile::tempdir()?;
        let root = profile.path();
        let mut app = load(root, None, false, &workers)?;
        app.tabs[0].history.visit(root.join("退避"));
        app.save_session(Session::capture(&app, None));
        for (msg, confirmed, folder) in [
            (WM_QUERYENDSESSION, false, "照会"),
            (WM_ENDSESSION, true, "確定"),
        ] {
            app.tabs[0].history.visit(root.join(folder));
            session_message(msg, confirmed);
            if take_session_save(false, hidden) {
                app.save_session(Session::capture(&app, None));
            }
        }
        session_message(WM_ENDSESSION, false);
        drop(app);
        let latest = Session::read(&root.join("session-v1.txt"))?.unwrap();
        assert_eq!(
            latest.tabs[0].path,
            root.join(if hidden { "退避" } else { "確定" })
        );
    }
    Ok(())
}
