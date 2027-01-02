//! パスワードを設定・履歴やメッセージに残さず、その操作だけに渡す。
use super::seven::available_memory;
use super::{Job, Mode, extraction::Collision};
use crate::language::tr;
#[cfg(feature = "egui")]
use eframe::egui;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const SEVEN_LEVELS: [u32; 6] = [0, 1, 3, 5, 7, 9];
// WPF の ZipLevel と同様に、低と標準はどちらも Deflate レベル 3。
const ZIP_LEVELS: [i64; 6] = [0, 1, 3, 3, 7, 9];
const ZIP_HINT: &str =
    "Deflate レベル {0}。4 MiB以下のファイルを並列圧縮します（自動は64 KiB以上、最大4スレッド）。";
const MIB: u64 = 1024 * 1024;
const SEVEN_AUTO_HINT: &str =
    "自動では暗号化時のみ、CPU・空きメモリ・入力サイズに応じて最大4スレッドを使います。";

// 圧縮の設定を表示したときだけ取得する。描画のたびに OS へ問い合わせない。
#[derive(Clone)]
pub(crate) struct Resources {
    threads: Vec<u32>,
    sampled: Instant,
    available: Option<u64>,
}

impl Resources {
    pub(crate) fn new() -> Self {
        let cpus = std::thread::available_parallelism().map_or(1, usize::from);
        Self {
            threads: (0..=super::seven::thread_limit(cpus)).collect(),
            sampled: Instant::now(),
            available: available_memory(),
        }
    }

    pub(crate) fn refresh(&mut self) {
        if self.sampled.elapsed() >= Duration::from_secs(1) {
            self.available = available_memory();
            self.sampled = Instant::now();
        }
    }

    fn resolve(
        &self,
        settings: super::seven::Settings,
        level: u32,
        encrypted: bool,
    ) -> super::seven::Settings {
        settings.resolved(
            level,
            encrypted,
            self.threads.last().copied().unwrap_or(1),
            self.available,
            u64::MAX,
        )
    }

    pub(crate) fn thread_values(&self, mode: Mode) -> &[u32] {
        let count = if matches!(mode, Mode::Zip(_)) {
            self.threads
                .len()
                .min(super::zip_parallel::MAX_THREADS as usize + 1)
        } else {
            self.threads.len()
        };
        &self.threads[..count]
    }

    fn memory_notes(&self, estimate: u64, compressed: bool, notes: &mut Vec<(String, bool)>) {
        let available = self
            .available
            .map_or_else(|| "—".into(), |n| format!("{} MiB", n / MIB));
        notes.push((
            format!(
                "{}　{} MiB　　{}　{available}",
                tr("圧縮用メモリの目安"),
                estimate.div_ceil(MIB),
                tr("利用可能"),
            ),
            false,
        ));
        if compressed {
            notes.push((
                tr("全スレッドの LZMA2 と入力バッファ分です。出力や暗号化は含みません。")
                    .to_owned(),
                false,
            ));
        }
        if self.available.is_some_and(|bytes| estimate > bytes) {
            notes.push((
                tr("空きメモリを超える見込みです。辞書やスレッド数を減らしてください。").to_owned(),
                true,
            ));
        }
    }
}

pub(crate) const LEVELS: [&str; 6] = ["無圧縮", "最速", "低", "標準", "高", "最高"];
pub(crate) const DICTIONARIES: &[u32] = &[0, 1, 2, 4, 8, 16, 32, 64];
pub(crate) const WORDS: &[u32] = &[0, 16, 24, 32, 48, 64, 128, 256];

#[derive(Clone)]
pub struct Options {
    pub(crate) mode: Mode,
    pub(crate) single: bool,
    pub(crate) level: usize,
    pub(crate) name: String,
    default_name: Option<std::ffi::OsString>,
    pub(crate) split: u32,
    pub(crate) zip_threads: u32,
    pub(crate) seven: super::seven::Settings,
    pub(crate) resources: Option<Resources>,
    pub(crate) choose_destination: bool,
    pub(crate) collision: Collision,
    pub(crate) password: Zeroizing<String>,
    pub(crate) repeat: Zeroizing<String>,
    pub(crate) allow_unicode_zip: bool,
}

impl Options {
    pub fn new(mode: Mode, single: bool) -> Self {
        Self {
            mode,
            single,
            level: 3,
            name: String::new(),
            default_name: None,
            split: 0,
            zip_threads: 0,
            seven: Default::default(),
            resources: None,
            choose_destination: false,
            collision: Collision::Number,
            password: Default::default(),
            repeat: Default::default(),
            allow_unicode_zip: false,
        }
    }

    // 単一選択なら選択項目、複数選択なら表示中のフォルダーを受け取る。
    // 名前の表示だけのために選択中の全パスを列挙しない。
    pub fn with_default_name(mut self, item_or_folder: &std::path::Path) -> Self {
        if self.mode.packing() {
            let name = super::default_name(item_or_folder);
            self.name = name.to_str().unwrap_or_default().to_owned();
            // 入力を消した場合も、実際に採用する自動名の長さで判定する。
            self.default_name = Some(name.to_owned());
        }
        self
    }

    pub(crate) fn check_name(&self) -> std::io::Result<()> {
        let Some(extension) = self.mode.extension() else {
            return Ok(());
        };
        let name = if self.name.is_empty() {
            let Some(default) = self.default_name.as_deref() else {
                return Ok(());
            };
            default
        } else {
            self.name.as_ref()
        };
        super::validate_output_name(name, extension, u64::from(self.split > 0))
    }

    fn valid(&self) -> bool {
        !self.mode.packing()
            || (self.password == self.repeat
                && self.check_name().is_ok()
                && !self.password.chars().any(char::is_control)
                && (!self.unicode_zip() || self.allow_unicode_zip))
    }

    fn unicode_zip(&self) -> bool {
        matches!(self.mode, Mode::Zip(_)) && !self.password.is_ascii()
    }

    // 画面の段階とエンコーダーの指定値は異なる。説明にも実行にも同じ値を使う。
    fn effective_mode(&self) -> Mode {
        match self.mode {
            Mode::Zip(_) => Mode::Zip(ZIP_LEVELS[self.level]),
            Mode::Seven(_) => Mode::Seven(SEVEN_LEVELS[self.level]),
            mode => mode,
        }
    }

    pub fn into_job(self) -> Option<Job> {
        if !self.valid() {
            return None;
        }
        let mut job = Job::new(self.effective_mode());
        if self.mode.packing() {
            if let Mode::Seven(level) = job.mode {
                job.seven = self.seven;
                let settings = self.resources.as_ref().map_or(self.seven, |resources| {
                    resources.resolve(self.seven, level, !self.password.is_empty())
                });
                job.active_threads.store(
                    settings.threads.max(1),
                    std::sync::atomic::Ordering::Relaxed,
                );
            } else if self.level > 0 {
                job.zip_threads = self.zip_threads;
            }
        } else {
            job.extraction.choose_destination = !self.single && self.choose_destination;
            job.extraction.collision = Some(self.collision);
        }
        job.configure(
            self.password,
            self.split,
            (!self.name.is_empty()).then(|| self.name.into()),
        );
        Some(job)
    }

    // 各 UI で同じ設定値から計算する。警告は目安であり空きメモリの保証値ではない。
    pub(crate) fn notes(&self, encrypted: bool) -> Vec<(String, bool)> {
        let mut notes = Vec::new();
        if self.level == 0 {
            notes.push((
                tr("無圧縮では辞書と圧縮用スレッドを使用しません。").into(),
                false,
            ));
        }
        match self.effective_mode() {
            Mode::Zip(level) if level > 0 => {
                notes.push((crate::language::fill(ZIP_HINT, level), false))
            }
            Mode::Seven(level) => {
                let Some(resources) = self.resources.as_ref() else {
                    return notes;
                };
                let settings = resources.resolve(self.seven, level, encrypted);
                if level > 0 {
                    let (encoder, _) = settings.encoder(level, encrypted);
                    notes.push((
                        format!(
                            "LZMA2 · {} {} MiB · {} {} · {} {}",
                            tr("辞書"),
                            u64::from(encoder.dict_size) / MIB,
                            tr("単語"),
                            encoder.nice_len,
                            tr("スレッド"),
                            settings.threads.max(1)
                        ),
                        false,
                    ));
                    if self.seven.threads == 0 {
                        notes.push((tr(SEVEN_AUTO_HINT).into(), false));
                    }
                }
                resources.memory_notes(
                    settings.estimated_bytes(level, encrypted),
                    level > 0,
                    &mut notes,
                );
            }
            _ => {}
        }
        notes
    }

    #[cfg(feature = "egui")]
    fn fields(&mut self, ui: &mut egui::Ui, password_id: egui::Id, repeat_id: egui::Id) {
        let pack = self.mode.packing();
        if pack {
            ui.horizontal(|ui| {
                ui.label(tr("名前"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.name)
                        .desired_width(300.)
                        .hint_text(tr("空欄なら自動で決定")),
                );
                ui.label(self.mode.extension().unwrap_or_default());
            });
            ui.horizontal(|ui| {
                ui.label(tr("形式"));
                ui.selectable_value(&mut self.mode, Mode::Zip(3), "ZIP");
                ui.selectable_value(&mut self.mode, Mode::Seven(5), "7z");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("圧縮レベル"));
                for (level, label) in LEVELS.into_iter().enumerate() {
                    ui.selectable_value(&mut self.level, level, tr(label));
                }
            });
            ui.horizontal(|ui| {
                choice(
                    ui,
                    "分割サイズ",
                    &mut self.split,
                    &[
                        0, 10, 100, 650, 700, 1024, 2048, 4092, 4480, 5120, 8128, 23040,
                    ],
                    "なし",
                    " MiB",
                );
            });
            let resources = self.resources.get_or_insert_with(Resources::new);
            if matches!(self.mode, Mode::Seven(_)) {
                resources.refresh();
            }
            if self.level > 0 {
                let thread_values = resources.thread_values(self.mode);
                ui.horizontal_wrapped(|ui| {
                    if matches!(self.mode, Mode::Zip(_)) {
                        choice(
                            ui,
                            "スレッド",
                            &mut self.zip_threads,
                            thread_values,
                            "自動",
                            "",
                        );
                    } else {
                        choice(
                            ui,
                            "辞書",
                            &mut self.seven.dictionary,
                            DICTIONARIES,
                            "自動",
                            " MiB",
                        );
                        choice(ui, "単語", &mut self.seven.word, WORDS, "自動", "");
                        choice(
                            ui,
                            "スレッド",
                            &mut self.seven.threads,
                            thread_values,
                            if self.password.is_empty() {
                                "自動 (1)"
                            } else {
                                "自動"
                            },
                            "",
                        );
                    }
                });
            }
            for (message, warning) in self.notes(!self.password.is_empty()) {
                if warning {
                    ui.colored_label(ui.visuals().warn_fg_color, message);
                } else {
                    ui.weak(message);
                }
            }
            if let Err(error) = self.check_name() {
                ui.colored_label(ui.visuals().error_fg_color, tr(&error.to_string()));
            }
            ui.weak(tr(if matches!(self.mode, Mode::Zip(_)) {
                "空欄なら暗号化しません。ZIPではファイル名は表示されます。"
            } else {
                "空欄なら暗号化しません。7zではファイル名も暗号化します。"
            }));
        } else {
            ui.horizontal_wrapped(|ui| {
                for (mode, label) in [
                    (Mode::Extract, "同名フォルダー"),
                    (Mode::Here, "ここに展開"),
                    (Mode::Smart, "スマート"),
                ] {
                    ui.selectable_value(&mut self.mode, mode, tr(label));
                }
                if self.single {
                    ui.selectable_value(&mut self.mode, Mode::Choose, tr("展開先を選択"));
                }
            });
            if !self.single {
                ui.checkbox(&mut self.choose_destination, tr("共通の展開先を選択する"));
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("同じ名前がある場合"));
                ui.selectable_value(&mut self.collision, Collision::Number, tr("連番を付ける"));
                ui.selectable_value(&mut self.collision, Collision::Ask, tr("上書きを確認"));
                ui.selectable_value(&mut self.collision, Collision::Stop, tr("展開を中止"));
            });
            ui.weak(tr(if self.single {
                "空欄なら暗号化された書庫の展開時に入力を求めます。"
            } else {
                "共通のパスワードを入力するか、空欄にして暗号化された書庫ごとに指定します。"
            }));
        }
        ui.add(
            egui::TextEdit::singleline(&mut *self.password)
                .id(password_id)
                .password(true)
                .hint_text(tr("パスワード"))
                .desired_width(f32::INFINITY),
        );
        if pack {
            ui.add(
                egui::TextEdit::singleline(&mut *self.repeat)
                    .id(repeat_id)
                    .password(true)
                    .hint_text(tr("もう一度入力"))
                    .desired_width(f32::INFINITY),
            );
            if self.password != self.repeat {
                ui.colored_label(ui.visuals().error_fg_color, tr("パスワードが一致しません"));
            } else if self.password.chars().any(char::is_control) {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    tr("パスワードに制御文字は使用できません"),
                );
            } else if self.unicode_zip() {
                // パスワードを変換すると展開できなくなるので、必ず入力どおりに渡す。
                ui.checkbox(&mut self.allow_unicode_zip, tr("半角英数字・記号以外を含むZIPパスワードを使う（一部のアプリでは展開できません）"));
            } else {
                self.allow_unicode_zip = false;
            }
        }
    }

    #[cfg(feature = "egui")]
    pub fn show(&mut self, ui: &egui::Ui) -> Option<bool> {
        let mut answer = None;
        let password_id = egui::Id::unique("archive-password");
        let repeat_id = egui::Id::unique("archive-repeat");
        let pack = self.mode.packing();
        let dialog = egui::Modal::new(egui::Id::unique("archive-options")).show(ui.ctx(), |ui| {
            ui.set_width(480.);
            ui.spacing_mut().item_spacing = egui::vec2(8., 7.);
            ui.heading(tr(if pack {
                "圧縮の設定"
            } else {
                "パスワードを指定して展開"
            }));
            ui.separator();
            // 長い翻訳や小さなウィンドウでも、決定とキャンセルは表示したままにする。
            egui::ScrollArea::vertical()
                .id_salt("archive-options-body")
                .auto_shrink([false, true])
                .max_height((ui.ctx().content_rect().height() - 148.).max(80.))
                .show(ui, |ui| self.fields(ui, password_id, repeat_id));
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("キャンセル")).clicked() {
                    answer = Some(false);
                }
                let title = if pack { "圧縮" } else { "展開" };
                if ui
                    .add_enabled(self.valid(), egui::Button::new(tr(title)))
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

#[cfg(feature = "egui")]
fn choice(
    ui: &mut egui::Ui,
    label: &str,
    current: &mut u32,
    values: &[u32],
    default: &str,
    unit: &str,
) {
    let text = |v| {
        if v == 0 {
            tr(default).to_owned()
        } else {
            format!("{v}{unit}")
        }
    };
    ui.label(tr(label));
    egui::ComboBox::from_id_salt(label)
        .width(82.)
        .selected_text(text(*current))
        .show_ui(ui, |ui| {
            for &value in values {
                ui.selectable_value(current, value, text(value));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_warning_uses_resolved_settings_and_clears_on_mode_change() {
        let mut dialog = Options::new(Mode::Seven(5), true);
        dialog.resources = Some(Resources {
            threads: (0..=4).collect(),
            available: Some(2 * MIB),
            sampled: Instant::now(),
        });
        let warns = |o: &Options| o.notes(true).iter().any(|(_, warning)| *warning);
        assert!(warns(&dialog));
        dialog.level = 0;
        assert!(!warns(&dialog));
        dialog.level = 3;
        dialog.mode = Mode::Zip(3);
        assert!(!warns(&dialog));
    }

    #[cfg(feature = "egui")]
    #[test]
    fn compression_display_uses_the_writer_level_and_actual_threads() {
        for (index, expected) in [0, 1, 3, 3, 7, 9].into_iter().enumerate() {
            let mut dialog = Options::new(Mode::Zip(6), true);
            dialog.level = index;
            dialog.zip_threads = 2;
            // 7zから切り替えた場合にZIPへスレッド指定を持ち込まない。
            dialog.seven.threads = 3;
            assert!(dialog.effective_mode() == Mode::Zip(expected));
            let job = dialog.into_job().unwrap();
            assert!(job.mode == Mode::Zip(expected));
            assert_eq!(job.seven.threads, 0);
            assert_eq!(job.zip_threads, if index == 0 { 0 } else { 2 });
        }
        for (mode, index, threads, expected) in [
            (Mode::Zip(6), 3, 0, "Deflate レベル 3。"),
            (
                Mode::Seven(5),
                0,
                0,
                "無圧縮では辞書と圧縮用スレッドを使用しません。",
            ),
            (Mode::Seven(5), 3, 0, SEVEN_AUTO_HINT),
            (Mode::Seven(5), 3, 1, "圧縮用メモリの目安"),
        ] {
            let mut dialog = Options::new(mode, true);
            dialog.level = index;
            dialog.seven.threads = threads;
            let ctx = egui::Context::default();
            let mut draw = || {
                let mut frame = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(920., 860.),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        assert!(dialog.show(ui).is_none());
                    },
                );
                frame.textures_delta.clear();
                frame
            };
            draw();
            let frame = draw();
            let has = |label: &str| {
                frame.shapes.iter().any(|s| {
                    matches!(&s.shape,
                egui::Shape::Text(t) if t.galley.text().contains(label))
                })
            };
            assert!(has(expected), "{expected}");
            assert_eq!(has("圧縮用メモリの目安"), matches!(mode, Mode::Seven(_)));
            assert_eq!(
                has("自動では暗号化"),
                index > 0 && threads == 0 && matches!(mode, Mode::Seven(_))
            );
        }
    }

    #[cfg(feature = "egui")]
    #[test]
    fn compression_dialog_translates_options_and_input_errors() {
        let ctx = egui::Context::default();
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let mut dialog = Options::new(Mode::Seven(5), true);
                dialog.name = "NUL".into();
                dialog.password.push_str("private-test-value");
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(980., 840.),
                    )),
                    ..Default::default()
                };
                let mut draw = |ui: &mut egui::Ui| {
                    assert!(dialog.show(ui).is_none());
                };
                ctx.run_ui(input.clone(), &mut draw).textures_delta.clear();
                let mut frame = ctx.run_ui(input, draw);
                frame.textures_delta.clear();
                let labels = frame
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Text(t) => Some(t.galley.text()),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                for key in [
                    "圧縮レベル",
                    "分割サイズ",
                    "スレッド",
                    "Windowsの予約名は使用できません",
                    "パスワードが一致しません",
                ] {
                    if language != crate::language::Language::default() {
                        assert_ne!(tr(key), key);
                    }
                    assert!(labels.contains(&tr(key)), "{} {key}", language.code());
                }
                assert!(
                    labels
                        .iter()
                        .all(|label| !label.contains("private-test-value"))
                );
                assert!(dialog.into_job().is_none());
            });
        }
    }

    #[test]
    fn wpf_archive_default_names_prefill_the_dialog_and_allow_custom_names() {
        let file = std::path::Path::new(r"C:\資料.2026\集計.xlsx");
        let single = Options::new(Mode::Zip(6), true).with_default_name(file);
        assert_eq!(single.name, "集計.xlsx");
        let mut many =
            Options::new(Mode::Seven(5), false).with_default_name(file.parent().unwrap());
        assert_eq!(many.name, "資料.2026");
        many.name = "手動で指定".into();
        assert_eq!(many.into_job().unwrap().stem, Some("手動で指定".into()));
        let extract = Options::new(Mode::Extract, true).with_default_name(file);
        assert!(extract.name.is_empty());
    }

    #[test]
    fn compression_checks_utf16_length_with_extension_and_first_volume() {
        // 絵文字は UTF-16 で 2 単位。入力欄の文字数ではなく出力名を基準にする。
        for (mode, split, limit) in [
            (Mode::Zip(6), 0, 251),
            (Mode::Seven(5), 0, 252),
            (Mode::Zip(6), 10, 247),
            (Mode::Seven(5), 10, 248),
        ] {
            let mut options = Options::new(mode, true);
            options.split = split;
            options.name = format!("{}📁", "あ".repeat(limit - 2));
            assert!(options.valid());
            options.name.push('a');
            assert!(!options.valid());
            assert!(options.into_job().is_none());
        }
    }

    #[test]
    fn changing_format_split_or_reverting_to_automatic_name_rechecks_the_limit() {
        let source = std::path::PathBuf::from("あ".repeat(252));
        let mut options = Options::new(Mode::Zip(6), true).with_default_name(&source);
        assert!(!options.valid());
        options.mode = Mode::Seven(5);
        assert!(options.valid());
        options.split = 10;
        assert!(!options.valid());
        options.name = "資料".into();
        assert!(options.valid());
        options.name.clear();
        assert!(!options.valid());
    }

    #[test]
    fn encrypted_thread_preview_caps_the_job_and_small_inputs_reduce_it() -> std::io::Result<()> {
        let mut dialog = Options::new(Mode::Seven(5), true);
        dialog.level = 1;
        dialog.password.push_str("テスト用");
        dialog.repeat.push_str("テスト用");
        dialog.resources = Some(Resources {
            threads: (0..=3).collect(),
            sampled: Instant::now(),
            available: Some(u64::MAX),
        });
        let job = dialog.into_job().unwrap();
        assert_eq!(job.compression_threads(), Some(3));
        let dir = tempfile::tempdir()?;
        let tiny = dir.path().join("小さい.txt");
        std::fs::write(&tiny, "sample")?;
        job.process(vec![tiny])?;
        assert_eq!(job.compression_threads(), Some(1));
        Ok(())
    }

    #[test]
    fn dialog_preserves_custom_7z_threads_and_the_matching_memory_estimate() {
        let mut options = Options::new(Mode::Seven(5), true);
        options.level = 4;
        options.seven.threads = 3;
        options.seven.dictionary = 4;
        let estimate = options
            .seven
            .estimated_bytes(SEVEN_LEVELS[options.level], false);
        let job = options.into_job().unwrap();
        assert!(job.mode == Mode::Seven(7));
        assert_eq!(job.seven.threads, 3);
        assert_eq!(job.seven.estimated_bytes(7, false), estimate);
    }

    #[test]
    fn multiple_extraction_keeps_destination_and_collision_policy() {
        for collision in [Collision::Number, Collision::Stop, Collision::Ask] {
            let mut options = Options::new(Mode::Smart, false);
            options.choose_destination = true;
            options.collision = collision;
            options.password.push_str("共通");
            let job = options.into_job().unwrap();
            assert!(job.mode == Mode::Smart);
            assert!(job.extraction.choose_destination);
            assert_eq!(job.extraction.collision, Some(collision));
            assert_eq!(job.password.as_str(), "共通");
        }
    }

    #[test]
    fn zip_password_defaults_to_wpf_and_unicode_remains_available_by_choice() {
        for (mode, password, opt_in, allowed) in [
            (Mode::Zip(6), "", false, true),
            (Mode::Zip(6), "a b~!", false, true),
            (Mode::Zip(6), "確認📁", false, false),
            (Mode::Zip(6), "確認📁", true, true),
            (Mode::Zip(6), "a\nb", true, false),
            (Mode::Seven(5), "確認📁", false, true),
            (Mode::Extract, "確認📁", false, true),
        ] {
            let mut options = Options::new(mode, true);
            options.allow_unicode_zip = opt_in;
            options.password.push_str(password);
            options.repeat.push_str(password);
            let job = options.into_job();
            assert_eq!(job.is_some(), allowed);
            if let Some(job) = job {
                assert_eq!(job.password.as_str(), password);
            }
        }
    }

    #[test]
    fn password_must_match_before_starting_a_writer() {
        let mut options = Options::new(Mode::Seven(5), true);
        options.password.push_str("テスト");
        assert!(options.into_job().is_none());
    }
}
