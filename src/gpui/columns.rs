//! GPUI の列配置と表示倍率。描画中にファイルや設定データベースにはアクセスしない。
mod display;
use super::{
    Explorer, grouping,
    model::Action,
    view::{Palette, glyph},
};
use crate::{
    interop::values,
    language::{column_title, tr},
};
pub(super) use display::{Mode, Options, TabStyle};
use fast_explorer::entries::Column;
use gpui::{
    Bounds, Context, CursorStyle, Div, MouseButton, MouseDownEvent, Pixels, Point, ScrollHandle,
    anchored, deferred, div, prelude::*, px, rgb,
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    hash::{DefaultHasher, Hasher},
    os::windows::ffi::OsStrExt,
    path::Path,
    rc::Rc,
};

const ORDER: [Column; 7] = [
    Column::Name,
    Column::Cloud,
    Column::Size,
    Column::Kind,
    Column::Modified,
    Column::Created,
    Column::Tags,
];
// 各配列の添字は表示順ではなく Column の固定番号。
const IDS: [&str; 7] = [
    "Name",
    "LastModified",
    "Extension",
    "Size",
    "Created",
    "CloudStatus",
    "TagsText",
];
const DEFAULT_WIDTHS: [u16; 7] = [0, 146, 86, 90, 146, 80, 112];
const MIN_WIDTHS: [u16; 7] = [120, 92, 60, 76, 92, 64, 64];
const MAX_FOLDERS: usize = 10_000;
pub const HEADER: f32 = 29.;

// 通常版と同様、強調する列の範囲を広げてもファイルを開く範囲は広げない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowHit {
    Item,
    SelectOnly,
    Background,
}

// パスを GPUI の列幅設定に書き込まない。幅の照合には egui と同じ識別値を使う。
fn folder_key(path: &Path) -> u64 {
    let mut hash = DefaultHasher::new();
    for part in path.components() {
        for unit in part.as_os_str().encode_wide() {
            hash.write_u16(match unit {
                97..=122 => unit - 32,
                47 => 92,
                other => other,
            });
        }
        hash.write_u16(0);
    }
    hash.finish()
}

#[derive(Copy, Clone)]
struct Drag {
    column: Column,
    x: Pixels,
    // 境界をつかんだ場合だけ、ドラッグ開始時の列幅を保持する。
    width: Option<Pixels>,
    target: Option<Column>,
}

pub struct Columns {
    order: [Column; 7],
    visible: [bool; 7],
    widths: BTreeMap<u64, [u16; 7]>,
    shared_widths: [f32; 7],
    folder: u64,
    cloud: bool,
    pub options: Options,
    tab: TabStyle,
    pub timer: Option<(std::time::Instant, gpui::Task<()>)>,
    viewport: f32,
    bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    drag: Option<Drag>,
    menu: Option<Point<Pixels>>,
    pub horizontal: ScrollHandle,
}

impl Default for Columns {
    fn default() -> Self {
        Self {
            order: ORDER,
            visible: [true, true, true, true, false, true, false],
            widths: BTreeMap::new(),
            shared_widths: [0.; 7],
            folder: 0,
            cloud: false,
            options: Options::default(),
            tab: TabStyle::default(),
            timer: None,
            viewport: 0.,
            bounds: Default::default(),
            drag: None,
            menu: None,
            horizontal: ScrollHandle::new(),
        }
    }
}

impl Columns {
    pub fn from_json(data: &Value) -> Self {
        let mut result = Self::default();
        if let Some(rows) = data["DetailsColumns"].as_array() {
            // 旧形式で状態列が未定義なら名前の直後。保存された列順は末尾指定も含めて尊重。
            let find = |col: Column| rows.iter().find(|r| r["Id"] == IDS[col as usize]);
            result.order.sort_by_key(|&c| {
                let index = find(c).and_then(|r| values::unsigned(&r["DisplayIndex"]));
                match c {
                    Column::Name => 0,
                    Column::Cloud if index.is_none() => 1,
                    _ => index.unwrap_or(u64::MAX).saturating_add(2),
                }
            });
            for c in ORDER {
                let Some(row) = find(c) else { continue };
                if c != Column::Name
                    && let Some(show) = values::boolean(&row["IsVisible"])
                {
                    result.visible[c as usize] = show;
                }
                if let Some(w) = row["Width"]
                    .as_f64()
                    .or_else(|| row["Width"].as_str()?.parse().ok())
                    && w.is_finite()
                    && w > 0.
                {
                    result.shared_widths[c as usize] = (w as f32).clamp(24., 10_000.);
                }
            }
        }
        if let Some(folders) = data["Widths"].as_object() {
            for (key, widths) in folders.iter().take(MAX_FOLDERS) {
                if let (Ok(id), Ok(mut values)) = (
                    key.parse(),
                    serde_json::from_value::<[u16; 7]>(widths.clone()),
                ) {
                    for (width, min) in values.iter_mut().zip(MIN_WIDTHS) {
                        if *width != 0 {
                            *width = (*width).clamp(min, 10_000);
                        }
                    }
                    result.widths.insert(id, values);
                }
            }
        }
        result.options = Options::from_json(data);
        result
    }

    pub fn to_json(&self) -> Value {
        let columns = self
            .order
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                json!({
                    "Id": IDS[c as usize], "DisplayIndex": i, "IsVisible": self.visible[c as usize],
                    "Width": self.shared_widths[c as usize]
                })
            })
            .collect::<Vec<_>>();
        json!({"DetailsColumns":columns, "Widths":self.widths,
            "DisplayDensity":format!("{:?}",self.options.density),
            "DateFormat":self.options.dates as u8,
            "ShowHorizontalGridLines":self.options.horizontal,
            "ShowVerticalGridLines":self.options.vertical})
    }

    pub fn dismiss(&mut self) -> bool {
        self.menu.take().is_some() | self.drag.take().is_some()
    }

    pub fn update_viewport(&mut self, width: f32) -> bool {
        let old = self.items_per_row();
        self.viewport = width;
        old != self.items_per_row()
    }

    pub fn update_location(&mut self, path: &Path, cloud: bool) {
        let key = folder_key(path);
        if key != self.folder || cloud != self.cloud {
            self.folder = key;
            self.cloud = cloud;
            self.dismiss();
            self.horizontal.set_offset(Default::default());
        }
    }

    pub fn shown(&self, c: Column) -> bool {
        self.visible[c as usize] && (self.cloud || c != Column::Cloud)
    }

    pub fn columns(&self) -> impl Iterator<Item = (Column, f32)> + '_ {
        let widths = self.widths.get(&self.folder).copied().unwrap_or_default();
        self.order
            .into_iter()
            .filter(|&c| self.shown(c))
            .map(move |c| {
                let i = c as usize;
                // 場所別の値、共通 JSON、既定値の順に適用する。
                let width = if widths[i] != 0 {
                    f32::from(widths[i])
                } else if self.shared_widths[i] > 0. {
                    self.shared_widths[i]
                } else {
                    let default = if matches!(c, Column::Modified | Column::Created)
                        && self.options.dates != crate::dates::Format::System
                    {
                        162
                    } else {
                        DEFAULT_WIDTHS[i]
                    };
                    self.scaled(f32::from(default))
                };
                (c, width)
            })
    }

    // 行全体を選べるときだけ、スクロールする列の外側にドラッグ開始用の空欄を確保する。
    pub(super) fn selection_gutter(&self, name_only: bool) -> Option<Pixels> {
        (self.mode() == Mode::Details && !name_only).then_some(px(32.))
    }

    // 行全体の選択色は最後の実列まで。名前列が可変幅なら一覧の幅に任せる。
    pub(super) fn fixed_row_width(&self) -> Option<Pixels> {
        if self.mode() != Mode::Details {
            return None;
        }
        self.columns()
            .try_fold(px(0.), |sum, (_, w)| (w > 0.).then_some(sum + px(w)))
    }

    pub(super) fn row_hit(&self, x: Pixels, name_only: bool) -> RowHit {
        if self.mode() != Mode::Details {
            return RowHit::Item;
        }
        // 自動幅・横スクロール・分割を反映した実際のヘッダーの両端で区切る。
        let bounds = self.bounds.borrow();
        let (Some(name), Some(last)) = (bounds.first(), bounds.last()) else {
            return RowHit::Background;
        };
        if x < name.left() || x >= last.right() {
            RowHit::Background
        } else if x < name.right() {
            RowHit::Item
        } else if name_only {
            RowHit::Background
        } else {
            RowHit::SelectOnly
        }
    }

    // 狭いペインでは実列の右端が画面外にあっても、固定した空欄を優先する。
    pub(super) fn can_start_marquee(
        &self,
        x: Pixels,
        content_y: Pixels,
        lines: usize,
        name_only: bool,
        gutter: bool,
    ) -> bool {
        gutter
            || self.mode() != Mode::Details
            || content_y >= px(lines as f32 * self.row_height())
            || self.row_hit(x, name_only) == RowHit::Background
    }

    pub fn minimum_width(&self) -> f32 {
        if self.mode() != Mode::Details {
            return 0.;
        }
        self.columns()
            .map(|(c, w)| w.max(f32::from(MIN_WIDTHS[c as usize])))
            .sum()
    }

    pub fn cell(width: f32) -> Div {
        let base = div()
            .h_full()
            .relative()
            .flex()
            .items_center()
            .px(px(8.))
            .overflow_hidden();
        if width == 0. {
            base.flex_1().min_w(px(120.))
        } else {
            base.w(px(width)).flex_shrink_0()
        }
    }

    // 非表示の列まで移動しないように、画面に出ている列の位置だけを入れ替える。
    fn reorder(&mut self, source: Column, target: Column) {
        let mut items = self.columns().map(|(c, _)| c).collect::<Vec<_>>();
        let Some(from) = items.iter().position(|&c| c == source) else {
            return;
        };
        let Some(to) = items.iter().position(|&c| c == target) else {
            return;
        };
        if from == 0 || to == 0 || from == to {
            return;
        }
        items.remove(from);
        items.insert(to, source);
        let mut it = items.into_iter();
        for i in 0..self.order.len() {
            if self.shown(self.order[i])
                && let Some(next) = it.next()
            {
                self.order[i] = next;
            }
        }
    }

    fn begin(&mut self, column: Column, x: Pixels, resize: bool) {
        let width = if resize {
            let Some(index) = self.columns().position(|(c, _)| c == column) else {
                return;
            };
            let Some(width) = self.bounds.borrow().get(index).map(|b| b.size.width) else {
                return;
            };
            Some(width)
        } else {
            None
        };
        self.drag = Some(Drag {
            column,
            x,
            width,
            target: None,
        });
    }

    pub(super) fn set_width(&mut self, column: Column, width: f32) {
        let i = column as usize;
        if self.widths.len() >= MAX_FOLDERS && !self.widths.contains_key(&self.folder) {
            self.widths.pop_first();
        }
        self.widths.entry(self.folder).or_default()[i] =
            (width.round() as u16).clamp(MIN_WIDTHS[i], 10_000);
    }

    pub fn drag_to(&mut self, x: Pixels) -> bool {
        let Some(drag) = self.drag else { return false };
        let dx = f32::from(x - drag.x);
        if let Some(width) = drag.width {
            self.set_width(drag.column, f32::from(width) + dx);
        } else if dx.abs() >= 4. {
            let bounds = self.bounds.borrow();
            let target = bounds
                .iter()
                .position(|b| x < b.right())
                .unwrap_or(bounds.len().saturating_sub(1));
            let column = self.columns().nth(target).map(|(c, _)| c);
            self.drag = Some(Drag {
                target: column,
                ..drag
            });
        }
        true
    }

    pub fn finish_drag(&mut self, inside: bool) -> Option<Column> {
        let drag = self.drag.take()?;
        if inside && drag.width.is_none() {
            if let Some(target) = drag.target {
                self.reorder(drag.column, target);
            } else if drag.column != Column::Cloud {
                return Some(drag.column);
            }
        }
        None
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
}

impl Explorer {
    pub(super) fn list_header(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let bounds = self.columns.bounds.clone();
        let mut header = div()
            .on_children_prepainted(move |rects, _, _| *bounds.borrow_mut() = rects)
            .h(px(HEADER))
            .flex_shrink_0()
            .flex()
            .items_center()
            .bg(rgb(p.bar))
            .border_b_1()
            .border_color(rgb(p.line))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.focus_list(window, cx);
                    this.columns.menu = Some(e.position);
                }),
            );
        let sorted = self.tab().sort;
        if self.columns.mode() != Mode::Details {
            return header
                .px(px(8.))
                .gap(px(8.))
                .child(self.columns.mode().title())
                .child(glyph(if sorted.descending {
                    "\u{e70d}"
                } else {
                    "\u{e70e}"
                }))
                .child(column_title(sorted.column))
                .child(div().flex_1())
                .child(
                    div()
                        .id("details-view")
                        .cursor_pointer()
                        .text_color(rgb(p.accent))
                        .child(tr("詳細"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_icons(cx);
                        })),
                );
        }
        // セルの外側はクリップされる。境界線の両側から同じ列を操作できるように、
        // 右隣のセルにも左端の判定を置く。境界線自体も操作領域の内側に描く。
        let resize_handle = |column: Column, left: bool| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .when(left, |d| d.left_0())
                .when(!left, |d| {
                    d.right_0().border_r_1().border_color(rgb(p.line))
                })
                .w(px(5.))
                .cursor(CursorStyle::ResizeColumn)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.focus_list(window, cx);
                        if e.click_count == 2 {
                            this.columns.drag = None;
                            this.fit_column(column, window);
                            cx.notify();
                        } else {
                            this.columns.begin(column, e.position.x, true);
                        }
                    }),
                )
        };
        let mut previous = None;
        for (index, (column, width)) in self.columns.columns().enumerate() {
            let target = self
                .columns
                .drag
                .is_some_and(|drag| drag.target == Some(column));
            let item = Columns::cell(width)
                .id(("column", column as usize))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(p.hover)))
                .justify_between()
                .child(column_title(column))
                .when(sorted.column == column, |d| {
                    d.child(
                        glyph(if sorted.descending {
                            "\u{e70d}"
                        } else {
                            "\u{e70e}"
                        })
                        .text_size(px(10.))
                        .text_color(rgb(p.accent)),
                    )
                })
                .when(target, |d| d.bg(rgb(p.select)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        this.focus_list(window, cx);
                        this.columns.begin(column, e.position.x, false);
                    }),
                )
                .child(resize_handle(column, false))
                .when_some(previous, |cell, prev| cell.child(resize_handle(prev, true)));
            previous = Some(column);
            header = header.child(self.accessible_column(item, column, index, cx));
        }
        header
    }

    pub(super) fn with_column_menu(&self, list: Div, p: Palette, cx: &mut Context<Self>) -> Div {
        let Some(position) = self.columns.menu else {
            return list;
        };
        let mut menu = div()
            .id("list-columns")
            .occlude()
            .flex()
            .flex_col()
            .w(px(218.))
            .max_h(px(386.))
            .overflow_y_scroll()
            .rounded_md()
            .shadow_md()
            .p(px(4.))
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .text_color(rgb(p.text))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.columns.dismiss();
                cx.notify();
            }));
        let mut items = self
            .columns
            .order
            .into_iter()
            .filter(|&c| self.columns.cloud || c != Column::Cloud)
            .map(|c| (self.columns.shown(c), column_title(c).to_owned(), Some(c)))
            .collect::<Vec<_>>();
        let start = items.len();
        items.extend(
            Mode::CHOICES
                .into_iter()
                .map(|mode| (self.columns.mode() == mode, mode.title().to_owned(), None)),
        );
        let group = items.len();
        items.extend(grouping::CHOICES.into_iter().map(|(by, label)| {
            (
                self.tab().grouped_by() == by,
                format!("{}　{}", tr("グループで表示"), tr(label)),
                None,
            )
        }));
        let zoom = items.len();
        items.extend([
            (
                false,
                format!(
                    "{} ({:.0}%)",
                    tr("拡大"),
                    self.columns.font_size() / self.columns.options.density.sizes().1 * 100.
                ),
                None,
            ),
            (false, tr("縮小").to_owned(), None),
            (false, tr("標準倍率に戻す").to_owned(), None),
            (false, tr("表示列と順序を元に戻す").to_owned(), None),
        ]);
        for (i, (checked, label, column)) in items.into_iter().enumerate() {
            let fixed = column == Some(Column::Name);
            let row = div()
                .id(("list-command", i))
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(28.))
                .gap(px(8.))
                .px(px(8.))
                .rounded_sm()
                .when(i == start || i == group || i == zoom, |d| {
                    d.border_t_1().border_color(rgb(p.line))
                })
                .when(fixed, |d| d.text_color(rgb(p.sub)))
                .when(!fixed, |d| d.cursor_pointer().hover(|s| s.bg(rgb(p.hover))))
                .child(glyph(if checked { "\u{e73e}" } else { "" }).text_color(rgb(p.accent)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.columns.dismiss();
                    if (start..group).contains(&i) {
                        this.display_mode(Mode::CHOICES[i - start], cx);
                        return;
                    }
                    if (group..zoom).contains(&i) {
                        this.group_by(grouping::CHOICES[i - group].0, cx);
                        return;
                    }
                    let prefs = &mut this.columns;
                    if let Some(c) = column {
                        if !fixed {
                            prefs.visible[c as usize] ^= true;
                        }
                    } else {
                        match i - zoom {
                            0 => prefs.zoom(10),
                            1 => prefs.zoom(-10),
                            2 => prefs.zoom(0),
                            _ => {
                                prefs.widths.remove(&prefs.folder);
                                prefs.order = ORDER;
                                prefs.visible = Columns::default().visible;
                            }
                        }
                    }
                    cx.notify();
                }));
            menu = menu.child(row);
        }
        list.child(
            deferred(anchored().position(position).snap_to_window().child(menu)).with_priority(2),
        )
    }

    pub(super) fn end_column_drag(&mut self, inside: bool, cx: &mut Context<Self>) {
        if let Some(column) = self.columns.finish_drag(inside) {
            self.go(Action::Sort(column), cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_column_types_and_widths_are_restored_and_folder_overrides_win() {
        let mut c = Columns::from_json(&json!({"DetailsColumns":[
            {"Id":"Name","IsVisible":"false","Width":"257.5"},
            {"Id":"CloudStatus","DisplayIndex":"4","IsVisible":"1"},
            {"Id":"Size","DisplayIndex":"1","Width":"102"},
            {"Id":"Size","Width":509},
            {"Id":"Extension","IsVisible":"false"},
            {"Id":"TagsText","IsVisible":1,"DisplayIndex":"2"}
        ]}));
        c.update_location(Path::new(r"C:\OneDrive"), true);
        assert!(c.shown(Column::Name) && c.shown(Column::Cloud) && c.shown(Column::Tags));
        assert!(!c.shown(Column::Kind));
        assert_eq!(
            c.columns().take(2).collect::<Vec<_>>(),
            [(Column::Name, 257.5), (Column::Size, 102.)]
        );
        assert_eq!(c.columns().nth(3).unwrap().0, Column::Cloud);
        c.widths.insert(c.folder, [340, 0, 0, 0, 0, 0, 0]);
        let mut restored = Columns::from_json(&c.to_json());
        restored.update_location(Path::new(r"C:\OneDrive"), true);
        assert_eq!(restored.columns().next().unwrap().1, 340.);
        restored.update_location(Path::new(r"C:\資料"), false);
        assert_eq!(restored.columns().next().unwrap().1, 257.5);
        assert!(!restored.shown(Column::Cloud));
    }

    #[test]
    fn widths_and_order_survive_folder_and_mode_changes() {
        let mut c = Columns::from_json(&json!({"DetailsColumns":[
            {"Id":"Name","IsVisible":false},{"Id":"Size","DisplayIndex":0},{"Id":"CloudStatus","DisplayIndex":9},
            {"Id":"TagsText","IsVisible":true,"DisplayIndex":6}
        ]}));
        assert!(c.shown(Column::Name));
        assert!(c.shown(Column::Tags));
        assert!(!c.shown(Column::Cloud));
        let slot = c.order.iter().position(|&v| v == Column::Cloud);
        c.reorder(Column::Size, Column::Tags);
        assert_eq!(c.order.iter().position(|&v| v == Column::Cloud), slot);
        c.update_location(Path::new(r"C:\OneDrive"), true);
        assert!(c.shown(Column::Cloud));
        c.widths.insert(c.folder, [230, 0, 0, 0, 0, 0, 0]);
        let mut restored = Columns::from_json(&c.to_json());
        restored.update_location(Path::new(r"c:\onedrive"), true);
        assert_eq!(restored.columns().next().unwrap().1, 230.);
        assert_eq!(restored.order, c.order);
        restored.update_location(Path::new(r"C:\other"), false);
        assert_eq!(restored.columns().next().unwrap().1, 0.);
        assert!(!restored.shown(Column::Cloud));
    }

    #[test]
    fn fit_updates_only_the_selected_folder_and_does_not_sort() {
        let mut c = Columns::from_json(&json!({}));
        c.update_location(Path::new(r"C:\写真"), false);
        c.set_width(Column::Name, 345.);
        c.set_width(Column::Size, 180.);
        assert_eq!(c.finish_drag(true), None);
        let mut restored = Columns::from_json(&c.to_json());
        restored.update_location(Path::new(r"C:\other"), false);
        assert_eq!(restored.columns().next().unwrap().1, 0.);
        restored.update_location(Path::new(r"C:\写真"), false);
        assert_eq!(restored.columns().next().unwrap().1, 345.);
        assert_eq!(
            restored.columns().find(|c| c.0 == Column::Size).unwrap().1,
            180.
        );
    }

    #[test]
    fn name_hit_uses_rendered_bounds_for_auto_width_scrolled_and_split_lists() {
        let mut c = Columns::from_json(&json!({}));
        assert_eq!(c.columns().next(), Some((Column::Name, 0.)));
        for (left, width) in [(375., 298.), (-82., 240.), (923., 182.5)] {
            let edge = left + width;
            *c.bounds.borrow_mut() = [(left, width), (edge, 100.)]
                .map(|(x, w)| {
                    Bounds::new(gpui::point(px(x), px(88.)), gpui::size(px(w), px(HEADER)))
                })
                .to_vec();
            for name_only in [false, true] {
                assert_eq!(c.row_hit(px(left), name_only), RowHit::Item);
                assert_eq!(c.row_hit(px(edge - 0.5), name_only), RowHit::Item);
                let other = if name_only {
                    RowHit::Background
                } else {
                    RowHit::SelectOnly
                };
                assert_eq!(c.row_hit(px(edge), name_only), other);
                assert_eq!(c.row_hit(px(edge + 90.), name_only), other);
                assert_eq!(c.row_hit(px(edge + 100.), name_only), RowHit::Background);
                assert_eq!(c.row_hit(px(left - 1.), name_only), RowHit::Background);
            }
        }
        c.toggle_icons();
        assert_eq!(c.row_hit(px(1600.), true), RowHit::Item);
    }

    #[test]
    fn default_allows_marquee_from_details_and_full_row_preserves_blank_marquee() {
        let mut c = Columns::from_json(&json!({}));
        *c.bounds.borrow_mut() = [(375., 298.), (673., 128.), (801., 400.)]
            .map(|(x, w)| Bounds::new(gpui::point(px(x), px(88.)), gpui::size(px(w), px(HEADER))))
            .to_vec();
        let y = px(c.row_height() * 1.5);
        let first = crate::gui::general::General::default().name_only;
        for x in [px(673.), px(800.), px(1200.)] {
            assert_eq!(c.row_hit(x, false), RowHit::SelectOnly);
            assert_eq!(c.row_hit(x, first), RowHit::Background);
            assert!(c.can_start_marquee(x, y, 3, first, false));
            assert!(!c.can_start_marquee(x, y, 3, false, false));
        }
        for name_only in [true, false] {
            for x in [px(1201.), px(1233.), px(1500.)] {
                assert!(c.can_start_marquee(x, y, 3, name_only, false));
            }
            assert!(!c.can_start_marquee(px(672.), y, 3, name_only, false));
            assert!(c.can_start_marquee(px(672.), px(c.row_height() * 3.), 3, name_only, false));
        }
        c.toggle_icons();
        assert!(c.can_start_marquee(px(672.), y, 3, first, false));
    }

    #[test]
    fn fixed_gutter_starts_selection_even_if_the_columns_extend_past_the_pane() {
        let mut c = Columns::from_json(&json!({}));
        let saved = c.to_json();
        assert_eq!(c.selection_gutter(true), None);
        assert_eq!(c.selection_gutter(false), Some(px(32.)));
        // 横スクロール済みの左ペインと、右ペインの両方で名前列の続きが隠れている。
        for (left, x) in [(-240., 380.), (760., 1100.)] {
            *c.bounds.borrow_mut() = vec![Bounds::new(
                gpui::point(px(left), px(88.)),
                gpui::size(px(780.), px(HEADER)),
            )];
            let y = px(c.row_height() * 2.);
            assert!(!c.can_start_marquee(px(x), y, 100, false, false));
            assert!(c.can_start_marquee(px(x), y, 100, false, true));
        }
        assert_eq!(c.to_json(), saved);
        c.toggle_icons();
        assert_eq!(c.selection_gutter(false), None);
    }

    #[test]
    fn full_row_ends_at_the_last_visible_column_even_with_only_name_shown() {
        let mut c = Columns::from_json(&json!({}));
        assert_eq!(c.fixed_row_width(), None);
        c.set_width(Column::Name, 240.);
        c.visible.fill(false);
        c.visible[Column::Name as usize] = true;
        c.bounds.borrow_mut().push(Bounds::new(
            gpui::point(px(55.), px(80.)),
            gpui::size(px(240.), px(HEADER)),
        ));
        assert_eq!(c.fixed_row_width(), Some(px(240.)));
        assert_eq!(c.row_hit(px(294.), false), RowHit::Item);
        assert!(c.can_start_marquee(px(295.), px(10.), 100, false, false));
        c.visible[Column::Cloud as usize] = true;
        assert_eq!(c.fixed_row_width(), Some(px(240.)));
        c.cloud = true;
        c.set_width(Column::Cloud, 100.);
        assert_eq!(c.fixed_row_width(), Some(px(340.)));
    }

    #[test]
    fn missing_cloud_column_comes_after_name_and_resize_never_becomes_negative() {
        let mut c = Columns::from_json(&json!({"DetailsColumns":[{"Id":"Size","DisplayIndex":1}]}));
        c.update_location(Path::new(r"C:\OneDrive"), true);
        assert_eq!(c.columns().nth(1).unwrap().0, Column::Cloud);
        c.bounds.borrow_mut().push(Bounds::new(
            Default::default(),
            gpui::size(px(300.), px(29.)),
        ));
        c.begin(Column::Name, px(300.), true);
        c.drag_to(px(360.));
        assert_eq!(c.columns().next().unwrap().1, 360.);
        c.drag_to(px(-100.));
        assert_eq!(c.columns().next().unwrap().1, 120.);
        assert_eq!(c.finish_drag(true), None);
        c.update_viewport(500.);
        assert_eq!(c.items_per_row(), 1);
        c.toggle_icons();
        assert_eq!(c.items_per_row(), 4);
        for _ in 0..10 {
            c.zoom(10);
        }
        assert_eq!(c.items_per_row(), 2);
        c.zoom(0);
        assert_eq!(c.items_per_row(), 4);
    }
}
