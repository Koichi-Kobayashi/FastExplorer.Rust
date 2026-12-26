//! パスワードを設定・履歴やメッセージに残さず、その操作だけに渡す。
use super::{Job, Mode};
use eframe::egui;
use zeroize::Zeroizing;

pub struct Options {
    mode: Mode,
    single: bool,
    level: usize,
    password: Zeroizing<String>,
    repeat: Zeroizing<String>,
}

impl Options {
    pub fn new(mode: Mode, single: bool) -> Self {
        Self {
            mode,
            single,
            level: 1,
            password: Default::default(),
            repeat: Default::default(),
        }
    }

    fn valid(&self) -> bool {
        !self.mode.packing() || self.password == self.repeat
    }

    pub fn into_job(self) -> Option<Job> {
        if !self.valid() {
            return None;
        }
        let mut job = Job::new(match self.mode {
            Mode::Zip(_) => Mode::Zip([1, 6, 9][self.level]),
            Mode::Seven(_) => Mode::Seven([1, 5, 7][self.level]),
            mode => mode,
        });
        job.password = self.password;
        Some(job)
    }

    pub fn show(&mut self, ui: &egui::Ui) -> Option<bool> {
        let mut answer = None;
        let password_id = egui::Id::unique("archive-password");
        let repeat_id = egui::Id::unique("archive-repeat");
        let pack = self.mode.packing();
        let dialog = egui::Modal::new(egui::Id::unique("archive-options")).show(ui.ctx(), |ui| {
            ui.set_width(440.);
            ui.spacing_mut().item_spacing = egui::vec2(8., 10.);
            ui.heading(if pack {
                "圧縮の設定"
            } else {
                "パスワードを指定して展開"
            });
            ui.separator();
            if pack {
                ui.horizontal(|ui| {
                    ui.label("形式");
                    ui.selectable_value(&mut self.mode, Mode::Zip(6), "ZIP");
                    ui.selectable_value(&mut self.mode, Mode::Seven(5), "7z");
                });
                ui.horizontal(|ui| {
                    ui.label("圧縮レベル");
                    for (level, label) in ["速度優先", "標準", "サイズ優先"].into_iter().enumerate()
                    {
                        ui.selectable_value(&mut self.level, level, label);
                    }
                });
                ui.weak(if matches!(self.mode, Mode::Zip(_)) {
                    "空欄なら暗号化しません。ZIPではファイル名は表示されます。"
                } else {
                    "空欄なら暗号化しません。7zではファイル名も暗号化します。"
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [
                        (Mode::Extract, "同名フォルダー"),
                        (Mode::Here, "ここに展開"),
                        (Mode::Smart, "スマート"),
                    ] {
                        ui.selectable_value(&mut self.mode, mode, label);
                    }
                    if self.single {
                        ui.selectable_value(&mut self.mode, Mode::Choose, "展開先を選択");
                    }
                });
            }
            ui.add(
                egui::TextEdit::singleline(&mut *self.password)
                    .id(password_id)
                    .password(true)
                    .hint_text("パスワード")
                    .desired_width(f32::INFINITY),
            );
            if pack {
                ui.add(
                    egui::TextEdit::singleline(&mut *self.repeat)
                        .id(repeat_id)
                        .password(true)
                        .hint_text("もう一度入力")
                        .desired_width(f32::INFINITY),
                );
                if !self.valid() {
                    ui.colored_label(ui.visuals().error_fg_color, "パスワードが一致しません");
                }
            }
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("キャンセル").clicked() {
                    answer = Some(false);
                }
                let title = if pack { "圧縮" } else { "展開" };
                if ui
                    .add_enabled(self.valid(), egui::Button::new(title))
                    .clicked()
                {
                    answer = Some(true);
                }
            });
        });
        if dialog.should_close() {
            answer = Some(false);
        }
        if answer.is_some() {
            // 次回のCtrl+Zで以前の入力を呼び出せないよう、編集履歴も外す。
            ui.ctx().data_mut(|data| {
                data.remove::<egui::text_edit::TextEditState>(password_id);
                data.remove::<egui::text_edit::TextEditState>(repeat_id);
            });
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_must_match_before_starting_a_writer() {
        let mut options = Options::new(Mode::Seven(5), true);
        options.password.push_str("テスト");
        assert!(options.into_job().is_none());
    }
}
