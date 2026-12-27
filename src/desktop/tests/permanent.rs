//! 左右の実際の描画・キー経路にテスト入力を渡す。操作対象はテスト専用の一時ファイルのみ。
use super::*;
use crate::app::EditKind;
use egui::{Key, Modifiers};
use std::{
    fs, io,
    time::{Duration, Instant},
};

fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            pressed,
            repeat: false,
            physical_key: None,
            modifiers,
        })
        .into()
}

fn wait(pane: &mut Pane) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while pane.explorer.busy || pane.explorer.tabs[0].loading {
        assert!(Instant::now() < deadline);
        pane.process();
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn permanent_delete_respects_focus_and_defaults_to_no_in_the_right_pane() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let mut desktop = split_desktop();
    desktop.right_active = true;
    for (pane, name) in [
        (&mut desktop.left, "左"),
        (desktop.right.as_mut().unwrap(), "右"),
    ] {
        let folder = temp.path().join(name);
        fs::create_dir(&folder)?;
        fs::write(folder.join("ファイル.txt"), b"fixture")?;
        pane.explorer
            .update(Message::Navigate(folder), &pane.workers);
        wait(pane);
    }
    draw(&mut desktop, key(Key::Delete, Modifiers::SHIFT));
    assert!(!desktop.active().explorer.busy && desktop.modal_owner().is_none());
    for pane in [&mut desktop.left, desktop.right.as_mut().unwrap()] {
        pane.explorer
            .update(Message::Keyboard(keyboard::Key::SelectAll), &pane.workers);
    }
    for edit in [
        Message::EditAddress,
        Message::Filter,
        Message::Keyboard(keyboard::Key::Rename),
    ] {
        let pane = desktop.active();
        pane.explorer.update(edit, &pane.workers);
        assert!(pane.explorer.edit.is_some());
        draw(&mut desktop, key(Key::Delete, Modifiers::SHIFT));
        assert!(desktop.modal_owner().is_none() && !desktop.active().explorer.busy);
        let pane = desktop.active();
        pane.explorer.update(Message::Cancel, &pane.workers);
    }
    draw(&mut desktop, key(Key::Delete, Modifiers::NONE));
    assert!(matches!(
        desktop.active().explorer.edit.as_ref().map(|e| &e.kind),
        Some(EditKind::Recycle(_))
    ));
    draw(&mut desktop, key(Key::Escape, Modifiers::NONE));
    let right = temp.path().join("右").join("ファイル.txt");
    for cancel in [Key::Escape, Key::Enter] {
        ask(&mut desktop);
        draw(&mut desktop, key(cancel, Modifiers::NONE));
        assert!(desktop.modal_owner().is_none() && !desktop.active().explorer.busy);
        assert!(right.try_exists()?);
    }
    let held = key(Key::Delete, Modifiers::SHIFT);
    draw(&mut desktop, vec![held[0].clone()]);
    wait(desktop.active());
    assert!(desktop.active().explorer.cancel_permanent());
    draw(&mut desktop, held);
    assert!(!desktop.active().explorer.busy);
    ask(&mut desktop);
    assert!(desktop.active().explorer.cancel_permanent());
    assert!(right.try_exists()?);
    ask(&mut desktop);
    draw(&mut desktop, key(Key::Tab, Modifiers::NONE));
    draw(&mut desktop, key(Key::Enter, Modifiers::NONE));
    wait(desktop.active());
    assert!(!right.try_exists()?);
    assert!(desktop.modal_owner().is_none());
    assert!(desktop.active().explorer.tabs[0].entries.is_empty());
    let pane = desktop.active();
    for (key, notice) in [
        (keyboard::Key::Undo, "元に戻せる操作はありません"),
        (keyboard::Key::Redo, "やり直せる操作はありません"),
    ] {
        pane.explorer.update(Message::Keyboard(key), &pane.workers);
        assert_eq!(pane.explorer.note, notice);
    }
    assert!(desktop.left.explorer.tabs[0].selection.contains(0));
    assert!(temp.path().join("左").join("ファイル.txt").try_exists()?);
    Ok(())
}

fn ask(desktop: &mut Desktop) {
    draw(desktop, key(Key::Delete, Modifiers::SHIFT));
    assert!(desktop.active().explorer.busy);
    draw(desktop, key(Key::Delete, Modifiers::SHIFT));
    wait(desktop.active());
    assert_eq!(desktop.modal_owner(), Some(true));
    let Some(EditKind::Permanent(plan)) = desktop.active().explorer.edit.as_ref().map(|e| &e.kind)
    else {
        panic!("完全削除の確認画面が必要です");
    };
    assert_eq!(plan.question().1, "「ファイル.txt」を完全に削除しますか？");
    draw(desktop, vec![]);
    draw(desktop, vec![]);
}

#[test]
fn permanent_delete_requires_only_shift_without_repeat() {
    for modifiers in [
        Modifiers::CTRL | Modifiers::SHIFT,
        Modifiers::ALT | Modifiers::SHIFT,
    ] {
        assert!(keyboard::command(&key(Key::Delete, modifiers)[0], 1, 1).is_none());
    }
    let mut events = key(Key::Delete, Modifiers::SHIFT);
    if let Event::Key { repeat, .. } = &mut events[0] {
        *repeat = true;
    }
    assert!(keyboard::command(&events[0], 1, 1).is_none());
}
