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

// egui の実際の Tab 順をたどる。右へは Tab、左へは Shift+Tab。
fn focus_list(d: &mut Desktop, right: bool) {
    let ctx = d.left.workers.ctx();
    let modifiers = if right {
        Modifiers::NONE
    } else {
        Modifiers::SHIFT
    };
    let bounds = d.bounds.unwrap()[usize::from(right)];
    let height = d.pane(right).explorer.tabs[0].row_height();
    for _ in 0..150 {
        draw(d, press_release(Key::Tab, modifiers));
        draw(d, vec![]);
        if let Some(id) = ctx.memory(|m| m.focused())
            && let Some(response) = ctx.read_response(id)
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
fn tab_focus_routes_refresh_and_delete_confirmation_to_the_list_that_gained_focus() -> io::Result<()>
{
    let temp = tempfile::tempdir()?;
    let mut d = split_desktop();
    for (pane, label) in [(&mut d.left, "左"), (d.right.as_mut().unwrap(), "右")] {
        let path = temp.path().join(label);
        fs::create_dir(&path)?;
        fs::write(path.join("選択.txt"), b"keep")?;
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
        draw(&mut d, press_release(Key::Escape, Modifiers::NONE));
        assert!(d.pane(right).explorer.edit.is_none());
    }
    for label in ["左", "右"] {
        assert_eq!(fs::read(temp.path().join(label).join("選択.txt"))?, b"keep");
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
