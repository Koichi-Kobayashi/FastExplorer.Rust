//! OLEが所有するデータを借りるのは同期コールバックの間だけ。
//! 送信元に問い合わせるのはパスと操作の希望だけで、ファイル内容は読み込まない。
use super::*;
use std::sync::Arc;
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_NONE, ReleaseStgMedium};

fn format(id: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: id,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    }
}

struct Medium(STGMEDIUM);
impl Drop for Medium {
    fn drop(&mut self) {
        unsafe { ReleaseStgMedium(&mut self.0) }
    }
}

// GlobalLockで確保したスライスへの参照を外へ持ち出さない。
fn read<T>(data: &IDataObject, id: u16, parse: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    let medium = Medium(unsafe { data.GetData(&format(id)).ok()? });
    read_medium(medium, parse)
}

fn read_medium<T>(medium: Medium, parse: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    unsafe {
        if medium.0.tymed != TYMED_HGLOBAL.0 as u32 {
            return None;
        }
        let block = medium.0.u.hGlobal;
        let size = GlobalSize(block);
        if !(4..=64 * 1024 * 1024).contains(&size) {
            return None;
        }
        let ptr = GlobalLock(block).cast::<u8>();
        if ptr.is_null() {
            return None;
        }
        let result = parse(std::slice::from_raw_parts(ptr, size));
        let _ = GlobalUnlock(block);
        result
    }
}

pub fn preferred(data: &IDataObject) -> Option<DROPEFFECT> {
    let request = format(preferred_effect().ok()? as u16);
    let Ok(value) = (unsafe { data.GetData(&request) }) else {
        // Shell は希望なしを S_FALSE で返すこともある。is_ok() では S_OK と
        // 区別できないため、明示的に提供を宣言しているのに読めない場合だけ中止する。
        return (unsafe { data.QueryGetData(&request) } != windows::Win32::Foundation::S_OK)
            .then_some(DROPEFFECT_NONE);
    };
    read_medium(Medium(value), |bytes| {
        let effect = DROPEFFECT(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?));
        (effect != DROPEFFECT_NONE).then_some(effect)
    })
}

/// 自分で生成した Shell データに、相手が移動完了を書き込んだか調べる。
/// 最適化移動では通常の戻り値が NONE になる。未通知なら待たずに戻る。
pub(super) fn logical_move(data: &IDataObject) -> bool {
    use windows::Win32::{Foundation::S_OK, System::Ole::DROPEFFECT_MOVE};
    let id = unsafe { RegisterClipboardFormatW(CFSTR_LOGICALPERFORMEDDROPEFFECT) } as u16;
    if id == 0 || unsafe { data.QueryGetData(&format(id)) } != S_OK {
        return false;
    }
    read(data, id, |bytes| {
        Some(bytes.get(..4)? == DROPEFFECT_MOVE.0.to_le_bytes())
    })
    .unwrap_or(false)
}

/// ドラッグ中に使うのは先頭パスだけ。大量の名前の分解は転送ワーカーで行う。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files(Arc<[u16]>);
impl Files {
    pub fn same_payload(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn read(data: &IDataObject) -> Option<Self> {
        read(data, CF_HDROP.0, Self::decode)
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        // DROPFILESの固定長部分は20バイト。WindowsのUnicode形式だけを受け付ける。
        let offset = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
        if offset < 20 || !offset.is_multiple_of(2) || bytes.get(16..20)? == [0; 4] {
            return None;
        }
        let bytes = bytes.get(offset..)?;
        // サイズを検査し、2バイト境界にある部分だけをUTF-16として借りる。
        let (prefix, words, _) = unsafe { bytes.align_to::<u16>() };
        if !prefix.is_empty() || words.first()? == &0 {
            return None;
        }
        let end = words.windows(2).position(|w| w == [0, 0])?;
        Some(Self(Arc::from(&words[..end])))
    }

    pub fn paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.0
            .split(|&x| x == 0)
            .map(|name| PathBuf::from(OsString::from_wide(name)))
    }
}

/// 実際の移動は受信側のIFileOperationが担当する。送信側にも削除を依頼しない。
pub fn own_move(data: &IDataObject) -> Result<()> {
    let id = unsafe { RegisterClipboardFormatW(CFSTR_PERFORMEDDROPEFFECT) };
    if id == 0 {
        return Err(windows::core::Error::from_win32());
    }
    let mut block = Block::new(&DROPEFFECT_NONE.0.to_le_bytes())?;
    let medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 {
            hGlobal: block.0.ok_or(windows::Win32::Foundation::E_FAIL)?,
        },
        ..Default::default()
    };
    // Shellはデータの所有権を受け取る。失敗時だけblockが解放する。
    unsafe { data.SetData(&format(id as u16), &medium, true)? };
    block.0 = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};

    #[test]
    fn hdrop_roundtrips_multiple_long_unicode_paths_without_opening_the_clipboard() -> Result<()> {
        let paths = [
            PathBuf::from(r"C:\作業\元 😀.txt"),
            PathBuf::from(format!(r"D:\{}報告📄.txt", r"長い名前\".repeat(80))),
            PathBuf::from(r"C:\作業\最後"),
        ];
        let bytes = file_drop_bytes(&paths);
        // OLE の読み取り側と Windows の DragQueryFileW の双方で同じ一覧になる。
        let files = Files::decode(&bytes).expect("Unicode DROPFILES");
        assert_eq!(files.paths().collect::<Vec<_>>(), paths);
        assert!(Files::decode(&bytes[..bytes.len() - 2]).is_none());
        let block = Block::new(&bytes)?;
        let handle = HDROP(block.0.unwrap().0);
        // ブロックはこの関数の終了時まで保持し、外部には公開しない。
        assert_eq!(unsafe { read_hdrop(handle) }, paths);
        Ok(())
    }

    #[test]
    fn refuses_truncated_ansi_or_invalid_offset() {
        let mut bytes = [0u8; 32];
        bytes[0] = 20;
        bytes[20] = b'A';
        assert!(Files::decode(&bytes).is_none());
        bytes[16] = 1;
        assert!(Files::decode(&bytes[..23]).is_none());
        assert!(Files::decode(&bytes).is_some());
        bytes[0] = 2;
        assert!(Files::decode(&bytes).is_none());
        bytes[0] = 40;
        assert!(Files::decode(&bytes).is_none());
    }

    #[test]
    fn shell_data_roundtrip_reads_paths_and_never_requests_a_source_delete() -> Result<()> {
        unsafe { OleInitialize(None)? };
        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                unsafe { OleUninitialize() }
            }
        }
        let _ole = Apartment;
        let root = tempfile::tempdir()?;
        let paths = [root.path().join("元😀.txt"), root.path().join("資料.txt")];
        for path in &paths {
            fs::write(path, b"original")?;
        }
        let data = menu::Prepared::new(&paths)?.drag_data()?;
        assert!(
            preferred(&data).is_some(),
            "Shell が希望なしを返しても転送可能"
        );
        let files = Files::read(&data).expect("Shellのファイル形式");
        let read_paths: Vec<_> = files.paths().collect();
        assert_eq!(read_paths.len(), paths.len());
        own_move(&data)?;
        let id = unsafe { RegisterClipboardFormatW(CFSTR_PERFORMEDDROPEFFECT) };
        assert_eq!(
            read(&data, id as u16, |bytes| Some(bytes[..4].to_vec())),
            Some(vec![0; 4])
        );
        for (original, received) in paths.iter().zip(read_paths) {
            assert_eq!(fs::canonicalize(original)?, fs::canonicalize(received)?);
            assert_eq!(fs::read(original)?, b"original");
        }
        Ok(())
    }
}
