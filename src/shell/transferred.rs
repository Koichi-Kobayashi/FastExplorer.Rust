//! Windowsが実際に作成した項目を受け取る。自動採番時の名前は推測しない。
use super::{IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, item_path};
use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum TransferStage {
    #[default]
    Preparing,
    Shell(Option<u32>),
    Recording {
        done: usize,
        total: usize,
    },
}

// 進捗通知は画面の描画より多いので、最後の値だけを共有する。
#[derive(Default)]
pub struct TransferProgress {
    stage: Mutex<TransferStage>,
    stop: std::sync::atomic::AtomicBool,
}

impl TransferProgress {
    pub fn stage(&self) -> TransferStage {
        *self.stage.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn report(&self, stage: TransferStage) {
        *self.stage.lock().unwrap_or_else(|e| e.into_inner()) = stage;
    }

    pub fn cancel(&self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn cancelled(&self) -> bool {
        self.stop.load(std::sync::atomic::Ordering::Acquire)
    }

    fn check(&self) -> Result<()> {
        if self.cancelled() {
            return Err(windows::Win32::Foundation::ERROR_CANCELLED
                .to_hresult()
                .into());
        }
        Ok(())
    }
}

pub type SourceCheck = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

// 大量の失敗でも全件のパスは保持しない。通知されなかったものと区別できるよう、
// 上限で省いた通知だけを別に数える。成功時には一覧用のメモリを確保しない。
const ISSUE_LIMIT: usize = 128;

#[derive(Default)]
pub struct TransferIssues {
    pub failed: usize,
    pub interrupted: usize,
    pub skipped: usize,
    // 親の結果とは別に届く子の失敗。選択した項目数には足さない。
    pub child_errors: usize,
    // PreCopyItem / PreMoveItem で止めると Post が届かないこともある。
    pub stopped: Option<(PathBuf, HRESULT)>,
    pub examples: Vec<(PathBuf, HRESULT)>,
    pub omitted: usize,
}

impl TransferIssues {
    fn stop(&mut self, source: &Path, reason: HRESULT) {
        if self.stopped.is_some() {
            return;
        }
        self.stopped = Some((source.to_owned(), reason));
        if reason == windows::Win32::Foundation::E_ABORT {
            // ここで E_ABORT を返すのは転送元の照合が通らなかった場合だけ。
            self.failed += 1;
        } else {
            self.interrupted += 1;
        }
    }

    fn post(&mut self, original: &Path, actual: &Path, hr: HRESULT) {
        if self
            .stopped
            .as_ref()
            .is_some_and(|(path, _)| path == original)
        {
            return;
        }
        if original
            .as_os_str()
            .eq_ignore_ascii_case(actual.as_os_str())
        {
            self.record(original, hr);
        } else if hr.is_err() && actual.starts_with(original) {
            self.child_errors += 1;
            self.example(actual, hr);
        }
    }

    fn record(&mut self, source: &Path, hr: HRESULT) {
        use windows::Win32::{
            Foundation::{E_ABORT, ERROR_CANCELLED},
            UI::Shell::{
                COPYENGINE_E_CANCELLED, COPYENGINE_E_USER_CANCELLED, COPYENGINE_S_USER_IGNORED,
            },
        };
        if hr == COPYENGINE_S_USER_IGNORED {
            self.skipped += 1;
            return;
        }
        if matches!(
            hr,
            E_ABORT | COPYENGINE_E_CANCELLED | COPYENGINE_E_USER_CANCELLED
        ) || hr == ERROR_CANCELLED.to_hresult()
        {
            self.interrupted += 1;
        } else if hr.is_err() {
            self.failed += 1;
        } else {
            return;
        }
        self.example(source, hr);
    }

    fn example(&mut self, source: &Path, hr: HRESULT) {
        if self.examples.len() < ISSUE_LIMIT {
            self.examples.push((source.to_owned(), hr));
        } else {
            self.omitted += 1;
        }
    }

    pub fn append(&mut self, other: Self) {
        self.failed += other.failed;
        self.interrupted += other.interrupted;
        self.skipped += other.skipped;
        self.child_errors += other.child_errors;
        self.stopped = self.stopped.take().or(other.stopped);
        let remaining = ISSUE_LIMIT.saturating_sub(self.examples.len());
        self.omitted += other.omitted + other.examples.len().saturating_sub(remaining);
        self.examples
            .extend(other.examples.into_iter().take(remaining));
    }
}

/// コピー先の選択には名前だけ、タグの移動にはShellが通知した移動元と移動先の組を使う。
#[derive(Default)]
pub struct Receipt {
    pub progress: Option<Arc<TransferProgress>>,
    pub check_source: Option<SourceCheck>,
    pub submitted: usize,
    pub issues: TransferIssues,
    pub names: HashSet<OsString>,
    pub moves: Vec<(PathBuf, PathBuf)>,
    pub track_moves: bool,
    pub copies: Vec<(PathBuf, PathBuf)>,
    pub recycled: Vec<(PathBuf, super::recycle::Row)>,
}

pub(super) struct RecycleCheck {
    pub check: Box<dyn Fn(&Path) -> bool + Send + Sync>,
    // 通知で通常のファイル項目が返った場合、移動元と移動先の組を退避する。
    pub stored: Mutex<Vec<(PathBuf, PathBuf)>>,
}

#[implement(IFileOperationProgressSink)]
pub(super) struct Completed {
    // Advise した全体通知では進捗と中止だけを扱う。結果は項目別の通知で一度だけ記録する。
    pub(super) progress_only: Option<Arc<TransferProgress>>,
    pub(super) destination: Arc<Path>,
    pub(super) receipt: Arc<Mutex<Receipt>>,
    pub(super) original: Option<PathBuf>,
    pub(super) check_delete: Option<Arc<RecycleCheck>>,
    pub(super) check_source: Option<(SourceCheck, Option<Arc<TransferProgress>>)>,
}

impl Completed_Impl {
    fn before_transfer(&self) -> Result<()> {
        let result = self.verify_source();
        if let Err(reason) = &result
            && let Some(source) = &self.original
            && let Ok(mut receipt) = self.receipt.lock()
        {
            receipt.issues.stop(source, reason.code());
        }
        result
    }

    fn verify_source(&self) -> Result<()> {
        if let Some(progress) = &self.progress_only {
            return progress.check();
        }
        // Shellが前の項目を処理している間にも、次の転送元は差し替わり得る。
        // 再帰通知でも照合する対象は、この操作に登録した最上位の項目。
        if let Some((check, progress)) = &self.check_source {
            if let Some(progress) = progress {
                progress.check()?;
            }
            if !self.original.as_deref().is_some_and(|path| check(path)) {
                return Err(windows::Win32::Foundation::E_ABORT.into());
            }
            // 全体の通知から個別の照合が終わる間にも「中止」は押せる。
            // 次の進捗通知まで待たず、この項目を開始する前に Shell へ伝える。
            if let Some(progress) = progress {
                progress.check()?;
            }
        }
        Ok(())
    }

    fn record(
        &self,
        result: HRESULT,
        item: Ref<'_, IShellItem>,
        created: Ref<'_, IShellItem>,
        copying: bool,
    ) {
        if self.progress_only.is_some() {
            return;
        }
        if result.is_err() || result == windows::Win32::UI::Shell::COPYENGINE_S_USER_IGNORED {
            // 子の失敗を親の失敗として重ねて数えない。パス不明の場合は未確認とする。
            // 余計な Shell 問い合わせは失敗・スキップ時だけに限定する。
            if let (Some(source), Some(actual)) =
                (self.original.as_deref(), item.as_ref().and_then(item_path))
                && let Ok(mut receipt) = self.receipt.lock()
            {
                receipt.issues.post(source, &actual, result);
            }
            return;
        }
        let Some(path) = created.as_ref().and_then(item_path) else {
            return;
        };
        // 再帰コピーで子孫の通知も届く場合、宛先直下のものだけを選択する。
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name())
            && (parent == self.destination.as_ref()
                || parent
                    .as_os_str()
                    .eq_ignore_ascii_case(self.destination.as_os_str()))
            && let Ok(mut receipt) = self.receipt.lock()
        {
            receipt.names.insert(name.into());
            if let Some(source) = &self.original {
                if copying {
                    receipt.copies.push((source.clone(), path));
                } else if receipt.track_moves {
                    receipt.moves.push((source.clone(), path));
                }
            }
        }
    }
}

fn allow_recycle(
    flags: u32,
    source: Option<&Path>,
    actual: Option<&Path>,
    check: &dyn Fn(&Path) -> bool,
) -> bool {
    use windows::Win32::UI::Shell::TSF_DELETE_RECYCLE_IF_POSSIBLE;
    flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0
        && matching_source(source, actual).is_some_and(check)
}

fn matching_source<'a>(source: Option<&'a Path>, actual: Option<&Path>) -> Option<&'a Path> {
    let source = source?;
    source
        .as_os_str()
        .eq_ignore_ascii_case(actual?.as_os_str())
        .then_some(source)
}

// 確認と進捗はWindowsに任せ、実行直前の照合と完了通知を受け取る。
impl IFileOperationProgressSink_Impl for Completed_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _hrresult: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        _hrrename: HRESULT,
        _psinewlycreated: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        self.before_transfer()
    }
    fn PostMoveItem(
        &self,
        _dwflags: u32,
        item: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        result: HRESULT,
        created: Ref<'_, IShellItem>,
    ) -> Result<()> {
        // 移動後には元のShell項目からパスを復元できないことがある。
        self.record(result, item, created, false);
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        self.before_transfer()
    }
    fn PostCopyItem(
        &self,
        _dwflags: u32,
        item: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        result: HRESULT,
        created: Ref<'_, IShellItem>,
    ) -> Result<()> {
        self.record(result, item, created, true);
        Ok(())
    }
    fn PreDeleteItem(&self, flags: u32, item: Ref<'_, IShellItem>) -> Result<()> {
        if let Some(watch) = &self.check_delete {
            let path = item.as_ref().and_then(item_path);
            if !allow_recycle(
                flags,
                self.original.as_deref(),
                path.as_deref(),
                watch.check.as_ref(),
            ) {
                // 対象が違う場合や、ごみ箱を使うフラグが消えた場合は実行前に中止する。
                return Err(windows::Win32::Foundation::E_ABORT.into());
            }
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        result: HRESULT,
        created: Ref<'_, IShellItem>,
    ) -> Result<()> {
        // Shellはごみ箱の仮想項目の代わりに、移動先の実ファイルを返すこともある。
        // COMの通知中には列挙せず、今回の操作が完了してからまとめて照合する。
        if result.is_ok()
            && let Some(watch) = &self.check_delete
            && let Some(source) = self.original.as_ref()
            && let Some(item) = created.as_ref()
        {
            if let Ok(row) = super::recycle::from_notice(item) {
                if let Ok(mut receipt) = self.receipt.lock() {
                    receipt.recycled.push((source.clone(), row));
                }
            } else if let Some(path) = item_path(item)
                && let Ok(mut stored) = watch.stored.lock()
            {
                stored.push((source.clone(), path));
            }
        }
        Ok(())
    }
    fn PreNewItem(
        &self,
        _dwflags: u32,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _dwflags: u32,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        _psztemplatename: &PCWSTR,
        _dwfileattributes: u32,
        _hrnew: HRESULT,
        _psinewitem: Ref<'_, IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, total: u32, done: u32) -> Result<()> {
        if let Some(progress) = &self.progress_only {
            // Windows が通知する作業量はバイト数や件数ではなく、現在のバッチの概算。
            let percent = (u64::from(done.min(total)) * 100)
                .checked_div(u64::from(total))
                .map(|n| n as u32);
            progress.report(TransferStage::Shell(percent));
            progress.check()?;
        }
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

#[test]
fn progress_limits_estimates_and_returns_cancellation_to_shell() {
    let progress = Arc::new(TransferProgress::default());
    let sink: IFileOperationProgressSink = Completed {
        progress_only: Some(progress.clone()),
        destination: Arc::from(Path::new("")),
        receipt: Arc::default(),
        original: None,
        check_delete: None,
        check_source: None,
    }
    .into();
    assert_eq!(progress.stage(), TransferStage::Preparing);
    // 自前の進捗通知先に、総量未定・最大値・見積もり超過を順に通知する。
    unsafe {
        for (total, done, expected) in [
            (0, 10, None),
            (u32::MAX, 1 << 31, Some(50)),
            (3, 4, Some(100)),
        ] {
            sink.UpdateProgress(total, done).unwrap();
            assert_eq!(progress.stage(), TransferStage::Shell(expected));
        }
        progress.cancel();
        assert_eq!(
            sink.UpdateProgress(5, 4).unwrap_err().code(),
            windows::Win32::Foundation::ERROR_CANCELLED.to_hresult()
        );
    }
}

#[test]
fn transfer_issues_count_only_failed_cancelled_and_ignored_items_and_limit_examples() {
    use windows::Win32::{
        Foundation::{E_ABORT, E_ACCESSDENIED, ERROR_CANCELLED, S_OK},
        UI::Shell::{
            COPYENGINE_E_CANCELLED, COPYENGINE_E_USER_CANCELLED, COPYENGINE_S_USER_IGNORED,
        },
    };
    let path = Path::new(r"C:\元\項目");
    let mut issues = TransferIssues::default();
    for status in [S_OK, COPYENGINE_S_USER_IGNORED, E_ACCESSDENIED, E_ABORT] {
        issues.record(path, status);
    }
    let mut next = TransferIssues::default();
    for status in [
        ERROR_CANCELLED.to_hresult(),
        COPYENGINE_E_CANCELLED,
        COPYENGINE_E_USER_CANCELLED,
    ] {
        next.record(path, status);
    }
    issues.append(next);
    assert_eq!(
        (issues.failed, issues.interrupted, issues.skipped),
        (1, 4, 1)
    );
    assert_eq!(issues.examples.len(), 5);
    assert_eq!(issues.examples[0].1, E_ACCESSDENIED);
    let mut children = TransferIssues::default();
    for i in 0..ISSUE_LIMIT + 7 {
        children.post(path, &path.join(i.to_string()), E_ACCESSDENIED);
    }
    assert_eq!(children.omitted, 7);
    issues.append(children);
    assert_eq!(issues.examples.len(), ISSUE_LIMIT);
    assert_eq!(issues.examples[5].0, path.join("0"));
    assert_eq!(issues.child_errors, ISSUE_LIMIT + 7);
    assert_eq!(issues.omitted, 12);
    issues.record(path, E_ACCESSDENIED);
    assert_eq!(issues.omitted, 13);
    assert_eq!(
        (issues.failed, issues.interrupted, issues.skipped),
        (2, 4, 1)
    );
}

#[test]
fn delete_guard_rejects_permanent_or_unverified_targets() {
    let file = Path::new(r"C:\original");
    let good = Some(file);
    let check = |p: &Path| p == file;
    assert!(allow_recycle(128, good, good, &check));
    assert!(!allow_recycle(0, good, good, &check));
    assert!(!allow_recycle(128, good, None, &check));
    assert!(!allow_recycle(
        128,
        good,
        Some(Path::new(r"C:\other")),
        &check
    ));
    assert!(!allow_recycle(128, good, good, &|_| false));
}

#[test]
fn transfer_keeps_child_failures_and_counts_a_rejected_source_only_once() {
    use windows::Win32::Foundation::{E_ABORT, E_ACCESSDENIED, ERROR_CANCELLED};
    let folder = Path::new(r"C:\元\資料");
    let child = folder.join("未完.txt");
    let mut issues = TransferIssues::default();
    issues.post(folder, &child, E_ACCESSDENIED);
    issues.post(folder, Path::new(r"C:\元\資料別\他.txt"), E_ACCESSDENIED);
    assert_eq!((issues.child_errors, issues.failed), (1, 0));
    assert_eq!(issues.examples[0].0, child);
    issues.post(folder, folder, E_ACCESSDENIED);
    let mut second = TransferIssues::default();
    second.stop(folder, E_ABORT);
    second.post(folder, folder, E_ABORT);
    issues.append(second);
    assert_eq!(
        (issues.failed, issues.interrupted, issues.child_errors),
        (2, 0, 1)
    );
    let mut cancelled = TransferIssues::default();
    cancelled.stop(folder, ERROR_CANCELLED.to_hresult());
    cancelled.post(folder, folder, E_ABORT);
    assert_eq!((cancelled.failed, cancelled.interrupted), (0, 1));
}

#[test]
fn shell_rechecks_sources_before_copy_and_move() -> std::io::Result<()> {
    use std::fs;
    let root = tempfile::tempdir()?;
    let source = root.path().join("変更されたファイル.txt");
    let target = root.path().join("先");
    fs::create_dir(&target)?;
    fs::write(&source, b"replacement")?;
    for moving in [false, true] {
        let mut receipt = Receipt {
            check_source: Some(Arc::new(|_| false)),
            track_moves: true,
            ..Default::default()
        };
        assert!(
            super::transfer_recorded(
                std::slice::from_ref(&source),
                &target,
                moving,
                false,
                &mut receipt
            )
            .is_err()
        );
        assert!(receipt.moves.is_empty() && receipt.copies.is_empty() && receipt.names.is_empty());
        assert_eq!((receipt.issues.failed, receipt.issues.interrupted), (1, 0));
        assert_eq!(
            receipt.issues.stopped.as_ref().map(|(p, _)| p),
            Some(&source)
        );
        assert_eq!(fs::read(&source)?, b"replacement");
        assert_eq!(fs::read_dir(&target)?.count(), 0);
    }
    Ok(())
}

#[test]
fn shell_moves_to_destination_with_mixed_separators() -> std::io::Result<()> {
    use std::fs;
    let root = tempfile::tempdir()?;
    let source = root.path().join("元.txt");
    let folder = root.path().join("復元").join("Rust");
    fs::create_dir_all(&folder)?;
    fs::write(&source, b"mixed separators")?;

    // 復元したタブの末尾だけが /Rust。Path の比較では区切りの違いを検出できない。
    let destination = root.path().join("復元/Rust");
    assert!(destination.is_absolute());
    assert!(
        destination
            .as_os_str()
            .as_encoded_bytes()
            .ends_with(b"/Rust")
    );
    super::transfer(std::slice::from_ref(&source), &destination, true, false)
        .map_err(std::io::Error::other)?;

    assert!(!source.try_exists()?);
    assert_eq!(fs::read(folder.join("元.txt"))?, b"mixed separators");
    Ok(())
}

#[test]
fn shell_reports_actual_move_paths_independently_of_the_undo_history() -> std::io::Result<()> {
    use std::fs;
    let root = tempfile::tempdir()?;
    let source = root.path().join("元 1.txt");
    let folder = root.path().join("先");
    fs::create_dir(&folder)?;
    fs::write(&source, b"new")?;
    let requested = folder.join("別名.txt");
    let mut receipt = Receipt {
        track_moves: true,
        ..Default::default()
    };
    super::transfer_as(&source, &requested, true, &mut receipt).map_err(std::io::Error::other)?;
    assert_eq!(receipt.moves.len(), 1);
    let (from, to) = &receipt.moves[0];
    assert_eq!(from, &source);
    // Shellが親ディレクトリの英字をディスク上の大文字・小文字に直す場合がある。
    assert_eq!(fs::canonicalize(to)?, fs::canonicalize(&requested)?);
    assert_eq!(fs::read(&requested)?, b"new");
    fs::write(&source, b"also")?;
    let existing = folder.join("元 1.txt");
    fs::write(&existing, b"old")?;
    receipt.moves.clear();
    super::transfer_recorded(
        std::slice::from_ref(&source),
        &folder,
        true,
        true,
        &mut receipt,
    )
    .map_err(std::io::Error::other)?;
    assert_eq!(receipt.moves.len(), 1);
    let (from, to) = &receipt.moves[0];
    assert_eq!(from, &source);
    assert_ne!(fs::canonicalize(to)?, fs::canonicalize(&existing)?);
    assert_eq!(fs::read(to)?, b"also");
    assert_eq!(fs::read(existing)?, b"old");
    receipt.moves.clear();
    super::transfer_recorded(&[requested], root.path(), false, false, &mut receipt)
        .map_err(std::io::Error::other)?;
    assert!(receipt.moves.is_empty());
    Ok(())
}
