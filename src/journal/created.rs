//! 新規作成のUndoは、作成したときのまま空の項目に限る。
//! フォルダーの中身を列挙して消す処理や、ファイル名だけを頼りにした削除はしない。
use super::*;
use fast_explorer::shell::NewItem;

pub(super) fn changed() -> io::Error {
    io::Error::other("操作後に項目が変更されました")
}

/// 通常のデータ以外があれば対象外にする。小さなバッファに収まらない場合も中止する。
pub(super) fn single_stream(file: &File) -> io::Result<()> {
    let mut buffer = [0u64; 16];
    let ptr = buffer.as_mut_ptr().cast::<FILE_STREAM_INFO>();
    // FILE_STREAM_INFOは末尾に可変長のUTF-16名を持つ。既定の名前の長さを確認してから読む。
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileStreamInfo,
            ptr.cast(),
            size_of_val(&buffer) as u32,
        )?;
        let default_stream = [58u16, 58, 36, 68, 65, 84, 65]; // ::$DATA
        if (*ptr).NextEntryOffset != 0
            || (*ptr).StreamNameLength as usize != size_of_val(&default_stream)
        {
            return Err(changed());
        }
        let name = std::slice::from_raw_parts(
            std::ptr::addr_of!((*ptr).StreamName).cast::<u16>(),
            default_stream.len(),
        );
        if name != default_stream {
            return Err(changed());
        }
    }
    Ok(())
}

fn initial_version(path: &Path, file: Option<File>) -> io::Result<Version> {
    if let Some(file) = file {
        let version = Version::inspect(&file)?;
        if version.size != 0 || version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            return Err(changed());
        }
        single_stream(&file)?;
        Ok(version)
    } else {
        let version = Version::read(path)?;
        inspect_merge_folder(path, version, false)?;
        if std::fs::read_dir(path)?.next().is_some() {
            return Err(changed());
        }
        Ok(version)
    }
}

impl Step {
    // 呼び出し側で既存の親を固定済み。確認後に誰かが途中のフォルダーを
    // 作っていたら、その中へ進まない。新規の親も最後まで同じハンドルで守る。
    pub(crate) fn create_folders(parents: &[PathBuf], leaf: &Path) -> io::Result<Group> {
        let mut held = Vec::new();
        let mut cache = ParentCache::default();
        let mut steps = Vec::new();
        let result = (|| {
            for path in parents.iter().map(PathBuf::as_path).chain([leaf]) {
                let directory = create_directory(path)?;
                let version = Version::inspect(&directory);
                held.push(directory);
                let mut step = cache.prepare(path, path, version?).ok_or_else(changed)?;
                step.kind = Kind::Created;
                steps.push(step);
            }
            Ok(Arc::new(steps))
        })();
        if result.is_err() {
            // 子から先に閉じる。他の操作が追加したファイルや名前付きストリームを
            // 巻き込まないよう、空のままの新規フォルダー以外は残す。
            for directory in held.into_iter().rev() {
                if directory_streams(&directory).is_ok() {
                    let _ = dispose(&directory);
                }
            }
        }
        result
    }

    // Shellの作成自体に成功していれば、履歴を安全に取得できない環境でも操作は成功とする。
    pub fn created(path: &Path, file: Option<File>) -> Group {
        let step = initial_version(path, file)
            .ok()
            .and_then(|version| ParentCache::default().prepare(path, path, version))
            .map(|mut step| {
                step.kind = Kind::Created;
                step
            });
        Arc::new(step.into_iter().collect())
    }

    pub(super) fn replay_creation(&self, redo: bool) -> io::Result<Self> {
        let directory = self.version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
        let mut next = self.clone();
        if redo && directory {
            // 続けて子を再作成するため、別の同名フォルダーを開き直して
            // その ID を子の履歴に引き継いでしまわないようにする。
            let created = create_directory(&self.to)?;
            next.version = Version::inspect(&created)?;
        } else if redo {
            // やり直しは元の名前を厳守。別の同名項目ができた場合は上書きも採番もしない。
            let created = NewItem::TextFile.create_exact(&self.to)?;
            next.version = initial_version(&self.to, created)?;
        } else if directory {
            // 同一IDの空ディレクトリだけを操作できる。最終的な空判定はWindowsに任せる。
            inspect_merge_folder(&self.to, self.version, true)?;
        } else {
            let file = handle(&self.to, true)?;
            if self.version.size != 0 || Version::inspect(&file)? != self.version {
                return Err(changed());
            }
            single_stream(&file)?;
            dispose(&file)?;
        }
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn new_items_survive_changes_and_repeated_undo_uses_the_new_identity() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        for (kind, name) in [(NewItem::Folder, "空😀"), (NewItem::TextFile, "空.txt")] {
            let path = root.path().join(name);
            let group = Step::created(&path, kind.create_exact(&path)?);
            assert_eq!(group.len(), 1);
            let undo = replay(&group, false);
            assert_eq!(undo.done.len(), 1, "{}", undo.note());
            assert!(!path.exists());
            assert!(undo.affected[root.path()].is_empty());
            let redo = replay(&undo.done, true);
            assert_eq!(redo.done.len(), 1, "{}", redo.note());
            assert!(redo.affected[root.path()].contains(std::ffi::OsStr::new(name)));
            let undo = replay(&redo.done, false);
            assert!(!path.exists(), "{}", undo.note());
            fs::write(&path, b"occupied")?;
            assert!(replay(&undo.done, true).done.is_empty());
            assert_eq!(fs::read(path)?, b"occupied");
        }
        Ok(())
    }

    #[test]
    fn redo_rebinds_renames_and_descendants_only_after_verified_creation() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path().join("資料");
        let file = dir.join("仮.txt");
        let target = dir.join("確定.txt");
        let mut history = History::default();
        history.record(Step::created(&dir, NewItem::Folder.create_exact(&dir)?));
        history.record(Step::created(&file, NewItem::TextFile.create_exact(&file)?));
        let rename = ParentCache::default()
            .prepare(&file, &target, Version::read(&file)?)
            .unwrap();
        fs::rename(&file, &target)?;
        history.record(Arc::new(vec![rename]));
        for redo in [false, true, false, true] {
            for _ in 0..3 {
                let job = history.job(redo).unwrap();
                let report = job();
                assert_eq!(report.done.len(), 1, "{}", report.note());
                history.finish(redo, &report);
            }
            assert_eq!(target.is_file(), redo);
            assert_eq!(dir.exists(), redo);
        }
        Ok(())
    }

    #[test]
    fn undo_preserves_added_bytes_children_and_named_streams() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        for (kind, name, detail) in [
            (NewItem::TextFile, "a", "a"),
            (NewItem::TextFile, "file", "file:extra"),
            (NewItem::Folder, "c", "c/child"),
            (NewItem::Folder, "folder", "folder:extra"),
        ] {
            let path = root.path().join(name);
            let extra = root.path().join(detail);
            assert!(extra.starts_with(root.path()));
            let group = Step::created(&path, kind.create_exact(&path)?);
            assert_eq!(group.len(), 1);
            fs::write(&extra, b"keep")?;
            assert!(replay(&group, false).done.is_empty());
            assert_eq!(fs::read(extra)?, b"keep");
        }
        Ok(())
    }
}
