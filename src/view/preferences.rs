//! 保存を押すまでは一時的な設定だけを変更する。
use super::*;
use crate::preferences::{Density, Preferences};
use egui::ThemePreference;

#[derive(Default)]
pub struct Dialog {
    pub draft: Preferences,
    guide: bool,
}

impl Dialog {
    pub fn new(draft: Preferences) -> Self {
        Self {
            draft,
            guide: false,
        }
    }
    pub fn show(&mut self, ui: &Ui, out: &mut Vec<Message>) -> bool {
        let mut close = false;
        let response = egui::Modal::new(Id::unique("settings")).show(ui.ctx(), |ui| {
            ui.set_width(496.0);
            ui.spacing_mut().item_spacing = vec2(10.0, 9.0);
            ui.horizontal(|ui| {
                ui.heading("設定");
                ui.selectable_value(&mut self.guide, false, "外観と操作");
                ui.selectable_value(&mut self.guide, true, "操作ガイド");
            });
            ui.separator();
            ScrollArea::vertical().max_height(265.0).show(ui, |ui| {
                if self.guide {
                    ui.strong("タブと移動");
                    ui.label("Ctrl+T  新しいタブ　　Ctrl+W  タブを閉じる");
                    ui.label("Ctrl+Shift+T  閉じたタブを復元　　Ctrl+Tab  次のタブ");
                    ui.label("Ctrl+L  パスを編集　　Alt+↑  親フォルダー　　F5  更新");
                    ui.label("タブの右クリックでロック・複製。縦タブでは上下キーで選択。");
                    ui.strong("一覧");
                    ui.label("名前の先頭を入力して検索。Ctrl+F で絞り込み、Esc で解除。");
                    ui.label("F2  名前変更　　Ctrl+N  フォルダー作成　　Delete  ごみ箱へ");
                    ui.label("Ctrl+ホイール  拡大・縮小　　Ctrl+0  標準倍率に戻す");
                    ui.label("名前列からドラッグで転送。Ctrlでコピー、Shiftで移動。");
                    return;
                }
                let draft = &mut self.draft;
                ui.strong("テーマ");
                ui.horizontal(|ui| {
                    for (value, label) in [
                        (ThemePreference::System, "システムに合わせる"),
                        (ThemePreference::Light, "ライト"),
                        (ThemePreference::Dark, "ダーク"),
                    ] {
                        ui.radio_value(&mut draft.theme, value, label);
                    }
                });
                ui.strong("詳細一覧");
                ui.horizontal(|ui| {
                    for (value, label) in [
                        (Density::Compact, "コンパクト"),
                        (Density::Standard, "標準"),
                        (Density::Comfortable, "ゆったり"),
                    ] {
                        ui.radio_value(&mut draft.density, value, label);
                    }
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut draft.horizontal_lines, "横罫線を表示");
                    ui.checkbox(&mut draft.vertical_lines, "縦罫線を表示");
                });
                ui.strong("タブとホーム");
                ui.checkbox(
                    &mut draft.after_selected,
                    "縦タブの新規タブを選択中のタブの直後に追加",
                );
                ui.checkbox(
                    &mut draft.hide_windows_history,
                    "最近使用したファイルをアプリ内の履歴に限定",
                );
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("保存").clicked() {
                    out.push(Message::Preferences(self.draft));
                    close = true;
                }
                if ui.button("キャンセル").clicked() {
                    close = true
                }
                if ui.button("既定値に戻す").clicked() {
                    self.draft = Preferences::default();
                    self.guide = false;
                }
            });
        });
        close || response.should_close()
    }
}
