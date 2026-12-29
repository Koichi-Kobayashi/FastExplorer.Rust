//! 詳細以外の表示も、一覧と同じ表示順・選択・アイコンキャッシュを使う。
use super::*;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Details,
    List,
    Tiles,
    Large,
    Medium,
    Small,
}
impl Mode {
    pub const CHOICES: [(Self, &'static str); 6] = [
        (Self::Details, "詳細"),
        (Self::List, "一覧"),
        (Self::Tiles, "タイル"),
        (Self::Large, "大アイコン"),
        (Self::Medium, "中アイコン"),
        (Self::Small, "小アイコン"),
    ];
    pub fn large_shell_icon(self) -> bool {
        !matches!(self, Self::Details | Self::List)
    }

    fn size(self, tab: &Tab) -> (f32, f32) {
        match self {
            Self::Details | Self::List => (0.0, tab.icon_side()),
            Self::Tiles => (240.0, 48.0),
            Self::Large => (160.0, 128.0),
            Self::Medium => (120.0, 64.0),
            Self::Small => (96.0, 32.0),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub width: f32,
    pub height: f32,
    pub stride: usize,
    pub rows: usize,
}

impl Grid {
    pub fn new(tab: &Tab, area: Rect) -> Option<Self> {
        if tab.mode == Mode::Details {
            return None;
        }
        let (width, icon) = tab.mode.size(tab);
        let height = match tab.mode {
            Mode::List => tab.row_height(),
            Mode::Tiles => 64.0f32.max(tab.row_height() * 2.0 + 8.0),
            _ => icon + tab.row_height() * 2.0 + 12.0,
        };
        // 先にスクロールバー用の余白を取って、最終行に到達したときの列数の変化を防ぐ。
        let usable = (area.width() - scroll::LIST_GUTTER).max(1.0);
        let stride = if width == 0.0 {
            1
        } else {
            ((usable / width).floor() as usize).max(1)
        };
        Some(Self {
            width: usable / stride as f32,
            height,
            stride,
            rows: tab.order.visible.len().div_ceil(stride),
        })
    }

    pub fn cell(self, origin: egui::Pos2, position: usize) -> Rect {
        rect(
            origin.x + (position % self.stride) as f32 * self.width,
            origin.y + (position / self.stride) as f32 * self.height,
            self.width,
            self.height,
        )
    }

    pub fn at(self, area: Rect, offset: f32, pos: egui::Pos2) -> Option<(usize, Rect)> {
        if !area.contains(pos) {
            return None;
        }
        let origin = area.min - vec2(0.0, offset);
        let col = ((pos.x - origin.x) / self.width) as usize;
        let row = ((pos.y - origin.y) / self.height) as usize;
        if col >= self.stride || row >= self.rows {
            return None;
        }
        let index = row * self.stride + col;
        Some((index, self.cell(origin, index)))
    }
}

impl ListView<'_> {
    pub(super) fn cards(
        &self,
        ui: &mut Ui,
        tab: &mut Tab,
        icons: &mut IconCache,
        grid: Grid,
        out: &mut Vec<Message>,
    ) -> std::ops::Range<usize> {
        let list = self.rect;
        let n = tab.order.visible.len();
        let mut sub = child(ui, list, "cards");
        if let Some(pos) = tab.reveal_position.take() {
            tab.offset = reveal_offset(tab.offset, list.height(), pos / grid.stride, grid.height);
        }
        let scroll = ScrollArea::vertical()
            .id_salt(("cards", tab.id, tab.mode))
            .auto_shrink([false, false])
            .vertical_scroll_offset(tab.offset)
            .animated(false)
            .show_rows(&mut sub, grid.height, grid.rows, |ui, range| {
                // eguiが指定する範囲は行単位。アイコンは1行に複数件あるので表示順の番号に戻す。
                let visible = range.start * grid.stride..(range.end * grid.stride).min(n);
                for row in range {
                    let (_, line) =
                        ui.allocate_space(vec2(grid.width * grid.stride as f32, grid.height));
                    for col in 0..grid.stride {
                        let pos = row * grid.stride + col;
                        let cell = grid.cell(line.min, col);
                        if pos >= n {
                            self.blank(ui, tab, cell.union(line.with_min_x(cell.left())), out);
                            break;
                        }
                        self.row(ui, tab, icons, pos, cell, out);
                    }
                }
                visible
            });
        tab.offset = scroll.state.clamped_offset().y;
        tab.horizontal_offset = 0.0;
        let bottom = list.top() + grid.rows as f32 * grid.height - tab.offset;
        if bottom < list.bottom() {
            self.blank(ui, tab, list.with_min_y(bottom), out)
        }
        scroll.inner
    }

    pub(super) fn card(
        &self,
        ui: &mut Ui,
        tab: &Tab,
        icons: &mut IconCache,
        index: usize,
        line: Rect,
        out: &mut Vec<Message>,
    ) {
        let entry = &tab.entries[index];
        let p = self.colors;
        let vertical = matches!(tab.mode, Mode::Small | Mode::Medium | Mode::Large);
        let side = tab.mode.size(tab).1.min((line.width() - 10.0).max(1.0));
        let icon = if vertical {
            rect(line.center().x - side * 0.5, line.top() + 6.0, side, side)
        } else {
            rect(line.left() + 6.0, line.center().y - side * 0.5, side, side)
        };
        let (image_alpha, name_alpha) = icons.cut.opacity(tab.history.current(), entry);
        let name_color = p.text.gamma_multiply(name_alpha);
        if let Some(id) = icons
            .overlays
            .texture(tab, index)
            .or_else(|| icons.image(entry))
        {
            ui.painter().image(
                id,
                icon,
                rect(0.0, 0.0, 1.0, 1.0),
                Color::WHITE.gamma_multiply(image_alpha),
            );
        } else {
            glyph(
                ui,
                icon,
                if entry.directory {
                    '\u{e8b7}'
                } else {
                    '\u{e7c3}'
                },
                p.muted.gamma_multiply(image_alpha),
                side * 0.8,
            );
        }
        let name = entry.name.to_string_lossy();
        let title = if vertical {
            line.shrink(5.0).with_min_y(icon.bottom() + 2.0)
        } else {
            let mut field = line
                .with_min_x(icon.right() + 7.0)
                .with_max_x(line.right() - 5.0);
            if tab.mode == Mode::Tiles {
                let detail = if entry.directory {
                    tr("フォルダー").into()
                } else {
                    format!("{}   {}", entry.kind(), display_size(entry))
                };
                label(
                    ui,
                    field
                        .with_min_y(field.center().y)
                        .with_max_y(field.center().y + tab.row_height()),
                    &detail,
                    p.muted,
                    tab.font_size - 1.0,
                );
                field = field
                    .with_max_y(field.center().y)
                    .with_min_y(field.center().y - tab.row_height());
            }
            field
        };
        if !title.is_positive() {
            return;
        }
        if let Some(edit) = self.edit.filter(
            |e| matches!(&e.kind,EditKind::Rename(path) if path.file_name()==Some(&entry.name)),
        ) {
            // アイコンの下は中央揃え。通常表示した名前の先頭に入力位置を合わせる。
            let field = if vertical {
                let layout = ui.painter().layout_no_wrap(
                    name.into_owned(),
                    FontId::proportional(tab.font_size),
                    p.text,
                );
                let x = title.left() + (title.width() - layout.size().x).max(0.0) * 0.5;
                title
                    .with_min_x(x)
                    .with_max_y(title.top() + layout.size().y)
            } else {
                title
            };
            self.rename_field.set(Some(editor(
                ui,
                field,
                edit,
                self.focus,
                rename_length(&edit.text, entry.directory),
                tab.font_size,
                out,
            )));
        } else if vertical {
            let mut job = egui::text::LayoutJob::simple(
                name.into_owned(),
                FontId::proportional(tab.font_size),
                name_color,
                title.width(),
            );
            job.halign = egui::Align::Center;
            job.wrap.max_rows = 2;
            job.wrap.break_anywhere = true;
            let galley = ui.painter().layout_job(job);
            ui.painter_at(title)
                .galley(title.center_top(), galley, name_color);
        } else {
            label(ui, title, &name, name_color, tab.font_size)
        }
    }
}
