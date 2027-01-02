//! ドラッグ中の事前判定。両方の UI でファイルシステムにアクセスせずに使用する。
use std::{
    os::windows::ffi::OsStrExt,
    path::{Component, Path, Prefix},
};
use windows::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};

// CF_HDROP の文字列をそのまま転送判断に使わない。ドライブ相対、デバイス、
// 親への遡り、代替データストリームを除外し、通常の長いパスは許可する。
pub(crate) fn file_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    if prefix.as_os_str().as_encoded_bytes().contains(&0)
        || !matches!(
            prefix.kind(),
            Prefix::Disk(_)
                | Prefix::VerbatimDisk(_)
                | Prefix::UNC(_, _)
                | Prefix::VerbatimUNC(_, _)
        )
    {
        return false;
    }
    parts.all(|part| match part {
        Component::RootDir => true,
        Component::Normal(name) => !name.as_encoded_bytes().iter().any(|&b| b == 0 || b == b':'),
        _ => false,
    })
}

pub fn same_folder(a: &Path, b: &Path) -> bool {
    if a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) {
        return true;
    }
    // 区切り文字と末尾の \ は Path が処理する。日本語等は UTF-8 に変換せずに比較。
    let mut right = b.components();
    for left in a.components() {
        let Some(next) = right.next() else {
            return false;
        };
        let (x, y) = (left.as_os_str(), next.as_os_str());
        if left == next || x.eq_ignore_ascii_case(y) {
            continue;
        }
        if x.is_ascii() && y.is_ascii() {
            return false;
        }
        let x: Vec<_> = x.encode_wide().collect();
        let y: Vec<_> = y.encode_wide().collect();
        if unsafe { CompareStringOrdinal(&x, &y, true) } != CSTR_EQUAL {
            return false;
        }
    }
    right.next().is_none()
}

pub(crate) fn nested(source: &Path, destination: &Path) -> bool {
    destination.ancestors().any(|dir| same_folder(dir, source))
}

pub fn blocked(path: &Path, destination: &Path) -> bool {
    // 元の場所、自分自身、自分の配下への転送は受け付けない。
    path.parent()
        .is_none_or(|parent| same_folder(parent, destination))
        || nested(path, destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_frontends_reject_unsafe_drop_paths_and_ancestor_aliases() {
        for invalid in [
            r"C:A",
            r"C:\a\..\b",
            r"C:\a:stream",
            r"\\.\PhysicalDrive0",
            "C:\\a\0b",
        ] {
            assert!(!file_path(Path::new(invalid)), "{invalid}");
        }
        for valid in [
            r"C:\A",
            r"\\?\C:\A",
            r"\\host\share\a",
            r"\\?\UNC\host\share\A",
        ] {
            assert!(file_path(Path::new(valid)), "{valid}");
        }
        let src = Path::new(r"C:\Été\資料");
        assert!(blocked(src, Path::new("c:/été/")));
        assert!(blocked(src, Path::new("c:/été/資料/子")));
        assert!(!blocked(src, Path::new("c:/été/資料集")));
    }
}
