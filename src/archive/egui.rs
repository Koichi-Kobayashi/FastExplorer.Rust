//! 通常版の選択・結果と展開中のダイアログを共通の書庫処理に接続する。
use crate::{
    app::{ItemChange, SelectedPaths},
    archive::{
        Job,
        extraction::{Choice, Collision, Destination, Prompt},
        outcome::Selection,
        overwrite::{Answer, PATH_SEPARATOR, Question},
    },
    language::{fill, tr},
    transfer::IssueReport,
};
use eframe::egui::{self, Button, Label, RichText, Ui, vec2};
use std::{
    ffi::{OsStr, OsString},
    path::Path,
    sync::{Arc, atomic::Ordering::Relaxed, mpsc},
};

impl Job {
    pub fn run(
        self: &std::sync::Arc<Self>,
        paths: SelectedPaths,
        owner: fast_explorer::shell::picker::Owner,
    ) -> Result<Option<OsString>, String> {
        self.run_paths(paths.collect(), owner)
    }

    pub(crate) fn published_change(&self, first: OsString) -> Option<ItemChange> {
        match self.published_selection() {
            Some(Selection::NewFolders(names)) => Some(ItemChange::Transferred(names.clone())),
            // 既存フォルダー配下だけが変化したときは、通常の再読込で元の選択を維持する。
            Some(Selection::MergedOnly) => None,
            // 圧縮した書庫や、直下に展開した単独ファイル。
            None => Some(ItemChange::Published(first)),
        }
    }

    pub(crate) fn output_report(&self) -> Option<Arc<IssueReport>> {
        self.take_report()
            .map(|report| IssueReport::extracted(report.rows, report.omitted))
    }

    pub fn close_extract_prompt(&self, ui: &egui::Ui) {
        if self
            .extraction
            .prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .is_some()
        {
            clear_input(ui);
        }
    }

    pub fn show_extract_prompt(&self, ui: &mut egui::Ui) -> bool {
        let mut pending = self
            .extraction
            .prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prompt = match pending.as_mut() {
            None => return false,
            Some(Prompt::Destination(draft, sender)) => {
                if draft.show(
                    ui,
                    sender,
                    self.extraction.collision == Some(Collision::Stop),
                ) {
                    pending.take();
                }
                return true;
            }
            Some(Prompt::Password(prompt)) => prompt,
            Some(Prompt::Overwrite(question)) => {
                if question.show(ui) {
                    pending.take();
                }
                return true;
            }
        };
        ui.label(&prompt.archive);
        ui.label(tr("この書庫のパスワードを入力してください。"));
        let edit = ui.add(
            egui::TextEdit::singleline(&mut *prompt.password)
                .id(password_id())
                .password(true)
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut prompt.focus) {
            edit.request_focus();
        }
        let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let valid = !prompt.password.is_empty();
        let mut submit = valid && enter;
        let mut cancel = false;
        ui.horizontal(|ui| {
            submit |= ui
                .add_enabled(valid, egui::Button::new(tr("展開を続ける")))
                .clicked();
            cancel = ui.button(tr("キャンセル")).clicked();
        });
        if cancel || submit {
            if cancel {
                self.cancelled.store(true, Relaxed);
            } else {
                let _ = prompt.sender.send(std::mem::take(&mut prompt.password));
            }
            pending.take();
            clear_input(ui);
        }
        true
    }
}

impl Destination {
    fn show(&mut self, ui: &mut egui::Ui, sender: &mpsc::Sender<Choice>, stop: bool) -> bool {
        ui.label(tr("展開先を選択"));
        let edit = ui.add(egui::TextEdit::singleline(&mut self.text).desired_width(f32::INFINITY));
        if std::mem::take(&mut self.focus) {
            edit.request_focus();
        }
        if edit.changed() {
            self.edited();
        }
        ui.weak(tr(if self.picked.is_some() {
            "選択したフォルダー内に展開します。"
        } else if stop {
            "手入力すると新しいフォルダーを作成します。同名の場合は中止します。"
        } else {
            "手入力すると新しいフォルダーを作成します。同名の場合は連番を付けます。"
        }));
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
        let valid = !self.text.trim().is_empty();
        let enter = valid && edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            if ui.button(tr("参照…")).clicked() {
                let _ = sender.send(Choice::Browse(std::mem::take(self)));
            } else if ui
                .add_enabled(valid, egui::Button::new(tr("展開")))
                .clicked()
                || enter
            {
                let _ = sender.send(Choice::Submit(std::mem::take(self)));
            } else if !ui.button(tr("キャンセル")).clicked() {
                return false;
            }
            true
        })
        .inner
    }
}

fn password_id() -> egui::Id {
    egui::Id::unique("archive-extract-password")
}

fn clear_input(ui: &egui::Ui) {
    ui.ctx().data_mut(|data| {
        data.remove::<egui::text_edit::TextEditState>(password_id());
    });
}

fn file_heading(ui: &mut Ui, path: &str, icon: char, destination: bool) {
    let file = Path::new(path);
    ui.horizontal(|ui| {
        if destination {
            ui.label("→");
        }
        let (_, area) = ui.allocate_space(vec2(22., 22.));
        crate::view::glyph(ui, area, icon, ui.visuals().hyperlink_color, 18.);
        let name = file.file_name().and_then(OsStr::to_str).unwrap_or(path);
        ui.add(Label::new(RichText::new(name).strong()).truncate())
            .on_hover_text(path);
        // 長い共通パスの末尾にある同名ファイルも、横にスクロールせずに見分けられる。
        if ui.available_width() > 32.
            && let Some(parent) = file
                .parent()
                .and_then(Path::file_name)
                .and_then(OsStr::to_str)
        {
            ui.add(Label::new(RichText::new(parent).weak()).truncate())
                .on_hover_text(path);
        }
    });
}

fn conflicts(ui: &mut Ui, lines: &[String]) {
    ui.weak(tr("書庫名 → 上書き先"));
    // 見出しと選択可能な絶対パス2行を固定高で仮想化する。表示行だけを文字組みする。
    let row = ui.spacing().interact_size.y.max(22.)
        + ui.text_style_height(&egui::TextStyle::Body) * 2.
        + 12.;
    egui::ScrollArea::both()
        .id_salt("archive-overwrite-paths")
        .max_height((ui.ctx().content_rect().height() - 270.).clamp(row, 340.))
        .auto_shrink([false, true])
        .show_rows(ui, row, lines.len(), |ui, range| {
            let width = ui.available_width();
            for i in range {
                let text = &lines[i];
                ui.allocate_ui(vec2(width, row), |ui| {
                    ui.set_min_height(row);
                    ui.spacing_mut().item_spacing.y = 4.;
                    if i != 0 {
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            ui.cursor().top() - 6.,
                            ui.visuals().window_stroke,
                        );
                    }
                    if let Some((archive, target)) = text.split_once(PATH_SEPARATOR) {
                        ui.columns_const(|[left, right]| {
                            file_heading(left, archive, '\u{f012}', false);
                            file_heading(right, target, '\u{e7c3}', true);
                        });
                    }
                    ui.add(
                        Label::new(RichText::new(text).size(13.))
                            .extend()
                            .selectable(true),
                    )
                    .on_hover_text(text);
                });
            }
        });
}

impl Question {
    pub fn show(&mut self, ui: &mut Ui) -> bool {
        ui.set_width((ui.ctx().content_rect().width() - 72.).clamp(420., 640.));
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        ui.strong(tr("ファイルの上書き確認"));
        ui.label(fill(
            "同じ名前のファイルが {0} 件あります。上書きしますか？",
            self.lines.len(),
        ));
        egui::Frame::group(ui.style())
            .inner_margin(10)
            .corner_radius(6)
            .show(ui, |ui| conflicts(ui, &self.lines));
        ui.horizontal(|ui| {
            let (_, area) = ui.allocate_space(vec2(18., 18.));
            crate::view::glyph(ui, area, '\u{e7ba}', ui.visuals().text_color(), 16.);
            ui.label(tr("置換は元に戻せません。"));
        });
        // Enter の押しっぱなしや Esc と同じフレームのクリックでは上書きしない。
        let mut answer = ui.columns_const(|[replace, number, cancel]| {
            let button = |ui: &mut Ui, text: &str| {
                ui.add_sized(
                    vec2(ui.available_width(), 34.),
                    Button::new(tr(text)).wrap(),
                )
            };
            let cancel = button(cancel, "キャンセル");
            if std::mem::take(&mut self.first) {
                cancel.request_focus();
            }
            let number = button(number, "連番を付ける");
            let replace = button(replace, "上書きする");
            if cancel.clicked() {
                Some(Answer::Cancel)
            } else if number.clicked() {
                Some(Answer::Number)
            } else if replace.clicked() {
                Some(Answer::Replace)
            } else {
                None
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(Answer::Cancel);
        }
        if let Some(answer) = answer {
            let _ = self.sender.send(answer);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::overwrite::comparison;
    use std::path::PathBuf;
    #[test]
    fn long_overwrite_paths_keep_both_parents_and_default_to_cancellation() {
        let common = r"C:\一時\繰り返しの長いフォルダー名".to_owned() + &r"\共通".repeat(40);
        let source = PathBuf::from(r"D:\元の場所\データ.zip");
        let names = ["親その一", "親その二"];
        let lines: Vec<_> = names
            .iter()
            .map(|name| {
                let target = PathBuf::from(&common).join(name).join("同じ📁.txt");
                let line = comparison(&source, &target);
                assert_eq!(
                    line,
                    format!("{}\n→ {}", source.display(), target.display())
                );
                line
            })
            .collect();
        for key in [egui::Key::Enter, egui::Key::Escape] {
            let ctx = egui::Context::default();
            crate::view::install_fonts(&ctx);
            let (sender, response) = mpsc::channel();
            let mut q = Question {
                lines: lines.clone(),
                sender,
                first: true,
            };
            let mut draw = |events| {
                let mut frame = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(480., 460.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(420.);
                        q.show(ui);
                    },
                );
                frame.textures_delta.clear();
                frame
            };
            draw(vec![]);
            let frame = draw(vec![]);
            for line in &lines {
                assert!(frame.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::Text(t) if t.galley.text() == line && !t.galley.elided)));
            }
            for label in ["データ.zip", "同じ📁.txt", "親その一", "親その二"] {
                assert!(
                    frame.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::Text(t) if t.galley.text() == label && !t.galley.elided)),
                    "{label}"
                );
            }
            assert!(response.try_recv().is_err());
            draw(vec![egui::Event::Key {
                key,
                physical_key: None,
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            }]);
            assert!(matches!(response.try_recv(), Ok(Answer::Cancel)), "{key:?}");
        }
    }

    #[test]
    fn overwrite_buttons_stay_visible_for_large_batches_and_escape_wins() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let (sender, response) = mpsc::channel();
        let line = comparison(Path::new(r"C:\data.zip"), Path::new(r"D:\old.txt"));
        let mut question = Question {
            lines: vec![line.clone(); 10_000],
            sender,
            first: true,
        };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(480., 440.));
        let mut draw = |events| {
            let mut frame = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    question.show(ui);
                },
            );
            frame.textures_delta.clear();
            frame
        };
        let _ = draw(vec![]);
        let frame = draw(vec![]);
        let visible = frame
            .shapes
            .iter()
            .filter(|s| {
                matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text() == line)
            })
            .count();
        assert!((1..10).contains(&visible));
        let position = |label: &str| {
            frame
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == tr(label) => {
                        assert!(screen.contains(t.pos + t.galley.size()));
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let pos = position("上書きする");
        assert!(
            pos.x < position("連番を付ける").x
                && position("連番を付ける").x < position("キャンセル").x
        );
        let press = |pressed| Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        let _ = draw(vec![Event::PointerMoved(pos), press(true)]);
        assert!(response.try_recv().is_err());
        let _ = draw(vec![
            press(false),
            Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ]);
        assert!(matches!(response.try_recv(), Ok(Answer::Cancel)));
        assert!(response.try_recv().is_err());
    }
}
