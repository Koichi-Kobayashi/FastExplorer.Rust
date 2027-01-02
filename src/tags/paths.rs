//! 操作履歴とタグで同じパスの比較規則を使う。
use std::path::{Path, PathBuf};
pub(crate) fn key(path: &Path) -> PathBuf {
    match path.to_str() {
        Some(s) => PathBuf::from(crate::interop::file::upper(s)),
        None => path.to_owned(),
    }
}
