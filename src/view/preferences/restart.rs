//! 言語の保存と再起動は別の操作。保存結果が届くまで、起動や二重送信を許可しない。
use super::*;
use crate::settings::Save;
use std::{io, sync::mpsc};

type Reply = mpsc::Receiver<io::Result<()>>;

pub(super) enum State {
    Saving(Reply),
    Ask,
    Requested,
    Starting(Reply),
    Started,
    Error(String),
}

#[derive(PartialEq, Eq)]
pub(crate) enum RestartAction {
    None,
    Wait,
    Start,
    Exit,
}

impl Dialog {
    pub(crate) fn restart_action(&self) -> RestartAction {
        match self.restart {
            Some(State::Saving(_) | State::Starting(_)) => RestartAction::Wait,
            Some(State::Requested) => RestartAction::Start,
            Some(State::Started) => RestartAction::Exit,
            _ => RestartAction::None,
        }
    }

    pub(super) fn save_language(&mut self, app: &Explorer) {
        let (tx, rx) = mpsc::channel();
        app.queue_setting(Save::Language(self.draft.language, tx));
        self.restart = Some(State::Saving(rx));
    }

    #[cfg(test)]
    pub(crate) fn language_saved_for_test(&mut self) {
        // 設定をディスクに書かず、実際の選択操作で発行した依頼への応答だけを差し替える。
        let Some(State::Saving(reply)) = &mut self.restart else {
            panic!("言語の保存を待っていません");
        };
        let (tx, rx) = mpsc::channel();
        *reply = rx;
        tx.send(Ok(())).unwrap();
    }

    pub(crate) fn restart(
        &mut self,
        app: &Explorer,
        session: Option<crate::session::Session>,
        primary: bool,
    ) {
        let Some(mut session) = session else {
            self.restart = Some(State::Error(
                tr("ファイル操作の完了後に再起動してください。").into(),
            ));
            return;
        };
        if let Some(vertical) = self.vertical {
            session.vertical = vertical;
            if let Some(split) = &mut session.split {
                split.right.vertical = vertical;
            }
        }
        let (tx, rx) = mpsc::channel();
        app.queue_setting(Save::Restart {
            preferences: self
                .other_changes(app)
                .then(|| (self.draft, self.design.clone())),
            session,
            primary,
            done: tx,
        });
        self.restart = Some(State::Starting(rx));
    }

    pub(super) fn poll_restart(&mut self, app: &mut Explorer) {
        let Some(State::Saving(rx) | State::Starting(rx)) = &self.restart else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(io::ErrorKind::BrokenPipe.into()),
        };
        let saving = matches!(self.restart, Some(State::Saving(_)));
        self.restart = match result {
            Ok(()) if saving => {
                app.preferences.language = self.draft.language;
                // 「いいえ」の後に元の言語に戻した場合、再起動は不要。
                (app.display_language != self.draft.language).then_some(State::Ask)
            }
            Ok(()) => Some(State::Started),
            Err(e) => {
                let message = if saving {
                    self.draft.language = app.preferences.language;
                    tr("表示設定を保存できません")
                } else {
                    tr("再起動できませんでした")
                };
                Some(State::Error(format!("{message}\n{e}")))
            }
        };
    }

    pub(super) fn show_restart(
        &mut self,
        ui: &Ui,
        app: &Explorer,
        bounds: Rect,
        p: Palette,
        dark: bool,
    ) {
        let Some(state) = &self.restart else { return };
        // 元の言語に戻すときは確認自体が不要。保存中だけの小窓は表示しない。
        if matches!(state, State::Saving(_)) {
            return;
        }
        let id = Id::unique("language-restart");
        let offset = bounds.center() - ui.ctx().content_rect().center();
        let dialog = egui::Modal::new(id)
            .area(
                egui::Modal::default_area(id)
                    .anchor(Align2::CENTER_CENTER, offset)
                    .fade_in(false),
            )
            .backdrop_color(Color::from_black_alpha(65))
            .frame(
                egui::Frame::NONE
                    .fill(p.list)
                    .inner_margin(22.)
                    .corner_radius(9)
                    .stroke((1., p.stroke))
                    .shadow(ui.visuals().window_shadow),
            )
            .show(ui.ctx(), |ui| {
                p.style(ui.style_mut());
                ui.set_width(358.);
                ui.spacing_mut().item_spacing = vec2(10., 12.);
                if let State::Error(message) = state {
                    ui.label(message);
                    return ui.button(tr("閉じる")).clicked().then_some(false);
                }
                if !matches!(state, State::Ask) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("再起動中…"));
                    });
                    return None;
                }
                ui.heading(tr("言語設定が変更されました"));
                ui.label(tr("今すぐ再起動しますか？"));
                if self.other_changes(app) {
                    ui.colored_label(
                        p.muted,
                        tr("再起動すると、ほかの設定の変更も保存されます。"),
                    );
                }
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    let yes = egui::RichText::new(tr("はい")).color(if dark {
                        Color::BLACK
                    } else {
                        Color::WHITE
                    });
                    let size = [174., 34.];
                    let accept = ui.add_sized(size, egui::Button::new(yes).fill(p.accent));
                    let decline = ui.add_sized(size, egui::Button::new(tr("いいえ")).fill(p.bar));
                    if accept.clicked() {
                        Some(true)
                    } else {
                        decline.clicked().then_some(false)
                    }
                })
                .inner
            });
        if matches!(state, State::Ask | State::Error(_))
            && let Some(yes) = dialog.inner.or_else(|| {
                (dialog.should_close() || ui.input(|i| i.viewport().close_requested()))
                    .then_some(false)
            })
        {
            self.restart = yes.then_some(State::Requested);
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;

    #[test]
    fn restoring_display_language_keeps_settings_visible_while_saving() {
        let ctx = egui::Context::default();
        let mut app = Explorer::create(None);
        // 再起動で「いいえ」を選び、保存した言語と表示中の言語が異なる状態。
        app.preferences.language = Language::parse("en-US");
        let mut dialog = Dialog::new(app.preferences, app.background.design());
        dialog.draft.language = app.display_language;
        let mut draw = |dialog: &mut Dialog| {
            let input = egui::RawInput {
                screen_rect: Some(rect(0., 0., 970., 620.)),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                assert!(!dialog.show(ui, &mut app, &mut Vec::new()));
            });
            output.textures_delta.clear();
            // 保存中ダイアログの出現と、操作の無効化による一瞬の減光を両方検出する。
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(r) if r.rect.width() >= 300. => Some(r.fill),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        draw(&mut dialog); // 初回はダイアログの大きさだけを計測する。
        let normal = draw(&mut dialog);
        assert!(!normal.is_empty());
        let (tx, rx) = mpsc::channel();
        dialog.restart = Some(State::Saving(rx));
        for _ in 0..3 {
            assert_eq!(draw(&mut dialog), normal);
        }
        tx.send(Ok(())).unwrap();
        assert_eq!(draw(&mut dialog), normal);
        assert!(dialog.restart.is_none());
        assert_eq!(app.preferences.language, app.display_language);
    }

    #[test]
    fn saving_the_language_does_not_apply_the_draft_or_switch_the_current_ui() {
        let mut app = Explorer::create(None);
        let mut dialog = Dialog::new(app.preferences, app.background.design());
        let original = app.preferences;
        dialog.draft.language = Language::parse("en-US");
        dialog.draft.toggle_blank = !original.toggle_blank;
        let (tx, rx) = mpsc::channel();
        dialog.restart = Some(State::Saving(rx));
        dialog.poll_restart(&mut app);
        assert!(matches!(dialog.restart_action(), RestartAction::Wait));
        tx.send(Ok(())).unwrap();
        dialog.poll_restart(&mut app);
        assert!(matches!(dialog.restart, Some(State::Ask)));
        assert_eq!(app.preferences.language, dialog.draft.language);
        assert_eq!(app.display_language, original.language);
        assert_eq!(app.preferences.toggle_blank, original.toggle_blank);
        assert!(dialog.other_changes(&app));

        dialog.draft.language = original.language;
        let (tx, rx) = mpsc::channel();
        dialog.restart = Some(State::Saving(rx));
        tx.send(Ok(())).unwrap();
        dialog.poll_restart(&mut app);
        assert!(dialog.restart.is_none());
        assert_eq!(app.preferences, original);
    }

    #[test]
    fn only_successful_handoff_allows_the_old_window_to_close() {
        let mut app = Explorer::create(None);
        let mut dialog = Dialog::new(app.preferences, app.background.design());
        dialog.draft.language = Language::parse("fr-FR");
        dialog.save_language(&app); // テスト用の Explorer には保存スレッドがない。
        dialog.poll_restart(&mut app);
        assert!(matches!(dialog.restart, Some(State::Error(_))));
        assert_eq!(dialog.draft.language, app.preferences.language);
        dialog.restart(&app, None, true);
        assert!(matches!(dialog.restart, Some(State::Error(_))));
        for success in [false, true] {
            let (tx, rx) = mpsc::channel();
            dialog.restart = Some(State::Starting(rx));
            tx.send(if success {
                Ok(())
            } else {
                Err(io::ErrorKind::TimedOut.into())
            })
            .unwrap();
            dialog.poll_restart(&mut app);
            assert_eq!(dialog.restart_action() == RestartAction::Exit, success);
        }
    }
}
