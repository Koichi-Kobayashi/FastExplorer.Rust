//! フォルダー移動直後の Ctrl+V。待機中に別の操作があれば、転送開始前に取り消す。
use super::{Command, Explorer, Paste, shortcut};
use crate::{
    gui::model::{PendingPaste, Tab},
    language::tr,
};
use gpui::{Context, DispatchPhase, KeyDownEvent, Window, prelude::*};
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

pub(super) fn clipboard_sequence() -> u32 {
    // クリップボードを開いたり、遅延レンダリングを要求したりせず更新番号だけを得る。
    unsafe { GetClipboardSequenceNumber() }
}

pub(super) fn check_sequence(expected: u32, actual: u32) -> Result<(), String> {
    if expected == 0 || actual != expected {
        Err(tr("クリップボードが変更されたため、貼り付けを中止しました").into())
    } else {
        Ok(())
    }
}

#[derive(Default, Clone)]
pub(in crate::gui) struct Wait(Rc<Cell<Option<PendingPaste>>>);

impl Wait {
    pub(super) fn arm(&self, tab: &Tab) {
        self.0.set(PendingPaste::capture(tab, clipboard_sequence()));
    }

    pub(in crate::gui) fn clear(&self) {
        self.0.set(None);
    }

    fn take_for(&self, id: u64) -> Option<PendingPaste> {
        let pending = self.0.take()?;
        if pending.tab_id() == id {
            Some(pending)
        } else {
            // 裏のタブが先に読み終わっても、表示中のタブの待機には触れない。
            self.0.set(Some(pending));
            None
        }
    }

    pub(in crate::gui) fn discard(&self, id: u64) {
        self.take_for(id);
    }

    pub(in crate::gui) fn key_down(&self, event: &KeyDownEvent) {
        let key = &event.keystroke;
        let m = key.modifiers;
        if !event.is_held || shortcut(&key.key, m.control, m.alt, m.shift) != Some(Command::Paste) {
            self.clear();
        }
    }

    // 分割ペインの反対側や子コントロールがイベントを処理する前に検出する。
    // キーを放しただけなら有効。ここでは既に開始した転送は止めない。
    pub(in crate::gui) fn watch_input(&self) -> gpui::Canvas<()> {
        let wait = self.clone();
        gpui::canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let click = wait.clone();
                window.on_mouse_event(move |_: &gpui::MouseDownEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        click.clear();
                    }
                });
                window.on_mouse_event(move |_: &gpui::ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        wait.clear();
                    }
                });
            },
        )
        .absolute()
    }
}

impl Explorer {
    pub(super) fn resume_paste(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab().id != id || self.tab().loading {
            return;
        }
        if let Some(pending) = self.ops.paste_wait.take_for(id)
            && let Some(expected) = pending.ready(self.tab())
            && window.is_window_active()
            && self.focus.is_focused(window)
            && !self.dialog_open()
            && self.can_operate(Command::Paste)
        {
            self.paste(self.tab().path().to_owned(), Some(expected), cx);
        }
    }

    pub(super) fn paste(&mut self, folder: PathBuf, expected: Option<u32>, cx: &mut Context<Self>) {
        self.run_transfer(
            Arc::default(),
            move |progress| {
                if let Some(sequence) = expected {
                    check_sequence(sequence, clipboard_sequence())?;
                }
                Paste::read(folder, progress, expected)
            },
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::model::Action;

    #[test]
    fn only_a_known_unchanged_clipboard_can_resume() {
        assert!(check_sequence(31, 31).is_ok());
        for (saved, current) in [(0, 0), (31, 32), (31, 0)] {
            assert_eq!(
                check_sequence(saved, current).unwrap_err(),
                tr("クリップボードが変更されたため、貼り付けを中止しました")
            );
        }
    }

    #[test]
    fn background_loads_preserve_the_request_and_active_input_discards_it() {
        let wait = Wait::default();
        let mut tab = Tab::new(1, PathBuf::from(r"C:\資料"));
        let _job = tab.request(Action::Refresh).unwrap();
        let arm = || wait.0.set(PendingPaste::capture(&tab, 12));
        let press = |key, is_held| KeyDownEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
            is_held,
            prefer_character_input: false,
        };
        arm();
        wait.key_down(&press("ctrl-v", true));
        wait.discard(2);
        assert!(wait.take_for(1).is_some());
        assert!(wait.take_for(1).is_none());
        for key in ["escape", "ctrl-tab", "a", "ctrl-v"] {
            arm();
            wait.key_down(&press(key, false));
            assert!(wait.take_for(1).is_none());
        }
        arm();
        wait.clone().clear();
        assert!(wait.take_for(1).is_none());
        arm();
        wait.discard(1);
        assert!(wait.take_for(1).is_none());
    }
}
