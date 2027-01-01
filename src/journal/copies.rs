//! 新しいコピーを公開する前に、作業場所で内容とファイルIDを記録する。
//! 「元に戻す」で現在の中身を一括検証するまで、子は一つも取り除かない。
pub(super) mod streams;
use super::*;
use fast_explorer::shell;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Read};
use streams::Streams;

// 転送そのものは制限しない。大量のファイルに対して履歴用の追加読み込みや
// 取り消し時に同時に開くハンドルの数が増え過ぎないよう、1操作の予算を決める。
pub(crate) const MAX_ITEMS: usize = 4096;
pub(crate) const MAX_BYTES: u64 = 256 * 1024 * 1024;
pub(crate) const EXTENDED_ITEMS: usize = MAX_ITEMS * 4;
pub(crate) const EXTENDED_BYTES: u64 = MAX_BYTES * 4;

pub(crate) fn stream_totals(path: &Path) -> io::Result<(usize, u64)> {
    let file = handle(path, false)?;
    let version = Version::inspect(&file)?;
    if version.attrs & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0 {
        return Err(changed());
    }
    streams::totals(&file)
}

#[derive(Default)]
pub(crate) struct Budget {
    extended: bool,
    progress: Option<Arc<shell::TransferProgress>>,
    items: usize,
    bytes: u64,
    pub recorded: usize,
    pub unrecorded: usize,
    pub examples: Vec<PathBuf>,
}

impl Budget {
    pub(crate) fn new(extended: bool) -> Self {
        Self {
            extended,
            ..Default::default()
        }
    }

    fn check(&self) -> io::Result<()> {
        if self.progress.as_ref().is_some_and(|p| p.cancelled()) {
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        Ok(())
    }

    fn full(&self, pending: usize) -> bool {
        // 1操作に含まれるすべての木と名前付きストリームで同じ上限を共有する。
        // 未検査の子も予約し、上限が分かった時点でその木の記録を打ち切る。
        let limit = if self.extended {
            EXTENDED_ITEMS
        } else {
            MAX_ITEMS
        };
        self.items + pending >= limit
    }

    pub(crate) fn omit(&mut self, parent: &Path, name: &std::ffi::OsStr) {
        self.unrecorded += 1;
        if self.examples.len() < 3 {
            self.examples.push(parent.join(name));
        }
    }

    fn charge(&mut self, version: Version) -> io::Result<()> {
        self.check()?;
        let bytes = self.bytes.saturating_add(version.size);
        let limit = if self.extended {
            EXTENDED_BYTES
        } else {
            MAX_BYTES
        };
        if self.full(0) || bytes > limit {
            return Err(io::Error::other("コピー履歴の上限を超えています"));
        }
        self.items += 1;
        self.bytes = bytes;
        Ok(())
    }
}

#[derive(Clone)]
struct Entry {
    version: Version,
    hash: Option<[u8; 32]>,
    streams: Streams,
}

pub(super) struct Snapshot(BTreeMap<PathBuf, Entry>, bool);

fn digest(file: &mut File, version: Version) -> io::Result<[u8; 32]> {
    digest_checked(file, version, &|| Ok(()))
}

pub(super) fn digest_checked(
    file: &mut File,
    version: Version,
    check: &impl Fn() -> io::Result<()>,
) -> io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    let mut read = 0u64;
    loop {
        check()?;
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        read += count as u64;
        if read > version.size {
            return Err(changed());
        }
        digest.update(&buffer[..count]);
    }
    if read != version.size {
        return Err(changed());
    }
    Ok(digest.finalize().into())
}

pub(super) fn open(path: &Path, undo: bool) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_READ_DATA.0 | FILE_READ_ATTRIBUTES.0 | if undo { DELETE.0 } else { 0 })
        .custom_flags(
            FILE_FLAG_BACKUP_SEMANTICS.0
                | FILE_FLAG_OPEN_REPARSE_POINT.0
                | FILE_FLAG_SEQUENTIAL_SCAN.0,
        )
        .share_mode(FILE_SHARE_READ.0)
        .open(path)
}

impl Snapshot {
    // 移動前のルートは空の相対パス。すべての子を親より後に処理する。
    fn capture(root: &Path, budget: &mut Budget) -> io::Result<Self> {
        let mut entries = BTreeMap::new();
        let mut pending = vec![root.to_owned()];
        while let Some(path) = pending.pop() {
            budget.check()?;
            let mut file = open(&path, false)?;
            let version = Version::inspect(&file)?;
            budget.charge(version)?;
            if version.attrs & (FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_READONLY.0) != 0 {
                return Err(changed());
            }
            let mut named = Streams::new();
            let hash = if version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
                directory_streams(&file)?;
                for child in fs::read_dir(&path)? {
                    budget.check()?;
                    if budget.full(pending.len()) {
                        return Err(io::Error::other("コピー履歴の上限を超えています"));
                    }
                    pending.push(child?.path());
                }
                None
            } else {
                named = streams::capture(&path, &file, budget, &mut Vec::new())?;
                Some(digest_checked(&mut file, version, &|| budget.check())?)
            };
            let relative = path.strip_prefix(root).map_err(|_| changed())?;
            entries.insert(
                relative.to_owned(),
                Entry {
                    version,
                    hash,
                    streams: named,
                },
            );
        }
        Ok(Self(entries, budget.extended))
    }

    fn root(&self) -> io::Result<Version> {
        self.0
            .get(Path::new(""))
            .map(|entry| entry.version)
            .ok_or_else(changed)
    }

    fn verify_and_remove(&self, root: &Path) -> io::Result<()> {
        let mut locked = Vec::with_capacity(self.0.len());
        let mut budget = Budget::new(self.1);
        for (name, expected) in &self.0 {
            let path = if name.as_os_str().is_empty() {
                root.to_owned()
            } else {
                root.join(name)
            };
            let mut file = open(&path, true)?;
            let current = Version::inspect(&file)?;
            // 記録時と同じ上限で、親・子・ストリームを一緒に検査する。
            // ハンドルを確保できない場合も、全件の検証を終えるまで削除しない。
            budget.charge(current)?;
            let mut holds = Vec::new();
            if let Some(hash) = expected.hash {
                if current != expected.version
                    || streams::capture(&path, &file, &mut budget, &mut holds)? != expected.streams
                    || digest(&mut file, current)? != hash
                {
                    return Err(changed());
                }
            } else {
                if !current.same_directory(expected.version) {
                    return Err(changed());
                }
                directory_streams(&file)?;
                for child in fs::read_dir(&path)? {
                    if !self.0.contains_key(&name.join(child?.file_name())) {
                        return Err(changed());
                    }
                }
            }
            locked.push((file, holds));
        }
        // 名前を再検索せず、検証したハンドルに対して子から処理する。新しい子が
        // 増えた場合も、空でないディレクトリの取り除きはWindowsが拒否する。
        for (file, holds) in locked.into_iter().rev() {
            dispose(&file)?;
            drop(holds);
        }
        Ok(())
    }

    fn same_data(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self.0.iter().all(|(path, saved)| {
                other
                    .0
                    .get(path)
                    .is_some_and(|current| current.hash == saved.hash)
            })
    }

    pub(super) fn rebind_descendants(&self, new: &Self, rebound: &mut HashMap<Version, Version>) {
        for (name, entry) in &self.0 {
            if let Some(next) = new.0.get(name) {
                rebound.insert(entry.version, next.version);
            }
        }
    }
}

// 作業用フォルダーに予期しないデータが残った時は再帰削除しない。
pub(super) struct Stage(pub(super) PathBuf, pub(super) Option<Version>);

impl Stage {
    pub(super) fn create(parent: &Path) -> io::Result<Self> {
        let path = tempfile::Builder::new()
            .prefix(".fe-copy-")
            .tempdir_in(parent)?
            .keep();
        let id = Version::read(&path).ok();
        Ok(Self(path, id))
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        if let Some(id) = self.1 {
            let _ = inspect_merge_folder(&self.0, id, true);
        } else {
            let _ = fs::remove_dir(&self.0);
        }
    }
}

// 同じ親の組を共有するコピーは、親の照合とShellの起動を1回にまとめる。
// 戻り値を元の順に揃え、1件の衝突がほかの項目のやり直しを妨げないようにする。
pub(super) fn redo_batch(steps: &[Step]) -> VecDeque<io::Result<Step>> {
    let Some(first) = steps.first() else {
        return VecDeque::new();
    };
    let count = steps
        .iter()
        .take_while(|step| {
            matches!(step.kind, Kind::Copy(_))
                && first.source.shared(&step.source)
                && first.destination.shared(&step.destination)
        })
        .count();
    let group = &steps[..count];
    let mut guards = Guards::default();
    let mut prepare = || -> io::Result<Stage> {
        guards.check(first)?;
        Stage::create(first.to.parent().ok_or_else(changed)?)
    };
    let stage = match prepare() {
        Ok(stage) => stage,
        Err(e) => {
            return group
                .iter()
                .map(|_| Err(io::Error::other(e.to_string())))
                .collect();
        }
    };
    let mut paths = Vec::with_capacity(count);
    let mut budget = Budget::new(matches!(&first.kind, Kind::Copy(saved) if saved.1));
    let checked: Vec<_> = group
        .iter()
        .map(|step| {
            let Kind::Copy(saved) = &step.kind else {
                return Err(changed());
            };
            if step.to.try_exists()? {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            }
            let source = Snapshot::capture(&step.from, &mut budget)?;
            if !saved.same_data(&source) {
                return Err(changed());
            }
            paths.push(step.from.clone());
            Ok(saved)
        })
        .collect();
    let mut receipt = shell::Receipt::default();
    let error = shell::stage_copies(&paths, &stage.0, &mut receipt).err();
    let mut outputs: HashMap<_, _> = receipt.copies.into_iter().collect();
    group
        .iter()
        .zip(checked)
        .map(|(step, checked)| {
            let saved = checked?;
            let path = outputs.remove(&step.from).ok_or_else(|| {
                error
                    .as_ref()
                    .map_or_else(changed, |msg| io::Error::other(msg.clone()))
            })?;
            step.publish_redo(saved, &path)
        })
        .collect()
}

impl Step {
    pub(super) fn undo_copy(&self, saved: &Snapshot) -> io::Result<Self> {
        saved.verify_and_remove(&self.to)?;
        Ok(self.clone())
    }

    // NTFSでは同じ名前を短時間で使い直すと、公開時に以前の作成日時を引き継ぐ。
    // この瞬間に限り、同じボリューム・ID・更新日時・サイズ・属性を再確認して、
    // ルートの作成日時だけを確定する。本文やストリームは公開前の記録を維持する。
    fn confirm_publication(mut self) -> io::Result<Self> {
        let current = Version::read(&self.to)?;
        if current.publication_key() != self.version.publication_key() {
            return Err(changed());
        }
        if current != self.version {
            let Kind::Copy(snapshot) = &mut self.kind else {
                return Err(changed());
            };
            let root = Arc::get_mut(snapshot)
                .and_then(|s| s.0.get_mut(Path::new("")))
                .ok_or_else(changed)?;
            root.version = current;
            self.version = current;
        }
        Ok(self)
    }

    fn publish_redo(&self, saved: &Snapshot, path: &Path) -> io::Result<Self> {
        // 最終名の再採番はしない。検査中に現れた同名ファイルも上書きしない。
        let snapshot = Snapshot::capture(path, &mut Budget::new(saved.1))?;
        let publish = || -> io::Result<()> {
            if !saved.same_data(&snapshot) {
                return Err(changed());
            }
            shell::move_without_replace(path, &self.to)?;
            Ok(())
        };
        if let Err(e) = publish() {
            let _ = snapshot.verify_and_remove(path);
            return Err(e);
        }
        let mut next = self.clone();
        next.version = snapshot.root()?;
        next.kind = Kind::Copy(Arc::new(snapshot));
        next.confirm_publication()
    }
}

// 「置換」はこの関数に渡さない。再度同名項目ができても上書きせず、別名にする。
// 複数項目を1回のShell操作にまとめ、確定したものだけを結果に追加する。
pub(crate) fn copy_new(
    paths: &[PathBuf],
    parent: &Path,
    requested: Option<&std::ffi::OsStr>,
    budget: &mut Budget,
    history: &mut Vec<Step>,
    published: &mut shell::Receipt,
) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    if let Some(name) = requested {
        shell::validate_name(name.to_str().ok_or("保存する名前を指定してください")?)
            .map_err(|e| e.to_string())?;
    }
    let stage = Stage::create(parent).map_err(|e| e.to_string())?;
    let mut receipt = shell::Receipt {
        progress: published.progress.clone(),
        check_source: published.check_source.clone(),
        ..Default::default()
    };
    let mut result = shell::stage_copies(paths, &stage.0, &mut receipt);
    // 作業場所での名前は選択に使わない。実際に公開した後の名前だけを返す。
    published.submitted += receipt.submitted;
    published.issues.append(receipt.issues);
    let mut parents = ParentCache::default();
    let total = receipt.copies.len();
    budget.progress = published.progress.clone();
    for (done, (source, path)) in receipt.copies.into_iter().enumerate() {
        if let Some(progress) = &budget.progress {
            progress.report(shell::TransferStage::Recording { done, total });
        }
        // Shell が既に完了した分は中止後も公開する。履歴のハッシュ計算だけを
        // 打ち切り、未検証のコピーは「元に戻す」の対象外として報告する。
        let mut publish = || -> io::Result<_> {
            let name = requested.or_else(|| path.file_name()).ok_or_else(changed)?;
            let snapshot = Snapshot::capture(&path, budget).ok();
            let target = parent.join(name);
            let step = snapshot.and_then(|snapshot| {
                let mut step = parents.prepare(&source, &target, snapshot.root().ok()?)?;
                step.kind = Kind::Copy(Arc::new(snapshot));
                Some(step)
            });
            // 普通の名前はUTF-8に変換せずそのまま使う。衝突時だけ拡張子を分ける。
            let published = match shell::move_without_replace(&path, &target) {
                Ok(()) => name.to_owned(),
                Err(_) if target.try_exists()? => {
                    let file = Path::new(name);
                    let (stem, ext) = match (
                        path.is_file(),
                        file.file_stem(),
                        file.extension().and_then(|s| s.to_str()),
                    ) {
                        (true, Some(stem), Some(ext)) => (stem, format!(".{ext}")),
                        _ => (name, String::new()),
                    };
                    shell::publish_unique(&path, parent, stem.into(), &ext)?
                }
                Err(e) => return Err(e.into()),
            };
            Ok((published, step))
        };
        match publish() {
            Ok((name, step)) => {
                if let Some(step) = step.and_then(|mut step| {
                    step.to = parent.join(&name);
                    step.confirm_publication().ok()
                }) {
                    history.push(step);
                    budget.recorded += 1;
                } else {
                    budget.omit(parent, &name);
                }
                published.names.insert(name);
            }
            Err(error) => {
                published.issues.failed += 1;
                result = Err(format!(
                    "コピーを確定できませんでした。{} ({error})",
                    source.display()
                ));
            }
        }
    }
    if fs::read_dir(&stage.0).is_ok_and(|mut files| files.next().is_some()) {
        let pending = format!(
            "一時フォルダーに未確定の項目があります。{}",
            stage.0.display()
        );
        return Err(match result {
            Ok(()) => pending,
            Err(error) => format!("{}  {pending}", crate::language::tr(&error)),
        });
    }
    if result.is_ok() && budget.progress.as_ref().is_some_and(|p| p.cancelled()) {
        return Err("ファイル操作が中断されました。一覧を更新しました".into());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn copy(source: &Path, destination: &Path) -> io::Result<Vec<Step>> {
        let mut history = Vec::new();
        copy_new(
            &[source.into()],
            destination,
            None,
            &mut Budget::default(),
            &mut history,
            &mut shell::Receipt::default(),
        )
        .map_err(io::Error::other)?;
        assert_eq!(history.len(), 1);
        Ok(history)
    }

    #[test]
    fn extended_budget_is_local_to_the_transfer_and_allows_a_single_large_tree() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("確認");
        fs::write(&file, b"1")?;
        let version = Version::inspect(&open(&file, false)?)?;
        // 同じ木を列挙中の見積もりと記録だけを繰り返し、大量の実ファイルは作らない。
        for (extended, items, bytes) in [
            (true, EXTENDED_ITEMS, EXTENDED_BYTES),
            (false, MAX_ITEMS, MAX_BYTES),
        ] {
            let mut budget = Budget::new(extended);
            for remaining in (1..=items).rev() {
                assert!(!budget.full(remaining - 1));
                assert!(budget.full(remaining));
                budget.charge(version)?;
            }
            assert!(budget.charge(version).is_err());
            let mut budget = Budget::new(extended);
            budget.bytes = bytes - 1;
            budget.charge(version)?;
            assert!(budget.charge(version).is_err());
        }
        Ok(())
    }

    #[test]
    #[ignore = "一時フォルダー1個と空ファイル16,383個で拡張履歴の同時照合を検証する"]
    fn extended_tree_holds_every_handle_before_removal_at_real_limit() -> io::Result<()> {
        let parent = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        let tree = parent.path().join("拡張履歴");
        fs::create_dir(&tree)?;
        for n in 1..EXTENDED_ITEMS {
            fs::File::create_new(tree.join(format!("{n:05}.tmp")))?;
        }
        assert!(Snapshot::capture(&tree, &mut Budget::default()).is_err());
        let saved = Snapshot::capture(&tree, &mut Budget::new(true))?;
        assert_eq!(saved.0.len(), EXTENDED_ITEMS);
        // 最後のファイルだけがロックされていても、そこまでの全項目を残す。
        let last = tree.join(format!("{:05}.tmp", EXTENDED_ITEMS - 1));
        let held = open(&last, false)?;
        assert!(saved.verify_and_remove(&tree).is_err());
        drop(held);
        assert_eq!(fs::read_dir(&tree)?.count(), EXTENDED_ITEMS - 1);
        saved.verify_and_remove(&tree)?;
        assert!(!tree.try_exists()?);
        Ok(())
    }

    #[test]
    fn extended_folder_undo_and_redo_validate_the_whole_tree() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("資料");
        let folder = temp.path().join("先");
        let dest = folder.join("資料");
        fs::create_dir_all(source.join("下"))?;
        fs::create_dir(&folder)?;
        fs::write(source.join("兄弟"), b"a")?;
        fs::write(source.join("下/本文"), b"b")?;
        // 木の最後の4件だけを実データで確認する。1件でも足りない場合は
        // ツリー全体の記録を断念し、検証済みの子だけを取り消すことはしない。
        let mut short = Budget {
            items: EXTENDED_ITEMS - 3,
            ..Budget::new(true)
        };
        assert!(Snapshot::capture(&source, &mut short).is_err());
        let mut budget = Budget {
            items: EXTENDED_ITEMS - 4,
            ..Budget::new(true)
        };
        let mut steps = Vec::new();
        copy_new(
            std::slice::from_ref(&source),
            &folder,
            None,
            &mut budget,
            &mut steps,
            &mut shell::Receipt::default(),
        )
        .map_err(io::Error::other)?;
        assert_eq!(budget.items, EXTENDED_ITEMS);
        assert_eq!((budget.recorded, budget.unrecorded), (1, 0));
        assert!(matches!(&steps[0].kind, Kind::Copy(saved) if saved.1));
        let undo = replay(&steps, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert!(!dest.try_exists()?);
        let redo = replay(&undo.done, true);
        assert_eq!(redo.done.len(), 1, "{}", redo.note());
        assert!(matches!(&redo.done[0].kind, Kind::Copy(saved) if saved.1));
        fs::write(dest.join("下/本文:追加"), b"new")?;
        assert!(replay(&redo.done, false).done.is_empty());
        assert_eq!(fs::read(dest.join("下/本文:追加"))?, b"new");
        assert_eq!(fs::read(dest.join("兄弟"))?, b"a");
        Ok(())
    }

    #[test]
    fn extended_history_records_a_tracked_copy_once_and_replays_it() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let target = temp.path().join("受取");
        let source = temp.path().join("資料");
        fs::create_dir(&target)?;
        fs::write(&source, b"1")?;
        let mut budget = Budget {
            items: MAX_ITEMS,
            bytes: MAX_BYTES,
            ..Budget::new(true)
        };
        let mut steps = Vec::new();
        let progress = Arc::new(shell::TransferProgress::default());
        let mut output = shell::Receipt {
            progress: Some(progress.clone()),
            ..Default::default()
        };
        copy_new(
            &[source],
            &target,
            None,
            &mut budget,
            &mut steps,
            &mut output,
        )
        .map_err(io::Error::other)?;
        assert_eq!(
            progress.stage(),
            shell::TransferStage::Recording { done: 0, total: 1 }
        );
        assert_eq!((output.submitted, output.names.len()), (1, 1));
        assert_eq!((budget.recorded, budget.unrecorded), (1, 0));
        assert_eq!(steps.len(), 1);
        let undo = replay(&steps, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert!(!target.join("資料").try_exists()?);
        let redo = replay(&undo.done, true);
        assert_eq!(redo.done.len(), 1, "{}", redo.note());
        assert_eq!(fs::read(target.join("資料"))?, b"1");
        Ok(())
    }

    #[test]
    fn shell_cancel_during_second_source_check_preserves_only_finished_copies() -> io::Result<()> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let temp = tempfile::tempdir()?;
        let target = temp.path().join("受け取り");
        fs::create_dir(&target)?;
        let sources = ["赤", "青", "緑"].map(|name| temp.path().join(name));
        for source in &sources {
            fs::write(source, b"sample")?;
        }
        let progress = Arc::new(shell::TransferProgress::default());
        let calls = Arc::new(AtomicUsize::new(0));
        let mut receipt = shell::Receipt {
            progress: Some(progress.clone()),
            check_source: Some(Arc::new({
                let progress = progress.clone();
                let calls = calls.clone();
                move |_| {
                    if calls.fetch_add(1, Ordering::SeqCst) == 1 {
                        progress.cancel();
                    }
                    true
                }
            })),
            ..Default::default()
        };
        let mut history = Vec::new();
        let mut budget = Budget::default();
        let result = copy_new(
            &sources,
            &target,
            None,
            &mut budget,
            &mut history,
            &mut receipt,
        );
        assert!(result.is_err() && progress.cancelled(), "{result:?}");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(receipt.submitted, sources.len());
        assert_eq!(receipt.names.len(), 1);
        assert_eq!((budget.recorded, budget.unrecorded), (0, 1));
        assert!(history.is_empty());
        // 完了した1件だけを公開。保存元は全件残し、作業フォルダーも残さない。
        assert_eq!(fs::read_dir(&target)?.count(), 1);
        for source in &sources {
            assert_eq!(fs::read(source)?, b"sample");
            let name = source.file_name().unwrap();
            assert_eq!(
                target.join(name).try_exists()?,
                receipt.names.contains(name)
            );
        }
        Ok(())
    }

    #[test]
    fn cancelling_during_recording_never_authorizes_removal() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("転送済み");
        fs::write(&path, vec![1; 128 * 1024])?;
        let mut file = open(&path, false)?;
        let version = Version::inspect(&file)?;
        let progress = Arc::new(shell::TransferProgress::default());
        let mut budget = Budget {
            progress: Some(progress.clone()),
            ..Default::default()
        };
        let started = std::cell::Cell::new(false);
        let result = digest_checked(&mut file, version, &|| {
            if started.replace(true) {
                progress.cancel();
            }
            budget.check()
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert!(Snapshot::capture(&path, &mut budget).is_err());
        assert_eq!(fs::metadata(path)?.len(), version.size);
        Ok(())
    }

    #[test]
    fn only_the_confirmed_copy_within_each_limit_can_be_undone() -> io::Result<()> {
        // 既に予算を使った状態から残り1件だけを記録する。大きな実データは不要。
        for mut budget in [
            Budget {
                items: MAX_ITEMS - 1,
                ..Default::default()
            },
            Budget {
                bytes: MAX_BYTES - 1,
                ..Default::default()
            },
        ] {
            let temp = tempfile::tempdir()?;
            let target = temp.path().join("受取");
            fs::create_dir(&target)?;
            let sources = ["青", "緑"].map(|name| temp.path().join(name));
            for source in &sources {
                fs::write(source, b"1")?;
            }
            let mut steps = Vec::new();
            let mut output = shell::Receipt::default();
            copy_new(
                &sources,
                &target,
                None,
                &mut budget,
                &mut steps,
                &mut output,
            )
            .map_err(io::Error::other)?;
            assert_eq!((output.submitted, output.names.len()), (2, 2));
            assert_eq!((budget.recorded, budget.unrecorded), (1, 1));
            assert_eq!(budget.examples.len(), 1);
            assert_eq!(steps.len(), 1);
            assert_ne!(steps[0].to, budget.examples[0]);
            let undo = replay(&steps, false);
            assert_eq!(undo.done.len(), 1, "{}", undo.note());
            assert!(!steps[0].to.try_exists()?);
            assert_eq!(fs::read(&budget.examples[0])?, b"1");
            for source in &sources {
                assert_eq!(fs::read(source)?, b"1");
            }
        }
        Ok(())
    }

    #[test]
    fn unchanged_tree_can_repeat_and_changes_protect_siblings() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("資料");
        let folder = temp.path().join("送り先");
        let dest = folder.join("資料");
        fs::create_dir_all(source.join("下/空"))?;
        fs::write(source.join("最初"), b"keep")?;
        fs::write(source.join("下/表😀.txt"), b"abc")?;
        fs::create_dir(&folder)?;
        let steps = copy(&source, &folder)?;
        let undo = replay(&steps, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert!(!dest.try_exists()?);
        assert!(!undo.affected.contains_key(temp.path()));
        let redo = replay(&undo.done, true);
        assert_eq!(redo.done.len(), 1, "{}", redo.note());
        assert!(dest.join("下/空").is_dir());
        assert!(redo.affected[&folder].contains(std::ffi::OsStr::new("資料")));
        let file = dest.join("下/表😀.txt");
        let modified = fs::metadata(&file)?.modified()?;
        fs::write(&file, b"xyz")?;
        File::options()
            .write(true)
            .open(&file)?
            .set_modified(modified)?;
        assert!(replay(&redo.done, false).done.is_empty());
        assert_eq!(fs::read(&file)?, b"xyz");
        assert_eq!(fs::read(dest.join("最初"))?, b"keep");
        Ok(())
    }

    #[test]
    fn added_children_and_streams_are_never_removed() -> io::Result<()> {
        for change in ["追加", "名前:extra", "下:extra"] {
            let temp = tempfile::tempdir()?;
            let source = temp.path().join("資料");
            let folder = temp.path().join("先");
            fs::create_dir_all(source.join("下"))?;
            fs::write(source.join("名前"), b"test")?;
            fs::create_dir(&folder)?;
            let steps = copy(&source, &folder)?;
            let file = steps[0].to.join(change);
            fs::write(&file, b"new")?;
            assert!(replay(&steps, false).done.is_empty());
            assert_eq!(fs::read(&file)?, b"new");
            assert_eq!(fs::read(steps[0].to.join("名前"))?, b"test");
        }
        Ok(())
    }

    // 同じデータ・同じShell設定で、履歴用の追加読み込みと公開にかかる時間を測る。
    // 通常のテストを遅くしないよう、明示したときだけReleaseで実行する。
    #[test]
    #[ignore = "コピー履歴の追加コストを一時データで計測する"]
    fn measure_copy_history() -> io::Result<()> {
        use std::time::Instant;
        for (case, count, bytes) in [("small", 100, 4096), ("large", 1, 16 * 1024 * 1024)] {
            let root = tempfile::tempdir()?;
            let data: Vec<u8> = (0..bytes).map(|n| (n % 251) as u8).collect();
            let mut paths = Vec::new();
            for i in 0..count {
                let path = root.path().join(format!("資料{i:03}.bin"));
                fs::write(&path, &data)?;
                paths.push(path);
            }
            let mut plain = Vec::new();
            let mut recorded = Vec::new();
            // 初回は予備。以降は先に実行する条件を入れ替える。
            for round in 0..=6 {
                for history in [round % 2 == 1, round % 2 == 0] {
                    let target = tempfile::tempdir_in(root.path())?;
                    let mut steps = Vec::new();
                    let mut receipt = shell::Receipt::default();
                    let now = Instant::now();
                    if history {
                        copy_new(
                            &paths,
                            target.path(),
                            None,
                            &mut Budget::default(),
                            &mut steps,
                            &mut receipt,
                        )
                        .map_err(io::Error::other)?;
                    } else {
                        shell::stage_copies(&paths, target.path(), &mut receipt)
                            .map_err(io::Error::other)?;
                    }
                    let elapsed = now.elapsed().as_secs_f64() * 1000.;
                    assert_eq!(
                        if history {
                            steps.len()
                        } else {
                            receipt.copies.len()
                        },
                        count
                    );
                    assert_eq!(fs::read_dir(target.path())?.count(), count);
                    for path in &paths {
                        assert_eq!(
                            fs::read(target.path().join(path.file_name().unwrap()))?,
                            data
                        );
                    }
                    if round != 0 {
                        if history { &mut recorded } else { &mut plain }.push(elapsed);
                    }
                }
            }
            println!("{case} shell_ms={plain:.3?} history_ms={recorded:.3?}");
        }
        Ok(())
    }

    #[test]
    fn batch_redo_keeps_successes_when_one_name_is_occupied() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let target = root.join("転送先");
        fs::create_dir(&target)?;
        let paths = ["先頭", "中間", "最後"].map(|name| root.join(name));
        for (i, path) in paths.iter().enumerate() {
            fs::write(path, [i as u8])?;
        }
        let mut steps = Vec::new();
        copy_new(
            &paths,
            &target,
            None,
            &mut Budget::default(),
            &mut steps,
            &mut shell::Receipt::default(),
        )
        .map_err(io::Error::other)?;
        let undo = replay(&steps, false);
        assert_eq!(undo.done.len(), 3, "{}", undo.note());
        fs::write(target.join("中間"), "stay")?;
        let redo = replay(&undo.done, true);
        assert_eq!(redo.done.len(), 2, "{}", redo.note());
        assert_eq!(redo.failed.len(), 1);
        assert_eq!(fs::read(target.join("先頭"))?, [0]);
        assert_eq!(fs::read(target.join("中間"))?, b"stay");
        assert_eq!(fs::read(target.join("最後"))?, [2]);
        assert_eq!(fs::read_dir(&target)?.count(), 3);
        for step in redo.done.iter() {
            assert_eq!(Version::read(&step.to)?, step.version);
        }
        let second = replay(&redo.done, false);
        assert_eq!(second.done.len(), 2, "{}", second.note());
        assert_eq!(fs::read_dir(&target)?.count(), 1);
        Ok(())
    }

    #[test]
    fn mixed_results_preserve_replacements_and_redo_never_overwrites() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("先");
        fs::create_dir(&folder)?;
        let mut steps = Vec::new();
        for name in ["通常", "別物"] {
            let source = temp.path().join(name);
            fs::write(&source, b"original")?;
            steps.extend(copy(&source, &folder)?);
        }
        let replaced = folder.join("別物");
        fs::rename(&replaced, folder.join("退避"))?;
        fs::write(&replaced, b"original")?;
        let undo = replay(&steps, false);
        assert_eq!((undo.done.len(), undo.failed.len()), (1, 1));
        assert!(replaced.is_file());
        let normal = folder.join("通常");
        assert!(!normal.try_exists()?);
        fs::write(&normal, b"occupied")?;
        assert!(replay(&undo.done, true).done.is_empty());
        assert_eq!(fs::read(&normal)?, b"occupied");
        fs::rename(&normal, folder.join("別名"))?;
        fs::write(temp.path().join("通常"), b"modified")?;
        assert!(replay(&undo.done, true).done.is_empty());
        assert!(!normal.try_exists()?);
        Ok(())
    }
}
