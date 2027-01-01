//! 単一項目のプロパティ。画面の実装にかかわらず、同じハンドルで属性を照合して更新する。
use crate::journal::Version;
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::Path,
};
use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};

pub(crate) const EDITABLE: u32 = FILE_ATTRIBUTE_READONLY.0
    | FILE_ATTRIBUTE_HIDDEN.0
    | FILE_ATTRIBUTE_SYSTEM.0
    | FILE_ATTRIBUTE_ARCHIVE.0;

#[derive(Clone, Copy)]
pub struct Info {
    pub(crate) size: u64,
    pub(crate) attributes: u32,
    pub(crate) times: [u64; 3],
    // リンクなど、同じ項目であると確認できない場合は読み取りだけ許可する。
    pub(crate) version: Option<Version>,
    pub(crate) parent: Option<Version>,
}

fn open(path: &Path, writing: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0);
    options.access_mode(FILE_READ_ATTRIBUTES.0 | if writing { FILE_WRITE_ATTRIBUTES.0 } else { 0 });
    if writing {
        // 照合してから書き終わるまで名前変更や他の書き込みを許可しない。
        options.share_mode(FILE_SHARE_READ.0);
    }
    options.open(path)
}

impl Info {
    pub(crate) fn read(path: &Path) -> io::Result<Self> {
        let file = open(path, false)?;
        let m = file.metadata()?;
        Ok(Self {
            size: m.file_size(),
            attributes: m.file_attributes(),
            times: [m.creation_time(), m.last_write_time(), m.last_access_time()],
            version: Version::inspect(&file).ok(),
            parent: path.parent().and_then(|p| Version::read(p).ok()),
        })
    }

    pub(crate) fn apply(&self, path: &Path, requested: u32) -> io::Result<()> {
        let file = open(path, true)?;
        let now = Version::inspect(&file)?;
        let parent = path.parent().and_then(|p| Version::read(p).ok());
        if self.version != Some(now) || self.parent.is_none() || self.parent != parent {
            return Err(io::Error::other(
                "対象か保存場所が変わりました。プロパティを開き直してください。",
            ));
        }
        let flags = (now.attrs & !(EDITABLE | FILE_ATTRIBUTE_NORMAL.0)) | (requested & EDITABLE);
        // 時刻の0は変更しない指定。画面に出していない属性はそのまま残す。
        let info = FILE_BASIC_INFO {
            FileAttributes: if flags == 0 {
                FILE_ATTRIBUTE_NORMAL.0
            } else {
                flags
            },
            ..Default::default()
        };
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileBasicInfo,
                std::ptr::from_ref(&info).cast(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_only_requested_attributes_and_reject_same_name_replacement() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("試験.txt");
        std::fs::write(&path, b"first")?;
        let before = Info::read(&path)?;
        before.apply(&path, before.attributes | FILE_ATTRIBUTE_HIDDEN.0)?;
        let hidden = Info::read(&path)?;
        assert!(hidden.attributes & FILE_ATTRIBUTE_HIDDEN.0 != 0);
        assert_eq!(before.times[1], hidden.times[1]);
        hidden.apply(&path, before.attributes)?;
        let old = Info::read(&path)?;
        std::fs::rename(&path, dir.path().join("original"))?;
        std::fs::write(&path, b"second")?;
        assert!(old.apply(&path, FILE_ATTRIBUTE_HIDDEN.0).is_err());
        assert_eq!(Info::read(&path)?.attributes & FILE_ATTRIBUTE_HIDDEN.0, 0);
        Ok(())
    }
}
