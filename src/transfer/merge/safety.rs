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

// 探索上限は比較画面だけに適用。実行前は転送元と、対応する転送先だけを確認する。
// ディレクトリを開く直前にも属性を確認し、列挙中は親を移動できないようにする。
pub(super) fn tree(
    layout: &Layout,
    source: &Path,
    target: &Path,
    moving: bool,
) -> Result<(), String> {
    let mut stack = vec![(source.to_owned(), target.to_owned())];
    while let Some((from, to)) = stack.pop() {
        layout.check_cancel()?;
        ancestors(&from)?;
        let version = Version::read(&from).map_err(|e| failure(&from, e))?;
        let _source =
            crate::journal::guard_directory(&from, version).map_err(|e| failure(&from, e))?;
        let existing = target_chain(&to)?;
        let _target = if existing {
            let expected = Version::read(&to).map_err(|e| failure(&to, e))?;
            if version.same_directory(expected) {
                return Err(fill("{0} を確認できません。", to.display()));
            }
            if moving {
                crate::journal::check_shell_merge_source(&from, version)
                    .map_err(|e| failure(&from, e))?;
            }
            Some(crate::journal::guard_directory(&to, expected).map_err(|e| failure(&to, e))?)
        } else {
            None
        };
        for item in fs::read_dir(&from).map_err(|e| failure(&from, e))? {
            layout.check_cancel()?;
            let item = item.map_err(|e| failure(&from, e))?;
            let path = item.path();
            let flags = item
                .metadata()
                .map_err(|e| failure(&path, e))?
                .file_attributes();
            let directory = check(&path, flags)?;
            let dest = to.join(item.file_name());
            if existing {
                target_exists(&dest, directory)?;
            }
            if directory {
                stack.push((path, dest));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
