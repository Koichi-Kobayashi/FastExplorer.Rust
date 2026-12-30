//! WPF版 OneDriveFolders.cs と同じ候補を使う。設定は読むだけで、同期先は変更しない。
use super::*;
use std::{ffi::OsStr, path::Prefix};
use windows::{
    Win32::{
        Globalization::{CSTR_EQUAL, CompareStringOrdinal},
        System::Registry::*,
    },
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
    let mut names = Vec::new();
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
        if account_key(&name) {
            names.push(name);
        }
    }
    // レジストリの列挙順には依存しない。WPF版と同じく環境変数の候補に続けて追加する。
    names.sort_by_cached_key(|name| name.to_ascii_lowercase());
    paths.extend(
        names
            .iter()
            .filter_map(|name| folder(key.0, name, "UserFolder")),
    );
}

fn same_name(a: &OsStr, b: &OsStr) -> bool {
    // 大部分の比較は変換なしで済む。非ASCIIの大小文字だけWindowsの序数比較に任せる。
    a.eq_ignore_ascii_case(b)
        || (!(a.is_ascii() && b.is_ascii())
            && unsafe { CompareStringOrdinal(&wide(a), &wide(b), true) == CSTR_EQUAL })
}

impl Place {
    /// WPF版のOneDriveRoots.Containsと同様に、状態列を同期先とその子孫だけに表示する。
    pub fn contains_cloud_path(&self, path: &Path) -> bool {
        if !self.cloud
            || !path.is_absolute()
            || !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
            || path
                .as_os_str()
                .as_encoded_bytes()
                .windows(2)
                .any(|s| s == b"::")
        {
            return false;
        }
        // 「同期先\..\別フォルダー」も考慮する。通常のパスでは確保もディスク照会もしない。
        let normalized;
        let path = if path.components().any(|c| c == Component::ParentDir) {
            let Ok(full) = std::path::absolute(path) else {
                return false;
            };
            normalized = full;
            normalized.as_path()
        } else {
            path
        };
        let mut parts = path.components();
        self.path.components().all(|root| {
            parts
                .next()
                .is_some_and(|part| same_name(part.as_os_str(), root.as_os_str()))
        })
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
            .any(|p| same_name(p.path.as_os_str(), path.as_os_str()))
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

    #[test]
    fn sync_roots_use_windows_case_and_normalized_component_boundaries() {
        let places = roots(
            vec![
                r"C:\OneDrive - Équipe".into(),
                r"c:\onedrive - équipe\".into(),
                r"D:\".into(),
                r"\\server\share".into(),
            ],
            |_| true,
        );
        assert_eq!(places.len(), 3);
        let team = &places[0];
        assert_eq!(team.label, "OneDrive - Équipe");
        for path in [
            r"C:\OneDrive - Équipe",
            r"c:/OneDrive - équipe/資料",
            r"C:\別\..\OneDrive - équipe\資料",
            r"C:\OneDrive - Équipe\資料\..\写真",
        ] {
            assert!(team.contains_cloud_path(Path::new(path)), "{path}");
        }
        for path in [
            r"C:\OneDrive - ÉquipeBackup",
            r"C:\OneDrive - Équipe\..\別",
            r"C:\OneDrive - Équipe\::{id}",
            r"C:OneDrive - Équipe",
            r"shell:RecycleBinFolder",
            r"tag:資料",
        ] {
            assert!(!team.contains_cloud_path(Path::new(path)), "{path}");
        }
        assert!(places[1].contains_cloud_path(Path::new(r"d:\資料")));
        assert!(!places[2].contains_cloud_path(Path::new(r"\\server\share\資料")));
    }
}
