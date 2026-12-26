//! Windowsが実際に作成した項目を受け取る。自動採番時の名前は推測しない。
use super::{IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, item_path};
use std::{
    collections::HashSet,
    ffi::OsString,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use windows::core::{HRESULT, PCWSTR, Ref, Result, implement};

#[implement(IFileOperationProgressSink)]
pub(super) struct Completed {
    pub(super) destination: PathBuf,
    pub(super) names: Arc<Mutex<HashSet<OsString>>>,
}

impl Completed_Impl {
    fn record(&self, result: HRESULT, created: Ref<'_, IShellItem>) {
        if result.is_err() {
            return;
        }
        let Some(path) = created.as_ref().and_then(item_path) else {
            return;
        };
        // 再帰コピーで子孫の通知も届く場合、宛先直下のものだけを選択する。
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name())
            && (parent == self.destination
                || parent
                    .as_os_str()
                    .eq_ignore_ascii_case(self.destination.as_os_str()))
            && let Ok(mut names) = self.names.lock()
        {
            names.insert(name.into());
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
        self.record(result, created);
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
        self.record(result, created);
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
