//! 固定ディスク上の同名フォルダー1対に限る。通常の「両方保持」は従来どおり。
//! 結合を選んでから子を確認し、認識できない木を Shell の暗黙の結合へ渡さない。
use super::*;
use crate::{interop::file::upper, journal::guard_directory};

pub(super) struct Plan {
    pub(super) active: bool,
    source: PathBuf,
    target: PathBuf,
    layout: merge::Layout,
    versions: HashMap<PathBuf, Version>,
}

const UNSAFE: &str = "結合する項目を確認できないため中止しました。";
const LIMIT: &str = "結合の確認上限を超えました。小分けにコピーしてください。";

impl Plan {
    pub(super) fn inspect(source: &Path, folder: &Path, conflict: &Conflict) -> Option<Self> {
        let target = folder.join(source.file_name()?);
        if conflict.from?.attrs & FILE_ATTRIBUTE_DIRECTORY.0 == 0
            || conflict.to?.attrs & FILE_ATTRIBUTE_DIRECTORY.0 == 0
            || conflict.from?.same_directory(conflict.to?)
            || !merge::local_folder(source)
            || !merge::local_folder(&target)
        {
            return None;
        }
        let a = source.canonicalize().ok()?;
        let b = target.canonicalize().ok()?;
        if nested(&a, &b) || nested(&b, &a) {
            return None;
        }
        Some(Self {
            active: false,
            source: source.to_owned(),
            target,
            layout: Default::default(),
            versions: HashMap::new(),
        })
    }
    pub(super) fn destination(&self, source: &Path) -> std::result::Result<PathBuf, String> {
        Ok(self
            .target
            .join(source.strip_prefix(&self.source).map_err(|_| UNSAFE)?))
    }
    pub(super) fn question(&self, paste: &Paste) -> (&'static str, String, &'static str) {
        let skipped = paste
            .conflicts
            .iter()
            .filter(|row| row.choice == Choice::Skip)
            .count();
        let mut description = format!(
            "{}\n→ {}\n\nコピー {} 件　スキップ {} 件",
            self.source.display(),
            self.target.display(),
            paste.paths.len() - skipped,
            skipped
        );
        if paste.replacements != 0 {
            description.push_str(&format!(
                "\n{}\n{}",
                fill(
                    "同じ名前のファイルが {0} 件あります。上書きしますか？",
                    paste.replacements
                ),
                tr("置換は元に戻せません。")
            ));
            ("ファイルの上書き確認", description, "上書きする")
        } else {
            ("フォルダーの結合", description, "コピー")
        }
    }

    // 同名でない子フォルダーの内容・名前付きストリームも同じ履歴上限で確認する。
    // 列挙中に再解析ポイントへ入れ替わらないよう親を保持する。深すぎる木は受理しない。
    fn check_tree(
        &mut self,
        path: &Path,
        depth: usize,
        items: &mut usize,
        bytes: &mut u64,
    ) -> std::result::Result<(), String> {
        if depth > 128 || *items >= copies::MAX_ITEMS {
            return Err(LIMIT.into());
        }
        let version = Version::read(path).map_err(|_| UNSAFE)?;
        if self.versions.insert(path.to_owned(), version).is_some() {
            return Err(UNSAFE.into());
        }
        *items += 1;
        if version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            let _guard = guard_directory(path, version).map_err(|_| UNSAFE)?;
            let mut names = HashSet::new();
            for child in path.read_dir().map_err(|_| UNSAFE)? {
                let child = child.map_err(|_| UNSAFE)?;
                if !names.insert(upper(child.file_name().to_str().ok_or(UNSAFE)?)) {
                    return Err(UNSAFE.into());
                }
                self.check_tree(&child.path(), depth + 1, items, bytes)?;
            }
        } else {
            let (extra, size) = copies::stream_totals(path).map_err(|_| UNSAFE)?;
            *items = items.saturating_add(extra);
            *bytes = bytes.saturating_add(version.size).saturating_add(size);
            if *items > copies::MAX_ITEMS || *bytes > copies::MAX_BYTES {
                return Err(LIMIT.into());
            }
        }
        Ok(())
    }
}

impl Paste {
    pub(super) fn can_merge(&self) -> bool {
        !self.cut && self.choosing() && self.merge.as_ref().is_some_and(|m| !m.active)
    }

    pub(super) fn merging(&self) -> bool {
        self.merge.as_ref().is_some_and(|m| m.active)
    }

    pub(super) fn review_merge(mut self) -> Result {
        if !self.can_merge() {
            return Err(UNSAFE.into());
        }
        let plan = self.merge.as_mut().ok_or(UNSAFE)?;
        let [initial] = self.conflicts.as_slice() else {
            return Err(UNSAFE.into());
        };
        if Version::read(&plan.source).ok() != initial.from
            || Version::read(&plan.target).ok() != initial.to
        {
            return Err(UNSAFE.into());
        }
        let Some(files) = plan.layout.expand(&plan.source, &plan.target) else {
            return Err(plan.layout.blocked.clone().unwrap_or_else(|| UNSAFE.into()));
        };
        if plan.layout.delegated().len() != 0 {
            return Err(LIMIT.into());
        }
        if files.is_empty() {
            return Ok(Effect::Notice("コピーする項目はありません".into()));
        }
        let mut parents = ParentCache::default();
        let mut destinations = HashSet::new();
        let mut existing = HashSet::new();
        let (mut items, mut bytes) = (0, 0);
        self.paths.clear();
        self.conflicts.clear();
        self.replacements = 0;
        self.picker = None;
        for file in files {
            let source = file.source;
            let target = plan.destination(&source)?;
            if !destinations.insert(upper(target.to_str().ok_or(UNSAFE)?)) {
                return Err(UNSAFE.into());
            }
            let _parents = plan.layout.hold_parents(&source, &target)?;
            plan.check_tree(&source, 0, &mut items, &mut bytes)?;
            let identity = TransferSource::capture(&source, &mut parents).ok_or(UNSAFE)?;
            self.sources.insert(source.clone(), Some(identity));
            if let Some(dest) = file.conflict {
                if dest != target {
                    return Err(UNSAFE.into());
                }
                let row = Conflict::inspect(self.paths.len(), &source, &target, true, &mut parents);
                if !existing.insert(row.to.ok_or(UNSAFE)?) {
                    return Err(UNSAFE.into());
                }
                self.conflicts.push(row);
            }
            self.paths.push(source);
        }
        plan.layout.validate(Mode::Copy)?;
        plan.active = true;
        self.pending = self.conflicts.len();
        self.phase = if self.pending == 0 {
            Phase::Confirm
        } else {
            Phase::Choose
        };
        Ok(Effect::Ask(Question::Transfer(Box::new(self))))
    }

    pub(super) fn execute_merge(self) -> Result {
        if self.cut || self.phase != Phase::Ready || self.pending != 0 {
            return Err(UNSAFE.into());
        }
        let plan = self.merge.filter(|m| m.active).ok_or(UNSAFE)?;
        plan.layout.validate(Mode::Copy)?;
        let sources = self.sources;
        let check: shell::SourceCheck = Arc::new(move |path| {
            sources.get(path).is_some_and(|entry| {
                entry.is_some()
                    && TransferSource::capture(path, &mut ParentCache::default()) == *entry
            })
        });
        if !check(&plan.source)
            || plan
                .versions
                .iter()
                .any(|(path, v)| Version::read(path).ok() != Some(*v))
        {
            return Err(UNSAFE.into());
        }
        let mut guards = Guards::default();
        let mut rows = self.conflicts.into_iter().peekable();
        let mut folders = HashSet::from([self.folder.clone(), plan.target.clone()]);
        let (mut fresh, mut both, mut replace) = (Vec::new(), Vec::new(), Vec::new());
        let mut skipped = 0;
        for (index, path) in self.paths.into_iter().enumerate() {
            let target = plan.destination(&path)?;
            folders.insert(target.parent().ok_or(UNSAFE)?.to_owned());
            if !check(&path) {
                return Err(UNSAFE.into());
            }
            if let Some(row) = rows.next_if(|row| row.index == index) {
                row.check(&path, &target, &mut guards)?;
                match row.choice {
                    Choice::Pending => return Err(UNSAFE.into()),
                    Choice::Skip => skipped += 1,
                    Choice::Both => both.push(path),
                    Choice::Replace => {
                        let proof = row.proof.ok_or(UNSAFE)?;
                        replace.push(
                            proof
                                .lock(&path, &target, false)
                                .map_err(|e| format!("{UNSAFE} {e}"))?,
                        );
                    }
                }
            } else {
                if !matches!(target.symlink_metadata(),Err(e) if e.kind()==ErrorKind::NotFound) {
                    return Err(UNSAFE.into());
                }
                fresh.push(path);
            }
        }
        if rows.next().is_some() || replace.len() != self.replacements {
            return Err(UNSAFE.into());
        }
        if fresh.is_empty() && both.is_empty() && replace.is_empty() {
            return Ok(Effect::Notice(format!("{skipped} 件をスキップしました")));
        }
        // 置換対象を全件ロックし終えてから書き出し、途中失敗でも公開済みの履歴だけ残す。
        let mut done = merge::Completed {
            check_source: Some(check),
            ..Default::default()
        };
        let outcome = (|| {
            for item in replace {
                done.replace(item, &self.folder, &plan.layout.progress)?;
            }
            plan.layout
                .transfer(&fresh, &self.folder, false, false, &mut done)?;
            plan.layout
                .transfer(&both, &self.folder, false, true, &mut done)
        })();
        let mut note = completed(
            "コピー",
            done.confirmed,
            done.confirmed.saturating_sub(done.history.len()),
        );
        if skipped != 0 {
            note.push_str(&format!(" / {skipped} 件スキップ"));
        }
        if let Err(error) = outcome {
            note.push_str(&format!(" / {error}"));
        }
        Ok(Effect::Changed {
            folders,
            record: Arc::new(done.history),
            replaced_moves: Vec::new(),
            note,
            select: (done.confirmed > 0).then_some((plan.target, false)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn pair() -> io::Result<(tempfile::TempDir, PathBuf, PathBuf)> {
        let root = tempfile::tempdir()?;
        let from = root.path().join("元").join("資料");
        let to = root.path().join("コピー先").join("資料");
        for dir in [&from, &to] {
            fs::create_dir_all(dir.join("月別"))?;
        }
        Ok((root, from, to))
    }

    fn paste(from: &Path, to: &Path, cut: bool) -> Box<Paste> {
        let result = Paste::prepare(
            vec![from.to_owned()],
            to.parent().unwrap().to_owned(),
            cut,
            Origin::Drop,
        )
        .unwrap();
        let Effect::Ask(Question::Transfer(plan)) = result else {
            panic!("操作確認が必要です")
        };
        plan
    }

    fn expanded(from: &Path, to: &Path) -> Box<Paste> {
        let plan = paste(from, to, false);
        assert!(plan.can_merge());
        let Effect::Ask(Question::Transfer(plan)) = plan.review_merge().unwrap() else {
            panic!("子の比較または結合の確認が必要です")
        };
        plan
    }

    #[test]
    fn copy_merge_preserves_parents_skips_conflicts_and_replays_just_the_new_files()
    -> io::Result<()> {
        let (_root, from, to) = pair()?;
        let existing = to.join("月別/明細.txt");
        fs::write(&existing, b"existing")?;
        fs::write(from.join("月別/明細.txt"), b"incoming")?;
        fs::write(from.join("月別/追加.txt"), b"new")?;
        let mut plan = expanded(&from, &to);
        assert!(plan.choosing() && !plan.advance());
        plan.choose(None, Choice::Skip);
        assert!(!plan.advance());
        assert!(!to.join("月別/追加.txt").exists());
        assert!(plan.advance());
        let Effect::Changed {
            record,
            select,
            replaced_moves,
            ..
        } = plan.execute().unwrap()
        else {
            panic!("コピー完了")
        };
        assert_eq!(select, Some((to.clone(), false)));
        assert!(replaced_moves.is_empty());
        assert_eq!(record.len(), 1);
        assert!(record.iter().all(|step| !step.moves_tags()));
        let mut history = crate::journal::History::default();
        history.record(record);
        for redo in [false, true] {
            let report = history.job(redo).unwrap()();
            assert_eq!(report.done.len(), 1, "{}", report.note());
            history.finish(redo, &report);
            assert_eq!(to.join("月別/追加.txt").exists(), redo);
            assert_eq!(fs::read(&existing)?, b"existing");
            assert_eq!(fs::read(from.join("月別/明細.txt"))?, b"incoming");
        }
        Ok(())
    }

    #[test]
    fn same_name_copy_requires_confirmation_and_rechecks_unexpected_destinations() -> io::Result<()>
    {
        let (_root, from, to) = pair()?;
        fs::write(from.join("月別/新規.txt"), b"source")?;
        assert!(!paste(&from, &to, true).can_merge());
        let plan = expanded(&from, &to);
        assert!(plan.execute().is_err());
        let mut plan = expanded(&from, &to);
        assert!(plan.advance());
        fs::write(to.join("月別/新規.txt"), b"created during review")?;
        assert!(plan.execute().is_err());
        assert_eq!(
            fs::read(to.join("月別/新規.txt"))?,
            b"created during review"
        );
        assert_eq!(fs::read(from.join("月別/新規.txt"))?, b"source");
        Ok(())
    }

    #[test]
    fn nested_replace_and_keep_both_require_separate_confirmation() -> io::Result<()> {
        let (_root, from, to) = pair()?;
        for name in ["A.txt", "月別/B.txt"] {
            fs::write(from.join(name), b"incoming")?;
            fs::write(to.join(name), b"existing")?;
        }
        let mut plan = expanded(&from, &to);
        for index in 0..plan.conflicts.len() {
            let source = &plan.paths[plan.conflicts[index].index];
            let choice = if source.ends_with("A.txt") {
                Choice::Both
            } else {
                Choice::Replace
            };
            plan.choose(Some(index), choice);
        }
        assert!(!plan.advance());
        assert_eq!(plan.replacements, 1);
        assert_eq!(fs::read(to.join("月別/B.txt"))?, b"existing");
        assert!(plan.advance());
        let Effect::Changed {
            record,
            replaced_moves,
            note,
            ..
        } = plan.execute().unwrap()
        else {
            panic!("結合結果がありません");
        };
        assert_eq!(record.len(), 1, "{note}");
        assert!(record.iter().all(|step| !step.moves_tags()));
        assert!(replaced_moves.is_empty());
        assert_eq!(fs::read(to.join("月別/B.txt"))?, b"incoming");
        assert_eq!(fs::read(to.join("A.txt"))?, b"existing");
        assert_eq!(fs::read(from.join("月別/B.txt"))?, b"incoming");
        assert_eq!(to.read_dir()?.count(), 3);
        Ok(())
    }

    #[test]
    fn merge_rechecks_all_targets_before_overwrite_and_rejects_hard_links() -> io::Result<()> {
        let (_root, from, to) = pair()?;
        for name in ["A.txt", "月別/B.txt"] {
            fs::write(from.join(name), b"source")?;
            fs::write(to.join(name), b"original")?;
        }
        let mut plan = expanded(&from, &to);
        plan.choose(None, Choice::Replace);
        assert_eq!(plan.replacements, 2);
        assert!(!plan.advance());
        assert!(plan.advance());
        fs::write(to.join("月別/B.txt"), b"modified later")?;
        assert!(plan.execute().is_err());
        assert_eq!(fs::read(to.join("A.txt"))?, b"original");
        fs::hard_link(from.join("A.txt"), from.join("link.txt"))?;
        assert!(paste(&from, &to, false).review_merge().is_err());
        Ok(())
    }
}
