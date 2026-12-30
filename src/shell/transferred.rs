//! Windowsが実際に作成した項目を受け取る。自動採番時の名前は推測しない。
use super::{IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, item_path};
use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

pub type SourceCheck = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

/// コピー先の選択には名前だけ、タグの移動にはShellが通知した移動元と移動先の組を使う。
#[derive(Default)]
pub struct Receipt {
    pub check_source: Option<SourceCheck>,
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
    pub(super) destination: Arc<Path>,
    pub(super) receipt: Arc<Mutex<Receipt>>,
    pub(super) original: Option<PathBuf>,
    pub(super) check_delete: Option<Arc<RecycleCheck>>,
    pub(super) check_source: Option<SourceCheck>,
}

impl Completed_Impl {
    fn verify_source(&self) -> Result<()> {
        // Shellが前の項目を処理している間にも、次の転送元は差し替わり得る。
        // 再帰通知でも照合する対象は、この操作に登録した最上位の項目。
        if let Some(check) = &self.check_source
            && !self.original.as_deref().is_some_and(|path| check(path))
        {
            return Err(windows::Win32::Foundation::E_ABORT.into());
        }
        Ok(())
    }

    fn record(
        &self,
        result: HRESULT,
        created: Ref<'_, IShellItem>,
        original: Option<PathBuf>,
        copying: bool,
    ) {
        if result.is_err() {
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
            if let Some(source) = original {
                if copying {
                    receipt.copies.push((source, path));
                } else if receipt.track_moves {
                    receipt.moves.push((source, path));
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
        self.verify_source()
    }
    fn PostMoveItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        result: HRESULT,
        created: Ref<'_, IShellItem>,
    ) -> Result<()> {
        // 移動後には元のShell項目からパスを復元できないことがある。
        self.record(result, created, self.original.clone(), false);
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
    ) -> Result<()> {
        self.verify_source()
    }
    fn PostCopyItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _psidestinationfolder: Ref<'_, IShellItem>,
        _psznewname: &PCWSTR,
        result: HRESULT,
        created: Ref<'_, IShellItem>,
    ) -> Result<()> {
        self.record(result, created, self.original.clone(), true);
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
    fn UpdateProgress(&self, _iworktotal: u32, _iworksofar: u32) -> Result<()> {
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
        assert_eq!(fs::read(&source)?, b"replacement");
        assert_eq!(fs::read_dir(&target)?.count(), 0);
    }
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
