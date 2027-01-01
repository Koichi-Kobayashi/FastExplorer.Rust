//! ドラッグ中の事前判定。両方の UI でファイルシステムにアクセスせずに使用する。
use std::path::Path;

pub fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

pub fn blocked(path: &Path, destination: &Path) -> bool {
    // 元の場所、自分自身、自分の配下への転送は受け付けない。
    path.parent()
        .is_none_or(|parent| same_folder(parent, destination))
        || destination.ancestors().any(|dir| same_folder(dir, path))
}
