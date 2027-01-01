//! 見出しと行、矩形選択、UI Automation が同じ列の並びと幅を使用する。
use super::*;

fn title(field: Field) -> (&'static str, &'static str) {
    match field {
        Field::Name => (tr("名前"), "column-key/name"),
        Field::Origin => (tr("元の場所"), "column-key/original"),
        Field::Deleted => (tr("削除日時"), "column-key/deleted"),
        Field::Size => (tr("サイズ"), "column-key/size"),
        Field::Kind => (tr("種類"), "column-key/type"),
        Field::Modified => (tr("更新日時"), "column-key/modified"),
    }
}

pub(super) struct Cell {
    pub field: Field,
    pub caption: (&'static str, &'static str),
    left: f32,
    pub width: f32,
}

impl Cell {
    pub fn cell(&self, line: Rect) -> Rect {
        rect(
            line.left() + self.left + 5.,
            line.top(),
            self.width - 10.,
            line.height(),
        )
    }
}

pub(super) struct Columns {
    layout: Layout,
    pub visible: Vec<Cell>,
    pub width: f32,
}

impl Columns {
    pub fn new(settings: &columns::Settings, custom: &[f32; 6]) -> Self {
        let layout = settings.layout;
        let mut visible = Vec::with_capacity(6);
        let mut left = 0.;
        for field in layout.bin_order().filter(|&f| layout.bin_visible(f)) {
            let w = custom[field as usize];
            let width = if w > 0. { w } else { settings.bin_width(field) };
            visible.push(Cell {
                field,
                caption: title(field),
                left,
                width,
            });
            left += width;
        }
        Self {
            layout,
            visible,
            width: left,
        }
    }

    pub fn interact(
        &self,
        ui: &Ui,
        column: &Cell,
        response: &Response,
        widths: &mut [f32; 6],
        p: Palette,
        out: &mut Vec<Message>,
    ) {
        let field = column.field;
        let r = response.rect;
        let header = ui.max_rect();
        response.context_menu(|ui| {
            for key in self.layout.bin_order() {
                let mut visible = self.layout.bin_visible(key);
                if ui
                    .add_enabled(
                        key != Field::Name,
                        egui::Checkbox::new(&mut visible, title(key).0),
                    )
                    .changed()
                {
                    out.push(Message::Columns(key.visibility(visible)));
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(tr("このフォルダーの列幅を元に戻す")).clicked() {
                *widths = Default::default();
                ui.close();
            }
            if ui.button(tr("表示列と順序を元に戻す")).clicked() {
                out.push(Message::Columns(Change::ResetLayout));
                ui.close();
            }
        });
        let grip = rect(r.right(), r.top(), 10., r.height());
        let resize = ui
            .interact(grip, response.id.with("width"), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeColumn);
        ui.painter().vline(
            grip.center().x,
            r.top() + 4.0..=r.bottom() - 4.,
            if resize.hovered() || resize.dragged() {
                (2., p.accent)
            } else {
                (1., p.stroke)
            },
        );
        if resize.dragged_by(egui::PointerButton::Primary) {
            widths[field as usize] =
                (column.width + resize.drag_delta().x).clamp(columns::MIN_WIDTH, 10000.);
        } else if resize.double_clicked() {
            widths[field as usize] = 0.;
        }
        if field != Field::Name
            && (response.dragged() || response.drag_stopped())
            && let Some(pos) = response
                .interact_pointer_pos()
                .filter(|p| header.contains(*p))
            && let Some(target) = self.visible.iter().find(|other| {
                other.field != Field::Name
                    && other.field != field
                    && other.cell(header).expand2(vec2(5., 0.)).contains(pos)
            })
        {
            let edge = if target.left > column.left {
                target.left + target.width
            } else {
                target.left
            };
            ui.painter()
                .vline(header.left() + edge, header.y_range(), (2., p.accent));
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                out.push(Message::Columns(Change::BinMove(field, target.field)));
            }
        }
    }
}
