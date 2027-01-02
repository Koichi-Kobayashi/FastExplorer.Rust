//! WPF 版と同じ 40px の行とインデントで、展開時とアイコン表示時に同じ項目を使う。
//! ドライブの内容は矢印を押した時に直下だけを読み込む。
use super::{
    Explorer,
    view::{Palette, button, glyph, place_icon},
};
use crate::language::{fill, is_translation, tr};
use fast_explorer::{
    entries::{self, Method, Sort},
    navigation::{BIN, NETWORK, tag_key},
    shell::Place,
};
use gpui::{
    App, ClickEvent, Context, Div, KeyDownEvent, MouseButton, PathBuilder, Pixels, Point, Stateful,
    Window, anchored, canvas, deferred, div, point, prelude::*, px, rgb, uniform_list,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ffi::OsString,
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const ROW: f32 = 40.;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Group {
    Pinned,
    Drives,
    Tags,
    Cloud,
}
impl Group {
    const ORDER: [Self; 4] = [Self::Pinned, Self::Drives, Self::Tags, Self::Cloud];
    fn title(self) -> (&'static str, &'static str) {
        match self {
            Self::Pinned => (tr("ピン留め"), "\u{e718}"),
            Self::Drives => (tr("ドライブ"), "\u{eda2}"),
            Self::Tags => (tr("タグ"), "\u{e8ec}"),
            Self::Cloud => (tr("クラウドドライブ"), "\u{e753}"),
        }
    }
}

type Names = Result<Vec<OsString>, String>;

#[derive(Default)]
struct Node {
    cancel: Arc<AtomicBool>,
    names: Option<Names>,
    // 展開中の子だけを保持する。キーは並べ替え後の名前一覧に対する添字。
    open: BTreeMap<usize, PathBuf>,
}

impl Drop for Node {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed)
    }
}

#[derive(Default)]
pub(super) struct Tree {
    nodes: HashMap<PathBuf, Node>,
    collapsed: HashSet<Group>,
    popup: Option<(Group, Point<Pixels>)>,
}

impl Tree {
    fn toggle(&mut self, path: &Path, index: usize) -> Option<Arc<AtomicBool>> {
        if self.nodes.contains_key(path) {
            if let Some(parent) = path.parent().and_then(|p| self.nodes.get_mut(p)) {
                parent.open.remove(&index);
            }
            // 子孫をまとめて解放する。展開し直した場合は新しい内容を読み込む。
            self.nodes.retain(|p, _| !p.starts_with(path));
            return None;
        }
        if let Some(parent) = path.parent() {
            let owner = self.nodes.get_mut(parent)?;
            let name = owner.names.as_ref()?.as_ref().ok()?.get(index)?;
            if path.file_name() != Some(name.as_os_str()) {
                return None;
            }
            owner.open.insert(index, path.to_owned());
        }
        let node = Node::default();
        let token = node.cancel.clone();
        self.nodes.insert(path.to_owned(), node);
        Some(token)
    }
    fn loaded(&mut self, path: &Path, token: &Arc<AtomicBool>, names: Names) -> bool {
        if let Some(node) = self.nodes.get_mut(path)
            && Arc::ptr_eq(&node.cancel, token)
        {
            node.names = Some(names);
            true
        } else {
            false
        }
    }

    fn branch(&self, path: &Path, depth: usize, rows: &mut Rows) {
        let Some(node) = self.nodes.get(path) else {
            return;
        };
        let names = match &node.names {
            None => return rows.push(Row::Note(tr("読み込み中…").into())),
            Some(Err(e)) => return rows.push(Row::Note(e.clone())),
            Some(Ok(names)) => names,
        };
        if names.is_empty() {
            return rows.push(Row::Note(tr("項目はありません").into()));
        }
        let mut start = 0;
        for (&i, child) in &node.open {
            rows.folders(path, depth, start..i + 1);
            self.branch(child, depth + 1, rows);
            start = i + 1;
        }
        rows.folders(path, depth, start..names.len());
    }
}

fn folders(path: &Path, cancel: &AtomicBool) -> Names {
    let mut entries = entries::enumerate(path, Method::Basic, || cancel.load(Ordering::Relaxed))
        .map_err(|e| format!("{} · {e}", tr("読み込みに失敗しました")))?;
    entries.retain(|row| row.directory);
    if cancel.load(Ordering::Relaxed) {
        return Ok(Vec::new());
    }
    Ok(entries::sort_indices(&entries, Sort::default())
        .into_iter()
        .map(|i| std::mem::take(&mut entries[i].name))
        .collect())
}

// 既知フォルダー名が既定のままのときだけ翻訳する。ユーザーの別名はそのまま表示。
fn pin_name(path: &Path, name: &str, places: &[Place]) -> String {
    let key = if path == Path::new(BIN) {
        "ごみ箱"
    } else if let Some(place) = places
        .iter()
        .find(|place| !place.cloud && place.path == path)
    {
        &place.label
    } else {
        return name.into();
    };
    if path
        .file_name()
        .unwrap_or(path.as_os_str())
        .eq_ignore_ascii_case(name)
        || is_translation(key, name)
    {
        tr(key).into()
    } else {
        name.into()
    }
}

pub(super) fn drive_name(drive: &Place) -> String {
    if drive.capacity.is_some() && drive.label.ends_with(':') {
        fill("ローカルディスク ({0})", &drive.label)
    } else {
        drive.label.clone()
    }
}

enum Row {
    Place(String, &'static str, PathBuf),
    Favorites,
    Group(Group),
    Tag(String, u32),
    Drive(String, PathBuf),
    Folders {
        path: PathBuf,
        depth: usize,
        start: usize,
    },
    Note(String),
}

// GPUI の uniform_list へ渡すのは行数だけ。子フォルダーが多くても区間として管理し、
// パスの連結や文字列化、クリック操作の登録は画面に見える行に限定する。
#[derive(Default)]
struct Rows {
    spans: Vec<(usize, Row)>,
    count: usize,
}
impl Rows {
    fn push(&mut self, row: Row) {
        self.spans.push((self.count, row));
        self.count += 1;
    }
    fn folders(&mut self, path: &Path, depth: usize, range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        self.spans.push((
            self.count,
            Row::Folders {
                path: path.to_owned(),
                depth,
                start: range.start,
            },
        ));
        self.count += range.len();
    }
    fn get(&self, i: usize) -> Option<(&Row, usize)> {
        if i >= self.count {
            return None;
        }
        let n = self
            .spans
            .partition_point(|(start, _)| *start <= i)
            .checked_sub(1)?;
        let (start, row) = &self.spans[n];
        Some((row, i - start))
    }
}

struct Hint(String, Palette);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(440.))
            .p(px(7.))
            .rounded_md()
            .shadow_md()
            .bg(rgb(self.1.surface))
            .text_color(rgb(self.1.text))
            .text_size(px(13.))
            .child(self.0.clone())
    }
}

fn line(i: usize, selected: bool, label: String, p: Palette) -> Stateful<Div> {
    div()
        .id(("sidebar-row", i))
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .overflow_hidden()
        .rounded(px(5.))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(p.hover)))
        .when(selected, |d| d.bg(rgb(p.select)))
        .child(
            div()
                .flex_none()
                .w(px(3.))
                .h(px(16.))
                .rounded(px(2.))
                .when(selected, |d| d.bg(rgb(p.accent))),
        )
        .pr(px(5.))
        .tooltip(move |_, cx| cx.new(|_| Hint(label.clone(), p)).into())
}

fn label(text: String) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(14.))
        .child(text)
}

fn symbol(code: &'static str, indent: f32) -> Div {
    glyph(code)
        .text_size(px(14.))
        .ml(px(8. + indent))
        .mr(px(11.))
}

// WPF 版のドライブ記号と同じく、正面と上面の両方が見える小さな輪郭を描く。
fn drive_icon(p: Palette) -> Div {
    div()
        .flex_none()
        .ml(px(8.))
        .mr(px(11.))
        .size(px(18.))
        .relative()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let mut shape = PathBuilder::stroke(px(1.));
                    let point_at = |x, y| point(bounds.left() + px(x), bounds.top() + px(y));
                    shape.move_to(point_at(1.5, 10.));
                    for (x, y) in [(4.5, 3.5), (13.5, 3.5), (16.5, 10.)] {
                        shape.line_to(point_at(x, y));
                    }
                    if let Ok(path) = shape.build() {
                        window.paint_path(path, rgb(p.text));
                    }
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top(px(9.))
                .left(px(1.))
                .w(px(16.))
                .h(px(6.))
                .rounded(px(2.))
                .border_1()
                .border_color(rgb(p.text)),
        )
        .child(
            div()
                .absolute()
                .top(px(11.))
                .right(px(4.))
                .size(px(2.))
                .rounded(px(1.))
                .bg(rgb(p.text)),
        )
}

fn tag_icon(color: u32, p: Palette) -> Div {
    div()
        .flex_none()
        .ml(px(38.))
        .mr(px(13.))
        .size(px(18.))
        .relative()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let mut tag = PathBuilder::fill();
                    for (i, (x, y)) in [
                        (1., 9.),
                        (9., 1.),
                        (16., 1.),
                        (17., 2.),
                        (17., 9.),
                        (9., 17.),
                        (7., 17.),
                        (1., 11.),
                        (1., 9.),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let pt = point(bounds.left() + px(x), bounds.top() + px(y));
                        if i == 0 {
                            tag.move_to(pt)
                        } else {
                            tag.line_to(pt)
                        }
                    }
                    if let Ok(path) = tag.build() {
                        window.paint_path(path, rgb(color));
                    }
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .right(px(4.))
                .top(px(4.))
                .size(px(2.))
                .rounded(px(1.))
                .bg(rgb(p.rail)),
        )
}

impl Explorer {
    fn sidebar_rows(&self, popup: Option<Group>) -> Rows {
        let mut rows = Rows::default();
        if popup.is_none() {
            rows.push(Row::Place(tr("ホーム").into(), "\u{e80f}", PathBuf::new()));
            rows.push(Row::Favorites);
        }
        let lib = self.library.borrow();
        for group in Group::ORDER {
            if popup.is_some_and(|selected| selected != group) {
                continue;
            }
            rows.push(Row::Group(group));
            if popup.is_none() && (!self.sidebar || self.tree.collapsed.contains(&group)) {
                continue;
            }
            let before = rows.count;
            match group {
                Group::Pinned => {
                    for (path, name, pinned) in &lib.favorites {
                        if *pinned {
                            let code = if path == Path::new(BIN) {
                                "\u{e74d}"
                            } else {
                                "\u{e8b7}"
                            };
                            rows.push(Row::Place(
                                pin_name(path, lib.favorite_label(path, name), &self.places),
                                code,
                                path.clone(),
                            ));
                        }
                    }
                }
                Group::Drives => {
                    for drive in &self.drives {
                        rows.push(Row::Drive(drive_name(drive), drive.path.clone()));
                        self.tree.branch(&drive.path, 1, &mut rows);
                    }
                }
                Group::Tags => {
                    for (name, _) in lib.ordered_tags() {
                        rows.push(Row::Tag(name.clone(), lib.tag_color(name)))
                    }
                }
                Group::Cloud => {
                    for place in self.places.iter().filter(|item| item.cloud) {
                        rows.push(Row::Place(
                            place.label.clone(),
                            place_icon(place),
                            place.path.clone(),
                        ));
                    }
                }
            }
            if before == rows.count {
                if group == Group::Tags {
                    rows.push(Row::Tag(String::new(), 0));
                } else if popup.is_some() {
                    rows.push(Row::Note(tr("項目はありません").into()));
                }
            }
        }
        if popup.is_none() {
            rows.push(Row::Place(
                tr("ネットワーク").into(),
                "\u{e774}",
                NETWORK.into(),
            ));
            if !lib
                .favorites
                .iter()
                .any(|(path, _, pin)| *pin && path == Path::new(BIN))
            {
                rows.push(Row::Place(tr("ごみ箱").into(), "\u{e74d}", BIN.into()));
            }
        }
        rows
    }

    fn expand_drive(&mut self, path: PathBuf, index: usize, cx: &mut Context<Self>) {
        if let Some(token) = self.tree.toggle(&path, index) {
            let worker = token.clone();
            let folder = path.clone();
            let language = crate::language::current();
            let task =
                cx.background_spawn(
                    async move { language.with_active(|| folders(&folder, &worker)) },
                );
            cx.spawn(async move |this, cx| {
                let names = task.await;
                let _ = this.update(cx, |this, cx| {
                    if this.tree.loaded(&path, &token, names) {
                        cx.notify()
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn sidebar_selected(&self, path: &Path, cx: &App) -> bool {
        let selected = |active: &Path| match tag_key(path) {
            Some(key) => tag_key(active) == Some(key),
            None => active == path,
        };
        if self.layout.shown
            && self.layout.right_active
            && let Some(right) = &self.layout.right
        {
            selected(right.read(cx).tab().path())
        } else {
            selected(self.tab().path())
        }
    }

    fn sidebar_visit(row: Stateful<Div>, path: PathBuf, cx: &mut Context<Self>) -> Stateful<Div> {
        let middle = path.clone();
        row.on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |this, _, window, cx| {
                this.tree.popup = None;
                this.visit_active(middle.clone(), true, window, cx);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            this.tree.popup = None;
            this.visit_active(path.clone(), event.modifiers().control, window, cx);
            cx.stop_propagation();
            cx.notify();
        }))
    }

    fn sidebar_row(
        &self,
        i: usize,
        rows: &Rows,
        popup: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let frame = div()
            .flex()
            .w_full()
            .h(px(ROW))
            .px(px(4.))
            .py(px(2.))
            .overflow_hidden();
        let Some((item, offset)) = rows.get(i) else {
            return frame;
        };
        let wide = self.sidebar || popup;
        let row = match item {
            Row::Place(name, icon, path) => {
                let selected = self.sidebar_selected(path, cx);
                let indent = if path.is_absolute() { 30. } else { 0. };
                let hint = if path.is_absolute() {
                    path.to_string_lossy().into_owned()
                } else {
                    name.clone()
                };
                let row = line(i, selected, hint, p)
                    .child(symbol(icon, indent).when(selected, |d| d.text_color(rgb(p.accent))))
                    .when(wide, |d| d.child(label(name.clone())));
                Self::sidebar_visit(row, path.clone(), cx)
            }
            Row::Favorites => {
                super::toolbar::with_hint(self.library_button(p, cx), tr("お気に入り"), p)
                    .flex_1()
                    .h(px(36.))
                    .pl(px(11.))
                    .gap(px(11.))
                    .text_size(px(14.))
            }
            Row::Group(group) => {
                let group = *group;
                let (name, icon) = group.title();
                let collapsed = self.tree.collapsed.contains(&group);
                line(i, false, name.into(), p)
                    .group("sidebar-section")
                    .child(if group == Group::Drives {
                        drive_icon(p)
                    } else {
                        symbol(icon, 0.)
                    })
                    .when(wide, |d| d.child(label(name.into())))
                    .when(!popup && self.sidebar, |d| {
                        d.child(
                            glyph(if collapsed { "\u{e76c}" } else { "\u{e70d}" })
                                .text_size(px(10.))
                                .when(!collapsed, |d| {
                                    d.opacity(0.)
                                        .group_hover("sidebar-section", |s| s.opacity(1.))
                                })
                                .text_color(rgb(p.sub)),
                        )
                    })
                    .when(group == Group::Tags, |d| {
                        d.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|this, _, window, cx| {
                                this.tree.popup = None;
                                this.sidebar_tags(None, window, cx);
                                cx.stop_propagation();
                            }),
                        )
                    })
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        if popup {
                            this.tree.popup = None;
                        } else if this.sidebar {
                            if !this.tree.collapsed.remove(&group) {
                                this.tree.collapsed.insert(group);
                            }
                        } else {
                            this.tree.popup =
                                Some((group, point(px(52.), event.position().y - px(20.))));
                        }
                        this.focus_list(window, cx);
                        cx.stop_propagation();
                    }))
            }
            Row::Tag(name, color) => {
                let selected = (!name.is_empty()).then(|| name.clone());
                let text = selected
                    .as_deref()
                    .map(|key| self.library.borrow().tag_label(key).to_owned())
                    .unwrap_or_else(|| tr("タグなし").into());
                let path = PathBuf::from(format!("tag:{name}"));
                let valid = tag_key(&path) == Some(name.as_str());
                let active = valid && self.sidebar_selected(&path, cx);
                line(i, active, text.clone(), p)
                    .when(selected.is_some(), |d| d.child(tag_icon(*color, p)))
                    .when(selected.is_none(), |d| d.pl(px(37.)).text_color(rgb(p.sub)))
                    .child(label(text))
                    .when(valid, |d| {
                        d.on_mouse_down(
                            MouseButton::Middle,
                            cx.listener(move |this, _, window, cx| {
                                this.tree.popup = None;
                                this.visit_active(path.clone(), true, window, cx);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.tree.popup = None;
                        this.sidebar_tags(selected.clone(), window, cx);
                        cx.stop_propagation();
                    }))
            }
            Row::Note(text) => line(i, false, text.clone(), p)
                .pl(px(37.))
                .text_color(rgb(p.sub))
                .child(label(text.clone())),
            Row::Drive(..) | Row::Folders { .. } => {
                let (name, path, index, depth) = match item {
                    Row::Drive(name, path) => (name.clone(), path.clone(), 0, 0),
                    Row::Folders { path, depth, start } => {
                        let index = *start + offset;
                        let Some(name) = self
                            .tree
                            .nodes
                            .get(path)
                            .and_then(|n| n.names.as_ref())
                            .and_then(|r| r.as_ref().ok())
                            .and_then(|names| names.get(index))
                        else {
                            return frame;
                        };
                        (
                            name.to_string_lossy().into_owned(),
                            path.join(name),
                            index,
                            *depth,
                        )
                    }
                    _ => return frame,
                };
                let expanded = self.tree.nodes.contains_key(&path);
                let folder = path.clone();
                let row = line(
                    i,
                    self.sidebar_selected(&path, cx),
                    path.to_string_lossy().into_owned(),
                    p,
                )
                .child(
                    div()
                        .id(("branch", i))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .hover(move |s| s.bg(rgb(p.hover)))
                        .child(
                            glyph(if expanded { "\u{e70d}" } else { "\u{e76c}" }).text_size(px(9.)),
                        )
                        .ml(px(23. + (depth as f32 * 14.).min(92.)))
                        .size(px(25.))
                        .text_color(rgb(p.sub))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.expand_drive(folder.clone(), index, cx);
                        })),
                )
                .when(depth > 0, |d| {
                    d.child(glyph("\u{e8b7}").mr(px(10.)).text_size(px(14.)))
                })
                .child(label(name));
                Self::sidebar_visit(row, path, cx)
            }
        };
        frame.child(row)
    }

    pub(super) fn sidebar_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if self.tree.popup.is_none() {
            return false;
        }
        self.tree.popup = None;
        cx.notify();
        if event.keystroke.key == "escape" {
            cx.stop_propagation();
            return true;
        }
        false
    }

    fn sidebar_list(
        &self,
        group: Option<Group>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> gpui::UniformList {
        let rows = self.sidebar_rows(group);
        let id = group.map_or(usize::from(self.sidebar), |g| g as usize + 2);
        let count = rows.count;
        uniform_list(
            ("navigation", id),
            count,
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range
                    .map(|i| this.sidebar_row(i, &rows, group.is_some(), p, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .h(px(ROW * count as f32))
        .max_h_full()
        .w_full()
    }

    pub(super) fn sidebar(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let separator = div()
            .h(px(1.))
            .flex_none()
            .ml(px(4.))
            .mr(px(8.))
            .bg(rgb(p.line));
        let toggle =
            super::toolbar::with_hint(button("menu", "\u{e700}", p), tr("ナビゲーションペイン"), p)
                .w(px(40.))
                .h(px(36.))
                .aria_expanded(self.sidebar)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.tree.popup = None;
                    this.sidebar = !this.sidebar;
                    cx.notify();
                }));
        let mut sidebar = div()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .w(px(if self.sidebar {
                self.layout.sidebar_width
            } else {
                52.
            }))
            .bg(rgb(p.rail))
            .border_r_1()
            .border_color(rgb(p.line))
            .child(
                div()
                    .h(px(55.))
                    .flex_none()
                    .pl(px(4.))
                    .pt(px(2.))
                    .child(toggle),
            )
            .child(separator)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .py(px(4.))
                    .overflow_hidden()
                    .child(self.sidebar_list(None, p, cx))
                    // 余白にだけイベントを登録し、項目の選択やスクロールでは開閉しない。
                    .child(div().id("sidebar-blank").min_h_0().flex_1().when(
                        self.general.toggle_blank,
                        |d| {
                            d.on_click(cx.listener(|this, _, _, cx| {
                                this.sidebar = !this.sidebar;
                                this.tree.popup = None;
                                cx.stop_propagation();
                                cx.notify();
                            }))
                        },
                    )),
            )
            .child(
                div()
                    .h(px(1.))
                    .flex_none()
                    .ml(px(4.))
                    .mr(px(8.))
                    .bg(rgb(p.line)),
            )
            .child(
                div()
                    .flex()
                    .h(px(46.))
                    .flex_none()
                    .px(px(4.))
                    .py(px(5.))
                    .child(
                        Self::accessible_navigation(
                            line(usize::MAX, false, tr("設定と操作ガイド").into(), p)
                                .accessibility_id("OpenSettings"),
                            cx,
                            Self::settings,
                        )
                        .child(symbol("\u{e713}", 0.))
                        .when(self.sidebar, |d| d.child(label(tr("設定").into())))
                        .on_click(cx.listener(|this, _, window, cx| this.settings(window, cx))),
                    ),
            );
        if let Some((group, position)) = self.tree.popup {
            let pane = div()
                .id("sidebar-popup")
                .occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.tree.popup = None;
                    cx.stop_propagation();
                    cx.notify();
                }))
                .flex()
                .flex_col()
                .w(px(248.))
                .max_h(px(360.))
                .overflow_hidden()
                .bg(rgb(p.surface))
                .border_1()
                .border_color(rgb(p.line))
                .py(px(5.))
                .rounded_md()
                .shadow_md()
                .child(self.sidebar_list(Some(group), p, cx));
            sidebar = sidebar.child(
                deferred(
                    anchored()
                        .position(position)
                        .snap_to_window_with_margin(px(6.))
                        .child(pane),
                )
                .priority(3),
            );
        }
        sidebar
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str, path: &str) -> Place {
        Place {
            label: name.into(),
            path: path.into(),
            network: false,
            cloud: false,
            capacity: None,
        }
    }

    #[test]
    fn known_place_names_change_language_but_custom_labels_stay_intact() {
        let places = [place("ダウンロード", r"D:\Downloads")];
        let mut drive = place("ホーム", r"C:\");
        drive.capacity = Some((1, 2));
        for lang in crate::language::Language::all().skip(1) {
            lang.with_active(|| {
                assert_eq!(
                    pin_name(&places[0].path, "Downloads", &places),
                    tr("ダウンロード")
                );
                assert_eq!(pin_name(&places[0].path, "ホーム", &places), "ホーム");
                assert_eq!(drive_name(&drive), "ホーム");
            });
        }
    }

    #[test]
    fn pin_names_translate_only_default_names() {
        let places = [place("ダウンロード", r"D:\Downloads")];
        assert_eq!(
            pin_name(&places[0].path, "Downloads", &places),
            tr("ダウンロード")
        );
        assert_eq!(pin_name(&places[0].path, "共有資料", &places), "共有資料");
        assert_eq!(
            pin_name(Path::new(r"E:\Downloads"), "Downloads", &places),
            "Downloads"
        );
        let mut drive = place("D:", r"D:\");
        assert_eq!(drive_name(&drive), "D:");
        drive.capacity = Some((1, 2));
        assert_eq!(drive_name(&drive), fill("ローカルディスク ({0})", "D:"));
    }

    #[test]
    fn folder_loading_reads_only_immediate_directories_in_natural_order() -> std::io::Result<()> {
        let temp = tempfile::tempdir()?;
        for name in ["item10", "item2", "item2/child"] {
            std::fs::create_dir(temp.path().join(name))?;
        }
        std::fs::write(temp.path().join("ignored.txt"), b"")?;
        let names = folders(temp.path(), &AtomicBool::new(false)).unwrap();
        assert_eq!(names, [OsString::from("item2"), OsString::from("item10")]);
        Ok(())
    }

    #[test]
    fn tree_uses_ranges_and_cancels_stale_results_after_collapse() {
        let root = Path::new(r"C:\");
        let mut tree = Tree::default();
        let ticket = tree.toggle(root, 0).unwrap();
        let names = (0..10000).map(|i| OsString::from(i.to_string())).collect();
        assert!(tree.loaded(root, &ticket, Ok(names)));
        let child = root.join("7");
        let child_ticket = tree.toggle(&child, 7).unwrap();
        let mut rows = Rows::default();
        tree.branch(root, 1, &mut rows);
        assert_eq!((rows.count, rows.spans.len()), (10001, 3));
        assert!(matches!(rows.get(8), Some((Row::Note(_), 0))));
        assert!(matches!(
            rows.get(9),
            Some((Row::Folders { start: 8, .. }, 0))
        ));
        assert!(tree.toggle(root, 0).is_none());
        assert!(child_ticket.load(Ordering::Relaxed));
        assert!(tree.nodes.is_empty());
        let new_ticket = tree.toggle(root, 0).unwrap();
        assert!(!tree.loaded(root, &ticket, Ok(Vec::new())));
        assert!(tree.loaded(root, &new_ticket, Err("アクセス拒否".into())));
        let mut rows = Rows::default();
        tree.branch(root, 1, &mut rows);
        assert_eq!(rows.count, 1);
        assert!(matches!(rows.get(0),Some((Row::Note(text),_)) if text=="アクセス拒否"));
    }
}
