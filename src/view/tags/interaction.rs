//! タグ結果だけに存在する列を共通レイアウトに差し込む。
//! 確定時だけ共有設定に送る。操作中の一時的な幅は他のタブに伝えない。
use super::*;
use crate::app::tag_view::{FULL_PATH, Results};
use crate::columns::{PathChange, PathColumn};

#[derive(Default)]
pub(crate) struct Interaction {
    pub(super) drag_width: Option<f32>,
    pub(super) marquee: marquee::Marquee,
    pub(super) drop_probe: Option<crate::file_drop::TabProbe>,
    pub(super) local_drag: Option<local_drag::Drag>,
}

impl PathColumn {
    pub(super) fn insert(self, cols: &mut Columns) {
        if !self.visible {
            return;
        }
        let after = self.anchor(cols.layout);
        let index = after as usize;
        let start = cols.left[index] + cols.width[index];
        for left in &mut cols.left {
            if *left >= start {
                *left += self.width;
            }
        }
        debug_assert!(!cols.layout.visible(FULL_PATH));
        cols.path_after = Some(after);
        cols.left[FULL_PATH as usize] = start;
        cols.width[FULL_PATH as usize] = self.width;
        cols.total += self.width;
    }

    fn target(self, cols: &Columns, row: Rect, pos: egui::Pos2) -> Option<Column> {
        let previous = cols.cell(row, FULL_PATH);
        let mut before = Column::Name;
        for c in cols.layout.order {
            if !cols.layout.visible(c) {
                continue;
            }
            let cell = cols.cell(row, c);
            if cell.expand2(vec2(4., 0.)).contains(pos) {
                return Some(if cell.left() < previous.left() {
                    before
                } else {
                    c
                });
            }
            before = c;
        }
        None
    }
}

pub(in crate::view) fn path_header(
    ui: &mut Ui,
    view: &mut Results,
    cols: &Columns,
    p: Palette,
    header: Rect,
    visible: std::ops::Range<usize>,
    can_resize: bool,
) -> Option<Message> {
    let table = &view.table;
    let path = cols.layout.tag_path;
    let row = header.translate(vec2(-table.horizontal_offset, 0.));
    let cell = cols.cell(row, FULL_PATH);
    let id = ui.scope_id().with(("tag-full-path", table.id));
    let title = tr("フルパス");
    let response = ui.interact(cell, id, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    accessibility::header(&response, table.sort, cols, FULL_PATH);
    if response.hovered() {
        ui.painter().rect_filled(cell, 3, p.hover);
    }
    label(ui, cell, title, p.text, 13.);
    if table.sort.column == FULL_PATH {
        glyph(
            ui,
            rect(cell.right() - 16., row.top(), 14., row.height()),
            if table.sort.descending {
                '\u{e70d}'
            } else {
                '\u{e70e}'
            },
            p.accent,
            10.,
        );
    }
    let grip = rect(cell.right(), row.top(), 8., row.height());
    let resize = ui
        .interact(grip, id.with("width"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeColumn);
    ui.painter().vline(
        grip.center().x,
        row.top() + 5.0..=row.bottom() - 5.,
        if resize.hovered() || resize.dragged() {
            (2., p.accent)
        } else {
            (1., p.stroke)
        },
    );
    let send = |change| Some(Message::Columns(Change::TagPath(change)));
    let preview = view.interaction.drag_width.take();
    if can_resize {
        if resize.dragged_by(egui::PointerButton::Primary) {
            view.interaction.drag_width = Some(
                (preview.unwrap_or(path.width) + resize.drag_delta().x)
                    .clamp(columns::MIN_WIDTH, 10_000.),
            );
        } else if resize.drag_stopped_by(egui::PointerButton::Primary)
            && let Some(width) = preview
            && width != path.width
        {
            return send(PathChange::Width(width));
        } else if resize.double_clicked()
            && let Some(items) = &view.items
        {
            let font = FontId::proportional(table.font_size);
            // 一覧全件を UI スレッドで整形しない。通常列と同じく表示範囲だけを採寸する。
            let width = visible
                .map(|pos| {
                    let value = &items[table.order.visible[pos]].path;
                    ui.painter()
                        .layout_no_wrap(value.to_string_lossy().into_owned(), font.clone(), p.text)
                        .size()
                        .x
                        + 20.
                })
                .fold(88., f32::max)
                .min(10000.)
                .ceil();
            return send(PathChange::Width(width));
        } else if (response.dragged() || response.drag_stopped())
            && let Some(pos) = response
                .interact_pointer_pos()
                .filter(|p| header.contains(*p))
            && let Some(after) = path.target(cols, row, pos)
        {
            let x = cols.cell(row, after).right() + 4.;
            ui.painter().vline(x, row.y_range(), (2., p.accent));
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                return send(PathChange::After(after));
            }
        }
    }
    response.clicked().then(|| view.sort_request(FULL_PATH))
}

pub(super) fn selection(
    ui: &Ui,
    view: &mut Results,
    body: Rect,
    cols: &Columns,
    enabled: bool,
) -> Option<marquee::Preview> {
    if !enabled || view.loading() {
        view.interaction.marquee = Default::default();
        return None;
    }
    let table = &mut view.table;
    let count = table.order.visible.len();
    let height = table.row_height();
    let origin = body.min.to_vec2() - vec2(table.horizontal_offset, table.offset);
    // 名前列はファイルのドラッグ、それ以外の列や下の空白からは矩形選択を行う。
    let drag = view.interaction.marquee.track(
        ui,
        body,
        origin,
        (table.id, table.order_revision),
        |start| start.y >= count as f32 * height || !cols.name_at(start.x),
    )?;
    if !drag.released {
        scroll_at_edge(ui, table, body, drag.pointer.y);
    }
    let origin = body.min.to_vec2() - vec2(table.horizontal_offset, table.offset);
    let (preview, upwards) = drag.preview(body, origin, height, count);
    if drag.released {
        view.select_range(preview.rows.clone(), preview.append, upwards);
    }
    Some(preview)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_path_column_moves_and_resizes_without_affecting_regular_columns() {
        let row = rect(35., 20., 1400., 28.);
        let original = Columns::new(
            row,
            13.,
            Layout::default().for_cloud(false),
            Default::default(),
            false,
        );
        let mut path = PathColumn::default();
        let build = |path: PathColumn| {
            let mut cols = Columns {
                path_after: None,
                left: original.left,
                width: original.width,
                total: original.total,
                full_row: false,
                layout: original.layout,
            };
            path.insert(&mut cols);
            cols
        };
        let cols = build(path);
        assert!(!cols.layout.visible(Column::Cloud));
        assert_eq!(
            cols.cell(row, Column::Name),
            original.cell(row, Column::Name)
        );
        assert_eq!(
            cols.cell(row, Column::Size).left(),
            original.cell(row, Column::Size).left() + 420.
        );
        let target = cols.cell(row, Column::Size).center();
        path.after = path.target(&cols, row, target).unwrap();
        path.width = 320.;
        let changed = build(path);
        let size = changed.cell(row, Column::Size);
        assert_eq!(size, original.cell(row, Column::Size));
        assert_eq!(changed.cell(row, FULL_PATH).left(), size.right() + 8.);
        assert_eq!(changed.total, original.total + 320.);
        assert_eq!(
            path.target(&changed, row, changed.cell(row, Column::Name).center()),
            Some(Column::Name)
        );
    }
}
