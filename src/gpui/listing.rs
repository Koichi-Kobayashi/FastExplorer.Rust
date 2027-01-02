//! 表示中の行だけを組み立てる。アイコン表示では横一列のタイルを仮想化の一行とする。
use super::{
    Explorer,
    columns::{Columns, HEADER, Mode, RowHit},
    model::{Action, Tab},
    view::{Palette, glyph},
};
use crate::{
    cloud::Status,
    dates::Clock,
    icon_worker::{ByState, Process, SIZE, STEP, Strip},
    language::{column_title, tr},
    sections,
};
use fast_explorer::{
    entries::{self, Column, Entry},
    icons::{self, IconKey},
};
use gpui::{
    AnyElement, ClickEvent, Context, Div, Image, ImageFormat, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, RenderImage, ScrollEvent, Stateful, div, img,
    prelude::*, px, rgb, uniform_list,
};
use std::{
    collections::HashMap,
    ffi::OsString,
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const MAX_ICONS: usize = 256;
const SCROLLBAR_WIDTH: f32 = 10.;

#[derive(Default)]
struct Picture {
    icon: Option<Arc<RenderImage>>,
    sync: Option<Arc<image::RgbaImage>>,
    status: Status,
    strip: Option<Strip<Arc<RenderImage>>>,
}

// 一回の描画では同じ現在日時を使い、相対時刻の切り替わりが最も近い行に合わせる。
struct VisibleDates {
    clock: Clock,
    next: Option<Duration>,
}
impl VisibleDates {
    fn format(&mut self, time: u64) -> String {
        if time == 0 {
            return String::new();
        }
        if let Some(after) = self.clock.refresh_after(time) {
            self.next = Some(self.next.map_or(after, |previous| previous.min(after)));
        }
        self.clock.text(time)
    }
}

struct StatusHint {
    palette: Palette,
    text: String,
}

impl Render for StatusHint {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .max_w(px(380.))
            .p(px(8.))
            .rounded_md()
            .shadow_md()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .text_color(rgb(p.text))
            .text_size(px(13.))
            .child(self.text.clone())
    }
}

pub(super) fn render_image(mut bitmap: image::RgbaImage) -> Arc<RenderImage> {
    // GPUI のテクスチャは BGRA。透過率は Windows Shell から取得したまま使う。
    for pixel in bitmap.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new([image::Frame::new(bitmap)]))
}

#[derive(Default)]
pub struct Icons {
    // uniform_list の高さ測定用の行を除いた、直近の描画範囲。
    visible_rows: Range<usize>,
    cache: HashMap<IconKey, Option<Arc<Image>>>,
    loading: bool,
    process: Arc<Mutex<Option<Process>>>,
    source: Option<(u64, usize, bool, bool)>,
    pictures: HashMap<OsString, Picture>,
    sync_icons: ByState<Option<Arc<RenderImage>>>,
    viewport: Range<usize>,
    ticket: Arc<AtomicU64>,
    running: bool,
    release_registered: bool,
    marquee: Option<Marquee>,
    file_drag: bool,
}

impl Icons {
    pub(super) fn selecting(&self) -> bool {
        self.marquee.is_some() || self.file_drag
    }

    pub(super) fn begin_file_drag(&mut self) {
        // 名前セルをつかんだ時は矩形選択に切り替えない。
        self.marquee = None;
        self.file_drag = true;
    }

    fn retain(&mut self, keep: impl Fn(&OsString) -> bool, cx: &mut gpui::App) {
        self.pictures.retain(|name, item| {
            if keep(name) {
                return true;
            }
            if let Some(icon) = item.icon.take() {
                cx.drop_image(icon, None);
            }
            if let Some(strip) = item.strip.take() {
                cx.drop_image(strip.image, None);
            }
            false
        });
    }

    fn reset(&mut self, source: Option<(u64, usize, bool, bool)>, cx: &mut gpui::App) {
        if self.source != source {
            self.source = source;
            self.retain(|_| false, cx);
            self.ticket.fetch_add(1, Ordering::Relaxed);
            self.running = false;
            self.viewport = 0..0;
            self.marquee = None;
        }
    }

    fn fetch(
        paths: Vec<PathBuf>,
        pipe: &mut Option<Process>,
        cloud: bool,
        large: bool,
        cancelled: impl Fn() -> bool,
    ) -> Vec<(OsString, Picture)> {
        let mut result = Vec::new();
        if cancelled() {
            return result;
        }
        if pipe
            .as_mut()
            .is_none_or(|p| !matches!(p.child.try_wait(), Ok(None)))
        {
            *pipe = Process::start().ok();
        }
        for path in paths {
            if cancelled() {
                break;
            }
            let Some(name) = path.file_name() else {
                continue;
            };
            let item = match pipe.as_mut().map(|p| p.fetch(&path, cloud, large)) {
                Some(Ok((image, status, sync, strip))) => Picture {
                    sync,
                    icon: image.map(render_image),
                    status,
                    strip: strip.map(|s| s.map(render_image)),
                },
                // 拡張が異常終了した場合も同じ行を繰り返し問い合わせない。
                _ => {
                    *pipe = None;
                    Picture::default()
                }
            };
            result.push((name.to_owned(), item));
        }
        result
    }
}

impl Explorer {
    fn overlays(&mut self, range: &Range<usize>, cx: &mut Context<Self>) {
        if self.tab().loading || range.is_empty() {
            return;
        }
        let cloud = self.columns.shown(Column::Cloud);
        let large = self.columns.mode().large();
        let source = (self.tab().id, self.tab().listing_id(), cloud, large);
        self.icons.reset(Some(source), cx);
        let moved = self.icons.viewport != *range;
        if moved {
            self.icons.viewport = range.clone();
            self.icons.running = false;
            self.icons.ticket.fetch_add(1, Ordering::Relaxed);
        }
        if self.icons.running {
            return;
        }
        let tab = &self.pages[self.active].tab;
        let paths = range
            .clone()
            .filter_map(|i| tab.entry(i))
            .filter(|entry| !self.icons.pictures.contains_key(&entry.name))
            .take(24)
            .map(|entry| tab.path().join(&entry.name))
            .collect::<Vec<_>>();
        if paths.is_empty() {
            return;
        }
        if self.icons.pictures.len() + paths.len() > 512 {
            self.icons.retain(
                |name| {
                    range
                        .clone()
                        .any(|i| tab.entry(i).is_some_and(|e| &e.name == name))
                },
                cx,
            );
        }
        let generation = self.icons.ticket.clone();
        let current = generation.load(Ordering::Relaxed);
        let process = self.icons.process.clone();
        self.icons.running = true;
        // スクロール通過中の行に高価な Shell 問い合わせを行わない。
        let timer = moved.then(|| cx.background_executor().timer(Duration::from_millis(110)));
        let task = cx.background_spawn(async move {
            if let Some(delay) = timer {
                delay.await;
            }
            let cancelled = || generation.load(Ordering::Relaxed) != current;
            if cancelled() {
                return vec![];
            }
            let Ok(mut handle) = process.lock() else {
                return vec![];
            };
            Icons::fetch(paths, &mut handle, cloud, large, cancelled)
        });
        cx.spawn(async move |this, cx| {
            let results = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.icons.ticket.load(Ordering::Relaxed) == current {
                    this.icons.running = false;
                    if !results.is_empty() {
                        for (name, mut item) in results {
                            // 行の破棄とは独立に、同期画像は状態ごとに一度だけ GPU に登録する。
                            if let (Some(code), Some(sync)) =
                                (item.status.sync_code(), item.sync.take())
                            {
                                this.icons.sync_icons[code]
                                    .get_or_insert_with(|| render_image((*sync).clone()));
                            }
                            this.icons.pictures.insert(name, item);
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
    fn request_icons(&mut self, range: &Range<usize>, cx: &mut Context<Self>) {
        if self.icons.loading {
            return;
        }
        let mut keys = Vec::new();
        for i in range.clone() {
            let Some(entry) = self.tab().entry(i) else {
                continue;
            };
            let key = IconKey::for_entry(entry);
            if !self.icons.cache.contains_key(&key) && !keys.contains(&key) {
                keys.push(key);
                if keys.len() == 16 {
                    break;
                }
            }
        }
        if keys.is_empty() {
            return;
        }
        self.icons.loading = true;
        let task = cx.background_spawn(async move {
            icons::load_batch(keys, || false)
                .into_iter()
                .map(|(key, bytes)| {
                    (
                        key,
                        bytes.map(|bytes| {
                            Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
                        }),
                    )
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let batch = task.await;
            let _ = this.update(cx, |this, cx| {
                let cache = &mut this.icons.cache;
                if cache.len() + batch.len() > MAX_ICONS {
                    cache.clear();
                }
                cache.extend(batch);
                this.icons.loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    fn picture(&self, entry: &Entry, p: Palette, opacity: f32) -> AnyElement {
        let size = px(self.columns.icon_size());
        if let Some(icon) = self
            .icons
            .pictures
            .get(&entry.name)
            .and_then(|item| item.icon.as_ref())
        {
            return img(icon.clone())
                .opacity(opacity)
                .size(size)
                .flex_shrink_0()
                .into_any_element();
        }
        match self.icons.cache.get(&IconKey::for_entry(entry)) {
            Some(Some(image)) => img(image.clone())
                .opacity(opacity)
                .size(size)
                .flex_shrink_0()
                .into_any_element(),
            _ => glyph(if entry.directory {
                "\u{e8b7}"
            } else {
                "\u{e7c3}"
            })
            .opacity(opacity)
            .text_color(rgb(p.sub))
            .size(size)
            .text_size(size)
            .into_any_element(),
        }
    }

    fn detail_cell(&self, width: f32, p: Palette) -> Div {
        Columns::cell(width).when(self.columns.options.vertical, |d| {
            d.border_r_1().border_color(rgb(p.line))
        })
    }

    fn cloud_status(
        &self,
        row: usize,
        entry: &Entry,
        width: f32,
        p: Palette,
        accessible: bool,
    ) -> Stateful<Div> {
        let mut cell = self
            .detail_cell(width, p)
            .id(("cloud-status", row))
            .px(px(1.))
            .gap(px(2.));
        let Some(item) = self.icons.pictures.get(&entry.name) else {
            return cell;
        };
        let state = item.status;
        if let Some(strip) = item
            .strip
            .as_ref()
            .filter(|s| s.fits(width, state.shared()))
        {
            cell = cell.child(
                img(strip.image.clone())
                    .w(px(strip.width()))
                    .h(px(SIZE))
                    .flex_shrink_0(),
            );
        } else if let Some(sync) = state
            .sync_code()
            .and_then(|code| self.icons.sync_icons[code].as_ref())
        {
            cell = cell.child(img(sync.clone()).size(px(SIZE)).flex_shrink_0());
        } else if let Some((icon, _)) = state.detail() {
            let color = match state.0 & 127 {
                2 | 3 => {
                    if p.dark {
                        0x57d68f
                    } else {
                        0x188343
                    }
                }
                7 => {
                    if p.dark {
                        0xff8181
                    } else {
                        0xc12c2c
                    }
                }
                8 => 0xd0860e,
                _ => p.accent,
            };
            cell = cell.child(
                div()
                    .font_family("Segoe Fluent Icons")
                    .text_size(px(15.))
                    .text_color(rgb(color))
                    .child(icon.to_string()),
            );
        }
        let labels = item.strip.as_ref().map(|strip| strip.labels.clone());
        let reserved = if state.0 & 127 != 0 { STEP } else { 0. };
        cell.when(state.shared() && width >= reserved + SIZE + 2., |d| {
            d.child(
                glyph("\u{e716}")
                    .size(px(SIZE))
                    .text_size(px(SIZE))
                    .flex_shrink_0()
                    .text_color(rgb(p.sub)),
            )
        })
        .when(state.0 != 0 || labels.is_some(), |d| {
            let describe = move || {
                [
                    state.detail().map_or("", |pair| pair.1),
                    labels.as_deref().unwrap_or_default(),
                    if state.shared() {
                        tr("Windowsで共有中")
                    } else {
                        ""
                    },
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
            };
            d.when(accessible, |d| {
                d.role(gpui::Role::Cell).aria_label(format!(
                    "{}  {}",
                    column_title(Column::Cloud),
                    describe()
                ))
            })
            .tooltip(move |_, cx| {
                let text = describe();
                cx.new(|_| StatusHint { palette: p, text }).into()
            })
        })
    }

    fn detail_text(
        &self,
        col: Column,
        entry: &Entry,
        row: usize,
        dates: &mut VisibleDates,
    ) -> String {
        match col {
            Column::Name => entry.name.to_string_lossy().into_owned(),
            Column::Size => entries::display_size(entry),
            Column::Kind => entry.kind().to_owned(),
            Column::Modified => dates.format(entry.modified),
            Column::Created => dates.format(entry.created),
            Column::Tags => self.row_tags(row),
            Column::Cloud => String::new(),
        }
    }

    // 列境界のダブルクリック時だけ実際のフォントで測る。全件走査や追加の Shell 取得は行わない。
    pub(super) fn fit_column(&mut self, column: Column, window: &gpui::Window) {
        let mut style = window.text_style();
        style.font_family = "Yu Gothic UI".into();
        let measure = |text: String, size| {
            let run = style.to_run(text.len());
            f32::from(
                window
                    .text_system()
                    .shape_line(text.into(), px(size), &[run], None)
                    .width,
            )
        };
        let mut dates = VisibleDates {
            clock: Clock::new(self.columns.options.dates),
            next: None,
        };
        let header = measure(crate::language::column_title(column).into(), 13.) + 36.;
        let width = fitted_width(header, self.icons.visible_rows.clone(), |row| {
            let Some(entry) = self.tab().entry(row) else {
                return 0.;
            };
            if column == Column::Cloud {
                return self.icons.pictures.get(&entry.name).map_or(0., |item| {
                    item.strip.as_ref().map_or(SIZE, |strip| strip.width())
                        + if item.status.shared() { STEP } else { 0. }
                        + 4.
                });
            }
            let icon = if column == Column::Name {
                self.columns.icon_size() + 7.
            } else {
                0.
            };
            measure(
                self.detail_text(column, entry, row, &mut dates),
                self.columns.font_size(),
            ) + icon
                + 20.
        });
        self.columns.set_width(column, width);
    }

    fn build_row(
        &self,
        i: usize,
        p: Palette,
        dates: &mut VisibleDates,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let tab = self.tab();
        let selected = self
            .icons
            .marquee
            .filter(|m| m.active)
            .map_or_else(|| tab.selected(i), |m| m.selected(tab, i));
        let mode = self.columns.mode();
        let tile = mode != Mode::Details;
        let highlight_name = !tile && self.general.name_only;
        let key = if window.is_a11y_active() {
            super::accessibility::file_key(tab, i)
        } else {
            None
        };
        let mut row = div()
            .id(("file", key.unwrap_or(i as u64)))
            .h(px(self.columns.row_height()))
            .text_size(px(self.columns.font_size()))
            .line_height(px(self.columns.font_size() * 1.4))
            .flex()
            .items_center()
            .when(!mode.large(), |d| d.w_full())
            .when(
                mode == Mode::Details && self.columns.options.horizontal,
                |d| d.border_b_1().border_color(rgb(p.line)),
            )
            .when(tile, |d| d.rounded_md().gap(px(6.)).px(px(5.)))
            .when(mode.large(), |d| {
                d.w(px(self.columns.tile_width())).flex_shrink_0()
            })
            .when(mode.vertical(), |d| d.flex_col().justify_center())
            .when(!highlight_name && selected, |d| d.bg(rgb(p.select)))
            .when(!highlight_name && !selected, |d| {
                d.hover(|s| s.bg(rgb(p.hover)))
            });
        let Some(entry) = tab.entry(i) else {
            return row;
        };
        let edit = self.rename_input(i);
        let editing = edit.is_some();
        let name = gpui::SharedString::from(entry.name.to_string_lossy().into_owned());
        if let Some(key) = key {
            row = self.accessible_row(
                row,
                name.clone(),
                super::accessibility::Row {
                    position: i,
                    key,
                    selected,
                    current: tab.header.is_none() && tab.cursor == Some(i),
                },
                window,
                cx,
            );
        }
        let (icon_alpha, name_alpha) = self.cut.opacity(tab.history.current(), entry);
        let label = if let Some(input) = edit {
            div()
                .flex_1()
                .min_w_0()
                .when(mode.vertical(), |d| {
                    d.w_full()
                        .flex_none()
                        .h(px(self.columns.font_size().max(16.) + 8.))
                })
                .on_mouse_down_out(cx.listener(Self::dismiss_rename))
                .child(input)
        } else {
            div()
                .opacity(name_alpha)
                .truncate()
                .when(tile, |d| d.max_w_full())
                .child(name)
        };
        let picture = self.picture(entry, p, icon_alpha);
        if tile {
            row = row.child(picture);
            if mode == Mode::Tiles && !editing {
                let secondary = if entry.directory {
                    tr("フォルダー").to_owned()
                } else {
                    format!("{}  {}", entry.kind(), entries::display_size(entry))
                };
                row = row.child(
                    div()
                        .flex()
                        .min_w_0()
                        .flex_1()
                        .flex_col()
                        .child(label)
                        .child(div().truncate().text_color(rgb(p.sub)).child(secondary)),
                );
            } else {
                row = row.child(label);
            }
            if !editing {
                row = self.drag_source(row, i, p, cx);
            }
        } else {
            // 名前列は常に先頭。並べ替えは見えている付加情報列にだけ適用する。
            let mut columns = self.columns.columns();
            if let Some((_, width)) = columns.next() {
                let name = self
                    .detail_cell(width, p)
                    .gap(px(7.))
                    .child(picture)
                    .child(label);
                row = if editing {
                    row.child(name)
                } else {
                    let name = name
                        .id(("drag-name", i))
                        .when(highlight_name && selected, |d| d.bg(rgb(p.select)))
                        .when(highlight_name && !selected, |d| {
                            d.hover(|s| s.bg(rgb(p.hover)))
                        });
                    let name = self.drag_source(name, i, p, cx);
                    // サイズや日付の上にドロップしたファイルを子フォルダーに入れない。
                    row.child(if entry.directory {
                        self.drop_target(name, Some(i), p, cx)
                    } else {
                        name
                    })
                };
            }
            for (offset, (col, width)) in columns.enumerate() {
                if col == Column::Cloud {
                    row = row.child(
                        self.cloud_status(i, entry, width, p, key.is_some())
                            .aria_column_index(offset + 1),
                    );
                    continue;
                }
                let value = self.detail_text(col, entry, i, dates);
                let cell = self
                    .detail_cell(width, p)
                    .when(col == Column::Size, |d| d.justify_end());
                row = if key.is_some() {
                    row.child(
                        cell.id(("file-cell", col as usize))
                            .role(gpui::Role::Cell)
                            .aria_column_index(offset + 1)
                            .aria_label(format!("{}  {}", column_title(col), value))
                            .child(div().truncate().child(value)),
                    )
                } else {
                    row.child(cell.child(div().truncate().child(value)))
                };
            }
        }
        if editing {
            return row
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation());
        }
        if !tile && tab.row_focus && tab.cursor == Some(i) {
            // 名前列の選択背景よりも手前に枠を重ね、列や文字の配置を変えない。
            row = row.child(super::list_keys::focus_outline(p));
        }
        if tile && entry.directory {
            row = self.drop_target(row, Some(i), p, cx);
        }
        row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let row = (this.row_hit(e.position) == RowHit::Item).then_some(i);
                this.file_menu(row, e.position, window, cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                if this.row_hit(e.position) == RowHit::Item
                    && this.tab().entry(i).is_some_and(|e| e.directory)
                {
                    this.open(i, true, window, cx);
                }
            }),
        )
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if cx.has_active_drag() {
                return;
            }
            cx.stop_propagation();
            this.focus_list(window, cx);
            let mods = event.modifiers();
            let hit = this.row_hit(event.position());
            let double = event.click_count() == 2 && !mods.control && !mods.shift;
            if hit == RowHit::Background {
                this.pages[this.active].tab.clear_selection();
            } else {
                this.pages[this.active]
                    .tab
                    .select(i, mods.control, mods.shift);
            }
            if double {
                match hit {
                    RowHit::Item => this.open(i, false, window, cx),
                    RowHit::SelectOnly | RowHit::Background => this.go(Action::Up, cx),
                }
            }
        }))
    }

    fn rows(
        &mut self,
        range: Range<usize>,
        p: Palette,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        let count = self.tab().len();
        let columns = self.columns.items_per_row();
        let grouped = !self.tab().sections().is_empty();
        let entries = if grouped {
            self.tab().before(range.start)..self.tab().before(range.end)
        } else {
            range.start * columns..(range.end * columns).min(count)
        };
        let measured = range.start == 0 && range.len() == 1 && self.tab().lines() > columns;
        if !measured {
            self.icons.visible_rows = entries.clone();
            self.request_icons(&entries, cx);
            self.overlays(&entries, cx);
        }
        let mut dates = VisibleDates {
            clock: Clock::new(self.columns.options.dates),
            next: None,
        };
        let fixed = self.columns.fixed_row_width();
        let rows = if grouped {
            // 見出しにはアイコンを要求しない。非表示のグループを含む場合も
            // 項目番号は連続するので、ファイル行を 1 件描くごとにだけ進める。
            let mut row = entries.start;
            range
                .map(|line| {
                    if let Some(index) = sections::section(self.tab().sections(), line) {
                        self.section_header(index, p, cx).when(
                            self.focus.is_focused(window)
                                && self
                                    .tab()
                                    .header_focused(&self.tab().sections()[index].label),
                            |d| d.aria_active_descendant(),
                        )
                    } else {
                        let item = self
                            .build_row(row, p, &mut dates, window, cx)
                            .when_some(fixed, |d, width| d.w(width));
                        row += 1;
                        item
                    }
                })
                .collect()
        } else if self.columns.mode().large() {
            range
                .map(|row| {
                    let start = row * columns;
                    div()
                        .id(("tile-row", row))
                        .flex()
                        .w_full()
                        .h(px(self.columns.row_height()))
                        .children(
                            (start..(start + columns).min(count))
                                .map(|i| self.build_row(i, p, &mut dates, window, cx)),
                        )
                })
                .collect()
        } else {
            entries
                .clone()
                .map(|i| {
                    self.build_row(i, p, &mut dates, window, cx)
                        .when_some(fixed, |d, width| d.w(width))
                })
                .collect()
        };
        if !measured {
            self.schedule_date_refresh(dates.next, cx);
        }
        // 最初の 1 行が見出しなら entries は空。高さ計測を初回一覧表示と誤認しない。
        if !grouped || !measured {
            self.measure(&entries, cx);
        }
        rows
    }
    fn schedule_date_refresh(&mut self, after: Option<Duration>, cx: &mut Context<Self>) {
        let Some(delay) = after else {
            self.columns.timer = None;
            return;
        };
        let until = Instant::now() + delay;
        if self
            .columns
            .timer
            .as_ref()
            .is_some_and(|(pending, _)| *pending <= until)
        {
            return;
        }
        let timer = cx.background_executor().timer(delay);
        let task = cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                this.columns.timer = None;
                cx.notify();
            });
        });
        self.columns.timer = Some((until, task));
    }

    fn measure(&mut self, range: &Range<usize>, cx: &mut Context<Self>) {
        if let Some(probe) = &mut self.probe
            && probe.record(&self.pages[self.active].tab, range, cx)
        {
            self.probe = None;
        }
    }

    fn marquee_point(&self, position: Point<Pixels>) -> Point<Pixels> {
        let handle = &self.pages[self.active].scroll.0.borrow().base_handle;
        position - handle.bounds().origin - handle.offset()
    }

    fn row_hit(&self, position: Point<Pixels>) -> RowHit {
        self.columns.row_hit(position.x, self.general.name_only)
    }

    fn start_selection(&mut self, e: &MouseDownEvent, gutter: bool) {
        self.icons.file_drag = false;
        self.icons.marquee = None;
        if self.tab().len() == 0 || self.tab().loading {
            return;
        }
        let start = self.marquee_point(e.position);
        // 列の位置はウィンドウ座標、表示行の位置はスクロールを戻した一覧内の座標。
        if !self.columns.can_start_marquee(
            e.position.x,
            start.y,
            self.tab().lines(),
            self.general.name_only,
            gutter,
        ) {
            return;
        }
        self.icons.marquee = Some(Marquee {
            start,
            end: start,
            active: false,
            append: e.modifiers.control,
            stride: self.columns.items_per_row(),
            height: self.columns.row_height(),
            width: if self.columns.mode().large() {
                self.columns.tile_width()
            } else {
                f32::INFINITY
            },
        });
    }

    fn move_selection(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !e.dragging() || cx.has_active_drag() {
            return;
        }
        if self.columns.drag_to(e.position.x) {
            cx.notify();
            return;
        }
        let Some(mut selection) = self.icons.marquee else {
            return;
        };
        let handle = self.pages[self.active]
            .scroll
            .0
            .borrow()
            .base_handle
            .clone();
        let bounds = handle.bounds();
        let dy = if e.position.y < bounds.top() + px(12.) {
            -self.columns.row_height()
        } else if e.position.y > bounds.bottom() - px(12.) {
            self.columns.row_height()
        } else {
            0.
        };
        if dy != 0. && selection.active {
            self.scroll_to(dy - f32::from(handle.offset().y), cx);
        }
        selection.end = self.marquee_point(e.position);
        let diff = selection.end - selection.start;
        selection.active |= diff.x.abs() >= px(4.) || diff.y.abs() >= px(4.);
        self.icons.marquee = Some(selection);
        if selection.active {
            cx.notify();
        }
    }

    pub(super) fn end_selection(&mut self, inside: bool, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.icons.file_drag) {
            // Esc で取り消した後のボタン解放もクリックとして扱わない。
            if inside && !cx.has_active_drag() {
                cx.stop_propagation();
            }
            return;
        }
        if self.columns.dragging() {
            self.end_column_drag(inside, cx);
            return;
        }
        let Some(selection) = self.icons.marquee.take().filter(|m| m.active) else {
            return;
        };
        // この mouse-up を「最後の行を単独クリック」として扱わない。
        cx.stop_propagation();
        selection.apply(&mut self.pages[self.active].tab);
        cx.notify();
    }

    fn decorate_selection(&self, list: Div, p: Palette) -> Div {
        let Some(selection) = self.icons.marquee.filter(|m| m.active) else {
            return list;
        };
        // 矩形はスクロールする実列と、その外側に固定した余白の両方にまたがる。
        let mut offset = self.pages[self.active]
            .scroll
            .0
            .borrow()
            .base_handle
            .offset();
        offset.x += self.columns.horizontal.offset().x;
        let a = selection.start + offset;
        let b = selection.end + offset;
        list.child(
            div()
                .absolute()
                .top(px(HEADER))
                .bottom_0()
                .left_0()
                .right(px(SCROLLBAR_WIDTH))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top(a.y.min(b.y))
                        .left(a.x.min(b.x))
                        .w((a.x - b.x).abs().max(px(1.)))
                        .h((a.y - b.y).abs().max(px(1.)))
                        .border_1()
                        .border_color(rgb(p.accent))
                        .bg(rgb(p.accent).opacity(0.14)),
                ),
        )
    }

    // 実列下の空白と、右端の空欄ではクリック・ドロップ・矩形選択を共用する。
    fn list_background(&self, gutter: bool, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let body = div()
            .id(if gutter { "selection-gutter" } else { "body" })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    this.focus_list(window, cx);
                    this.start_selection(e, gutter);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.file_menu(None, e.position, window, cx);
                }),
            )
            .on_click(cx.listener(|this, e: &ClickEvent, window, cx| {
                if cx.has_active_drag() {
                    return;
                }
                this.focus_list(window, cx);
                this.pages[this.active].tab.clear_selection();
                if e.click_count() == 2 {
                    this.go(Action::Up, cx);
                }
            }));
        self.drop_target(body, None, p, cx)
    }

    pub(super) fn scroll_columns(&self, delta: Pixels) {
        let handle = &self.columns.horizontal;
        let x = handle.offset().x + delta;
        handle.set_offset(gpui::point(
            x.clamp(-handle.max_offset().x.max(px(0.)), px(0.)),
            px(0.),
        ));
    }

    fn list_wheel(&mut self, e: &ScrollEvent, gutter: bool, cx: &mut Context<Self>) {
        if self.swipe_history(e, cx) {
            return;
        }
        let delta = e.delta.pixel_delta(px(24.));
        if e.modifiers.control && delta.y != px(0.) {
            self.columns.zoom(if delta.y > px(0.) { 10 } else { -10 });
            cx.stop_propagation();
            cx.notify();
        } else if e.modifiers.shift {
            self.scroll_columns(delta.y + delta.x);
            cx.stop_propagation();
            cx.notify();
        } else if gutter {
            // 余白の下には uniform_list がないので、同じ縦スクロール位置を動かす。
            let offset = self.pages[self.active]
                .scroll
                .0
                .borrow()
                .base_handle
                .offset()
                .y;
            self.scroll_to(-f32::from(offset + delta.y), cx);
            cx.stop_propagation();
        }
    }

    pub fn listing(&mut self, p: Palette, cx: &mut Context<Self>) -> Div {
        self.cut = self.workspace.update(cx, |workspace, cx| {
            workspace.poll_cut(cx);
            workspace.cut.snapshot.clone()
        });
        // 設定やタグが変わった場合だけ並べ替える。非表示タブは次回の表示まで処理しない。
        if self
            .tab()
            .needs_order_update(&self.library.borrow(), self.general.explorer_order)
            && let Some(job) = self.pages[self.active].tab.request(Action::UpdateOrder)
        {
            let job = job
                .with_folder_order(self.general.explorer_order)
                .with_tags(&self.library.borrow());
            Self::receive(cx.background_spawn(async move { job.run() }), cx);
        }
        if !self.icons.release_registered {
            // 分割ペインだけ閉じた場合も、残るウィンドウの画像キャッシュを解放する。
            cx.on_release(|this, cx| {
                this.icons.reset(None, cx);
                for slot in &mut this.icons.sync_icons {
                    if let Some(image) = slot.take() {
                        cx.drop_image(image, None);
                    }
                }
                this.preview.clear(cx);
            })
            .detach();
            self.icons.release_registered = true;
        }
        let page = &self.pages[self.active];
        let tab = &page.tab;
        let cloud = self
            .places
            .iter()
            .any(|place| place.cloud && under_root(tab.path(), &place.path));
        self.columns
            .bind(&page.list_style, &page.scroll.0.borrow().base_handle);
        self.columns.update_location(tab.path(), cloud);
        let mut content = div()
            .flex()
            .flex_col()
            .size_full()
            .min_w(px(self.columns.minimum_width()))
            .child(self.list_header(p, cx));
        let body = self
            .list_background(false, p, cx)
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden();
        // 全グループを閉じた状態でも、見出しから再び開けるようにする。
        let empty = tab.lines() == 0;
        if empty {
            let label = if tab.loading {
                tr("読み込み中…")
            } else if let Some(error) = &tab.error {
                error
            } else if tab.filtered() {
                tr("一致する項目はありません")
            } else {
                tr("このフォルダーは空です")
            };
            content = content.child(
                body.flex()
                    .justify_center()
                    .pt(px(42.))
                    .text_color(rgb(p.sub))
                    .child(label.to_owned()),
            );
            self.icons.reset(None, cx);
            self.columns.timer = None;
            self.measure(&(0..0), cx);
        } else {
            let scroller = uniform_list(
                ("files", tab.id),
                tab.lines().div_ceil(self.columns.items_per_row()),
                cx.processor(move |this, range, window, cx| this.rows(range, p, window, cx)),
            )
            .track_scroll(&page.scroll)
            .size_full();
            // uniform_list 本体のホイール処理より先に、修飾キー付きの入力だけを受け取る。
            let wheel = div().absolute().top_0().left_0().size_full().on_scroll(
                cx.listener(|this, e: &ScrollEvent, _, cx| this.list_wheel(e, false, cx)),
            );
            content = content.child(body.child(scroller).child(wheel));
        }
        // 幅はレイアウト確定後に読み、タイルの列数が変わった時だけ再描画する。
        let scrolled = div()
            .on_children_prepainted(cx.processor(
                |this, rects: Vec<gpui::Bounds<Pixels>>, _, cx| {
                    if let Some(rect) = rects.first()
                        && this.columns.update_viewport(f32::from(rect.size.width))
                    {
                        cx.notify();
                    }
                },
            ))
            .id("list-columns-scroll")
            .size_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.columns.horizontal)
            .child(content);
        // 実列がペインより広い時にも空欄を見せる。保存する列や並べ替えの対象には含めない。
        let gutter = self.columns.selection_gutter(self.general.name_only);
        let mut list = div()
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .pr(px(SCROLLBAR_WIDTH) + gutter.unwrap_or_default())
            .overflow_hidden()
            .on_mouse_move(
                cx.listener(|this, e: &MouseMoveEvent, _, cx| this.move_selection(e, cx)),
            )
            .capture_any_mouse_up(cx.listener(|this, e: &MouseUpEvent, _, cx| {
                if e.button == MouseButton::Left {
                    this.end_selection(true, cx);
                }
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.end_selection(false, cx)),
            )
            .child(self.accessible_list(scrolled, self.tab().len()));
        if let Some(width) = gutter {
            let blank = self
                .list_background(true, p, cx)
                .flex_1()
                .min_h_0()
                .on_scroll(
                    cx.listener(|this, e: &ScrollEvent, _, cx| this.list_wheel(e, true, cx)),
                );
            list = list.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(SCROLLBAR_WIDTH))
                    .w(width)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(HEADER))
                            .flex_shrink_0()
                            .bg(rgb(p.bar))
                            .border_b_1()
                            .border_color(rgb(p.line)),
                    )
                    .child(blank),
            );
        }
        if !empty {
            list = self.decorate_selection(list, p);
            list = list.child(
                div()
                    .absolute()
                    .top(px(HEADER))
                    .bottom_0()
                    .right_0()
                    .w(px(SCROLLBAR_WIDTH))
                    .child(self.scrollbar(p, cx)),
            );
        }
        self.with_column_menu(list, p, cx)
    }
}

fn under_root(path: &Path, root: &Path) -> bool {
    !root.as_os_str().is_empty()
        && path
            .ancestors()
            .any(|a| a == root || a.as_os_str().eq_ignore_ascii_case(root.as_os_str()))
}

// ドラッグ中はプレビューだけを更新する。大量の行を毎フレーム選択集合に追加しない。
#[derive(Clone, Copy)]
struct Marquee {
    start: Point<Pixels>,
    end: Point<Pixels>,
    stride: usize,
    width: f32,
    height: f32,
    append: bool,
    active: bool,
}

impl Marquee {
    fn row_span(self, row: usize, len: usize) -> Range<usize> {
        let left = (f32::from(self.start.x.min(self.end.x)) / self.width).floor() as usize;
        let right = (f32::from(self.start.x.max(self.end.x)) / self.width).ceil() as usize;
        let start = row * self.stride;
        (start + left.min(self.stride)).min(len)
            ..(start + right.max(left.saturating_add(1)).min(self.stride)).min(len)
    }

    fn rows(self, len: usize) -> Range<usize> {
        let top = (f32::from(self.start.y.min(self.end.y)) / self.height).floor() as usize;
        let bottom = (f32::from(self.start.y.max(self.end.y)) / self.height).ceil() as usize;
        top..bottom
            .max(top.saturating_add(1))
            .min(len.div_ceil(self.stride))
    }

    fn selected(self, tab: &Tab, i: usize) -> bool {
        let row = i / self.stride;
        let hit = self.rows(tab.lines()).contains(&tab.line(row))
            && self.row_span(row, tab.len()).contains(&i);
        hit || (self.append && tab.selected(i))
    }

    fn apply(self, tab: &mut Tab) {
        let lines = self.rows(tab.lines());
        // 見出しから始まる範囲や、畳んだ見出しをまたぐ場合もファイルだけを選択する。
        let rows = tab.before(lines.start)..tab.before(lines.end);
        if !self.append {
            tab.clear_selection();
            if self.stride == 1
                && !rows.is_empty()
                && !self.row_span(rows.start, tab.len()).is_empty()
            {
                let (mut anchor, mut end) = (rows.start, rows.end - 1);
                if self.start.y > self.end.y {
                    std::mem::swap(&mut anchor, &mut end);
                }
                tab.select(anchor, false, false);
                tab.select(end, false, true);
                return;
            }
        }
        for row in rows {
            for i in self.row_span(row, tab.len()) {
                if !tab.selected(i) {
                    tab.select(i, true, false);
                }
            }
        }
    }
}

fn fitted_width(header: f32, visible: Range<usize>, measure: impl FnMut(usize) -> f32) -> f32 {
    visible.map(measure).fold(header, f32::max).ceil()
}

impl super::profile::Workspace {
    fn poll_cut(&mut self, cx: &mut Context<Self>) {
        use crate::cut::{self, Poll};
        // 検証窓は実際のクリップボードからパスを取得しない。
        if cfg!(test) {
            return;
        }
        let (request, changed) = self.cut.check(self.cut_pending);
        if changed {
            // テキストのコピーや一部移動済みなど、読み取り不要の変更も別ペインへ通知。
            cx.notify();
        }
        if matches!(request, Poll::Idle) {
            return;
        }
        self.cut_pending = true;
        cx.spawn(async move |weak, cx| {
            let result = match request {
                Poll::Read => Some(cx.background_spawn(async { cut::read() }).await),
                Poll::Retry(delay) => {
                    cx.background_executor().timer(delay).await;
                    None
                }
                Poll::Idle => return,
            };
            let _ = weak.update(cx, |this, cx| {
                this.cut_pending = false;
                if let Some(reading) = result {
                    this.cut.finish(reading);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;

    #[test]
    fn gpui_expects_bgra_without_a_second_alpha_multiplication() {
        let rgba = image::RgbaImage::from_pixel(1, 1, image::Rgba([25, 66, 133, 128]));
        let texture = render_image(rgba);
        assert_eq!(texture.as_bytes(0).unwrap(), &[133, 66, 25, 128]);
    }

    #[test]
    fn double_click_measures_only_visible_rows_and_reserves_the_header() {
        let mut count = 0;
        let width = fitted_width(86., 72_134..72_154, |row| {
            count += 1;
            match row {
                0 | 99_999 => 2000.,
                72_139 => 174.5,
                _ => 50.,
            }
        });
        assert_eq!(width, 175.);
        assert_eq!(count, 20);
        assert_eq!(fitted_width(86., 0..0, |_| unreachable!()), 86.);
    }

    #[test]
    fn only_one_drive_and_its_descendants_have_cloud_status() {
        let root = Path::new(r"C:\OneDrive");
        assert!(under_root(Path::new(r"c:\onedrive\資料"), root));
        assert!(under_root(root, root));
        assert!(!under_root(Path::new(r"C:\OneDriveBackup"), root));
        assert!(!under_root(Path::new(r"D:\OneDrive"), root));
    }

    #[test]
    fn marquee_is_reversible_and_clips_the_incomplete_last_row() {
        let mut m = Marquee {
            start: point(px(106.), px(74.)),
            end: point(px(13.), px(10.)),
            stride: 3,
            width: 100.,
            height: 25.,
            append: false,
            active: true,
        };
        assert_eq!(m.rows(7), 0..3);
        assert_eq!(m.row_span(1, 7), 3..5);
        assert_eq!(m.row_span(2, 7), 6..7);
        std::mem::swap(&mut m.start, &mut m.end);
        assert_eq!(m.rows(7), 0..3);
        assert_eq!(m.row_span(1, 7), 3..5);
        m.start = point(px(0.), px(25.));
        m.end = point(px(100.), px(50.));
        assert_eq!(m.rows(7), 1..2);
        assert_eq!(m.row_span(1, 7), 3..4);
        m.start.y = px(200.);
        m.end.y = px(250.);
        assert!(m.rows(7).is_empty());
    }

    #[test]
    fn marquee_skips_headers_and_collapsed_groups() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        for file in ["apple", "bread", "carrot", "cookie"] {
            std::fs::write(root.path().join(file), [])?;
        }
        let mut tab = Tab::new(1, root.path().to_owned());
        for action in [
            Action::Refresh,
            Action::Group(sections::By::Name),
            Action::Fold("B".into()),
        ] {
            let job = tab.request(action).unwrap();
            assert!(tab.apply(job.run()));
        }
        // 表示行は A / apple / B / C / carrot / cookie。B は閉じたまま。
        assert_eq!((tab.lines(), tab.len()), (6, 3));
        let mut area = Marquee {
            start: point(px(10.), px(28.)),
            end: point(px(12.), px(124.)),
            stride: 1,
            width: f32::INFINITY,
            height: 25.,
            append: false,
            active: true,
        };
        for _ in 0..2 {
            assert!(area.selected(&tab, 0) && area.selected(&tab, 1) && !area.selected(&tab, 2));
            area.apply(&mut tab);
            assert!(tab.selected(0) && tab.selected(1) && !tab.selected(2));
            std::mem::swap(&mut area.start, &mut area.end);
        }
        area.start.y = px(51.);
        area.end.y = px(99.);
        area.apply(&mut tab);
        assert_eq!(tab.selection_count(), 0);
        Ok(())
    }

    #[test]
    fn committed_selection_matches_preview_in_details_and_icon_modes() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        for i in 0..7 {
            std::fs::write(root.path().join(format!("item{i}")), [])?;
        }
        let mut tab = Tab::new(1, root.path().to_owned());
        let job = tab.request(Action::Refresh).unwrap();
        assert!(tab.apply(job.run()));
        for (stride, width, append) in
            [(1, f32::INFINITY, false), (3, 100., true), (3, 100., false)]
        {
            let selection = Marquee {
                start: point(px(180.), px(60.)),
                end: point(px(10.), px(26.)),
                stride,
                width,
                height: 25.,
                append,
                active: true,
            };
            let preview = (0..tab.len())
                .map(|i| selection.selected(&tab, i))
                .collect::<Vec<_>>();
            selection.apply(&mut tab);
            assert_eq!(
                preview,
                (0..tab.len()).map(|i| tab.selected(i)).collect::<Vec<_>>()
            );
        }
        assert_eq!(tab.selection_count(), 3);
        Ok(())
    }
}
