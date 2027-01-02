//! 表示中のペインごとに固定ディスクの直下だけを監視する。
//! 通知の受け付け・一覧の作り直し・画面への反映を分離し、更新中も古い一覧を使えるようにする。
use super::super::Explorer;
#[path = "../app/watch/handles.rs"]
mod handles;
use super::{Generation, Job, Listing, Selection, Tab};
use fast_explorer::entries::{self, Entry};
use gpui::{Context, prelude::*};
pub(crate) use handles::during_rename;
#[cfg(test)]
use std::io;
use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    future::poll_fn,
    path::{Component, Path, PathBuf, Prefix},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    task::{Poll, Waker},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Storage::FileSystem::{
            FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
            FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
            FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
            GetDriveTypeW,
        },
        System::Threading::WaitForSingleObject,
    },
    core::PCWSTR,
};

const CHECK: Duration = Duration::from_millis(100);
const QUIET: Duration = Duration::from_millis(180);
const MAX_WAIT: Duration = Duration::from_secs(1);

// ドライブの種類の問い合わせ自体が接続待ちになるため、UNC は問い合わせの前に除外。
fn disk_root(path: &Path) -> Option<&Path> {
    let Component::Prefix(prefix) = path.components().next()? else {
        return None;
    };
    if !path.is_absolute() || !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
        return None;
    }
    path.ancestors().last()
}

struct Notification(HANDLE);
// 変更通知はスレッドに依存しない。監視と改名処理は同じ Mutex を経由する。
unsafe impl Send for Notification {}
impl Notification {
    fn open(path: &Path) -> Option<Self> {
        let root = entries::wide(disk_root(path)?.as_os_str());
        // GetDriveTypeW の戻り値 3 は DRIVE_FIXED。マップしたネットワークドライブも対象外。
        if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != 3 {
            return None;
        }
        let name = entries::wide(entries::extended(path).as_os_str());
        let flags = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        // 有効な UTF-16 バッファを呼び出し中だけ貸し、成功時のハンドルは Drop で閉じる。
        unsafe { FindFirstChangeNotificationW(PCWSTR(name.as_ptr()), false, flags) }
            .ok()
            .map(Self)
    }

    fn poll(&self, signal: &Signal) -> bool {
        // 待機時間 0 で通知の有無だけを調べる。再登録してから再列挙を知らせる。
        match unsafe { WaitForSingleObject(self.0, 0) } {
            WAIT_TIMEOUT => true,
            WAIT_OBJECT_0 => {
                let armed = unsafe { FindNextChangeNotification(self.0) }.is_ok();
                signal.notify();
                armed
            }
            _ => false,
        }
    }
}

impl Drop for Notification {
    fn drop(&mut self) {
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}

#[derive(Default)]
struct Mailbox {
    dirty: bool,
    waker: Option<Waker>,
}

// 何千件変更されても保留するのは 1 件。変更がないときは UI のタイマーも再描画も発生しない。
#[derive(Default)]
struct Signal {
    cancelled: Arc<AtomicBool>,
    mailbox: Mutex<Mailbox>,
}

impl Signal {
    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    fn notify(&self) {
        let wake = {
            let mut slot = self.mailbox.lock().unwrap_or_else(|e| e.into_inner());
            slot.dirty = true;
            slot.waker.take()
        };
        if let Some(waker) = wake {
            waker.wake()
        }
    }
    fn take(&self) -> bool {
        let mut slot = self.mailbox.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut slot.dirty)
    }
    async fn wait(&self) -> bool {
        poll_fn(|cx| {
            let mut slot = self.mailbox.lock().unwrap_or_else(|e| e.into_inner());
            if self.cancelled() {
                Poll::Ready(false)
            } else if std::mem::take(&mut slot.dirty) {
                Poll::Ready(true)
            } else {
                slot.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        })
        .await
    }
}

struct Request {
    path: PathBuf,
    signal: Arc<Signal>,
    resume: bool,
}

// ペインごとに 1 スレッド。監視先の切り替えと破棄もこのスレッド内で完結する。
// 最後の送信側がなくなれば受信待ちが終わる。UI はスレッドの終了を待たない。
fn monitor(rx: mpsc::Receiver<Option<Request>>) {
    let mut current: Option<(Arc<handles::Tracked>, Arc<Signal>)> = None;
    loop {
        let next = if let Some((handle, signal)) = &current {
            match rx.recv_timeout(CHECK) {
                Ok(next) => next,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if handle.resume.swap(false, Ordering::Acquire) {
                        signal.notify();
                    }
                    let stopped = handle
                        .handle
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_ref()
                        .is_some_and(|watch| !watch.poll(signal));
                    if signal.cancelled() || stopped {
                        current = None;
                    }
                    continue;
                }
            }
        } else {
            let Ok(next) = rx.recv() else { return };
            next
        };
        current = None;
        if let Some(request) = next
            && !request.signal.cancelled()
            && let Some(handle) = handles::Tracked::open(&request.path)
        {
            // 他のタブを表示中に発生した変更は、監視を再開した後の再列挙で取り込む。
            if request.resume {
                request.signal.notify();
            }
            current = Some((handle, request.signal));
        }
    }
}

struct Active {
    id: u64,
    path: PathBuf,
    signal: Arc<Signal>,
    deferred: bool,
}
impl Drop for Active {
    fn drop(&mut self) {
        self.signal.cancelled.store(true, Ordering::Release);
        self.signal.notify();
    }
}

#[derive(Default)]
pub(crate) struct Watch {
    tx: Option<mpsc::Sender<Option<Request>>>,
    active: Option<Active>,
}
impl Watch {
    pub(crate) fn pause(&mut self) {
        if self.active.take().is_some()
            && let Some(tx) = &self.tx
        {
            let _ = tx.send(None);
        }
    }
    fn start(&mut self, id: u64, path: PathBuf, cached: bool) -> Option<Arc<Signal>> {
        let resume = cached && self.tx.is_some();
        let signal = Arc::new(Signal::default());
        self.active = Some(Active {
            id,
            path: path.clone(),
            signal: signal.clone(),
            deferred: false,
        });
        if self.tx.is_none() {
            let (tx, rx) = mpsc::channel();
            std::thread::Builder::new()
                .name("gpui-folder-watch".into())
                .spawn(move || monitor(rx))
                .ok()?;
            self.tx = Some(tx);
        }
        let request = Request {
            path,
            signal: signal.clone(),
            resume,
        };
        self.tx.as_ref()?.send(Some(request)).ok()?;
        Some(signal)
    }
}

pub(crate) struct Version {
    generation: Generation,
    selected: Arc<Selection>,
    cursor: Option<usize>,
    anchor: Option<usize>,
}

impl Version {
    pub(crate) fn capture(tab: &Tab) -> Self {
        Self {
            generation: tab.generation,
            selected: tab.selection.clone(),
            cursor: tab.cursor,
            anchor: tab.anchor,
        }
    }

    pub(crate) fn matches(&self, tab: &Tab) -> bool {
        self.generation == tab.generation
            && self.cursor == tab.cursor
            && self.anchor == tab.anchor
            && Arc::ptr_eq(&self.selected, &tab.selection)
    }

    // 絞り込みは同じ Entry を並べ直すだけ。ディスクの再列挙時と違い、
    // ファイル名や時刻を調べず元の添字で照合できる。
    pub(super) fn filter(
        &self,
        old: &[usize],
        new: &Listing,
        cancel: &AtomicBool,
    ) -> Option<Restored> {
        let cursor = self.cursor.and_then(|row| old.get(row));
        let anchor = self.anchor.and_then(|row| old.get(row));
        let mut result = Restored::default();
        // 全選択を解除せずに条件を緩めた場合も、以前見えていない項目は選択しない。
        let mut was_visible = Vec::new();
        if self.selected.all && old.len() < new.entries.len() {
            was_visible.resize(new.entries.len(), false);
            for &i in old {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                was_visible[i] = true;
            }
        }
        result.selection.all = self.selected.all && old.len() >= new.visible.len() / 2;
        let mut first = None;
        for (row, index) in new.visible.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let selected =
                (was_visible.is_empty() || was_visible[*index]) && self.selected.contains(*index);
            if selected {
                first.get_or_insert(row);
            }
            if selected != result.selection.all {
                result.selection.exceptions.insert(*index);
            }
            if Some(index) == cursor {
                result.cursor = Some(row);
            }
            if Some(index) == anchor {
                result.anchor = Some(row);
            }
        }
        // 元の現在行が消えた場合、次の Shift 選択は残った項目から始める。
        result.cursor = result.cursor.or(first);
        result.anchor = result.anchor.or(result.cursor);
        Some(result)
    }
}

pub(in crate::gui) fn identity(entry: &Entry) -> (&OsStr, bool, u64) {
    (entry.name.as_os_str(), entry.directory, entry.created)
}

#[derive(Default)]
pub(super) struct Restored {
    pub(super) selection: Selection,
    pub(super) cursor: Option<usize>,
    pub(super) anchor: Option<usize>,
}

impl Restored {
    pub(super) fn apply(self, tab: &mut Tab) {
        tab.selection = Arc::new(self.selection);
        tab.cursor = self.cursor;
        tab.anchor = self.anchor;
        tab.row_focus &= tab.cursor.is_some();
    }

    pub(super) fn build(
        old: &Listing,
        before: &Version,
        new: &Listing,
        cancel: &AtomicBool,
    ) -> Option<Self> {
        let selected = &before.selected;
        let mut result = Self::default();
        if !selected.all
            && selected.group.is_none()
            && selected.exceptions.is_empty()
            && before.cursor.is_none()
            && before.anchor.is_none()
        {
            return Some(result);
        }
        // 同名でも作成時刻や種類が異なるものを選択しない。
        // Ctrl+A 後に新しく現れたファイルも、勝手に次の操作対象へ加えない。
        let mut wanted = HashSet::new();
        for &i in old.visible.iter() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            if selected.contains(i) {
                wanted.insert(identity(&old.entries[i]));
            }
        }
        let key = |row: usize| old.visible.get(row).map(|&i| identity(&old.entries[i]));
        let cursor = before.cursor.and_then(key);
        let anchor = before.anchor.and_then(key);
        result.selection.all = selected.all;
        let mut first = None;
        for (row, &i) in new.visible.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let id = identity(&new.entries[i]);
            let selected_here = wanted.contains(&id);
            if selected_here {
                first.get_or_insert(row);
            }
            if selected_here != selected.all {
                result.selection.exceptions.insert(i);
            }
            if Some(id) == cursor {
                result.cursor = Some(row);
            }
            if Some(id) == anchor {
                result.anchor = Some(row);
            }
        }
        result.cursor = result.cursor.or(first);
        result.anchor = result.anchor.or(result.cursor);
        Some(result)
    }
}

impl Tab {
    // 読み込み中の Esc や Ctrl+A で対象が変わったら、新しい選択だけを再照合する。
    // ディスクへの再アクセスも UI スレッドでの全件走査も行わない。
    pub(in crate::gui) fn reselect(
        &self,
        outcome: &super::Outcome,
    ) -> Option<impl FnOnce(super::Outcome) -> super::Outcome + use<>> {
        let (version, _) = outcome.restored.as_ref()?;
        if !self.generation.accepts(outcome.ticket) || version.matches(self) {
            return None;
        }
        let old = self.listing.clone()?;
        let current = Version::capture(self);
        let cancel = self.pending.as_ref()?.cancelled.clone();
        Some(move |mut result: super::Outcome| {
            if let Ok(new) = &result.result {
                let restored = if Arc::ptr_eq(&old.entries, &new.entries) {
                    current.filter(&old.visible, new, &cancel)
                } else {
                    Restored::build(&old, &current, new, &cancel)
                };
                result.restored = restored.map(|rows| (current, rows));
            }
            result
        })
    }

    // 貼り付け先では実際に作成された項目を、別タブや操作を続けた一覧では
    // 更新直前に選択していた項目を復元する。名前の照合は列挙と同じワーカーで行う。
    pub(crate) fn transfer_refresh(
        &mut self,
        names: Option<HashSet<OsString>>,
        explorer_order: bool,
        library: &crate::gui::profile::Library,
    ) -> Option<impl FnOnce() -> super::Outcome + use<>> {
        let before = Version::capture(self);
        let mut job = self
            .request(super::Action::Refresh)?
            .with_folder_order(explorer_order)
            .with_tags(library);
        let current = Version::capture(self);
        let cancelled = job.cancelled.clone();
        let previous = job.previous.take();
        Some(move || {
            let mut outcome = job.run();
            if let Ok(list) = &outcome.result {
                let restored = if let Some(names) = names {
                    let mut selected = Restored::default();
                    for (row, &index) in list.visible.iter().enumerate() {
                        if cancelled.load(Ordering::Relaxed) {
                            break;
                        }
                        if names.contains(&list.entries[index].name) {
                            selected.selection.exceptions.insert(index);
                            selected.cursor.get_or_insert(row);
                            if selected.selection.exceptions.len() == names.len() {
                                break;
                            }
                        }
                    }
                    selected.anchor = selected.cursor;
                    outcome.scroll_selection = selected.cursor.is_some();
                    Some(selected)
                } else {
                    previous
                        .as_ref()
                        .and_then(|old| Restored::build(old, &before, list, &cancelled))
                };
                outcome.restored = restored.map(|rows| (current, rows));
            }
            outcome
        })
    }
}

struct Refresh {
    old: Listing,
    version: Version,
    job: Job,
}

struct Change {
    next: Listing,
    version: Version,
    restored: Restored,
    enumerate_ms: f64,
    sort_ms: f64,
}

impl Refresh {
    fn capture(tab: &Tab, signal: &Signal, library: &crate::gui::profile::Library) -> Option<Self> {
        let old = tab.listing.clone()?;
        // 通常の列挙・並べ替え処理を再利用する。ここでは現在の一覧や選択をクリアしない。
        let job = Job {
            tags: Default::default(),
            tags_changed: false,
            id: tab.id,
            ticket: 0,
            reveal: None,
            cancelled: signal.cancelled.clone(),
            path: tab.path().to_owned(),
            previous: None,
            reload: true,
            sort: tab.sort,
            // 監視先で初めてファイルとフォルダーが混在した時も、表示中の並び順を引き継ぐ。
            files_first: old.files_first,
            show_hidden: tab.show_hidden,
            by: if tab.details {
                tab.by
            } else {
                Some(super::By::None)
            },
            folded: tab.folded.clone(),
            filter: tab.filter.clone(),
            scope: tab.scope,
            before_selection: None,
        }
        .with_tags(library);
        Some(Self {
            old,
            version: Version::capture(tab),
            job,
        })
    }
    fn run(self) -> Option<Change> {
        let cancelled = self.job.cancelled.clone();
        let outcome = self.job.run();
        let next = outcome.result.ok()?;
        let restored = Restored::build(&self.old, &self.version, &next, &cancelled)?;
        Some(Change {
            next,
            version: self.version,
            restored,
            enumerate_ms: outcome.enumerate_ms,
            sort_ms: outcome.sort_ms,
        })
    }
}

const RETRY: &str = "自動更新できませんでした。F5で再試行できます";

impl Explorer {
    fn watch_ready(&self) -> bool {
        !self.tab().loading
            && self.tab().listing.is_some()
            && !self.editing
            && self.dragging.is_none()
            && !self.packing.modal()
            && !self.ops.blocks_refresh()
            && !self.panels.blocks_refresh()
            && !self.icons.selecting()
    }

    fn watch_current(&self, signal: &Arc<Signal>) -> bool {
        self.watch.active.as_ref().is_some_and(|a| {
            Arc::ptr_eq(signal, &a.signal) && a.id == self.tab().id && a.path == self.tab().path()
        })
    }

    fn prepare_refresh(&mut self, signal: &Arc<Signal>) -> Option<Refresh> {
        if !self.watch_current(signal) {
            return None;
        }
        if !self.watch_ready() {
            if let Some(active) = &mut self.watch.active {
                active.deferred = true
            }
            return None;
        }
        Refresh::capture(self.tab(), signal, &self.library.borrow())
    }

    fn apply_refresh(
        &mut self,
        signal: &Arc<Signal>,
        change: Option<Change>,
        cx: &mut Context<Self>,
    ) {
        if !self.watch_current(signal) {
            return;
        }
        let Some(change) = change else {
            if self.watch_ready() {
                self.pages[self.active].tab.error = Some(RETRY.into());
                cx.notify();
            }
            return;
        };
        if !self.watch_ready() || !change.version.matches(self.tab()) {
            // 列挙中に選択が変わった、または入力を始めた場合は最新の選択でやり直す。
            signal.notify();
            cx.background_spawn(async move { drop(change) }).detach();
            return;
        }
        let tab = &mut self.pages[self.active].tab;
        tab.generation.advance();
        tab.enumerate_ms = change.enumerate_ms;
        tab.sort_ms = change.sort_ms;
        tab.raw_count = change.next.entries.len();
        change.restored.apply(tab);
        if tab.error.as_deref() == Some(RETRY) {
            tab.error = None
        }
        let previous = tab.listing.replace(change.next);
        cx.background_spawn(async move { drop(previous) }).detach();
        cx.notify();
    }

    pub(crate) fn watch_folder(&mut self, cx: &mut Context<Self>) {
        let tab = self.tab();
        if !tab.loading && tab.listing.is_none() {
            self.watch.pause();
            return;
        }
        if let Some(active) = &self.watch.active
            && active.id == tab.id
            && active.path == tab.path()
        {
            // 編集終了などで画面が更新された時だけ保留を解除し、モーダル表示中の空回りを防ぐ。
            if active.deferred
                && self.watch_ready()
                && let Some(active) = &mut self.watch.active
            {
                active.deferred = false;
                active.signal.notify();
            }
            return;
        }
        if disk_root(tab.path()).is_none() {
            self.watch.pause();
            return;
        }
        let (id, path, cached) = (tab.id, tab.path().to_owned(), tab.listing.is_some());
        let Some(signal) = self.watch.start(id, path, cached) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            while signal.wait().await {
                // 保存時に発生する作成・改名・削除などはまとめる。連続書き込みにも上限を設ける。
                let start = Instant::now();
                loop {
                    cx.background_executor().timer(QUIET).await;
                    if signal.cancelled() {
                        return;
                    }
                    if !signal.take() || start.elapsed() >= MAX_WAIT {
                        break;
                    }
                }
                let Ok(job) = this.update(cx, |app, _| app.prepare_refresh(&signal)) else {
                    return;
                };
                let Some(job) = job else { continue };
                let change = cx
                    .background_executor()
                    .spawn(async move { job.run() })
                    .await;
                if signal.cancelled() {
                    return;
                }
                if this
                    .update(cx, |app, cx| app.apply_refresh(&signal, change, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(rows: &[(&str, u64)], order: &[usize]) -> Listing {
        let entries = rows
            .iter()
            .map(|(name, created)| {
                let mut entry = Entry::new((*name).into(), 0, 0, 0);
                entry.created = *created;
                entry
            })
            .collect();
        Listing {
            entries: Arc::new(entries),
            visible: Arc::new(order.to_vec()),
            ..Listing::default()
        }
    }

    #[test]
    fn paste_selects_only_visible_published_names_in_display_order() -> io::Result<()> {
        use super::super::{Action, By};
        let root = tempfile::tempdir()?;
        let mut tab = Tab::new(1, root.path().to_owned());
        tab.filter = "*.txt".into();
        tab.by = Some(By::Kind);
        for name in ["A.txt", "B (2).txt", "Z.txt", "非表示.png", "B.txt"] {
            std::fs::write(root.path().join(name), b"test")?;
        }
        let names = ["Z.txt", "B (2).txt", "非表示.png", "未完了.txt"]
            .map(OsString::from)
            .into_iter()
            .collect();
        let load = tab
            .transfer_refresh(Some(names), false, &Default::default())
            .unwrap();
        let outcome = load();
        assert!(outcome.scroll_selection);
        assert!(tab.apply(outcome));
        assert_eq!(tab.selection_count(), 2);
        let rows: Vec<_> = (0..tab.len()).filter(|&i| tab.selected(i)).collect();
        assert_eq!(tab.cursor, rows.first().copied());
        assert_eq!(tab.anchor, tab.cursor);
        for i in rows {
            let name = &tab.entry(i).unwrap().name;
            assert!(name == "B (2).txt" || name == "Z.txt");
        }
        let stale = tab
            .transfer_refresh(
                Some(HashSet::from(["A.txt".into()])),
                false,
                &Default::default(),
            )
            .unwrap();
        let newer = tab.request(Action::Refresh).unwrap();
        assert!(!tab.apply(stale()));
        assert!(tab.apply(newer.run()));
        assert_eq!(tab.selection_count(), 0);
        Ok(())
    }

    #[test]
    fn continued_input_preserves_the_newer_selection_after_copy() -> io::Result<()> {
        use super::super::Action;
        let root = tempfile::tempdir()?;
        let mut tab = Tab::new(1, root.path().to_owned());
        std::fs::write(root.path().join("B.txt"), b"before")?;
        let first = tab.request(Action::Refresh).unwrap();
        assert!(tab.apply(first.run()));
        tab.select_all();
        std::fs::write(root.path().join("A.txt"), b"after")?;
        let load = tab
            .transfer_refresh(None, false, &Default::default())
            .unwrap();
        let outcome = load();
        assert!(!outcome.scroll_selection);
        assert!(tab.apply(outcome));
        assert_eq!(tab.selection_count(), 1);
        assert!(tab.selected(1));
        assert_eq!(tab.cursor, Some(1));
        assert_eq!(tab.entry(1).unwrap().name, "B.txt");
        Ok(())
    }

    #[test]
    fn first_folder_added_to_a_descending_list_stays_after_existing_files() -> std::io::Result<()> {
        use super::super::Action;
        let root = tempfile::tempdir()?;
        std::fs::write(root.path().join("既存.txt"), b"test")?;
        let mut tab = Tab::new(1, root.path().to_owned());
        tab.sort.descending = true;
        let job = tab
            .request(Action::Refresh)
            .unwrap()
            .with_folder_order(true);
        assert!(tab.apply(job.run()));
        tab.select(0, false, false);
        std::fs::create_dir(root.path().join("追加"))?;
        let refresh = Refresh::capture(&tab, &Signal::default(), &Default::default()).unwrap();
        let change = refresh.run().unwrap();
        assert_eq!(change.restored.cursor, Some(0));
        assert!(change.next.files_first);
        assert_eq!(change.next.entries[change.next.visible[0]].name, "既存.txt");
        assert_eq!(change.next.entries[change.next.visible[1]].name, "追加");
        Ok(())
    }

    #[test]
    fn disk_paths_only_no_remote_or_virtual_roots() {
        for path in [
            "",
            "temp",
            r"C:relative",
            r"\\host\share",
            r"\\?\UNC\host\share",
            fast_explorer::navigation::BIN,
        ] {
            assert!(disk_root(Path::new(path)).is_none());
        }
        assert_eq!(disk_root(Path::new(r"C:\a\b")), Some(Path::new(r"C:\")));
        assert_eq!(
            disk_root(Path::new(r"\\?\C:\a\b")),
            Some(Path::new(r"\\?\C:\"))
        );
    }

    #[test]
    fn all_does_not_select_new_or_replaced_items() {
        let old = listing(&[("a", 1), ("b", 2), ("c", 3)], &[1, 2, 0]);
        let next = listing(&[("a", 1), ("b", 20), ("c", 3), ("d", 4)], &[2, 0, 3, 1]);
        let mut tab = Tab::new(1, PathBuf::new());
        tab.listing = Some(old.clone());
        tab.select_all();
        tab.select(2, true, false);
        let version = Version::capture(&tab);
        let result = Restored::build(&old, &version, &next, &AtomicBool::new(false)).unwrap();
        tab.listing = Some(next);
        tab.selection = Arc::new(result.selection);
        assert!(tab.selected(0));
        assert_eq!(tab.selection_count(), 1);
        assert_eq!(result.cursor, Some(1));
    }

    #[test]
    fn selecting_a_group_does_not_include_files_added_by_the_next_refresh() {
        let mut tab = super::super::tests::sample();
        let job = tab
            .request(super::super::Action::Group(super::super::By::Kind))
            .unwrap();
        assert!(tab.apply(job.run()));
        tab.select_section(1);
        let version = Version::capture(&tab);
        let old = tab.listing.as_ref().unwrap();
        let next = listing(
            &[("file2", 0), ("file1", 0), ("file10", 0), ("file3", 0)],
            &[1, 0, 3, 2],
        );
        let change = Restored::build(old, &version, &next, &AtomicBool::new(false)).unwrap();
        assert_eq!(change.selection.exceptions, HashSet::from([0, 1, 2]));
        assert!(version.matches(&tab));
        tab.select_section(0);
        assert!(!version.matches(&tab));
    }

    #[test]
    fn remaps_names_and_rejects_selection_or_generation_changes() {
        let old = listing(&[("a", 1), ("写真😀", 2), ("c", 3)], &[1, 2, 0]);
        let next = listing(&[("new", 9), ("c", 3), ("写真😀", 2)], &[0, 1, 2]);
        let mut tab = Tab::new(1, PathBuf::new());
        tab.listing = Some(old.clone());
        tab.select(0, false, false);
        tab.select(1, false, true);
        let version = Version::capture(&tab);
        assert!(version.matches(&tab));
        let result = Restored::build(&old, &version, &next, &AtomicBool::new(false)).unwrap();
        assert_eq!((result.anchor, result.cursor), (Some(2), Some(1)));
        assert_eq!(result.selection.exceptions, HashSet::from([1, 2]));
        tab.select(1, true, false);
        assert!(!version.matches(&tab));
        let version = Version::capture(&tab);
        tab.generation.advance();
        assert!(!version.matches(&tab));
        assert!(Restored::build(&old, &version, &next, &AtomicBool::new(true)).is_none());
    }

    #[test]
    fn changes_coalesce_and_pausing_cancels_the_current_job() {
        let signal = Arc::new(Signal::default());
        for _ in 0..1000 {
            signal.notify();
        }
        assert!(signal.take());
        assert!(!signal.take());
        let mut watch = Watch {
            tx: None,
            active: Some(Active {
                id: 1,
                path: PathBuf::new(),
                signal: signal.clone(),
                deferred: false,
            }),
        };
        watch.pause();
        assert!(signal.cancelled());
        assert!(watch.active.is_none());
    }

    #[test]
    fn local_notification_reports_file_creation_in_an_isolated_folder() -> std::io::Result<()> {
        let folder = tempfile::tempdir()?;
        let Some(root) = disk_root(folder.path()) else {
            return Ok(());
        };
        let root = entries::wide(root.as_os_str());
        if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != 3 {
            return Ok(());
        }
        let notification = Notification::open(folder.path()).expect("一時フォルダーの監視");
        std::fs::write(folder.path().join("通知.txt"), b"test")?;
        // テスト専用の待機。製品コードの待機時間は常に 0。
        assert_eq!(
            unsafe { WaitForSingleObject(notification.0, 3000) },
            WAIT_OBJECT_0
        );
        let signal = Signal::default();
        assert!(notification.poll(&signal));
        assert!(signal.take());
        Ok(())
    }
}
