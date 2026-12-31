//! コマンド入力中のキーだけを、一覧のショートカットや TextEdit より先に扱う。
use super::*;
use crate::app::EditKind;
use egui::{Event, Key};

impl Desktop {
    pub(super) fn command_keys(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        let active = self.active();
        if !matches!(
            active.explorer.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Command)
        ) || active.view.composing
            || !input.focused
            || egui::Popup::is_any_open(ctx)
            || input.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Ime(_)
                        | Event::WindowFocused(false)
                        | Event::PointerButton { pressed: true, .. }
                        | Event::Key {
                            key: Key::Escape,
                            pressed: true,
                            ..
                        }
                )
            })
        {
            return;
        }
        let split = self.split && self.right.is_some();
        let mut requested = None;
        input.events.retain(|event| {
            let Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let handled = match key {
                Key::F1 => modifiers.is_none(),
                Key::L | Key::R => split && modifiers.ctrl && !modifiers.alt && !modifiers.shift,
                _ => false,
            };
            if handled && !repeat {
                requested.get_or_insert(*key);
            }
            !handled
        });
        let Some(key) = requested else { return };
        // 切り替えと同じフレームのEnterで、別ペインの入力や補完候補を実行しない。
        input.events.retain(|event| {
            !matches!(
                event,
                Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    ..
                }
            )
        });
        if key == Key::F1 {
            let pane = self.active();
            if !pane.explorer.busy {
                // WPF の F1 と同じく、入力中のコマンドを実行せず help に置き換える。
                pane.explorer
                    .update(Message::EditText("help".into()), &pane.workers);
                pane.explorer.update(Message::Submit, &pane.workers);
            }
            return;
        }
        let right = key == Key::R;
        if self.right_active == right || self.pane(right).explorer.edit.is_some() {
            return;
        }
        // 操作ペインとパス補完の基点を一緒に移す。明示的な /L・/R は既存の
        // パーサーが実行時に解釈するので、ここでは入力文自体を変更しない。
        let from = self.active();
        let Some(edit) = from.explorer.edit.as_mut() else {
            return;
        };
        let text = std::mem::take(&mut edit.text);
        from.explorer.update(Message::Cancel, &from.workers);
        self.right_active = right;
        let to = self.active();
        to.explorer.update(Message::Command, &to.workers);
        to.explorer.update(Message::EditText(text), &to.workers);
        ctx.request_repaint();
    }
}
