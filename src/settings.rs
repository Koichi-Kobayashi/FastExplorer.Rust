//! 列設定やお気に入りのファイル操作は共通のバックグラウンドスレッドで行う。
use crate::{
    columns::{Change, Settings},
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
    Preferences(crate::preferences::Preferences, crate::background::Design),
    Columns(Change),
    Library(Edit),
    Tags(crate::tags::Edit),
    RefreshTags,
    Session(crate::session::Session),
}
pub enum ResultMessage {
    Preferences(io::Result<(crate::preferences::Preferences, crate::background::Design)>),
    Columns(io::Result<Settings>),
    Library(io::Result<Library>),
    Tags(io::Result<crate::tags::Tags>),
    Session(
        io::Result<Option<crate::session::Session>>,
        Option<crate::app::Prefetch>,
    ),
}

// 変更の書き込みは1本のスレッドで順番に実行する。終了時も最後の保存を待つ。
pub struct Store {
    sender: Option<mpsc::Sender<Save>>,
    results: mpsc::Receiver<ResultMessage>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Store {
    pub fn start(inbox: crate::worker::Workers, restore: bool) -> io::Result<Self> {
        let ctx = inbox.wake.clone();
        let dir = std::env::var_os("FAST_EXPLORER_SETTINGS_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("FastExplorer.Rust"))
            })
            .filter(|p| p.is_absolute())
            .ok_or_else(|| io::Error::other("設定フォルダーが見つかりません"))?;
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
                let _ = tx.send(ResultMessage::Columns(Settings::read(&path)));
                let _ = tx.send(ResultMessage::Preferences(
                    crate::preferences::Preferences::read(&preferences),
                ));
                if restore {
                    let saved = crate::session::Session::read(&session);
                    let pending = saved
                        .as_ref()
                        .ok()
                        .and_then(Option::as_ref)
                        .and_then(|state| crate::app::Prefetch::start(state, inbox));
                    let _ = tx.send(ResultMessage::Session(saved, pending));
                }
                ctx.request_repaint();
                let _ = tx.send(ResultMessage::Library(Library::read(&library)));
                let stamp = || {
                    fs::metadata(&tags)
                        .ok()
                        .map(|m| (m.len(), m.modified().ok()))
                };
                let mut tag_stamp = Some(stamp());
                let _ = tx.send(ResultMessage::Tags(crate::tags::Tags::read(&tags)));
                ctx.request_repaint();
                for edit in edits {
                    match edit {
                        Save::Preferences(prefs, design) => {
                            if let Err(e) = prefs.save(&preferences, &design) {
                                let _ = tx.send(ResultMessage::Preferences(Err(e)));
                                ctx.request_repaint();
                            }
                        }
                        Save::Session(state) => {
                            if let Err(e) = state.save(&session) {
                                eprintln!("セッションを保存できません（{e}）");
                            }
                        }
                        Save::Library(edit) => {
                            let _ = tx.send(ResultMessage::Library(Library::save(&library, edit)));
                            ctx.request_repaint();
                        }
                        Save::RefreshTags => {
                            // フォーカス復帰時だけ更新を確認。変化のない場合は検索結果も再利用する。
                            let current = stamp();
                            if tag_stamp != Some(current) {
                                let result = crate::tags::Tags::read(&tags);
                                if result.is_ok() {
                                    tag_stamp = Some(current);
                                }
                                let _ = tx.send(ResultMessage::Tags(result));
                                ctx.request_repaint();
                            }
                        }
                        Save::Tags(edit) => {
                            // 別窓で保存直後にさらに更新された可能性があるため、次の復帰時に読み直す。
                            tag_stamp = None;
                            let _ =
                                tx.send(ResultMessage::Tags(crate::tags::Tags::save(&tags, edit)));
                            ctx.request_repaint();
                        }
                        Save::Columns(change) => {
                            if let Err(e) = Settings::save_change(&path, change) {
                                let _ = tx.send(ResultMessage::Columns(Err(e)));
                                ctx.request_repaint();
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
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
