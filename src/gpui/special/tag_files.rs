//! タグの登録先と実ファイルは別扱い。読めない項目を別のファイルで代用しない。
use super::*;
use crate::gui::profile::TagTarget;
use crate::journal::{self, ParentCache, TransferSource};
use std::os::windows::fs::MetadataExt;

#[derive(Default)]
pub(super) struct TagFile {
    identity: Option<TransferSource>,
    missing: bool,
    info: Option<Info>,
}

// 名前変更用の判定値だけを保持する。名前は元の一覧と共有する。
struct Info {
    attrs: u32,
    size: u64,
    created: u64,
    modified: u64,
}

impl TagFile {
    pub(super) fn can_rename(&self) -> bool {
        self.identity.is_some() && self.info.is_some()
    }
    pub(super) fn plain_folder(&self) -> bool {
        use windows::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
        };
        self.identity.is_some()
            && self.info.as_ref().is_some_and(|v| {
                v.attrs & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT).0
                    == FILE_ATTRIBUTE_DIRECTORY.0
            })
    }
}

pub(super) fn inspect(paths: &[PathBuf], cancel: &AtomicBool) -> Arc<Vec<TagFile>> {
    let mut parents = ParentCache::default();
    Arc::new(
        paths
            .iter()
            .take_while(|_| !cancel.load(Ordering::Relaxed))
            .map(|path| {
                if !crate::file_drop::file_path(path) || path.file_name().is_none() {
                    return TagFile::default();
                }
                let identity = TransferSource::capture(path, &mut parents);
                let meta = path.symlink_metadata();
                let missing = meta
                    .as_ref()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
                let info = meta.ok().map(|m| Info {
                    attrs: m.file_attributes(),
                    size: m.file_size(),
                    created: m.creation_time(),
                    modified: m.last_write_time(),
                });
                TagFile {
                    identity,
                    missing,
                    info,
                }
            })
            .collect(),
    )
}

pub(super) fn filtered(files: &[TagFile], visible: &mut Arc<Vec<usize>>) {
    // ごみ箱から戻せるよう、存在しない項目も登録そのものは維持する。
    Arc::make_mut(visible).retain(|&i| files.get(i).is_some_and(|file| !file.missing));
}

// 通常一覧の添字や tag: 仮想パスは Shell に渡さない。絞り込み後の順序を固定する。
pub(in crate::gui) struct TagSelection {
    tab: u64,
    target: TagTarget,
    members: Arc<Vec<PathBuf>>,
    files: Arc<Vec<TagFile>>,
    visible: Arc<Vec<usize>>,
    rows: Vec<usize>,
}

impl Explorer {
    pub(in crate::gui) fn tag_selection(&self) -> Option<TagSelection> {
        if !self.current_special()
            || self.special.prompt.is_some()
            || self.special.selection.rows.is_empty()
        {
            return None;
        }
        let Source::Tag(members) = self.special.source.as_ref()? else {
            return None;
        };
        let key = navigation::tag_key(self.tab().path())?;
        Some(TagSelection {
            tab: self.tab().id,
            target: self.library.borrow().target(key)?,
            members: members.clone(),
            files: self.special.files.clone(),
            visible: self.special.visible.clone(),
            rows: self.special.selection.rows.iter().copied().collect(),
        })
    }
}

impl TagSelection {
    #[cfg(test)]
    pub(in crate::gui) fn test_folder(path: &Path) -> Box<Self> {
        let lib = crate::gui::profile::Library::load(&serde_json::json!({"Tags":{"確認":[path]}}));
        let members = lib.tags["確認"].clone();
        Box::new(Self {
            tab: 1,
            target: lib.target("確認").unwrap(),
            files: inspect(&members, &AtomicBool::new(false)),
            members,
            visible: Arc::new(vec![0]),
            rows: vec![0],
        })
    }
    pub(in crate::gui) fn current(&self, app: &Explorer) -> bool {
        self.tab == app.tab().id
            && app.current_special()
            && app.special.matches_view(&self.visible)
            && self.target.check(&app.library.borrow()).is_ok()
            && self.rows.iter().eq(&app.special.selection.rows)
    }

    pub(in crate::gui) fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.rows
            .iter()
            .filter_map(|&row| self.visible.get(row).and_then(|&i| self.members.get(i)))
    }

    fn single(&self) -> Option<(usize, &PathBuf, &TagFile)> {
        let [row] = self.rows.as_slice() else {
            return None;
        };
        let i = *self.visible.get(*row)?;
        Some((*row, self.members.get(i)?, self.files.get(i)?))
    }

    pub(in crate::gui) fn rename_info(
        &self,
    ) -> Option<(usize, PathBuf, Entry, journal::rename::Hint)> {
        let (row, path, file) = self.single()?;
        let info = file.info.as_ref()?;
        let mut entry = Entry::new(
            path.file_name()?.to_owned(),
            info.attrs,
            info.size,
            info.modified,
        );
        entry.created = info.created;
        let hint = journal::rename::Hint::tagged(&entry, file.identity.as_ref()?);
        Some((row, path.clone(), entry, hint))
    }

    pub(in crate::gui) fn paste_target(&self) -> Option<(&PathBuf, &TransferSource)> {
        let (_, path, file) = self.single()?;
        if !file.plain_folder() {
            return None;
        }
        Some((path, file.identity.as_ref()?))
    }

    pub(in crate::gui) fn deletion(&self) -> Result<journal::RecyclePlan, String> {
        let paths: Vec<_> = self.paths().cloned().collect();
        if paths.len() != self.rows.len() {
            return Err(tr("選択内容を確認してください").into());
        }
        let plan = journal::prepare_recycle(paths, || false)?;
        for (&row, path) in self.rows.iter().zip(plan.paths()) {
            let source = self
                .visible
                .get(row)
                .and_then(|&i| self.files.get(i))
                .and_then(|file| file.identity.as_ref());
            if !source.is_some_and(|id| plan.matches_source(path, id)) {
                return Err(tr("一覧または選択が変わったため削除を中止しました").into());
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::profile::Library;
    use std::fs;

    #[test]
    fn deletion_uses_original_indices_and_rejects_recreated_files_before_prompt()
    -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let paths = ["先頭", "選択外", "末尾"].map(|name| dir.path().join(name));
        for path in &paths {
            fs::write(path, b"original")?;
        }
        let lib = Library::load(&serde_json::json!({"Tags":{"確認":paths}}));
        let members = lib.tags["確認"].clone();
        let selection = TagSelection {
            tab: 1,
            target: lib.target("確認").unwrap(),
            files: inspect(&members, &AtomicBool::new(false)),
            members,
            visible: Arc::new(vec![2, 0]),
            rows: vec![0, 1],
        };
        let plan = selection.deletion().unwrap();
        assert_eq!(plan.paths(), &[paths[2].clone(), paths[0].clone()]);
        fs::rename(&paths[0], dir.path().join("退避"))?;
        fs::write(&paths[0], b"replacement")?;
        assert!(selection.deletion().is_err());
        assert_eq!(fs::read(&paths[0])?, b"replacement");
        assert_eq!(fs::read(&paths[1])?, b"original");
        Ok(())
    }
}
