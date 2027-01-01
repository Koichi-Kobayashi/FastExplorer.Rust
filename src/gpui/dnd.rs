//! 内部と外部からのドロップは確認後に転送する。Alt で開始した外向きのドラッグだけ
//! Windows Shell に引き渡す。どちらもクリップボードには触れない。
use super::{Explorer, model::Tab, operations::Command, view::Palette};
use crate::language::{item_count, tr};
use fast_explorer::shell::menu::Prepared;
use gpui::{
    Bounds, Context, Div, ExternalPaths, Pixels, Point, Stateful, Window, div, prelude::*, px, rgb,
};
use std::{
    cell::Cell,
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
    paths: Cell<Vec<PathBuf>>,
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

struct DragLabel {
    offset: Point<Pixels>,
    count: usize,
    palette: Palette,
    external: bool,
}

fn moving(ctrl: bool, shift: bool) -> bool {
    shift && !ctrl
}

impl Render for DragLabel {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let modifiers = window.modifiers();
        let action = if self.external {
            "外部へコピー"
        } else if moving(modifiers.control, modifiers.shift) {
            tr("移動")
        } else {
            tr("コピー")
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
                        "選択済みの項目からドラッグしてください".to_owned()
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
    if !matches!(
        prefix.kind(),
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _)
    ) {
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
                        drag.paths.set(paths);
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
                let modifiers = window.modifiers();
                this.receive_drop(
                    row,
                    drag.paths.take(),
                    moving(modifiers.control, modifiers.shift),
                    window,
                    cx,
                );
            }))
            .on_drop(cx.listener(move |this, files: &ExternalPaths, window, cx| {
                // Windows 版 GPUI の IDropTarget は送信元に DROPEFFECT_COPY を返す。
                // ここで移動すると送信元の想定と違ってしまうため、外部からは常にコピーする。
                this.receive_drop(row, files.paths().to_vec(), false, window, cx);
            }))
    }

    fn receive_drop(
        &mut self,
        row: Option<usize>,
        paths: Vec<PathBuf>,
        moving: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if SENDING.get() || !self.accepts_file_drop() {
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
        if allowed(&paths, &folder) {
            self.confirm_drop(paths, folder, moving, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::model::Action;

    #[test]
    fn only_explicit_shift_moves_an_internal_selection() {
        assert!(moving(false, true));
        assert!(!moving(false, false));
        assert!(!moving(true, true));
        assert!(!moving(true, false));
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
        drag.paths.set(snapshot(&tab, 0));
        assert_eq!(snapshot(&tab, 2).len(), 1);
        tab.clear_selection();
        assert_eq!(drag.paths.take().len(), 2);
        assert!(drag.paths.take().is_empty());
        Ok(())
    }
}
