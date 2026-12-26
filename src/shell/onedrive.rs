//! WPF版 OneDriveFolders.cs と同じ候補を使う。設定は読むだけで、同期先は変更しない。
use super::*;
use windows::{
    Win32::System::Registry::*,
    core::{HSTRING, PWSTR},
};

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn account_key(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "personal"
        || lower
            .strip_prefix("business")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
}

fn folder(parent: HKEY, subkey: &str, name: &str) -> Option<PathBuf> {
    // 文字列以外は受け付けず、環境変数を含む値はWindowsに展開させる。
    let mut data = vec![0u16; 32768];
    let mut bytes = size_of_val(data.as_slice()) as u32;
    unsafe {
        RegGetValueW(
            parent,
            &HSTRING::from(subkey),
            &HSTRING::from(name),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
        .ok()
        .ok()?;
    }
    let end = data.iter().position(|&v| v == 0)?;
    Some(OsString::from_wide(&data[..end]).into())
}

fn accounts(paths: &mut Vec<PathBuf>) {
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\OneDrive\\Accounts"),
            None,
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return;
        }
    }
    let key = Key(key);
    for i in 0..256 {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        if unsafe {
            RegEnumKeyExW(
                key.0,
                i,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        }
        .is_err()
        {
            break;
        }
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        if account_key(&name)
            && let Some(path) = folder(key.0, &name, "UserFolder")
        {
            paths.push(path);
        }
    }
}

fn roots(paths: Vec<PathBuf>, exists: impl Fn(&Path) -> bool) -> Vec<Place> {
    let mut places = Vec::<Place>::new();
    for path in paths {
        if !path.is_absolute() {
            continue;
        }
        let Ok(path) = std::path::absolute(path) else {
            continue;
        };
        // ドライブのルートは保ち、末尾に区切りを含む登録も同じ場所として比較する。
        let path: PathBuf = path.components().collect();
        if places
            .iter()
            .any(|p| p.path == path || p.path.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
            || !exists(&path)
        {
            continue;
        }
        let label = path
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("OneDrive"))
            .to_string_lossy()
            .into_owned();
        places.push(Place {
            label,
            path,
            network: false,
            cloud: true,
            capacity: None,
        });
    }
    places
}

pub(super) fn detect() -> Vec<Place> {
    let mut paths = Vec::new();
    for name in ["OneDriveConsumer", "OneDriveCommercial", "OneDrive"] {
        paths.extend(std::env::var_os(name).map(PathBuf::from));
        paths.extend(folder(HKEY_CURRENT_USER, "Environment", name));
    }
    accounts(&mut paths);
    roots(paths, Path::is_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_account_keys_are_used() {
        for name in ["Personal", "personal", "Business1", "BUSINESS12"] {
            assert!(account_key(name));
        }
        for name in ["", "Other", "Business", "Business2-old", "Business３"] {
            assert!(!account_key(name));
        }
    }
    #[test]
    fn accounts_ignore_invalid_unavailable_and_duplicate_paths() {
        let items = roots(
            vec![
                r"C:\OneDrive".into(),
                r"c:\onedrive\".into(),
                r"D:\OneDrive - 会社".into(),
                r"C:\missing".into(),
                "relative".into(),
            ],
            |p| !p.ends_with("missing"),
        );
        assert_eq!(items.len(), 2);
        assert_eq!(items[1].label, "OneDrive - 会社");
        assert!(items.iter().all(|i| i.cloud));
    }
}
