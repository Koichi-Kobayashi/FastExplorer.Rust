//! 同名フォルダーを結合する部分だけを展開する。未展開部分の安全確認は実行前に行う。
//! 移動後は元のフォルダーの同一性を確認して空のものだけを子から順に片付ける。
use crate::journal::{Step, Version, inspect_merge_folder};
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
#[cfg(test)]
mod guard_tests;
mod safety;

// WPF版 TransferConflicts.Discover と同じ初期予算。固定ディスク間なら
// 既存の履歴の件数を上限に、同じペースで比較を続ける。列挙途中の階層は採用しない。
const ENTRY_LIMIT: usize = 512;
const TIME_LIMIT: Duration = Duration::from_millis(150);
const LOCAL_LIMIT: usize = crate::journal::copies::MAX_ITEMS;
const EXTENDED_LIMIT: usize = LOCAL_LIMIT * 4;
const LOCAL_TIME: Duration = TIME_LIMIT.saturating_mul((LOCAL_LIMIT / ENTRY_LIMIT) as u32);

pub(super) fn fixed_drive(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows::{Win32::Storage::FileSystem::GetDriveTypeW, core::PCWSTR};

    // UNC はドライブ種別の問い合わせでも接続を待つことがある。
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    // 呼び出しが終わるまで有効な終端付きドライブ名を渡す。3 は DRIVE_FIXED。
    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == 3 }
}

pub(super) fn local_folder(path: &Path) -> bool {
    fixed_drive(path) && safety::ancestors(path).is_ok()
}

#[derive(Default)]
pub(super) struct Layout {
    pub(super) progress: std::sync::Arc<shell::TransferProgress>,
    targets: BTreeMap<PathBuf, PathBuf>,
    directories: BTreeMap<PathBuf, Version>,
    folders: Vec<Folder>,
    delegated: BTreeMap<PathBuf, Folder>,
    unchecked: BTreeMap<PathBuf, PathBuf>,
    pub(super) blocked: Option<String>,
    pub(super) extended: bool,
    timed_out: bool,
    started: Option<Instant>,
    visited: usize,
}

struct Folder {
    source: PathBuf,
    from: Version,
    target: PathBuf,
    to: Version,
}

impl Folder {
    fn read(source: PathBuf, target: PathBuf) -> Option<Self> {
        let from = Version::read(&source).ok()?;
        let to = Version::read(&target).ok()?;
        if from.same_directory(to) {
            return None;
        }
        Some(Self {
            source,
            from,
            target,
            to,
        })
    }
}

#[derive(Default)]
pub(super) struct Completed {
    pub check_source: Option<shell::SourceCheck>,
    pub history: Vec<Step>,
    pub budget: crate::journal::copies::Budget,
    pub nested: Vec<Step>,
    pub removed: Vec<Step>,
    pub track_moves: bool,
    pub tag_paths: Vec<(PathBuf, PathBuf)>,
    pub created: HashSet<OsString>,
    pub submitted: usize,
    pub confirmed: usize,
    pub issues: shell::TransferIssues,
}

pub(super) struct Item {
    pub source: PathBuf,
    pub conflict: Option<PathBuf>,
    pub size: u64,
    pub directory: bool,
}

pub(super) fn plain_dir(metadata: &fs::Metadata) -> bool {
    metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
}

pub(super) fn collision_link<'a>(
    source: &'a Path,
    metadata: Option<&fs::Metadata>,
    target: &'a Path,
    existing: &fs::Metadata,
) -> Option<&'a Path> {
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
    let from = metadata.map_or(0, MetadataExt::file_attributes);
    let to = existing.file_attributes();
    if (from | to) & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
        return None;
    }
    if from & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        Some(source)
    } else {
        (to & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0).then_some(target)
    }
}

impl Layout {
    pub(super) fn new(progress: std::sync::Arc<shell::TransferProgress>) -> Self {
        Self {
            progress,
            ..Default::default()
        }
    }

    pub(super) fn check_cancel(&self) -> Result<(), String> {
        if self.progress.cancelled() {
            Err("ファイル操作が中断されました。一覧を更新しました".into())
        } else {
            Ok(())
        }
    }

    pub(super) fn delegated(&self) -> impl ExactSizeIterator<Item = &Path> {
        self.delegated.keys().map(PathBuf::as_path)
    }

    pub(super) fn is_delegated(&self, path: &Path) -> bool {
        self.delegated.contains_key(path)
    }

    pub(super) fn can_extend(&self) -> bool {
        self.timed_out && !self.extended && !self.delegated.is_empty()
    }

    pub(super) fn extend(&mut self) {
        self.extended = true;
        self.started = None;
        self.visited = 0;
    }

    // 最初の確認中はロックを保持していない。再探索する木だけ、元と先の
    // 祖先を固定し、最初に見た両方のフォルダーと照合してから開く。
    pub(super) fn retry(
        &mut self,
        source: &Path,
        parent: &Path,
    ) -> Result<Option<Vec<Item>>, String> {
        let Some(root) = self.delegated.get(source) else {
            return Ok(None);
        };
        let _guards = self.guard_batch(parent, std::slice::from_ref(&root.source))?;
        for (path, expected) in [(&root.source, root.from), (&root.target, root.to)] {
            if Version::read(path).ok() != Some(expected) {
                return Err(format!(
                    "確認中にフォルダーが変更されました。{}",
                    path.display()
                ));
            }
        }
        let target = root.target.clone();
        let files = self.preview(source, &target);
        self.check_cancel()?;
        if let Some(error) = &self.blocked {
            return Err(error.clone());
        }
        if files.is_some() {
            self.delegated.remove(source);
        }
        Ok(files)
    }

    pub(super) fn reject_link(&mut self, path: &Path) {
        self.blocked = Some(safety::link_error(path));
    }

    pub(super) fn expand(&mut self, source: &Path, target: &Path) -> Option<Vec<Item>> {
        let root = match self.capture_root(source, target) {
            Ok(folder) => folder,
            Err(error) => {
                self.blocked = Some(error);
                return None;
            }
        };
        let result = self.preview(source, target);
        if result.is_none() && self.blocked.is_none() {
            self.delegated.insert(source.into(), root);
        }
        result
    }

    fn preview(&mut self, source: &Path, target: &Path) -> Option<Vec<Item>> {
        let start = *self.started.get_or_insert_with(Instant::now);
        self.preview_with_clock(source, target, || start.elapsed())
    }

    fn preview_with_clock(
        &mut self,
        source: &Path,
        target: &Path,
        mut elapsed: impl FnMut() -> Duration,
    ) -> Option<Vec<Item>> {
        enum Branch {
            Pending(PathBuf, PathBuf),
            Checked(Folder),
        }

        let mut local = None;
        let mut exhausted = |visits: usize| {
            if self.progress.cancelled() {
                return true;
            }
            let elapsed = elapsed();
            let stop = if self.extended {
                // 利用者が追加比較を選んだときだけ、低速な場所にも時間を割く。
                visits >= EXTENDED_LIMIT || elapsed >= Duration::from_secs(30)
            } else {
                (visits >= ENTRY_LIMIT || elapsed >= TIME_LIMIT)
                    && (visits >= LOCAL_LIMIT
                        || elapsed >= LOCAL_TIME
                        || !*local
                            .get_or_insert_with(|| fixed_drive(source) && fixed_drive(target)))
            };
            self.timed_out |= stop;
            stop
        };
        let mut stack = vec![Branch::Pending(source.to_owned(), target.to_owned())];
        let mut folders = Vec::new();
        let mut leaves = Vec::new();
        let mut targets = BTreeMap::new();
        let mut unchecked = Vec::new();
        let mut deferred = Vec::new();
        while let Some(branch) = stack.pop() {
            let current = match branch {
                Branch::Pending(from, to) => {
                    if exhausted(self.visited) {
                        return None;
                    }
                    self.visited += 1;
                    Folder::read(from, to)?
                }
                Branch::Checked(folder) => folder,
            };
            let pending = stack.len();
            let start = leaves.len();
            let mut complete = false;
            if !exhausted(0) {
                // 兄弟の処理を待った枝は、再解析ポイント等へ入れ替わっていないことを
                // 列挙直前にも確かめる。保持するのは今の階層の元・先だけ。
                let _guards = if self.extended && !folders.is_empty() {
                    Some((
                        crate::journal::guard_directory(&current.source, current.from).ok()?,
                        crate::journal::guard_directory(&current.target, current.to).ok()?,
                    ))
                } else {
                    None
                };
                let mut children = fs::read_dir(&current.source).ok()?;
                while !exhausted(0) {
                    let Some(item) = children.next() else {
                        complete = true;
                        break;
                    };
                    if exhausted(self.visited) {
                        break;
                    }
                    self.visited += 1;
                    let item = item.ok()?;
                    let metadata = item.metadata().ok()?;
                    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                        self.reject_link(&item.path());
                        return None;
                    }
                    let dest = current.target.join(item.file_name());
                    let conflict = match dest.symlink_metadata() {
                        Ok(other)
                            if other.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 =>
                        {
                            self.reject_link(&dest);
                            return None;
                        }
                        Ok(other) if plain_dir(&metadata) && plain_dir(&other) => {
                            // 追加比較では親の列挙中に子の実体を確かめておく。
                            // 後から時間切れになっても、未着手の兄弟を再照会せず委譲できる。
                            stack.push(if self.extended {
                                if exhausted(self.visited) {
                                    break;
                                }
                                self.visited += 1;
                                Branch::Checked(Folder::read(item.path(), dest)?)
                            } else {
                                Branch::Pending(item.path(), dest)
                            });
                            continue;
                        }
                        Ok(other) if metadata.is_file() && other.is_file() => Some(dest),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                        _ => return None,
                    };
                    leaves.push(Item {
                        source: item.path(),
                        conflict,
                        size: metadata.len(),
                        directory: metadata.is_dir(),
                    });
                }
            }
            if !complete {
                // 途中の子を個別処理と委譲の両方に渡さない。中止時は全結果を破棄する。
                if !self.extended || folders.is_empty() || self.progress.cancelled() {
                    return None;
                }
                leaves.truncate(start);
                for branch in stack.into_iter().take(pending) {
                    let Branch::Checked(folder) = branch else {
                        return None;
                    };
                    deferred.push(folder);
                }
                deferred.push(current);
                break;
            }
            for item in &leaves[start..] {
                targets.insert(item.source.clone(), current.target.clone());
                if item.directory {
                    unchecked.push((
                        item.source.clone(),
                        current.target.join(item.source.file_name()?),
                    ));
                }
            }
            folders.push(current);
        }
        // 全階層が既存の空フォルダーなら、転送する葉はなくても移動元の整理が必要。
        if self.progress.cancelled() {
            return None;
        }
        for folder in &folders {
            self.remember(folder);
        }
        for folder in deferred {
            self.remember(&folder);
            leaves.push(Item {
                source: folder.source.clone(),
                conflict: None,
                size: 0,
                directory: true,
            });
            self.delegated.insert(folder.source.clone(), folder);
        }
        self.folders.extend(folders);
        self.targets.extend(targets);
        self.unchecked.extend(unchecked);
        Some(leaves)
    }

    fn destination<'a>(&'a self, path: &Path, root: &'a Path) -> &'a Path {
        self.targets
            .get(path)
            .map(PathBuf::as_path)
            .or_else(|| self.delegated.get(path)?.target.parent())
            .unwrap_or(root)
    }

    pub(super) fn validate(&self, mode: super::Mode) -> Result<(), String> {
        if let Some(error) = &self.blocked {
            return Err(error.clone());
        }
        for folder in self.folders.iter().chain(self.delegated.values()) {
            self.check_cancel()?;
            for (path, expected) in [(&folder.source, folder.from), (&folder.target, folder.to)] {
                safety::ancestors(path)?;
                if Version::read(path).ok() != Some(expected) {
                    return Err(format!(
                        "確認中にフォルダーが変更されました。{}",
                        path.display()
                    ));
                }
            }
            if mode.moves(&folder.source, &folder.target) {
                inspect_merge_folder(&folder.source, folder.from, false).map_err(|e| {
                    format!("移動を中止しました。{}（{e}）", folder.source.display())
                })?;
            }
        }
        for folder in self.delegated.values() {
            let moving = mode.moves(&folder.source, &folder.target);
            safety::tree(self, &folder.source, &folder.target, moving)?;
        }
        for (source, target) in &self.unchecked {
            safety::tree(self, source, target, mode.moves(source, target))?;
        }
        Ok(())
    }

    // 別の転送で Windows の確認を待つ間に、下位だけにリンクが追加されても
    // 最上位の更新日時は変わらない。後続で送る木だけ、送出直前に再検査する。
    fn recheck_trees(&self, paths: &[PathBuf], moving: bool) -> Result<(), String> {
        if self.delegated.is_empty() && self.unchecked.is_empty() {
            return Ok(());
        }
        for path in paths {
            if let Some(folder) = self.delegated.get(path) {
                safety::tree(self, path, &folder.target, moving)?;
            } else if let Some(target) = self.unchecked.get(path) {
                safety::tree(self, path, target, moving)?;
            }
        }
        Ok(())
    }

    pub(super) fn finish_move(
        &self,
        mode: super::Mode,
        completed: &mut Completed,
    ) -> Result<(), String> {
        for folder in self.folders.iter().rev() {
            // ドライブが混在するときも、コピー元のフォルダーには触れない。
            if !mode.moves(&folder.source, &folder.target) {
                continue;
            }
            self.check_cancel()?;
            // スキップしたファイル、転送中に追加されたファイルがある階層はそのまま残す。
            let source = &folder.source;
            // 中身のない木は batch を通らない。子を移した場合も、整理の直前に
            // 再度両方の祖先を固定し、移動元自身だけは削除用に開けるようにする。
            let parent = source.parent().ok_or("結合先を確認できませんでした")?;
            let _source_parent = self.guard_batch(parent, &[])?;
            let _target = self.guard_batch(&folder.target, &[])?;
            let cleanup = || -> std::io::Result<Option<Step>> {
                if !Version::read(source)?.same_directory(folder.from) {
                    return Err(std::io::Error::other(
                        "移動元のフォルダーが入れ替わりました",
                    ));
                }
                if fs::read_dir(source)?.next().transpose()?.is_some() {
                    return Ok(None);
                }
                if !Version::read(&folder.target)?.same_directory(folder.to) {
                    return Err(std::io::Error::other(
                        "移動先のフォルダーが入れ替わりました",
                    ));
                }
                Step::remove_merged(source, folder.from)
            };
            match cleanup() {
                Ok(Some(step)) => {
                    completed.removed.push(step);
                    completed
                        .tag_paths
                        .push((source.clone(), folder.target.clone()));
                }
                Ok(None) => {}
                Err(e) => {
                    return Err(format!(
                        "中の項目は転送しましたが、元の空フォルダーを整理できませんでした。{}（{e}）",
                        source.display()
                    ));
                }
            }
        }
        Ok(())
    }

    // 同じ照会で新規コピーかを判定し、確認後に出現したフォルダーへの結合は拒否する。
    fn fresh(&self, path: &Path, target: &Path, keep_both: bool) -> Result<bool, String> {
        if keep_both || crate::file_drop::same_folder(path, target) {
            return Ok(true);
        }
        let listed = self.delegated.get(path);
        match target.symlink_metadata() {
            Ok(meta) if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 => {
                Err(safety::link_error(target))
            }
            // 展開時になかった同名ファイルが現れたら、未確認の置換は行わない。
            Ok(_) if self.targets.contains_key(path) => Err(crate::language::fill(
                "{0} を確認できません。",
                target.display(),
            )),
            Ok(meta) if meta.is_dir() || listed.is_some() => {
                safety::ancestors(target)?;
                if listed.is_some_and(|entry| {
                    entry.target == target && Version::read(target).ok() == Some(entry.to)
                }) {
                    Ok(false)
                } else {
                    Err(crate::language::fill(
                        "{0} を確認できません。",
                        target.display(),
                    ))
                }
            }
            Ok(_) => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && listed.is_none() => Ok(true),
            Err(e) => Err(format!("{}（{e}）", target.display())),
        }
    }

    pub(super) fn transfer(
        &self,
        paths: &[PathBuf],
        root: &Path,
        moving: bool,
        keep_both: bool,
        completed: &mut Completed,
    ) -> Result<(), String> {
        if self.targets.is_empty() && self.delegated.is_empty() {
            return completed.batch(self, paths, root, root, moving, keep_both);
        }
        let mut groups = BTreeMap::<&Path, Vec<PathBuf>>::new();
        for path in paths {
            groups
                .entry(self.destination(path, root))
                .or_default()
                .push(path.clone());
        }
        for (folder, group) in groups {
            completed.batch(self, &group, folder, root, moving, keep_both)?;
        }
        Ok(())
    }
}

impl Completed {
    pub(super) fn replace(
        &mut self,
        item: super::Replacement,
        root: &Path,
        progress: &std::sync::Arc<shell::TransferProgress>,
    ) -> Result<(), String> {
        let target = item.to.clone();
        let folder = target.parent().ok_or("置換先を確認できません")?;
        let name = target.file_name().ok_or("置換先を確認できません")?;
        let moved = (item.moving && self.track_moves).then(|| item.from.clone());
        self.submitted += 1;
        let backup = item.publish(progress).map_err(|e| {
            if e.kind() == std::io::ErrorKind::Interrupted {
                self.issues.interrupted += 1;
            } else {
                self.issues.failed += 1;
            }
            format!("{}（{e}）", target.display())
        })?;
        // 退避の片付けだけが失敗しても、完了済みの移動や選択先は失わない。
        if let Some(source) = moved {
            self.tag_paths.push((source, target.clone()));
        }
        let recorded = self.add_names(folder, root, HashSet::from([name.to_owned()]));
        backup.discard().map_err(|e| e.to_string())?;
        recorded
    }

    pub(super) fn finish_history(&mut self) {
        // 移動した子 → 整理した親の順で記録する。Undoは逆順なので、
        // 親を復元してから、その実体を確認して子を戻せる。
        let mut guards = crate::journal::Guards::default();
        let removed: HashSet<_> = self
            .removed
            .iter()
            .map(|step| step.from.as_path())
            .collect();
        for step in self.nested.drain(..) {
            if step.from.parent().is_some_and(|p| removed.contains(p))
                || guards.check(&step).is_ok()
            {
                self.history.push(step);
            } else {
                self.tag_paths.push((step.from, step.to));
            }
        }
        self.history.append(&mut self.removed);
    }

    fn batch(
        &mut self,
        layout: &Layout,
        paths: &[PathBuf],
        folder: &Path,
        root: &Path,
        moving: bool,
        keep_both: bool,
    ) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        layout.check_cancel()?;
        // 先のグループの転送・確認中に別の結合先が差し替わることがある。
        // 子を調べる前から送出完了まで保持し、空になった元の整理前には解放する。
        let _directories = layout.guard_batch(folder, paths)?;
        // 比較画面での置換は処理済み。既存フォルダーとの結合はShellへ渡す。新しく作るコピー
        // だけ、確定前に内容を記録する。「両方保持」と同じ場所への貼り付けを含む。
        let mut regular = Vec::new();
        let paths = if moving {
            paths
        } else {
            let mut fresh = Vec::new();
            for path in paths {
                layout.check_cancel()?;
                let name = path.file_name().ok_or("保存する名前を指定してください")?;
                if layout.fresh(path, &folder.join(name), keep_both)? {
                    fresh.push(path.clone());
                } else {
                    regular.push(path.clone());
                }
            }
            if self.submitted > 0 {
                layout.recheck_trees(&fresh, false)?;
            }
            let mut published = shell::Receipt {
                progress: Some(layout.progress.clone()),
                check_source: self.check_source.clone(),
                ..Default::default()
            };
            let result = crate::journal::copies::copy_new(
                &fresh,
                folder,
                None,
                &mut self.budget,
                &mut self.history,
                &mut published,
            );
            // 後続の結合を中止しても、すでに確定したコピーは結果に反映する。
            self.submitted += published.submitted;
            self.issues.append(published.issues);
            self.add_names(folder, root, published.names)?;
            result?;
            regular.as_slice()
        };
        let mut before = Vec::new();
        let mut parents = crate::journal::ParentCache::default();
        if moving {
            for path in paths {
                layout.check_cancel()?;
                let Some(name) = path.file_name() else {
                    continue;
                };
                // 置換したファイルは元の内容を復元できないので履歴を作らない。
                if layout.fresh(path, &folder.join(name), keep_both)?
                    && let Ok(version) = Version::read(path)
                    && let Some(step) = parents.prepare(path, &folder.join(name), version)
                {
                    before.push(step);
                }
            }
        }
        let mut receipt = shell::Receipt {
            progress: Some(layout.progress.clone()),
            track_moves: self.track_moves,
            check_source: self.check_source.clone(),
            ..Default::default()
        };
        if self.submitted > 0 {
            layout.recheck_trees(paths, moving)?;
        }
        let result = shell::transfer_recorded(paths, folder, moving, keep_both, &mut receipt);
        self.submitted += receipt.submitted;
        self.issues.append(receipt.issues);
        if !moving {
            // Windowsに委ねた結合では子別の履歴は作れない。完了通知のある名前だけを報告する。
            for name in &receipt.names {
                self.budget.omit(folder, name);
            }
        }
        let names = receipt.names;
        self.tag_paths.extend(receipt.moves);
        // Shell側の一部成功でも、実際の出力と移動前のIDを照合できた項目だけを反映する。
        let steps = if before.is_empty() {
            Vec::new()
        } else {
            Step::renamed_moves(before, folder, &names)
        };
        if folder == root {
            self.history.extend(steps);
        } else {
            self.nested.extend(steps);
        }
        self.add_names(folder, root, names)?;
        result
    }

    fn add_names(
        &mut self,
        folder: &Path,
        root: &Path,
        names: HashSet<OsString>,
    ) -> Result<(), String> {
        // 表示上の選択は最上位1行でも、確定した子はそれぞれ1件として数える。
        self.confirmed += names.len();
        if folder == root {
            self.created.extend(names);
        } else if !names.is_empty() {
            let first = folder
                .strip_prefix(root)
                .ok()
                .and_then(|p| p.iter().next())
                .ok_or("結合先を確認できませんでした")?;
            self.created.insert(first.to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_timeout_keeps_each_finished_level_and_delegates_the_rest_once() -> std::io::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let from = dir.path().join("元/資料");
        let to = dir.path().join("先/資料");
        let names = ["同名", "春/前", "春/後", "秋/前", "秋/後"];
        for folder in [&from, &to] {
            for child in ["春", "秋"] {
                fs::create_dir_all(folder.join(child))?;
            }
            for name in names {
                fs::write(folder.join(name), b"keep")?;
            }
        }
        // 実時間や列挙順に依存せず、親・子を列挙する途中の全ての時点で期限を迎える。
        let mut levels = HashSet::new();
        for deadline in 1..=100 {
            let mut layout = Layout::default();
            layout.extend();
            let mut ticks = 0;
            let leaves = layout.preview_with_clock(&from, &to, || {
                ticks += 1;
                assert!(ticks <= deadline, "時間切れの後に比較を続けています");
                if ticks == deadline {
                    Duration::from_secs(30)
                } else {
                    Duration::ZERO
                }
            });
            levels.insert(layout.folders.len());
            let Some(leaves) = leaves else {
                assert!(layout.folders.is_empty() && layout.targets.is_empty());
                assert_eq!(layout.delegated().len(), 0);
                continue;
            };
            assert_eq!(layout.delegated().len() + layout.folders.len(), 3);
            assert_eq!(
                leaves.len(),
                layout.targets.len() + layout.delegated().len()
            );
            for name in names {
                let path = from.join(name);
                let direct = leaves
                    .iter()
                    .filter(|item| item.source == path && item.conflict == Some(to.join(name)))
                    .count();
                let delegated = layout
                    .delegated()
                    .filter(|branch| path.starts_with(branch))
                    .count();
                assert_eq!(direct + delegated, 1, "{name} を重複または未処理にしない");
            }
            if !layout.timed_out {
                break;
            }
        }
        assert_eq!(levels, HashSet::from([0, 1, 2, 3]));
        Ok(())
    }

    #[test]
    fn confirmed_children_share_one_selection_without_losing_their_count() {
        let mut completed = Completed::default();
        let root = Path::new(r"C:\受取");
        for folder in ["資料", r"資料\月別"] {
            let names = HashSet::from(["明細.txt".into(), "一覧.txt".into()]);
            completed
                .add_names(&root.join(folder), root, names)
                .unwrap();
        }
        assert_eq!(completed.confirmed, 4);
        assert_eq!(completed.created, HashSet::from(["資料".into()]));
    }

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
                visited: LOCAL_LIMIT - 1,
                ..Layout::default()
            },
            Layout {
                started: Some(Instant::now() - LOCAL_TIME),
                ..Layout::default()
            },
        ] {
            assert!(layout.expand(&from, &to).is_none());
            assert!(layout.targets.is_empty() && layout.folders.is_empty());
            assert_eq!(layout.delegated().next(), Some(from.as_path()));
        }
        Ok(())
    }
}
