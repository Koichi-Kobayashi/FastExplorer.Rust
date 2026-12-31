//! 実ウィンドウと同じ raw_input_hook からコマンド欄へキーを送る。
use super::*;
use crate::app::EditKind;
use egui::{ImeEvent, Key, Modifiers};

fn open(desktop: &mut Desktop, text: &str) {
    let pane = desktop.active();
    pane.explorer.update(Message::Command, &pane.workers);
    pane.explorer
        .update(Message::EditText(text.into()), &pane.workers);
    draw(desktop, vec![]);
}

fn command(pane: &Pane) -> Option<&str> {
    pane.explorer
        .edit
        .as_ref()
        .filter(|edit| matches!(edit.kind, EditKind::Command))
        .map(|edit| edit.text.as_str())
}

#[test]
fn command_target_moves_draft_and_focus_in_both_editor_positions() {
    for show in [true, false] {
        let mut desktop = split_desktop();
        desktop.left.explorer.preferences.show_command = show;
        desktop
            .right
            .as_mut()
            .unwrap()
            .explorer
            .preferences
            .show_command = show;
        open(&mut desktop, "/filter 見積😀");
        draw(
            &mut desktop,
            vec![
                press(Key::R, Modifiers::CTRL),
                press(Key::Enter, Modifiers::NONE),
            ],
        );
        assert!(desktop.right_active);
        assert_eq!(command(&desktop.left), None);
        assert_eq!(command(desktop.active()), Some("/filter 見積😀"));
        assert!(desktop.active().explorer.tabs[0].filter.is_empty());
        draw(&mut desktop, vec![Event::Text("書".into())]);
        draw(&mut desktop, vec![press(Key::L, Modifiers::CTRL)]);
        assert!(!desktop.right_active);
        assert_eq!(command(desktop.right.as_ref().unwrap()), None);
        assert_eq!(command(&desktop.left), Some("/filter 見積😀書"));
        assert!(desktop.left.explorer.tabs[0].filter.is_empty());
    }
}

#[test]
fn explicit_pane_option_still_overrides_command_target_on_submit() {
    let mut desktop = split_desktop();
    open(&mut desktop, "/L filter report");
    draw(&mut desktop, vec![press(Key::R, Modifiers::CTRL)]);
    draw(&mut desktop, vec![press(Key::Enter, Modifiers::NONE)]);
    assert!(matches!(desktop.active().explorer.pane_action.as_ref(),
        Some(PaneAction::Command { right: false, input }) if input == "filter report"
    ));
}

#[test]
fn command_f1_opens_help_without_executing_draft_or_consuming_an_address() {
    let mut desktop = split_desktop();
    desktop.split = false;
    open(&mut desktop, "/newtab");
    draw(&mut desktop, vec![press(Key::R, Modifiers::CTRL)]);
    assert!(!desktop.right_active);
    assert_eq!(command(desktop.active()), Some("/newtab"));
    draw(&mut desktop, vec![press(Key::F1, Modifiers::NONE)]);
    assert!(desktop.left.explorer.options.is_some());
    assert_eq!(desktop.left.explorer.tabs.len(), 1);
    assert!(desktop.left.explorer.edit.is_none());

    let mut desktop = split_desktop();
    desktop
        .left
        .explorer
        .update(Message::EditAddress, &desktop.left.workers);
    draw(&mut desktop, vec![]);
    draw(
        &mut desktop,
        vec![
            press(Key::R, Modifiers::CTRL),
            press(Key::F1, Modifiers::NONE),
        ],
    );
    assert!(!desktop.right_active && desktop.left.explorer.options.is_none());
    assert!(matches!(
        desktop.left.explorer.edit.as_ref().map(|e| &e.kind),
        Some(EditKind::Address)
    ));
}

#[test]
fn command_keys_do_not_interrupt_ime_or_discard_busy_drafts() {
    let mut desktop = split_desktop();
    open(&mut desktop, "/filter ");
    desktop.left.explorer.busy = true;
    draw(&mut desktop, vec![press(Key::F1, Modifiers::NONE)]);
    assert_eq!(command(&desktop.left), Some("/filter "));
    desktop.left.explorer.busy = false;
    draw(
        &mut desktop,
        vec![
            Event::Ime(ImeEvent::Preedit {
                text: "へんかん".into(),
                active_range_chars: None,
            }),
            press(Key::R, Modifiers::CTRL),
        ],
    );
    draw(&mut desktop, vec![press(Key::F1, Modifiers::NONE)]);
    draw(&mut desktop, vec![press(Key::R, Modifiers::CTRL)]);
    assert!(!desktop.right_active);
    assert!(desktop.left.explorer.options.is_none());
    assert!(command(&desktop.left).is_some());
}
