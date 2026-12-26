//! 表示中のフォルダー直下に変更があった時だけ、バックグラウンドで一覧を再構築する。
use super::*;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Storage::FileSystem::*,
        System::Threading::WaitForSingleObject,
    },
    core::PCWSTR,
};

struct Notification(HANDLE);
impl Drop for Notification {
    fn drop(&mut self) {
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}

impl Notification {
    fn open(path: &Path) -> Option<Self> {
        // 接続待ちを避けるためローカルの固定ディスクのみ。共有先はF5で更新する。
        let root = path.ancestors().last()?;
        let root = entries::wide(root.as_os_str());
        if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != 3 {
            return None;
        }
        let name = entries::wide(path.as_os_str());
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        unsafe { FindFirstChangeNotificationW(PCWSTR(name.as_ptr()), false, filter) }
            .ok()
            .map(Self)
    }
}

type Request = (u64, Option<PathBuf>);

struct Monitor {
    send: mpsc::Sender<Request>,
    dirty: Arc<AtomicU64>,
}

impl Monitor {
    fn start(ctx: egui::Context) -> io::Result<Self> {
        let (send, requests) = mpsc::channel::<Request>();
        let dirty = Arc::new(AtomicU64::new(0));
        let signal = dirty.clone();
        // 通知待ちは列挙や並べ替え用のワーカーを占有しない。移動が連続したら最後の場所だけ開く。
        std::thread::Builder::new()
            .name("folder-watch".into())
            .spawn(move || {
                let mut watch: Option<Notification> = None;
                let mut serial = 0;
                loop {
                    if let Some(handle) = watch.as_ref() {
                        match unsafe { WaitForSingleObject(handle.0, 250) } {
                            WAIT_TIMEOUT => {}
                            WAIT_OBJECT_0 => {
                                let armed = unsafe { FindNextChangeNotification(handle.0) }.is_ok();
                                if signal.swap(serial, Ordering::Release) != serial {
                                    ctx.request_repaint();
                                }
                                if !armed {
                                    watch = None;
                                }
                            }
                            _ => watch = None,
                        }
                    }
                    let request = if watch.is_some() {
                        match requests.try_recv() {
                            Ok(r) => r,
                            Err(mpsc::TryRecvError::Disconnected) => break,
                            Err(mpsc::TryRecvError::Empty) => continue,
                        }
                    } else {
                        let Ok(r) = requests.recv() else { break };
                        r
                    };
                    let (next, path) = requests.try_iter().last().unwrap_or(request);
                    serial = next;
                    watch = path.as_deref().and_then(Notification::open);
                }
            })?;
        Ok(Self { send, dirty })
    }
}

#[derive(Default)]
pub struct Watcher {
    monitor: Option<Monitor>,
    source: Option<(u64, u64)>,
    serial: u64,
    pending: Option<Instant>,
    task: Option<Task>,
}

impl Watcher {
    fn change(&mut self, tab: Option<&Tab>, ctx: &Workers) {
        let next = tab.and_then(|t| t.history.current().map(|_| (t.id, t.folder_key)));
        if self.source == next {
            return;
        }
        self.source = next;
        self.serial = self.serial.wrapping_add(1);
        self.pending = None;
        if let Some(work) = self.task.take() {
            work.cancel();
        }
        if self.monitor.is_none() && next.is_some() {
            self.monitor = Monitor::start(ctx.ctx()).ok();
        }
        if let Some(m) = &self.monitor {
            let path = tab.and_then(|t| t.history.current()).map(Path::to_owned);
            let _ = m.send.send((self.serial, path));
        }
    }
}

struct Snapshot {
    entries: Arc<Vec<Entry>>,
    selection: Arc<Selection>,
    cursor: Option<usize>,
    anchor: Option<usize>,
    order: Arc<ListOrder>,
}
impl Snapshot {
    fn capture(tab: &Tab) -> Self {
        Self {
            entries: tab.entries.clone(),
            selection: tab.selection.clone(),
            cursor: tab.cursor,
            anchor: tab.anchor,
            order: tab.order.clone(),
        }
    }

    fn rebuild(&self, entries: Vec<Entry>, task: &Task) -> Option<Self> {
        if task.is_cancelled() {
            return None;
        }
        let sort = self.order.sort;
        let sorted = Arc::new(entries::sort_indices(&entries, sort));
        let mut order = ListOrder::build(
            &entries,
            sorted,
            sort,
            self.order.filter.clone(),
            self.order.files_first,
            || task.is_cancelled(),
        );
        // 自動更新でもグループと折りたたみを維持し、見えている行だけを再選択する。
        order.group(&entries, self.order.grouping.clone(), None, || {
            task.is_cancelled()
        });
        if task.is_cancelled() {
            return None;
        }
        // 行番号は追加・削除・並べ替えで変わる。以前選んでいた名前だけを照合する。
        // Ctrl+Aの後に新しく作られたファイルまで操作対象に含めない。
        let old_name = |i: usize| self.entries[i].name.as_os_str();
        let names: HashSet<_> = self
            .order
            .visible
            .iter()
            .copied()
            .filter(|&i| self.selection.contains(i))
            .map(old_name)
            .collect();
        let mut selection = Selection::default();
        let mut cursor = None;
        let mut anchor = None;
        for &i in order.visible.iter() {
            if task.is_cancelled() {
                return None;
            }
            let entry = &entries[i];
            let name = entry.name.as_os_str();
            if names.contains(name) {
                selection.toggle(i, entry);
            }
            if self.cursor.map(old_name) == Some(name) {
                cursor = Some(i);
            }
            if self.anchor.map(old_name) == Some(name) {
                anchor = Some(i);
            }
        }
        Some(Self {
            entries: Arc::new(entries),
            order: Arc::new(order),
            selection: Arc::new(selection),
            cursor,
            anchor,
        })
    }
}

pub struct Change {
    request: Generation,
    rev: u64,
    old_selection: Arc<Selection>,
    snapshot: Snapshot,
}

impl Explorer {
    fn can_replace(&self, ctx: &Workers) -> bool {
        let tab = &self.tabs[self.active];
        !self.busy
            && !tab.loading
            && !tab.deferred
            && !tab.filtering()
            && tab.sort_task.is_none()
            && self.edit.is_none()
            && !self.modal_open()
            && !ctx.ctx().input(|i| i.pointer.any_down())
    }

    // 待機中に変わったファイルも、復帰時に選択を保ったまま更新する。
    pub fn resume_folder(&mut self, ctx: &Workers) {
        self.watch_folder(true, ctx);
        if self.watcher.source.is_some() {
            self.watcher.pending = Some(Instant::now());
        }
    }

    pub fn watch_folder(&mut self, visible: bool, ctx: &Workers) {
        let tab = &self.tabs[self.active];
        self.watcher.change(visible.then_some(tab), ctx);
        let Some(m) = self.watcher.monitor.as_ref() else {
            return;
        };
        let serial = self.watcher.serial;
        if m.dirty.swap(0, Ordering::Acquire) == serial {
            self.watcher
                .pending
                .get_or_insert_with(|| Instant::now() + Duration::from_millis(250));
        }
        let Some(due) = self.watcher.pending else {
            return;
        };
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            ctx.ctx().request_repaint_after(wait);
            return;
        }
        if self.watcher.task.is_some() || !self.can_replace(ctx) {
            return;
        }
        self.watcher.pending = None;
        let Some(path) = tab.history.current().map(Path::to_owned) else {
            return;
        };
        let old = Snapshot::capture(tab);
        let request = tab.request;
        let rev = tab.order_revision;
        self.watcher.task = Some(ctx.submit(
            move |task| {
                let result = entries::enumerate(&path, ENUMERATION, || task.is_cancelled())
                    .ok()
                    .and_then(|list| old.rebuild(list, &task))
                    .map(|snapshot| {
                        Arc::new(Change {
                            request,
                            rev,
                            old_selection: old.selection,
                            snapshot,
                        })
                    });
                Message::FolderChanged(serial, result)
            },
            Message::FolderChanged(serial, None),
        ));
    }

    pub(super) fn folder_changed(&mut self, serial: u64, next: Option<Arc<Change>>, ctx: &Workers) {
        if serial != self.watcher.serial {
            return;
        }
        self.watcher.task = None;
        let Some(next) = next else {
            self.note = "自動更新できませんでした。F5で再試行できます".into();
            return;
        };
        let tab = &self.tabs[self.active];
        if self.watcher.source != Some((tab.id, tab.folder_key)) {
            return;
        }
        // 処理中にユーザーが選択などを変えた場合は、最新の状態でやり直す。
        if !self.can_replace(ctx)
            || tab.order_revision != next.rev
            || tab.request != next.request
            || !Arc::ptr_eq(&tab.selection, &next.old_selection)
        {
            self.watcher.pending = Some(Instant::now() + Duration::from_millis(250));
            return;
        }
        let snapshot = &next.snapshot;
        let tab = self.current();
        tab.request.advance();
        tab.entries = snapshot.entries.clone();
        tab.set_order(&snapshot.order);
        tab.selection = snapshot.selection.clone();
        tab.cursor = snapshot.cursor;
        tab.anchor = snapshot.anchor;
        tab.last_click = None;
        tab.last_blank_click = None;
        tab.error = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_changes_keep_groups_and_descending_files_first() {
        let dir = windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY.0;
        let entries = || {
            vec![
                Entry::new("A".into(), dir, 0, 0),
                Entry::new("a.txt".into(), 0, 0, 0),
            ]
        };
        let mut tab = Tab::new(3);
        tab.entries = Arc::new(entries());
        let mut order = ListOrder::build(
            &tab.entries,
            Arc::new(vec![0, 1]),
            Sort {
                descending: true,
                ..Default::default()
            },
            String::new(),
            true,
            || false,
        );
        order.group(
            &tab.entries,
            sections::Settings {
                by: sections::By::Name,
                ..Default::default()
            },
            None,
            || false,
        );
        tab.order = Arc::new(order);
        let next = Snapshot::capture(&tab)
            .rebuild(entries(), &Task::default())
            .unwrap();
        assert_eq!(next.order.sections.len(), 1);
        assert_eq!(*next.order.visible, [1, 0]);
        assert_eq!(next.order.grouping, tab.order.grouping);
    }
    #[test]
    fn selection_follows_unchanged_names_and_never_includes_new_entries() {
        let mut tab = Tab::new(4);
        let file = |name: &str, n| Entry::new(name.into(), 0, n, 0);
        tab.entries = Arc::new(vec![file("資料", 5), file("old", 6)]);
        tab.order = Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![0, 1]),
            Sort::default(),
            String::new(),
            || false,
        ));
        tab.select_all();
        tab.cursor = Some(0);
        tab.anchor = Some(1);
        let old = Snapshot::capture(&tab);
        let next = old
            .rebuild(vec![file("new", 3), file("資料", 20)], &Task::default())
            .unwrap();
        assert_eq!(next.cursor, Some(1));
        assert_eq!(next.anchor, None);
        assert!(next.selection.contains(1));
        assert!(!next.selection.contains(0));
        assert_eq!(next.selection.file_bytes(), Some(20));
    }
}
