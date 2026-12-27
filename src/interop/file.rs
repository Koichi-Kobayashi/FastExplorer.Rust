//! WPF と共有するファイルだけに使う。待機とディスク操作は設定スレッドが担当する。
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, LPARAM, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Globalization::{LCMAP_UPPERCASE, LCMapStringEx},
        System::{
            Com::CoCreateGuid,
            Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
        },
    },
    core::{HSTRING, w},
};

pub fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "共通データの形式を確認してください。元のファイルは保護されます",
    )
}

pub fn guid() -> io::Result<String> {
    Ok(format!(
        "{:?}",
        unsafe { CoCreateGuid() }.map_err(io::Error::other)?
    ))
}

// .NET の ToUpperInvariant と同様に、複数文字に展開する大文字変換を避ける。
pub fn upper(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_uppercase();
    }
    let src: Vec<_> = s.encode_utf16().collect();
    let mut dest = vec![0; src.len()];
    let n = unsafe {
        LCMapStringEx(
            w!(""),
            LCMAP_UPPERCASE,
            &src,
            Some(&mut dest),
            None,
            None,
            LPARAM(0),
        )
    };
    if n > 0 {
        String::from_utf16_lossy(&dest[..n as usize])
    } else {
        s.to_ascii_uppercase()
    }
}

pub fn identity(path: &Path) -> io::Result<String> {
    let mut path = std::path::absolute(path)?;
    // .NET は既存の 8.3 短縮名を展開する。初回保存では末尾のファイルはまだない。
    if path.to_string_lossy().contains('~') && !path.starts_with(r"\\?\") {
        let mut buf = vec![0u16; 32768];
        for ancestor in path.ancestors() {
            let n = unsafe {
                windows::Win32::Storage::FileSystem::GetLongPathNameW(
                    &HSTRING::from(ancestor.as_os_str()),
                    Some(&mut buf),
                )
            } as usize;
            if n > 0 && n < buf.len() {
                let mut full =
                    std::path::PathBuf::from(String::from_utf16(&buf[..n]).map_err(|_| invalid())?);
                if let Ok(tail) = path.strip_prefix(ancestor)
                    && !tail.as_os_str().is_empty()
                {
                    full.push(tail);
                }
                path = full;
                break;
            }
        }
    }
    let hash = Sha256::digest(upper(path.to_str().ok_or_else(invalid)?).as_bytes());
    Ok(hex(&hash))
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02X}");
    }
    out
}

pub struct Mutex(HANDLE);
impl Drop for Mutex {
    fn drop(&mut self) {
        // 取得したスレッドで必ず解放する。待機に失敗したハンドルはここには渡さない。
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}
impl Mutex {
    pub fn acquire(name: &str, millis: u32) -> io::Result<Self> {
        let h =
            unsafe { CreateMutexW(None, false, &HSTRING::from(name)) }.map_err(io::Error::other)?;
        match unsafe { WaitForSingleObject(h, millis) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(h)),
            result => {
                let error = if result == WAIT_TIMEOUT {
                    io::Error::new(io::ErrorKind::TimedOut, "他のウィンドウが保存中です")
                } else {
                    io::Error::last_os_error()
                };
                unsafe {
                    let _ = CloseHandle(h);
                }
                Err(error)
            }
        }
    }
}

fn retry<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for delay in [10, 30, 60] {
        match operation() {
            Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) => {
                std::thread::sleep(Duration::from_millis(delay))
            }
            result => return result,
        }
    }
    operation()
}

// WPF の読み込みオプションに合わせる。文字列内の // や ,] はそのまま残す。
fn relaxed(mut bytes: Vec<u8>) -> io::Result<Value> {
    let mut i = 0;
    let mut comma = None;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                comma = None;
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && !matches!(bytes[i], b'\r' | b'\n') {
                    bytes[i] = b' ';
                    i += 1;
                }
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let end = bytes[i + 2..]
                    .windows(2)
                    .position(|p| p == b"*/")
                    .ok_or_else(invalid)?
                    + i
                    + 4;
                bytes[i..end].fill(b' ');
                i = end;
                continue;
            }
            b',' => comma = Some(i),
            b']' | b'}' => {
                if let Some(at) = comma.take() {
                    bytes[at] = b' ';
                }
            }
            c if c.is_ascii_whitespace() => {}
            _ => comma = None,
        }
        i += 1;
    }
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}

pub fn read(path: &Path, empty: Value) -> io::Result<Value> {
    let bytes = match retry(|| fs::read(path)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(empty),
        Err(e) => return Err(e),
    };
    let bytes = bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes);
    let value: Value = serde_json::from_slice(bytes).or_else(|_| relaxed(bytes.to_vec()))?;
    if empty.is_array() && value.is_array() || empty.is_object() && value.is_object() {
        Ok(value)
    } else {
        Err(invalid())
    }
}

pub fn update(
    path: &Path,
    empty: Value,
    edit: impl FnOnce(&mut Value) -> io::Result<()>,
) -> io::Result<Value> {
    let parent = path.parent().ok_or_else(invalid)?;
    fs::create_dir_all(parent)?;
    let _guard = Mutex::acquire(
        &format!(r"Local\FastExplorer.SettingsWrite.{}", identity(path)?),
        2000,
    )?;
    // 前の所有者が途中で終了した場合も、ロックの内側で必ず再読込する。
    let mut current = read(path, empty)?;
    let before = current.clone();
    edit(&mut current)?;
    if before != current {
        let prefix = format!(
            "{}.tmp.{}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            guid()?
        );
        let mut tmp = tempfile::Builder::new()
            .prefix(&prefix)
            .tempfile_in(parent)?;
        serde_json::to_writer_pretty(&mut tmp, &current)?;
        tmp.flush()?;
        tmp.as_file().sync_all()?;
        let tmp = tmp.into_temp_path();
        retry(|| fs::rename(&tmp, path))?;
    }
    Ok(current)
}
