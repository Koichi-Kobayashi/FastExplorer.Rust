//! 右クリックの非同期準備中に、拡張子だけが書庫のファイルを除外する。
//! 読めない・安全に調べられない場合は、従来どおり展開時の検査に任せる。
use super::*;
use std::{os::windows::fs::OpenOptionsExt, path::Prefix, time::Duration};
use windows::{
    Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_NO_RECALL,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
        GetDriveTypeW,
    },
    core::HSTRING,
};

const MAX_FILES: usize = 16;
const MAX_DEPTH: usize = 32;
const UNAVAILABLE: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0
    | FILE_ATTRIBUTE_OFFLINE.0
    | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;

// UNC、仮想パス、ネットワークドライブを対象にしない。固定ドライブでも途中に
// ジャンクションなどがあれば、そこから先は開かない。確認中の親の差し替えも防ぐ。
fn local_parents(folder: &Path, stop: &impl Fn() -> bool) -> Option<Vec<File>> {
    let std::path::Component::Prefix(prefix) = folder.components().next()? else {
        return None;
    };
    if !matches!(prefix.kind(), Prefix::Disk(_)) || !folder.has_root() {
        return None;
    }
    let mut parts: Vec<_> = folder.ancestors().take(MAX_DEPTH + 1).collect();
    if parts.len() > MAX_DEPTH {
        return None;
    }
    let root = HSTRING::from(parts.pop()?.as_os_str());
    if unsafe { GetDriveTypeW(&root) } != 3 {
        return None;
    }
    let mut parents = Vec::with_capacity(parts.len());
    for part in parts.into_iter().rev() {
        if stop() || validate_name(part.file_name()?.to_str()?).is_err() {
            return None;
        }
        let handle = fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(
                (FILE_FLAG_OPEN_REPARSE_POINT
                    | FILE_FLAG_OPEN_NO_RECALL
                    | FILE_FLAG_BACKUP_SEMANTICS)
                    .0,
            )
            .open(part)
            .ok()?;
        if handle.metadata().ok()?.file_attributes() & UNAVAILABLE != 0 {
            return None;
        }
        parents.push(handle);
    }
    Some(parents)
}

fn matches_header(path: &Path) -> Option<bool> {
    validate_name(path.file_name()?.to_str()?).ok()?;
    let archive = archive_path(path);
    let ext = archive.extension()?;
    let signature: &[u8] = if ext.eq_ignore_ascii_case("zip") {
        // WPF の IsZipFile と同じく、空のZIP・ZIP64も含む共通の接頭辞。
        b"PK"
    } else if ext.eq_ignore_ascii_case("7z") {
        b"7z\xbc\xaf\x27\x1c"
    } else {
        return None;
    };
    // プレースホルダーを読み取りアクセスで開く前に属性だけを確認する。
    // 書き換え中のファイルは検査せず、読み取り中の名前の差し替えも防ぐ。
    let guard = fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL).0)
        .open(path)
        .ok()?;
    let info = guard.metadata().ok()?;
    if !info.is_file() || info.file_attributes() & UNAVAILABLE != 0 {
        return None;
    }
    let mut file = fs::OpenOptions::new()
        .read(true)
        .custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL).0)
        .open(path)
        .ok()?;
    // .001 は 1 バイトでも正しいことがある。後続片を探しにいかない。
    let mut header = [0; 6];
    let len = info.len().min(signature.len() as u64) as usize;
    file.read_exact(&mut header[..len]).ok()?;
    let first_volume = path.extension().is_some_and(|ext| ext == "001");
    Some(
        (len == signature.len() || (first_volume && len > 0))
            && signature.starts_with(&header[..len]),
    )
}

pub(crate) fn invalid_header(paths: &[PathBuf], cancelled: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    let stop = || cancelled() || started.elapsed() >= Duration::from_millis(25);
    if paths.len() > MAX_FILES || stop() {
        return false;
    }
    let Some(folder) = paths.first().and_then(|path| path.parent()) else {
        return false;
    };
    let Some(_parents) = local_parents(folder, &stop) else {
        return false;
    };
    paths
        .iter()
        .take_while(|_| !stop())
        .any(|path| path.parent() == Some(folder) && matches_header(path) == Some(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_empty_zip_seven_and_short_first_volumes() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        for (name, bytes, valid) in [
            ("空.ZIP", &b"PK\x05\x06"[..], true),
            ("通常.zip", b"PK\x03\x04", true),
            ("偽装.zip", b"text and more text padded to 32 bytes", false),
            ("通常.7Z", b"7z\xbc\xaf\x27\x1c", true),
            ("偽装.7z", b"7z-text", false),
            ("短い.zip", b"P", false),
            ("短い.7z", b"7z", false),
            ("短い.zip.001", b"P", true),
            ("短い.7z.001", b"7z\xbc", true),
            ("壊れた.7z.001", b"7z\xbd", false),
            ("壊れた.zip.001", b"X", false),
        ] {
            let path = dir.path().join(name);
            fs::write(&path, bytes)?;
            assert_eq!(matches_header(&path), Some(valid), "{name}");
        }
        Ok(())
    }

    #[test]
    fn unavailable_remote_cancelled_and_large_selections_defer_validation() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("data.zip");
        assert_eq!(matches_header(&path), None);
        fs::write(&path, [0; 64])?;
        assert!(!invalid_header(std::slice::from_ref(&path), || true));
        assert!(!invalid_header(&vec![path; MAX_FILES + 1], || false));
        for folder in [
            r"\\server\share",
            r"\\?\UNC\server\share",
            r"C:relative",
            r"tag:a",
        ] {
            assert!(local_parents(Path::new(folder), &|| false).is_none());
        }
        Ok(())
    }
}
