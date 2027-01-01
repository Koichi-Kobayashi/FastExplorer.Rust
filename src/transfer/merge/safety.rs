//! 同名フォルダーの簡易比較が打ち切られても、リンクを含む木は Shell に渡さない。
use super::*;
use crate::language::fill;
use std::{io, os::windows::fs::OpenOptionsExt, path::Component};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE,
};

pub(super) fn link_error(path: &Path) -> String {
    fill(
        "リンクを含むフォルダーは結合できません。{0}",
        path.display(),
    )
}

fn failure(path: &Path, error: io::Error) -> String {
    format!(
        "{}（{error}）",
        fill("{0} を確認できません。", path.display())
    )
}

fn attributes(path: &Path) -> io::Result<u32> {
    Ok(path.symlink_metadata()?.file_attributes())
}

fn check(path: &Path, flags: u32) -> Result<bool, String> {
    if flags & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(link_error(path));
    }
    Ok(flags & FILE_ATTRIBUTE_DIRECTORY.0 != 0)
}

fn chain(path: &Path, probe: impl Fn(&Path) -> io::Result<u32>) -> Result<(), String> {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(fill("{0} を確認できません。", path.display()));
    }
    // 子の属性照会自体が親のジャンクションを辿らないように、ルート側から検査。
    for part in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if !check(part, probe(part).map_err(|e| failure(part, e))?)? {
            return Err(fill("{0} を確認できません。", part.display()));
        }
    }
    Ok(())
}

pub(super) fn ancestors(path: &Path) -> Result<(), String> {
    chain(path, attributes)
}

fn pin_directory(path: &Path, expected: Version) -> io::Result<fs::File> {
    // 属性だけを要求するハンドルは共有制限の対象外になり得る。
    // 通過権限も指定して親自身の改名を止める。子への書き込みは許可する。
    let file = fs::File::options()
        .access_mode(FILE_READ_ATTRIBUTES.0 | FILE_TRAVERSE.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .open(path)?;
    if !Version::inspect(&file)?.same_directory(expected) {
        return Err(io::Error::other("結合するフォルダーが入れ替わりました"));
    }
    Ok(file)
}

impl Layout {
    pub(super) fn capture_root(&mut self, source: &Path, target: &Path) -> Result<Folder, String> {
        for path in [source, target] {
            ancestors(path)?;
            // 同じ親を使う項目も、最初に確認した時点の実体に限る。
            for part in path
                .ancestors()
                .skip(1)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                if !self.directories.contains_key(part) {
                    let version = Version::read(part).map_err(|e| failure(part, e))?;
                    self.directories.insert(part.into(), version);
                }
            }
        }
        let from = Version::read(source).map_err(|e| failure(source, e))?;
        let to = Version::read(target).map_err(|e| failure(target, e))?;
        if from.same_directory(to) {
            return Err(fill("{0} を確認できません。", target.display()));
        }
        let root = Folder {
            source: source.into(),
            target: target.into(),
            from,
            to,
        };
        self.remember(&root);
        Ok(root)
    }

    pub(super) fn remember(&mut self, folder: &Folder) {
        self.directories
            .entry(folder.source.clone())
            .or_insert(folder.from);
        self.directories
            .entry(folder.target.clone())
            .or_insert(folder.to);
    }

    pub(super) fn guard_batch(
        &self,
        folder: &Path,
        paths: &[PathBuf],
    ) -> Result<Vec<fs::File>, String> {
        let mut handles = Vec::new();
        if self.directories.is_empty() {
            return Ok(handles);
        }
        let mut held = HashSet::new();
        let mut pin = |path: &Path| -> Result<(), String> {
            if held.contains(path) {
                return Ok(());
            }
            for part in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
                let (saved, version) = self
                    .directories
                    .get_key_value(part)
                    .ok_or_else(|| fill("{0} を確認できません。", part.display()))?;
                if held.insert(saved.as_path()) {
                    // 同じフォルダーなら、先行グループの子の増減で変わる更新日時は問わない。
                    handles.push(pin_directory(part, *version).map_err(|e| failure(part, e))?);
                }
            }
            Ok(())
        };
        pin(folder)?;
        for path in paths {
            if let Some(delegated) = self.delegated.get(path) {
                pin(&delegated.target)?;
            }
            // 移動対象自体はロックしない。Shell に渡す子の親だけを固定する。
            if (self.targets.contains_key(path) || self.delegated.contains_key(path))
                && let Some(parent) = path.parent()
            {
                pin(parent)?;
            }
            // 展開時に見た通常項目が、比較情報の取得前や別グループの処理中に
            // リンクや別種の項目になった場合は、親を固定したまま送出を拒否する。
            if self.targets.contains_key(path) {
                let flags = attributes(path).map_err(|e| failure(path, e))?;
                if check(path, flags)? != self.unchecked.contains_key(path) {
                    return Err(fill("{0} を確認できません。", path.display()));
                }
            }
        }
        Ok(handles)
    }
}

fn target_exists(path: &Path, directory: bool) -> Result<bool, String> {
    match attributes(path) {
        Ok(flags) if check(path, flags)? == directory => Ok(true),
        Ok(_) => Err(fill(
            "ファイルとフォルダーの名前が重なります。{0}",
            path.display(),
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(failure(path, e)),
    }
}

fn target_chain(path: &Path) -> Result<bool, String> {
    for part in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if !target_exists(part, true)? {
            return Ok(false);
        }
    }
    Ok(true)
}

// 未訪問の兄弟をすべてキューに溜めず、現在の枝にある列挙位置とハンドルだけを持つ。
// 子を検査中に親を置き換えられないよう、元と既存の先を深さ優先で保持する。
struct Level {
    from: PathBuf,
    to: PathBuf,
    entries: fs::ReadDir,
    _source: fs::File,
    target: Option<fs::File>,
}

impl Level {
    fn open(from: PathBuf, to: PathBuf, existing: bool, moving: bool) -> Result<Self, String> {
        let version = Version::read(&from).map_err(|e| failure(&from, e))?;
        let source = pin_directory(&from, version).map_err(|e| failure(&from, e))?;
        let target = if existing {
            let expected = Version::read(&to).map_err(|e| failure(&to, e))?;
            if version.same_directory(expected) {
                return Err(fill("{0} を確認できません。", to.display()));
            }
            let target = pin_directory(&to, expected).map_err(|e| failure(&to, e))?;
            if moving {
                crate::journal::check_shell_merge_source(&from, version)
                    .map_err(|e| failure(&from, e))?;
            }
            Some(target)
        } else {
            None
        };
        let entries = fs::read_dir(&from).map_err(|e| failure(&from, e))?;
        Ok(Self {
            from,
            to,
            entries,
            _source: source,
            target,
        })
    }
}

// 探索上限は比較画面だけに適用。実行前は転送元と、対応する転送先だけを確認する。
pub(super) fn tree(
    layout: &Layout,
    source: &Path,
    target: &Path,
    moving: bool,
) -> Result<(), String> {
    layout.check_cancel()?;
    ancestors(source)?;
    let existing = target_chain(target)?;
    let root = Level::open(source.into(), target.into(), existing, moving)?;
    let mut stack = vec![root];
    while let Some(level) = stack.last_mut() {
        layout.check_cancel()?;
        let Some(item) = level.entries.next() else {
            // 検査中に直下の新規コピー先が既存の木に変わっていたら、未検査の結合はしない。
            let Some(level) = stack.pop() else { break };
            if level.target.is_none()
                && stack.last().is_none_or(|parent| parent.target.is_some())
                && target_exists(&level.to, true)?
            {
                return Err(fill("{0} を確認できません。", level.to.display()));
            }
            continue;
        };
        let item = item.map_err(|e| failure(&level.from, e))?;
        let path = item.path();
        let flags = item
            .metadata()
            .map_err(|e| failure(&path, e))?
            .file_attributes();
        let directory = check(&path, flags)?;
        let dest = level.to.join(item.file_name());
        let existing = level.target.is_some() && target_exists(&dest, directory)?;
        if directory {
            stack.push(Level::open(path, dest, existing, moving)?);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_scan_holds_parents_until_leaving_their_children() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let from = temp.path().join("元");
        let to = temp.path().join("先");
        for base in [&from, &to] {
            fs::create_dir_all(base.join("親/子"))?;
        }
        let parent =
            Level::open(from.clone(), to.clone(), true, false).map_err(io::Error::other)?;
        for path in [&from, &to] {
            assert!(fs::rename(path, temp.path().join("別名")).is_err());
        }
        drop(parent);
        fs::rename(&from, temp.path().join("別名"))?;
        fs::rename(temp.path().join("別名"), &from)?;
        let layout = Layout::default();
        fs::write(from.join("親/子/末尾"), b"a")?;
        tree(&layout, &from, &to, false).map_err(io::Error::other)?;
        fs::create_dir(to.join("親/子/末尾"))?;
        let err = tree(&layout, &from, &to, false).unwrap_err();
        assert!(err.contains("末尾"), "{err}");
        fs::rename(&to, temp.path().join("別名"))?;
        Ok(())
    }

    #[test]
    fn merge_stops_at_the_first_reparse_ancestor_before_probing_children() {
        let link = Path::new(r"C:\転送\接合点");
        let child = link.join("子");
        let error = chain(&child, |part| {
            assert_ne!(part, child);
            Ok(FILE_ATTRIBUTE_DIRECTORY.0
                | if part == link {
                    FILE_ATTRIBUTE_REPARSE_POINT.0
                } else {
                    0
                })
        })
        .unwrap_err();
        assert!(error.contains("接合点"));
        assert!(check(link, FILE_ATTRIBUTE_REPARSE_POINT.0).is_err());
        assert!(chain(Path::new(r"C:\元\..\先"), |_| panic!()).is_err());
    }
}
