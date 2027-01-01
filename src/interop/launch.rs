//! 起動要求を検証し、初回描画の成功を同じ設定の WPF 待機窓へ伝える。
use super::{
    directory,
    file::{hex, identity, invalid},
};
use std::{
    io,
    os::windows::io::{FromRawHandle, OwnedHandle},
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        Security::{GetLengthSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
        System::Threading::{
            EVENT_MODIFY_STATE, GetCurrentProcess, OpenEventW, OpenProcessToken, SetEvent,
        },
    },
    core::HSTRING,
};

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

pub fn notify_wpf() -> io::Result<()> {
    ready_in(&scope_in(&directory()?)?)
}

fn ready_in(scope: &str) -> io::Result<()> {
    let name = format!("{scope}.Retire.WPF");
    let Ok(h) = (unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(name)) }) else {
        return Ok(());
    };
    let _event = unsafe { OwnedHandle::from_raw_handle(h.0) };
    unsafe { SetEvent(h) }.map_err(io::Error::other)
}

// 検証ランチャー専用。シェルコマンドや任意の実行ファイルは受け付けない。
pub fn parse(args: Vec<std::ffi::OsString>) -> io::Result<Option<std::path::PathBuf>> {
    if !(3..=4).contains(&args.len()) || args[0] != "Rust" {
        return Err(invalid());
    }
    let id = args[1].to_str().ok_or_else(invalid)?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    // Rust は常に独立起動。旧ランチャーのどちらの指定も受け付ける。
    if !matches!(args[2].to_str(), Some("Open" | "NewWindow")) {
        return Err(invalid());
    }
    let path = args.get(3).map(std::path::PathBuf::from);
    if path.as_ref().is_some_and(|p| !p.is_absolute()) {
        return Err(invalid());
    }
    Ok(path)
}

#[cfg(test)]
mod tests;
