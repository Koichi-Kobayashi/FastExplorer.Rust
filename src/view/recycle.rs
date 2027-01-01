//! ごみ箱用の画面。通常のファイル一覧に元パスを混ぜると、同名の新しい
//! ファイルに操作が届く危険があるため、選択・メニュー・確認を独立させる。
use super::*;
use crate::{
    dates,
    language::{fill, item_count, selected_count},
    worker::{Task, Workers},
};
use fast_explorer::shell::recycle::{self, Command, Snapshot};
use std::{collections::BTreeSet, sync::Arc};

mod drag;
mod header;
mod marquee;
mod refresh;
mod search;
mod sort;
pub use drag::{Drag, handle_drag};
pub(crate) use search::SearchScope;
pub use sort::{Field, Order};

#[derive(Default)]
pub struct Dialog {
    data: Arc<Snapshot>,
    order: Arc<Order>,
    explorer_order: bool,
    sorting: Option<Task>,
    drag: Option<drag::Pending>,
    marquee: super::marquee::Marquee,
    refresh_due: bool,
    drag_refresh: Option<(std::time::Instant, bool)>,
    // 選択・起点・スクロール先はすべて Snapshot の行番号。並べ替えで書き換えない。
    selection: Arc<BTreeSet<usize>>,
    anchor: Option<usize>,
    // Shiftで伸縮しても起点は固定し、移動した先の行だけを更新する。
    cursor: Option<usize>,
    offset: f32,
    // WPF と同じく、仮想パスの手動リサイズは現在のタブの間だけ有効。
    widths: [f32; 6],
    // 支援技術から位置の変更が届いた次のフレームだけ通常のスクロール位置を上書きする。
    requested_offset: [Option<f32>; 2],
    pending: Option<Task>,
    request: Arc<()>,
    confirm: Option<Command>,
    running: bool,
    // 再取得できない間は最後に見た一覧を残すが、そのまま再操作はさせない。
    stale: bool,
    reveal: Option<usize>,
    notice: String,
}
pub struct Update {
    data: Arc<Snapshot>,
    order: Arc<Order>,
    selection: Arc<BTreeSet<usize>>,
    command: Option<Command>,
    selected: usize,
    verified: bool,
    error: Option<String>,
}

fn selected_rows<'a, T>(rows: &'a [T], selected: &BTreeSet<usize>) -> Vec<&'a T> {
    selected.iter().filter_map(|&i| rows.get(i)).collect()
}

fn outcome_notice(
    command: Option<Command>,
    selected: usize,
    remaining: usize,
    skipped: usize,
    verified: bool,
    error: Option<&str>,
) -> String {
    let Some(command) = command else {
        return String::new();
    };
    // 復元先の照合とごみ箱の再列挙がともに成功した場合だけ、完了件数を表示する。
    if selected > 0 && verified && error.is_none() && remaining == 0 && skipped == 0 {
        return fill(
            match command {
                Command::Restore => "{0} 件を元の場所に復元しました。",
                Command::PermanentDelete => "{0} 件を完全に削除しました。",
            },
            selected,
        );
    }
    let label = match command {
        Command::Restore => tr("復元"),
        Command::PermanentDelete => tr("完全削除"),
    };
    // スキップや別のアプリによる操作もあるので、消えた件数を成功数と断定しない。
    let result = if remaining == 0 {
        tr(match command {
            Command::Restore => "元の場所への復元を確認できませんでした。",
            Command::PermanentDelete => "完全削除の結果を確認できませんでした。",
        })
        .to_owned()
    } else {
        fill("ごみ箱に残っている {0} 件を選択しました。", remaining)
    };
    let mut message = format!("{label}  {}  {result}", fill("対象 {0} 件", selected));
    if skipped != 0 {
        message.push(' ');
        message.push_str(tr(
            "一部の項目を読み取れなかったため、結果を確認できない場合があります。",
        ));
    }
    if let Some(reason) = error {
        return format!(
            "{} {message} {}",
            tr("操作を完了できませんでした。"),
            tr(reason)
        );
    }
    message
}

impl Drop for Dialog {
    fn drop(&mut self) {
        if let Some(task) = self.sorting.take() {
            task.cancel();
        }
        if let Some(task) = self.pending.take() {
            task.cancel();
        }
    }
}

impl Dialog {
    pub(crate) fn set_explorer_order(&mut self, explorer_order: bool) {
        if self.explorer_order != explorer_order {
            self.explorer_order = explorer_order;
            self.reveal = self.anchor.filter(|i| self.selection.contains(i));
        }
    }

    #[cfg(test)]
    pub(super) fn with_rows(rows: Vec<recycle::Row>) -> Self {
        let data = Snapshot {
            rows,
            ..Default::default()
        };
        let mut dialog = Self::default();
        dialog.order = Arc::new(Order::new(&data, None));
        dialog.data = Arc::new(data);
        dialog
    }

    #[cfg(test)]
    pub fn restore_prompt_for_test() -> Self {
        let mut dialog = Self::default();
        dialog.confirm = Some(Command::Restore);
        dialog
    }

    pub fn running(&self) -> bool {
        self.running
    }
    fn can_act(&self) -> bool {
        !self.stale && !self.pending() && !self.selection.is_empty() && !self.marquee.pressed()
    }

    pub(crate) fn ask_restore(&mut self) {
        if self.can_act() && !self.blocked() && self.drag.is_none() {
            self.confirm = Some(Command::Restore);
        }
    }
    pub(crate) fn ask_permanent(&mut self) {
        if self.can_act() && self.confirm.is_none() {
            self.confirm = Some(Command::PermanentDelete);
        }
    }

    pub(crate) fn cancel_permanent(&mut self) -> bool {
        if self.confirm == Some(Command::PermanentDelete) {
            self.confirm = None;
            return true;
        }
        false
    }

    pub fn sort(&mut self, token: &Arc<()>, field: Field, ctx: &Workers) {
        if !Arc::ptr_eq(token, &self.request) || self.stale || self.pending() || self.blocked() {
            return;
        }
        let data = self.data.clone();
        let sort = self.order.sort.unwrap_or_default().clicked(field);
        self.drag = None;
        self.request = Arc::new(());
        let request = self.request.clone();
        self.sorting = Some(ctx.submit(
            move |_| Message::BinSorted(request, Some(Arc::new(Order::new(&data, Some(sort))))),
            Message::BinSorted(self.request.clone(), None),
        ));
    }

    pub fn sorted(&mut self, token: &Arc<()>, order: Option<&Arc<Order>>) {
        if !Arc::ptr_eq(token, &self.request) || self.sorting.take().is_none() {
            return;
        }
        if let Some(order) = order {
            self.order = order.clone();
            self.reveal = self.anchor.filter(|i| self.selection.contains(i));
        } else {
            self.notice = tr("ごみ箱の処理を完了できませんでした。更新してください。").into();
        }
    }

    pub fn start(&mut self, ctx: &Workers, confirmed: bool) {
        if self.pending.is_some()
            || confirmed != self.confirm.is_some()
            || (confirmed && !self.can_act())
        {
            return;
        }
        // 他のタブでの操作に伴う再読み込みを優先し、古い一覧の表示順を破棄する。
        if let Some(task) = self.sorting.take() {
            task.cancel();
        }
        self.refresh_due = false;
        let sort = self.order.sort;
        self.marquee = Default::default();
        self.drag = None;
        let command = self.confirm.take();
        let data = self.data.clone();
        let selected = self.selection.clone();
        let request = Arc::new(());
        self.request = request.clone();
        self.running = command.is_some();
        self.notice = tr(if self.running {
            "Windowsで操作中…"
        } else {
            "ごみ箱を読み込み中…"
        })
        .into();
        self.pending = Some(ctx.submit(
            move |task| {
                let work = || -> Result<Update, String> {
                    let targets = selected_rows(&data.rows, &selected);
                    let outcome = if let Some(command) = command {
                        if targets.len() != selected.len() || targets.is_empty() {
                            return Err("選択内容を確認してください".into());
                        }
                        match command {
                            Command::Restore => crate::journal::restore_from_bin(&targets),
                            // start(true) はモーダルで「はい」を選んだ時だけ呼ばれる。
                            Command::PermanentDelete => {
                                recycle::delete_confirmed(&targets).map(|()| true)
                            }
                        }
                    } else {
                        Ok(false)
                    };
                    // Shellの受付成功だけでは、競合ダイアログでスキップした項目を判別できない。
                    let next = recycle::list(|| task.is_cancelled()).map_err(|e| e.to_string())?;
                    let remaining = next.remaining(&targets);
                    Ok(Update {
                        order: Arc::new(Order::new(&next, sort)),
                        data: Arc::new(next),
                        selection: Arc::new(remaining),
                        command,
                        selected: selected.len(),
                        verified: matches!(outcome, Ok(true)),
                        error: outcome.err(),
                    })
                };
                Message::BinReady(request, Arc::new(work()))
            },
            Message::BinReady(
                self.request.clone(),
                Arc::new(Err(
                    "ごみ箱の処理を完了できませんでした。更新してください。".into(),
                )),
            ),
        ));
    }

    pub fn finish(&mut self, request: Arc<()>, result: &Result<Update, String>) {
        if !Arc::ptr_eq(&request, &self.request) {
            return;
        }
        self.pending = None;
        self.running = false;
        self.anchor = None;
        self.cursor = None;
        self.stale = result.is_err();
        self.reveal = None;
        match result {
            Ok(done) => {
                self.data = done.data.clone();
                self.order = done.order.clone();
                self.selection = done.selection.clone();
                self.anchor = self.selection.first().copied();
                self.cursor = self.anchor;
                if done.command.is_some() {
                    self.reveal = self.anchor;
                }
                // ワーカーは件数だけ返す。完了時点の画面の表示言語で結果を組み立てる。
                self.notice = outcome_notice(
                    done.command,
                    done.selected,
                    self.selection.len(),
                    self.data.skipped,
                    done.verified,
                    done.error.as_deref(),
                );
            }
            Err(reason) => {
                self.notice = format!(
                    "{} {}",
                    tr(reason),
                    tr("復元・完全削除を行う前に一覧を更新してください。")
                );
            }
        }
    }

    fn select(&mut self, position: usize, ctrl: bool, shift: bool) {
        let index = self.order.row(position, self.explorer_order);
        self.cursor = Some(index);
        let selection = Arc::make_mut(&mut self.selection);
        if !ctrl {
            selection.clear();
        }
        if shift && let Some(anchor) = self.anchor {
            let start = self.order.position(anchor, self.explorer_order);
            let range = start.min(position)..=start.max(position);
            selection.extend(range.map(|pos| self.order.row(pos, self.explorer_order)));
        } else {
            if !selection.insert(index) {
                selection.remove(&index);
            }
            self.anchor = Some(index);
        }
    }

    pub fn blocked(&self) -> bool {
        self.confirm.is_some() || self.running
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some() || self.sorting.is_some()
    }
    pub fn select_all(&mut self) {
        if !self.pending() && self.confirm.is_none() {
            self.selection = Arc::new((0..self.data.rows.len()).collect());
        }
    }

    pub(crate) fn clear_selection(&mut self) {
        if self.marquee.pressed() {
            self.marquee = Default::default();
            return;
        }
        if !self.pending() && !self.blocked() {
            self.selection = Arc::default();
            self.anchor = self.cursor;
            self.reveal = None;
        }
    }

    pub(crate) fn move_cursor(&mut self, movement: crate::keyboard::Movement, extend: bool) {
        use crate::keyboard::Movement;
        if self.pending() || self.blocked() || self.data.rows.is_empty() || self.marquee.pressed() {
            return;
        }
        let last = self.data.rows.len() - 1;
        let target = match movement {
            Movement::First => 0,
            Movement::Last => last,
            Movement::By(delta) => self.cursor.map_or(if delta < 0 { last } else { 0 }, |row| {
                self.order
                    .position(row, self.explorer_order)
                    .saturating_add_signed(delta)
                    .min(last)
            }),
        };
        // 物理パスを持つ通常の一覧には触れず、ごみ箱内の行番号だけを使う。
        self.select(target, false, extend);
        self.reveal = Some(self.order.row(target, self.explorer_order));
    }

    pub(super) fn confirm(&mut self, ui: &Ui, palette: Palette, out: &mut Vec<Message>) {
        let Some(command) = self.confirm else {
            return;
        };
        let permanent = command == Command::PermanentDelete;
        let id = ui.scope_id().with(("recycle-bin", permanent));
        let response = egui::Modal::new(id).show(ui.ctx(), |ui| {
            let height = ui.ctx().content_rect().height();
            let (title, icon) = if permanent {
                (tr("完全削除"), '\u{e74d}')
            } else {
                (tr("復元"), '\u{e7a7}')
            };
            delete::heading(ui, title, palette, icon, 540.);
            ui.strong(tr(if command == Command::Restore {
                "選択した項目を元の場所に復元しますか？"
            } else {
                "選択した項目を完全に削除しますか？ この操作は取り消せません。"
            }));
            ui.label(fill("対象 {0} 件", self.selection.len()));
            let clock = dates::Clock::new(dates::Format::Universal);
            ScrollArea::vertical()
                .id_salt("targets")
                .auto_shrink([false, true])
                .max_height((height - 252.).clamp(48., 320.))
                .show(ui, |ui| {
                    ui.set_max_width((ui.available_width() - 14.).max(100.));
                    ui.spacing_mut().item_spacing.y = 6.;
                    for &index in self.selection.iter().take(100) {
                        let Some(row) = self.data.rows.get(index) else {
                            continue;
                        };
                        ui.add(
                            egui::Label::new(format!(
                                "{}  ({} · {} {})",
                                row.display_name().to_string_lossy(),
                                row.origin.to_string_lossy(),
                                tr("削除日時"),
                                clock.text(row.deleted)
                            ))
                            .wrap(),
                        );
                    }
                    if self.selection.len() > 100 {
                        ui.label(fill("ほか {0} 件", self.selection.len() - 100));
                    }
                });
            ui.separator();
            delete::choice(ui, permanent, "復元する")
        });
        if response.should_close()
            || response.inner == Some(false)
            || ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.confirm = None;
        } else if response.inner == Some(true) {
            out.push(Message::BinRead(true));
        }
    }

    pub(super) fn list(
        &mut self,
        ui: &mut Ui,
        palette: Palette,
        out: &mut Vec<Message>,
        focus: &mut delete::Focus,
        settings: &columns::Settings,
    ) -> isize {
        self.poll_drag(ui, out);
        let size = ui.available_size();
        let idle = !self.pending() && !self.blocked();
        ui.spacing_mut().item_spacing = vec2(6., 5.);
        ui.spacing_mut().interact_size.y = 26.;
        let active = idle && self.can_act();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(active, egui::Button::new(tr("復元…")))
                .clicked()
            {
                self.ask_restore();
            }
            if ui
                .add_enabled(active, egui::Button::new(tr("完全に削除…")))
                .clicked()
            {
                self.confirm = Some(Command::PermanentDelete);
            }
            if ui
                .add_enabled(idle, egui::Button::new(tr("更新")))
                .clicked()
            {
                out.push(Message::BinRead(false));
            }
            if ui
                .add_enabled(idle, egui::Button::new(tr("すべて選択")))
                .clicked()
            {
                self.selection = Arc::new((0..self.data.rows.len()).collect());
            }
            ui.label(format!(
                "{}  {}",
                item_count(self.data.rows.len()),
                selected_count(self.selection.len())
            ));
        });

        let columns = header::Columns::new(settings, &self.widths);
        let accessible = ui.ctx().has_accesskit_node(ui.unique_id());
        let mut horizontal = ScrollArea::horizontal().id_salt("bin-columns");
        if let Some(x) = self.requested_offset[0].take() {
            horizontal = horizontal.scroll_offset(vec2(x, 0.));
        }
        let page = horizontal.show(ui, |ui| {
            if accessible {
                ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                    node.set_role(egui::accesskit::Role::Grid);
                    node.set_author_id("FastDataGridTrial");
                    node.set_label(tr("ごみ箱"));
                    node.set_multiselectable();
                    node.set_size_of_set(self.data.rows.len());
                    node.set_row_count(self.data.rows.len());
                    node.set_column_count(columns.visible.len());
                });
            }
            let width = (size.x - 18.).max(columns.width);
            ui.set_min_width(width);
            let (_, header) = ui.allocate_space(vec2(width, 25.));
            let sort = self.order.sort.unwrap_or_default();

            let header_ui = child(ui, header, "column-headers");
            if accessible {
                accessibility::column_headers(&header_ui, header, columns.visible.len());
            }
            for (number, column) in columns.visible.iter().enumerate() {
                let r = column.cell(header);
                let field = column.field;
                let (name, key) = column.caption;
                let enabled = idle && !self.stale;
                let id = ui.scope_id().with(("bin-column", field));
                if enabled || accessible {
                    let response = if enabled {
                        let response = header_ui.interact(r, id, Sense::click_and_drag());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, name)
                        });
                        columns.interact(
                            &header_ui,
                            column,
                            &response,
                            &mut self.widths,
                            palette,
                            out,
                        );
                        response
                    } else {
                        let response = header_ui.interact(r, id, Sense::hover());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, false, name)
                        });
                        response
                    };
                    if accessible {
                        accessibility::column_header(
                            &response,
                            key,
                            number,
                            (field == sort.field).then_some(sort.descending),
                            enabled,
                        );
                    }
                    if enabled && response.clicked() {
                        out.push(Message::BinSort(self.request.clone(), field));
                    }
                    if enabled && response.hovered() {
                        ui.painter().rect_filled(r, 3., palette.hover);
                    }
                }
                let title = if field == sort.field {
                    r.with_max_x(r.right() - 16.)
                } else {
                    r
                };
                label(ui, title, name, palette.text, 13.);
                if field == sort.field {
                    glyph(
                        ui,
                        rect(r.right() - 16., r.top(), 14., r.height()),
                        if sort.descending {
                            '\u{e70d}'
                        } else {
                            '\u{e70e}'
                        },
                        palette.accent,
                        10.,
                    );
                }
            }
            ui.separator();
            let clock = dates::Clock::new(dates::Format::Universal);
            let height = (ui.available_height() - 65.).max(64.);
            let step = 24. + ui.spacing().item_spacing.y;
            let mut rows = ScrollArea::vertical()
                .id_salt("bin-list")
                .max_height(height)
                .auto_shrink([false, false]);
            if let Some(y) = self.requested_offset[1].take() {
                rows = rows.vertical_scroll_offset(y);
            }
            if let Some(row) = self.reveal.take() {
                let index = self.order.position(row, self.explorer_order);
                // 既に見えている行は動かさず、画面の端を越えたときだけ追従する。
                let top = index as f32 * step;
                rows = rows
                    .vertical_scroll_offset(self.offset.clamp((top + 24. - height).max(0.), top));
            }
            let area = rect(
                ui.next_widget_position().x,
                ui.next_widget_position().y,
                width,
                height,
            )
            .intersect(ui.clip_rect());
            focus.body = Some(area);
            let result = rows.show_rows(ui, 24., self.data.rows.len(), |ui, range| {
                let origin = ui.max_rect().min.to_vec2() - vec2(0., range.start as f32 * step);
                let preview = self.band(ui, area, origin, step, columns.visible[0].width);
                for position in range {
                    let i = self.order.row(position, self.explorer_order);
                    let (_, line) = ui.allocate_space(vec2(width, 24.));
                    let name = columns.visible[0].cell(line);
                    // 再取得後に同じ行番号が別の項目を指しても、押した行とは区別する。
                    let id = ui
                        .scope_id()
                        .with(("bin-row", i, Arc::as_ptr(&self.request)));
                    let hit = ui.interact(line, id, Sense::click_and_drag());
                    if idle
                        && !self.stale
                        && hit.drag_started_by(egui::PointerButton::Primary)
                        && ui.input(|i| i.pointer.press_origin().is_some_and(|p| name.contains(p)))
                        && let Some(pressed_at) = ui.input(|i| i.pointer.press_start_time())
                    {
                        self.begin_drag(position, pressed_at, out);
                    }
                    if idle
                        && preview.is_none()
                        && (hit.clicked()
                            || (hit.secondary_clicked() && !self.selection.contains(&i)))
                    {
                        let keys = accessibility::selection_modifiers(&hit);
                        self.select(position, keys.ctrl, keys.shift);
                    }
                    let selected = self.selection.contains(&i);
                    let selected = preview
                        .as_ref()
                        .map_or(selected, |p| p.selected(position, selected));
                    if selected || (preview.is_none() && hit.hovered()) {
                        ui.painter().rect_filled(
                            line,
                            3.,
                            if selected {
                                palette.selection
                            } else {
                                palette.hover
                            },
                        );
                    }
                    let row = &self.data.rows[i];
                    let title = row.display_name().to_string_lossy();
                    let origin = row.origin.to_string_lossy();
                    let deletion = clock.text(row.deleted);
                    let amount = row
                        .size
                        .map(|size| format!("{} KB", size.div_ceil(1024)))
                        .unwrap_or_default();
                    let extension = row.kind().to_string_lossy();
                    let modification = clock.text(row.modified.unwrap_or(row.deleted));
                    let values: [&str; 6] = [
                        &title,
                        &origin,
                        &deletion,
                        &amount,
                        &extension,
                        &modification,
                    ];
                    hit.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::ListItem,
                            idle,
                            selected,
                            title.as_ref(),
                        )
                    });
                    let published = if accessible && hit.rect.is_positive() {
                        if idle {
                            accessibility::focus_on_action(&hit);
                        }
                        // 元のパスはごみ箱内で重複する。同じ日時でも個別の行として扱い、
                        // 再取得時は古い操作を新しい行へ転用しない。
                        Some(accessibility::GridRow::publish(
                            &hit,
                            format!("row-key/recycle/{}", id.value()),
                            position,
                            selected,
                            Some(columns.visible.len()),
                        ))
                    } else {
                        None
                    };
                    glyph(
                        ui,
                        name.with_max_x(name.left() + 16.),
                        if row.directory {
                            '\u{e8b7}'
                        } else {
                            '\u{e7c3}'
                        },
                        palette.text,
                        14.,
                    );
                    for (number, column) in columns.visible.iter().enumerate() {
                        let cell = column.cell(line);
                        let field = column.field;
                        let (caption, key) = column.caption;
                        let value = values[field as usize];
                        let text = if field == Field::Name {
                            cell.with_min_x(cell.left() + 22.)
                        } else {
                            cell
                        };
                        label(ui, text, value, palette.text, 13.);
                        if let Some(item) = &published {
                            item.cell(
                                ui,
                                id.with(("cell", field)),
                                number,
                                cell,
                                key,
                                (caption, value),
                            );
                        }
                    }
                    if idle && self.can_act() && self.selection.contains(&i) {
                        hit.context_menu(|ui| {
                            if ui.button(tr("復元…")).clicked() {
                                self.confirm = Some(Command::Restore);
                                ui.close();
                            }
                            if ui.button(tr("完全に削除…")).clicked() {
                                self.confirm = Some(Command::PermanentDelete);
                                ui.close();
                            }
                        });
                    }
                    hit.on_hover_text(format!("{}\n{}", title, origin));
                }
                if let Some(preview) = preview {
                    preview.paint(ui, area, palette);
                }
            });
            self.offset = result.state.clamped_offset().y;
            if accessible {
                let mut position = result.state.clamped_offset();
                accessibility::scrollbars(ui, &result, &mut position, step);
                if position.y != self.offset {
                    self.requested_offset[1] = Some(position.y);
                }
            }
            // 表示中の行やスクロールバーと重ならない余白にだけ更新を出す。
            let body = result.inner_rect.intersect(area);
            let bottom = body.top() + self.data.rows.len() as f32 * step - self.offset;
            if idle && bottom < body.bottom() {
                let empty = Rect::from_min_max(pos2(body.left(), bottom.max(body.top())), body.max);
                ui.interact(empty, ui.scope_id().with("bin-empty-menu"), Sense::click())
                    .context_menu(|ui| {
                        if ui.button(tr("更新")).clicked() {
                            out.push(Message::BinRead(false));
                            ui.close();
                        }
                    });
            }
            ((result.inner_rect.height() / step).floor() as isize - 1).max(1)
        });
        if accessible {
            let mut position = page.state.clamped_offset();
            accessibility::scrollbars(ui, &page, &mut position, 1.);
            if position.x != page.state.clamped_offset().x {
                self.requested_offset[0] = Some(position.x);
            }
        }
        if self.data.skipped > 0 {
            ui.label(fill(
                "詳細を取得できなかった{0}件を除外しました。",
                self.data.skipped,
            ));
        }
        ui.label(if self.sorting.is_some() {
            tr("読み込み中…")
        } else {
            &self.notice
        });
        page.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_follows_visible_order_and_shift_moves_only_the_endpoint() {
        use crate::keyboard::Movement::*;
        let mut dialog = Dialog::default();
        let mut data = Snapshot::default();
        for n in [3, 1, 4, 2] {
            let mut row = recycle::Row::default();
            row.name = format!("資料{n}.txt").into();
            row.deleted = n;
            data.rows.push(row);
        }
        dialog.order = Arc::new(Order::new(&data, None));
        dialog.data = Arc::new(data);
        // 削除日時降順なので、表示位置に対応する元の行は 2, 0, 3, 1。
        dialog.move_cursor(By(1), false);
        assert_eq!(dialog.cursor, Some(2));
        dialog.move_cursor(By(2), true);
        assert_eq!(*dialog.selection, [0, 2, 3].into());
        dialog.move_cursor(By(-1), true);
        assert_eq!(*dialog.selection, [0, 2].into());
        assert_eq!((dialog.anchor, dialog.cursor), (Some(2), Some(0)));
        dialog.clear_selection();
        dialog.move_cursor(Last, true);
        assert_eq!(*dialog.selection, [0, 1, 3].into());
        dialog.move_cursor(By(-99), false);
        assert_eq!(*dialog.selection, [2].into());
        dialog.move_cursor(By(99), false);
        assert_eq!(dialog.reveal, Some(1));
        dialog.ask_permanent();
        dialog.move_cursor(First, false);
        assert_eq!(*dialog.selection, [1].into());
    }

    #[test]
    fn enter_asks_to_restore_only_the_current_bin_selection() {
        use crate::keyboard::Key;
        let mut app = Explorer::create(None);
        let workers = Workers::new(egui::Context::default());
        let mut bin = Dialog::default();
        let mut data = Snapshot::default();
        data.rows.resize_with(2, Default::default);
        bin.data = Arc::new(data);
        app.tabs[0].bin = Some(Box::new(bin));
        let enter = |app: &mut Explorer| app.update(Message::Keyboard(Key::Enter), &workers);
        enter(&mut app);
        assert!(!app.modal_open());
        app.tabs[0].bin.as_mut().unwrap().select(0, false, false);
        app.busy = true;
        enter(&mut app);
        assert!(!app.modal_open());
        app.busy = false;
        enter(&mut app);
        let bin = app.tabs[0].bin.as_mut().unwrap();
        assert_eq!(bin.confirm, Some(Command::Restore));
        assert!(!bin.running() && !bin.pending());
        bin.confirm = None;
        bin.select_all();
        bin.stale = true;
        enter(&mut app);
        assert!(!app.modal_open());
        let bin = app.tabs[0].bin.as_mut().unwrap();
        bin.stale = false;
        bin.pending = Some(Task::default());
        enter(&mut app);
        assert!(!app.modal_open());
        app.tabs[0].bin.as_mut().unwrap().pending = None;
        enter(&mut app);
        enter(&mut app);
        let bin = app.tabs[0].bin.as_mut().unwrap();
        assert_eq!(bin.confirm, Some(Command::Restore));
        assert_eq!(bin.selection.len(), 2);
        assert!(!bin.running() && !bin.pending());
        bin.confirm = None;
        bin.ask_permanent();
        enter(&mut app);
        assert!(app.cancel_permanent());
    }

    #[test]
    fn completed_messages_require_verified_results_and_a_complete_refresh() {
        let restored = Some(Command::Restore);
        let deleted = Some(Command::PermanentDelete);
        assert_eq!(
            outcome_notice(restored, 2, 0, 0, true, None),
            "2 件を元の場所に復元しました。"
        );
        assert_eq!(
            outcome_notice(deleted, 1, 0, 0, true, None),
            "1 件を完全に削除しました。"
        );
        for command in [restored, deleted] {
            for notice in [
                outcome_notice(command, 2, 0, 0, false, None),
                outcome_notice(command, 2, 0, 1, true, None),
                outcome_notice(command, 2, 0, 0, true, Some("中止")),
            ] {
                assert!(notice.contains("確認できませんでした"));
            }
            let partial = outcome_notice(command, 2, 1, 0, true, None);
            assert!(partial.contains("1 件を選択"));
        }
    }

    #[test]
    fn both_delete_keys_require_confirmation_and_never_open_the_original_path() {
        use crate::keyboard::Key;
        let mut app = Explorer::create(None);
        let workers = Workers::new(egui::Context::default());
        let mut dialog = Dialog::default();
        dialog.select(0, false, false);
        app.tabs[0].bin = Some(Box::new(dialog));
        for key in [Key::Recycle, Key::PermanentDelete] {
            app.update(Message::Keyboard(key), &workers);
            let dialog = app.tabs[0].bin.as_mut().unwrap();
            assert!(dialog.cancel_permanent());
            assert!(dialog.selection.contains(&0));
            assert!(!dialog.running() && !dialog.pending());
        }
    }

    #[test]
    fn permanent_delete_only_confirms_a_current_bin_selection() {
        let mut dialog = Dialog::default();
        dialog.ask_permanent();
        assert!(!dialog.blocked());
        dialog.select(0, false, false);
        dialog.ask_permanent();
        assert_eq!(dialog.confirm, Some(Command::PermanentDelete));
        dialog.clear_selection();
        assert!(dialog.cancel_permanent());
        assert!(dialog.selection.contains(&0) && !dialog.blocked());
        dialog.clear_selection();
        assert!(dialog.selection.is_empty());
        dialog.select(0, false, false);
        dialog.stale = true;
        dialog.ask_permanent();
        assert!(!dialog.blocked());
    }

    #[test]
    fn partial_results_do_not_claim_that_unreadable_items_succeeded() {
        let message = outcome_notice(Some(Command::Restore), 5, 2, 1, false, Some("中断"));
        assert!(message.contains("対象 5 件") && message.contains("2 件を選択"));
        assert!(message.contains("中断") && message.contains("読み取れなかった"));
        let empty = outcome_notice(Some(Command::PermanentDelete), 1, 0, 0, true, None);
        assert_eq!(empty, "1 件を完全に削除しました。");
        assert!(outcome_notice(None, 3, 1, 0, false, None).is_empty());
    }

    #[test]
    fn localized_result_keeps_system_error_and_counts() {
        let previous = crate::language::Language::parse("en-US").activate();
        let message = outcome_notice(Some(Command::Restore), 5, 2, 1, false, Some("OS エラー"));
        previous.activate();
        assert!(message.contains("Requested (5)") && message.contains("Recycle Bin (2)"));
        assert!(message.contains("OS エラー") && message.contains("incomplete"));
    }

    #[test]
    fn failed_refresh_keeps_the_selection_but_prevents_reuse_until_verified() {
        let mut dialog = Dialog::default();
        dialog.select(7, false, false);
        assert!(dialog.can_act());
        dialog.finish(dialog.request.clone(), &Err("再取得エラー".into()));
        assert!(!dialog.can_act());
        assert!(dialog.selection.contains(&7));
        assert!(dialog.notice.contains("更新"));
        let next = Update {
            data: Arc::default(),
            order: Arc::default(),
            selection: Arc::new(BTreeSet::from([1, 4])),
            command: Some(Command::Restore),
            selected: 2,
            verified: false,
            error: None,
        };
        dialog.finish(dialog.request.clone(), &Ok(next));
        assert!(dialog.can_act());
        assert_eq!(dialog.reveal, Some(1));
        dialog.select(2, false, true);
        assert_eq!(*dialog.selection, BTreeSet::from([1, 2]));
    }

    #[test]
    fn select_range_toggle_and_discard_stale_result() {
        let mut dialog = Dialog::default();
        dialog.select(4, false, false);
        dialog.select(1, false, true);
        dialog.select(3, true, false);
        assert_eq!(*dialog.selection, BTreeSet::from([1, 2, 4]));
        dialog.finish(Arc::new(()), &Err("古い読み込みのエラー".into()));
        assert!(dialog.notice.is_empty());
    }
}
