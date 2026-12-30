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
    Content,
}
impl Mode {
    pub const CHOICES: [(Self, &'static str); 7] = [
        (Self::Details, "詳細"),
        (Self::List, "一覧"),
        (Self::Tiles, "タイル"),
        (Self::Large, "大アイコン"),
        (Self::Medium, "中アイコン"),
        (Self::Small, "小アイコン"),
        (Self::Content, "コンテンツ表示"),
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
            Self::Content => (0.0, 128.0),
        }
    }
}

// WPF の ContentViewModelTemplate は外側余白 4、枠 1、内側余白 12。
const CONTENT_INSET: f32 = 17.0;
const CONTENT_GAP: f32 = 16.0;

fn content_text_height(row: f32, name_rows: usize) -> f32 {
    // 長い名前は2行まで。サイズ・更新日時・拡張子との間に4、2、2の余白。
    row * (name_rows + 3) as f32 + 8.0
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
            Mode::Content => {
                icon.max(content_text_height(tab.row_height(), 2)) + CONTENT_INSET * 2.0
            }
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
        let content = tab.mode == Mode::Content;
        let inset = if content { CONTENT_INSET } else { 6.0 };
        let available = if content {
            // 分割してもテキスト側に幅を残す。行高は変えず、描画とヒット判定を一致させる。
            (line.width() - 2.0 * inset - CONTENT_GAP) / 3.0
        } else {
            line.width() - 10.0
        };
        let side = tab.mode.size(tab).1.min(available.max(1.0));
        let icon = if vertical {
            rect(line.center().x - side * 0.5, line.top() + 6.0, side, side)
        } else {
            rect(
                line.left() + inset,
                line.center().y - side * 0.5,
                side,
                side,
            )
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
        let field = if vertical {
            line.shrink(5.0).with_min_y(icon.bottom() + 2.0)
        } else if content {
            line.with_min_x(icon.right() + CONTENT_GAP)
                .with_max_x(line.right() - inset)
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
        if !field.is_positive() {
            return;
        }
        let name = entry.name.to_string_lossy();
        let edit = self.edit.filter(
            |e| matches!(&e.kind,EditKind::Rename(path) if path.file_name()==Some(&entry.name)),
        );
        if let Some(edit) = edit {
            // アイコンの下は中央揃え。通常表示した名前の先頭に入力位置を合わせる。
            let field = if vertical {
                let layout = ui.painter().layout_no_wrap(
                    name.into_owned(),
                    FontId::proportional(tab.font_size),
                    p.text,
                );
                let x = field.left() + (field.width() - layout.size().x).max(0.0) * 0.5;
                field
                    .with_min_x(x)
                    .with_max_y(field.top() + layout.size().y)
            } else if content {
                self.content_text(ui, tab, entry, field, 1)
            } else {
                field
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
        } else if vertical || content {
            let mut job = egui::text::LayoutJob::simple(
                name.into_owned(),
                FontId::proportional(tab.font_size),
                name_color,
                field.width(),
            );
            if vertical {
                job.halign = egui::Align::Center;
            }
            job.wrap.max_rows = 2;
            job.wrap.break_anywhere = true;
            let galley = ui.painter().layout_job(job);
            let (title, origin) = if vertical {
                (field, field.center_top())
            } else {
                let title = self.content_text(ui, tab, entry, field, galley.rows.len());
                let origin = Align2::LEFT_CENTER
                    .align_size_within_rect(galley.size(), title)
                    .min;
                (title, origin)
            };
            ui.painter_at(title).galley(origin, galley, name_color);
        } else {
            label(ui, field, &name, name_color, tab.font_size)
        }
    }

    // 詳細表示と同じサイズ・日時・拡張子を、画面内の行だけで整形する。
    // 名前の領域を返し、通常表示と F2 の編集欄で共有する。
    fn content_text(
        &self,
        ui: &Ui,
        tab: &Tab,
        entry: &Entry,
        field: Rect,
        name_rows: usize,
    ) -> Rect {
        let row = tab.row_height();
        let top = field.center().y - content_text_height(row, name_rows) * 0.5;
        let title = strip(field, top, row * name_rows as f32);
        let size = strip(field, title.bottom() + 4.0, row);
        let date = strip(field, size.bottom() + 2.0, row);
        let extension = strip(field, date.bottom() + 2.0, row);
        let paint = |area: Rect, text: String| {
            if !area.is_positive() || !ui.is_rect_visible(area) {
                return;
            }
            let color = self.colors.muted;
            let mut job = egui::text::LayoutJob::simple(
                text,
                FontId::proportional(tab.font_size),
                color,
                area.width(),
            );
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let galley = ui.painter().layout_job(job);
            let pos = area.left_center() - vec2(0.0, galley.size().y * 0.5);
            ui.painter_at(area).galley(pos, galley, color);
        };
        paint(size, display_size(entry));
        if entry.modified != 0 && ui.is_rect_visible(date) {
            paint(date, self.clock.text(entry.modified));
            if let Some(delay) = self.clock.refresh_after(entry.modified) {
                ui.ctx().request_repaint_after(delay);
            }
        }
        if let Some(kind) = kind_text(entry) {
            paint(extension, kind);
        }
        title
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dates, session::Session, worker::Workers};
    use std::sync::Arc;

    #[test]
    fn content_command_uses_one_column_and_roundtrips_the_tab_mode() {
        let mut app = Explorer::create(None);
        let workers = Workers::new(Default::default());
        app.tabs[0].history.visit(r"C:\資料".into());
        app.execute_here("/view content", &workers);
        let tab = &mut app.tabs[0];
        assert_eq!(tab.mode, Mode::Content);
        assert!(Mode::CHOICES.contains(&(Mode::Content, "コンテンツ表示")));
        assert!(tab.mode.large_shell_icon());
        assert_eq!(tab.mode.size(tab).1, 128.);
        Arc::get_mut(&mut tab.order).unwrap().visible = Arc::new(vec![2, 1, 0]);
        for (width, font) in [(240., 24.), (1200., 13.), (2400., 8.)] {
            tab.font_size = font;
            let area = rect(12., 20., width, 480.);
            let grid = Grid::new(tab, area).unwrap();
            assert_eq!((grid.stride, grid.rows), (1, 3));
            assert!(grid.height >= 128. + CONTENT_INSET * 2.);
            assert!(grid.height >= content_text_height(tab.row_height(), 2));
            let offset = grid.height;
            let (index, row) = grid.at(area, offset, area.min + vec2(8., 10.)).unwrap();
            assert_eq!(index, 1);
            assert_eq!(row, grid.cell(area.min, 0));
        }
        let mut bytes = Vec::new();
        Session::capture(&app, None).write_to(&mut bytes).unwrap();
        let state = Session::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
        assert_eq!(state.tabs[0].mode, Mode::Content);
        app.execute_here("/view details", &workers);
        assert_eq!(app.tabs[0].mode, Mode::Details);
    }

    #[test]
    fn content_paints_wrapped_names_size_date_and_original_extension_in_order() {
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        app.preferences.dates = dates::Format::Universal;
        let tab = &mut app.tabs[0];
        tab.history.visit(r"C:\資料".into());
        tab.mode = Mode::Content;
        let name = format!("{}.TxT", "資料".repeat(78));
        let modified = 133_800_000_000_000_000;
        tab.entries = Arc::new(vec![
            Entry::new(name.clone().into(), 0, 1025, modified),
            Entry::new("folder.tmp".into(), FILE_ATTRIBUTE_DIRECTORY.0, 0, 0),
        ]);
        Arc::get_mut(&mut tab.order).unwrap().visible = Arc::new(vec![0, 1]);
        let mut screen = Screen::default();
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect(0., 0., 1050., 650.)),
                ..Default::default()
            },
            |ui| {
                screen.draw(ui, &mut app);
            },
        );
        frame.textures_delta.clear();
        let find = |value: &str| {
            frame.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == value => Some(t),
                _ => None,
            })
        };
        let date = dates::Clock::new(app.preferences.dates).text(modified);
        let title = find(&name).unwrap();
        assert_eq!(title.galley.rows.len(), 2);
        let mut bottom = title.pos.y + title.galley.size().y;
        for value in ["2 KB", date.as_str(), ".TxT", "folder.tmp", "<DIR>"] {
            let text = find(value).unwrap_or_else(|| panic!("{value}"));
            assert_eq!(text.pos.x, title.pos.x);
            assert!(text.pos.y > bottom);
            bottom = text.pos.y + text.galley.size().y;
        }
        assert!(find(".tmp").is_none());
    }
}
