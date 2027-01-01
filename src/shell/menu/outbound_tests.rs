//! 実際の Shell IDataObject を、同じ STA 上の独立した受信側へ渡す。
//! OSの入力やクリップボードは使わない。転送処理と通知を意図的に違える例も含む。
use super::*;
use std::os::windows::io::AsRawHandle;
use windows::{
    Win32::{
        Foundation::{E_FAIL, POINTL},
        Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle},
        System::{
            Ole::{DROPEFFECT_LINK, IDropTarget, IDropTarget_Impl},
            SystemServices::MODIFIERKEYS_FLAGS,
        },
    },
    core::{Ref, implement},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

// SetData成功時だけデータの所有権が移る。テスト用ファイルのパスは送らない。
fn notify(data: &IDataObject, name: PCWSTR, effect: DROPEFFECT) -> Result<()> {
    let id = unsafe { RegisterClipboardFormatW(name) };
    if id == 0 {
        return Err(E_FAIL.into());
    }
    let format = FORMATETC {
        cfFormat: id as u16,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    };
    let mut block = Block::new(&effect.0.to_le_bytes())?;
    let medium = STGMEDIUM {
        tymed: format.tymed,
        u: STGMEDIUM_0 {
            hGlobal: block.0.ok_or(E_FAIL)?,
        },
        ..Default::default()
    };
    unsafe { data.SetData(&format, &medium, true)? };
    block.0 = None;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Copy,
    MoveRequest,
    Optimized,
    MovedWithoutNotice,
    Missing,
    Contradiction,
    InvalidLogical,
    Refuse,
    Cancel,
    Link,
    PartialFailure,
}

#[implement(IDropTarget)]
struct Target {
    action: Action,
    source: [PathBuf; 2],
    folder: PathBuf,
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        _: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.DragOver(keys, point, effect)
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let allowed = unsafe { effect.as_mut() }.ok_or(E_INVALIDARG)?;
        let wanted = match self.action {
            Action::Refuse => DROPEFFECT_NONE,
            Action::Link => DROPEFFECT_LINK,
            Action::Copy => DROPEFFECT_COPY,
            _ => DROPEFFECT_MOVE,
        };
        *allowed &= wanted;
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let effect = unsafe { effect.as_mut() }.ok_or(E_INVALIDARG)?;
        *effect = DROPEFFECT_NONE;
        let data = data.as_ref().ok_or(E_INVALIDARG)?;
        let files = drop_data::Files::read(data).ok_or(E_FAIL)?;
        // Shellが短いパス表記を展開することがある。試験領域の2件だけと照合してから操作する。
        if files.paths().count() != self.source.len() {
            return Err(E_FAIL.into());
        }
        for (path, expected) in files.paths().zip(&self.source) {
            if fs::canonicalize(path)? != fs::canonicalize(expected)? {
                return Err(E_FAIL.into());
            }
        }
        for path in &self.source {
            let to = self.folder.join(path.file_name().ok_or(E_INVALIDARG)?);
            if matches!(self.action, Action::Optimized | Action::MovedWithoutNotice) {
                fs::rename(path, to)?;
                // 受信側が移動した直後、元のパスを別のファイルが占めた状態。
                fs::write(path, b"replacement")?;
            } else {
                fs::copy(path, to)?;
                if self.action == Action::PartialFailure {
                    return Err(E_FAIL.into());
                }
            }
        }
        let (performed, logical, result) = match self.action {
            Action::Copy => (DROPEFFECT_COPY, DROPEFFECT_COPY, DROPEFFECT_COPY),
            Action::MoveRequest => (DROPEFFECT_MOVE, DROPEFFECT_MOVE, DROPEFFECT_MOVE),
            Action::Optimized => (DROPEFFECT_NONE, DROPEFFECT_MOVE, DROPEFFECT_NONE),
            Action::Contradiction => (DROPEFFECT_MOVE, DROPEFFECT_COPY, DROPEFFECT_NONE),
            Action::InvalidLogical => (
                DROPEFFECT_NONE,
                DROPEFFECT_MOVE | DROPEFFECT_COPY,
                DROPEFFECT_NONE,
            ),
            Action::MovedWithoutNotice => {
                *effect = DROPEFFECT_MOVE;
                return Ok(());
            }
            Action::Missing => return Ok(()),
            _ => return Err(E_FAIL.into()),
        };
        notify(data, CFSTR_PERFORMEDDROPEFFECT, performed)?;
        notify(data, CFSTR_LOGICALPERFORMEDDROPEFFECT, logical)?;
        *effect = result;
        Ok(())
    }
}

fn identity(path: &Path) -> Result<(u32, u32, u32)> {
    let file = fs::File::open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)? };
    Ok((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

#[test]
fn outbound_shell_drag_never_deletes_original_or_reused_paths() -> Result<()> {
    unsafe { OleInitialize(None)? };
    let _ole = Apartment;
    // 移動の通知は再読込の判断にだけ使う。通知が不明確でも削除に変えてはならない。
    for (action, allow_move, copied, refresh) in [
        (Action::Copy, true, 2, false),
        (Action::MoveRequest, true, 2, true),
        (Action::Optimized, true, 2, true),
        (Action::MovedWithoutNotice, true, 2, true),
        (Action::Missing, true, 2, false),
        (Action::Contradiction, true, 2, false),
        (Action::InvalidLogical, true, 2, false),
        (Action::Refuse, true, 0, false),
        (Action::Cancel, true, 0, false),
        (Action::Link, true, 0, false),
        (Action::MoveRequest, false, 0, false),
        (Action::PartialFailure, true, 1, false),
    ] {
        let root = tempfile::tempdir()?;
        let from = root.path().join("元");
        let folder = root.path().join("受取先");
        fs::create_dir(&from)?;
        fs::create_dir(&folder)?;
        let paths = [from.join("資料 😀.bin"), from.join("データ.txt")];
        let bytes = [b"a\0b".as_slice(), b"two"];
        fs::write(&paths[0], bytes[0])?;
        fs::write(&paths[1], bytes[1])?;
        let ids = [identity(&paths[0])?, identity(&paths[1])?];
        let receiver: IDropTarget = Target {
            action,
            source: paths.clone(),
            folder: folder.clone(),
        }
        .into();
        let result = Prepared::new(&paths)?.drag_to(allow_move, |data, allowed| {
            assert!(allowed.contains(DROPEFFECT_COPY));
            assert_eq!(allowed.contains(DROPEFFECT_MOVE), allow_move);
            assert!(!allowed.contains(DROPEFFECT_LINK));
            let point = POINTL::default();
            let keys = MODIFIERKEYS_FLAGS::default();
            let mut effect = allowed;
            unsafe {
                receiver.DragEnter(data, keys, point, &mut effect)?;
                effect = allowed;
                receiver.DragOver(keys, point, &mut effect)?;
                if effect == DROPEFFECT_NONE || action == Action::Cancel {
                    receiver.DragLeave()?;
                    return Ok(DROPEFFECT_NONE);
                }
                effect = allowed;
                receiver.Drop(data, keys, point, &mut effect)?;
            }
            Ok(effect)
        });
        if action == Action::PartialFailure {
            assert_eq!(result.unwrap_err().code(), E_FAIL);
        } else {
            assert_eq!(result?, refresh, "{action:?}");
        }
        drop(receiver);
        assert_eq!(fs::read_dir(&from)?.count(), 2, "{action:?}");
        assert_eq!(fs::read_dir(&folder)?.count(), copied, "{action:?}");
        for (i, path) in paths.iter().enumerate() {
            let to = folder.join(path.file_name().unwrap());
            if i < copied {
                assert_eq!(fs::read(&to)?, bytes[i], "{action:?}");
            }
            if matches!(action, Action::Optimized | Action::MovedWithoutNotice) {
                assert_eq!(identity(&to)?, ids[i]);
                assert_ne!(identity(path)?, ids[i]);
                assert_eq!(fs::read(path)?, b"replacement");
            } else {
                assert_eq!(identity(path)?, ids[i]);
                assert_eq!(fs::read(path)?, bytes[i], "{action:?}");
            }
        }
    }
    Ok(())
}
