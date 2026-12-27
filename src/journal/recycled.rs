//! ごみ箱は同名の項目を複数保持できる。Windowsから返ったその項目だけを復元し、
//! やり直しでは復元した実体を再確認して、新しいごみ箱の識別子に入れ替える。
use super::*;
use fast_explorer::shell::{self, recycle};

pub struct Recycled {
    pub record: Group,
    pub unrecorded: usize,
    pub failure: Option<String>,
}

fn absent(path: &Path) -> bool {
    matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

fn from_notice(mut step: Step, row: recycle::Row) -> Option<Step> {
    // 完了通知だけでなく、元の場所から無くなったことも確認する。
    let parent = step.from.parent()?;
    if !absent(&step.from) || !parent.as_os_str().eq_ignore_ascii_case(&row.origin) {
        return None;
    }
    step.kind = Kind::Recycled(Arc::new(row));
    Some(step)
}

pub fn recycle_items(paths: Vec<PathBuf>) -> Recycled {
    let mut parents = ParentCache::default();
    let mut prepared = HashMap::new();
    for path in &paths {
        if let Ok(version) = Version::read(path)
            && let Some(step) = parents.prepare(path, path, version)
        {
            prepared.insert(path.clone(), step);
        }
    }
    let saved = Arc::new(prepared);
    let check = saved.clone();
    let mut receipt = shell::Receipt::default();
    let failure = shell::recycle_recorded(
        &paths,
        move |path| {
            check
                .get(path)
                .is_none_or(|step| step.confirmed() && Guards::default().check(step).is_ok())
        },
        &mut receipt,
    )
    .err();

    // Shellの中断前に完了したものも、成功した分だけ取り消せるようにする。
    let mut notices: HashMap<_, _> = receipt.recycled.into_iter().collect();
    let mut record = Vec::new();
    let mut unrecorded = 0;
    for path in paths {
        if let Some(row) = notices.remove(&path)
            && let Some(step) = saved
                .get(&path)
                .cloned()
                .and_then(|step| from_notice(step, row))
        {
            record.push(step);
        } else if absent(&path) {
            unrecorded += 1;
        }
    }
    Recycled {
        record: Arc::new(record),
        unrecorded,
        failure,
    }
}

impl Step {
    fn restore_checked(&self, restore: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        if !absent(&self.from) {
            return Err(io::Error::other(
                "復元先に同名の項目があるか、確認できません",
            ));
        }
        restore()?;
        // 確認画面でキャンセルした場合や、別のファイルが現れた場合も成功に含めない。
        if !self.confirmed() {
            return Err(io::Error::other("復元された項目を確認できません"));
        }
        Ok(())
    }

    fn recycle_again<T>(&self, action: impl FnOnce(Version) -> io::Result<T>) -> io::Result<T> {
        if !self.confirmed() {
            return Err(changed());
        }
        action(self.version)
    }

    pub(super) fn replay_recycle(&self, redo: bool, row: &recycle::Row) -> io::Result<Self> {
        if !redo {
            self.restore_checked(|| {
                recycle::apply(recycle::Command::Restore, &[row])?;
                Ok(())
            })?;
            return Ok(self.clone());
        }
        self.recycle_again(|version| {
            let mut receipt = shell::Receipt::default();
            let result = shell::recycle_recorded(
                std::slice::from_ref(&self.from),
                move |path| Version::read(path).ok() == Some(version),
                &mut receipt,
            );
            if receipt.recycled.len() == 1
                && let Some((source, notice)) = receipt.recycled.pop()
                && source == self.from
                && let Some(next) = from_notice(self.clone(), notice)
            {
                return Ok(next);
            }
            result.map_err(io::Error::other)?;
            Err(io::Error::other("ごみ箱への移動を確認できません"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // テストでは実際のごみ箱や削除APIを使用せず、別名への移動で復元結果を再現する。
    #[test]
    fn restore_conflicts_and_replaced_files_block_recycling() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("資料😀.txt");
        let parked = temp.path().join("保管");
        fs::write(&file, "original")?;
        let step = ParentCache::default()
            .prepare(&file, &file, Version::read(&file)?)
            .unwrap();
        assert!(
            step.restore_checked(|| panic!("同名ファイルを保持"))
                .is_err()
        );
        fs::rename(&file, &parked)?;
        assert!(step.restore_checked(|| Ok(())).is_err());
        step.restore_checked(|| fs::rename(&parked, &file))?;
        step.recycle_again(|expected| {
            assert_eq!(Version::read(&file)?, expected);
            Ok(())
        })?;
        fs::rename(&file, &parked)?;
        assert!(
            step.restore_checked(|| fs::write(&file, "original"))
                .is_err()
        );
        assert!(
            step.recycle_again::<()>(|_| panic!("別の項目に操作しない"))
                .is_err()
        );
        assert_eq!(fs::read_to_string(&file)?, "original");
        assert_eq!(fs::read_to_string(&parked)?, "original");
        Ok(())
    }
}
