//! 左右を一緒に描画し、実際の設定ファイルやクリップボードを使わずに切り替えを検証する。
use super::*;
use crate::{app::EditKind, interop::Shared};
use egui::{Key, Modifiers};
use std::{
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

fn open(pane: &mut Pane, location: &Path) {
    pane.explorer
        .update(Message::Navigate(location.into()), &pane.workers);
    wait_for_folder(pane);
    assert_eq!(
        pane.explorer.tabs[pane.explorer.active].history.current(),
        Some(location)
    );
}

fn press_release(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            pressed,
            modifiers,
            repeat: false,
            physical_key: None,
        })
        .into()
}

#[test]
fn first_split_copies_only_the_location_even_for_locked_tag_tabs() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    for location in [Path::new("tag:資料📁"), root.path(), Path::new("")] {
        let mut d = Desktop::new(Explorer::create(None), Workers::prepare(), None, None);
        let left = &mut d.left.explorer;
        left.groups.insert(1, Default::default());
        let tab = &mut left.tabs[0];
        tab.history.visit("tag:以前".into());
        tab.history.visit(location.into());
        tab.locked = true;
        tab.group = Some(1);
        tab.filter = "親だけ".into();
        tab.preview = Some(260.0);
        d.action(false, PaneAction::Toggle);
        assert!(d.split && !d.right_active);
        let right = d.right.as_mut().unwrap();
        wait_for_folder(right);
        let tab = &right.explorer.tabs[0];
        assert_eq!(tab.history.location(), Some(location));
        assert!(tab.history.back().is_none());
        assert!(tab.group.is_none() && !tab.locked);
        assert!(tab.filter.is_empty() && tab.preview.is_none());
        let tab = &d.left.explorer.tabs[0];
        assert!(tab.locked && tab.group == Some(1));
        assert_eq!(tab.history.back(), Some(Path::new("tag:以前")));
    }
    Ok(())
}

#[test]
fn right_click_on_opposite_vertical_strip_keeps_refresh_in_the_current_pane() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let mut d = split_desktop();
    for pane in [&mut d.left, d.right.as_mut().unwrap()] {
        pane.explorer.vertical = true;
        open(pane, temp.path());
    }
    draw(&mut d, vec![]);
    let ctx = d.left.workers.ctx();
    // メニューの選択は行わず、入力フックで押下・解放後の宛先を調べる。
    let right_click = |d: &mut Desktop, pos| {
        let mut input = egui::RawInput {
            events: [true, false]
                .map(|pressed| Event::PointerButton {
                    button: PointerButton::Secondary,
                    pos,
                    pressed,
                    modifiers: Modifiers::NONE,
                })
                .into(),
            ..Default::default()
        };
        d.raw_input_hook(&ctx, &mut input);
    };
    for right in [false, true] {
        d.right_active = right;
        let tab = d.pane(!right).view.tab_rect(0).center();
        right_click(&mut d, tab);
        assert_eq!(d.right_active, right);
        let previous = d.pane(!right).explorer.tabs[0].request;
        draw(&mut d, press_release(Key::F5, Modifiers::NONE));
        assert!(d.pane(right).explorer.tabs[0].loading);
        assert!(d.pane(!right).explorer.tabs[0].request == previous);
        wait_for_folder(d.active());
        let other = d.bounds.unwrap()[usize::from(!right)];
        right_click(&mut d, other.right_center() - egui::vec2(48., 0.));
        assert_ne!(d.right_active, right);
    }
    Ok(())
}

#[test]
fn narrow_split_keeps_filter_and_more_separate_in_both_panes() {
    let mut d = split_desktop();
    let ctx = d.left.workers.ctx();
    ctx.enable_accesskit();
    for (scale, ratio) in [(1., 0.1), (1.25, 0.9), (1.5, 0.1), (2., 0.9)] {
        d.ratio = ratio;
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(770., 440.),
                    )),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&input.viewport_id)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let mut frame = ctx.run_ui(input, |ui| d.draw_content(ui));
                frame.textures_delta.clear();
                let tree = frame.platform_output.accesskit_update.unwrap();
                let mut filters = Vec::new();
                let mut more = Vec::new();
                for (_, node) in &tree.nodes {
                    if node.author_id() == Some("FileListFilter") {
                        filters.push(node.bounds().unwrap());
                    }
                    if node.label() == Some(crate::language::tr("その他の操作")) {
                        more.push(node.bounds().unwrap());
                    }
                }
                assert_eq!(filters.len(), 2);
                assert_eq!(more.len(), 2);
                filters.sort_by(|a, b| a.x0.total_cmp(&b.x0));
                more.sort_by(|a, b| a.x0.total_cmp(&b.x0));
                for i in 0..2 {
                    assert!(filters[i].x0 < filters[i].x1 && filters[i].x1 < more[i].x0);
                    assert!(more[i].x0 < more[i].x1);
                }
                assert!(more[0].x1 < filters[1].x0);
                assert_eq!(d.ratio, ratio);
            });
        }
    }
}

#[test]
fn menu_moves_locked_tabs_only_between_open_panes() {
    use crate::app::TabUnit;
    for split in [false, true] {
        for locked in [false, true] {
            let mut d = split_desktop();
            if !split {
                d.action(false, PaneAction::Toggle);
            }
            let tab = &mut d.left.explorer.tabs[0];
            tab.locked = locked;
            let id = tab.id;
            let permitted = split || !locked;
            assert_eq!(d.left.explorer.can_send_to_pane(0, split), permitted);
            d.action(false, PaneAction::Move(TabUnit::Single(id)));
            assert_eq!(d.split, permitted);
            if permitted {
                assert!(d.left.explorer.tabs[0].history.is_home());
                assert!(d.right_active);
                let target = &d.right.as_ref().unwrap().explorer;
                assert_eq!(target.tabs[target.active].locked, locked);
                assert_eq!(target.tabs.len(), 2);
            } else {
                assert!(d.left.explorer.tabs[0].locked);
                assert_eq!(d.right.as_ref().unwrap().explorer.tabs.len(), 1);
            }
        }
    }
}

#[test]
fn startup_right_list_is_received_before_drawing_even_when_right_is_active() -> io::Result<()> {
    let profile = tempfile::tempdir()?;
    let folder = profile.path().join("右の初期表示");
    fs::create_dir(&folder)?;
    fs::write(folder.join("右だけ.txt"), b"right")?;
    for active in [false, true] {
        let mut d = Desktop::new(Explorer::create(None), Workers::prepare(), None, None);
        let saved = session::Session::parse(&format!(
            "0 false true\n-\n0\tfalse\t13\t\t\nS\ttrue\t{active}\t500\n0 false true\n-\n0\tfalse\t13\t{}\t\n",
            folder.display()
        ))?;
        let right = crate::app::Prefetch::start(
            &saved.split.as_ref().unwrap().right,
            d.left.workers.for_pane(),
            false,
        );
        assert!(right.is_some());
        d.left.explorer.restore_with_prefetch(saved, None, right);
        d.restore_split();
        assert!(d.split);
        assert_eq!(d.right_active, active);
        let right = d.right.as_mut().unwrap();
        // draw_content やペインのフォーカス移動を待たずに結果を受け取れること。
        wait_for_folder(right);
        assert_eq!(right.explorer.tabs[0].entries[0].name, "右だけ.txt");
        assert!(d.left.explorer.tabs[0].entries.is_empty());
    }
    Ok(())
}

#[test]
fn hidden_right_pane_survives_shared_session_and_loads_only_when_split_again() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let mut d = split_desktop();
    let left = root.path().join("左の選択");
    let right = root.path().join("右の選択");
    for (pane, path) in [(&mut d.left, &left), (d.right.as_mut().unwrap(), &right)] {
        open(pane, root.path());
        fs::create_dir(path)?;
        fs::write(path.join("初期.txt"), b"first")?;
        pane.explorer
            .update(Message::OpenInTab(path.clone()), &pane.workers);
        wait_for_folder(pane);
        // 実際のロック操作で並びを確定してから保存する。未所属のロックタブは先頭に集まる。
        for index in 0..2 {
            let id = pane.explorer.tabs[index].id;
            pane.explorer
                .update(Message::ToggleTabLock(id), &pane.workers);
        }
        assert_eq!(pane.explorer.active, 1);
    }
    d.right_active = true;
    d.ratio = 0.6;
    d.action(true, PaneAction::Toggle);
    assert!(!d.split && !d.right_active);
    let local = root.path().join("session-v1.txt");
    let mut store = Shared::open(root.path().into());
    store.persist_session(&d.capture_session(None), &local)?;
    assert_eq!(store.data["IsSplitPaneEnabled"], false);
    assert_eq!(store.data["SelectedTabIndex"], 1);
    assert_eq!(store.data["SelectedRightPaneTabIndex"], 1);
    drop(d);

    let mut store = Shared::open(root.path().into());
    let saved = store.restore(&local)?.unwrap();
    assert!(store.session_warning.is_none());
    let ctx = egui::Context::default();
    view::install_fonts(&ctx);
    let mut d = Desktop::new(Explorer::create(None), Workers::new(ctx), None, None);
    d.left.explorer.restore_session(saved);
    d.restore_split();
    draw(&mut d, vec![]);
    wait_for_folder(&mut d.left);
    assert!(!d.split && !d.right_active);
    assert_eq!(d.left.explorer.active, 1);
    assert_eq!(
        d.left.explorer.tabs[1].history.current(),
        Some(left.as_path())
    );
    let hidden = &d.right.as_ref().unwrap().explorer;
    assert_eq!(hidden.active, 1);
    assert!(
        hidden
            .tabs
            .iter()
            .all(|t| !t.loading && t.entries.is_empty())
    );
    fs::write(right.join("非表示中.txt"), b"second")?;

    d.action(false, PaneAction::Toggle);
    draw(&mut d, vec![]);
    assert!(d.split && !d.right_active);
    assert_eq!(d.ratio, 0.6);
    let pane = d.right.as_mut().unwrap();
    wait_for_folder(pane);
    assert_eq!(pane.explorer.active, 1);
    assert!(pane.explorer.tabs[0].entries.is_empty());
    let tab = &pane.explorer.tabs[1];
    assert!(tab.locked);
    assert_eq!(tab.history.current(), Some(right.as_path()));
    assert_eq!(tab.entries.len(), 2);
    pane.explorer.watch_folder(4, &pane.workers);
    fs::write(right.join("再表示後.txt"), b"third")?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while pane.explorer.tabs[1].entries.len() != 3 {
        assert!(Instant::now() < deadline, "再表示した右タブの通知待ち");
        pane.explorer.watch_folder(4, &pane.workers);
        pane.process();
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

// draw は実ウィンドウと同じ RawInput のフックを通す。逆順のフォーカスは
// egui が次フレームで確定するので、どちらの方向も入力なしでもう一度描く。
fn tab_step(d: &mut Desktop, modifiers: Modifiers) -> Option<egui::Response> {
    draw(d, press_release(Key::Tab, modifiers));
    draw(d, vec![]);
    let ctx = d.left.workers.ctx();
    ctx.read_response(ctx.memory(|m| m.focused())?)
}

// egui の実際の Tab 順をたどる。右へは Tab、左へは Shift+Tab。
fn focus_list(d: &mut Desktop, right: bool) {
    let modifiers = if right {
        Modifiers::NONE
    } else {
        Modifiers::SHIFT
    };
    let bounds = d.bounds.unwrap()[usize::from(right)];
    let height = d.pane(right).explorer.tabs[0].row_height();
    for _ in 0..150 {
        if let Some(response) = tab_step(d, modifiers)
            && bounds.contains_rect(response.interact_rect)
            && response.interact_rect.width() > bounds.width() * 0.5
            && (response.interact_rect.height() - height).abs() < 1.
        {
            assert_eq!(d.right_active, right);
            return;
        }
    }
    panic!("Tab の移動先に一覧がありません right={right}");
}

#[test]
fn tab_and_shift_tab_traverse_the_split_window_in_opposite_order() {
    let mut d = split_desktop();
    draw(&mut d, vec![]);
    let bounds = d.bounds.unwrap();
    let height = d.left.explorer.tabs[0].row_height();
    let mut route = vec![];
    let mut lists = [false; 2];
    let mut sidebar = false;
    let mut title = false;
    loop {
        let target = tab_step(&mut d, Modifiers::NONE).expect("Tab の移動先がありません");
        if route.first() == Some(&target.id) {
            break;
        }
        assert!(
            route.len() < 160 && !route.contains(&target.id),
            "Tab の巡回が途中で止まりました"
        );
        route.push(target.id);
        let rect = target.interact_rect;
        if rect.is_positive() {
            title |= rect.bottom() <= bounds[0].top();
            sidebar |= rect.right() <= bounds[0].left() && rect.top() >= bounds[0].top();
            for (i, pane) in bounds.iter().enumerate() {
                if pane.contains_rect(rect)
                    && rect.width() > pane.width() * 0.5
                    && (rect.height() - height).abs() < 1.
                {
                    assert_eq!(d.right_active, i == 1);
                    lists[i] = true;
                }
            }
        }
    }
    assert!(
        title && sidebar && lists == [true, true],
        "title={title}, sidebar={sidebar}, lists={lists:?}"
    );
    // 先頭から最後に折り返して、表示中の全コントロールを一巡する。
    for expected in route.into_iter().rev() {
        let target = tab_step(&mut d, Modifiers::SHIFT).expect("Shift+Tab の移動先がありません");
        assert_eq!(target.id, expected);
    }
}

#[test]
fn tab_leaves_inline_edit_without_renaming_or_resetting_the_filter() {
    for (right, modifiers) in [(false, Modifiers::NONE), (true, Modifiers::SHIFT)] {
        let mut d = split_desktop();
        d.right_active = right;
        draw(&mut d, vec![]);
        draw(&mut d, press_release(Key::Home, Modifiers::NONE));
        draw(&mut d, press_release(Key::F2, Modifiers::NONE));
        draw(&mut d, vec![]);
        draw(&mut d, vec![Event::Text("未確定".into())]);
        let rename = d.active().explorer.edit.as_ref().unwrap();
        assert_eq!(rename.text, "未確定.txt");
        let old_id = rename.id;
        tab_step(&mut d, modifiers);
        let app = &d.pane(right).explorer;
        assert!(!app.busy && app.edit.is_none());
        assert_eq!(app.tabs[0].entries[0].name, "0.txt");

        focus_list(&mut d, !right);
        draw(&mut d, press_release(Key::L, Modifiers::CTRL));
        draw(&mut d, vec![]);
        assert!(matches!(
            d.active().explorer.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Address)
        ));
        tab_step(&mut d, modifiers);
        assert!(d.pane(!right).explorer.edit.is_none());
        assert!(!d.pane(!right).explorer.tabs[0].loading);

        focus_list(&mut d, right);
        draw(&mut d, press_release(Key::F, Modifiers::CTRL));
        draw(&mut d, vec![]);
        draw(&mut d, vec![Event::Text("txt".into())]);
        let pane = d.active();
        // 同じペインの旧リネーム欄からの通知では、新しい入力欄を閉じない。
        pane.explorer
            .update(Message::LeaveEditor(old_id), &pane.workers);
        assert!(pane.explorer.edit.is_some());
        assert_eq!(pane.explorer.tabs[0].filter, "txt");
        tab_step(&mut d, modifiers);
        assert!(d.pane(right).explorer.edit.is_none());
        assert_eq!(d.pane(right).explorer.tabs[0].filter, "txt");
        focus_list(&mut d, !right);
    }
}

#[test]
fn tab_completion_and_ime_do_not_retarget_the_other_pane() {
    let mut d = split_desktop();
    let ctx = d.left.workers.ctx();
    let pane = d.active();
    pane.explorer.update(Message::Command, &pane.workers);
    pane.explorer
        .update(Message::EditText("/sort ".into()), &pane.workers);
    draw(&mut d, vec![]);
    let expected = d.active().explorer.completion.choices[0].text.clone();
    let command = ctx.memory(|m| m.focused()).unwrap();
    tab_step(&mut d, Modifiers::NONE);
    assert_eq!(d.active().explorer.edit.as_ref().unwrap().text, expected);
    assert_eq!(ctx.memory(|m| m.focused()), Some(command));
    let pane = d.active();
    pane.explorer
        .update(Message::EditText("/sort ".into()), &pane.workers);
    assert!(!pane.explorer.completion.choices.is_empty());
    tab_step(&mut d, Modifiers::SHIFT);
    assert!(d.left.explorer.edit.is_none());

    focus_list(&mut d, true);
    draw(&mut d, press_release(Key::F, Modifiers::CTRL));
    draw(&mut d, vec![]);
    let field = ctx.memory(|m| m.focused()).unwrap();
    let mut preedit = vec![Event::Ime(egui::ImeEvent::Preedit {
        text: "へんかん".into(),
        active_range_chars: None,
    })];
    preedit.extend(press_release(Key::Tab, Modifiers::NONE));
    draw(&mut d, preedit);
    tab_step(&mut d, Modifiers::SHIFT);
    assert!(d.right_active);
    assert!(matches!(
        d.active().explorer.edit.as_ref().map(|e| &e.kind),
        Some(EditKind::Filter)
    ));
    assert_eq!(ctx.memory(|m| m.focused()), Some(field));
}

#[test]
fn modal_ime_keeps_tab_enter_and_escape_in_the_editor_until_composition_ends() {
    use egui::ImeEvent;

    for right in [false, true] {
        let mut d = split_desktop();
        d.right_active = right;
        draw(&mut d, vec![]);
        let ctx = d.left.workers.ctx();
        let owner = d.pane(!right);
        if right {
            owner.explorer.group_editor = Some(view::groups::Editor::create(0));
        } else {
            owner
                .explorer
                .update(Message::Favorites(Some("テスト".into())), &owner.workers);
        }
        draw(&mut d, vec![]);
        draw(&mut d, vec![]);
        let editor = ctx.memory(|m| m.focused()).expect("名前の入力欄");
        let layer = ctx.memory(|m| m.top_modal_layer()).unwrap();
        assert_eq!(ctx.read_response(editor).unwrap().layer_id, layer);

        // 入力欄とフォーカスを保ったまま、候補移動・取り消し・確定を行う。
        // 変換文字の到着フレームだけを見ていると、次の Shift+Tab が欄外に抜ける。
        for (key, value) in [(Key::Escape, ""), (Key::Enter, "候補📁")] {
            let mut events = vec![Event::Ime(ImeEvent::Preedit {
                text: "こうほ".into(),
                active_range_chars: None,
            })];
            events.extend(press_release(Key::Tab, Modifiers::NONE));
            draw(&mut d, events);
            assert_eq!(ctx.memory(|m| m.focused()), Some(editor));
            assert_eq!(tab_step(&mut d, Modifiers::SHIFT).unwrap().id, editor);
            let mut events = press_release(key, Modifiers::NONE);
            events.push(Event::Ime(ImeEvent::Commit(value.into())));
            draw(&mut d, events);
            draw(&mut d, vec![]);
            assert_eq!(d.modal_owner(), Some(!right));
            assert_eq!(ctx.memory(|m| m.focused()), Some(editor));
            assert_eq!(d.right_active, right);
        }
        let next = tab_step(&mut d, Modifiers::NONE).unwrap();
        assert_ne!(next.id, editor);
        assert_eq!(next.layer_id, layer);
        assert_eq!(tab_step(&mut d, Modifiers::SHIFT).unwrap().id, editor);
        draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
        assert_eq!(d.modal_owner(), None);
        assert_eq!(d.right_active, right);
    }
}

#[test]
fn tab_focus_in_inactive_pane_dialog_returns_keys_to_the_original_pane() {
    for right in [false, true] {
        let mut d = split_desktop();
        d.right_active = right;
        draw(&mut d, vec![]);
        // 操作先とダイアログの所有者が異なる場合も、名前欄の Tab は背後へ渡さない。
        let owner = d.pane(!right);
        owner
            .explorer
            .update(Message::Favorites(Some("テスト".into())), &owner.workers);
        draw(&mut d, vec![]);
        draw(&mut d, vec![]);
        let ctx = d.left.workers.ctx();
        let layer = ctx.memory(|m| m.top_modal_layer()).unwrap();
        let editor = ctx.memory(|m| m.focused()).unwrap();
        assert_eq!(ctx.read_response(editor).unwrap().layer_id, layer);
        let next = tab_step(&mut d, Modifiers::NONE).unwrap();
        assert_eq!(next.layer_id, layer);
        assert_ne!(next.id, editor);
        assert_eq!(tab_step(&mut d, Modifiers::SHIFT).unwrap().id, editor);
        draw(&mut d, press_release(Key::F, Modifiers::CTRL));
        assert_eq!(d.modal_owner(), Some(!right));
        assert!(
            d.left.explorer.edit.is_none() && d.right.as_ref().unwrap().explorer.edit.is_none()
        );
        draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
        draw(&mut d, vec![]);
        assert_eq!(d.modal_owner(), None);
        assert_eq!(d.right_active, right);
        draw(&mut d, press_release(Key::F, Modifiers::CTRL));
        assert!(matches!(
            d.active().explorer.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Filter)
        ));
        assert!(d.pane(!right).explorer.edit.is_none());
    }
}

#[test]
fn tab_focus_returns_to_the_settings_control_after_nested_escape() {
    for right in [false, true] {
        let mut d = split_desktop();
        d.right_active = right;
        let ctx = d.left.workers.ctx();
        let language = crate::language::Language::parse("fr-FR");
        let pane = d.active();
        pane.explorer.display_language = language;
        pane.explorer.preferences.language = language;
        pane.explorer.update(Message::Settings, &pane.workers);
        draw(&mut d, vec![]);
        draw(&mut d, vec![]);
        let settings = ctx.memory(|m| m.top_modal_layer()).unwrap();
        // 言語コンボと「既定値に戻す」のどちらからも言語の保存が始まる。
        let origin = (0..64)
            .find_map(|_| {
                let target = tab_step(&mut d, Modifiers::NONE)?;
                assert_eq!(target.layer_id, settings);
                let width = if right { 125. } else { 220. };
                ((target.rect.width() - width).abs() < 1.).then_some(target.id)
            })
            .expect("設定に操作元がありません");
        let next = tab_step(&mut d, Modifiers::NONE).unwrap().id;
        assert_eq!(tab_step(&mut d, Modifiers::SHIFT).unwrap().id, origin);
        draw(&mut d, press_release(Key::Enter, Modifiers::NONE));
        if !right {
            draw(&mut d, vec![]);
            assert!(egui::ComboBox::is_open(&ctx, origin));
            draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
            draw(&mut d, vec![]);
            assert!(!egui::ComboBox::is_open(&ctx, origin));
            assert_eq!(ctx.memory(|m| m.focused()), Some(origin));
            draw(&mut d, press_release(Key::Enter, Modifiers::NONE));
            draw(&mut d, vec![]);
            draw(&mut d, press_release(Key::ArrowDown, Modifiers::NONE));
            draw(&mut d, vec![]);
            draw(&mut d, press_release(Key::Enter, Modifiers::NONE));
            assert!(!egui::ComboBox::is_open(&ctx, origin));
            d.active()
                .explorer
                .options
                .as_mut()
                .unwrap()
                .language_saved_for_test();
        }
        // 左は再起動確認、右は保存スレッドを持たないため保存エラー。
        draw(&mut d, vec![]);
        draw(&mut d, vec![]);
        let child = ctx.memory(|m| m.top_modal_layer()).unwrap();
        assert_ne!(child, settings);
        assert_eq!(d.active().explorer.preferences.language == language, right);
        for direction in [Modifiers::NONE, Modifiers::SHIFT] {
            for _ in 0..4 {
                let target = tab_step(&mut d, direction).expect("子画面のフォーカス");
                assert_eq!(target.layer_id, child);
                assert_eq!(d.right_active, right);
            }
        }
        draw(&mut d, press_release(Key::F, Modifiers::CTRL));
        assert!(d.active().explorer.edit.is_none());
        draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
        draw(&mut d, vec![]);
        draw(&mut d, vec![]);
        assert_eq!(ctx.memory(|m| m.top_modal_layer()), Some(settings));
        assert_eq!(ctx.memory(|m| m.focused()), Some(origin));
        assert_eq!(tab_step(&mut d, Modifiers::NONE).unwrap().id, next);
        draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
        draw(&mut d, vec![]);
        assert_eq!(d.modal_owner(), None);
        assert_eq!(d.right_active, right);
        draw(&mut d, press_release(Key::F, Modifiers::CTRL));
        assert!(matches!(
            d.active().explorer.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Filter)
        ));
        assert!(d.pane(!right).explorer.edit.is_none());
    }
}

#[test]
fn tab_focus_cycles_inside_inactive_pane_modals_and_returns_after_escape() {
    use crate::archive::{Mode, Options};

    fn check(name: &str, open: impl Fn(&mut Explorer, &Workers)) {
        for right in [false, true] {
            let mut d = split_desktop();
            d.right_active = right;
            draw(&mut d, vec![]);
            // 別ペインで操作している間に、処理元のペインから確認を求められた場面。
            let owner = d.pane(!right);
            open(&mut owner.explorer, &owner.workers);
            draw(&mut d, vec![]);
            draw(&mut d, vec![]);
            let ctx = d.left.workers.ctx();
            let layer = ctx.memory(|m| m.top_modal_layer()).expect(name);
            let mut route = vec![];
            loop {
                let target = tab_step(&mut d, Modifiers::NONE).expect(name);
                assert_eq!(target.layer_id, layer, "{name}");
                assert_eq!(d.right_active, right, "{name}");
                if route.first() == Some(&target.id) {
                    break;
                }
                assert!(route.len() < 64 && !route.contains(&target.id), "{name}");
                route.push(target.id);
            }
            assert!(route.len() >= 2, "{name}");
            for expected in route.into_iter().rev() {
                let target = tab_step(&mut d, Modifiers::SHIFT).expect(name);
                assert_eq!((target.layer_id, target.id), (layer, expected), "{name}");
                assert_eq!(d.right_active, right, "{name}");
            }
            draw(&mut d, press_release(Key::F, Modifiers::CTRL));
            assert_eq!(d.modal_owner(), Some(!right), "{name}");
            assert!(
                d.left.explorer.edit.is_none() && d.right.as_ref().unwrap().explorer.edit.is_none(),
                "{name}"
            );
            draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
            draw(&mut d, vec![]);
            assert_eq!(d.modal_owner(), None, "{name}");
            assert_eq!(d.right_active, right, "{name}");
            draw(&mut d, press_release(Key::F, Modifiers::CTRL));
            assert!(
                matches!(
                    d.pane(right).explorer.edit.as_ref().map(|e| &e.kind),
                    Some(EditKind::Filter)
                ),
                "{name}"
            );
            assert!(d.pane(!right).explorer.edit.is_none(), "{name}");
        }
    }

    // 架空の項目で確認画面だけを開く。ファイル操作やタグ保存は行わない。
    check("同名ファイルの確認", open_review);
    check("お気に入りの検索", |app, ctx| {
        app.update(Message::Favorites(None), ctx)
    });
    check("タグ", |app, ctx| {
        app.update(Message::ShowTags(None), ctx)
    });
    check("タブグループ", |app, _| {
        app.group_editor = Some(view::groups::Editor::create(0));
    });
    check("仕分け", |app, _| {
        // 候補がない場合のフォーカス先はキャンセルだけ。実在確認のないテスト用候補を用意する。
        app.library = Arc::new(crate::library::Library {
            favorites: vec![crate::library::Favorite::new(Path::new(r"C:\仕分け候補"))],
            ..Default::default()
        });
        app.sort_dialog = Some(view::sort_file::Dialog::new(
            app.tabs[0].path(0).unwrap(),
            app,
        ));
    });
    for mode in [Mode::Zip(6), Mode::Seven(5), Mode::Extract] {
        check(mode.title(), |app, _| {
            app.archive_options = Some(Options::new(mode, true));
        });
    }
    check("ごみ箱から復元", |app, _| {
        app.tabs[0].bin = Some(Box::new(view::recycle::Dialog::restore_prompt_for_test()));
    });
}

fn check_delete_dialog(d: &mut Desktop, right: bool, name: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let pane = d.active();
        let Some(EditKind::Recycle(prompt)) = pane.explorer.edit.as_ref().map(|e| &e.kind) else {
            panic!("ごみ箱の確認がありません");
        };
        if prompt.ready() {
            assert!(prompt.question().contains(name), "{}", prompt.question());
            break;
        }
        assert!(Instant::now() < deadline);
        pane.process();
        std::thread::yield_now();
    }
    draw(d, vec![]);
    draw(d, vec![]);
    let ctx = d.left.workers.ctx();
    let layer = ctx.memory(|m| m.top_modal_layer()).unwrap();
    let requests = [
        d.left.explorer.tabs[0].request,
        d.right.as_ref().unwrap().explorer.tabs[0].request,
    ];
    // どちらの方向でも確認とキャンセルの両方を通り、背後の部品へ移らない。
    // Enter や Space は送らず、最後に必ず Esc で閉じる。
    for direction in [Modifiers::NONE, Modifiers::SHIFT] {
        let mut buttons = std::collections::HashSet::new();
        for _ in 0..8 {
            let target = tab_step(d, direction).expect("確認画面内にフォーカスがありません");
            assert_eq!(target.layer_id, layer);
            assert_eq!(d.right_active, right);
            if (target.rect.height() - 34.).abs() < 1. {
                buttons.insert(target.id);
            }
        }
        assert_eq!(buttons.len(), 2);
    }
    for key in [Key::F5, Key::Delete] {
        draw(d, press_release(key, Modifiers::NONE));
        assert_eq!(d.modal_owner(), Some(right));
        assert!(d.left.explorer.tabs[0].request == requests[0]);
        assert!(d.right.as_ref().unwrap().explorer.tabs[0].request == requests[1]);
    }
}

#[test]
fn tab_focus_routes_refresh_and_delete_confirmation_to_the_list_that_gained_focus() -> io::Result<()>
{
    let temp = tempfile::tempdir()?;
    let mut d = split_desktop();
    for (pane, label) in [(&mut d.left, "左"), (d.right.as_mut().unwrap(), "右")] {
        let path = temp.path().join(label);
        fs::create_dir(&path)?;
        fs::write(path.join(format!("{label}の選択.txt")), b"keep")?;
        open(pane, &path);
        pane.explorer
            .update(Message::Keyboard(keyboard::Key::SelectAll), &pane.workers);
    }
    draw(&mut d, vec![]);
    for right in [true, false] {
        focus_list(&mut d, right);
        let before = d.pane(!right).explorer.tabs[0].request;
        draw(&mut d, press_release(Key::F5, Modifiers::NONE));
        assert!(d.pane(right).explorer.tabs[0].loading);
        assert!(d.pane(!right).explorer.tabs[0].request == before);
        wait_for_folder(d.active());
        draw(&mut d, vec![]);
        draw(&mut d, press_release(Key::Delete, Modifiers::NONE));
        assert!(matches!(
            d.pane(right).explorer.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Recycle(_))
        ));
        assert!(d.pane(!right).explorer.edit.is_none());
        check_delete_dialog(
            &mut d,
            right,
            if right {
                "右の選択.txt"
            } else {
                "左の選択.txt"
            },
        );
        draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
        assert!(d.pane(right).explorer.edit.is_none());
        draw(&mut d, vec![]);
        draw(&mut d, press_release(Key::F, Modifiers::CTRL));
        assert!(matches!(
            d.pane(right).explorer.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Filter)
        ));
        assert!(d.pane(!right).explorer.edit.is_none());
        draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
        assert!(d.modal_owner().is_none() && d.active().explorer.edit.is_none());
        // 移動先が確定していないフレームでは、旧ペインにも新ペインにも削除を送らない。
        focus_list(&mut d, right);
        let mut keys = press_release(Key::Tab, Modifiers::NONE);
        keys.extend(press_release(Key::Delete, Modifiers::NONE));
        draw(&mut d, keys);
        assert!(d.modal_owner().is_none());
    }
    for label in ["左", "右"] {
        assert_eq!(
            fs::read(temp.path().join(label).join(format!("{label}の選択.txt")))?,
            b"keep"
        );
    }
    Ok(())
}

// キーによるメッセージを OS クリップボードの読み書き前に受け取る。
fn clipboard_command(d: &mut Desktop, key: Key) {
    let ctx = d.left.workers.ctx();
    let mut input = egui::RawInput {
        events: press_release(key, Modifiers::CTRL),
        ..Default::default()
    };
    d.raw_input_hook(&ctx, &mut input);
    let pane = d.active();
    let mut messages = Vec::new();
    ctx.run_ui(input, |ui| {
        messages = pane.view.draw(ui, &mut pane.explorer)
    })
    .textures_delta
    .clear();
    let commands: Vec<_> = messages
        .iter()
        .filter_map(|m| match m {
            Message::Keyboard(command) => Some(*command),
            _ => None,
        })
        .collect();
    assert!(matches!(
        (key, commands.as_slice()),
        (Key::C, [keyboard::Key::Copy])
            | (Key::X, [keyboard::Key::Cut])
            | (Key::V, [keyboard::Key::Paste])
    ));
}

#[test]
fn both_panes_reselect_transferred_files_and_refresh_move_source_without_using_clipboard()
-> io::Result<()> {
    use file_drop::{Effect, Items, Transfer};
    for source_right in [false, true] {
        for moving in [false, true] {
            let root = tempfile::tempdir()?;
            let src = root.path().join("操作元");
            let dst = root.path().join("送り先");
            let name = "対象.txt";
            fs::create_dir(&src)?;
            fs::create_dir(&dst)?;
            fs::write(src.join(name), b"transfer")?;
            fs::write(dst.join("元からある.txt"), b"keep")?;
            let mut d = split_desktop();
            open(d.pane(source_right), &src);
            open(d.pane(!source_right), &dst);
            for right in [false, true] {
                let pane = d.pane(right);
                pane.explorer
                    .update(Message::Keyboard(keyboard::Key::SelectAll), &pane.workers);
            }
            d.right_active = source_right;
            draw(&mut d, vec![]);
            clipboard_command(&mut d, if moving { Key::X } else { Key::C });
            let tab = &d.active().explorer.tabs[0];
            let selection = tab.selected_paths(tab.history.current().unwrap().to_owned());
            d.right_active = !source_right;
            clipboard_command(&mut d, Key::V);
            let pane = d.active();
            let destination = pane.explorer.tabs[0].history.current().unwrap().to_owned();
            pane.explorer.update(
                Message::DropFiles(Transfer {
                    tab_probe: None,
                    items: Items::Selection(selection),
                    destination,
                    effect: if moving { Effect::Move } else { Effect::Copy },
                }),
                &pane.workers,
            );
            let right = d.right.as_mut().unwrap();
            let (from, to) = if source_right {
                (right, &mut d.left)
            } else {
                (&mut d.left, right)
            };
            let limit = Instant::now() + Duration::from_secs(10);
            while to.explorer.busy
                || to.explorer.tabs[0].loading
                || (moving && !from.explorer.tabs[0].entries.is_empty())
            {
                assert!(Instant::now() < limit, "{}", to.explorer.note);
                to.process_with_peer(Some(&mut *from));
                from.explorer.watch_folder(2, &from.workers);
                from.process();
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(to.explorer.tabs[0].single_path(), Some(dst.join(name)));
            assert_eq!(fs::read(dst.join(name))?, b"transfer");
            assert_eq!(fs::read(dst.join("元からある.txt"))?, b"keep");
            assert_eq!(src.join(name).try_exists()?, !moving);
            assert_eq!(
                from.explorer.tabs[0].single_path(),
                (!moving).then(|| src.join(name))
            );
        }
    }
    Ok(())
}
