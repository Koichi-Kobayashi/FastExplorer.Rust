//! 保存を押すまでは一時的な設定だけを変更する。
use super::*;
use crate::preferences::{Density, Preferences};
use egui::ThemePreference;

#[derive(Default)]
pub struct Dialog {
    pub draft: Preferences,
    design: crate::background::Design,
    picker: crate::background::Picker,
    section: usize,
}

impl Dialog {
    pub fn help(draft: Preferences, design: crate::background::Design) -> Self {
        Self {
            draft,
            design,
            section: 6,
            picker: Default::default(),
        }
    }
    pub fn new(draft: Preferences, design: crate::background::Design) -> Self {
        Self {
            draft,
            design,
            section: 0,
            picker: Default::default(),
        }
    }
    pub fn show(&mut self, ui: &Ui, out: &mut Vec<Message>) -> bool {
        let mut close = false;
        let response = egui::Modal::new(Id::unique("settings")).show(ui.ctx(), |ui| {
            let size = ui.ctx().content_rect().size();
            ui.set_width((size.x - 54.0).clamp(480.0, 760.0));
            ui.spacing_mut().item_spacing = vec2(10.0, 9.0);
            ui.heading("設定");
            ui.separator();
            let pages = [
                "全般",
                "外観",
                "一覧とタブ",
                "ホーム",
                "右クリックメニュー",
                "タグ",
                "操作ガイド",
                "Fast Explorer について",
            ];
            let height = (size.y - 165.0).clamp(210.0, 380.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_height(height);
                    ui.set_width(183.0);
                    for (index, title) in pages.iter().enumerate() {
                        if ui
                            .add_sized(
                                [183.0, 32.0],
                                egui::Button::selectable(index == self.section, *title),
                            )
                            .clicked()
                        {
                            self.section = index;
                        }
                    }
                });
                let (_, line) = ui.allocate_space(vec2(1.0, height));
                ui.painter().vline(
                    line.left(),
                    line.y_range(),
                    ui.visuals().widgets.noninteractive.bg_stroke,
                );
                ui.vertical(|ui| {
                    ui.set_min_height(height);
                    ui.strong(pages[self.section]);
                    ui.separator();
                    ScrollArea::vertical()
                        .id_salt(self.section)
                        .max_height(height - 46.0)
                        .show(ui, |ui| match self.section {
                            0 => {
                                ui.strong("起動と終了");
                                ui.checkbox(
                                    &mut self.draft.resident,
                                    "ウィンドウを閉じたときにタスクトレイに常駐する",
                                );
                                ui.weak("トレイのアイコンをクリックして再表示、右クリックで終了できます。");
                                ui.separator();
                                ui.strong("ナビゲーション");
                                ui.checkbox(
                                    &mut self.draft.swipe,
                                    "タッチパッドの2本指スワイプで戻る・進む",
                                );
                                ui.weak("Windows 11 24H2以降の高精度タッチパッドで、右にスワイプすると戻ります。");
                                ui.checkbox(
                                    &mut self.draft.toggle_blank,
                                    "サイドバーの余白をクリックして開閉する",
                                );
                            }
                            1 => {
                                appearance(ui, &mut self.draft);
                                self.design.edit(ui,&mut self.picker);
                            }
                            2 => list_settings(ui, &mut self.draft),
                            3 => {
                                ui.checkbox(
                                    &mut self.draft.hide_windows_history,
                                    "最近使用したファイルをアプリ内の履歴に限定",
                                );
                            }
                            4 => menu_settings(ui, &mut self.draft),
                            5 => {
                                ui.label("タグ名や色を変更し、タグ付きの項目を検索できます。");
                                if ui.button("タグの管理…").clicked() {
                                    out.push(Message::ShowTags);
                                }
                            }
                            6 => guide(ui),
                            _ => {
                                ui.label(concat!("Fast Explorer  ", env!("CARGO_PKG_VERSION")));
                                ui.label("Rust 版  /  Windows 11");
                            }
                        });
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("保存").clicked() {
                    out.push(Message::Preferences(self.draft,self.design.clone()));
                    close = true;
                }
                if ui.button("キャンセル").clicked() {
                    close = true
                }
                if ui.button("既定値に戻す").clicked() {
                    self.draft = Preferences::default();
                    self.design = Default::default();
                    self.section = 0;
                }
            });
        });
        close || response.should_close()
    }
}

fn appearance(ui: &mut Ui, draft: &mut Preferences) {
    let mut visible = !draft.hide_command;
    ui.checkbox(&mut visible, "縦タブの上部にコマンドバーを表示");
    draft.hide_command = !visible;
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

    ui.add_space(6.0);
    ui.strong("テーマカラー（ライト）");
    ui.label(draft.scheme.name);
    for row in crate::preferences::colors::COLORS.chunks(10) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for &scheme in row {
                let (r, b) = ui.allocate_exact_size(vec2(29.0, 29.0), Sense::click());
                b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, scheme.name));
                ui.painter().rect_filled(r, 6, scheme.main);
                if draft.scheme == scheme {
                    ui.painter().rect_stroke(
                        r,
                        6,
                        (2.0, Color::from_rgb(0, 94, 164)),
                        egui::StrokeKind::Inside,
                    );
                    glyph(ui, r, '\u{e73e}', Color::BLACK, 14.0);
                }
                if b.on_hover_text(scheme.name).clicked() {
                    draft.scheme = scheme;
                }
            }
        });
    }
}

fn list_settings(ui: &mut Ui, draft: &mut Preferences) {
    ui.collapsing("操作バーのボタンをカスタマイズ", |ui| {
        ui.weak("チェックを外した操作や、幅に収まらない操作は「…」に入ります。");
        let buttons = &mut draft.toolbar.0;
        let total = buttons.len();
        let mut change = None;
        for (i, (b, on)) in buttons.iter_mut().enumerate() {
            ui.push_id(*b as u8, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(i > 0, egui::Button::new("↑"))
                        .on_hover_text("左へ移動")
                        .clicked()
                    {
                        change = Some((i, i - 1));
                    }
                    if ui
                        .add_enabled(i + 1 < total, egui::Button::new("↓"))
                        .on_hover_text("右へ移動")
                        .clicked()
                    {
                        change = Some((i, i + 1));
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(18., 20.), Sense::hover());
                    glyph(ui, r, b.icon(), ui.visuals().text_color(), 15.);
                    ui.checkbox(on, b.label());
                });
            });
        }
        if let Some((a, b)) = change {
            buttons.swap(a, b);
        }
        if ui.button("操作バーを既定に戻す").clicked() {
            draft.toolbar = Default::default();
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

    ui.strong("選択する列");
    ui.horizontal(|ui| {
        ui.radio_value(&mut draft.full_row, false, "先頭列のみ");
        ui.radio_value(&mut draft.full_row, true, "行全体");
    });
    ui.label("行全体を選ぶと、サイズや日時の列でも項目を開いたりドラッグしたりできます。");
    ui.strong("日時の表示形式");
    ui.horizontal(|ui| {
        use crate::dates::Format::*;
        for (mode, label) in [
            (App, "アプリ"),
            (System, "システム"),
            (Universal, "汎用（秒付き）"),
        ] {
            ui.radio_value(&mut draft.dates, mode, label);
        }
    });
    ui.strong("縦タブ");
    ui.checkbox(
        &mut draft.after_selected,
        "新規タブを選択中のタブの直後に追加",
    );
}

fn menu_settings(ui: &mut Ui, draft: &mut Preferences) {
    use crate::preferences::menu::Item;
    let mut classic = !draft.hide_legacy;
    if ui
        .checkbox(&mut classic, "従来のWindowsメニューを表示")
        .changed()
    {
        draft.hide_legacy = !classic;
    }
    ui.separator();
    ui.strong("よく使う操作");
    ui.label("右クリックした場所で使える操作だけを表示します。");
    let current = draft.menu;
    egui::ComboBox::from_id_salt("add-menu")
        .selected_text("操作を追加…")
        .width(240.0)
        .show_ui(ui, |ui| {
            for &item in Item::ALL {
                if !current.items().any(|i| i == item)
                    && ui.selectable_label(false, item.title()).clicked()
                {
                    draft.menu.add(item);
                }
            }
        });
    for (index, item) in current.items().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized([210.0, 26.0], egui::Label::new(item.title()));
            if ui
                .add_enabled(index > 0, egui::Button::new("上へ"))
                .clicked()
            {
                draft.menu.move_up(index);
            }
            if ui
                .add_enabled(
                    index + 1 < current.items().count(),
                    egui::Button::new("下へ"),
                )
                .clicked()
            {
                draft.menu.move_up(index + 1);
            }
            if ui.button("外す").clicked() {
                draft.menu.remove(index);
            }
        });
    }
}

fn guide(ui: &mut Ui) {
    crate::app::commands::guide(ui);
    ui.separator();
    ui.strong("タブと移動");
    ui.label("Ctrl+T  新しいタブ　　Ctrl+W  タブを閉じる");
    ui.label("Ctrl+Shift+T  閉じたタブを復元　　Ctrl+Tab  次のタブ");
    ui.label("Ctrl+L  パスを編集　　Alt+↑  親フォルダー　　F5  更新");
    ui.label("タブの右クリックでロック・複製。縦タブでは上下キーで選択。");
    ui.strong("一覧");
    ui.label("名前の先頭を入力して検索。Ctrl+F で絞り込み、Esc で解除。");
    ui.label("F2  名前変更　　Ctrl+N  フォルダー作成　　Delete  ごみ箱へ");
    ui.label("Ctrl+Z  名前変更・移動の取り消し　　Ctrl+Y  やり直し");
    ui.label("Ctrl+ホイール  拡大・縮小　　Ctrl+0  標準倍率に戻す");
    ui.label("名前列からドラッグで転送。Ctrlでコピー、Shiftで移動。");
}
