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
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "JSON のコメントが閉じていません",
                        )
                    })?
                    + i
                    + 4;
                // 解析エラーの行番号を元の JSON と一致させる。
                for byte in &mut bytes[i..end] {
                    if !matches!(*byte, b'\r' | b'\n') {
                        *byte = b' ';
                    }
                }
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
    serde_json::from_slice(&bytes).map_err(|e| {
        // JSON 自体やパスを診断に含めず、壊れた箇所を追えるようにする。
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("JSON 解析エラー（{e}）"),
        )
    })
}

// File.ReadAllText と同様に BOM を判定する。BOM がない場合は UTF-8 のみ。
fn decode(bytes: &[u8]) -> io::Result<std::borrow::Cow<'_, [u8]>> {
    let little = bytes.starts_with(&[0xff, 0xfe]);
    if !little && !bytes.starts_with(&[0xfe, 0xff]) {
        return Ok(bytes
            .strip_prefix(&[0xef, 0xbb, 0xbf])
            .unwrap_or(bytes)
            .into());
    }
    let (pairs, tail) = bytes[2..].as_chunks::<2>();
    if !tail.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "UTF-16 の末尾が不完全です",
        ));
    }
    let units = pairs.iter().map(|&pair| {
        if little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        }
    });
    let text = char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "不正な UTF-16 です"))?;
    Ok(text.into_bytes().into())
}

pub fn read(path: &Path, empty: Value) -> io::Result<Value> {
    let bytes = match retry(|| fs::read(path)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(empty),
        Err(e) => return Err(e),
    };
    let bytes = decode(&bytes)?;
    let value: Value = serde_json::from_slice(&bytes).or_else(|_| relaxed(bytes.into_owned()))?;
    if empty.is_array() && value.is_array() || empty.is_object() && value.is_object() {
        Ok(value)
    } else {
        let expected = if empty.is_array() {
            "配列"
        } else {
            "オブジェクト"
        };
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("JSON のルートには{expected}が必要です"),
        ))
    }
}

fn write_guard(path: &Path) -> io::Result<Mutex> {
    Mutex::acquire(
        &format!(r"Local\FastExplorer.SettingsWrite.{}", identity(path)?),
        2000,
    )
}

#[derive(Debug)]
pub struct Backup {
    pub folder: std::path::PathBuf,
    pub files: Vec<&'static str>,
}

/// 利用者が明示的に依頼したときだけ、ディスク上の共有 JSON を原本のまま退避する。
/// 構文エラーや BOM もそのまま残す。DB、ロックファイル、未保存の下書きは含めない。
pub fn backup(root: &Path) -> io::Result<Option<Backup>> {
    let names = ["window_settings.json", "favorites.json"];
    let _window = write_guard(&root.join(names[0]))?;
    let _favorites = write_guard(&root.join(names[1]))?;
    let mut files = Vec::new();
    let mut directory = None;
    for name in names {
        let mut source = match fs::File::open(root.join(name)) {
            Ok(f) if f.metadata()?.is_file() => f,
            Ok(_) => return Err(invalid()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        // 既存の保存先には一切書き戻さず、途中で失敗したら今回の退避先だけを破棄する。
        let dir = match &directory {
            Some(dir) => dir,
            None => directory.insert(
                tempfile::Builder::new()
                    .prefix("backup-")
                    .tempdir_in(root)?,
            ),
        };
        let mut dest = fs::File::create_new(dir.path().join(name))?;
        io::copy(&mut source, &mut dest)?;
        dest.sync_all()?;
        files.push(name);
    }
    Ok(directory.map(|dir| Backup {
        folder: dir.keep(),
        files,
    }))
}

pub fn update(
    path: &Path,
    empty: Value,
    edit: impl FnOnce(&mut Value) -> io::Result<()>,
) -> io::Result<Value> {
    let parent = path.parent().ok_or_else(invalid)?;
    fs::create_dir_all(parent)?;
    let _guard = write_guard(path)?;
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
