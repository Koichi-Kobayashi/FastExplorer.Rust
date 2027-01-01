//! 内部と外部からのドロップは確認後に転送する。Alt で開始した外向きのドラッグだけ
//! Windows Shell に引き渡す。どちらもクリップボードには触れない。
use super::{Explorer, model::Tab, operations::Command, view::Palette};
use crate::language::{item_count, tr};
use fast_explorer::shell::menu::Prepared;
use gpui::{
    Bounds, Context, Div, ExternalPaths, Modifiers, Pixels, Point, Stateful, Window, div,
    prelude::*, px, rgb,
};
use std::{
    cell::{Cell, RefCell},
    os::windows::ffi::OsStrExt,
    path::{Component, Path, PathBuf, Prefix},
    sync::{Arc, Weak},
    time::Duration,
};
use windows::Win32::{
    System::Ole::DROPEFFECT_COPY,
    UI::{
        Input::KeyboardAndMouse::{
            GetActiveWindow, GetAsyncKeyState, GetCapture, ReleaseCapture, VK_ESCAPE, VK_LBUTTON,
            VK_RBUTTON,
        },
        Shell::SHDoDragDrop,
        WindowsAndMessaging::{GetForegroundWindow, GetSystemMetrics, SM_SWAPBUTTON},
    },
};

thread_local! {
    // OLE の入れ子のメッセージループから自分の IDropTarget に戻っても転送しない。
    static SENDING: Cell<bool> = const { Cell::new(false) };
}

// 画面の行を組み立てるたびに選択集合を列挙しない。ドラッグ開始時だけスナップショットを作る。
// 所有権を取り出すのはドロップ先の一度だけ。キャンセルならそのまま破棄される。
#[derive(Default)]
struct FileDrag {
    paths: RefCell<Vec<PathBuf>>,
    hover: RefCell<Hover>,
    ticket: Cell<Option<Arc<()>>>,
}

impl FileDrag {
    fn external_ticket(&self) -> Weak<()> {
        let ticket = Arc::new(());
        let weak = Arc::downgrade(&ticket);
        self.ticket.set(Some(ticket));
        weak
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    Copy,
    Move,
}

// Alt を押して開始した外向きの操作はここに来ない。開始後の Alt や Ctrl+Shift は
// リンクを意味するため、タブでも一覧でも勝手にコピーや移動へ変更しない。
fn internal_intent(m: Modifiers) -> Option<Intent> {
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
    fn accept(self, folder: &Path, modifiers: Modifiers) -> Option<(Vec<PathBuf>, Intent)> {
        if SENDING.get() {
            return None;
        }
        match self {
            Self::Internal(drag) => {
                let action = internal_intent(modifiers)?;
                let paths = drag.paths.take();
                allowed(&paths, folder).then_some((paths, action))
            }
            // Windows 版 GPUI は送信元に DROPEFFECT_COPY を返す。
            // 送信元の移動許可を取得できないので、Shift を押していてもコピー専用。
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
        } else {
            match internal_intent(modifiers) {
                Some(Intent::Move) => tr("移動"),
                Some(Intent::Copy) => tr("コピー"),
                None => tr("ドロップ不可"),
            }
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

// GPUI Windows は OLE を UI スレッドで初期化済み。通常版の Shell データを使い、
// 外部アプリにはコピーだけを許可する。戻り値を見て移動元を削除する処理は行わない。
fn shell_copy(prepared: &Prepared) -> windows::core::Result<()> {
    let data = prepared.drag_data()?;
    // データ取得中にユーザーがボタンを放したり、別のウィンドウに移った場合も中止。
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
            return Ok(());
        }
        ReleaseCapture()?;
        SENDING.set(true);
        let result = SHDoDragDrop(Some(owner), &data, None, DROPEFFECT_COPY);
        SENDING.set(false);
        result.map(|_| ())
    }
}

impl Explorer {
    fn accepts_file_drop(&self) -> bool {
        !self.dialog_open()
            && self.can_operate(Command::Paste)
            && self.tab().history.special().is_none()
    }

    fn export_drag(
        &self,
        paths: Vec<PathBuf>,
        ticket: Weak<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = window.window_handle();
        let id = self.tab().id;
        let (entries, visible) = self.tab().visible_snapshot();
        let cancel = ticket.clone();
        let task = cx.background_spawn(async move {
            let prepared = Prepared::prepare(&paths, || cancel.strong_count() == 0);
            (paths, prepared)
        });
        cx.spawn(async move |this, cx| {
            let (paths, prepared) = task.await;
            // Esc やボタン解放でドロップ元が破棄されると、この操作のチケットだけが失効する。
            // すぐに別のドラッグが始まっても、そのドラッグを奪わない。
            loop {
                if ticket.strong_count() == 0 {
                    return;
                }
                let ready = handle.update(cx, |_, window, cx| {
                    if !cx.has_active_drag() {
                        return None;
                    }
                    let active = window.is_window_active();
                    if active
                        && prepared.is_ok()
                        && Bounds::new(Point::default(), window.viewport_size())
                            .contains(&window.mouse_position())
                    {
                        return Some(false);
                    }
                    let valid = this
                        .update(cx, |app, cx| {
                            app.end_selection(false, cx);
                            let tab = app.tab();
                            let (current, order) = tab.visible_snapshot();
                            active
                                && app.accepts_file_drop()
                                && tab.id == id
                                && Arc::ptr_eq(&entries, &current)
                                && Arc::ptr_eq(&visible, &order)
                                && app.selected_paths() == paths
                        })
                        .unwrap_or(false);
                    (cx.stop_active_drag(window) && valid).then_some(true)
                });
                match ready {
                    Ok(Some(true)) => break,
                    Ok(Some(false)) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await
                    }
                    _ => return,
                }
            }
            // OLE から GPUI へ再入するため、Window / App の可変借用を解放してから呼ぶ。
            if let Err(error) = prepared.and_then(|data| shell_copy(&data)) {
                let _ = this.update(cx, |app, cx| {
                    if app.tab().id == id {
                        app.pages[app.active].tab.error =
                            Some(format!("外部へのドラッグを開始できませんでした。{error}"));
                        cx.notify();
                    }
                });
            }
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
                    if external {
                        // 外部用のドラッグには内部転送用パスを入れない。準備中の解放はキャンセル。
                        if !tab.selected(row) || !exportable(&paths) {
                            return 0;
                        }
                        this.export_drag(paths, drag.external_ticket(), window, cx);
                    } else {
                        drag.paths.replace(paths);
                    }
                    count
                })
                .unwrap_or_default();
            cx.new(|_| DragLabel {
                offset,
                count,
                palette: p,
                external,
            })
        })
    }

    fn tab_accepts_drop(&self) -> bool {
        !SENDING.get()
            && !self.dialog_open()
            && !self.ops.blocks_refresh()
            && !self.special.applying()
            && !self.editing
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
        let target = (cx.entity_id(), id);
        let folder = Arc::<Path>::from(path);
        let internal = folder.clone();
        let external = folder.clone();
        row.drag_over::<FileDrag>(move |style, _, _, _| style.bg(rgb(p.select)))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(rgb(p.select)))
            .on_drag_move(
                cx.listener(move |this, event: &gpui::DragMoveEvent<FileDrag>, _, cx| {
                    let Some(drag) = event.dragged_item().downcast_ref::<FileDrag>() else {
                        return;
                    };
                    let bounds = event.bounds;
                    let inside = bounds.contains(&event.event.position)
                        && this.tab_strip().contains(&event.event.position)
                        && this.tab().id != id
                        && !drag.paths.borrow().is_empty();
                    let Some(timer) = drag.hover.borrow_mut().track(target, inside) else {
                        return;
                    };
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
                }),
            )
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
            && let Some((paths, action)) = payload.accept(folder, window.modifiers())
        {
            // 実体の照合と同名の確認は一覧へのドロップと同じワーカーで行う。
            self.confirm_drop(paths, folder.to_owned(), action == Intent::Move, window, cx);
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
        if let Some((paths, action)) = payload.accept(&folder, window.modifiers()) {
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
    fn internal_tab_and_list_agree_on_copy_move_and_unsupported_links() {
        let folder = Path::new(r"C:\先");
        let paths = [PathBuf::from(r"C:\元\資料.txt")];
        for bits in 0..8 {
            let m = Modifiers {
                control: bits & 1 != 0,
                shift: bits & 2 != 0,
                alt: bits & 4 != 0,
                ..Default::default()
            };
            let drag = FileDrag::default();
            drag.paths.replace(paths.to_vec());
            let expected = match bits {
                0 | 1 => Some(Intent::Copy),
                2 => Some(Intent::Move),
                _ => None,
            };
            assert_eq!(
                Payload::Internal(&drag).accept(folder, m).map(|(_, a)| a),
                expected
            );
            assert_eq!(
                Payload::External(&paths).accept(folder, m).unwrap().1,
                Intent::Copy
            );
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
                .accept(Path::new(r"D:\先"), Modifiers::default())
                .is_some()
        );
    }

    #[test]
    fn external_drop_rejects_self_export_and_invalid_batches() {
        let folder = Path::new(r"D:\先");
        let good = PathBuf::from(r"\\?\C:\資料\受領済み.pdf");
        let accept =
            |paths: &[PathBuf]| Payload::External(paths).accept(folder, Modifiers::default());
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
    fn external_drag_has_no_internal_payload_and_a_cancelled_ticket_stays_invalid() {
        let first = FileDrag::default();
        let ticket = first.external_ticket();
        assert!(first.paths.take().is_empty());
        assert!(ticket.upgrade().is_some());
        drop(first);
        let next = FileDrag::default();
        let current = next.external_ticket();
        assert!(ticket.upgrade().is_none());
        assert!(current.upgrade().is_some());
        assert!(next.paths.take().is_empty());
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
        drag.paths.replace(snapshot(&tab, 0));
        assert_eq!(snapshot(&tab, 2).len(), 1);
        tab.clear_selection();
        assert_eq!(drag.paths.take().len(), 2);
        assert!(drag.paths.take().is_empty());
        Ok(())
    }
}
