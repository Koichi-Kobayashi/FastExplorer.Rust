//! 名前変更では、属性と実体を確認したハンドルをそのまま使う。
use crate::entries::extended;
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};

pub fn open(path: &Path) -> io::Result<File> {
    // WPF CopyDeletionLease.OpenForRename と同様に、既存の読み書きは妨げず、
    // 他の改名・削除だけを止める。リンクやクラウド項目の内容は開かない。
    OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0 | DELETE.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .open(extended(&std::path::absolute(path)?))
}

// 初回の改名・履歴の再実行・書庫の公開で共用する。失敗時はパスで再試行しない。
pub fn rename_handle(file: &File, dest: &Path) -> io::Result<()> {
    if !dest.is_absolute() {
        return Err(io::Error::other("移動先のパスが不正です"));
    }
    let dest = extended(&std::path::absolute(dest)?);
    let name: Vec<u16> = dest.as_os_str().encode_wide().collect();
    if name.is_empty() || name.len() > 32767 || name.contains(&0) {
        return Err(io::Error::other("移動先のパスが不正です"));
    }
    let bytes = name.len() * 2;
    let size = size_of::<FILE_RENAME_INFO>() + bytes;
    // FILE_RENAME_INFOの末尾に可変長のUTF-16配列を配置する。64ビット境界に揃え、
    // ReplaceIfExistsは0のまま、検証したファイルハンドルそのものに操作する。
    let mut storage = vec![0u64; size.div_ceil(8)];
    let info = storage.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    unsafe {
        (*info).FileNameLength = bytes as u32;
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            std::ptr::addr_of_mut!((*info).FileName).cast(),
            name.len(),
        );
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileRenameInfo,
            info.cast(),
            size as u32,
        )?;
    }
    Ok(())
}
