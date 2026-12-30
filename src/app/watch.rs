//! 監視対象のフォルダー直下に変更があった時だけ、バックグラウンドで一覧を再構築する。
mod drop_sources;
mod handles;
use handles::Tracked;
pub(crate) use handles::during_rename;

use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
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
// 変更通知のハンドルは作成スレッドに紐付かない。列挙ワーカーから監視スレッドへ
// 所有権を移し、複製や並列アクセスはせず、最後の所有者が必ず閉じる。
unsafe impl Send for Notification {}

impl Drop for Notification {
    fn drop(&mut self) {
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}

impl Notification {
    fn open(path: &Path) -> Option<Self> {
        // 接続待ちを避けるためローカルの固定ディスクのみ。共有先はF5で更新する。
        // UNCはドライブ種別の問い合わせでも接続待ちになるため、この時点で除く。
        let std::path::Component::Prefix(prefix) = path.components().next()? else {
            return None;
        };
        if !matches!(
            prefix.kind(),
            std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
        ) {
            return None;
        }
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

// 読み込み結果は Arc で届く。採用された結果だけがハンドルを取り出せる。
// キャンセルや失敗、古い世代の結果はそのまま破棄され、元の監視に影響しない。
#[derive(Default)]
pub(super) struct Pending(std::sync::Mutex<Option<Arc<Tracked>>>);

impl Pending {
    pub(super) fn start(path: &Path) -> Self {
        Self(std::sync::Mutex::new(Tracked::open(path)))
    }
}

// 通知待ちのスレッドはペインに1本。タブが消えるとWeakが無効になり、
// 次の確認時にそのタブのハンドルも解放される。
struct Request {
    path: PathBuf,
    flag: std::sync::Weak<AtomicBool>,
    resume: bool,
    pending: Option<Arc<Tracked>>,
}
struct Monitor(mpsc::Sender<Request>);

impl Monitor {
    fn start(ctx: egui::Context) -> io::Result<Self> {
        let (send, receive) = mpsc::channel::<Request>();
        std::thread::Builder::new()
            .name("folder-watch".into())
            .spawn(move || {
                let mut open = Vec::<(Arc<Tracked>, std::sync::Weak<AtomicBool>)>::new();
                loop {
                    let next = if open.is_empty() {
                        receive.recv().ok()
                    } else {
                        match receive.recv_timeout(Duration::from_millis(150)) {
                            Ok(item) => Some(item),
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                open.retain(|(slot, weak)| {
                                    let Some(flag) = weak.upgrade() else {
                                        return false;
                                    };
                                    let guard =
                                        slot.handle.lock().unwrap_or_else(|e| e.into_inner());
                                    if slot.resume.swap(false, Ordering::Acquire) {
                                        flag.store(true, Ordering::Release);
                                        ctx.request_repaint();
                                    }
                                    let Some(handle) = guard.as_ref() else {
                                        return true;
                                    };
                                    match unsafe { WaitForSingleObject(handle.0, 0) } {
                                        WAIT_TIMEOUT => true,
                                        WAIT_OBJECT_0 => {
                                            let armed =
                                                unsafe { FindNextChangeNotification(handle.0) }
                                                    .is_ok();
                                            if !flag.swap(true, Ordering::Release) {
                                                ctx.request_repaint();
                                            }
                                            armed
                                        }
                                        _ => false,
                                    }
                                });
                                continue;
                            }
                        }
                    };
                    let Some(Request {
                        path,
                        flag: weak,
                        resume,
                        pending,
                    }) = next
                    else {
                        break;
                    };
                    if weak.strong_count() == 0 {
                        continue;
                    }
                    // 開き直すと列挙中に届いた変更が消える。同じハンドルを引き継ぐ。
                    if let Some(handle) = pending.or_else(|| Tracked::open(&path)) {
                        if resume && let Some(flag) = weak.upgrade() {
                            flag.store(true, Ordering::Release);
                            ctx.request_repaint();
                        }
                        open.push((handle, weak));
                    }
                }
            })?;
        Ok(Self(send))
    }
}

#[derive(Default)]
pub(super) struct Subscription {
    pending: Option<Arc<Tracked>>,
    dirty: Option<Arc<AtomicBool>>,
    due: Option<Instant>,
    paused: bool,
}

impl Subscription {
    pub(super) fn active(&self) -> bool {
        self.dirty.is_some() || self.pending.is_some()
    }

    pub(super) fn adopt(&mut self, pending: &Pending) {
        if !self.active() {
            self.pending = pending.0.lock().unwrap_or_else(|e| e.into_inner()).take();
        }
    }

    // これから再列挙するので、操作中にまとめて届いた通知はここまでで処理済みとする。
    pub(super) fn acknowledge(&mut self) {
        self.due = None;
        if let Some(dirty) = &self.dirty {
            dirty.store(false, Ordering::Release);
        }
    }

    pub(super) fn pause(&mut self) {
        self.pending = None;
        self.dirty = None;
        self.due = None;
        self.paused = true;
    }
}

#[derive(Default)]
pub struct Watcher {
    monitor: Option<Monitor>,
    serial: u64,
    // 連続した大量更新でワーカーを占有しないよう、再列挙はペインごとに1件まで。
    task: Option<(u64, u64, Task)>,
}

impl Watcher {
    fn register(&mut self, tab: &mut Tab, enabled: bool, ctx: &Workers) {
        if !enabled {
            tab.watch.pause();
            return;
        }
        if tab.watch.dirty.is_some() || tab.deferred || tab.loading {
            return;
        }
        let Some(path) = tab.history.current() else {
            return;
        };
        if self.monitor.is_none() {
            self.monitor = Monitor::start(ctx.ctx()).ok();
        }
        if let Some(monitor) = &self.monitor {
            let flag = Arc::new(AtomicBool::new(false));
            let request = Request {
                path: path.to_owned(),
                flag: Arc::downgrade(&flag),
                resume: tab.watch.paused,
                pending: tab.watch.pending.take(),
            };
            if monitor.0.send(request).is_ok() {
                tab.watch.dirty = Some(flag);
                tab.watch.paused = false;
            }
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

    fn rebuild(&self, entries: Vec<Entry>, path: &Path, task: &Task) -> Option<Self> {
        if task.is_cancelled() {
            return None;
        }
        let sort = self.order.sort;
        let sorted = Arc::new(self.order.tag_source.sort(&entries, sort, path, task));
        let mut order = ListOrder::build(
            &entries,
            sorted,
            sort,
            self.order.filter.clone(),
            self.order.files_first,
            || task.is_cancelled(),
        );
        order.tag_source = self.order.tag_source.clone();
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
    fn can_replace(&self, tab: &Tab, ctx: &Workers) -> bool {
        !self.busy
            && !tab.loading
            && !tab.deferred
            && !tab.filtering()
            && tab.sort_task.is_none()
            && self.edit.is_none()
            && !self.modal_open()
            && !ctx.ctx().input(|i| i.pointer.any_down())
    }

    // 0はウィンドウやペインが非表示のとき。表示中は左右の合計タブ数で判断する。
    pub fn watch_folder(&mut self, count: usize, ctx: &Workers) {
        let background = self.preferences.refresh.keep_updated(count);
        let now = Instant::now();
        let mut candidate = None;
        let mut live = false;
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            let active = index == self.active;
            self.watcher
                .register(tab, count != 0 && (active || background), ctx);
            let Some(flag) = &tab.watch.dirty else {
                continue;
            };
            live |= matches!(&self.watcher.task, Some((id, key, _)) if (*id,*key) == (tab.id, tab.folder_key));
            if flag.swap(false, Ordering::Acquire) {
                tab.watch
                    .due
                    .get_or_insert(now + Duration::from_millis(150));
            }
            if let Some(due) = tab.watch.due {
                if due > now {
                    ctx.ctx().request_repaint_after(due - now);
                } else if (active || candidate.is_none()) && !tab.loading && tab.sort_task.is_none()
                {
                    candidate = Some(index);
                }
            }
        }
        if live {
            return;
        }
        if let Some((_, _, task)) = self.watcher.task.take() {
            task.cancel();
        }
        let Some(index) = candidate else { return };
        if !self.can_replace(&self.tabs[index], ctx) {
            ctx.ctx().request_repaint_after(Duration::from_millis(250));
            return;
        }
        let tab = &mut self.tabs[index];
        let Some(path) = tab.history.current().map(Path::to_owned) else {
            return;
        };
        tab.watch.due = None;
        let old = Snapshot::capture(tab);
        let request = tab.request;
        let rev = tab.order_revision;
        self.watcher.serial = self.watcher.serial.wrapping_add(1);
        let serial = self.watcher.serial;
        let task = ctx.submit(
            move |task| {
                let result = entries::enumerate(&path, ENUMERATION, || task.is_cancelled())
                    .ok()
                    .and_then(|list| old.rebuild(list, &path, &task))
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
        );
        self.watcher.task = Some((tab.id, tab.folder_key, task));
    }

    pub(super) fn folder_changed(&mut self, serial: u64, next: Option<Arc<Change>>, ctx: &Workers) {
        if serial != self.watcher.serial {
            return;
        }
        let Some((id, key, _)) = self.watcher.task.take() else {
            return;
        };
        let Some(index) = self
            .tabs
            .iter()
            .position(|t| (t.id, t.folder_key) == (id, key))
        else {
            return;
        };
        let tab = &self.tabs[index];
        if tab.watch.dirty.is_none() {
            return;
        }
        let Some(next) = next else {
            self.tabs[index].error =
                Some(crate::language::tr("自動更新できませんでした。F5で再試行できます").into());
            return;
        };
        // 処理中にユーザーが選択などを変えた場合は、最新の状態でやり直す。
        if !self.can_replace(tab, ctx)
            || tab.order_revision != next.rev
            || tab.request != next.request
            || !Arc::ptr_eq(&tab.selection, &next.old_selection)
        {
            self.tabs[index].watch.due = Some(Instant::now() + Duration::from_millis(250));
            return;
        }
        let snapshot = &next.snapshot;
        let tab = &mut self.tabs[index];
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
    fn inline_rename_defers_watcher_during_ime_and_rejects_pre_rename_results() -> io::Result<()> {
        use egui::{Event, ImeEvent};
        use std::fs;

        // 完了メッセージの受信と UI への反映を分け、処理の速さによらず前後関係を作る。
        let receive = |app: &mut Explorer, workers: &Workers, wanted: fn(&Message) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                assert!(Instant::now() < deadline, "{}", app.note);
                if let Some(message) = workers.next() {
                    if wanted(&message) {
                        break message;
                    }
                    app.update(message, workers);
                } else {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        };
        let notify = |app: &mut Explorer, workers: &Workers| {
            let flag = app.tabs[0].watch.dirty.as_ref().unwrap();
            let deadline = Instant::now() + Duration::from_secs(10);
            while !flag.load(Ordering::Acquire) {
                assert!(Instant::now() < deadline, "監視通知が届きません");
                std::thread::sleep(Duration::from_millis(5));
            }
            app.watch_folder(1, workers);
            // 通知自体は Windows のものを使い、重複をまとめる時間だけ短縮する。
            app.tabs[0].watch.due = Some(Instant::now());
            app.watch_folder(1, workers);
        };
        for directory in [false, true] {
            for delayed in [false, true] {
                let root = tempfile::tempdir()?;
                let old = root.path().join(if directory { "元" } else { "元.txt" });
                let name = if directory {
                    "改名📁"
                } else {
                    "改名📁.txt"
                };
                let new = root.path().join(name);
                let child_watch = if directory {
                    fs::create_dir(&old)?;
                    // 別ペインが列挙を終え、監視スレッドへ渡す前のハンドル。
                    Some(Tracked::open(&old).unwrap())
                } else {
                    fs::write(&old, b"original")?;
                    None
                };
                let ctx = egui::Context::default();
                view::install_fonts(&ctx);
                let workers = Workers::new(ctx.clone());
                let mut app = Explorer::create(None);
                app.tabs[0].load(Destination::Visit(root.path().to_owned()), &workers);
                let loaded = receive(&mut app, &workers, |m| matches!(m, Message::Loaded(..)));
                app.update(loaded, &workers);
                app.current().select(0, false, false);
                app.watch_folder(1, &workers);
                fs::write(root.path().join("編集前"), b"")?;
                notify(&mut app, &workers);
                let stale = receive(&mut app, &workers, |m| {
                    matches!(m, Message::FolderChanged(..))
                });
                assert!(matches!(stale, Message::FolderChanged(_, Some(_))));
                let mut stale = Some(stale);
                let rows = app.tabs[0].entries.clone();

                // 確定キーと変換結果が別フレームで到着する間に、外部から変更を加える。
                let mut screen = view::Screen::default();
                let mut draw = |app: &mut Explorer, events| {
                    let mut input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1160., 760.),
                        )),
                        events,
                        ..Default::default()
                    };
                    screen.edit_input(&mut input);
                    let mut messages = Vec::new();
                    ctx.run_ui(input, |ui| messages = screen.draw(ui, app))
                        .textures_delta
                        .clear();
                    for message in messages {
                        if matches!(
                            message,
                            Message::EditText(_) | Message::Submit | Message::Cancel
                        ) {
                            app.update(message, &workers);
                        }
                    }
                };
                let press = |key| Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                };
                app.update(Message::Keyboard(Key::Rename), &workers);
                draw(&mut app, vec![]);
                draw(
                    &mut app,
                    vec![Event::Ime(ImeEvent::Preedit {
                        text: "かいめい".into(),
                        active_range_chars: None,
                    })],
                );
                fs::write(root.path().join("変換中"), b"")?;
                if !delayed {
                    app.update(stale.take().unwrap(), &workers);
                }
                notify(&mut app, &workers);
                assert_eq!(app.watcher.task.is_some(), delayed);
                draw(&mut app, vec![press(egui::Key::Enter)]);
                assert!(app.edit.is_some() && !app.busy);
                assert_eq!(app.current().single_path().as_ref(), Some(&old));
                draw(
                    &mut app,
                    vec![Event::Ime(ImeEvent::Commit("改名📁".into()))],
                );
                assert_eq!(app.edit.as_ref().unwrap().text, name);
                assert!(Arc::ptr_eq(&rows, &app.tabs[0].entries));

                // 2 回目の変換だけを Esc で取り消す。確定済みの文字列と拡張子を残す。
                draw(
                    &mut app,
                    vec![Event::Ime(ImeEvent::Preedit {
                        text: "ついか".into(),
                        active_range_chars: Some(0..3),
                    })],
                );
                draw(&mut app, vec![press(egui::Key::Escape)]);
                assert!(app.edit.is_some() && !app.busy);
                draw(&mut app, vec![Event::Ime(ImeEvent::Commit(String::new()))]);
                assert_eq!(app.edit.as_ref().unwrap().text, name);
                draw(&mut app, vec![press(egui::Key::Enter)]);
                assert!(app.edit.is_none() && app.busy);
                app.watch_folder(1, &workers);
                assert_eq!(app.watcher.task.is_some(), delayed);
                let done = receive(&mut app, &workers, |m| {
                    matches!(m, Message::OperationDone(..) | Message::RenameRejected(..))
                });
                app.update(done, &workers);
                assert!(app.tabs[0].loading, "{}", app.note);
                if let Some(child) = child_watch {
                    assert!(child.handle.lock().unwrap().is_none());
                    assert!(new.is_dir());
                } else {
                    assert_eq!(fs::read(&new)?, b"original");
                }
                let loaded = receive(&mut app, &workers, |m| matches!(m, Message::Loaded(..)));
                fs::write(root.path().join("再読込完了直後"), b"")?;
                app.update(loaded, &workers);
                assert_eq!(app.current().single_path().as_ref(), Some(&new));
                assert_eq!(app.tabs[0].entries.len(), 3);
                if let Some(stale) = stale {
                    app.update(stale, &workers);
                    assert_eq!(app.current().single_path().as_ref(), Some(&new));
                }
                notify(&mut app, &workers);
                let fresh = receive(&mut app, &workers, |m| {
                    matches!(m, Message::FolderChanged(..))
                });
                app.update(fresh, &workers);
                assert_eq!(app.tabs[0].entries.len(), 4);
                assert_eq!(app.current().single_path(), Some(new));
                assert!(!old.exists());
            }
        }
        Ok(())
    }

    // 列挙完了メッセージをあえて止め、列挙と UI への反映の間に変更する。
    // タイミングに依存する大量ファイルや、実際のユーザーフォルダーは不要。
    #[test]
    fn changes_between_enumeration_and_publication_reach_the_new_tab() {
        let root = tempfile::tempdir().unwrap();
        let mut app = Explorer::create(None);
        let workers = Workers::new(egui::Context::default());
        app.tabs[0].load(Destination::Visit(root.path().to_owned()), &workers);
        let limit = Instant::now() + Duration::from_secs(10);
        let message = loop {
            assert!(Instant::now() < limit, "列挙の完了待ち");
            if let Some(msg @ Message::Loaded(..)) = workers.next() {
                break msg;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        std::fs::write(root.path().join("列挙直後.txt"), b"test").unwrap();
        app.update(message, &workers);
        assert!(app.tabs[0].entries.is_empty());
        assert!(app.tabs[0].watch.pending.is_some());
        while app.tabs[0].entries.is_empty() {
            assert!(Instant::now() < limit, "列挙直後の通知が届きません");
            app.watch_folder(1, &workers);
            while let Some(msg) = workers.next() {
                app.update(msg, &workers);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(app.tabs[0].entries[0].name, "列挙直後.txt");
        assert!(app.tabs[0].watch.pending.is_none());
    }

    #[test]
    fn stale_loading_or_failed_navigation_keeps_the_previous_subscription() {
        let root = tempfile::tempdir().unwrap();
        let mut tab = Tab::new(2);
        tab.history.visit(root.path().to_owned());
        let flag = Arc::new(AtomicBool::new(false));
        tab.watch.dirty = Some(flag.clone());
        tab.pending = Some(Destination::Visit(root.path().join("missing")));
        let ticket = tab.request.advance();
        let stale = Loaded {
            watch: Pending::start(root.path()),
            ..Default::default()
        };
        tab.receive(ticket.wrapping_sub(1), &Ok(stale));
        tab.receive(ticket, &Err(io::ErrorKind::NotFound.into()));
        assert!(Arc::ptr_eq(&flag, tab.watch.dirty.as_ref().unwrap()));
        assert_eq!(tab.history.current(), Some(root.path()));
        assert!(tab.error.is_some());
    }
    #[test]
    fn hidden_tab_gets_notifications_then_catches_up_after_pause() {
        let root = tempfile::tempdir().unwrap();
        let mut app = Explorer::create(None);
        let workers = Workers::new(egui::Context::default());
        app.tabs[0].history.visit(PathBuf::new());
        let mut other = Tab::new(1);
        other.history.visit(root.path().to_owned());
        other.folder_key = columns::folder_key(root.path());
        app.tabs.push(other);

        // タブ数が閾値を下回ると、非表示のまま監視を再開する。
        app.watch_folder(5, &workers);
        assert!(app.tabs[1].watch.dirty.is_none());
        std::fs::write(root.path().join("再開.txt"), b"").unwrap();
        let wait = |app: &mut Explorer, count, expected| {
            let end = Instant::now() + Duration::from_secs(8);
            while app.tabs[1].entries.len() != expected {
                assert!(Instant::now() < end, "監視結果を受信できません");
                app.watch_folder(count, &workers);
                while let Some(message) = workers.next() {
                    app.update(message, &workers);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        wait(&mut app, 2, 1);
        std::fs::write(root.path().join("通知.txt"), b"").unwrap();
        wait(&mut app, 2, 2);
        assert!(app.tabs[0].entries.is_empty());
        app.tabs[1].select_all();
        app.watch_folder(5, &workers);
        std::fs::write(root.path().join("休止中.txt"), b"").unwrap();
        app.watch_folder(5, &workers);
        assert_eq!(app.tabs[1].entries.len(), 2);
        app.switch(1);
        wait(&mut app, 5, 3);
        assert_eq!(app.tabs[1].selection.count(3), 2);
        app.watch_folder(0, &workers);
        assert!(app.tabs[1].watch.dirty.is_none());
    }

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
            .rebuild(entries(), Path::new(""), &Task::default())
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
            .rebuild(
                vec![file("new", 3), file("資料", 20)],
                Path::new(""),
                &Task::default(),
            )
            .unwrap();
        assert_eq!(next.cursor, Some(1));
        assert_eq!(next.anchor, None);
        assert!(next.selection.contains(1));
        assert!(!next.selection.contains(0));
        assert_eq!(next.selection.file_bytes(), Some(20));
    }
}
