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
    tags: tags::Dialog,
}

impl Dialog {
    pub fn help(draft: Preferences, design: crate::background::Design) -> Self {
        Self {
            draft,
            design,
            section: 6,
            tags: Default::default(),
            picker: Default::default(),
        }
    }
    pub fn new(draft: Preferences, design: crate::background::Design) -> Self {
        Self {
            draft,
            design,
            section: 0,
            tags: Default::default(),
            picker: Default::default(),
        }
    }
    pub fn show(
        &mut self,
        ui: &Ui,
        tags: &std::sync::Arc<crate::tags::Tags>,
        out: &mut Vec<Message>,
    ) -> bool {
        let dark = match self.draft.theme {
            ThemePreference::Light => false,
            ThemePreference::Dark => true,
            ThemePreference::System => ui
                .ctx()
                .system_theme()
                .map_or(ui.visuals().dark_mode, |t| t == egui::Theme::Dark),
        };
        let p = Palette::themed(dark, self.draft.scheme);
        let id = Id::unique("settings");
        let frame = egui::Frame::NONE
            .fill(p.bar)
            .corner_radius(9)
            .stroke((1., p.stroke))
            .shadow(ui.visuals().window_shadow);
        let response = egui::Modal::new(id)
            .frame(frame)
            .area(egui::Modal::default_area(id).fade_in(false))
            .backdrop_color(Color::from_black_alpha(60))
            .show(ui.ctx(), |ui| self.body(ui, tags, out, p, dark));
        response.inner || response.should_close()
    }

    fn body(
        &mut self,
        ui: &mut Ui,
        tags: &std::sync::Arc<crate::tags::Tags>,
        out: &mut Vec<Message>,
        p: Palette,
        dark: bool,
    ) -> bool {
        let mut close = false;
        // ヘッダー・フッターも含め、保存前の配色をこの画面だけに反映する。
        if ui.visuals().dark_mode != dark {
            *ui.visuals_mut() = if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
        }
        p.style(ui.style_mut());
        let size = (ui.ctx().content_rect().size() - vec2(44., 44.))
            .min(vec2(1170., 900.))
            .max(vec2(520., 325.));
        let (_, area) = ui.allocate_space(size);
        let pages = [
            ('\u{e713}', "全般"),
            ('\u{e790}', "外観"),
            ('\u{e8a5}', "一覧とタブ"),
            ('\u{e80f}', "ホーム"),
            ('\u{e712}', "右クリックメニュー"),
            ('\u{e8ec}', "タグ"),
            ('\u{e8a5}', "操作ガイド"),
            ('\u{e81c}', "更新履歴"),
            ('\u{e946}', "Fast Explorer について"),
        ];
        let w = (size.x * 0.225).clamp(186., 248.);
        let head = strip(area, area.top(), 48.);
        glyph(
            ui,
            rect(head.left() + 8., head.top(), 32., 48.),
            '\u{e8b7}',
            p.text,
            15.,
        );
        label(ui, head.with_min_x(head.left() + 46.), "設定", p.text, 13.);
        close |= tool(
            ui,
            p,
            rect(head.right() - 46., head.top() + 3., 42., 34.),
            '\u{e8bb}',
            "閉じる",
            true,
        );
        let panel = area.with_min_x(area.left() + w).with_min_y(head.bottom());
        ui.painter().rect_filled(
            panel,
            egui::CornerRadius {
                se: 8,
                ..Default::default()
            },
            p.list,
        );
        ui.painter()
            .vline(panel.left(), panel.y_range(), (1., p.stroke));
        let nav = area
            .with_min_y(head.bottom() + 5.)
            .with_max_x(panel.left())
            .shrink2(vec2(4., 0.));
        ScrollArea::vertical().id_salt("settings-pages").show(
            &mut child(ui, nav, "settings-nav"),
            |ui| {
                for (i, &(icon, text)) in pages.iter().enumerate() {
                    let (r, b) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::click());
                    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
                    if b.clicked() {
                        self.section = i;
                    }
                    if self.section == i || b.hovered() {
                        ui.painter().rect_filled(
                            r.shrink2(vec2(0., 1.)),
                            5,
                            if self.section == i {
                                p.selection
                            } else {
                                p.hover
                            },
                        );
                    }
                    if self.section == i {
                        ui.painter().rect_filled(
                            rect(r.left(), r.center().y - 8., 3., 16.),
                            2,
                            p.accent,
                        );
                    }
                    glyph(
                        ui,
                        rect(r.left() + 8., r.top(), 24., 40.),
                        icon,
                        p.text,
                        15.,
                    );
                    label(ui, r.with_min_x(r.left() + 39.), text, p.text, 13.);
                }
            },
        );
        let body = panel.shrink2(vec2(24., 0.));
        let title = strip(body, body.top() + 9., 53.);
        let section = self.section;
        ui.painter().text(
            title.left_center(),
            Align2::LEFT_CENTER,
            pages[section].1,
            FontId::proportional(21.),
            p.text,
        );
        ui.painter()
            .hline(body.x_range(), title.bottom(), (1., p.stroke));
        let footer = strip(panel, panel.bottom() - 58., 58.);
        let content = body
            .with_min_y(title.bottom() + 14.)
            .with_max_y(footer.top() - 9.);
        let mut page = child(ui, content, "settings-content");
        page.spacing_mut().item_spacing = vec2(9., 9.);
        page.spacing_mut().interact_size.y = 28.;
        page.spacing_mut().button_padding = vec2(10., 5.);
        ScrollArea::vertical()
            .id_salt(("settings-page", section))
            .auto_shrink([false, false])
            .show(&mut page, |ui| {
                ui.set_width((ui.available_width() - 5.).max(1.));
                ui.push_id(section, |ui| self.render_section(ui, tags, out, p));
            });
        ui.painter()
            .hline(footer.x_range(), footer.top(), (1., p.stroke));
        let y = footer.top() + 12.;
        let button = |x, w| rect(x, y, w, 34.);
        if ui
            .place(
                button(body.left(), 125.),
                egui::Button::new(egui::RichText::new("既定値に戻す").color(p.text)).fill(p.bar),
            )
            .clicked()
        {
            self.draft = Preferences::default();
            self.design = Default::default();
        }
        if ui
            .place(
                button(body.right() - 204., 94.),
                egui::Button::new(egui::RichText::new("保存").color(if dark {
                    Color::BLACK
                } else {
                    Color::WHITE
                }))
                .fill(p.accent),
            )
            .clicked()
        {
            out.push(Message::Preferences(self.draft, self.design.clone()));
            close = true;
        }
        close |= ui
            .place(
                button(body.right() - 100., 100.),
                egui::Button::new(egui::RichText::new("キャンセル").color(p.text)).fill(p.bar),
            )
            .clicked();
        close
    }

    fn render_section(
        &mut self,
        ui: &mut Ui,
        tags: &std::sync::Arc<crate::tags::Tags>,
        out: &mut Vec<Message>,
        p: Palette,
    ) {
        match self.section {
            0 => {
                heading(ui, "高速な再起動");
                toggle(
                    ui,
                    p,
                    &mut self.draft.resident,
                    "閉じた後もバックグラウンドで待機する",
                );
                ui.colored_label(p.muted,"タブとウィンドウを保持して次回の起動を速くします。待機中もメモリを使用します。通知領域から完全に終了できます。");
                rule(ui);
                use crate::preferences::BackgroundRefresh::*;
                heading(ui, "非表示タブの自動更新");
                let policy = &mut self.draft.refresh;
                ui.radio_value(&mut policy.mode, AlwaysUpdate, "常に更新する");
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut policy.mode, WhenManyTabs, "タブの合計が");
                    ui.add_enabled(
                        policy.mode == WhenManyTabs,
                        egui::DragValue::new(&mut policy.threshold).range(2..=100),
                    );
                    ui.label("枚以上のときに停止する");
                });
                ui.radio_value(&mut policy.mode, AlwaysPause, "常に停止する");
                ui.colored_label(
                    p.muted,
                    "停止中の変更はタブを再表示したときに読み込みます。",
                );
                rule(ui);
                heading(ui, "サイドバー");
                toggle(
                    ui,
                    p,
                    &mut self.draft.toggle_blank,
                    "余白をクリックしてサイドバーを開閉する",
                );
                rule(ui);
                heading(ui, "マウス");
                toggle(
                    ui,
                    p,
                    &mut self.draft.mouse_history,
                    "戻るボタンでフォルダーの履歴を戻る",
                );
                ui.colored_label(
                    p.muted,
                    "オフの場合は親フォルダーへ移動します。進むボタンは履歴を進みます。",
                );
                rule(ui);
                heading(ui, "タッチパッド");
                toggle(ui, p, &mut self.draft.swipe, "2本指スワイプで戻る・進む");
                ui.colored_label(p.muted,"Windows 11 24H2以降の高精度タッチパッドで、右にスワイプすると戻り、左にスワイプすると進みます。");
            }
            1 => {
                appearance(ui, &mut self.draft, p);
                toggle(
                    ui,
                    p,
                    &mut self.design.border,
                    "複数のウィンドウを開いたときに識別枠を表示",
                );
                self.design.edit(ui, &mut self.picker);
            }
            2 => list_settings(ui, &mut self.draft),
            3 => {
                heading(ui, "ホームに表示する");
                for (hidden, name) in [
                    (&mut self.draft.hide_quick, "クイック アクセス"),
                    (&mut self.draft.hide_pc, "PC"),
                    (&mut self.draft.hide_network, "ネットワークの場所"),
                    (&mut self.draft.hide_recent, "最近使用したファイル"),
                ] {
                    let mut show = !*hidden;
                    toggle(ui, p, &mut show, name);
                    *hidden = !show;
                }
                rule(ui);
                heading(ui, "最近使用したファイル");
                toggle(
                    ui,
                    p,
                    &mut self.draft.hide_windows_history,
                    "アプリ内の履歴に限定する",
                );
            }
            4 => menu_settings(ui, &mut self.draft),
            5 => {
                self.tags.content(ui, tags, out, true);
            }
            6 => guide(ui),
            7 => history(ui, p),
            _ => {
                ui.heading(concat!("Fast Explorer  ", env!("CARGO_PKG_VERSION")));
                ui.label("Rust 版  /  Windows 11");
            }
        }
    }
}

fn rule(ui: &mut Ui) {
    ui.add_space(7.);
    ui.separator();
    ui.add_space(5.);
}
fn heading(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).strong().size(15.));
}
fn toggle(ui: &mut Ui, p: Palette, on: &mut bool, text: &str) {
    let (r, mut b) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::click());
    if b.clicked() {
        *on = !*on;
        b.mark_changed();
    }
    b.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, text));
    let track = rect(r.left(), r.center().y - 10., 40., 20.);
    let (fill, thumb) = if *on {
        (
            p.accent,
            if ui.visuals().dark_mode {
                Color::BLACK
            } else {
                Color::WHITE
            },
        )
    } else {
        (if b.hovered() { p.hover } else { p.header }, p.muted)
    };
    ui.painter().rect_filled(track, 10, fill);
    if !*on {
        ui.painter()
            .rect_stroke(track, 10, (1., p.muted), egui::StrokeKind::Inside);
    }
    ui.painter().circle_filled(
        pos2(track.left() + if *on { 29. } else { 11. }, track.center().y),
        if b.hovered() { 6.8 } else { 6. },
        thumb,
    );
    label(ui, r.with_min_x(track.right() + 9.), text, p.text, 14.);
}

fn appearance(ui: &mut Ui, draft: &mut Preferences, p: Palette) {
    heading(ui, "テーマ");
    for (value, label) in [
        (ThemePreference::System, "システムに合わせる"),
        (ThemePreference::Light, "ライト"),
        (ThemePreference::Dark, "ダーク"),
    ] {
        ui.radio_value(&mut draft.theme, value, label);
    }
    rule(ui);
    heading(ui, "テーマカラー");
    ui.colored_label(
        p.muted,
        format!(
            "ライトテーマで使う色を選択してください。現在の選択は「{}」です。",
            draft.scheme.name
        ),
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        for &scheme in crate::preferences::colors::COLORS {
            let (r, b) = ui.allocate_exact_size(vec2(40., 40.), Sense::click());
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, scheme.name));
            ui.painter().rect_filled(r, 5, scheme.main);
            ui.painter().rect_stroke(
                r,
                5,
                (
                    if b.hovered() { 2. } else { 1. },
                    Color::from_black_alpha(120),
                ),
                egui::StrokeKind::Inside,
            );
            if draft.scheme == scheme {
                ui.painter()
                    .circle_filled(r.center(), 12., Color::from_black_alpha(144));
                glyph(ui, r, '\u{e73e}', Color::WHITE, 14.);
            }
            if b.on_hover_text(scheme.name).clicked() {
                draft.scheme = scheme;
            }
        }
    });
    rule(ui);
    let mut visible = !draft.hide_command;
    toggle(ui, p, &mut visible, "タイトルバーにコマンド入力欄を表示");
    draft.hide_command = !visible;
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

    rule(ui);
    heading(ui, "フォルダーの並び順");
    ui.radio_value(
        &mut draft.explorer_order,
        false,
        "常にフォルダーを先頭に表示（既定）",
    );
    ui.radio_value(
        &mut draft.explorer_order,
        true,
        "エクスプローラーと同じ順序にする",
    );
    ui.weak(if draft.explorer_order {
        "昇順ではフォルダーを先頭、降順ではファイルを先頭に表示します。"
    } else {
        "昇順・降順に関係なく、フォルダーを先頭に表示します。"
    });
    rule(ui);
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

// Rust版で利用できるようになった機能を、追加した日ごとにまとめる。
fn history(ui: &mut Ui, p: Palette) {
    ui.colored_label(p.muted, "Fast Explorer  /  Rust 版の主な変更");
    for (date, title, notes) in [
        (
            "2026年12月27日",
            "タブと設定",
            &[
                "タイトルバーの矢印で、左右のペインごとにタブの選択履歴を移動できます。時計ボタンから閉じたタブを復元できます。",
                "縦タブと横タブ、タブグループ、左右分割、前回のタブの復元に対応しました。",
                "設定と右クリックメニューにテーマを反映しました。設定の「タグ」でタグを直接管理できます。",
                "一覧の表示形式、フォルダーの並び順、背景画像を選べます。ZIPの圧縮・展開に対応しました。",
            ][..],
        ),
        (
            "2026年12月26日",
            "ファイル一覧の操作",
            &[
                "矩形選択、名前の先頭一致検索、拡大・縮小、フォルダーごとの列幅の保存に対応しました。",
            ][..],
        ),
        (
            "2026年12月23日",
            "一覧内での名前変更",
            &[
                "F2を押すと名前の位置で編集できます。タブごとの絞り込みと、閉じたタブの復元を追加しました。",
            ][..],
        ),
        (
            "2026年11月29日",
            "Rust版の試作開始",
            &[
                "パンくずでの移動、一覧の余白のダブルクリックによる親フォルダーへの移動を追加しました。",
            ][..],
        ),
    ] {
        rule(ui);
        ui.colored_label(p.muted, date);
        heading(ui, title);
        for note in notes {
            ui.label(*note);
        }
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
