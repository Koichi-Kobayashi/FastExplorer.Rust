//! ごみ箱への移動と完全削除の確認。見出しと配置を揃え、取り消せない操作は「いいえ」を既定にする。
use super::*;

// クリックで egui のフォーカスを取得しないボタンもあるため、一覧外の押下も記録する。
#[derive(Default)]
pub(super) struct Focus {
    pub(super) body: Option<Rect>,
    owner: Option<(u64, u64)>,
    outside: bool,
}

impl Focus {
    pub(super) fn return_to_list(&mut self) {
        self.outside = false;
    }

    pub(super) fn input(
        &mut self,
        input: &egui::RawInput,
        ctx: &egui::Context,
        after_edit: bool,
    ) -> bool {
        use egui::{Event, Key};
        let mut stable = input.focused;
        let mut delete = false;
        for event in &input.events {
            match event {
                Event::PointerButton {
                    pos, pressed: true, ..
                } => {
                    self.outside = !self.body.is_some_and(|area| area.contains(*pos))
                        || egui::Popup::is_any_open(ctx);
                    stable = false;
                }
                Event::WindowFocused(false)
                | Event::Key {
                    key: Key::Tab,
                    pressed: true,
                    ..
                } => {
                    stable = false;
                }
                Event::Key {
                    key: Key::Delete,
                    pressed: true,
                    ..
                } => delete = true,
                _ => {}
            }
        }
        if !delete || !stable || egui::Popup::is_any_open(ctx) {
            return false;
        }
        let Some(body) = self.body.filter(Rect::is_positive) else {
            return false;
        };
        // 編集・確認を閉じた直後は、前フレームの入力欄のIDが残っている場合がある。
        // Tabで移動した場合は、同じペインの一覧内の部品だけを許可する。
        if !after_edit && let Some(id) = ctx.memory(|m| m.focused()) {
            return ctx.read_response(id).is_some_and(|response| {
                response.interact_rect.is_positive() && body.contains_rect(response.interact_rect)
            });
        }
        !self.outside
    }

    pub(super) fn begin_frame(&mut self, tab: &Tab) -> bool {
        // キーを取り出してから描画までに、選択タブや表示データが入れ替わることがある。
        let owner = (tab.id, tab.dataset);
        self.body = None;
        self.owner.replace(owner) == Some(owner)
    }
}

pub(super) fn heading(ui: &mut Ui, title: &str, p: Palette, icon: char, max_width: f32) {
    let width = (ui.ctx().content_rect().width() - 40.).clamp(280., max_width);
    ui.set_width(width);
    ui.spacing_mut().item_spacing = vec2(8., 12.);
    egui::Frame::NONE
        .fill(p.bar)
        .inner_margin(14.)
        .corner_radius(7)
        .show(ui, |ui| {
            ui.set_width(width - 28.);
            ui.horizontal(|ui| {
                let (_, area) = ui.allocate_space(vec2(25., 25.));
                glyph(ui, area, icon, p.accent, 20.);
                ui.heading(title);
            });
        });
}

pub(super) fn choice(ui: &mut Ui, permanent: bool, action: &str) -> Option<bool> {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let no = ui.add_sized(
            [116., 34.],
            egui::Button::new(tr(if permanent {
                "いいえ"
            } else {
                "キャンセル"
            })),
        );
        let yes = ui.add_sized(
            [132., 34.],
            egui::Button::new(tr(if permanent { "はい" } else { action })),
        );
        if permanent && !yes.has_focus() && !no.has_focus() {
            no.request_focus();
        }
        if no.clicked() {
            Some(false)
        } else if yes.clicked() {
            Some(true)
        } else {
            None
        }
    })
    .inner
}

pub(super) fn show(ui: &Ui, edit: &Edit, p: Palette) -> Option<Message> {
    let (title, message) = match &edit.kind {
        EditKind::Recycle(prompt) => (tr("ごみ箱に移動"), prompt.question()),
        EditKind::Permanent(plan) => plan.question(),
        EditKind::DeleteFailure => (tr("操作を完了できませんでした。"), edit.text.clone()),
        _ => return None,
    };
    let permanent = matches!(edit.kind, EditKind::Permanent(_));
    let dialog =
        egui::Modal::new(ui.scope_id().with(("delete-question", edit.id))).show(ui.ctx(), |ui| {
            heading(ui, title, p, '\u{e74d}', 424.);
            ui.add(egui::Label::new(message).wrap());
            if permanent {
                ui.strong(tr("この操作は元に戻すことができません。"));
            }
            ui.separator();
            if let EditKind::Recycle(prompt) = &edit.kind
                && !prompt.ready()
            {
                return ui
                    .add_sized([116., 34.], egui::Button::new(tr("キャンセル")))
                    .clicked()
                    .then_some(Message::Cancel);
            }
            if matches!(edit.kind, EditKind::DeleteFailure) {
                let close = ui.add_sized([116., 34.], egui::Button::new(tr("閉じる")));
                close.request_focus();
                return close.clicked().then_some(Message::Cancel);
            }
            choice(ui, permanent, "ごみ箱に移動").map(|approved| match (approved, permanent) {
                (false, _) => Message::Cancel,
                (true, true) => Message::ConfirmPermanent(edit.id),
                (true, false) => Message::ConfirmRecycle(edit.id),
            })
        });
    if dialog.should_close() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        Some(Message::Cancel)
    } else {
        dialog.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{keyboard::Key as Command, worker::Workers};
    use egui::{Event, Key, Modifiers};
    use std::sync::Arc;

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn both_delete_keys_reject_extra_modifiers_and_repeat() {
        for base in [Modifiers::NONE, Modifiers::SHIFT] {
            for extra in [
                Modifiers::CTRL,
                Modifiers::ALT,
                Modifiers::MAC_CMD,
                Modifiers::COMMAND,
            ] {
                assert!(keyboard::command(&key(Key::Delete, base | extra), 1, 1).is_none());
            }
            let mut held = key(Key::Delete, base);
            if let Event::Key { repeat, .. } = &mut held {
                *repeat = true;
            }
            assert!(keyboard::command(&held, 1, 1).is_none());
        }
    }

    #[test]
    fn delete_keys_follow_keyboard_focus_and_ignore_unfocused_windows() {
        let ctx = egui::Context::default();
        let body = rect(20., 100., 400., 320.);
        let list = Id::unique("row");
        let tab = Id::unique("tab");
        ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.interact(rect(30., 110., 200., 24.), list, Sense::click());
            ui.interact(rect(30., 10., 100., 24.), tab, Sense::click());
        })
        .textures_delta
        .clear();
        let mut focus = Focus {
            body: Some(body),
            ..Default::default()
        };
        for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
            let mut input = egui::RawInput {
                events: vec![key(Key::Delete, modifiers)],
                ..Default::default()
            };
            ctx.memory_mut(|m| m.request_focus(tab));
            assert!(!focus.input(&input, &ctx, false));
            ctx.memory_mut(|m| m.request_focus(list));
            assert!(focus.input(&input, &ctx, false));
            input.focused = false;
            assert!(!focus.input(&input, &ctx, false));
        }
    }

    #[test]
    fn delete_keys_require_the_active_list_and_ignore_sidebar_and_tabs() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        let tab = &mut app.tabs[0];
        tab.history.visit("テスト".into());
        tab.entries = Arc::new(vec![Entry::new("資料.txt".into(), 0, 1, 0)]);
        Arc::get_mut(&mut tab.order).unwrap().visible = Arc::new(vec![0]);
        let workers = Workers::new(ctx.clone());
        app.update(Message::Keyboard(Command::SelectAll), &workers);
        assert!(app.tabs[0].selection.contains(0));
        let mut screen = Screen::default();
        // 一覧に届くメッセージだけを調べる。確認や削除の処理には渡さない。
        let draw = |screen: &mut Screen, app: &mut Explorer, events| {
            let mut input = egui::RawInput {
                screen_rect: Some(rect(0., 0., 1120., 700.)),
                events,
                ..Default::default()
            };
            screen.shortcuts(&mut input, &ctx);
            let mut commands = Vec::new();
            ctx.run_ui(input, |ui| {
                for message in screen.draw(ui, app) {
                    if let Message::Keyboard(
                        command @ (Command::Recycle | Command::PermanentDelete),
                    ) = message
                    {
                        commands.push(command);
                    }
                }
            })
            .textures_delta
            .clear();
            commands
        };
        let press = |screen: &mut Screen, pos| {
            let mut input = egui::RawInput {
                events: vec![Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                }],
                ..Default::default()
            };
            screen.shortcuts(&mut input, &ctx);
        };
        draw(&mut screen, &mut app, vec![]);
        for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
            let delete = || key(Key::Delete, modifiers);
            let nav = Id::unique("nav-toggle");
            ctx.memory_mut(|m| m.request_focus(nav));
            assert!(draw(&mut screen, &mut app, vec![delete()]).is_empty());
            ctx.memory_mut(|m| m.surrender_focus(nav));
            for vertical in [false, true] {
                app.vertical = vertical;
                draw(&mut screen, &mut app, vec![]);
                let tab = screen.tab_rect(0).center();
                press(&mut screen, tab);
                assert!(draw(&mut screen, &mut app, vec![delete()]).is_empty());
                let list = screen.delete_focus.body.unwrap().center();
                press(&mut screen, list);
                let commands = draw(&mut screen, &mut app, vec![delete()]);
                assert!(matches!(
                    (modifiers.shift, commands.as_slice()),
                    (false, [Command::Recycle]) | (true, [Command::PermanentDelete])
                ));
            }
            assert!(
                draw(
                    &mut screen,
                    &mut app,
                    vec![key(Key::Tab, Modifiers::CTRL), delete()]
                )
                .is_empty()
            );
            app.tabs[0].dataset += 1;
            assert!(draw(&mut screen, &mut app, vec![delete()]).is_empty());
            app.tabs[0].id += 1;
            assert!(draw(&mut screen, &mut app, vec![delete()]).is_empty());
            screen.inactive = true;
            assert!(draw(&mut screen, &mut app, vec![delete()]).is_empty());
            screen.inactive = false;
        }
    }
}
