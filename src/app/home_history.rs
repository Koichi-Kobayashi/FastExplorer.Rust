//! ホームの表示候補だけを確認する。切断中の共有先も保存済みの履歴には残す。
use super::*;
use fast_explorer::navigation::virtual_place;

#[derive(Default)]
pub(super) struct Recent {
    generation: Generation,
    task: Option<Task>,
    // None は未取得。確認済みの空リストは描画のたびに再取得しない。
    paths: Option<Arc<Vec<PathBuf>>>,
}

impl Recent {
    pub(super) fn reset(&mut self) {
        if let Some(task) = self.task.take() {
            task.cancel();
        }
        self.paths = None;
    }

    pub(super) fn receive(&mut self, ticket: u64, paths: Arc<Vec<PathBuf>>) {
        // 離脱直前に受信箱へ届いた結果も、再表示時の新しい結果も区別する。
        if self.task.is_some() && self.generation.accepts(ticket) {
            self.task = None;
            self.paths = Some(paths);
        }
    }

    fn needs_load(&mut self, enabled: bool) -> bool {
        if !enabled {
            self.reset();
            return false;
        }
        self.paths.is_none() && self.task.is_none()
    }

    fn visible(&self) -> &[PathBuf] {
        self.paths.as_deref().map_or(&[], Vec::as_slice)
    }
}

impl Drop for Recent {
    fn drop(&mut self) {
        self.reset();
    }
}

impl Explorer {
    pub fn recent_folders(&self) -> &[PathBuf] {
        self.recent_folders.visible()
    }

    pub fn recent_files(&self) -> &[PathBuf] {
        self.recent_files.visible()
    }

    pub fn sync_home(&mut self, context: &Workers) {
        let tab = &self.tabs[self.active];
        let home = self.library_ready && tab.history.is_home() && !tab.loading;
        // フォルダーとファイルの表示設定、読み込み、世代番号は独立させる。
        if self
            .recent_folders
            .needs_load(home && !self.preferences.hide_quick)
            && !self.library.folders.is_empty()
        {
            let ticket = self.recent_folders.generation.advance();
            // WPF と同じく、上限を適用した後に存在を確認する。下位の履歴で補充しない。
            let limit = self
                .preferences
                .recent_folders
                .get()
                .min(self.library.folders.len());
            let mut candidates = self.library.folders[..limit].to_vec();
            self.recent_folders.task = Some(context.submit_home(
                move |task| {
                    candidates.retain(|path| !task.is_cancelled() && available(path, Path::is_dir));
                    Message::RecentFolders(ticket, Arc::new(candidates))
                },
                Message::RecentFolders(ticket, Arc::default()),
            ));
        }
        let include_windows = !self.preferences.hide_windows_history;
        if self
            .recent_files
            .needs_load(home && !self.preferences.hide_recent)
            && (include_windows || !self.library.files.is_empty())
        {
            let ticket = self.recent_files.generation.advance();
            let history = self.library.files.clone();
            self.recent_files.task = Some(context.submit_home(
                move |task| {
                    Message::RecentFiles(
                        ticket,
                        Arc::new(shell::recent_files(history, include_windows, || {
                            task.is_cancelled()
                        })),
                    )
                },
                Message::RecentFiles(ticket, Arc::default()),
            ));
        }
    }
}

fn available(path: &Path, is_dir: impl FnOnce(&Path) -> bool) -> bool {
    // 仮想フォルダーはファイルシステムに問い合わせない。
    match virtual_place(path) {
        Some(Virtual::RecycleBin | Virtual::Network) => true,
        Some(Virtual::Server | Virtual::Tag) => false,
        None => path.is_absolute() && is_dir(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::RecentFolderLimit;
    use fast_explorer::navigation::{BIN, NETWORK};

    #[test]
    fn offline_paths_are_checked_only_for_filesystem_candidates() {
        for path in [BIN, NETWORK, "SHELL:RecycleBinFolder"] {
            assert!(available(Path::new(path), |_| panic!(
                "仮想フォルダーの存在確認"
            )));
        }
        for path in ["shell:Unknown", "tag:作業", "relative", r"\\server"] {
            assert!(!available(Path::new(path), |_| panic!("サポート外のパス")));
        }
        // 実際の共有先には接続せず、到達できない状態と復旧した状態を模擬する。
        let share = Path::new(r"\\offline\share\資料");
        assert!(!available(share, |_| false));
        assert!(available(share, |p| p == share));
    }

    fn next_result(workers: &Workers) -> Message {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(msg) = workers.next() {
                return msg;
            }
            assert!(Instant::now() < until, "履歴確認が完了しませんでした");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn settle(app: &mut Explorer, workers: &Workers) {
        app.sync_home(workers);
        while app.recent_files.task.is_some() || app.recent_folders.task.is_some() {
            app.update(next_result(workers), workers);
        }
    }

    #[test]
    fn recent_folders_respect_the_limit_before_filtering_and_reappear_after_refresh()
    -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let first = tmp.path().join("切断中");
        let file = tmp.path().join("テスト.txt");
        std::fs::write(&file, b"")?;
        let mut app = Explorer::create(None);
        let workers = Workers::prepare();
        app.current().history.visit(PathBuf::new());
        app.library_ready = true;
        app.preferences.hide_windows_history = true;
        app.preferences.hide_recent = true;
        app.preferences.recent_folders = RecentFolderLimit::new(3);
        app.library = Arc::new(Library {
            folders: vec![
                first.clone(),
                BIN.into(),
                file.clone(),
                tmp.path().to_owned(),
            ],
            files: vec![file.clone()],
            ..Default::default()
        });
        settle(&mut app, &workers);
        assert_eq!(app.recent_folders(), [PathBuf::from(BIN)]);
        assert!(app.recent_files().is_empty());
        assert_eq!(app.library.folders.len(), 4);
        std::fs::create_dir(&first)?;
        // 再描画だけでは問い合わせ直さない。F5 と同じ無効化の後で復旧を反映。
        settle(&mut app, &workers);
        assert_eq!(app.recent_folders(), [PathBuf::from(BIN)]);
        app.invalidate_recent();
        settle(&mut app, &workers);
        assert_eq!(app.recent_folders(), [first, BIN.into()]);
        app.preferences.hide_quick = true;
        app.preferences.hide_recent = false;
        settle(&mut app, &workers);
        assert!(app.recent_folders().is_empty());
        assert_eq!(app.recent_files(), [file]);
        Ok(())
    }

    #[test]
    fn home_departure_cancels_checks_and_drops_results_from_the_previous_visit() {
        let workers = Workers::prepare();
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        app.library_ready = true;
        app.preferences.hide_windows_history = true;
        app.library = Arc::new(Library {
            folders: vec![NETWORK.into()],
            ..Default::default()
        });
        app.sync_home(&workers);
        let pending = app.recent_folders.task.clone().unwrap();
        let old = next_result(&workers);
        app.current().history.visit(PathBuf::from(BIN));
        app.sync_home(&workers);
        assert!(pending.is_cancelled());
        app.current().history.visit(PathBuf::new());
        app.sync_home(&workers);
        app.update(old, &workers);
        assert!(app.recent_folders().is_empty());
        assert!(app.recent_folders.task.is_some());
        settle(&mut app, &workers);
        assert_eq!(app.recent_folders(), [PathBuf::from(NETWORK)]);
    }
}
