//! 起動元のメモリ内だけで保持する一度限りの要求。WM_APP に生ポインターを渡さない。
use crate::{
    interop::{file::invalid, resident::scope},
    window_transfer::peer,
};
use std::{
    cell::RefCell,
    ffi::OsString,
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, INVALID_HANDLE_VALUE},
        System::Memory::*,
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    },
    core::HSTRING,
};

const WORDS: usize = 32768;
const BYTES: usize = 2 * WORDS;
thread_local! { static FOLDER:RefCell<Option<PathBuf>>=const {RefCell::new(None)}; }
pub fn take() -> Option<PathBuf> {
    FOLDER.take()
}

fn name(sender: u32, target: u32, id: u64) -> io::Result<HSTRING> {
    Ok(HSTRING::from(format!(
        "{}.Wake.Rust.{sender}.{target}.{id}",
        scope()?
    )))
}

pub fn prepare(hwnd: HWND, path: Option<&Path>) -> io::Result<(OwnedHandle, u64)> {
    let mut target = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut target));
    }
    peer::verify(target)?;
    let id = windows::core::GUID::new()?.to_u128() as u64;
    let name = name(std::process::id(), target, id)?;
    let data: Vec<u16> = path
        .unwrap_or(Path::new(""))
        .as_os_str()
        .encode_wide()
        .collect();
    if data.len() >= WORDS {
        return Err(invalid());
    }
    unsafe {
        let handle = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            None,
            PAGE_READWRITE,
            0,
            BYTES as u32,
            &name,
        )?;
        let owner = OwnedHandle::from_raw_handle(handle.0);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err(invalid());
        }
        let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, BYTES);
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        // 新しい共有領域はゼロ初期化済み。長さと UTF-16 を通知の前に書き終える。
        let start = view.Value.cast::<u16>();
        start.write(data.len() as u16);
        std::ptr::copy_nonoverlapping(data.as_ptr(), start.add(1), data.len());
        UnmapViewOfFile(view)?;
        Ok((owner, id))
    }
}

pub fn accept(sender: u32, id: u64) -> io::Result<()> {
    // 同一セッション、ユーザー、設定ディレクトリ、実行ファイルの送信元に限定する。
    peer::verify(sender)?;
    let name = name(sender, std::process::id(), id)?;
    let mut data = vec![0u16; WORDS];
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ.0, false, &name)?;
        let _file = OwnedHandle::from_raw_handle(h.0);
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, BYTES);
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        // 検証はローカルコピー上で行う。送信側が指定した長さで共有メモリを読み取らない。
        std::ptr::copy_nonoverlapping(view.Value.cast::<u16>(), data.as_mut_ptr(), WORDS);
        UnmapViewOfFile(view)?;
    }
    let words = data.get(1..1 + data[0] as usize).ok_or_else(invalid)?;
    if !words.is_empty() {
        let path = PathBuf::from(OsString::from_wide(words));
        if !path.is_absolute() || words.contains(&0) {
            return Err(invalid());
        }
        FOLDER.set(Some(path));
    }
    Ok(())
}
