//! 同名フォルダーの簡易比較が打ち切られても、リンクを含む木は Shell に渡さない。
use super::*;
use crate::language::fill;
use std::{io, path::Component};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;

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

pub(super) fn root(source: &Path, target: &Path) -> Result<Folder, String> {
    ancestors(source)?;
    ancestors(target)?;
    let from = Version::read(source).map_err(|e| failure(source, e))?;
    let to = Version::read(target).map_err(|e| failure(target, e))?;
    if from.same_directory(to) {
        return Err(fill("{0} を確認できません。", target.display()));
    }
    Ok(Folder {
        source: source.into(),
        target: target.into(),
        from,
        to,
    })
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

// 512件・150ms は比較画面の予算。実行前は転送元と、対応する転送先だけを確認する。
// ディレクトリを開く直前にも属性を確認し、列挙中は親を移動できないようにする。
pub(super) fn tree(source: &Path, target: &Path, moving: bool) -> Result<(), String> {
    let mut stack = vec![(source.to_owned(), target.to_owned())];
    while let Some((from, to)) = stack.pop() {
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
                inspect_merge_folder(&from, version, false).map_err(|e| failure(&from, e))?;
            }
            Some(crate::journal::guard_directory(&to, expected).map_err(|e| failure(&to, e))?)
        } else {
            None
        };
        for item in fs::read_dir(&from).map_err(|e| failure(&from, e))? {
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
