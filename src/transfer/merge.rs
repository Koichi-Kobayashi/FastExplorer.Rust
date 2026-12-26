//! 既に同名のフォルダーがあるコピーで、結合する部分だけを展開する。
//! 新しいフォルダーの中は列挙しない。移動は空になった元のフォルダーも
//! 正しく扱う必要があるため、フォルダー単位のままWindowsに渡す。
use crate::journal::Version;
use fast_explorer::shell;
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

// WPF版 TransferConflicts.Discover と同じ探索上限。途中までの結果は採用しない。
const ENTRY_LIMIT: usize = 512;
const TIME_LIMIT: Duration = Duration::from_millis(150);

#[derive(Default)]
pub(super) struct Layout {
    targets: BTreeMap<PathBuf, PathBuf>,
    folders: Vec<(PathBuf, Version)>,
    started: Option<Instant>,
    visited: usize,
}

pub(super) struct Item {
    pub source: PathBuf,
    pub conflict: Option<PathBuf>,
}

pub(super) fn plain_dir(metadata: &fs::Metadata) -> bool {
    metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
}

impl Layout {
    pub(super) fn expand(&mut self, source: &Path, target: &Path) -> Option<Vec<Item>> {
        let start = *self.started.get_or_insert_with(Instant::now);
        let mut stack = vec![(source.to_owned(), target.to_owned())];
        let mut folders = Vec::new();
        let mut leaves = Vec::new();
        let mut targets = BTreeMap::new();
        let mut has_conflict = false;
        while let Some((from, to)) = stack.pop() {
            if self.visited >= ENTRY_LIMIT || start.elapsed() >= TIME_LIMIT {
                return None;
            }
            self.visited += 1;
            folders.push((from.clone(), Version::read(&from).ok()?));
            folders.push((to.clone(), Version::read(&to).ok()?));
            for item in fs::read_dir(&from).ok()? {
                if self.visited >= ENTRY_LIMIT || start.elapsed() >= TIME_LIMIT {
                    return None;
                }
                self.visited += 1;
                let item = item.ok()?;
                let metadata = item.metadata().ok()?;
                if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                    return None;
                }
                let dest = to.join(item.file_name());
                let conflict = match dest.symlink_metadata() {
                    Ok(other) if plain_dir(&metadata) && plain_dir(&other) => {
                        stack.push((item.path(), dest));
                        continue;
                    }
                    Ok(other)
                        if metadata.is_file()
                            && other.is_file()
                            && other.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 =>
                    {
                        has_conflict = true;
                        Some(dest)
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    _ => return None,
                };
                let path = item.path();
                targets.insert(path.clone(), to.clone());
                leaves.push(Item {
                    source: path,
                    conflict,
                });
            }
        }
        // 競合がない場合もフォルダー単位で渡す方がShell本来の動作を保てる。
        if !has_conflict || start.elapsed() >= TIME_LIMIT {
            return None;
        }
        self.folders.extend(folders);
        self.targets.extend(targets);
        Some(leaves)
    }

    fn destination<'a>(&'a self, path: &Path, root: &'a Path) -> &'a Path {
        self.targets.get(path).map_or(root, PathBuf::as_path)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        for (path, expected) in &self.folders {
            if Version::read(path).ok() != Some(*expected) {
                return Err(format!(
                    "確認中にフォルダーが変更されました。{}",
                    path.display()
                ));
            }
        }
        Ok(())
    }

    pub(super) fn transfer(
        &self,
        paths: &[PathBuf],
        root: &Path,
        moving: bool,
        keep_both: bool,
        created: &mut HashSet<OsString>,
    ) -> Result<(), String> {
        if self.targets.is_empty() {
            return shell::transfer_recorded(paths, root, moving, keep_both, created);
        }
        let mut groups = BTreeMap::<&Path, Vec<PathBuf>>::new();
        for path in paths {
            groups
                .entry(self.destination(path, root))
                .or_default()
                .push(path.clone());
        }
        for (folder, group) in groups {
            if folder == root {
                shell::transfer_recorded(&group, root, false, keep_both, created)?;
                continue;
            }
            // 子ファイルを直下の同名ファイルと混同しない。結合先のフォルダーを選ぶ。
            let first = folder
                .strip_prefix(root)
                .ok()
                .and_then(|p| p.iter().next())
                .ok_or_else(|| "結合先を確認できませんでした".to_owned())?;
            let mut nested = HashSet::new();
            let result = shell::transfer_recorded(&group, folder, false, keep_both, &mut nested);
            if !nested.is_empty() {
                created.insert(first.to_owned());
            }
            result?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhausted_budget_leaves_the_entire_folder_to_the_shell() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let from = dir.path().join("元");
        let to = dir.path().join("先");
        fs::create_dir(&from)?;
        fs::create_dir(&to)?;
        fs::write(from.join("同名"), b"one")?;
        fs::write(to.join("同名"), b"two")?;
        for mut layout in [
            Layout {
                visited: ENTRY_LIMIT - 1,
                ..Layout::default()
            },
            Layout {
                started: Some(Instant::now() - TIME_LIMIT),
                ..Layout::default()
            },
        ] {
            assert!(layout.expand(&from, &to).is_none());
            assert!(layout.targets.is_empty() && layout.folders.is_empty());
        }
        Ok(())
    }
}
