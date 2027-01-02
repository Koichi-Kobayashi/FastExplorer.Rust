//! 貼り付けとドロップで同じ選択・確認・再照合を使う。
//! 置換では通常版と同じく、比較したファイルを再照合・保護してから確定する。
use super::{Effect, Question, Result, completed, nested, prepare_move};
use crate::{
    journal::{
        DropLocation, Guards, ParentCache, Step, TransferSource, Version, copies,
        publication::transfer::{Comparison, Replacement},
    },
    language::{fill, tr},
};
use fast_explorer::shell;
use std::{
    collections::{HashMap, HashSet},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::Arc,
};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY};

mod dialog;
mod folder_merge;
#[expect(dead_code, reason = "追加比較やShellへの委譲は通常版だけで使用")]
mod merge;

pub(super) fn check_cancel(progress: &shell::TransferProgress) -> std::result::Result<(), String> {
    if progress.cancelled() {
        Err(tr("転送をキャンセルしました").into())
    } else {
        Ok(())
    }
}

// Shell の中断理由が単純なキャンセルのときだけ表示を統一する。
// 未確定のコピーの場所や退避ファイルの整理失敗など、復旧に必要な情報は残す。
fn transfer_error(progress: &shell::TransferProgress, error: &str) -> String {
    if progress.cancelled() && error == "ファイル操作が中断されました。一覧を更新しました"
    {
        tr("転送をキャンセルしました").into()
    } else {
        tr(error).into()
    }
}

fn transfer_note(cut: bool, count: usize, unrecorded: usize) -> String {
    let message = if cut {
        "{0} 件を移動しました"
    } else {
        "{0} 件をコピーしました"
    };
    completed(message, count, unrecorded)
}

fn append_skipped(note: &mut String, skipped: usize) {
    if skipped > 0 {
        note.push_str(" / ");
        note.push_str(&fill("{0} 件をスキップしました", skipped));
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Copy,
    Move,
}
impl Mode {
    fn for_cut(cut: bool) -> Self {
        if cut { Self::Move } else { Self::Copy }
    }
    fn moves(self, _source: &Path, _target: &Path) -> bool {
        matches!(self, Self::Move)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Clipboard(u32),
    Drop,
    // 仕分けは移動先を明示確認済み。同名の競合があれば必ず再度確認する。
    ConfirmedSort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Pending,
    Skip,
    Both,
    Replace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Access {
    SkipOnly,
    Both(&'static str),
    Replace,
}

impl Access {
    fn allows(self, choice: Choice) -> bool {
        match choice {
            Choice::Pending | Choice::Skip => true,
            Choice::Both => self != Self::SkipOnly,
            Choice::Replace => self == Self::Replace,
        }
    }
}

struct Conflict {
    index: usize,
    from: Option<Version>,
    to: Option<Version>,
    parents: Option<Step>,
    proof: Option<Comparison>,
    access: Access,
    choice: Choice,
}

impl Conflict {
    fn inspect(
        index: usize,
        source: &Path,
        target: &Path,
        exists: bool,
        cache: &mut ParentCache,
    ) -> Self {
        let from = Version::read(source).ok();
        let to = exists.then(|| Version::read(target).ok()).flatten();
        let parents = from.and_then(|v| cache.prepare(source, target, v));
        let mut proof = None;
        let access = match (from, to) {
            (None, _) => Access::SkipOnly,
            (_, None) if exists => Access::SkipOnly,
            (_, None) => Access::Both("転送元に同名の項目があります"),
            (Some(a), Some(b)) if a == b => Access::Both("元の項目と同じです"),
            (Some(a), Some(b)) if (a.attrs | b.attrs) & FILE_ATTRIBUTE_DIRECTORY.0 != 0 => {
                Access::Both("フォルダーは置換できません")
            }
            (_, Some(b)) if b.attrs & FILE_ATTRIBUTE_READONLY.0 != 0 => {
                Access::Both("転送先は読み取り専用です")
            }
            _ if parents.is_none() => Access::Both("親フォルダーを照合できません"),
            (Some(a), Some(b)) => {
                // サイズと日時だけでは同じ値に戻された編集を検出できない。
                // 通常版と同じく、本文と代替データストリームの照合に失敗したら置換しない。
                match Comparison::capture(source, a, target, b, || Ok(())) {
                    Ok(comparison) => {
                        proof = Some(comparison);
                        Access::Replace
                    }
                    Err(_) => Access::Both("置換できません"),
                }
            }
        };
        Self {
            index,
            from,
            to,
            parents,
            proof,
            access,
            choice: Choice::Pending,
        }
    }

    fn check(
        &self,
        source: &Path,
        target: &Path,
        guards: &mut Guards,
    ) -> std::result::Result<(), String> {
        if !self.access.allows(self.choice) || self.choice == Choice::Pending {
            return Err("競合する項目の選択が完了していません".into());
        }
        if self.choice == Choice::Skip {
            return Ok(());
        }
        // ダイアログ表示中に同名の別ファイルや別の親に変わっていたら、転送開始前に止める。
        if let Some(step) = &self.parents {
            guards.check(step).map_err(|e| e.to_string())?;
        }
        if self.from.is_none()
            || Version::read(source).ok() != self.from
            || (self.to.is_some() && Version::read(target).ok() != self.to)
        {
            return Err(format!(
                "確認中に項目が変更されたため転送を中止しました。{}",
                source.display()
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Choose,
    Confirm,
    Ready,
}

// 競合のない項目も、移動の確認待ち中に同じ名前の別物へ変わり得る。
// 親の記録は移動元のフォルダーごとに共有し、移動先とその祖先も照合する。
#[derive(Default)]
struct MoveReview {
    ordinary: Vec<Version>,
    parents: Vec<Step>,
}

impl MoveReview {
    fn capture(
        paths: &[PathBuf],
        folder: &Path,
        conflicts: &[Conflict],
        cache: &mut ParentCache,
        progress: &shell::TransferProgress,
    ) -> std::result::Result<Self, String> {
        let mut review = Self::default();
        let mut seen = HashSet::new();
        let mut rows = conflicts.iter().peekable();
        for (index, path) in paths.iter().enumerate() {
            check_cancel(progress)?;
            if rows.next_if(|row| row.index == index).is_some() {
                continue; // 競合は既に Conflict に記録済み。
            }
            // 通常移動はリンク先を開かず、OneDrive 等も項目自体の ID で判定する。
            let version = Version::read_entry(path)
                .map_err(|e| format!("移動元を確認できません。{} ({e})", path.display()))?;
            if seen.insert(path.parent().ok_or("移動元を確認できません")?) {
                let target = folder.join(path.file_name().ok_or("項目名を取得できません")?);
                review.parents.push(
                    cache
                        .prepare(path, &target, version)
                        .ok_or("移動元または移動先のフォルダーを確認できません")?,
                );
            }
            review.ordinary.push(version);
        }
        Ok(review)
    }
}

// 全件の照合が成功するまで、置換も含めて Shell に一件も渡さない。
fn check_moves<T: Eq, P>(
    progress: &shell::TransferProgress,
    parents: &[P],
    paths: &[PathBuf],
    expected: &[T],
    mut guard: impl FnMut(&P) -> io::Result<()>,
    mut read: impl FnMut(&Path) -> io::Result<T>,
) -> std::result::Result<(), String> {
    if paths.len() != expected.len() || (!paths.is_empty() && parents.is_empty()) {
        return Err("移動の確認情報が不足しています".into());
    }
    for parent in parents {
        check_cancel(progress)?;
        guard(parent).map_err(|e| format!("移動先または移動元を確認できません。{e}"))?;
    }
    for (path, version) in paths.iter().zip(expected) {
        check_cancel(progress)?;
        if read(path).as_ref().ok() != Some(version) {
            return Err(format!(
                "確認中に項目が変更されたため移動を中止しました。{}",
                path.display()
            ));
        }
    }
    Ok(())
}

pub(super) struct Paste {
    pub(super) progress: Arc<shell::TransferProgress>,
    merge: Option<Box<folder_merge::Plan>>,
    paths: Vec<PathBuf>,
    folder: PathBuf,
    cut: bool,
    // ドロップには番号がない。クリップボードを読んだり空にしたりしない。
    sequence: Option<u32>,
    conflicts: Vec<Conflict>,
    review: Option<MoveReview>,
    location: Option<DropLocation>,
    sources: HashMap<PathBuf, Option<TransferSource>>,
    pending: usize,
    replacements: usize,
    phase: Phase,
    picker: Option<dialog::Picker>,
    expanded: Option<usize>,
    inspecting: Option<usize>,
}

impl Paste {
    pub(super) fn read(
        folder: PathBuf,
        progress: Arc<shell::TransferProgress>,
        expected: Option<u32>,
    ) -> Result {
        check_cancel(&progress)?;
        let (paths, cut, sequence) = shell::clipboard_read().map_err(|e| e.to_string())?;
        if let Some(expected) = expected {
            super::paste_wait::check_sequence(expected, sequence)?;
        }
        Self::prepare_with_progress(paths, folder, cut, Origin::Clipboard(sequence), progress)
    }

    // ドロップ前に取得したファイルと親の ID を、通常の確認処理が保持する ID と照合する。
    // Origin::Drop は競合のない場合も必ず確認を挟む。未照合の計画は UI へ渡さない。
    pub(super) fn prepare_external_move(
        paths: Vec<PathBuf>,
        folder: PathBuf,
        expected: &[TransferSource],
        progress: Arc<shell::TransferProgress>,
    ) -> Result {
        let result = Self::prepare_with_progress(paths, folder, true, Origin::Drop, progress)?;
        if let Effect::Ask(Question::Transfer(plan)) = &result
            && plan.paths.len() == expected.len()
            && plan.paths.iter().zip(expected).all(|(path, source)| {
                plan.sources.get(path).and_then(Option::as_ref) == Some(source)
            })
        {
            return Ok(result);
        }
        Err(tr("ドラッグ中に移動元が変更されたため移動を中止しました。").into())
    }

    #[cfg(test)]
    fn prepare(paths: Vec<PathBuf>, folder: PathBuf, cut: bool, origin: Origin) -> Result {
        Self::prepare_with_progress(paths, folder, cut, origin, Arc::default())
    }

    pub(super) fn prepare_with_progress(
        paths: Vec<PathBuf>,
        folder: PathBuf,
        cut: bool,
        origin: Origin,
        progress: Arc<shell::TransferProgress>,
    ) -> Result {
        check_cancel(&progress)?;
        if paths.is_empty() {
            return Err(tr("転送できる項目がありません").into());
        }
        if !folder.is_absolute() || !folder.is_dir() {
            return Err(tr("転送先のフォルダーが見つかりません").into());
        }
        let location = if origin == Origin::Drop {
            Some(
                DropLocation::capture(&folder, &paths, || progress.cancelled())
                    .map_err(|e| fill("ドロップ先を確認できません。{0}", e))?,
            )
        } else {
            None
        };
        let destination = folder.canonicalize().map_err(|e| e.to_string())?;
        let mut names = HashSet::new();
        let mut duplicates = HashSet::new();
        for path in &paths {
            check_cancel(&progress)?;
            let name = path
                .file_name()
                .filter(|n| path.is_absolute() && !n.as_encoded_bytes().contains(&b':'))
                .ok_or_else(|| tr("転送元のパスを確認できません"))?;
            let key = name.to_ascii_lowercase();
            if !names.insert(key.clone()) {
                duplicates.insert(key);
            }
        }
        let mut parents = ParentCache::default();
        let mut sources = HashMap::with_capacity(paths.len());
        let mut checked = HashSet::new();
        let mut conflicts = Vec::new();
        let mut targets = HashSet::new();
        let mut repeated = HashSet::new();
        for (index, path) in paths.iter().enumerate() {
            check_cancel(&progress)?;
            // 同じ項目が二重に通知されたドロップは、最初の一件も転送せずに中止する。
            // ファイル名だけが同じ場合や別フォルダーの項目は従来どおり比較に進める。
            let source = sources.entry(path.clone());
            if origin == Origin::Drop
                && matches!(source, std::collections::hash_map::Entry::Occupied(_))
            {
                return Err(tr("同じ項目が複数回指定されたため、ドロップを中止しました。").into());
            }
            source.or_insert_with(|| TransferSource::capture(path, &mut parents));
            let name = path.file_name().ok_or("項目名を取得できません")?;
            let info = path.metadata().map_err(|e| e.to_string())?;
            if info.is_dir()
                && nested(
                    &path.canonicalize().map_err(|e| e.to_string())?,
                    &destination,
                )
            {
                return Err(tr("元のフォルダーやその配下には転送できません").into());
            }
            if cut
                && let Some(parent) = path.parent()
                && checked.insert(parent)
                && parent
                    .canonicalize()
                    .map_err(|e| e.to_string())?
                    .as_os_str()
                    .eq_ignore_ascii_case(destination.as_os_str())
            {
                return Err(tr("移動元と移動先が同じフォルダーです").into());
            }
            let target = folder.join(name);
            let exists = match target.symlink_metadata() {
                Ok(_) => true,
                Err(e) if e.kind() == ErrorKind::NotFound => false,
                Err(e) => {
                    return Err(format!(
                        "転送先を確認できません。{} ({e})",
                        target.display()
                    ));
                }
            };
            if exists || duplicates.contains(&name.to_ascii_lowercase()) {
                let mut row = Conflict::inspect(index, path, &target, exists, &mut parents);
                if cut && row.parents.is_none() {
                    row.access = Access::SkipOnly;
                }
                // 大文字小文字・短いファイル名等の別名でも、実体が同じなら置換させない。
                if let Some(v) = row.to
                    && !targets.insert(v)
                {
                    repeated.insert(v);
                }
                conflicts.push(row);
            }
        }
        for row in &mut conflicts {
            if row.access == Access::Replace && row.to.is_some_and(|v| repeated.contains(&v)) {
                row.access = Access::Both("同じ転送先を複数の項目が使用します");
            }
        }
        let pending = conflicts.len();
        let phase = if pending > 0 {
            Phase::Choose
        } else if origin == Origin::Drop {
            Phase::Confirm
        } else {
            Phase::Ready
        };
        let review = if cut && phase != Phase::Ready {
            Some(MoveReview::capture(
                &paths,
                &folder,
                &conflicts,
                &mut parents,
                &progress,
            )?)
        } else {
            None
        };
        let merge = if paths.len() == 1 && pending == 1 {
            folder_merge::Plan::inspect(&paths[0], &folder, &conflicts[0], progress.clone())
                .map(Box::new)
        } else {
            None
        };
        let plan = Self {
            progress,
            merge,
            paths,
            folder,
            cut,
            sequence: match origin {
                Origin::Clipboard(n) => Some(n),
                Origin::Drop | Origin::ConfirmedSort => None,
            },
            conflicts,
            review,
            location,
            sources,
            pending,
            replacements: 0,
            phase,
            picker: None,
            expanded: None,
            inspecting: None,
        };
        if phase == Phase::Ready {
            plan.execute()
        } else {
            Ok(Effect::Ask(Question::Transfer(Box::new(plan))))
        }
    }

    fn choose(&mut self, index: Option<usize>, choice: Choice) {
        if !self.choosing() {
            return;
        }
        let rows = match index {
            Some(i) => self.conflicts.get_mut(i..=i).unwrap_or_default(),
            None => self.conflicts.as_mut_slice(),
        };
        for row in rows {
            if !row.access.allows(choice) {
                continue;
            }
            self.pending -= usize::from(row.choice == Choice::Pending);
            self.replacements -= usize::from(row.choice == Choice::Replace);
            row.choice = choice;
            self.pending += usize::from(choice == Choice::Pending);
            self.replacements += usize::from(choice == Choice::Replace);
        }
    }

    pub(super) fn choosing(&self) -> bool {
        self.phase == Phase::Choose
    }

    pub(super) fn advance(&mut self) -> bool {
        if self.pending != 0 {
            return false;
        }
        if self.choosing() && (self.replacements != 0 || self.merging()) {
            self.phase = Phase::Confirm;
            return false;
        }
        self.phase = Phase::Ready;
        true
    }

    pub(super) fn question(&self) -> (&'static str, String, &'static str) {
        if let Some(plan) = self.merge.as_ref().filter(|plan| plan.active) {
            return plan.question(self);
        }
        let verb = if self.cut { "移動" } else { "コピー" };
        if self.replacements != 0 {
            (
                "ファイルの上書き確認",
                format!(
                    "{}\n{}\n{}",
                    self.folder.display(),
                    fill(
                        "同じ名前のファイルが {0} 件あります。上書きしますか？",
                        self.replacements
                    ),
                    tr("置換は元に戻せません。")
                ),
                "上書きする",
            )
        } else {
            (
                "ドロップの確認",
                format!(
                    "{}\n{}",
                    fill(
                        if self.cut {
                            "次の場所に {0} 件の項目を移動しますか？"
                        } else {
                            "次の場所に {0} 件の項目をコピーしますか？"
                        },
                        self.paths.len(),
                    ),
                    self.folder.display()
                ),
                verb,
            )
        }
    }

    pub(super) fn execute(self) -> Result {
        check_cancel(&self.progress)?;
        if self.phase != Phase::Ready || self.pending > 0 {
            return Err("競合の確認が完了していません".into());
        }
        if let Some(sequence) = self.sequence
            && (!self.conflicts.is_empty() || self.merging())
        {
            super::paste_wait::check_sequence(
                sequence,
                shell::clipboard_read().map_err(|e| e.to_string())?.2,
            )?;
        }
        let mut guards = Guards::default();
        let _destination = self
            .location
            .as_ref()
            .map(|d| d.guard(&self.folder))
            .transpose()
            .map_err(|e| format!("転送先を再確認できません。{e}"))?;
        if self.merging() {
            return self.execute_merge();
        }
        let progress = self.progress;
        let mut normal = Vec::new();
        let mut replace = Vec::new();
        let mut replacements = Vec::new();
        let mut skipped = 0;
        let reviewed = self.review.is_some();
        let MoveReview {
            ordinary,
            mut parents,
        } = self.review.unwrap_or_default();
        let mut ordinary = ordinary.into_iter();
        let mut versions = Vec::new();
        let mut rows = self.conflicts.into_iter().peekable();
        for (index, path) in self.paths.into_iter().enumerate() {
            check_cancel(&progress)?;
            if let Some(row) = rows.next_if(|row| row.index == index) {
                if row.choice == Choice::Replace {
                    // 履歴の準備後にすべての置換先を再確認する。
                    replacements.push(row);
                    replace.push(path);
                    continue;
                }
                let target = self
                    .folder
                    .join(path.file_name().ok_or("転送先を確認できません")?);
                row.check(&path, &target, &mut guards)?;
                match row.choice {
                    Choice::Skip => {
                        skipped += 1;
                        continue;
                    }
                    Choice::Both if reviewed => {
                        versions.push(row.from.ok_or("移動元の項目を確認できません")?);
                        parents.push(row.parents.ok_or("移動先のフォルダーを確認できません")?);
                    }
                    _ => {}
                }
            } else if reviewed {
                versions.push(ordinary.next().ok_or("移動元の項目を確認できません")?);
            }
            normal.push(path);
        }
        if normal.is_empty() && replace.is_empty() {
            return Ok(Effect::Notice(fill("{0} 件をスキップしました", skipped)));
        }
        let folder = self.folder;
        let mut folders = HashSet::from([folder.clone()]);
        let all = || normal.iter().chain(&replace);
        if self.cut {
            folders.extend(all().filter_map(|p| p.parent().map(Path::to_owned)));
        }
        // 履歴の準備中にも項目が変わり得るので、最終照合はこの後で行う。
        let mut pending = Vec::new();
        if self.cut {
            let mut cache = ParentCache::default();
            for from in &normal {
                check_cancel(&progress)?;
                if let Some(name) = from.file_name()
                    && let Some(step) = prepare_move(from, &folder.join(name), &mut cache)
                {
                    pending.push(step);
                }
            }
        }
        let verify = |guards: &mut Guards| {
            if reviewed {
                check_moves(
                    &progress,
                    &parents,
                    &normal,
                    &versions,
                    |step| guards.check(step),
                    Version::read_entry,
                )?;
            }
            Ok::<(), String>(())
        };
        verify(&mut guards)?;
        let originals = self.sources;
        let check_source: shell::SourceCheck = Arc::new(move |path| {
            originals.get(path).is_some_and(|expected| {
                expected.is_some()
                    && TransferSource::capture(path, &mut ParentCache::default()) == *expected
            })
        });
        for path in all() {
            check_cancel(&progress)?;
            if !check_source(path) {
                return Err(format!(
                    "転送元の項目または親フォルダーを再確認できません。{}",
                    path.display()
                ));
            }
        }
        let mut locked = Vec::with_capacity(replacements.len());
        for (row, path) in replacements.into_iter().zip(&replace) {
            check_cancel(&progress)?;
            let target = folder.join(path.file_name().ok_or("転送先を確認できません")?);
            let proof = row.proof.ok_or("置換できません")?;
            let replacement = proof.lock(path, &target, self.cut).map_err(|e| {
                format!(
                    "転送元または置換先を再確認できません。{}（{e}）",
                    target.display()
                )
            })?;
            locked.push((replacement, row.parents));
        }
        let mut changed = HashSet::new();
        let mut steps = Vec::new();
        let mut extra_moves = Vec::new();
        check_cancel(&progress)?;
        let mut receipt = shell::Receipt {
            progress: Some(progress.clone()),
            check_source: Some(check_source),
            ..Default::default()
        };
        let result = (|| {
            // 全件をロックできた後でだけ公開する。確定後の退避整理に失敗しても結果は残す。
            for (replacement, movement) in locked {
                check_cancel(&progress)?;
                let name = replacement
                    .to
                    .file_name()
                    .ok_or("置換先を確認できません")?
                    .to_owned();
                let backup = replacement.publish(&progress).map_err(|e| e.to_string())?;
                changed.insert(name);
                if self.cut
                    && let Some(step) = movement
                {
                    extra_moves.push((step.from, step.to));
                }
                backup.discard().map_err(|e| e.to_string())?;
            }
            if !normal.is_empty() {
                check_cancel(&progress)?;
            }
            if self.cut {
                if !replace.is_empty() {
                    // 置換処理が長引いたときも、後続の通常移動を再照合する。
                    verify(&mut guards)?;
                }
                if !normal.is_empty() {
                    let result =
                        shell::transfer_recorded(&normal, &folder, true, true, &mut receipt);
                    steps = Step::renamed_moves(pending, &folder, &receipt.names);
                    changed.extend(receipt.names);
                    result?;
                }
                if skipped == 0 && let Some(sequence) = self.sequence
                    && changed.len() == normal.len() + replace.len()
                    && all().all(|p| matches!(p.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound))
                {
                    shell::complete_cut(sequence);
                }
            } else {
                // 新規コピーも確定時には上書き禁止。確認後に作成された同名項目を守る。
                let result = copies::copy_new(
                    &normal,
                    &folder,
                    None,
                    &mut copies::Budget::default(),
                    &mut steps,
                    &mut receipt,
                );
                changed.extend(receipt.names);
                result?;
            }
            Ok::<(), String>(())
        })();
        let mut note = transfer_note(
            self.cut,
            changed.len(),
            changed.len().saturating_sub(steps.len()),
        );
        if let Err(error) = result {
            let error = transfer_error(&progress, &error);
            if changed.is_empty() && progress.cancelled() {
                return Ok(Effect::Notice(error));
            }
            note.push_str(" / ");
            note.push_str(&error);
        }
        append_skipped(&mut note, skipped);
        let select = if changed.len() == 1 {
            changed
                .into_iter()
                .next()
                .map(|name| (folder.join(name), false))
        } else {
            None
        };
        Ok(Effect::Changed {
            folders,
            record: Arc::new(steps),
            extra_moves,
            note,
            select,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmed_moves_require_every_original_and_destination() {
        // 架空の ID で最後の一件だけのすり替え、親の交換、取得不能を再現する。
        let paths = [PathBuf::from("first.txt"), PathBuf::from("last.txt")];
        let verify = |current_parent: u32, last: Option<u32>| {
            check_moves(
                &shell::TransferProgress::default(),
                &[7],
                &paths,
                &[11, 12],
                |&parent| {
                    if current_parent == parent {
                        Ok(())
                    } else {
                        Err(io::Error::other("親が変更されました"))
                    }
                },
                |path| {
                    if path == paths[0] {
                        Ok(11)
                    } else {
                        last.ok_or_else(|| io::Error::from(ErrorKind::NotFound))
                    }
                },
            )
        };
        assert!(verify(7, Some(12)).is_ok());
        assert!(verify(7, Some(13)).is_err());
        assert!(verify(7, None).is_err());
        assert!(verify(8, Some(12)).is_err());
    }

    // ファイル操作やクリップボードを使用せず、確認画面の遷移だけを再現する。
    fn review(access: &[Access]) -> Paste {
        let conflicts = access
            .iter()
            .enumerate()
            .map(|(index, &access)| Conflict {
                index,
                from: None,
                to: None,
                parents: None,
                proof: None,
                access,
                choice: Choice::Pending,
            })
            .collect();
        Paste {
            progress: Arc::default(),
            merge: None,
            paths: (0..access.len())
                .map(|i| PathBuf::from(format!("{i}.txt")))
                .collect(),
            folder: PathBuf::new(),
            cut: false,
            sequence: None,
            conflicts,
            review: None,
            location: None,
            sources: HashMap::new(),
            pending: access.len(),
            replacements: 0,
            picker: None,
            expanded: None,
            inspecting: None,
            phase: if access.is_empty() {
                Phase::Confirm
            } else {
                Phase::Choose
            },
        }
    }

    #[test]
    fn transfer_worker_uses_request_language_and_keeps_counts_and_error_details() {
        use crate::language::{self, Language};
        let before = language::current();
        for lang in Language::all() {
            lang.with_active(|| {
                let mut note = transfer_note(false, 13, 2);
                append_skipped(&mut note, 7);
                let moved = transfer_note(true, 13, 0);
                assert!(note.contains("13") && note.contains('2') && note.contains('7'));
                assert!(!note.contains("{0}") && moved.contains("13"));
                assert_ne!(moved, transfer_note(false, 13, 0));
                let detail = "資料😀{0}.txt";
                assert!(fill("ドロップ先を確認できません。{0}", detail).contains(detail));
                let Err(message) = Paste::prepare(vec![], PathBuf::new(), false, Origin::Drop)
                else {
                    panic!("空の転送は拒否する")
                };
                assert_eq!(message, tr("転送できる項目がありません"));
                if lang != Language::default() {
                    assert!(!note.contains("件") && !moved.contains("件"));
                    assert_ne!(message, "転送できる項目がありません");
                    assert_ne!(
                        tr("移動元のフォルダーが残っています"),
                        "移動元のフォルダーが残っています"
                    );
                }
            });
            assert_eq!(language::current(), before);
        }
    }

    #[test]
    fn cancelling_a_confirmed_drop_keeps_the_source_and_the_destination_intact() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dest = root.path().join("転送先");
        let path = root.path().join("テスト.txt");
        std::fs::create_dir(&dest)?;
        std::fs::write(&path, b"original")?;
        for cut in [false, true] {
            let progress = Arc::new(shell::TransferProgress::default());
            let request = || {
                Paste::prepare_with_progress(
                    vec![path.clone()],
                    dest.clone(),
                    cut,
                    Origin::Drop,
                    progress.clone(),
                )
            };
            let Ok(Effect::Ask(Question::Transfer(mut plan))) = request() else {
                panic!("転送前に確認する")
            };
            assert!(plan.advance());
            progress.cancel();
            assert!(matches!(plan.execute(), Err(e) if e == tr("転送をキャンセルしました")));
            assert!(matches!(request(), Err(e) if e == tr("転送をキャンセルしました")));
            assert_eq!(std::fs::read(&path)?, b"original");
            assert!(std::fs::read_dir(&dest)?.next().is_none());
            let detail = "一時フォルダーに未確定の項目があります。テスト.txt";
            assert_eq!(transfer_error(&progress, detail), detail);
        }
        Ok(())
    }

    #[test]
    fn drop_reports_the_shell_copy_and_history_on_the_same_progress() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dest = root.path().join("転送先");
        std::fs::create_dir(&dest)?;
        let path = root.path().join("テスト.txt");
        std::fs::write(&path, b"copy")?;
        let progress = Arc::new(shell::TransferProgress::default());
        let Ok(Effect::Ask(Question::Transfer(mut plan))) = Paste::prepare_with_progress(
            vec![path.clone()],
            dest.clone(),
            false,
            Origin::Drop,
            progress.clone(),
        ) else {
            panic!("転送前に確認する")
        };
        assert!(plan.advance());
        let Ok(Effect::Changed { record, .. }) = plan.execute() else {
            panic!("コピーが必要")
        };
        assert_eq!(std::fs::read(dest.join("テスト.txt"))?, b"copy");
        assert_eq!(std::fs::read(&path)?, b"copy");
        assert_eq!(record.len(), 1);
        assert!(matches!(
            progress.stage(),
            shell::TransferStage::Recording { total: 1, .. }
        ));
        Ok(())
    }

    #[test]
    fn external_move_requires_a_stable_source_and_always_asks_before_writing() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dest = root.path().join("移動先");
        std::fs::create_dir(&dest)?;
        let path = root.path().join("元.txt");
        std::fs::write(&path, b"old")?;
        let sources = [TransferSource::capture(&path, &mut ParentCache::default()).unwrap()];
        let request = || {
            Paste::prepare_external_move(vec![path.clone()], dest.clone(), &sources, Arc::default())
        };
        let Ok(Effect::Ask(Question::Transfer(plan))) = request() else {
            panic!("確認が必要")
        };
        assert!(plan.cut && plan.sequence.is_none() && plan.phase == Phase::Confirm);
        drop(plan);
        assert_eq!(std::fs::read(&path)?, b"old");
        std::fs::rename(&path, root.path().join("退避.txt"))?;
        std::fs::write(&path, b"new")?;
        assert!(request().is_err());
        assert_eq!(std::fs::read(&path)?, b"new");
        assert!(std::fs::read_dir(dest)?.next().is_none());
        Ok(())
    }

    #[test]
    fn drop_rejects_a_repeated_source_but_reviews_equal_names_from_distinct_folders()
    -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dest = root.path().join("転送先");
        let other = root.path().join("別");
        std::fs::create_dir(&dest)?;
        std::fs::create_dir(&other)?;
        let a = root.path().join("日程.txt");
        let b = other.join("日程.txt");
        std::fs::write(&a, b"one")?;
        std::fs::write(&b, b"two")?;
        assert!(
            Paste::prepare(
                vec![a.clone(), a.clone()],
                dest.clone(),
                false,
                Origin::Drop
            )
            .is_err()
        );
        let Ok(Effect::Ask(Question::Transfer(plan))) =
            Paste::prepare(vec![a, b], dest.clone(), false, Origin::Drop)
        else {
            panic!("同名の別ファイルは競合として比較する");
        };
        assert_eq!(plan.pending, 2);
        assert!(std::fs::read_dir(dest)?.next().is_none());
        Ok(())
    }

    #[test]
    fn menu_skips_disabled_actions_and_escape_preserves_review() {
        let mut plan = review(&[Access::SkipOnly, Access::Replace]);
        let menu = dialog::Picker {
            index: Some(0),
            position: gpui::Point::default(),
            focus: 3,
        };
        plan.picker = Some(menu);
        assert!(plan.picker_key("down"));
        assert_eq!(plan.picker.unwrap().focus, 1);
        assert!(plan.picker_key("escape"));
        assert!(plan.picker.is_none());
        assert_eq!(plan.pending, 2);
        assert!(plan.choosing());
        plan.picker = Some(menu);
        assert!(plan.picker_key("up"));
        assert!(plan.picker_key("enter"));
        assert_eq!(plan.conflicts[0].choice, Choice::Skip);
        assert_eq!(plan.pending, 1);
        assert!(!plan.picker_key("enter"));
    }

    #[test]
    fn changing_last_target_with_same_size_and_time_stops_the_whole_move() {
        use std::fs;
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("転送先");
        fs::create_dir(&dest).unwrap();
        let paths: Vec<_> = ["資料.txt", "会議.txt"]
            .iter()
            .map(|name| {
                let path = temp.path().join(name);
                fs::write(&path, b"new").unwrap();
                fs::write(dest.join(name), b"old").unwrap();
                path
            })
            .collect();
        let Ok(Effect::Ask(Question::Transfer(mut plan))) =
            Paste::prepare(paths.clone(), dest.clone(), true, Origin::Drop)
        else {
            panic!("置換の比較画面が開かれませんでした");
        };
        plan.choose(None, Choice::Replace);
        assert!(!plan.advance());
        assert!(plan.advance());
        let changed = dest.join("会議.txt");
        let modified = fs::metadata(&changed).unwrap().modified().unwrap();
        fs::write(&changed, b"abc").unwrap();
        fs::File::options()
            .write(true)
            .open(&changed)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert!(plan.execute().is_err());
        for path in paths {
            assert_eq!(fs::read(path).unwrap(), b"new");
        }
        assert_eq!(fs::read(dest.join("資料.txt")).unwrap(), b"old");
        assert_eq!(fs::read(changed).unwrap(), b"abc");
    }

    #[test]
    fn confirmed_replace_and_skip_move_only_the_chosen_file() {
        use std::fs;
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("転送先");
        fs::create_dir(&dest).unwrap();
        let a = temp.path().join("置換.txt");
        let b = temp.path().join("保留.txt");
        for path in [&a, &b] {
            fs::write(path, b"new").unwrap();
            fs::write(dest.join(path.file_name().unwrap()), b"old").unwrap();
        }
        let Ok(Effect::Ask(Question::Transfer(mut plan))) =
            Paste::prepare(vec![a.clone(), b.clone()], dest.clone(), true, Origin::Drop)
        else {
            panic!("置換の比較画面が開かれませんでした");
        };
        plan.choose(Some(0), Choice::Replace);
        plan.choose(Some(1), Choice::Skip);
        assert!(!plan.advance());
        assert!(plan.advance());
        let Effect::Changed {
            record,
            extra_moves,
            ..
        } = plan.execute().unwrap()
        else {
            panic!("置換が実行されませんでした");
        };
        assert!(record.is_empty());
        assert_eq!(extra_moves.len(), 1);
        assert_eq!(extra_moves[0].0, a);
        assert_eq!(extra_moves[0].1, dest.join("置換.txt"));
        assert!(!a.exists());
        assert_eq!(fs::read(b).unwrap(), b"new");
        assert_eq!(fs::read(dest.join("置換.txt")).unwrap(), b"new");
        assert_eq!(fs::read(dest.join("保留.txt")).unwrap(), b"old");
        assert_eq!(fs::read_dir(dest).unwrap().count(), 2);
    }

    #[test]
    fn replacement_needs_an_additional_explicit_confirmation() {
        let mut plan = review(&[Access::Replace, Access::Replace]);
        plan.choose(Some(0), Choice::Replace);
        assert!(!plan.advance());
        assert!(plan.choosing());
        plan.choose(Some(1), Choice::Both);
        assert!(!plan.advance());
        assert!(!plan.choosing());
        assert_eq!(plan.replacements, 1);
        plan.choose(None, Choice::Skip);
        assert_eq!(plan.replacements, 1);
        assert!(plan.advance());
    }

    #[test]
    fn bulk_replace_never_overrides_safety_restrictions() {
        let mut plan = review(&[
            Access::Replace,
            Access::Both("フォルダー"),
            Access::SkipOnly,
        ]);
        plan.choose(None, Choice::Replace);
        assert_eq!(plan.replacements, 1);
        assert_eq!(plan.pending, 2);
        plan.choose(None, Choice::Both);
        assert_eq!(plan.replacements, 0);
        assert_eq!(plan.pending, 1);
        plan.choose(Some(2), Choice::Skip);
        plan.choose(None, Choice::Replace);
        assert_eq!(plan.conflicts[1].choice, Choice::Both);
        assert_eq!(plan.conflicts[2].choice, Choice::Skip);
        assert!(!plan.advance());
    }

    #[test]
    fn clearing_and_skipping_all_does_no_work() {
        let mut plan = review(&[Access::Replace, Access::SkipOnly]);
        plan.choose(None, Choice::Replace);
        plan.choose(None, Choice::Pending);
        assert_eq!(plan.replacements, 0);
        assert_eq!(plan.pending, 2);
        plan.choose(None, Choice::Skip);
        assert!(plan.advance());
        assert!(matches!(plan.execute(), Ok(Effect::Notice(_))));
    }

    #[test]
    fn unconfirmed_drop_and_incomplete_review_cannot_run() {
        assert!(review(&[]).execute().is_err());
        assert!(review(&[Access::Replace]).execute().is_err());
        let mut plan = review(&[Access::Replace]);
        plan.choose(None, Choice::Replace);
        assert!(!plan.advance());
        assert!(plan.execute().is_err());
    }
}
