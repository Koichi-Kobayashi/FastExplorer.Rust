//! 固定ディスク上の同名フォルダーの組をコピー・移動する。通常の「両方保持」は従来どおり。
//! 結合を選んでから子を確認し、認識できない木を Shell の暗黙の結合へ渡さない。
use super::*;
use crate::{interop::file::upper, journal::guard_directory};

pub(super) struct Plan {
    pub(super) active: bool,
    pub(super) roots: Vec<(PathBuf, PathBuf)>,
    layout: merge::Layout,
    versions: HashMap<PathBuf, Version>,
}

const UNSAFE: &str = "結合する項目を確認できないため中止しました。";
const LIMIT: &str = "結合の確認上限を超えました。小分けに転送してください。";

#[derive(Default)]
struct Batch {
    fresh: Vec<PathBuf>,
    both: Vec<PathBuf>,
    replace: Vec<Replacement>,
}

impl Plan {
    pub(super) fn inspect(
        paths: &[PathBuf],
        folder: &Path,
        conflicts: &[Conflict],
        progress: Arc<shell::TransferProgress>,
    ) -> Option<Self> {
        if paths.is_empty() || paths.len() != conflicts.len() || paths.len() > copies::MAX_ITEMS {
            return None;
        }
        let mut roots = Vec::with_capacity(paths.len());
        let mut unique = HashSet::new();
        for (index, (source, conflict)) in paths.iter().zip(conflicts).enumerate() {
            let target = folder.join(source.file_name()?);
            if progress.cancelled()
                || conflict.index != index
                || conflict.from?.attrs & FILE_ATTRIBUTE_DIRECTORY.0 == 0
                || conflict.to?.attrs & FILE_ATTRIBUTE_DIRECTORY.0 == 0
                || conflict.from?.same_directory(conflict.to?)
                || !merge::local_folder(source)
                || !merge::local_folder(&target)
            {
                return None;
            }
            for path in [source, &target] {
                if !unique.insert(PathBuf::from(upper(path.canonicalize().ok()?.to_str()?))) {
                    return None;
                }
            }
            roots.push((source.clone(), target));
        }
        // 別の組の転送先も含めて親子関係を排除し、同じ木を二度操作しない。
        if unique
            .iter()
            .any(|p| p.ancestors().skip(1).any(|parent| unique.contains(parent)))
        {
            return None;
        }
        Some(Self {
            active: false,
            roots,
            layout: merge::Layout::new(progress),
            versions: HashMap::new(),
        })
    }
    pub(super) fn destination(&self, source: &Path) -> std::result::Result<PathBuf, String> {
        self.layout
            .child_target(source)
            .ok_or_else(|| UNSAFE.into())
    }
    pub(super) fn question(&self, paste: &Paste) -> (&'static str, String, &'static str) {
        let skipped = paste
            .conflicts
            .iter()
            .filter(|row| row.choice == Choice::Skip)
            .count();
        let (verb, summary) = match paste.mode {
            Mode::Mixed { copies, moves } => (
                "続行",
                format!(
                    "{} {} / {} {}",
                    tr("コピー"),
                    crate::language::item_count(copies),
                    tr("移動"),
                    crate::language::item_count(moves)
                ),
            ),
            mode => {
                let verb = if mode == Mode::Move {
                    "移動"
                } else {
                    "コピー"
                };
                (
                    verb,
                    format!(
                        "{} {}",
                        tr(verb),
                        crate::language::item_count(paste.paths.len() - skipped)
                    ),
                )
            }
        };
        let mut description = format!("{}　{}", summary, fill("スキップ {0} 件", skipped));
        if paste.mode != Mode::Copy {
            description.push('\n');
            description.push_str(tr("結合後に空になった移動元のフォルダーだけを整理します。"));
        }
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
            ("フォルダーの結合", description, verb)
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
        check_cancel(&self.layout.progress)?;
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
        self.choosing()
            && self.pending == self.conflicts.len()
            && self.merge.as_ref().is_some_and(|m| !m.active)
    }

    pub(super) fn merging(&self) -> bool {
        self.merge.as_ref().is_some_and(|m| m.active)
    }

    pub(super) fn review_merge(mut self) -> Result {
        check_cancel(&self.progress)?;
        if !self.can_merge() {
            return Err(UNSAFE.into());
        }
        let plan = self.merge.as_mut().ok_or(UNSAFE)?;
        let mut files = Vec::new();
        let mut parents = ParentCache::default();
        for ((source, target), initial) in plan.roots.iter().zip(&self.conflicts) {
            check_cancel(&self.progress)?;
            let identity = TransferSource::capture(source, &mut parents).ok_or(UNSAFE)?;
            if self.sources.get(source).and_then(Option::as_ref) != Some(&identity)
                || Version::read(source).ok() != initial.from
                || Version::read(target).ok() != initial.to
            {
                return Err(UNSAFE.into());
            }
            let Some(children) = plan.layout.expand(source, target) else {
                check_cancel(&self.progress)?;
                return Err(plan.layout.blocked.clone().unwrap_or_else(|| UNSAFE.into()));
            };
            if plan.layout.delegated().len() != 0
                || files.len().saturating_add(children.len()) > copies::MAX_ITEMS
            {
                return Err(LIMIT.into());
            }
            files.extend(children);
        }
        if files.is_empty() && self.mode == Mode::Copy {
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
        self.expanded = None;
        self.inspecting = None;
        for file in files {
            check_cancel(&self.progress)?;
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
                if (self.mode.moves(&source, &target) && row.parents.is_none())
                    || !existing.insert(row.to.ok_or(UNSAFE)?)
                {
                    return Err(UNSAFE.into());
                }
                self.conflicts.push(row);
            }
            self.paths.push(source);
        }
        // 最初の件数は親の数。結合後の選択・スキップは子の件数で数え直す。
        if matches!(self.mode, Mode::Mixed { .. }) {
            let moves = self
                .paths
                .iter()
                .filter(|p| self.mode.moves(p, &self.folder))
                .count();
            self.mode = Mode::Mixed {
                moves,
                copies: self.paths.len() - moves,
            };
        }
        plan.layout.validate(self.mode)?;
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
        if self.phase != Phase::Ready || self.pending != 0 {
            return Err(UNSAFE.into());
        }
        let plan = self.merge.filter(|m| m.active).ok_or(UNSAFE)?;
        let mode = self.mode;
        let moving = mode != Mode::Copy;
        plan.layout.validate(mode)?;
        let sources = self.sources;
        let check: shell::SourceCheck = Arc::new(move |path| {
            sources.get(path).is_some_and(|entry| {
                entry.is_some()
                    && TransferSource::capture(path, &mut ParentCache::default()) == *entry
            })
        });
        if plan.roots.iter().any(|(source, _)| !check(source)) {
            return Err(UNSAFE.into());
        }
        for (path, version) in &plan.versions {
            check_cancel(&self.progress)?;
            if Version::read(path).ok() != Some(*version) {
                return Err(UNSAFE.into());
            }
        }
        let mut guards = Guards::default();
        let mut rows = self.conflicts.into_iter().peekable();
        let mut folders = HashSet::from([self.folder.clone()]);
        for (source, target) in &plan.roots {
            folders.insert(target.clone());
            if mode.moves(source, target) {
                folders.insert(source.clone());
                folders.insert(source.parent().ok_or(UNSAFE)?.to_owned());
            }
        }
        let empty_tree = moving && self.paths.is_empty();
        let mut copies = Batch::default();
        let mut moves = Batch::default();
        let total = self.paths.len();
        let mut skipped = 0;
        for (index, path) in self.paths.into_iter().enumerate() {
            check_cancel(&self.progress)?;
            let target = plan.destination(&path)?;
            let moving = mode.moves(&path, &target);
            let batch = if moving { &mut moves } else { &mut copies };
            folders.insert(target.parent().ok_or(UNSAFE)?.to_owned());
            if moving {
                folders.insert(path.parent().ok_or(UNSAFE)?.to_owned());
            }
            if !check(&path) {
                return Err(UNSAFE.into());
            }
            if let Some(row) = rows.next_if(|row| row.index == index) {
                row.check(&path, &target, &mut guards)?;
                match row.choice {
                    Choice::Pending => return Err(UNSAFE.into()),
                    Choice::Skip => skipped += 1,
                    Choice::Both => batch.both.push(path),
                    Choice::Replace => {
                        let proof = row.proof.ok_or(UNSAFE)?;
                        batch.replace.push(
                            proof
                                .lock(&path, &target, moving)
                                .map_err(|e| format!("{UNSAFE} {e}"))?,
                        );
                    }
                }
            } else {
                if !matches!(target.symlink_metadata(),Err(e) if e.kind()==ErrorKind::NotFound) {
                    return Err(UNSAFE.into());
                }
                batch.fresh.push(path);
            }
        }
        if rows.next().is_some() || moves.replace.len() + copies.replace.len() != self.replacements
        {
            return Err(UNSAFE.into());
        }
        // 競合照合用の親ハンドルを解放する。送出と整理の直前に共通処理が再度固定する。
        drop(guards);
        if !empty_tree && skipped == total {
            return Ok(Effect::Notice(fill("{0} 件をスキップしました", skipped)));
        }
        // 置換対象を全件ロックし終えてから書き出し、途中失敗でも公開済みの履歴だけ残す。
        let mut done = merge::Completed {
            check_source: Some(check),
            track_moves: moving,
            ..Default::default()
        };
        // 別ドライブへのコピーを先に行う。コピーで失敗した場合は移動に入らない。
        // 途中まで完了した分も操作別に報告し、履歴は全体を一回で戻せるようにする。
        let mut moved_from = None;
        let outcome = (|| {
            for (moving, batch) in [(false, copies), (true, moves)] {
                if moving {
                    moved_from = Some((done.confirmed, done.history.len()));
                }
                for item in batch.replace {
                    check_cancel(&self.progress)?;
                    done.replace(item, &self.folder, &plan.layout.progress)?;
                }
                plan.layout
                    .transfer(&batch.fresh, &self.folder, moving, false, &mut done)?;
                plan.layout
                    .transfer(&batch.both, &self.folder, moving, true, &mut done)?;
            }
            // 元の空フォルダーを子から親の順に整理する。移動中の追加やスキップで
            // 中身が残った階層は維持し、復元できるものだけを履歴へ追加する。
            if moving {
                plan.layout.finish_move(mode, &mut done)?;
            }
            Ok::<(), String>(())
        })();
        // 完了した最上位フォルダーだけを再貼り付けから除外する。
        let mut completed_roots = Vec::new();
        if moving {
            let removed: HashSet<_> = done.removed.iter().map(|step| &step.from).collect();
            for (source, target) in &plan.roots {
                if removed.contains(source) {
                    completed_roots.push(source.clone());
                    done.created
                        .insert(target.file_name().ok_or(UNSAFE)?.to_owned());
                }
            }
        }
        let remaining = moving
            && completed_roots.len()
                < plan
                    .roots
                    .iter()
                    .filter(|(from, to)| mode.moves(from, to))
                    .count();
        if let Some(sequence) = self.sequence
            && !completed_roots.is_empty()
        {
            crate::cut::COMPLETED.mark(sequence, completed_roots, clipboard::clipboard_sequence);
            if mode == Mode::Move
                && !remaining
                && outcome.is_ok()
                && self.excluded == 0
                && skipped == 0
                && done.confirmed == total
            {
                clipboard::complete_cut(sequence);
            }
        }
        // 途中まで成功した場合も履歴を確定する。空の親はファイルの件数に含めない。
        let removed = done.removed.len();
        let (copied, copy_steps) = moved_from.unwrap_or((done.confirmed, done.history.len()));
        done.finish_history();
        let moved = done.confirmed - copied;
        let move_steps = done.history.len().saturating_sub(removed + copy_steps);
        let mut parts = Vec::new();
        if copied > 0 || mode == Mode::Copy {
            parts.push(transfer_note(
                false,
                copied,
                copied.saturating_sub(copy_steps),
            ));
        }
        if moved > 0 || parts.is_empty() {
            parts.push(transfer_note(true, moved, moved.saturating_sub(move_steps)));
        }
        let mut note = parts.join(" / ");
        if removed > 0 {
            note.push_str(" / ");
            note.push_str(&fill("空の移動元フォルダーを {0} 件整理しました", removed));
        }
        if remaining {
            note.push_str(" / ");
            note.push_str(tr("移動元のフォルダーが残っています"));
        }
        append_skipped(&mut note, skipped + self.excluded);
        if let Err(error) = outcome {
            let error = transfer_error(&self.progress, &error);
            if done.confirmed == 0 && removed == 0 && self.progress.cancelled() {
                return Ok(Effect::Notice(error));
            }
            note.push_str(&format!(" / {error}"));
        }
        Ok(Effect::Changed {
            folders,
            record: Arc::new(done.history),
            extra_moves: done.tag_paths,
            note,
            select: Some(After::Transferred(self.folder, done.created)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn assert_selected_folder(select: Option<After>, to: &Path) {
        let Some(After::Transferred(parent, names)) = select else {
            panic!("結合したフォルダーを選択する")
        };
        assert_eq!(names.len(), 1);
        assert_eq!(parent.join(names.iter().next().unwrap()), to);
    }

    // Windows が継承した権限を検証し、Undo 時に同じ権限の親を作り直せる場所を使う。
    fn move_pair() -> io::Result<(tempfile::TempDir, PathBuf, PathBuf)> {
        let root = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        let from = root.path().join("元/資料");
        let to = root.path().join("先/資料");
        for dir in [&from, &to] {
            fs::create_dir_all(dir.join("月別"))?;
        }
        Ok((root, from, to))
    }

    fn batch(paths: &[PathBuf], dest: &Path, moving: bool) -> Box<Paste> {
        let Effect::Ask(Question::Transfer(plan)) =
            Paste::prepare(paths.to_vec(), dest.to_owned(), moving, Origin::Drop).unwrap()
        else {
            panic!("フォルダーの確認が必要です")
        };
        assert!(plan.can_merge());
        let Effect::Ask(Question::Transfer(plan)) = plan.review_merge().unwrap() else {
            panic!("結合前の確認が必要です")
        };
        plan
    }

    fn two_pairs() -> io::Result<(tempfile::TempDir, [PathBuf; 2], PathBuf)> {
        let (root, a, to) = move_pair()?;
        let b = root.path().join("元/画像");
        let dest = to.parent().unwrap().to_owned();
        fs::create_dir_all(b.join("月別"))?;
        fs::create_dir_all(dest.join("画像/月別"))?;
        for source in [&a, &b] {
            fs::write(
                source.join("月別/同名.txt"),
                source.file_name().unwrap().to_string_lossy().as_bytes(),
            )?;
        }
        Ok((root, [a, b], dest))
    }

    #[test]
    #[ignore = "別の固定ドライブに新しい試験専用ディレクトリを作成"]
    fn mixed_folder_merge_preserves_copy_source_and_replays_both_drives() -> io::Result<()> {
        let (_root, local, to) = move_pair()?;
        let dest = to.parent().unwrap();
        let other =
            tempfile::tempdir_in(std::env::var_os("FAST_EXPLORER_TEST_SECOND_VOLUME").unwrap())?;
        assert!(!crate::transfer::same_root(dest, other.path()));
        let remote = other.path().join("画像");
        let out = dest.join("画像");
        for folder in [&remote, &out] {
            fs::create_dir(folder)?;
        }
        fs::write(local.join("月別/移動.txt"), b"move")?;
        fs::write(remote.join("複製.txt"), b"copy")?;
        fs::write(remote.join("同名.txt"), b"new")?;
        fs::write(out.join("同名.txt"), b"old")?;
        let mut plan = batch(&[remote.clone(), local.clone()], dest, true);
        assert_eq!(
            plan.mode,
            Mode::Mixed {
                moves: 1,
                copies: 2
            }
        );
        plan.choose(None, Choice::Skip);
        assert_eq!(
            plan.mode,
            Mode::Mixed {
                moves: 1,
                copies: 1
            }
        );
        assert!(!plan.advance());
        assert!(plan.advance());
        let Effect::Changed {
            record,
            extra_moves,
            note,
            ..
        } = plan.execute().unwrap()
        else {
            panic!()
        };
        assert_eq!(record.len(), 4, "{note}");
        assert!(!local.exists(), "{note}");
        assert_eq!(fs::read(out.join("複製.txt"))?, b"copy");
        assert!(
            extra_moves
                .iter()
                .all(|(from, _)| !from.starts_with(&remote))
        );
        let mut history = crate::journal::History::default();
        history.record(record);
        for redo in [false, true] {
            let report = history.job(redo).unwrap()();
            assert_eq!(report.done.len(), 4, "{}", report.note());
            history.finish(redo, &report);
            assert_eq!(to.join("月別/移動.txt").exists(), redo);
            assert_eq!(local.join("月別/移動.txt").exists(), !redo);
            assert_eq!(out.join("複製.txt").exists(), redo);
            assert_eq!(fs::read(remote.join("複製.txt"))?, b"copy");
            assert_eq!(fs::read(remote.join("同名.txt"))?, b"new");
            assert_eq!(fs::read(out.join("同名.txt"))?, b"old");
        }
        Ok(())
    }

    #[test]
    fn two_roots_share_one_undo_and_redo_including_empty_parents() -> io::Result<()> {
        let (_root, paths, dest) = two_pairs()?;
        let mut plan = batch(&paths, &dest, true);
        assert!(plan.advance());
        let Effect::Changed {
            record,
            select: Some(After::Transferred(_, names)),
            note,
            ..
        } = plan.execute().unwrap()
        else {
            panic!()
        };
        assert_eq!(names.len(), 2, "{note}");
        assert_eq!(record.len(), 6, "{note}");
        let mut history = crate::journal::History::default();
        history.record(record);
        for redo in [false, true] {
            let report = history.job(redo).unwrap()();
            assert_eq!(report.done.len(), 6, "{}", report.note());
            history.finish(redo, &report);
            for path in &paths {
                let name = path.file_name().unwrap();
                let target = dest.join(name).join("月別/同名.txt");
                assert_eq!(path.exists(), !redo);
                assert_eq!(target.exists(), redo);
                assert_eq!(
                    fs::read_to_string(if redo {
                        target
                    } else {
                        path.join("月別/同名.txt")
                    })?,
                    name.to_string_lossy()
                );
            }
        }
        Ok(())
    }

    #[test]
    fn two_roots_keep_independent_choices_and_retry_only_the_skipped_move() -> io::Result<()> {
        for moving in [false, true] {
            let (_root, paths, dest) = two_pairs()?;
            for name in ["資料", "画像"] {
                fs::write(dest.join(name).join("月別/同名.txt"), b"old")?;
            }
            let mut plan = batch(&paths, &dest, moving);
            assert_eq!(plan.pending, 2);
            plan.choose(Some(0), Choice::Replace);
            plan.choose(Some(1), Choice::Skip);
            assert!(!plan.advance());
            assert!(plan.advance());
            let Effect::Changed {
                select: Some(After::Transferred(_, names)),
                note,
                ..
            } = plan.execute().unwrap()
            else {
                panic!()
            };
            assert_eq!(names, HashSet::from(["資料".into()]), "{note}");
            assert_eq!(paths[0].exists(), !moving, "{note}");
            assert!(paths[1].exists());
            let first = dest.join("資料/月別/同名.txt");
            let second = dest.join("画像/月別/同名.txt");
            assert_eq!(fs::read_to_string(&first)?, "資料");
            assert_eq!(fs::read(&second)?, b"old");
            if moving {
                let mut retry = batch(&paths[1..], &dest, true);
                retry.choose(None, Choice::Replace);
                assert!(!retry.advance());
                assert!(retry.advance());
                retry.execute().unwrap();
                assert_eq!(fs::read_to_string(&second)?, "画像");
                assert_eq!(fs::read_to_string(&first)?, "資料");
            }
        }
        Ok(())
    }

    #[test]
    fn cut_resumes_after_partial_cleanup_without_touching_recreated_source() -> io::Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_READ, FILE_SHARE_WRITE,
        };
        let _serial = clipboard::CUT_TEST.lock().unwrap();
        let (_root, paths, dest) = two_pairs()?;
        let seq = 243;
        clipboard::DATA.with_borrow_mut(|d| *d = (paths.to_vec(), true, seq));
        let prepare = || {
            let Ok(Effect::Ask(Question::Transfer(plan))) =
                Paste::read(dest.clone(), Arc::default(), Some(seq))
            else {
                panic!("結合先の比較")
            };
            let Ok(Effect::Ask(Question::Transfer(mut plan))) = plan.review_merge() else {
                panic!("結合の確認")
            };
            assert!(plan.advance());
            plan
        };
        let first = prepare();
        // 逆順の整理で2組目の処理後に、1組目の親だけ共有違反になる。
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(&paths[0])?;
        let Effect::Changed { record, note, .. } = first.execute().unwrap() else {
            panic!()
        };
        drop(held);
        assert_eq!(record.len(), 5, "{note}");
        assert!(paths[0].exists() && !paths[1].exists(), "{note}");
        assert_eq!(clipboard::clipboard_sequence(), seq);
        fs::create_dir(&paths[1])?;
        fs::write(paths[1].join("別件.txt"), b"keep")?;
        let retry = prepare();
        assert_eq!(retry.merge.as_ref().unwrap().roots.len(), 1);
        retry.execute().unwrap();
        assert!(!paths[0].exists());
        assert_eq!(fs::read(paths[1].join("別件.txt"))?, b"keep");
        assert!(clipboard::clipboard_read()?.0.is_empty());
        Ok(())
    }

    #[test]
    fn changed_second_root_aborts_before_first_write() -> io::Result<()> {
        for source in [false, true] {
            let (root, paths, dest) = two_pairs()?;
            let mut plan = batch(&paths, &dest, true);
            assert!(plan.advance());
            let path = if source {
                paths[1].clone()
            } else {
                dest.join("画像")
            };
            fs::rename(&path, root.path().join("退避"))?;
            fs::create_dir_all(path.join("月別"))?;
            assert!(plan.execute().is_err());
            assert!(paths[0].join("月別/同名.txt").exists());
            assert!(!dest.join("資料/月別/同名.txt").exists());
        }
        Ok(())
    }

    fn move_plan(from: &Path, to: &Path) -> Box<Paste> {
        let plan = paste(from, to, true);
        assert!(plan.can_merge());
        let Effect::Ask(Question::Transfer(plan)) = plan.review_merge().unwrap() else {
            panic!("空のフォルダーでも移動前の確認が必要です")
        };
        plan
    }

    #[test]
    fn move_merge_replays_nested_files_and_only_the_removed_parents() -> io::Result<()> {
        for empty in [true, false] {
            let (_root, from, to) = move_pair()?;
            let child = "月別/品質😀.txt";
            fs::write(to.join("既存.txt"), b"keep")?;
            if !empty {
                fs::write(from.join(child), b"move")?;
            }
            let mut plan = move_plan(&from, &to);
            assert_eq!(plan.question().2, "移動");
            assert!(from.is_dir());
            assert!(plan.advance());
            let Effect::Changed {
                record,
                extra_moves,
                note,
                folders,
                select,
            } = plan.execute().unwrap()
            else {
                panic!("結合結果が必要です");
            };
            assert!(!from.try_exists()?, "{note}");
            assert_eq!(record.len(), if empty { 2 } else { 3 }, "{note}");
            assert!(extra_moves.contains(&(from.clone(), to.clone())));
            assert_selected_folder(select, &to);
            assert!(
                folders.contains(from.parent().unwrap()) && folders.contains(to.parent().unwrap())
            );
            let mut history = crate::journal::History::default();
            let count = record.len();
            history.record(record);
            for redo in [false, true] {
                let report = history.job(redo).unwrap()();
                assert_eq!(report.done.len(), count, "{}", report.note());
                history.finish(redo, &report);
                assert_eq!(from.join("月別").is_dir(), !redo);
                assert_eq!(fs::read(to.join("既存.txt"))?, b"keep");
                if !empty {
                    assert_eq!(to.join(child).exists(), redo);
                    assert_eq!(from.join(child).exists(), !redo);
                    assert_eq!(
                        fs::read(if redo {
                            to.join(child)
                        } else {
                            from.join(child)
                        })?,
                        b"move"
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn cancelling_a_merge_also_stops_the_shared_layout_before_changes() -> io::Result<()> {
        let (_root, from, to) = move_pair()?;
        fs::write(from.join("月別/元.txt"), b"original")?;
        fs::write(to.join("既存.txt"), b"keep")?;
        let plan = paste(&from, &to, true);
        plan.progress.cancel();
        assert!(plan.review_merge().is_err());
        let mut plan = move_plan(&from, &to);
        assert!(plan.advance());
        plan.progress.cancel();
        assert!(plan.merge.as_ref().unwrap().layout.check_cancel().is_err());
        assert!(plan.execute().is_err());
        assert_eq!(fs::read(from.join("月別/元.txt"))?, b"original");
        assert_eq!(fs::read(to.join("既存.txt"))?, b"keep");
        assert!(!to.join("月別/元.txt").exists());
        Ok(())
    }

    #[test]
    fn move_merge_preserves_skipped_items_and_does_not_silently_overwrite() -> io::Result<()> {
        let (_root, from, to) = move_pair()?;
        let child = "月別/競合.txt";
        fs::write(from.join(child), b"remain")?;
        fs::write(to.join(child), b"keep")?;
        fs::write(from.join("新規.txt"), b"move")?;
        let mut plan = move_plan(&from, &to);
        assert!(plan.choosing());
        plan.choose(None, Choice::Skip);
        assert!(!plan.advance());
        assert!(plan.advance());
        let Effect::Changed { record, note, .. } = plan.execute().unwrap() else {
            panic!("移動結果が必要です")
        };
        assert!(note.contains("スキップ"), "{note}");
        assert_eq!(record.len(), 1, "{note}");
        assert_eq!(fs::read(to.join("新規.txt"))?, b"move");
        assert_eq!(fs::read(from.join(child))?, b"remain");
        assert_eq!(fs::read(to.join(child))?, b"keep");
        Ok(())
    }

    #[test]
    fn move_merge_maps_renamed_children_before_parents_and_excludes_replacements_from_undo()
    -> io::Result<()> {
        let (_root, from, to) = move_pair()?;
        let name = "月別/両方.txt";
        let replace = "置換.txt";
        for file in [name, replace] {
            fs::write(from.join(file), b"incoming")?;
            fs::write(to.join(file), b"old")?;
        }
        let mut plan = move_plan(&from, &to);
        for i in 0..plan.conflicts.len() {
            let path = &plan.paths[plan.conflicts[i].index];
            let choice = if path.ends_with(name) {
                Choice::Both
            } else {
                Choice::Replace
            };
            plan.choose(Some(i), choice);
        }
        assert!(!plan.advance());
        assert_eq!(plan.replacements, 1);
        assert_eq!(fs::read(to.join(replace))?, b"old");
        assert!(plan.advance());
        let Effect::Changed {
            record,
            extra_moves,
            note,
            ..
        } = plan.execute().unwrap()
        else {
            panic!("移動結果が必要です")
        };
        assert_eq!(fs::read(to.join(replace))?, b"incoming");
        assert_eq!(fs::read(to.join(name))?, b"old");
        assert_eq!(
            record.iter().filter(|s| s.moves_tags()).count(),
            1,
            "{note}"
        );
        assert!(!from.exists(), "{note}");
        let mut lib = crate::gui::profile::Library::load(
            &serde_json::json!({"Tags":{"作業":[from,from.join(name),from.join(replace)]}}),
        );
        assert!(lib.follow_transfer(&record, true, &extra_moves));
        let paths = &lib.tags["作業"];
        assert_eq!(paths[0], to);
        assert_ne!(paths[1], to.join(name));
        assert_eq!(fs::read(&paths[1])?, b"incoming");
        assert_eq!(paths[2], to.join(replace));
        let mut history = crate::journal::History::default();
        history.record(record);
        let report = history.job(false).unwrap()();
        assert_eq!(report.done.len(), 3, "{}", report.note());
        assert!(lib.follow_tag_moves(&report.done, false));
        assert_eq!(lib.tags["作業"][1], from.join(name));
        assert!(!from.join(replace).exists());
        assert_eq!(fs::read(to.join(replace))?, b"incoming");
        Ok(())
    }

    #[test]
    fn cancelled_or_stale_merge_cannot_move_unchanged_siblings() -> io::Result<()> {
        let (_root, from, to) = move_pair()?;
        fs::write(from.join("通常.txt"), b"stay")?;
        let source = from.join("月別/競合.txt");
        let existing = to.join("月別/競合.txt");
        fs::write(&source, b"source")?;
        fs::write(&existing, b"original")?;
        let mut plan = move_plan(&from, &to);
        plan.choose(None, Choice::Replace);
        assert!(!plan.advance());
        assert!(plan.execute().is_err());
        let mut plan = move_plan(&from, &to);
        plan.choose(None, Choice::Replace);
        assert!(!plan.advance());
        assert!(plan.advance());
        fs::write(&existing, b"external modification")?;
        assert!(plan.execute().is_err());
        assert_eq!(fs::read(&existing)?, b"external modification");
        assert_eq!(fs::read(&source)?, b"source");
        assert_eq!(fs::read(from.join("通常.txt"))?, b"stay");
        assert!(!to.join("通常.txt").exists());
        Ok(())
    }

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
            extra_moves,
            ..
        } = plan.execute().unwrap()
        else {
            panic!("コピー完了")
        };
        assert_selected_folder(select, &to);
        assert!(extra_moves.is_empty());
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
        assert!(paste(&from, &to, true).can_merge());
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
            extra_moves,
            note,
            ..
        } = plan.execute().unwrap()
        else {
            panic!("結合結果がありません");
        };
        assert_eq!(record.len(), 1, "{note}");
        assert!(record.iter().all(|step| !step.moves_tags()));
        assert!(extra_moves.is_empty());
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
