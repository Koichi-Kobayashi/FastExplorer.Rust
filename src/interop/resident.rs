//! 表示中は制限しない。非表示になる UI スレッドだけが待機枠を所有する。
use super::{
    directory,
    file::{Mutex, hex, identity, invalid},
};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        Security::{GetLengthSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
        System::Threading::{
            CreateEventW, EVENT_MODIFY_STATE, GetCurrentProcess, OpenEventW, OpenProcessToken,
            SetEvent, WaitForSingleObject,
        },
    },
    core::HSTRING,
};

pub(crate) fn scope() -> io::Result<String> {
    scope_in(&directory()?)
}

fn scope_in(directory: &std::path::Path) -> io::Result<String> {
    let folder = identity(&directory.join("window_settings.json"))?;
    unsafe {
        let mut h = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut h).map_err(io::Error::other)?;
        let _token = OwnedHandle::from_raw_handle(h.0);
        // TOKEN_USER 本体の後ろに SID が続く。ポインターと同じアラインメントを確保。
        let mut buf = [0usize; 32];
        let mut len = 0;
        GetTokenInformation(
            h,
            TokenUser,
            Some(buf.as_mut_ptr().cast()),
            size_of_val(&buf) as u32,
            &mut len,
        )
        .map_err(io::Error::other)?;
        let user = &*buf.as_ptr().cast::<TOKEN_USER>();
        let sid = user.User.Sid;
        let bytes = std::slice::from_raw_parts(sid.0.cast::<u8>(), GetLengthSid(sid) as usize);
        Ok(format!(
            r"Local\FastExplorer.Standby.v1.{}.{}",
            hex(bytes),
            folder
        ))
    }
}

pub struct Lease {
    event: OwnedHandle,
    _guard: Mutex,
}
impl Lease {
    pub fn claim() -> io::Result<Self> {
        Self::claim_in(&scope()?)
    }

    fn claim_in(name: &str) -> io::Result<Self> {
        let guard = Mutex::acquire(name, 0)?;
        let h = unsafe {
            CreateEventW(
                None,
                false,
                false,
                &HSTRING::from(format!("{name}.Retire.Rust")),
            )
        }
        .map_err(io::Error::other)?;
        Ok(Self {
            event: unsafe { OwnedHandle::from_raw_handle(h.0) },
            _guard: guard,
        })
    }

    pub fn requested(&self) -> bool {
        unsafe { WaitForSingleObject(HANDLE(self.event.as_raw_handle()), 0) == WAIT_OBJECT_0 }
    }
}

pub fn ready() -> io::Result<()> {
    // 新しい実装で実際に描画できた後だけ、旧実装自身へ終了判断を依頼する。
    ready_in(&scope()?)
}

fn ready_in(scope: &str) -> io::Result<()> {
    let name = format!("{scope}.Retire.WPF");
    let Ok(h) = (unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(name)) }) else {
        return Ok(());
    };
    let _event = unsafe { OwnedHandle::from_raw_handle(h.0) };
    unsafe { SetEvent(h) }.map_err(io::Error::other)
}

pub struct Request {
    pub new_window: bool,
    pub path: Option<std::path::PathBuf>,
}

// 検証ランチャー専用。シェルコマンドや任意の実行ファイルは受け付けない。
pub fn parse(args: Vec<std::ffi::OsString>) -> io::Result<Request> {
    if !(3..=4).contains(&args.len()) || args[0] != "Rust" {
        return Err(invalid());
    }
    let id = args[1].to_str().ok_or_else(invalid)?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let new_window = match args[2].to_str() {
        Some("Open") => false,
        Some("NewWindow") => true,
        _ => return Err(invalid()),
    };
    let path = args.get(3).map(std::path::PathBuf::from);
    if path.as_ref().is_some_and(|p| !p.is_absolute()) {
        return Err(invalid());
    }
    Ok(Request { new_window, path })
}

#[cfg(test)]
mod tests;
