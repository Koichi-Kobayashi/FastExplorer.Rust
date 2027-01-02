//! 通常版と GPUI 版で共有するドライブ・UNC 共有名の比較。
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path};
use windows::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};

pub(crate) fn same_root(source: &Path, destination: &Path) -> bool {
    // ドライブ文字、または UNC のサーバーと共有名までが比較対象。
    // 判定できないときは元の項目を消さない。実際に共有へ接続する必要はない。
    let (Some(Component::Prefix(a)), Some(Component::Prefix(b))) =
        (source.components().next(), destination.components().next())
    else {
        return false;
    };
    if a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) {
        return true;
    }
    if a.as_os_str().is_ascii() && b.as_os_str().is_ascii() {
        return false;
    }
    // Unicode の共有名にも Windows の序数比較を使用する。判定失敗はコピー側に倒す。
    let a: Vec<_> = a.as_os_str().encode_wide().collect();
    let b: Vec<_> = b.as_os_str().encode_wide().collect();
    unsafe { CompareStringOrdinal(&a, &b, true) == CSTR_EQUAL }
}
