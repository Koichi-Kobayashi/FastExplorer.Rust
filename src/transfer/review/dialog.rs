//! 同名ファイルの選択画面。単一なら結果を並べ、複数なら各行の右端で処理を選ぶ。
use super::*;
use egui::{Align, Button, Label, Layout, RichText, UiBuilder, vec2};

const OPTIONS: [(Choice, &str, &str); 3] = [
    (Choice::Replace, "置換", "元のファイルで上書き"),
    (Choice::Skip, "スキップ", "既存のファイルを残す"),
    (Choice::Both, "両方保持", "別名で追加"),
];

const ROW: f32 = 126.;
const PANEL_HEIGHT: f32 = 82.;

impl Review {
    pub fn show(&mut self, ui: &Ui, out: &mut Vec<Message>, icons: &mut crate::app::IconCache) {
        if !self.acknowledged && self.plan.has_notice() {
            self.show_notice(ui, out);
            return;
        }
        if let Some(index) = self.inspecting {
            if self.show_comparison(ui, index) {
                self.inspecting = None;
            }
            return;
        }
        let response = egui::Modal::new(egui::Id::unique("transfer-conflicts"))
            .frame(
                egui::Frame::popup(ui.style())
                    .inner_margin(20)
                    .corner_radius(10),
            )
            .show(ui.ctx(), |ui| {
                let size = ui.ctx().content_rect().size();
                let single = self.choices.len() == 1;
                ui.set_width((size.x - 76.).clamp(430., if single { 660. } else { 880. }));
                ui.spacing_mut().item_spacing = vec2(10., 8.);
                let title = summary(self.choices.len(), self.plan.layout.delegated().len() != 0);
                ui.label(RichText::new(title).size(19.).strong());
                let verb = match self.plan.routing.mode {
                    Mode::Move => tr("移動先"),
                    Mode::Copy => tr("コピー先"),
                    Mode::Mixed { .. } => tr("転送先"),
                };
                ui.horizontal(|ui| {
                    let (_, icon) = ui.allocate_space(vec2(18., 18.));
                    crate::view::glyph(ui, icon, '\u{e8b7}', ui.visuals().hyperlink_color, 16.);
                    ui.weak(verb);
                    let path = self.plan.destination.to_string_lossy();
                    ui.add(Label::new(path.as_ref()).truncate())
                        .on_hover_text(path.as_ref());
                });
                ui.separator();
                if !single {
                    self.bulk(ui);
                }
                // 1件でもパスを展開できる。追加の行も仮想化し、フッターは常に残す。
                let room = size.y - (ui.next_widget_position().y - ui.max_rect().top());
                let height = (room - if single { 233. } else { 156. }).clamp(ROW, 520.);
                self.list(ui, icons, height, single);
                if single {
                    let before = self.choices[0];
                    single_actions(ui, &self.plan.conflicts[0], &mut self.choices[0]);
                    self.update_pending(0, before);
                }
                ui.separator();
                self.footer(ui, single)
            });
        if response.should_close() || response.inner == Some(false) {
            out.clear();
            out.push(Message::ResolveTransfer(false));
        } else if response.inner == Some(true) {
            out.push(Message::ResolveTransfer(true));
        }
    }

    fn bulk(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let width = menu_width(ui.available_width());
            let left = ui.available_width() - width - ui.spacing().item_spacing.x;
            ui.allocate_ui_with_layout(
                vec2(left, 32.),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.set_min_width(left);
                    ui.add(Label::new(RichText::new(tr("すべてに適用")).strong()).truncate());
                },
            );
            if let Some(action) = menu(ui, width, None) {
                self.choices.fill(action);
                self.pending = if action == Choice::Pending {
                    self.choices.len()
                } else {
                    0
                };
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, icons: &mut crate::app::IconCache, height: f32, single: bool) {
        let clock = crate::dates::Clock::new(crate::dates::Format::Universal);
        let expanded = self.expanded;
        let count = self.choices.len() + usize::from(expanded.is_some());
        crate::view::ScrollArea::vertical()
            .id_salt("transfer-list")
            .max_height(height)
            .show_rows(ui, ROW, count, |ui, rows| {
                for pos in rows {
                    let (index, detail) = row_at(pos, expanded);
                    let conflict = &self.plan.conflicts[index];
                    let source = &self.plan.paths[conflict.index];
                    if detail {
                        ui.push_id(("paths", index), |ui| {
                            ui.set_min_height(ROW);
                            inline_paths(ui, source, conflict);
                        });
                        continue;
                    }
                    let mut header = Header {
                        expanded: expanded == Some(index),
                        image: icons.file_image(source),
                    };
                    let before = self.choices[index];
                    ui.push_id(index, |ui| {
                        let (_, row) = ui.allocate_space(vec2(ui.available_width(), ROW));
                        let mut content = row;
                        let width = menu_width(row.width());
                        if !single {
                            content.max.x -= width + ui.spacing().item_spacing.x;
                            if pos + 1 < count {
                                ui.painter().hline(
                                    row.x_range(),
                                    row.bottom(),
                                    ui.visuals().window_stroke,
                                );
                            }
                        }
                        let mut left = ui.new_child(UiBuilder::new().max_rect(content));
                        let title = conflict
                            .target
                            .strip_prefix(&self.plan.destination)
                            .unwrap_or(&conflict.target)
                            .to_string_lossy();
                        left.horizontal(|ui| {
                            header.show(ui);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(tr("詳細")).clicked() {
                                    self.inspecting = Some(index);
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.add(
                                        Label::new(
                                            RichText::new(title.as_ref()).strong().size(15.),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(format!(
                                        "{}　{}\n{}　{}",
                                        tr("元"),
                                        source.display(),
                                        tr("先"),
                                        conflict.target.display()
                                    ));
                                });
                            });
                        });
                        if !single {
                            // ファイル名の下から比較パネルと同じ高さを確保する。
                            // 比較結果が届く前も、選択欄の位置は変えない。
                            let mut bounds = row.split_left_right_at_x(row.right() - width).1;
                            bounds.set_top(left.next_widget_position().y);
                            bounds.set_height(PANEL_HEIGHT);
                            let mut right = ui.new_child(
                                UiBuilder::new()
                                    .max_rect(bounds)
                                    .layout(Layout::left_to_right(Align::Center)),
                            );
                            if let Some(action) = menu(&mut right, width, Some((conflict, before)))
                            {
                                self.choices[index] = action;
                            }
                        }
                        comparison(&mut left, conflict, &clock);
                    });
                    if header.expanded != (expanded == Some(index)) {
                        self.expanded = header.expanded.then_some(index);
                    }
                    self.update_pending(index, before);
                }
            });
    }

    // 単独の選択と解除は差分だけ反映する。表示のたびに全件を数え直さない。
    fn update_pending(&mut self, index: usize, before: Choice) {
        if before != self.choices[index] {
            if before == Choice::Pending {
                self.pending -= 1;
            } else if self.choices[index] == Choice::Pending {
                self.pending += 1;
            }
        }
    }

    fn footer(&mut self, ui: &mut Ui, single: bool) -> Option<bool> {
        ui.horizontal(|ui| {
            let (_, icon) = ui.allocate_space(vec2(18., 18.));
            crate::view::glyph(ui, icon, '\u{e7ba}', ui.visuals().text_color(), 16.);
            ui.label(tr("置換は元に戻せません。"));
        });
        let mut result = None;
        ui.horizontal(|ui| {
            let ready = self.pending == 0 && self.plan.ready(&self.choices);
            let status = if self.pending != 0 {
                fill("未選択 {0} 件", self.pending)
            } else if !ready {
                tr("比較情報を確認してください").to_owned()
            } else {
                tr("すべて選択済み").to_owned()
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let size = vec2(110., 34.);
                if ui
                    .add(Button::new(tr("キャンセル")).min_size(size))
                    .clicked()
                {
                    result = Some(false);
                }
                let mut button = Button::new(tr("続行")).min_size(size);
                if ready {
                    let fg = if ui.visuals().dark_mode {
                        egui::Color32::BLACK
                    } else {
                        egui::Color32::WHITE
                    };
                    button = Button::new(RichText::new(tr("続行")).color(fg))
                        .fill(ui.visuals().hyperlink_color)
                        .min_size(size);
                }
                if ui.add_enabled(ready, button).clicked() {
                    result = Some(true);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(status).truncate());
                    if single
                        && ui
                            .add_enabled(
                                self.pending == 0,
                                Button::new(tr("選択を解除")).frame(false),
                            )
                            .clicked()
                    {
                        self.choices[0] = Choice::Pending;
                        self.pending = 1;
                    }
                });
            });
        });
        result
    }
}

fn comparison(ui: &mut Ui, conflict: &Conflict, clock: &crate::dates::Clock) {
    match conflict.details.get() {
        Some(Ok(Details(a, b, _))) => {
            let width = (ui.available_width() - 2. * ui.spacing().item_spacing.x - 16.) / 2.;
            ui.horizontal(|ui| {
                version(ui, width, clock, tr("元のファイル"), a, b);
                let (_, arrow) = ui.allocate_space(vec2(16., PANEL_HEIGHT));
                crate::view::glyph(ui, arrow, '\u{e72a}', ui.visuals().text_color(), 15.);
                version(ui, width, clock, tr("既存のファイル"), b, a);
            });
        }
        Some(Err(error)) => {
            let message = tr("比較できません。スキップまたはキャンセルしてください。");
            ui.add(Label::new(message).wrap()).on_hover_text(error);
        }
        None => {
            ui.label(tr("比較情報を取得中…"));
        }
    }
}

fn version(
    ui: &mut Ui,
    width: f32,
    clock: &crate::dates::Clock,
    label: &str,
    item: &Version,
    other: &Version,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, PANEL_HEIGHT), egui::Sense::hover());
    ui.painter().rect_filled(rect, 6, ui.visuals().panel_fill);
    ui.painter().rect_stroke(
        rect,
        6,
        ui.visuals().window_stroke,
        egui::StrokeKind::Inside,
    );
    let mut panel = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(12., 7.)))
            .layout(Layout::top_down(Align::Min)),
    );
    panel.spacing_mut().item_spacing.y = 3.;
    panel.horizontal(|ui| {
        ui.add(Label::new(RichText::new(label).strong()).truncate());
        if item.modified > other.modified {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::Frame::new()
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(6, 1))
                    .fill(ui.visuals().selection.bg_fill)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(tr("新しい"))
                                .size(12.)
                                .color(ui.visuals().hyperlink_color),
                        );
                    });
            });
        }
    });
    let bytes = format!("{} {}", item.size, tr("バイト"));
    let size = if item.size < 1024 {
        bytes.clone()
    } else {
        crate::view::status_size(item.size.into())
    };
    panel.add(Label::new(size).truncate()).on_hover_text(bytes);
    panel.add(Label::new(clock.text(item.modified)).truncate());
}

fn single_actions(ui: &mut Ui, conflict: &Conflict, choice: &mut Choice) {
    ui.columns_const(|columns: &mut [Ui; 3]| {
        for (column, (action, label, hint)) in columns.iter_mut().zip(OPTIONS) {
            let selected = *choice == action;
            let mut button = Button::new(tr(label))
                .selected(selected)
                .wrap()
                .min_size(vec2(column.available_width(), 38.));
            if selected {
                button = button.stroke((1.5, column.visuals().hyperlink_color));
            }
            let response = column
                .vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.;
                    let response = ui.add_enabled(conflict.ready(action), button);
                    ui.add(Label::new(RichText::new(tr(hint)).size(12.).weak()).wrap());
                    response
                })
                .inner;
            if response.clicked() {
                *choice = action;
            }
            if action == Choice::Replace
                && let Some(Ok(Details(_, _, Err(error)))) = conflict.details.get()
            {
                response.on_disabled_hover_text(error);
            }
        }
    });
}

fn menu_width(width: f32) -> f32 {
    (width * 0.3).clamp(160., 244.)
}

// 一括操作は選んだ時点の指示。個別に変更したあとも全件が同じと誤認させない。
fn menu(ui: &mut Ui, width: f32, row: Option<(&Conflict, Choice)>) -> Option<Choice> {
    let choice = row.map_or(Choice::Pending, |(_, current)| current);
    let selected = OPTIONS
        .iter()
        .find(|(action, _, _)| *action == choice)
        .map_or("操作を選択…", |(_, label, _)| *label);
    // 一括指定後に比較ワーカーが失敗した場合も、続行を妨げている行を明示する。
    let failure = row.and_then(
        |(conflict, action)| match (action, conflict.details.get()) {
            (Choice::Replace, Some(Ok(Details(_, _, Err(reason))))) => {
                Some(("置換できません", reason))
            }
            (Choice::Replace | Choice::Both, Some(Err(reason))) => {
                Some(("比較情報を確認してください", reason))
            }
            _ => None,
        },
    );
    let text = if let Some((label, _)) = failure {
        RichText::new(tr(label)).color(ui.visuals().error_fg_color)
    } else {
        RichText::new(tr(selected))
    };
    ui.spacing_mut().interact_size.y = 32.;
    let mut result = None;
    let menu = egui::ComboBox::from_id_salt("decision")
        .selected_text(text)
        .width(width)
        .truncate()
        .show_ui(ui, |ui| {
            for (action, label, hint) in OPTIONS {
                let enabled = row.is_none_or(|(conflict, _)| conflict.ready(action));
                let response = ui.add_enabled(
                    enabled,
                    Button::selectable(choice == action, tr(label)).wrap(),
                );
                if response.clicked() {
                    result = Some(action);
                }
                if let Some((conflict, _)) = row
                    && action == Choice::Replace
                    && let Some(Ok(Details(_, _, Err(error)))) = conflict.details.get()
                {
                    response.on_disabled_hover_text(error);
                } else {
                    response.on_hover_text(tr(hint));
                }
            }
            ui.separator();
            if ui.selectable_label(false, tr("選択を解除")).clicked() {
                result = Some(Choice::Pending);
            }
        });
    if let Some((_, reason)) = failure {
        menu.response.on_hover_text(reason);
    }
    result
}
