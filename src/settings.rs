//! 列設定やお気に入りのファイル操作は共通のバックグラウンドスレッドで行う。
use crate::{
    columns::{Change, Settings, shared::Retry as WidthRetry},
    interop::initial_favorites::Pending,
    library::{Edit, Library},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

/// ロックは戻り値のファイルが破棄されるまで有効。読み直しから置換までを保護する。
pub fn lock(path: &Path) -> io::Result<fs::File> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // 複数起動時は更新の直前に読み直し、今回触った項目だけを反映する。
    let lock = fs::File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    // 他のプロセスがロックを保持していても、終了時の保存待ちを長引かせない。
    let mut retries = 0;
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(fs::TryLockError::WouldBlock) if retries < 20 => {
                retries += 1;
                thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(error) => return Err(io::Error::other(error)),
        }
    }
    Ok(lock)
}

pub enum Save {
    SidebarWidth(u16),
    Language(crate::language::Language, mpsc::Sender<io::Result<()>>),
    InheritSession(crate::interop::tabs::Baseline),
    Restart {
        preferences: Option<(crate::preferences::Preferences, crate::background::Design)>,
        session: crate::session::Session,
        primary: bool,
        done: mpsc::Sender<io::Result<()>>,
    },
    Preferences(crate::preferences::Preferences, crate::background::Design),
    Columns(crate::columns::Layout, Change),
    Width(PathBuf, Change, i64),
    VisitWidths(PathBuf, i64),
    Library(Edit),
    InitialPlaces(
        std::sync::Arc<(
            Vec<fast_explorer::shell::Place>,
            Vec<fast_explorer::shell::Place>,
        )>,
    ),
    Tags(std::sync::Arc<crate::tags::Tags>, crate::tags::Edit),
    RefreshTags,
    Session(crate::session::Session),
    FinishSession(crate::session::Session, mpsc::Sender<io::Result<()>>),
    RepairSession(mpsc::Sender<io::Result<PathBuf>>),
    Backup(mpsc::Sender<io::Result<Option<crate::interop::file::Backup>>>),
    ExportSession(crate::session::Session, mpsc::Sender<io::Result<PathBuf>>),
}

impl Save {
    // 終了時の保存と応答待ちの依頼は、タグの通常待機中でも先に進める。
    fn interrupts_tag_wait(&self) -> bool {
        matches!(
            self,
            Self::Session(..)
                | Self::FinishSession(..)
                | Self::RepairSession(..)
                | Self::Backup(..)
                | Self::ExportSession(..)
                | Self::Language(..)
                | Self::Restart { .. }
        )
    }
}

pub enum ResultMessage {
    RestoreWarning(String),
    Preferences(io::Result<(crate::preferences::Preferences, crate::background::Design)>),
    Columns(io::Result<Settings>),
    Widths(Vec<(u64, crate::columns::Widths)>),
    Library(io::Result<Library>),
    Tags(io::Result<crate::tags::Tags>),
    TagMove(io::Result<crate::tags::Tags>),
    Session {
        result: io::Result<Option<crate::session::Session>>,
        left: Option<Box<crate::app::Prefetch>>,
        right: Option<Box<crate::app::Prefetch>>,
        writable: bool,
        repairable: bool,
    },
}

pub struct Locations {
    pub local: PathBuf,
    pub shared: PathBuf,
}

// 変更の書き込みは1本のスレッドで順番に実行する。終了時も最後の保存を待つ。
pub struct Store {
    pub locations: Locations,
    sender: Option<mpsc::Sender<Save>>,
    results: mpsc::Receiver<ResultMessage>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Store {
    pub fn start(inbox: crate::worker::Workers, restore: bool) -> io::Result<Self> {
        let dir = std::env::var_os("FAST_EXPLORER_SETTINGS_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("FastExplorer.Rust"))
            })
            .filter(|p| p.is_absolute())
            .ok_or_else(|| io::Error::other("設定フォルダーが見つかりません"))?;
        Self::start_in(inbox, restore, dir, crate::interop::directory()?)
    }

    pub(crate) fn start_in(
        inbox: crate::worker::Workers,
        restore: bool,
        dir: PathBuf,
        shared_dir: PathBuf,
    ) -> io::Result<Self> {
        let ctx = inbox.wake.clone();
        // 診断画面にも実際に採用した保存先を渡す。再探索や環境変数の再評価はしない。
        let locations = Locations {
            local: dir.clone(),
            shared: shared_dir.clone(),
        };
        let path = dir.join("columns-v1.txt");
        let preferences = dir.join("preferences-v1.txt");
        let library = dir.join("library-v1.txt");
        let tags = dir.join("tags-v1.txt");
        let session = dir.join("session-v1.txt");
        let (sender, edits) = mpsc::channel();
        let (tx, results) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("settings".into())
            .spawn(move || {
                let mut shared = crate::interop::Shared::open(shared_dir);
                let mut seed_favorites = shared.new_profile(&dir);
                let mut columns = Settings::read(&path).unwrap_or_else(|e| {
                    shared.warnings.push(format!("columns-v1.txt（{e}）"));
                    Settings::default()
                });
                columns.apply_shared(&shared.data);
                columns.begin_width_import();
                let _ = tx.send(ResultMessage::Columns(Ok(columns)));
                let prefs = shared.preferences(&preferences);
                if let Err(e) = &prefs {
                    shared.warnings.push(e.to_string());
                }
                let explorer_order = prefs.as_ref().is_ok_and(|(p, _)| p.explorer_order);
                let _ = tx.send(ResultMessage::Preferences(prefs));
                if restore {
                    let saved = shared.restore(&session);
                    let state = saved.as_ref().ok().and_then(Option::as_ref);
                    // 右側の選択タブも、実際に分割表示を復元する場合だけ並行して読む。
                    // 設定スレッドは完了を待たず、左右で独立した受信箱を画面へ渡す。
                    let left = state.and_then(|s| {
                        crate::app::Prefetch::start(s, inbox.for_pane(), explorer_order)
                    });
                    let right = state
                        .and_then(|s| s.split.as_ref())
                        .filter(|split| split.visible)
                        .and_then(|split| {
                            crate::app::Prefetch::start(&split.right, inbox, explorer_order)
                        });
                    let writable = saved.is_ok() && shared.session_warning.is_none();
                    if let Some(reason) = &shared.session_warning {
                        shared
                            .warnings
                            .push(format!("{reason}。セッションの上書きを停止しました"));
                    } else if let Err(e) = &saved
                        && !shared.warnings.contains(&e.to_string())
                    {
                        shared.warnings.push(format!("セッション（{e}）"));
                    }
                    let repairable = saved.is_ok() && shared.can_repair_session();
                    let _ = tx.send(ResultMessage::Session {
                        result: saved,
                        left,
                        right,
                        writable,
                        repairable,
                    });
                }
                ctx.request_repaint();
                let local = Library::read(&library).unwrap_or_else(|e| {
                    shared.warnings.push(format!("library-v1.txt（{e}）"));
                    Library::default()
                });
                let list = shared.library(local);
                if let Err(e) = &list {
                    shared.warnings.push(e.to_string());
                }
                let _ = tx.send(ResultMessage::Library(list));
                if !shared.warnings.is_empty() {
                    let _ = tx.send(ResultMessage::RestoreWarning(shared.warnings.join("\n")));
                    ctx.request_repaint();
                }
                let report_width = |e: io::Error| {
                    let _ = tx.send(ResultMessage::Columns(Err(io::Error::new(
                        e.kind(),
                        format!("folder_column_widths.db ({e})"),
                    ))));
                    ctx.request_repaint();
                };
                // 共通幅は既に画面に渡した。別窓が占有中でも、ほかの設定を
                // 読み書きしながら待つ。失敗が確定したときだけ警告と空の結果を返す。
                let mut delays = [100, 400, 1000, 2000].into_iter();
                let mut read_widths = |root: &Path| {
                    let rows = match crate::columns::shared::widths(root) {
                        Ok(rows) => rows,
                        Err(error) => {
                            if crate::columns::shared::busy(&error)
                                && let Some(ms) = delays.next()
                            {
                                return Some(
                                    std::time::Instant::now()
                                        + std::time::Duration::from_millis(ms),
                                );
                            }
                            report_width(error);
                            Vec::new()
                        }
                    };
                    let _ = tx.send(ResultMessage::Widths(rows));
                    ctx.request_repaint();
                    None
                };
                let mut read_at = read_widths(&shared.root);
                let mut tag_db = crate::tags::sqlite::Database::default();
                let mut tag_stamp = Some(shared.stamp());
                let _ = tx.send(ResultMessage::Tags(tag_db.startup(
                    &shared.root,
                    &tags,
                    seed_favorites,
                )));
                ctx.request_repaint();
                let mut initial: Option<Pending> = None;
                let mut queued = std::collections::VecDeque::new();
                let mut retry: Option<WidthRetry> = None;
                loop {
                    if read_at.is_some_and(|at| std::time::Instant::now() >= at) {
                        read_at = read_widths(&shared.root);
                    }
                    let next = read_at
                        .map(|at| at.saturating_duration_since(std::time::Instant::now()))
                        .into_iter()
                        .chain(retry.as_ref().map(WidthRetry::remaining))
                        .min();
                    let mut timed_out = false;
                    let edit = queued.pop_front().or_else(|| match &mut initial {
                        Some(pending) => pending.next_edit(&edits),
                        None => match next {
                            Some(wait) => match edits.recv_timeout(wait) {
                                Ok(edit) => Some(edit),
                                Err(e) => {
                                    timed_out = e == mpsc::RecvTimeoutError::Timeout;
                                    None
                                }
                            },
                            None => edits.recv().ok(),
                        },
                    });
                    if timed_out && retry.as_ref().is_none_or(|r| !r.remaining().is_zero()) {
                        continue;
                    }
                    // 次の列幅変更や終了時には待機を早め、古い編集が後から反映されるのを防ぐ。
                    let flush = !timed_out
                        && matches!(edit, None | Some(Save::Width(..) | Save::Restart { .. }));
                    if let Some(wait) = retry.take_if(|r| r.remaining().is_zero() || flush) {
                        match wait.retry(!flush) {
                            Ok(wait) => retry = wait,
                            Err(e) => report_width(e),
                        }
                        if edit.is_none() {
                            continue;
                        }
                    }
                    // ドライブ確認中も通常の設定変更は処理する。お気に入りの編集・再起動・
                    // 終了は待たせず、確認済みの分を同じ保存スレッドで先に確定する。
                    if matches!(
                        edit,
                        None | Some(
                            Save::Library(Edit::Save(_) | Edit::Remove(_)) | Save::Restart { .. }
                        )
                    ) && let Some(pending) = initial.take()
                    {
                        let result = pending.finish(&mut shared, &library);
                        let _ = tx.send(ResultMessage::Library(result));
                        ctx.request_repaint();
                        if edit.is_none() {
                            continue;
                        }
                    }
                    let Some(edit) = edit else { break };
                    match edit {
                        Save::InitialPlaces(places) => {
                            if std::mem::take(&mut seed_favorites) {
                                initial = Some(Pending::start(places));
                            }
                        }
                        Save::Language(language, done) => {
                            let result = shared.save_language(language).and_then(|()| {
                                crate::preferences::Preferences::save_language(
                                    &preferences,
                                    language,
                                )
                            });
                            let _ = done.send(result);
                            ctx.request_repaint();
                        }
                        Save::InheritSession(baseline) => shared.baseline = baseline,
                        Save::Restart {
                            preferences: draft,
                            session,
                            primary,
                            done,
                        } => {
                            // 設定の書き込みと同じキューで、保存が完了した後に新しいプロセスを起動する。
                            let result = (|| {
                                if let Some((prefs, design)) = draft {
                                    shared.save_preferences(&prefs, &design)?;
                                    prefs.save(&preferences, &design)?;
                                }
                                crate::window_transfer::restart(
                                    session,
                                    primary.then_some(&shared.baseline),
                                )
                            })();
                            let _ = done.send(result);
                            ctx.request_repaint();
                        }
                        Save::SidebarWidth(width) => {
                            if let Err(e) = crate::preferences::Preferences::save_sidebar_width(
                                &preferences,
                                width,
                            ) {
                                let _ = tx.send(ResultMessage::Preferences(Err(e)));
                                ctx.request_repaint();
                            }
                        }
                        Save::Preferences(prefs, design) => {
                            if let Err(e) = shared
                                .save_preferences(&prefs, &design)
                                .and_then(|()| prefs.save(&preferences, &design))
                            {
                                let _ = tx.send(ResultMessage::Preferences(Err(e)));
                                ctx.request_repaint();
                            }
                        }
                        Save::Session(state) => {
                            if let Err(e) = shared.persist_session(&state, &session) {
                                eprintln!("セッションを保存できません（{e}）");
                            }
                        }
                        Save::FinishSession(state, done) => {
                            let _ = done.send(shared.persist_session(&state, &session));
                            ctx.request_repaint();
                        }
                        Save::Backup(done) => {
                            let _ = done.send(crate::interop::file::backup(&shared.root));
                            ctx.request_repaint();
                        }
                        Save::RepairSession(done) => {
                            let _ = done.send(shared.repair_session());
                            ctx.request_repaint();
                        }
                        Save::ExportSession(state, done) => {
                            let _ = done.send(shared.export_session(&state));
                            ctx.request_repaint();
                        }
                        Save::Library(edit) => {
                            let _ = tx
                                .send(ResultMessage::Library(shared.save_library(&library, edit)));
                            ctx.request_repaint();
                        }
                        Save::RefreshTags => {
                            // フォーカス復帰時だけ更新を確認。変化のない場合は検索結果も再利用する。
                            let current = shared.stamp();
                            if tag_stamp != Some(current) {
                                let result = tag_db.read(&shared.root, &tags);
                                if result.is_ok() {
                                    tag_stamp = Some(current);
                                }
                                let _ = tx.send(ResultMessage::Tags(result));
                                ctx.request_repaint();
                            }
                        }
                        Save::Tags(before, edit) => {
                            // 別窓で保存直後にさらに更新された可能性があるため、次の復帰時に読み直す。
                            tag_stamp = None;
                            let relocation = matches!(
                                edit,
                                crate::tags::Edit::Rename(..)
                                    | crate::tags::Edit::Moved(..)
                                    | crate::tags::Edit::Transferred(..)
                            );
                            let root = shared.root.clone();
                            let result = tag_db.save_with_status(
                                &root,
                                &before,
                                edit,
                                |wait, initial_wait| {
                                    if !queued.is_empty()
                                        && (!initial_wait
                                            || queued.back().is_some_and(Save::interrupts_tag_wait))
                                    {
                                        return false;
                                    }
                                    match edits.recv_timeout(wait) {
                                        // 保存結果（失敗時は再読み込み）で最新のタグを返す。
                                        Ok(Save::RefreshTags) if queued.is_empty() => true,
                                        // タグと独立した移動・起動履歴だけは、DB ロックを
                                        // 持たない待機中に処理する。先行する保存は追い越さない。
                                        Ok(Save::Library(
                                            edit @ (Edit::Folder(_) | Edit::File(_)),
                                        )) if queued.is_empty() => {
                                            let _ = tx.send(ResultMessage::Library(
                                                shared.save_library(&library, edit),
                                            ));
                                            ctx.request_repaint();
                                            true
                                        }
                                        Ok(next) => {
                                            let keep_waiting =
                                                initial_wait && !next.interrupts_tag_wait();
                                            queued.push_back(next);
                                            keep_waiting
                                        }
                                        Err(mpsc::RecvTimeoutError::Timeout) => true,
                                        Err(mpsc::RecvTimeoutError::Disconnected) => false,
                                    }
                                },
                            );
                            if result.is_err() {
                                // 競合した操作を再実行せず、最新の一覧と失敗理由を順に返す。
                                if let Ok(current) = tag_db.read(&shared.root, &tags) {
                                    let _ = tx.send(ResultMessage::Tags(Ok(current)));
                                }
                            }
                            let message = match result {
                                Ok((tags, true)) => ResultMessage::TagMove(Ok(tags)),
                                Ok((tags, false)) => ResultMessage::Tags(Ok(tags)),
                                Err(e) if relocation => ResultMessage::TagMove(Err(e)),
                                Err(e) => ResultMessage::Tags(Err(e)),
                            };
                            let _ = tx.send(message);
                            ctx.request_repaint();
                        }
                        Save::Width(folder, change, stamp) => {
                            match WidthRetry::save(&shared.root, &folder, change, stamp) {
                                Ok(wait) => retry = wait,
                                Err(e) => report_width(e),
                            }
                        }
                        Save::VisitWidths(folder, stamp) => {
                            if retry.is_none() && read_at.is_none() {
                                // 保存済みの値が無ければ何もしない。参照順の更新だけで警告を出さない。
                                let _ = crate::columns::shared::visit(&shared.root, &folder, stamp);
                            }
                        }
                        Save::Columns(previous, change) => {
                            if let Err(e) =
                                crate::columns::shared::save_layout(&shared.root, previous, change)
                                    .and_then(|()| Settings::save_change(&path, change))
                            {
                                let _ = tx.send(ResultMessage::Columns(Err(e)));
                                ctx.request_repaint();
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            locations,
            sender: Some(sender),
            results,
            thread: Some(thread),
        })
    }
    pub fn save(&self, change: Save) -> bool {
        self.sender.as_ref().is_some_and(|s| s.send(change).is_ok())
    }
    pub fn poll(&self) -> Option<ResultMessage> {
        self.results.try_recv().ok()
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[test]
fn backup_preserves_both_shared_files_even_when_json_is_broken() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let local = root.path().join("Rust 専用");
    let shared = root.path().join("共有");
    fs::create_dir_all(&shared)?;
    fs::create_dir_all(&local)?;
    let window = "window_settings.json";
    let favorites = "favorites.json";
    fs::write(local.join(window), b"not the profile")?;
    let first = b"\xef\xbb\xbf{\"TabPaths\":[";
    let second = b"[{\"UnknownField\":0}]";
    fs::write(shared.join(window), first)?;
    fs::write(shared.join(favorites), second)?;
    let store = Store::start_in(
        crate::worker::Workers::prepare(),
        false,
        local.clone(),
        shared.clone(),
    )?;
    assert_eq!(store.locations.local, local);
    assert_eq!(store.locations.shared, shared);
    let (tx, rx) = mpsc::channel();
    assert!(store.save(Save::Backup(tx)));
    let copy = rx
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap()?
        .unwrap();
    drop(store);
    assert_eq!(copy.files, [window, favorites]);
    assert_eq!(copy.folder.parent(), Some(shared.as_path()));
    assert_eq!(fs::read_dir(&copy.folder)?.count(), 2);
    for path in [&copy.folder, &shared] {
        assert_eq!(fs::read(path.join(window))?, first);
        assert_eq!(fs::read(path.join(favorites))?, second);
    }
    assert_eq!(fs::read(local.join(window))?, b"not the profile");
    Ok(())
}

#[test]
fn backup_skips_absent_profiles_and_never_publishes_a_partial_copy() -> io::Result<()> {
    use crate::interop::file::backup;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    assert!(backup(root)?.is_none());
    assert_eq!(fs::read_dir(root)?.count(), 0);
    let window = "window_settings.json";
    fs::write(root.join(window), b"{}")?;
    let original = backup(root)?.unwrap();
    assert_eq!(original.files, [window]);
    fs::write(root.join(window), b"{\"TabPaths\":[]}")?;
    let next = backup(root)?.unwrap();
    assert_ne!(original.folder, next.folder);
    fs::create_dir(root.join("favorites.json"))?;
    assert!(backup(root).is_err());
    assert_eq!(fs::read_dir(root)?.count(), 4);
    assert_eq!(fs::read(original.folder.join(window))?, b"{}");
    assert_eq!(fs::read(next.folder.join(window))?, b"{\"TabPaths\":[]}");
    Ok(())
}

#[test]
fn locked_width_db_does_not_block_other_settings_and_is_reloaded_after_unlock() -> io::Result<()> {
    use fast_explorer::entries::Column;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let dir = root.join("一覧");
    let key = crate::columns::folder_key(&dir);
    let edit = Change::Width(key, Column::Name, 252.5);
    crate::columns::shared::save_width(root, &dir, edit, 1)?;
    let peer = rusqlite::Connection::open(root.join("folder_column_widths.db")).unwrap();
    peer.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let db_error = crate::columns::shared::widths(root).unwrap_err();
    assert!(crate::columns::shared::busy(&db_error));
    fs::write(root.join("window_settings.json"), b"{}")?;
    let store = Store::start_in(
        crate::worker::Workers::prepare(),
        false,
        root.into(),
        root.into(),
    )?;
    let (tx, rx) = mpsc::channel();
    assert!(store.save(Save::Backup(tx)));
    let timeout = std::time::Duration::from_secs(10);
    // DB がロックされたままでも、設定スレッドで JSON の退避を完了できる。
    assert!(rx.recv_timeout(timeout).unwrap()?.is_some());
    peer.execute_batch("ROLLBACK").unwrap();
    loop {
        match store.results.recv_timeout(timeout).unwrap() {
            ResultMessage::Widths(widths) => {
                assert_eq!(widths.len(), 1);
                assert_eq!(widths[0].0, key);
                assert_eq!(widths[0].1[Column::Name as usize], 252.5);
                return Ok(());
            }
            ResultMessage::Columns(Err(error)) => return Err(error),
            _ => {}
        }
    }
}

#[test]
fn broken_width_db_names_the_file_and_keeps_common_widths() -> io::Result<()> {
    use fast_explorer::entries::Column;
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let bad = root.join("folder_column_widths.db");
    fs::write(&bad, [0x55; 128])?;
    fs::write(
        root.join("window_settings.json"),
        r#"{"DetailsColumns":[{"Id":"Name","Width":100.5}]}"#,
    )?;
    let store = Store::start_in(
        crate::worker::Workers::prepare(),
        false,
        root.into(),
        root.into(),
    )?;
    let mut columns = Settings::default();
    let mut warned = false;
    loop {
        match store
            .results
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap()
        {
            ResultMessage::Columns(Ok(settings)) => columns = settings,
            ResultMessage::Columns(Err(error)) => {
                assert!(error.to_string().contains("folder_column_widths.db"));
                warned = true;
            }
            ResultMessage::Widths(widths) => {
                assert!(widths.is_empty());
                columns.import_shared_widths(widths);
                break;
            }
            _ => {}
        }
    }
    assert!(warned);
    assert_eq!(columns.widths(1)[Column::Name as usize], 100.5);
    drop(store);
    assert_eq!(fs::read(bad)?, [0x55; 128]);
    Ok(())
}
