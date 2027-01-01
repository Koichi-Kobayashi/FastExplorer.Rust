//! 詳細一覧のアクセシビリティ。表示用に列挙した行と列だけを公開する。
//! UI Automation を使っていないときはセルや識別子を生成しない。
use super::*;
use egui::accesskit::{self, Action, ActionData, Orientation, Role, SortDirection};
use fast_explorer::entries::Sort;

#[cfg(test)]
mod tests;

pub(super) fn bounds(r: Rect) -> accesskit::Rect {
    accesskit::Rect {
        x0: r.left().into(),
        y0: r.top().into(),
        x1: r.right().into(),
        y1: r.bottom().into(),
    }
}

// フォーカスを移すだけの操作とクリックを区別する。UIA の選択でも egui に
// 同じ行へフォーカスさせ、分割時の次のキーを反対側へ送らない。
pub(super) fn focus_on_action(response: &Response) {
    if response.enabled()
        && response
            .ctx
            .input(|input| input.has_accesskit_action_request(response.id, Action::Click))
    {
        response.request_focus();
    }
}

// 既に開いている項目への Expand は何もしない。マウスと UIA が同時に
// 届いた場合も、1フレームで切り替えるのは1度だけ。
pub(super) fn toggle(response: &Response, expanded: bool, key: impl FnOnce() -> String) -> bool {
    let action = if expanded {
        Action::Collapse
    } else {
        Action::Expand
    };
    let enabled = response.enabled();
    let published = response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_author_id(key());
        node.set_expanded(expanded);
        if enabled {
            node.add_action(action);
        }
    });
    response.clicked()
        || (enabled
            && published.is_some()
            && response
                .ctx
                .input(|input| input.has_accesskit_action_request(response.id, action)))
}

pub(super) fn tabs(ui: &Ui, vertical: bool) {
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(Role::TabList);
        node.set_label(tr("タブ"));
        node.set_author_id("FileTabs");
        node.set_orientation(if vertical {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        });
        node.set_required();
    });
}

pub(super) fn tab(response: &Response, tab: &Tab, selected: bool, location: Option<&Path>) {
    if response
        .ctx
        .accesskit_node_builder(response.id, |node| {
            node.set_role(Role::Tab);
            node.set_author_id(format!("tab/{}", tab.id));
            node.set_selected(selected);
            if let Some(path) = location.filter(|path| !path.as_os_str().is_empty()) {
                node.set_placeholder(path.to_string_lossy().as_ref());
            }
        })
        .is_some()
    {
        focus_on_action(response);
    }
}

pub(super) fn editor(response: &Response, edit: &Edit) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        let (id, label, hint) = match edit.kind {
            EditKind::Address => ("AddressEditor", "パスを編集", "フォルダーのパスを入力"),
            EditKind::Command => ("CommandEditor", "コマンドを入力", "コマンドを入力"),
            EditKind::Filter => ("FileListFilter", "この一覧を絞り込む", "絞り込み（Ctrl+F）"),
            EditKind::Rename(_) => ("FastDataGridTrialRename", "名前の変更", "名前の変更"),
            _ => return,
        };
        // TextEdit が持つ Value・文字選択範囲・変換中のテキストはそのまま使う。
        node.set_author_id(id);
        node.set_label(tr(label));
        node.set_placeholder(tr(hint));
    });
}

pub(super) fn status(ui: &mut Ui, area: Rect, text: impl FnOnce() -> String) {
    if !ui.is_enabled() || !ui.ctx().has_accesskit_node(ui.unique_id()) {
        return;
    }
    let id = ui.scope_id().with("status-text");
    let _status = ui.new_child(
        UiBuilder::new()
            .scope_id(id)
            .max_rect(area)
            .accessibility_role(Role::Status)
            .accessibility_label(text()),
    );
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_author_id("StatusSelectionText");
        node.set_bounds(bounds(area));
        node.set_live(accesskit::Live::Polite);
        node.set_live_atomic();
    });
}

fn columns(fields: &Columns) -> impl Iterator<Item = Column> {
    fields
        .layout
        .order
        .into_iter()
        .filter(|&c| fields.layout.visible(c))
        .flat_map(|c| {
            std::iter::once(c)
                .chain((fields.path_after == Some(c)).then_some(crate::app::tag_view::FULL_PATH))
        })
}

fn column_key(fields: &Columns, column: Column) -> &'static str {
    match column {
        Column::Name => "column-key/name",
        Column::Size => "column-key/size",
        Column::Kind => "column-key/type",
        Column::Modified => "column-key/modified",
        Column::Created => "column-key/created",
        Column::Tags => "column-key/tags",
        Column::Cloud if fields.path_after.is_some() => "column-key/path",
        Column::Cloud => "column-key/CloudStatus",
    }
}

// FastDataGrid の RowAutomationIdSelector と Uri.EscapeDataString に合わせる。
fn row_key(path: &Path) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let path = path.to_string_lossy();
    let mut id = String::with_capacity("row-key/".len() + path.len());
    id.push_str("row-key/");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'~') {
            id.push(byte as char);
        } else {
            id.push('%');
            id.push(HEX[(byte >> 4) as usize] as char);
            id.push(HEX[(byte & 15) as usize] as char);
        }
    }
    id
}

pub(super) fn table(ui: &mut Ui, tab: &Tab, fields: &Columns, area: Rect) -> Option<Ui> {
    if !ui.ctx().has_accesskit_node(ui.unique_id()) {
        return None;
    }
    let details = fields.path_after.is_some() || tab.mode == grid::Mode::Details;
    let id = ui.scope_id().with(("file-list", tab.id));
    let table = ui.new_child(
        UiBuilder::new()
            .scope_id(id)
            .max_rect(area)
            .accessibility_role(if details { Role::Grid } else { Role::ListBox })
            .accessibility_label(tr(if details { "詳細" } else { "一覧" })),
    );
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_bounds(bounds(area));
        node.set_multiselectable();
        node.set_size_of_set(tab.order.visible.len());
        if details {
            node.set_author_id("FastDataGridTrial");
            node.set_row_count(tab.order.visible.len());
            node.set_column_count(columns(fields).count());
        } else {
            node.set_author_id("FileList");
        }
    });
    Some(table)
}

pub(super) fn column_headers(ui: &Ui, area: Rect, count: usize) -> bool {
    ui.ctx()
        .accesskit_node_builder(ui.unique_id(), |node| {
            node.set_role(Role::RowGroup);
            node.set_bounds(bounds(area));
            node.set_author_id("column-headers");
            node.set_size_of_set(count);
        })
        .is_some()
}

pub(super) fn headers(ui: &Ui, area: Rect, fields: &Columns) -> bool {
    // 列の数え上げは支援技術の利用時に限る。
    ui.ctx().has_accesskit_node(ui.unique_id()) && column_headers(ui, area, columns(fields).count())
}

pub(super) fn header(response: &Response, sort: Sort, fields: &Columns, column: Column) {
    if response.ctx.has_accesskit_node(response.id)
        && let Some(index) = columns(fields).position(|c| c == column)
    {
        column_header(
            response,
            column_key(fields, column),
            index,
            (sort.column == column).then_some(sort.descending),
            column != Column::Cloud || fields.path_after.is_some(),
        );
    }
}

pub(super) fn column_header(
    response: &Response,
    key: &str,
    index: usize,
    descending: Option<bool>,
    clickable: bool,
) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_role(Role::ColumnHeader);
        node.set_author_id(key);
        node.set_column_index(index);
        node.set_position_in_set(index);
        // Windows の AriaProperties には数値の index とは別に表示用の番号を渡す。
        node.set_column_index_text((index + 1).to_string());
        if let Some(descending) = descending {
            node.set_sort_direction(if descending {
                SortDirection::Descending
            } else {
                SortDirection::Ascending
            });
        }
        if !clickable {
            node.remove_action(Action::Click);
        }
    });
}

pub(super) fn selection_modifiers(response: &Response) -> egui::Modifiers {
    response.ctx.input(|input| {
        // Windows アダプターは Select と AddToSelection を区別せず、
        // 選択状態を変える場合だけ Click を送る。解除も同じ通知。
        // Ctrl相当で対象行だけを反転させ、ダブルクリックで開く処理に進ませない。
        if input.has_accesskit_action_request(response.id, Action::Click) {
            egui::Modifiers::CTRL
        } else {
            input.modifiers
        }
    })
}

// タグ結果の各行は異なる親を持ちうるため、呼び出し元の実パスをそのまま使う。
pub(super) struct Rows<'a> {
    pub columns: &'a Columns,
    pub body: Rect,
    pub clock: &'a crate::dates::Clock,
    pub tags: &'a crate::tags::Tags,
    pub icons: Option<&'a IconCache>,
    pub editing: bool,
}

impl Rows<'_> {
    // egui が子 UI の ScrollIntoView を中央寄せで処理する前に受け取る。
    // 通常の描画ではセルごとに入力状態をロックしない。
    fn reveal_cell(&self, ui: &Ui, row: Id, line: Rect) {
        let requested = ui.input_mut(|input| {
            if !input.events.iter().any(|event| {
                matches!(event, egui::Event::AccessKitActionRequest(request)
                    if request.action == Action::ScrollIntoView)
            }) {
                return None;
            }
            columns(self.columns).find(|&column| {
                let mut reveal = false;
                input.consume_accesskit_action_requests(row.with(("cell", column)), |request| {
                    let scroll = request.action == Action::ScrollIntoView;
                    reveal |= scroll;
                    scroll
                });
                reveal
            })
        });
        if let Some(column) = requested
            && ui.is_enabled()
        {
            let mut cell = self.columns.cell(line, column);
            // ScrollArea の内側にはつまみの余白も含まれる。実際に描ける範囲を使い、
            // はみ出た軸だけを動かす。一覧より広い名前列は文字の先頭を優先する。
            cell.max = cell.max.min(cell.min + self.body.size());
            let delta = (self.body.min - cell.min).max(egui::Vec2::ZERO)
                + (self.body.max - cell.max).min(egui::Vec2::ZERO);
            if delta != egui::Vec2::ZERO {
                ui.scroll_with_delta(delta);
            }
        }
    }

    fn cell_text(&self, tab: &Tab, index: usize, path: &Path, column: Column) -> String {
        let entry = &tab.entries[index];
        match column {
            Column::Name => entry.name.to_string_lossy().into_owned(),
            Column::Size => display_size(entry),
            Column::Kind => kind_text(entry).unwrap_or_default(),
            Column::Modified if entry.modified != 0 => self.clock.text(entry.modified),
            Column::Created if entry.created != 0 => self.clock.text(entry.created),
            Column::Modified | Column::Created => String::new(),
            // 未割り当てならパスを大文字に変換する必要はない。空のセルも列位置は公開する。
            Column::Tags if self.tags.empty() => String::new(),
            Column::Tags => {
                let mut text = String::new();
                for tag in self.tags.badges(path) {
                    if !text.is_empty() {
                        text.push_str(", ");
                    }
                    text.push_str(&tag.name);
                }
                text
            }
            Column::Cloud => {
                let Some(icons) = self.icons else {
                    return path.to_string_lossy().into_owned();
                };
                let (status, _, badges) = icons.overlays.status(tab, index);
                [
                    status.detail().map(|(_, tip)| tip),
                    badges.map(|b| b.labels.as_str()),
                    status.shared().then(|| tr("Windowsで共有中")),
                ]
                .into_iter()
                .flatten()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
            }
        }
    }

    pub(super) fn publish_row(
        &self,
        ui: &mut Ui,
        tab: &Tab,
        path: &Path,
        position: usize,
        line: Rect,
        response: &Response,
    ) {
        if !response.rect.is_positive() {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_hidden());
            return;
        }
        let index = tab.order.visible[position];
        let details = self.columns.path_after.is_some() || tab.mode == grid::Mode::Details;
        if !self.editing {
            focus_on_action(response);
        }
        let row = GridRow::publish(
            response,
            row_key(path),
            position,
            tab.selection.contains(index),
            details.then(|| columns(self.columns).count()),
        );
        if !details {
            return;
        }
        self.reveal_cell(ui, response.id, line);
        for (number, column) in columns(self.columns).enumerate() {
            let title = if column == Column::Cloud && self.columns.path_after.is_some() {
                tr("フルパス")
            } else {
                columns::title(column)
            };
            let value = self.cell_text(tab, index, path, column);
            row.cell(
                ui,
                response.id.with(("cell", column)),
                number,
                self.columns.cell(line, column),
                column_key(self.columns, column),
                (title, &value),
            );
        }
    }
}

// 通常一覧・タグ検索・ごみ箱で、選択状態と列の位置を同じ形式で通知する。
// どのデータを表示し、どの行を操作するかは各一覧が管理する。
pub(super) struct GridRow {
    id: Id,
    key: String,
    position: usize,
    number: String,
}

impl GridRow {
    pub(super) fn publish(
        response: &Response,
        key: String,
        position: usize,
        selected: bool,
        count: Option<usize>,
    ) -> Self {
        let number = (position + 1).to_string();
        response.ctx.accesskit_node_builder(response.id, |node| {
            // ListItem に SelectionItem を提供する。既定の Toggle を行選択で置き換える。
            node.clear_toggled();
            node.set_selected(selected);
            node.set_author_id(key.as_str());
            node.set_position_in_set(position);
            // Windows の SizeOfSet は親から取得する。表には行数、行には列数を渡す。
            if let Some(count) = count {
                node.set_size_of_set(count);
            }
            node.set_row_index(position);
            node.set_row_index_text(number.as_str());
            node.add_action(Action::ScrollIntoView);
        });
        Self {
            id: response.id,
            key,
            position,
            number,
        }
    }

    pub(super) fn cell(
        &self,
        ui: &mut Ui,
        id: Id,
        index: usize,
        area: Rect,
        key: &str,
        (title, value): (&str, &str),
    ) {
        let _cell = ui.new_child(
            UiBuilder::new()
                .scope_id(id)
                .max_rect(area)
                .accessibility_parent(self.id)
                .accessibility_role(Role::Cell),
        );
        let enabled = ui.is_enabled();
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_bounds(bounds(area));
            node.set_author_id(format!("{}/{key}", self.key));
            node.set_row_index(self.position);
            node.set_column_index(index);
            node.set_position_in_set(index);
            node.set_row_index_text(self.number.as_str());
            node.set_column_index_text((index + 1).to_string());
            if enabled {
                node.add_action(Action::ScrollIntoView);
            }
            node.set_label(value);
            node.set_description(title);
            // accesskit_windows の HelpText は placeholder を参照する。
            node.set_placeholder(title);
            node.set_value(value);
            node.set_read_only();
        });
    }
}

// Windows 版 AccessKit は ScrollPattern を提供していない。既存バーの子に
// RangeValue 対応の位置指定を置き、全行を生成せずに末尾にも到達できるようにする。
pub(super) fn scrollbars<R>(
    ui: &mut Ui,
    scroll: &egui::scroll_area::ScrollAreaOutput<R>,
    offset: &mut egui::Vec2,
    row_height: f32,
) {
    for (axis, (name, orientation)) in [
        ("horizontal-scroll", Orientation::Horizontal),
        ("vertical-scroll", Orientation::Vertical),
    ]
    .into_iter()
    .enumerate()
    {
        let Some(track) = scroll::track(ui, scroll, axis) else {
            continue;
        };
        let id = track.id.with("position");
        let viewport = scroll.inner_rect.size()[axis];
        let max = (scroll.content_size[axis] - viewport).max(0.);
        if ui.is_enabled() {
            ui.input_mut(|input| {
                input.consume_accesskit_action_requests(id, |request| {
                    if request.action == Action::SetValue
                        && let Some(ActionData::NumericValue(value)) = &request.data
                        && value.is_finite()
                    {
                        offset[axis] = (*value as f32).clamp(0., max);
                        return true;
                    }
                    false
                });
            });
            if offset[axis] != scroll.state.clamped_offset()[axis] {
                ui.ctx().request_repaint();
            }
        }
        let _position = ui.new_child(
            UiBuilder::new()
                .scope_id(id)
                .max_rect(track.rect)
                .accessibility_parent(track.id)
                .accessibility_role(Role::Slider),
        );
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_author_id(name);
            node.set_label(tr("一覧"));
            node.set_orientation(orientation);
            node.set_bounds(bounds(track.rect));
            node.set_min_numeric_value(0.);
            node.set_max_numeric_value(max.into());
            node.set_numeric_value(offset[axis].into());
            // RangeValue の値は従来どおり DIP。縦方向は 1 行分ずつ送れるように
            // SmallChange に実際の行高を公開し、画面外の行を事前に生成しない。
            node.set_numeric_value_step(if axis == 1 { row_height.into() } else { 1. });
            node.set_numeric_value_jump(viewport.into());
            if ui.is_enabled() {
                node.add_action(Action::SetValue);
            } else {
                node.set_disabled();
            }
        });
    }
}
