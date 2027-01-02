//! 内部と外部からのドロップは確認後に転送する。ウィンドウ外に出たときに初めて
//! Windows Shell に引き渡す。どちらもクリップボードには触れない。
use super::{Explorer, model::Tab, operations::Command, view::Palette};
pub(super) mod inbound;
use crate::language::{item_count, tr};
#[path = "../file_drop/policy.rs"]
mod policy;
use fast_explorer::shell::menu::Prepared;
use gpui::{
    Bounds, Context, Div, ExternalPaths, Modifiers, Pixels, Point, Stateful, Window, div,
    prelude::*, px, rgb,
};
use policy::{DragPolicy, Effect as Intent};
use std::{
    cell::{Cell, RefCell},
    os::windows::ffi::OsStrExt,
    path::{Component, Path, PathBuf, Prefix},
    rc::Rc,
    sync::{Arc, Weak},
    time::Duration,
};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetActiveWindow, GetAsyncKeyState, GetCapture, ReleaseCapture, VK_ESCAPE, VK_LBUTTON,
        VK_RBUTTON,
    },
    WindowsAndMessaging::{GetForegroundWindow, GetSystemMetrics, SM_SWAPBUTTON},
};

thread_local! {
    // OLE の入れ子のメッセージループから自分の IDropTarget に戻っても転送しない。
    static SENDING: Cell<bool> = const { Cell::new(false) };
}

// 画面の行を組み立てるたびに選択集合を列挙しない。ドラッグ開始時だけスナップショットを作る。
// 所有権を取り出すのはドロップ先の一度だけ。キャンセルならそのまま破棄される。
#[derive(Default)]
pub(super) struct FileDrag {
    source: Cell<Option<Source>>,
    paths: RefCell<Arc<Vec<PathBuf>>>,
    hover: RefCell<Hover>,
    preview: Preview,
    ticket: RefCell<Option<Arc<()>>>,
}

impl FileDrag {
    // 外へ出た一回につき一度だけ準備する。戻った時点で直前の処理を失効させる。
    fn outbound(&self, outside: bool) -> Option<Weak<()>> {
        let mut slot = self.ticket.borrow_mut();
        if !outside {
            slot.take();
            return None;
        }
        if slot.is_some() {
            return None;
        }
        Some(Arc::downgrade(slot.insert(Arc::new(()))))
    }
}

// ペインごとに同じ数字のタブIDがある。ポインターが離れた時とドラッグが
// 終わった時に所有権を手放し、古いタイマーからの切り替えを無効にする。
#[derive(Default)]
struct Hover {
    target: Option<(gpui::EntityId, u64)>,
    timer: Option<Arc<()>>,
}

impl Hover {
    fn track(&mut self, target: (gpui::EntityId, u64), inside: bool) -> Option<Weak<()>> {
        if self.target == Some(target) {
            if !inside {
                *self = Self::default();
            }
            return None;
        }
        if !inside {
            return None;
        }
        self.target = Some(target);
        let timer = Arc::new(());
        let weak = Arc::downgrade(&timer);
        self.timer = Some(timer);
        Some(weak)
    }
}

fn tab_folder(tab: &Tab) -> Option<&Path> {
    tab.history.current().filter(|path| file_path(path))
}

fn tab_matches(tab: &Tab, id: u64, folder: &Path) -> bool {
    tab.id == id && tab_folder(tab) == Some(folder)
}

struct DragLabel {
    offset: Point<Pixels>,
    count: usize,
    palette: Palette,
    external: bool,
    preview: Preview,
}

// 一覧からの内部ドラッグは同じ親の項目だけなので、表示には先頭のルートだけで足りる。
// ペインをまたいで古い表示を使わないよう、ポインター位置も一緒に記録する。
#[derive(Clone, Default)]
struct Preview(Rc<Cell<Option<HoverEffect>>>);

#[derive(Clone, Copy)]
struct HoverEffect {
    point: Point<Pixels>,
    tab: bool,
    same_root: bool,
}

impl FileDrag {
    fn preview(&self, point: Point<Pixels>, folder: &Path, tab: bool) {
        self.preview
            .0
            .set(self.paths.borrow().first().map(|source| HoverEffect {
                point,
                tab,
                same_root: crate::transfer::same_root(source, folder),
            }));
    }
}

impl HoverEffect {
    fn action(self, m: Modifiers) -> Option<Intent> {
        DragPolicy::from_keys(m.control, m.shift, m.alt, self.tab)?.for_root(self.same_root)
    }
}

// Move は移動する項目を一つ以上含む。実行時にも項目ごとにルートを再判定する。
fn batch_intent(paths: &[PathBuf], folder: &Path, policy: DragPolicy) -> Option<Intent> {
    let mut intent = Intent::Copy;
    for path in paths {
        if policy.effect(path, folder)? == Intent::Move {
            intent = Intent::Move;
        }
    }
    (!paths.is_empty()).then_some(intent)
}

// 他アプリへの送信は宛先パスが分からないため、明示したときだけ移動を許可する。
fn export_intent(m: Modifiers) -> Option<Intent> {
    match (m.alt, m.control, m.shift) {
        (true, _, _) | (_, true, true) => None,
        (_, _, true) => Some(Intent::Move),
        _ => Some(Intent::Copy),
    }
}

const MAX_HDROP: usize = 64 * 1024 * 1024;

// 通常版 shell::drop_data と同じ上限。GPUI が既に展開したパスを受け取るため、
// ここではアプリ側で複製する前に、DROPFILES 相当のサイズを検査する。
// 20 バイトのヘッダー、各パス末尾の NUL、最後の追加 NUL を含める。
fn fits_hdrop(paths: &[PathBuf], limit: usize) -> bool {
    let Some(payload) = limit.checked_sub(20 + 2) else {
        return false;
    };
    if paths.is_empty() || paths.len() > payload / 2 {
        return false;
    }
    let units = payload / 2 - paths.len();
    // まず UTF-16 単位数の上界で判定する。境界付近の日本語・絵文字だけ正確に数え直す。
    paths
        .iter()
        .try_fold(units, |left, p| left.checked_sub(p.as_os_str().len()))
        .is_some()
        || paths
            .iter()
            .try_fold(units, |left, p| {
                left.checked_sub(p.as_os_str().encode_wide().count())
            })
            .is_some()
}

enum Payload<'a> {
    Internal(&'a FileDrag),
    External(&'a [PathBuf]),
}

impl Payload<'_> {
    fn accept(
        self,
        folder: &Path,
        modifiers: Modifiers,
        tab: bool,
    ) -> Option<(Vec<PathBuf>, Intent)> {
        if SENDING.get() {
            return None;
        }
        match self {
            Self::Internal(drag) => {
                if drag.source.get().is_some_and(|s| s.external_only) {
                    return None;
                }
                let policy =
                    DragPolicy::from_keys(modifiers.control, modifiers.shift, modifiers.alt, tab)?;
                let paths = Arc::unwrap_or_clone(drag.paths.take());
                let action = batch_intent(&paths, folder, policy)?;
                allowed(&paths, folder).then_some((paths, action))
            }
            // GPUI の修飾キーでは移動を判定しない。OLE が検証した要求だけを後で採用する。
            Self::External(paths) => (fits_hdrop(paths, MAX_HDROP) && allowed(paths, folder))
                .then(|| (paths.to_vec(), Intent::Copy)),
        }
    }
}

impl Render for DragLabel {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let modifiers = window.modifiers();
        let action = if self.external {
            tr("外部へコピー")
        } else if let Some(target) = self
            .preview
            .0
            .get()
            .filter(|h| h.point == window.mouse_position())
        {
            match target.action(modifiers) {
                Some(Intent::Move) => tr("移動"),
                Some(Intent::Copy) => tr("コピー"),
                None => tr("ドロップ不可"),
            }
        } else {
            // ドロップ先を離れたら直前の操作名を残さない。
            ""
        };
        let p = self.palette;
        div()
            .pl(self.offset.x + px(8.))
            .pt(self.offset.y + px(8.))
            .child(
                div()
                    .rounded_md()
                    .shadow_md()
                    .py(px(5.))
                    .px(px(10.))
                    .text_size(px(13.))
                    .text_color(rgb(p.text))
                    .bg(rgb(p.select))
                    .child(if self.count == 0 {
                        tr("選択済みの項目からドラッグしてください").to_owned()
                    } else if action.is_empty() {
                        item_count(self.count)
                    } else {
                        format!("{}  ·  {action}", item_count(self.count))
                    }),
            )
    }
}

fn snapshot(tab: &Tab, row: usize) -> Vec<PathBuf> {
    let Some(entry) = tab.entry(row) else {
        return vec![];
    };
    if !tab.selected(row) || tab.selection_count() <= 1 {
        return vec![tab.path().join(&entry.name)];
    }
    let (entries, indices) = tab.selection_snapshot();
    indices
        .into_iter()
        .map(|i| tab.path().join(&entries[i].name))
        .collect()
}

// CF_HDROP で扱うのはドライブや UNC の実ファイルのみ。デバイス名空間や代替データストリーム、
// 相対パスは受け付けない。シンボリックリンク等の実体確認はワーカー側で行う。
fn file_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    if prefix.as_os_str().as_encoded_bytes().contains(&0)
        || !matches!(
            prefix.kind(),
            Prefix::Disk(_)
                | Prefix::VerbatimDisk(_)
                | Prefix::UNC(_, _)
                | Prefix::VerbatimUNC(_, _)
        )
    {
        return false;
    }
    parts.all(|part| match part {
        Component::RootDir => true,
        Component::Normal(name) => !name.as_encoded_bytes().iter().any(|&b| b == 0 || b == b':'),
        _ => false,
    })
}

fn allowed(paths: &[PathBuf], folder: &Path) -> bool {
    !paths.is_empty()
        && file_path(folder)
        && paths.iter().all(|path| {
            let same =
                |a: &Path, b: &Path| a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str());
            path.file_name().is_some()
                && file_path(path)
                && path.parent().is_some_and(|parent| !same(parent, folder))
                && !folder.ancestors().any(|parent| same(parent, path))
        })
}

fn exportable(paths: &[PathBuf]) -> bool {
    !paths.is_empty()
        && paths
            .iter()
            .all(|p| p.file_name().is_some() && file_path(p))
}

// OLE を呼ぶ前に GPUI のキャプチャを解放する。移動を許可するのは、外に出る
// ときに Shift が押されていた場合だけ。実際に行う処理は Windows と受取側が決める。
fn shell_export(prepared: &Prepared, moving: bool) -> windows::core::Result<bool> {
    unsafe {
        let owner = GetActiveWindow();
        let button = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
            VK_LBUTTON
        } else {
            VK_RBUTTON
        };
        if owner.is_invalid()
            || owner != GetForegroundWindow()
            || owner != GetCapture()
            || GetAsyncKeyState(i32::from(button.0)) >= 0
            || GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0
        {
            return Ok(false);
        }
        ReleaseCapture()?;
    }
    // 通常版と同じ Shell データと移動完了の判定を使用。送信側で元ファイルを削除しない。
    SENDING.set(true);
    let result = if moving {
        prepared.drag()
    } else {
        prepared.drag_copy().map(|_| false)
    };
    SENDING.set(false);
    result
}

fn outside(window: &Window) -> bool {
    !Bounds::new(Point::default(), window.viewport_size()).contains(&window.mouse_position())
}

#[derive(Clone, Copy)]
struct Source {
    pane: gpui::EntityId,
    tab: u64,
    listing: usize,
    row: usize,
    external_only: bool,
}

impl Source {
    fn matches(self, tab: &Tab, paths: &[PathBuf]) -> bool {
        self.tab == tab.id
            && !tab.loading
            && self.listing == tab.listing_id()
            && !paths.is_empty()
            && snapshot(tab, self.row) == paths
    }

    fn export(self, modifiers: Modifiers) -> Option<Intent> {
        if self.external_only {
            Some(Intent::Copy)
        } else {
            export_intent(modifiers)
        }
    }
}

impl Explorer {
    fn accepts_file_drop(&self) -> bool {
        !self.dialog_open()
            && self.can_operate(Command::Paste)
            && self.tab().history.special().is_none()
    }

    pub(super) fn file_drag_move(
        &mut self,
        event: &gpui::DragMoveEvent<FileDrag>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = event.dragged_item().downcast_ref::<FileDrag>() {
            self.try_export(drag, window, cx);
        }
    }

    fn try_export(&self, drag: &FileDrag, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = drag.source.get().filter(|s| s.pane == cx.entity_id()) else {
            return;
        };
        let intent = source.export(window.modifiers());
        let Some(ticket) = drag.outbound(outside(window) && intent.is_some()) else {
            return;
        };
        // 画面内のドラッグでは Shell を呼ばない。準備中に戻っても内部ドロップ用の
        // データは残す。ドラッグ中に別タブが開いても元のタブの項目だけを扱う。
        let Some(tab) = self
            .pages
            .iter()
            .map(|p| &p.tab)
            .find(|t| t.id == source.tab)
        else {
            return;
        };
        let (entries, visible) = tab.visible_snapshot();
        let paths = drag.paths.borrow().clone();
        let cancel = ticket.clone();
        let task = cx.background_spawn(async move {
            let prepared = (exportable(&paths) && fits_hdrop(&paths, MAX_HDROP))
                .then(|| Prepared::prepare(&paths, || cancel.strong_count() == 0));
            (paths, prepared)
        });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let (paths, prepared) = task.await;
            if ticket.strong_count() == 0 {
                return;
            }
            let ready = handle.update(cx, |_, window, cx| {
                if !cx.has_active_drag() || !outside(window) {
                    return false;
                }
                let current_intent = source.export(window.modifiers());
                let valid = this
                    .update(cx, |app, cx| {
                        app.end_selection(false, cx);
                        window.is_window_active()
                            && app.tab_accepts_drop()
                            && app.pages.iter().any(|page| {
                                let tab = &page.tab;
                                if tab.id != source.tab {
                                    return false;
                                }
                                let (now, order) = tab.visible_snapshot();
                                Arc::ptr_eq(&entries, &now)
                                    && Arc::ptr_eq(&visible, &order)
                                    && source.matches(tab, &paths)
                            })
                    })
                    .unwrap_or(false);
                cx.stop_active_drag(window) && valid && current_intent == intent
            });
            if !matches!(ready, Ok(true)) {
                return;
            }
            // OLE のメッセージループから再入するため、App / Window の借用は上で終了。
            let Some(prepared) = prepared else { return };
            let result =
                prepared.and_then(|data| shell_export(&data, intent == Some(Intent::Move)));
            let _ = this.update(cx, |app, cx| {
                let Some(page) = app.pages.iter_mut().find(|p| p.tab.id == source.tab) else {
                    return;
                };
                match result {
                    Ok(true) => {
                        let folder = page.tab.path().to_owned();
                        app.reload_folders(&[folder].into(), cx);
                    }
                    Ok(false) => return,
                    Err(error) => {
                        page.tab.error = Some(format!(
                            "{} ({error})",
                            tr("ドラッグを準備できませんでした")
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn drag_source(
        &self,
        element: Stateful<Div>,
        row: usize,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.accepts_file_drop() {
            return element;
        }
        let tab = self.tab();
        let (id, listing) = (tab.id, tab.listing_id());
        let owner = cx.weak_entity();
        element.on_drag(FileDrag::default(), move |drag, offset, window, cx| {
            let external = window.modifiers().alt;
            let count = owner
                .update(cx, |this, cx| {
                    this.icons.begin_file_drag();
                    let tab = this.tab();
                    if !this.accepts_file_drop() || (id, listing) != (tab.id, tab.listing_id()) {
                        return 0;
                    }
                    let paths = snapshot(tab, row);
                    let count = paths.len();
                    if count == 0 {
                        return 0;
                    }
                    drag.source.set(Some(Source {
                        pane: cx.entity_id(),
                        tab: id,
                        listing,
                        row,
                        external_only: external,
                    }));
                    drag.paths.replace(Arc::new(paths));
                    // 最初の移動で既にウィンドウ外の場合、次の MouseMove を待たない。
                    this.try_export(drag, window, cx);
                    count
                })
                .unwrap_or_default();
            cx.new(|_| DragLabel {
                offset,
                count,
                palette: p,
                external,
                preview: drag.preview.clone(),
            })
        })
    }
}

// ExternalPaths は GPUI が所有し、内部の FileDrag のようにタイマーを格納できない。
// ペインごとに状態を保持し、ファイルやドラッグ元の参照は持ち越さない。
#[derive(Clone, Default)]
pub(super) struct ExternalHover(std::rc::Rc<RefCell<Hover>>);

impl ExternalHover {
    fn track(
        &self,
        target: (gpui::EntityId, u64),
        inside: bool,
        paths: &[PathBuf],
    ) -> Option<Weak<()>> {
        let timer = self.0.borrow_mut().track(target, inside)?;
        // パスの走査は新しいタブに入ったときだけ。転送先はドロップ時に改めて検査する。
        (fits_hdrop(paths, MAX_HDROP) && exportable(paths)).then_some(timer)
    }

    pub(super) fn cancel(&self) {
        *self.0.borrow_mut() = Hover::default();
    }

    pub(super) fn watch_end(&self) -> gpui::Canvas<()> {
        let hover = self.clone();
        // on_file_drop_exit は最後にホバーした要素しか呼ばれない。別ペインへの移動や
        // タブの再配置を挟んでも、ウィンドウの離脱・解放で両ペインの待機を取り消す。
        gpui::canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let leaving = hover.clone();
                window.on_mouse_event(move |event: &gpui::FileDropEvent, phase, _, _| {
                    if phase == gpui::DispatchPhase::Capture
                        && matches!(
                            event,
                            gpui::FileDropEvent::Exited | gpui::FileDropEvent::Ended
                        )
                    {
                        leaving.cancel();
                    }
                });
                window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, _, _| {
                    if phase == gpui::DispatchPhase::Capture
                        && event.button == gpui::MouseButton::Left
                    {
                        hover.cancel();
                    }
                });
            },
        )
        .absolute()
    }
}

impl Explorer {
    fn tab_accepts_drop(&self) -> bool {
        !SENDING.get()
            && !self.tab_ui.popup_open()
            && !self.dialog_open()
            && !self.ops.blocks_refresh()
            && !self.special.applying()
            && !self.editing
    }

    fn hover_file_tab<T>(
        &self,
        id: u64,
        folder: &Arc<Path>,
        event: &gpui::DragMoveEvent<T>,
        payload: Payload<'_>,
        cx: &mut Context<Self>,
    ) {
        let target = (cx.entity_id(), id);
        let bounds = event.bounds;
        let inside = bounds.contains(&event.event.position)
            && self.tab_strip().contains(&event.event.position)
            && self.tab().id != id
            && self.tab_accepts_drop();
        let timer = match payload {
            Payload::Internal(drag) => {
                if bounds.contains(&event.event.position)
                    && self.tab_strip().contains(&event.event.position)
                {
                    drag.preview(event.event.position, folder, true);
                }
                let eligible = inside
                    && !drag.paths.borrow().is_empty()
                    && !drag.source.get().is_some_and(|s| s.external_only);
                drag.hover.borrow_mut().track(target, eligible)
            }
            Payload::External(paths) => self.tab_ui.external_hover.track(target, inside, paths),
        };
        let Some(timer) = timer else { return };
        let folder = folder.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(700))
                .await;
            if timer.upgrade().is_none() {
                return;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                if cx.has_active_drag()
                    && this.tab_accepts_drop()
                    && bounds.contains(&window.mouse_position())
                    && this.tab_under_pointer(id, window.mouse_position())
                    && this.tab().id != id
                    && let Some(i) = this
                        .pages
                        .iter()
                        .position(|page| tab_matches(&page.tab, id, &folder))
                {
                    this.activate(i, window, cx);
                }
            });
        })
        .detach();
    }

    // タブの並べ替えとは別の型で受け取る。選択中のタブがホームでも、
    // ドロップ先のタブが実フォルダーであればその場所を転送先にできる。
    pub(super) fn file_tab_target(
        &self,
        row: Stateful<Div>,
        tab: &Tab,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(path) = tab_folder(tab).filter(|_| self.tab_accepts_drop()) else {
            return row;
        };
        let id = tab.id;
        let folder = Arc::<Path>::from(path);
        let internal = folder.clone();
        let external = folder.clone();
        let incoming = folder.clone();
        row.drag_over::<FileDrag>(move |style, _, _, _| style.bg(rgb(p.select)))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(rgb(p.select)))
            .on_drag_move(
                cx.listener(move |this, event: &gpui::DragMoveEvent<FileDrag>, _, cx| {
                    let Some(drag) = event.dragged_item().downcast_ref::<FileDrag>() else {
                        return;
                    };
                    this.hover_file_tab(id, &folder, event, Payload::Internal(drag), cx);
                }),
            )
            .on_drag_move(cx.listener(
                move |this, event: &gpui::DragMoveEvent<ExternalPaths>, _, cx| {
                    let Some(drag) = event.dragged_item().downcast_ref::<ExternalPaths>() else {
                        return;
                    };
                    this.hover_file_tab(id, &incoming, event, Payload::External(drag.paths()), cx);
                },
            ))
            .on_drop(cx.listener(move |this, drag: &FileDrag, window, cx| {
                cx.stop_propagation();
                this.receive_tab_drop(id, &internal, Payload::Internal(drag), window, cx);
            }))
            .on_drop(cx.listener(move |this, files: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                this.receive_tab_drop(id, &external, Payload::External(files.paths()), window, cx);
            }))
    }

    fn receive_tab_drop(
        &mut self,
        id: u64,
        folder: &Path,
        payload: Payload<'_>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab_accepts_drop()
            && self
                .pages
                .iter()
                .any(|page| tab_matches(&page.tab, id, folder))
        {
            self.deliver(payload, folder.to_owned(), true, window, cx);
        }
    }

    pub(super) fn drop_target(
        &self,
        element: Stateful<Div>,
        row: Option<usize>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.accepts_file_drop() {
            return element;
        }
        let highlight = if row.is_some() {
            rgb(p.select)
        } else {
            rgb(p.hover)
        };
        // フォルダー行も一覧と同じルート。行ごとのハンドラーは追加しない。
        let element = if row.is_none() {
            element.on_drag_move(cx.listener(
                |this, event: &gpui::DragMoveEvent<FileDrag>, _, _| {
                    if event.bounds.contains(&event.event.position)
                        && let Some(drag) = event.dragged_item().downcast_ref::<FileDrag>()
                    {
                        drag.preview(event.event.position, this.tab().path(), false);
                    }
                },
            ))
        } else {
            element
        };
        element
            .drag_over::<FileDrag>(move |style, _, _, _| style.bg(highlight))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(highlight))
            .on_drop(cx.listener(move |this, drag: &FileDrag, window, cx| {
                cx.stop_propagation();
                this.receive_drop(row, Payload::Internal(drag), window, cx);
            }))
            .on_drop(cx.listener(move |this, files: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                this.receive_drop(row, Payload::External(files.paths()), window, cx);
            }))
    }

    fn receive_drop(
        &mut self,
        row: Option<usize>,
        payload: Payload<'_>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.accepts_file_drop() {
            return;
        }
        let tab = self.tab();
        let folder = if let Some(index) = row {
            let Some(entry) = tab.entry(index).filter(|e| e.directory) else {
                return;
            };
            tab.path().join(&entry.name)
        } else {
            tab.path().to_owned()
        };
        self.deliver(payload, folder, false, window, cx);
    }

    fn deliver(
        &mut self,
        payload: Payload<'_>,
        folder: PathBuf,
        tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let external = matches!(payload, Payload::External(_));
        let Some((paths, action)) = payload.accept(&folder, window.modifiers(), tab) else {
            return;
        };
        if external {
            let Some(sources) = inbound::claim(cx, &paths, &folder, tab) else {
                return;
            };
            self.confirm_external(paths, folder, sources, window, cx);
        } else {
            self.confirm_drop(paths, folder, action == Intent::Move, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::model::Action;

    #[test]
    fn hover_only_survives_continuous_drag_on_the_same_pane_and_tab() {
        let mut hover = Hover::default();
        let left = (gpui::EntityId::from(1), 7);
        let right = (gpui::EntityId::from(2), 7);
        let first = hover.track(left, true).unwrap();
        assert!(hover.track(left, true).is_none());
        assert!(hover.track(right, false).is_none());
        assert!(first.upgrade().is_some());
        let second = hover.track(right, true).unwrap();
        assert!(first.upgrade().is_none());
        hover.track(right, false);
        assert!(second.upgrade().is_none());
        let third = hover.track(right, true).unwrap();
        drop(hover);
        assert!(third.upgrade().is_none());
    }

    #[test]
    fn only_unchanged_real_folder_tabs_are_drop_targets() {
        let folder = Path::new(r"C:\資料");
        let mut tab = Tab::new(4, folder.into());
        tab.locked = true;
        assert!(tab_matches(&tab, 4, folder));
        assert!(!tab_matches(&tab, 5, folder));
        tab.history.visit(PathBuf::from(r"C:\別"));
        assert!(!tab_matches(&tab, 4, folder));
        for path in ["", "tag:品質", "recycle:", "network:", r"\\server"] {
            assert!(tab_folder(&Tab::new(1, path.into())).is_none());
        }
    }

    #[test]
    fn internal_list_and_tab_match_native_policy_and_preview_across_roots() {
        for tab in [false, true] {
            for (destination, same_root) in [
                (r"C:\先", true),
                (r"D:\先", false),
                (r"\\server\共有\先", false),
            ] {
                let folder = Path::new(destination);
                for bits in 0..8 {
                    let m = Modifiers {
                        control: bits & 1 != 0,
                        shift: bits & 2 != 0,
                        alt: bits & 4 != 0,
                        ..Default::default()
                    };
                    let drag = FileDrag::default();
                    let paths = vec![PathBuf::from(r"C:\元\資料.txt")];
                    drag.paths.replace(Arc::new(paths.clone()));
                    drag.preview(Point::default(), folder, tab);
                    let expected = match bits {
                        1 => Some(Intent::Copy),
                        3 | 5 | 7 if !tab => Some(Intent::Copy),
                        2 if tab && !same_root => None,
                        0 | 2 if same_root => Some(Intent::Move),
                        0 | 2 => Some(Intent::Copy),
                        _ => None,
                    };
                    assert_eq!(drag.preview.0.get().unwrap().action(m), expected);
                    assert_eq!(
                        Payload::Internal(&drag)
                            .accept(folder, m, tab)
                            .map(|(_, a)| a),
                        expected
                    );
                    assert_eq!(
                        Payload::External(&paths).accept(folder, m, tab).unwrap().1,
                        Intent::Copy
                    );
                }
            }
        }
    }

    #[test]
    fn hdrop_counts_utf16_separators_and_final_nul_without_opening_files() {
        let paths = [
            PathBuf::from(r"C:\元\資料😀.txt"),
            PathBuf::from(r"\\server\share\別\資料😀.txt"),
        ];
        let expected = 20
            + 2 * ("C:\\元\\資料😀.txt\0\\\\server\\share\\別\\資料😀.txt\0\0"
                .encode_utf16()
                .count());
        assert!(fits_hdrop(&paths, expected));
        assert!(!fits_hdrop(&paths, expected - 1));
        assert!(!fits_hdrop(&paths, 0));
        assert!(!fits_hdrop(&[], MAX_HDROP));
        assert!(
            Payload::External(&paths)
                .accept(Path::new(r"D:\先"), Modifiers::default(), false)
                .is_some()
        );
    }

    #[test]
    fn external_drop_rejects_self_export_and_invalid_batches() {
        let folder = Path::new(r"D:\先");
        let good = PathBuf::from(r"\\?\C:\資料\受領済み.pdf");
        let accept = |paths: &[PathBuf]| {
            Payload::External(paths).accept(folder, Modifiers::default(), false)
        };
        SENDING.set(true);
        let result = accept(std::slice::from_ref(&good));
        SENDING.set(false);
        assert!(result.is_none());
        assert!(accept(std::slice::from_ref(&good)).is_some());
        for bad in [
            "tag:資料",
            "network:",
            r"\\.\PhysicalDrive0",
            "\\\\server\0\\share\\a.txt",
        ] {
            assert!(accept(&[good.clone(), PathBuf::from(bad)]).is_none());
        }
    }

    #[test]
    fn returning_inside_cancels_only_the_previous_export_and_keeps_internal_paths() {
        let drag = FileDrag::default();
        drag.paths
            .replace(Arc::new(vec![PathBuf::from(r"C:\元\資料.txt")]));
        assert!(drag.outbound(false).is_none());
        let first = drag.outbound(true).unwrap();
        assert!(drag.outbound(true).is_none());
        assert!(first.upgrade().is_some());
        assert!(drag.outbound(false).is_none());
        let second = drag.outbound(true).unwrap();
        assert!(first.upgrade().is_none());
        assert!(second.upgrade().is_some());
        assert_eq!(drag.paths.borrow().len(), 1);
        drop(drag);
        assert!(second.upgrade().is_none());
    }

    #[test]
    fn external_only_cannot_fall_back_to_an_internal_drop_or_move() {
        let source = Source {
            pane: gpui::EntityId::from(1),
            tab: 1,
            listing: 3,
            row: 2,
            external_only: true,
        };
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        assert_eq!(source.export(shift), Some(Intent::Copy));
        let drag = FileDrag::default();
        drag.source.set(Some(source));
        drag.paths
            .replace(Arc::new(vec![PathBuf::from(r"C:\元\資料.txt")]));
        assert!(
            Payload::Internal(&drag)
                .accept(Path::new(r"D:\先"), shift, true)
                .is_none()
        );
        let normal = Source {
            external_only: false,
            ..source
        };
        assert_eq!(normal.export(shift), Some(Intent::Move));
        assert_eq!(normal.export(Modifiers::default()), Some(Intent::Copy));
        assert_eq!(
            normal.export(Modifiers {
                control: true,
                ..shift
            }),
            None
        );
    }

    #[test]
    fn shell_export_requires_only_real_absolute_items() {
        let file = PathBuf::from(r"C:\資料\sample.txt");
        assert!(exportable(std::slice::from_ref(&file)));
        assert!(!exportable(&[]));
        for invalid in [r"C:\", r"relative", r"C:\x:stream", r"\\.\PhysicalDrive0"] {
            assert!(!exportable(&[file.clone(), PathBuf::from(invalid)]));
        }
    }

    #[test]
    fn drop_refuses_invalid_or_nested_destinations_for_the_whole_batch() {
        let sources = [
            PathBuf::from(r"C:\元\資料😀"),
            PathBuf::from(r"C:\元\test.txt"),
        ];
        for target in [r"D:\", r"\\server\share\archive", r"C:\元\資料😀2"] {
            assert!(allowed(&sources, Path::new(target)));
        }
        for target in [
            r"c:\元",
            r"C:\元\資料😀",
            r"C:\元\資料😀\sub",
            r"C:\other\..\元",
            r"relative",
        ] {
            assert!(!allowed(&sources, Path::new(target)));
        }
        for source in [
            r"C:\",
            r"relative",
            r"\\.\PhysicalDrive0",
            r"C:\a.txt:stream",
            r"C:\..\src.txt",
        ] {
            assert!(!allowed(
                &[PathBuf::from(source)],
                Path::new(r"D:\destination")
            ));
        }
    }

    #[test]
    fn drag_snapshots_existing_selection_or_only_the_unselected_row() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        for name in ["one", "two", "three"] {
            std::fs::write(root.path().join(name), [])?;
        }
        let mut tab = Tab::new(1, root.path().into());
        let job = tab.request(Action::Refresh).unwrap();
        assert!(tab.apply(job.run()));
        tab.select(0, false, false);
        tab.select(1, true, false);
        let drag = FileDrag::default();
        drag.paths.replace(Arc::new(snapshot(&tab, 0)));
        assert_eq!(snapshot(&tab, 2).len(), 1);
        let source = Source {
            pane: gpui::EntityId::from(1),
            tab: tab.id,
            listing: tab.listing_id(),
            row: 0,
            external_only: false,
        };
        assert!(source.matches(&tab, &drag.paths.borrow()));
        let other = Source { row: 2, ..source };
        let one = snapshot(&tab, 2);
        assert!(other.matches(&tab, &one));
        tab.clear_selection();
        assert!(!source.matches(&tab, &drag.paths.borrow()));
        assert_eq!(drag.paths.take().len(), 2);
        assert!(drag.paths.take().is_empty());
        Ok(())
    }

    #[test]
    fn external_hover_cancels_on_exit_release_or_crossing_panes() {
        let left = ExternalHover::default();
        let right = ExternalHover::default();
        let paths = [PathBuf::from(r"C:\作業\資料😀.txt")];
        let a = (gpui::EntityId::from(1), 4);
        let b = (gpui::EntityId::from(2), 4);
        let first = left.track(a, true, &paths).unwrap();
        assert!(left.track(a, true, &paths).is_none());
        assert!(left.track(a, false, &paths).is_none());
        assert!(first.upgrade().is_none());
        let second = right.track(b, true, &paths).unwrap();
        let listener = right.clone();
        listener.cancel();
        assert!(second.upgrade().is_none());
        let third = right.track(b, true, &paths).unwrap();
        left.cancel();
        assert!(third.upgrade().is_some());
        listener.cancel();
        assert!(third.upgrade().is_none());
        assert!(right.track(b, true, &[]).is_none());
        right.cancel();
        assert!(right.track(b, true, &[PathBuf::from("tag:品質")]).is_none());
    }
}
