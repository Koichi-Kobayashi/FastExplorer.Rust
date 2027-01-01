//! アクティブなペインにキーを送り、非同期の読み込み完了後の履歴を確認する。
use super::*;
use crate::type_ahead::Input;
use egui::{ImeEvent, Key, Modifiers};
use std::time::{Duration, Instant};

fn key(d: &mut Desktop, k: Key, modifiers: Modifiers) {
    draw(d, vec![press(k, modifiers)]);
    wait_for_folder(d.active());
}

#[test]
fn escape_uses_focus_even_with_the_navigation_pane_open() {
    for navigation_focused in [false, true] {
        let mut d = split_desktop();
        d.left.explorer.pane = true;
        key(&mut d, Key::Home, Modifiers::NONE);
        assert_eq!(d.left.explorer.tabs[0].single_index(), Some(0));
        if navigation_focused {
            d.left
                .workers
                .ctx()
                .memory_mut(|m| m.request_focus(egui::Id::unique("nav-toggle")));
        }
        key(&mut d, Key::Escape, Modifiers::NONE);
        // サイドメニューを閉じる操作と一覧の選択解除を一度に行わない。
        assert_eq!(d.left.explorer.pane, !navigation_focused);
        let tab = &d.left.explorer.tabs[0];
        assert_eq!(tab.single_index(), navigation_focused.then_some(0));
        assert_eq!(tab.cursor, Some(0));
        assert!(
            d.right.as_ref().unwrap().explorer.tabs[0]
                .single_index()
                .is_none()
        );
    }
}

#[test]
fn sort_space_requires_two_distinct_presses_before_egui_detects_repeat() {
    let space = || press(Key::Space, Modifiers::NONE);
    for release in [false, true] {
        let mut d = split_desktop();
        key(&mut d, Key::Home, Modifiers::NONE);
        assert!(d.left.explorer.tabs[0].single_path().is_some());
        let mut events = vec![space(), Event::Text(" ".into())];
        if release {
            let mut up = space();
            if let Event::Key { pressed, .. } = &mut up {
                *pressed = false;
            }
            events.push(up);
        }
        events.push(space());
        draw(&mut d, events);
        assert_eq!(d.left.explorer.sort_dialog.is_some(), release);
        assert!(d.right.as_ref().unwrap().explorer.sort_dialog.is_none());
    }
}

#[test]
fn list_shortcuts_never_replace_the_current_editor_or_its_draft() {
    for message in [Message::EditAddress, Message::Command, Message::Filter] {
        let mut d = split_desktop();
        let left = &mut d.left;
        left.explorer.update(message, &left.workers);
        draw(&mut d, vec![]);
        draw(&mut d, vec![Event::Text("資料😀".into())]);
        let before = &d.left.explorer;
        let count = before.tabs.len();
        let request = before.tabs[before.active].request;
        let edit_id = before.edit.as_ref().unwrap().id;
        // コマンド欄には入力時点で「/」がある。接頭辞を含む実際の下書きを比較する。
        let original = before.edit.as_ref().unwrap().text.clone();
        assert!(original.contains("資料😀"));
        for (key, modifiers) in [
            (Key::F5, Modifiers::NONE),
            (Key::T, Modifiers::CTRL | Modifiers::SHIFT),
            (Key::W, Modifiers::CTRL),
        ] {
            draw(&mut d, vec![press(key, modifiers)]);
            let app = &d.left.explorer;
            assert!(!d.right_active && app.tabs.len() == count);
            assert!(app.tabs[app.active].request == request);
            let draft = app.edit.as_ref().expect("入力欄を維持");
            assert_eq!(draft.id, edit_id);
            assert_eq!(draft.text, original, "{key:?}");
        }
    }
}

#[test]
fn backspace_prefers_history_then_parent_without_losing_forward_entries() {
    let root = tempfile::tempdir().unwrap();
    let a = root.path().join("A");
    let b = root.path().join("B");
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    let mut d = split_desktop();
    d.right_active = true;
    let history = &mut d.active().explorer.tabs[0].history;
    *history = Default::default();
    history.visit(a.clone());
    history.visit(b.clone());
    let current = |d: &mut Desktop| {
        d.active().explorer.tabs[0]
            .history
            .current()
            .unwrap()
            .to_owned()
    };
    key(&mut d, Key::Backspace, Modifiers::NONE);
    assert_eq!(current(&mut d), a);
    // 空フォルダーでも親に移動し、元の子を選ぶ。「進む」は A → B の順。
    key(&mut d, Key::Backspace, Modifiers::NONE);
    assert_eq!(current(&mut d), root.path());
    assert_eq!(d.active().explorer.tabs[0].single_path().as_ref(), Some(&a));
    key(&mut d, Key::ArrowRight, Modifiers::ALT);
    assert_eq!(current(&mut d), a);
    key(&mut d, Key::ArrowRight, Modifiers::ALT);
    assert_eq!(current(&mut d), b);
    key(&mut d, Key::ArrowUp, Modifiers::ALT);
    assert_eq!(current(&mut d), root.path());
    key(&mut d, Key::ArrowLeft, Modifiers::ALT);
    assert_eq!(current(&mut d), b);
    assert!(d.right_active);
    assert_eq!(
        d.left.explorer.tabs[0].history.current().unwrap().to_str(),
        Some("テスト")
    );
}

#[test]
fn backspace_ignores_failed_parent_load_and_handles_home_and_locked_tabs() {
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("missing").join("child");
    let mut d = split_desktop();
    let tab = &mut d.left.explorer.tabs[0];
    tab.history = Default::default();
    tab.history.visit(missing.clone());
    key(&mut d, Key::Backspace, Modifiers::NONE);
    let tab = &mut d.left.explorer.tabs[0];
    assert!(tab.error.is_some());
    assert_eq!(tab.history.current(), Some(missing.as_path()));
    assert!(tab.history.forward().is_none() && tab.history.back().is_none());
    tab.history = Default::default();
    tab.history
        .visit(root.path().ancestors().last().unwrap().into());
    key(&mut d, Key::Backspace, Modifiers::NONE);
    key(&mut d, Key::Backspace, Modifiers::NONE);
    let tab = &mut d.left.explorer.tabs[0];
    assert!(tab.history.is_home() && tab.history.back().is_none());
    assert!(tab.history.forward().is_some());
    tab.history = Default::default();
    tab.history.visit(fast_explorer::navigation::NETWORK.into());
    tab.locked = true;
    key(&mut d, Key::Backspace, Modifiers::NONE);
    let app = &d.left.explorer;
    assert!(app.tabs[0].locked && !app.tabs[0].history.is_home());
    assert_eq!(app.tabs.len(), 2);
    assert!(app.tabs[app.active].history.is_home());
}

#[test]
fn backspace_only_edits_an_active_prefix_and_never_steals_text_input() {
    let mut d = split_desktop();
    let pane = &mut d.left;
    let app = &mut pane.explorer;
    let folder = PathBuf::from("テスト");
    let now = Instant::now();
    let type_one = || Message::TypeAhead(Input::Text("👩‍💻".into()), now);
    app.update(type_one(), &pane.workers);
    app.update(Message::TypeAhead(Input::Backspace, now), &pane.workers);
    assert_eq!(app.tabs[0].history.current(), Some(folder.as_path()));
    assert!(!app.tabs[0].loading);
    for modifiers in [Modifiers::CTRL, Modifiers::SHIFT, Modifiers::ALT] {
        key(&mut d, Key::Backspace, modifiers);
    }
    let preedit = Event::Ime(ImeEvent::Preedit {
        text: "にほん".into(),
        active_range_chars: None,
    });
    draw(&mut d, vec![preedit]);
    key(&mut d, Key::Backspace, Modifiers::NONE);
    draw(&mut d, vec![Event::Ime(ImeEvent::Commit("日本".into()))]);
    assert_eq!(
        d.left.explorer.tabs[0].history.current(),
        Some(folder.as_path())
    );
    for message in [Message::EditAddress, Message::Filter, Message::Command] {
        let pane = &mut d.left;
        pane.explorer.update(message, &pane.workers);
        draw(&mut d, vec![]);
        key(&mut d, Key::Backspace, Modifiers::NONE);
        let pane = &mut d.left;
        assert!(pane.explorer.edit.is_some());
        assert_eq!(
            pane.explorer.tabs[0].history.current(),
            Some(folder.as_path())
        );
        pane.explorer.update(Message::Cancel, &pane.workers);
    }
    let pane = &mut d.left;
    pane.explorer.update(type_one(), &pane.workers);
    pane.explorer.update(
        Message::TypeAhead(Input::Backspace, now + Duration::from_secs(1)),
        &pane.workers,
    );
    assert!(pane.explorer.tabs[0].history.is_home());
}
