//! Shift+Delete 専用。確認に使った項目と親を照合し、開いた実体だけを削除する。
//! ごみ箱や取り消し履歴の Step は作らない。
use super::*;
use fast_explorer::entries::{Entry, extended};
use std::fs;

#[cfg(test)]
mod tests;

struct Target {
    name: OsString,
    directory: bool,
    version: Option<Version>,
}

pub(crate) struct Plan {
    folder: PathBuf,
    parents: Location,
    targets: Vec<Target>,
}

pub(crate) struct Report {
    pub done: usize,
    pub failed: usize,
    pub first_error: Option<(OsString, String)>,
}

impl Plan {
    // 一覧と同じ長いパス表現で開く。名前に末尾の空白やピリオドがあっても別名にしない。
    pub fn capture<'a>(folder: &Path, rows: impl Iterator<Item = &'a Entry>) -> Option<Self> {
        let folder = extended(&std::path::absolute(folder).ok()?);
        let parents = ParentCache::default().capture(&folder)?;
        let mut targets = Vec::new();
        for row in rows {
            // 行の名前は必ず直下の一項目。親、ルート、別のドライブ、代替ストリームは許可しない。
            if Path::new(&row.name).file_name() != Some(row.name.as_os_str())
                || row.name.encode_wide().any(|unit| unit == b':' as u16)
            {
                return None;
            }
            let version = handle(&folder.join(&row.name), false)
                .and_then(|file| Version::inspect_entry(&file, true))
                .ok()
                .filter(|v| {
                    (v.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0) == row.directory
                        && (row.created == 0 || row.created == v.created)
                });
            targets.push(Target {
                name: row.name.clone(),
                directory: row.directory,
                version,
            });
        }
        (!targets.is_empty()).then_some(Self {
            folder,
            parents,
            targets,
        })
    }

    pub fn question(&self) -> (&'static str, String) {
        use crate::language::{fill, tr};
        match self.targets.as_slice() {
            [one] if one.directory => (
                tr("フォルダーの完全削除"),
                fill(
                    "「{0}」とその中の項目を完全に削除しますか？",
                    one.name.to_string_lossy(),
                ),
            ),
            [one] => (
                tr("ファイルの完全削除"),
                fill("「{0}」を完全に削除しますか？", one.name.to_string_lossy()),
            ),
            many => (
                tr("項目の完全削除"),
                fill("選択した{0}件の項目を完全に削除しますか？", many.len()),
            ),
        }
    }

    pub fn execute(&self) -> Report {
        // 一覧の全項目は同じ親を持つ。祖先のハンドルはまとめて一度だけ保持する。
        let mut leases = Vec::new();
        let mut report = Report {
            done: 0,
            failed: self.targets.len(),
            first_error: None,
        };
        if let Err(error) = self.parents.guard_folder(&self.folder, &mut leases) {
            report.first_error = Some((self.folder.clone().into_os_string(), error.to_string()));
            return report;
        }
        for target in &self.targets {
            let path = self.folder.join(&target.name);
            match delete_one(&path, target.version) {
                Ok(()) => {
                    report.done += 1;
                    report.failed -= 1;
                }
                Err(e) if report.first_error.is_none() => {
                    report.first_error = Some((target.name.clone(), e.to_string()));
                }
                Err(_) => {}
            }
        }
        report
    }
}

// 読み取り専用の場合でも属性を変更しない。同じ実体を指す別のハードリンクに影響させない。
fn remove(file: &File, attrs: u32) -> io::Result<()> {
    if attrs & FILE_ATTRIBUTE_READONLY.0 == 0 {
        return dispose(file);
    }
    let info = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
            FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0,
        ),
    };
    // ハンドルと固定長の構造体は API が戻るまで有効。非対応のボリュームでは失敗として扱う。
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfoEx,
            std::ptr::from_ref(&info).cast(),
            size_of::<FILE_DISPOSITION_INFO_EX>() as u32,
        )?;
    }
    Ok(())
}

fn delete_one(path: &Path, expected: Option<Version>) -> io::Result<()> {
    let changed = || io::Error::other("削除対象を確認できないか、項目が変更されました");
    let expected = expected.ok_or_else(changed)?;
    let file = handle(path, true)?;
    let current = Version::inspect_entry(&file, true)?;
    let kind = FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_REPARSE_POINT.0;
    if (
        current.volume,
        current.file,
        current.created,
        current.attrs & kind,
    ) != (
        expected.volume,
        expected.file,
        expected.created,
        expected.attrs & kind,
    ) {
        return Err(changed());
    }
    delete_tree(path, file, current.attrs)?;
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(changed()),
    }
}

// 深い階層でもスレッドのスタックを消費しない。親を閉じるのは子の処理が終わった後。
struct Directory {
    file: File,
    attrs: u32,
    children: fs::ReadDir,
}

fn visit(path: &Path, file: File, attrs: u32, stack: &mut Vec<Directory>) -> io::Result<()> {
    if attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 && attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
        stack.push(Directory {
            file,
            attrs,
            children: fs::read_dir(path)?,
        });
        Ok(())
    } else {
        // ジャンクションやシンボリックリンクは子を列挙せず、リンク自体のみ削除する。
        remove(&file, attrs)
    }
}

fn delete_tree(path: &Path, file: File, attrs: u32) -> io::Result<()> {
    let mut stack = Vec::new();
    visit(path, file, attrs, &mut stack)?;
    let mut first_error = None;
    while let Some(dir) = stack.last_mut() {
        let result = match dir.children.next() {
            Some(child) => child.and_then(|child| {
                let path = child.path();
                let file = handle(&path, true)?;
                let attrs = Version::inspect_entry(&file, true)?.attrs;
                visit(&path, file, attrs, &mut stack)
            }),
            None => {
                // 空でなければ Windows が削除を拒否する。パスを使った再試行はしない。
                let result = remove(&dir.file, dir.attrs);
                stack.pop();
                result
            }
        };
        // 一部の子がロック中でも、同じフォルダーの他の項目は処理する。
        if let Err(error) = result {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}
