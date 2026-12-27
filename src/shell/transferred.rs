//! Windowsが実際に作成した項目を受け取る。自動採番時の名前は推測しない。
use super::{IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, item_path};
use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

/// コピー先の選択には名前だけ、タグの移動にはShellが通知した移動元と移動先の組を使う。
#[derive(Default)]
pub struct Receipt {
    pub names: HashSet<OsString>,
    pub moves: Vec<(PathBuf, PathBuf)>,
    pub track_moves: bool,
    pub copies: Vec<(PathBuf, PathBuf)>,
}

#[implement(IFileOperationProgressSink)]
pub(super) struct Completed {
    pub(super) destination: Arc<Path>,
    pub(super) receipt: Arc<Mutex<Receipt>>,
    pub(super) original: Option<PathBuf>,
}

impl Completed_Impl {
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
                } else {
                    receipt.moves.push((source, path));
                }
            }
        }
    }
}

// Shellの確認や進捗画面はWindowsに任せ、移動・コピー完了時の通知だけ利用する。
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
        Ok(())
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
        Ok(())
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
    fn PreDeleteItem(&self, _dwflags: u32, _psiitem: Ref<'_, IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _dwflags: u32,
        _psiitem: Ref<'_, IShellItem>,
        _hrdelete: HRESULT,
        _psinewlycreated: Ref<'_, IShellItem>,
    ) -> Result<()> {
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
