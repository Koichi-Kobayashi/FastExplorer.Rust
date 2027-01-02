//! 貼り付けとドロップで同じ選択・確認・再照合を使う。
//! 置換では通常版と同じく、比較したファイルを再照合・保護してから確定する。
use super::{After, Effect, Question, Result, completed, nested, prepare_move};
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

#[cfg(not(test))]
mod clipboard {
    pub(super) use super::super::paste_wait::clipboard_sequence;
    pub(super) use fast_explorer::shell::{clipboard_read, complete_cut};
}

// テストでは実際のクリップボードを読み書きせず、再切り取りも再現する。
#[cfg(test)]
mod clipboard {
    use super::*;
    // クリップボード本体はスレッド別だが、移動済みの記録だけはプロセスで共有する。
    pub(super) static CUT_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    thread_local! {
        pub(super) static DATA: std::cell::RefCell<(Vec<PathBuf>, bool, u32)> = Default::default();
    }
    pub(super) fn clipboard_read() -> io::Result<(Vec<PathBuf>, bool, u32)> {
        Ok(DATA.with_borrow(Clone::clone))
    }
    pub(super) fn clipboard_sequence() -> u32 {
        DATA.with_borrow(|data| data.2)
    }
    pub(super) fn complete_cut(sequence: u32) {
        if sequence == clipboard_sequence() {
            DATA.with_borrow_mut(|data| *data = (vec![], false, sequence + 1));
        }
    }
}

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

#[path = "../../transfer/routing.rs"]
mod routing;
use routing::{Mode, Request};

impl Mode {
    // 切り取りとドロップは項目単位で判定する。仕分けで明示した移動には適用しない。
    fn route(paths: &mut Vec<PathBuf>, folder: &Path, cut: bool, origin: Origin) -> Self {
        let request = if !cut {
            Request::Copy
        } else if origin == Origin::ConfirmedSort {
            Request::ExplicitMove
        } else {
            Request::ByRoot
        };
        Self::plan(paths, folder, request, |_, _| {})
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
        mode: Mode,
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
            if !mode.moves(path, folder) {
                continue;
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
    pub(super) tag: Option<Box<crate::gui::special::TagSelection>>,
    pub(super) progress: Arc<shell::TransferProgress>,
    merge: Option<Box<folder_merge::Plan>>,
    paths: Vec<PathBuf>,
    folder: PathBuf,
    mode: Mode,
    excluded: usize,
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
        Self::read_for(folder, progress, expected, None)
    }

    pub(super) fn read_for(
        folder: PathBuf,
        progress: Arc<shell::TransferProgress>,
        expected: Option<u32>,
        tag: Option<Box<crate::gui::special::TagSelection>>,
    ) -> Result {
        check_cancel(&progress)?;
        let (mut paths, cut, sequence) = clipboard::clipboard_read().map_err(|e| e.to_string())?;
        if let Some(expected) = expected {
            super::paste_wait::check_sequence(expected, sequence)?;
        }
        if cut {
            // 元の名前に別ファイルが作成された場合も、属性を取得する前に除外する。
            crate::cut::COMPLETED.retain_pending(sequence, &mut paths);
        }
        Self::prepare_for(
            paths,
            folder,
            cut,
            Origin::Clipboard(sequence),
            progress,
            tag,
        )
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
        Self::prepare_for(paths, folder, cut, origin, progress, None)
    }

    fn prepare_for(
        mut paths: Vec<PathBuf>,
        folder: PathBuf,
        cut: bool,
        origin: Origin,
        progress: Arc<shell::TransferProgress>,
        tag: Option<Box<crate::gui::special::TagSelection>>,
    ) -> Result {
        check_cancel(&progress)?;
        if paths.is_empty() {
            return Err(tr("転送できる項目がありません").into());
        }
        if !crate::file_drop::file_path(&folder) || !folder.is_dir() {
            return Err(tr("転送先のフォルダーが見つかりません").into());
        }
        if paths
            .iter()
            .any(|path| !crate::file_drop::file_path(path) || path.file_name().is_none())
        {
            return Err(tr("転送元のパスを確認できません").into());
        }
        let count = paths.len();
        let mode = Mode::route(&mut paths, &folder, cut, origin);
        let excluded = count - paths.len();
        if paths.is_empty() {
            return Ok(Effect::Notice(fill("{0} 件をスキップしました", excluded)));
        }
        let mut parents = ParentCache::default();
        let location = if origin == Origin::Drop {
            DropLocation::capture(&folder, &paths, || progress.cancelled())
                .map_err(|e| fill("ドロップ先を確認できません。{0}", e))?
        } else {
            DropLocation::for_transfer(&folder, &mut parents)
                .ok_or_else(|| fill("{0} を確認できません。", folder.display()))?
        };
        if let Some(selection) = &tag
            && !selection.paste_target().is_some_and(|(path, source)| {
                path == &folder && source.matches_destination(&location)
            })
        {
            return Err(tr("表示先が変わったため操作を中止しました").into());
        }
        let destination = folder.canonicalize().map_err(|e| e.to_string())?;
        let mut names = HashSet::new();
        let mut duplicates = HashSet::new();
        for path in &paths {
            check_cancel(&progress)?;
            let name = path
                .file_name()
                .ok_or_else(|| tr("転送元のパスを確認できません"))?;
            let key = name.to_ascii_lowercase();
            if !names.insert(key.clone()) {
                duplicates.insert(key);
            }
        }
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
            let identity = source.or_insert_with(|| TransferSource::capture(path, &mut parents));
            let moving = mode.moves(path, &folder);
            if let Some(item) = identity
                && !location.accepts(item, moving && origin != Origin::ConfirmedSort)
            {
                return Err(fill("{0} を確認できません。", folder.display()));
            }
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
            if moving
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
                if moving && row.parents.is_none() {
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
        } else if origin == Origin::Drop || tag.is_some() {
            Phase::Confirm
        } else {
            Phase::Ready
        };
        let review = if mode != Mode::Copy && phase != Phase::Ready {
            Some(MoveReview::capture(
                &paths,
                &folder,
                mode,
                &conflicts,
                &mut parents,
                &progress,
            )?)
        } else {
            None
        };
        let merge = if paths.len() == pending && !matches!(mode, Mode::Mixed { .. }) {
            folder_merge::Plan::inspect(&paths, &folder, &conflicts, progress.clone()).map(Box::new)
        } else {
            None
        };
        let plan = Self {
            tag,
            progress,
            merge,
            paths,
            folder,
            mode,
            excluded,
            sequence: match origin {
                Origin::Clipboard(n) => Some(n),
                Origin::Drop | Origin::ConfirmedSort => None,
            },
            conflicts,
            review,
            location: Some(location),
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
            if let Mode::Mixed { moves, copies } = &mut self.mode {
                // 確認画面の描画ごとに全パスを数え直さず、変更した行だけ反映する。
                let count = if crate::transfer::same_root(&self.paths[row.index], &self.folder) {
                    moves
                } else {
                    copies
                };
                *count += usize::from(row.choice == Choice::Skip);
                *count -= usize::from(choice == Choice::Skip);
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
        let (verb, summary) = match self.mode {
            Mode::Copy => (
                "コピー",
                fill(
                    "次の場所に {0} 件の項目をコピーしますか？",
                    self.paths.len(),
                ),
            ),
            Mode::Move => (
                "移動",
                fill("次の場所に {0} 件の項目を移動しますか？", self.paths.len()),
            ),
            Mode::Mixed { moves, copies } => (
                "続行",
                format!(
                    "{} {} / {} {}",
                    tr("コピー"),
                    crate::language::item_count(copies),
                    tr("移動"),
                    crate::language::item_count(moves)
                ),
            ),
        };
        if self.replacements != 0 {
            (
                "ファイルの上書き確認",
                format!(
                    "{}\n{}\n{}",
                    if matches!(self.mode, Mode::Mixed { .. }) {
                        format!("{}\n{summary}", self.folder.display())
                    } else {
                        self.folder.display().to_string()
                    },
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
                format!("{summary}\n{}", self.folder.display()),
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
            && (self.tag.is_some() || !self.conflicts.is_empty() || self.merging())
        {
            super::paste_wait::check_sequence(
                sequence,
                clipboard::clipboard_read().map_err(|e| e.to_string())?.2,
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
        let mut copying = Vec::new();
        let mut replace = Vec::new();
        let mut replacements = Vec::new();
        let mut skipped = self.excluded;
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
            let moving = self.mode.moves(&path, &self.folder);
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
                    Choice::Both if reviewed && moving => {
                        versions.push(row.from.ok_or("移動元の項目を確認できません")?);
                        parents.push(row.parents.ok_or("移動先のフォルダーを確認できません")?);
                    }
                    _ => {}
                }
            } else if reviewed && moving {
                versions.push(ordinary.next().ok_or("移動元の項目を確認できません")?);
            }
            if moving {
                normal.push(path);
            } else {
                copying.push(path);
            }
        }
        if normal.is_empty() && copying.is_empty() && replace.is_empty() {
            return Ok(Effect::Notice(fill("{0} 件をスキップしました", skipped)));
        }
        let folder = self.folder;
        let mut folders = HashSet::from([folder.clone()]);
        let all = || normal.iter().chain(&replace).chain(&copying);
        folders.extend(
            normal
                .iter()
                .chain(replace.iter().filter(|p| self.mode.moves(p, &folder)))
                .filter_map(|p| p.parent().map(Path::to_owned)),
        );
        // 履歴の準備中にも項目が変わり得るので、最終照合はこの後で行う。
        let mut pending = Vec::new();
        if !normal.is_empty() {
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
            let moving = self.mode.moves(path, &folder);
            let replacement = proof.lock(path, &target, moving).map_err(|e| {
                format!(
                    "転送元または置換先を再確認できません。{}（{e}）",
                    target.display()
                )
            })?;
            locked.push((replacement, row.parents.filter(|_| moving)));
        }
        let mut changed = HashSet::new();
        let mut steps = Vec::new();
        let mut extra_moves = Vec::new();
        let mut copied = 0;
        let mut copy_steps = 0;
        check_cancel(&progress)?;
        let mut receipt = shell::Receipt {
            progress: Some(progress.clone()),
            check_source: Some(check_source),
            track_moves: self.sequence.is_some() && !normal.is_empty(),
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
                if let Some(step) = movement {
                    extra_moves.push((step.from, step.to));
                } else {
                    copied += 1;
                }
                backup.discard().map_err(|e| e.to_string())?;
            }
            if !copying.is_empty() {
                check_cancel(&progress)?;
                // 先にコピーを確定する。失敗した場合は残りの通常移動に進まない。
                let result = copies::copy_new(
                    &copying,
                    &folder,
                    None,
                    &mut copies::Budget::default(),
                    &mut steps,
                    &mut receipt,
                );
                copied += receipt.names.len();
                copy_steps = steps.len();
                changed.extend(receipt.names.drain());
                result?;
            }
            if !normal.is_empty() {
                check_cancel(&progress)?;
                if !replace.is_empty() || !copying.is_empty() {
                    verify(&mut guards)?;
                }
                let result = shell::transfer_recorded(&normal, &folder, true, true, &mut receipt);
                steps.extend(Step::renamed_moves(pending, &folder, &receipt.names));
                changed.extend(receipt.names.drain());
                result?;
            }
            Ok::<(), String>(())
        })();
        // キャンセルや後続項目の失敗でも、確定した移動（置換を含む）は再実行しない。
        // 履歴を作れなかった移動も Shell の完了通知で判別できる。
        if let Some(sequence) = self.sequence
            && self.mode != Mode::Copy
        {
            let moved: Vec<_> = receipt
                .moves
                .into_iter()
                .map(|(from, _)| from)
                .chain(extra_moves.iter().map(|(from, _)| from.clone()))
                .collect();
            let complete = self.mode == Mode::Move
                && result.is_ok()
                && skipped == 0
                && moved.len() == normal.len() + replace.len();
            crate::cut::COMPLETED.mark(sequence, moved, clipboard::clipboard_sequence);
            if complete {
                clipboard::complete_cut(sequence);
            }
        }
        let moved = changed.len().saturating_sub(copied);
        let mut note = Vec::new();
        if copied != 0 || self.mode == Mode::Copy {
            note.push(transfer_note(
                false,
                copied,
                copied.saturating_sub(copy_steps),
            ));
        }
        if moved != 0 || note.is_empty() {
            note.push(transfer_note(
                true,
                moved,
                moved.saturating_sub(steps.len() - copy_steps),
            ));
        }
        let mut note = note.join(" / ");
        if let Err(error) = result {
            let error = transfer_error(&progress, &error);
            if changed.is_empty() && progress.cancelled() {
                return Ok(Effect::Notice(error));
            }
            note.push_str(" / ");
            note.push_str(&error);
        }
        append_skipped(&mut note, skipped);
        let select = Some(After::Transferred(folder, changed));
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
    fn tagged_paste_checks_folder_identity_and_clipboard_before_writing() -> io::Result<()> {
        use crate::gui::special::TagSelection;
        use std::fs;
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("資料😀.txt");
        fs::write(&file, b"new")?;
        let dest = dir.path().join("転送先");
        fs::create_dir(&dest)?;
        let seq = 241;
        clipboard::DATA.with_borrow_mut(|data| *data = (vec![file.clone()], false, seq));
        let read = |tag| Paste::read_for(dest.clone(), Arc::default(), Some(seq), Some(tag));
        let ready = || {
            let Ok(Effect::Ask(Question::Transfer(mut plan))) =
                read(TagSelection::test_folder(&dest))
            else {
                panic!("貼り付け先の確認")
            };
            assert!(plan.advance());
            plan
        };
        let target = dest.join("資料😀.txt");
        let before = TagSelection::test_folder(&dest);
        let after = ready();
        assert!(!target.exists());
        fs::rename(&dest, dir.path().join("退避"))?;
        fs::create_dir(&dest)?;
        assert!(read(before).is_err());
        assert!(after.execute().is_err());
        let changed = ready();
        clipboard::DATA.with_borrow_mut(|data| data.2 += 1);
        assert!(changed.execute().is_err());
        assert!(!target.exists());
        clipboard::DATA.with_borrow_mut(|data| data.2 = seq);
        ready().execute().unwrap();
        assert_eq!(fs::read(&target)?, b"new");
        assert_eq!(fs::read(&file)?, b"new");
        let Ok(Effect::Ask(Question::Transfer(mut conflict))) =
            read(TagSelection::test_folder(&dest))
        else {
            panic!()
        };
        assert_eq!(conflict.pending, 1);
        conflict.choose(None, Choice::Skip);
        assert!(conflict.advance());
        conflict.execute().unwrap();
        clipboard::DATA.with_borrow_mut(|data| *data = Default::default());
        Ok(())
    }

    #[test]
    fn clipboard_copy_rejects_recreated_destination_after_conflict_skip() -> io::Result<()> {
        use std::fs;
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("転送先");
        let previous = temp.path().join("変更前");
        let a = temp.path().join("A.txt");
        let b = temp.path().join("B.txt");
        fs::create_dir(&folder)?;
        fs::write(&a, b"first")?;
        fs::write(&b, b"second")?;
        fs::write(folder.join("B.txt"), b"existing")?;
        clipboard::DATA.with_borrow_mut(|d| *d = (vec![a.clone(), b.clone()], false, 117));
        let Ok(Effect::Ask(Question::Transfer(mut plan))) =
            Paste::read(folder.clone(), Arc::default(), Some(117))
        else {
            panic!("競合確認")
        };
        plan.choose(None, Choice::Skip);
        assert!(plan.advance());
        // 比較された B はスキップするため、B の再照合だけでは A の誤配送を防げない。
        fs::rename(&folder, &previous)?;
        fs::create_dir(&folder)?;
        let result = plan.execute();
        clipboard::DATA.with_borrow_mut(|d| *d = Default::default());
        assert!(result.is_err());
        assert_eq!(fs::read(&a)?, b"first");
        assert_eq!(fs::read(&b)?, b"second");
        assert_eq!(fs::read(previous.join("B.txt"))?, b"existing");
        assert_eq!(fs::read_dir(previous)?.count(), 1);
        assert_eq!(fs::read_dir(folder)?.count(), 0);
        Ok(())
    }

    #[test]
    fn cut_retry_moves_only_pending_files_even_if_the_original_name_is_reused() -> io::Result<()> {
        let _serial = clipboard::CUT_TEST.lock().unwrap();
        use std::fs;
        for (i, choice) in [Choice::Skip, Choice::Replace].into_iter().enumerate() {
            let root = tempfile::tempdir()?;
            let a = root.path().join("A.txt");
            let b = root.path().join("B.txt");
            let first = root.path().join("最初");
            let second = root.path().join("再試行");
            fs::create_dir(&first)?;
            fs::create_dir(&second)?;
            fs::write(&a, b"original")?;
            fs::write(&b, b"pending")?;
            fs::write(first.join("B.txt"), b"existing")?;
            let sequence = 40 + i as u32 * 10;
            let mut paths = vec![a.clone(), b.clone()];
            if choice == Choice::Replace {
                // 置換済みの A とスキップした B も同じ再試行規則を使う。
                fs::write(first.join("A.txt"), b"old")?;
            }
            clipboard::DATA.with_borrow_mut(|d| *d = (paths.clone(), true, sequence));
            let Ok(Effect::Ask(Question::Transfer(mut plan))) =
                Paste::read(first.clone(), Arc::default(), Some(sequence))
            else {
                panic!("競合確認")
            };
            plan.choose(None, Choice::Skip);
            if choice == Choice::Replace {
                plan.choose(Some(0), Choice::Replace);
                assert!(!plan.advance());
            }
            assert!(plan.advance());
            plan.execute().unwrap();
            assert_eq!(fs::read(first.join("A.txt"))?, b"original");
            assert!(!a.exists());
            assert_eq!(fs::read(first.join("B.txt"))?, b"existing");
            assert_eq!(clipboard::clipboard_sequence(), sequence);
            crate::cut::COMPLETED.retain_pending(sequence, &mut paths);
            assert_eq!(paths, std::slice::from_ref(&b));
            fs::write(&a, b"unrelated")?;
            Paste::read(second.clone(), Arc::default(), Some(sequence)).unwrap();
            assert_eq!(fs::read(&a)?, b"unrelated");
            assert!(!second.join("A.txt").exists());
            assert_eq!(fs::read(second.join("B.txt"))?, b"pending");
            assert!(!b.exists());
            assert!(clipboard::clipboard_read()?.0.is_empty());
            clipboard::DATA.with_borrow_mut(|d| *d = (vec![a.clone()], true, sequence + 2));
            Paste::read(second.clone(), Arc::default(), None).unwrap();
            assert_eq!(fs::read(second.join("A.txt"))?, b"unrelated");
        }
        Ok(())
    }

    #[test]
    fn cut_routes_each_drive_and_share_without_changing_explicit_moves() {
        let mut paths = [r"C:\OUT\keep", r"c:\src\A", r"D:\src\B"]
            .map(PathBuf::from)
            .to_vec();
        let dest = Path::new(r"C:\out");
        let mode = Mode::route(&mut paths, dest, true, Origin::Clipboard(42));
        assert_eq!(
            mode,
            Mode::Mixed {
                moves: 1,
                copies: 1
            }
        );
        assert_eq!(paths.len(), 2);
        assert!(mode.moves(&paths[0], dest));
        assert!(!mode.moves(&paths[1], dest));
        let dest = Path::new(r"\\server\Share\out");
        let mut paths = vec![PathBuf::from(r"\\SERVER\other\A")];
        assert_eq!(
            Mode::route(&mut paths, dest, true, Origin::Clipboard(42)),
            Mode::Copy
        );
        assert_eq!(
            Mode::route(&mut paths, dest, true, Origin::ConfirmedSort),
            Mode::Move
        );
        paths.push(PathBuf::from(r"\\SERVER\share\src\B"));
        assert_eq!(
            Mode::route(&mut paths, dest, true, Origin::Clipboard(42)),
            Mode::Mixed {
                moves: 1,
                copies: 1
            }
        );
        assert_eq!(
            Mode::route(&mut paths, dest, false, Origin::Clipboard(42)),
            Mode::Copy
        );
    }

    // 実際に別ボリュームを使うときだけ、専用の一時ディレクトリの親を指定する。
    #[test]
    #[ignore = "FAST_EXPLORER_TEST_SECOND_VOLUME に別ドライブの検証先を指定"]
    fn mixed_cut_preserves_remote_source_and_replays_both_operations() -> io::Result<()> {
        check_mixed_transfer(Origin::Clipboard(0))?;
        check_mixed_transfer(Origin::Drop)
    }

    fn check_mixed_transfer(origin: Origin) -> io::Result<()> {
        let here = tempfile::tempdir()?;
        let other =
            tempfile::tempdir_in(std::env::var_os("FAST_EXPLORER_TEST_SECOND_VOLUME").unwrap())?;
        assert!(!crate::transfer::same_root(here.path(), other.path()));
        let dest = here.path().join("出力");
        std::fs::create_dir(&dest)?;
        let local = here.path().join("A.txt");
        let remote = other.path().join("B.txt");
        let kept = dest.join("C.txt");
        std::fs::write(&local, b"move")?;
        std::fs::write(&remote, b"copy")?;
        std::fs::write(&kept, b"stay")?;
        let paths = vec![remote.clone(), local.clone()];
        let effect = if origin == Origin::Drop {
            let mut parents = ParentCache::default();
            let expected: Vec<_> = paths
                .iter()
                .map(|p| TransferSource::capture(p, &mut parents).unwrap())
                .collect();
            let Ok(Effect::Ask(Question::Transfer(mut plan))) =
                Paste::prepare_external_move(paths, dest.clone(), &expected, Arc::default())
            else {
                panic!("外部からの移動は確認が必要")
            };
            assert_eq!(
                plan.mode,
                Mode::Mixed {
                    moves: 1,
                    copies: 1
                }
            );
            let (_, summary, verb) = plan.question();
            assert_eq!(verb, "続行");
            assert!(summary.contains(tr("移動")) && summary.contains(tr("コピー")));
            assert!(local.exists() && remote.exists());
            assert!(plan.advance());
            plan.execute().unwrap()
        } else {
            let mut paths = paths;
            paths.push(kept.clone());
            Paste::prepare(paths, dest.clone(), true, origin).unwrap()
        };
        let Effect::Changed {
            record,
            folders,
            note,
            ..
        } = effect
        else {
            panic!("混在する項目を転送")
        };
        assert_eq!(record.len(), 2, "{note}");
        assert!(folders.contains(here.path()) && !folders.contains(other.path()));
        assert_eq!(record.iter().filter(|s| s.moves_tags()).count(), 1);
        assert!(!local.exists());
        assert_eq!(std::fs::read(dest.join("A.txt"))?, b"move");
        assert_eq!(std::fs::read(dest.join("B.txt"))?, b"copy");
        assert_eq!(std::fs::read(&remote)?, b"copy");
        let mut history = crate::journal::History::default();
        history.record(record);
        for redo in [false, true] {
            let report = history.job(redo).unwrap()();
            assert_eq!(report.done.len(), 2, "{}", report.note());
            history.finish(redo, &report);
            assert_eq!(local.exists(), !redo);
            assert_eq!(dest.join("A.txt").exists(), redo);
            assert_eq!(dest.join("B.txt").exists(), redo);
            assert_eq!(std::fs::read(&remote)?, b"copy");
            assert_eq!(std::fs::read(&kept)?, b"stay");
        }
        Ok(())
    }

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
            tag: None,
            progress: Arc::default(),
            merge: None,
            paths: (0..access.len())
                .map(|i| PathBuf::from(format!("{i}.txt")))
                .collect(),
            folder: PathBuf::new(),
            mode: Mode::Copy,
            excluded: 0,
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
        assert!(plan.mode == Mode::Move && plan.sequence.is_none() && plan.phase == Phase::Confirm);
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
    fn two_folder_conflicts_never_fall_through_to_shell_overwrite() -> io::Result<()> {
        use std::fs;
        let temp = tempfile::tempdir()?;
        let dest = temp.path().join("受取");
        let names = ["甲", "乙"];
        let mut sources = Vec::new();
        for name in names {
            let src = temp.path().join(name);
            let dst = dest.join(name);
            fs::create_dir(&src)?;
            fs::create_dir_all(&dst)?;
            fs::write(src.join("同名.txt"), b"new")?;
            fs::write(dst.join("同名.txt"), b"old")?;
            sources.push(src);
        }
        for cut in [false, true] {
            let Ok(Effect::Ask(Question::Transfer(mut plan))) =
                Paste::prepare(sources.clone(), dest.clone(), cut, Origin::Drop)
            else {
                panic!("複数の同名フォルダーの確認が必要です");
            };
            // 明示的な結合だけを許し、ファイル用の一括置換には委譲しない。
            assert!(plan.can_merge());
            plan.choose(None, Choice::Replace);
            assert_eq!((plan.pending, plan.replacements), (2, 0));
            assert!(!plan.advance());
            plan.choose(None, Choice::Skip);
            assert!(plan.advance());
            assert!(matches!(plan.execute(), Ok(Effect::Notice(_))));
            for name in names {
                assert_eq!(fs::read(temp.path().join(name).join("同名.txt"))?, b"new");
                assert_eq!(fs::read(dest.join(name).join("同名.txt"))?, b"old");
            }
            assert_eq!(fs::read_dir(&dest)?.count(), 2);
        }
        Ok(())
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
