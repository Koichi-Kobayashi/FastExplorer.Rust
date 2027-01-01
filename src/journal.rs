//! ウィンドウ内の左右のペインで共有するファイル操作履歴。操作の前後で同一のものと
//! 確認できた項目だけを記録し、再実行の際も名前だけを信用しない。
pub(crate) mod copies;
mod created;
use created::changed;
mod merged;
#[cfg_attr(feature = "gpui", allow(unused_imports))]
pub(crate) use merged::check_shell_merge_source;
pub(crate) use merged::create_directory;
mod parents;
pub(crate) mod permanent;
pub(crate) mod publication;
mod recycled;
pub(crate) mod rename;
use fast_explorer::shell::rename::rename_handle;
pub(crate) use parents::DropLocation;
pub(crate) use parents::Guards;
use parents::Location;
pub use parents::ParentCache;
pub(crate) use parents::TransferSource;
pub use recycled::{RecyclePlan, Recycled, prepare_recycle, restore_from_bin};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    ffi::OsString,
    fs::{File, OpenOptions},
    io,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Weak},
};
use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Version {
    volume: u32,
    file: u64,
    created: u64,
    pub size: u64,
    pub modified: u64,
    pub attrs: u32,
}

fn handle(path: &Path, rename: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options
        .access_mode(FILE_READ_ATTRIBUTES.0 | if rename { DELETE.0 } else { 0 })
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0);
    if rename {
        // 照合から変更完了まで、別の名前変更と書き込みを受け付けない。
        options.share_mode(FILE_SHARE_READ.0);
    }
    options.open(path)
}
fn pair(hi: u32, lo: u32) -> u64 {
    (u64::from(hi) << 32) | u64::from(lo)
}
impl Version {
    // NTFSで直前に消えた名前を再使用すると、移動先で以前の作成日時だけを
    // 引き継ぐことがある。コピー・移動の完了直後だけに使う比較キー。
    // 操作開始時や取り消し前の照合には作成日時を含む Version 全体を使う。
    fn publication_key(self) -> Self {
        Self { created: 0, ..self }
    }

    pub(crate) fn same_directory(self, expected: Self) -> bool {
        self.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0
            && self.attrs == expected.attrs
            && self.volume == expected.volume
            && self.file == expected.file
            && self.created == expected.created
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        Self::inspect(&handle(path, false)?)
    }
    // リンク自体を扱う操作用。上書きや取り消しの可否には read を使う。
    pub(crate) fn read_entry(path: &Path) -> io::Result<Self> {
        Self::inspect_entry(&handle(path, false)?, true)
    }
    pub(crate) fn inspect(file: &File) -> io::Result<Self> {
        Self::inspect_entry(file, false)
    }

    // 削除・ごみ箱移動ではリンク自体も照合する。取り消し履歴には含めない。
    pub(crate) fn inspect_entry(file: &File, allow_links: bool) -> io::Result<Self> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe {
            GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)?;
        }
        let created = info.ftCreationTime;
        let modified = info.ftLastWriteTime;
        let id = pair(info.nFileIndexHigh, info.nFileIndexLow);
        if id == 0
            || (!allow_links
                && (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
                    || info.nNumberOfLinks > 1))
        {
            return Err(io::Error::other("リンクまたは識別できない項目です"));
        }
        Ok(Self {
            volume: info.dwVolumeSerialNumber,
            file: id,
            created: pair(created.dwHighDateTime, created.dwLowDateTime),
            size: pair(info.nFileSizeHigh, info.nFileSizeLow),
            modified: pair(modified.dwHighDateTime, modified.dwLowDateTime),
            attrs: info.dwFileAttributes,
        })
    }
}

// 移動元の子が増減するとフォルダーの更新日時は変わる。ID、作成日時、属性で
// 同じフォルダーか確かめる。名付きストリームは空フォルダーでもデータを持つ。
pub(crate) fn inspect_merge_folder(path: &Path, expected: Version, finish: bool) -> io::Result<()> {
    let directory = handle(path, finish)?;
    let current = Version::inspect(&directory)?;
    if !current.same_directory(expected) {
        return Err(io::Error::other("移動元のフォルダーが入れ替わりました"));
    }
    directory_streams(&directory)?;
    if finish {
        // このハンドルが指す空ディレクトリだけを対象にする。子が1件でも
        // 残っていればWindowsが失敗させる。再帰削除やパスでの再試行はしない。
        dispose(&directory)?;
    }
    Ok(())
}

fn directory_streams(directory: &File) -> io::Result<()> {
    use windows::Win32::Foundation::ERROR_HANDLE_EOF;
    let handle = HANDLE(directory.as_raw_handle());
    // ディレクトリの通常の内容はファイルとして扱わない。ストリームの有無を
    // 確認できないファイルシステムでは、このフォルダーを取り除かない。
    let mut stream = FILE_STREAM_INFO::default();
    let streams = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileStreamInfo,
            std::ptr::from_mut(&mut stream).cast(),
            size_of::<FILE_STREAM_INFO>() as u32,
        )
    };
    match streams {
        Err(e) if e.code() == ERROR_HANDLE_EOF.to_hresult() => {}
        Ok(()) if stream.StreamNameLength == 0 && stream.NextEntryOffset == 0 => {}
        _ => {
            return Err(io::Error::other(
                "フォルダーに別のデータがあるか確認できません",
            ));
        }
    }
    Ok(())
}

// 自前の再開券の回収にも、履歴と同じ差し替え・リンク・追加データの検査を使う。
pub(crate) fn dispose_single_stream(file: &File, expected: Version) -> io::Result<()> {
    if Version::inspect(file)? != expected {
        return Err(changed());
    }
    created::single_stream(file)?;
    dispose(file)
}

// 検証に使ったハンドルだけを操作する。削除に失敗してもパスでやり直さない。
fn dispose(file: &File) -> io::Result<()> {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            std::ptr::from_ref(&disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )?;
    }
    Ok(())
}

#[derive(Clone)]
enum Kind {
    Move,
    // /move はフォルダーを丸ごとハンドルで移動する。親が変わっても
    // 初回と履歴の再実行で同じ監視休止・タブ追従を行う。
    CommandFolderMove,
    Created,
    RemovedFolder(Arc<merged::Access>),
    Copy(Arc<copies::Snapshot>),
    Recycled(Arc<fast_explorer::shell::recycle::Row>),
}

#[derive(Clone)]
pub struct Step {
    kind: Kind,
    pub from: PathBuf,
    pub to: PathBuf,
    version: Version,
    source: Location,
    destination: Location,
}

impl Step {
    // 一覧外のコピーでは、確認した通常ファイルと両方の親をコピー完了まで保持する。
    // 確認画面を表示している間はハンドルを保持しない。
    pub(crate) fn guard_command_copy(&self) -> io::Result<(Guards, File)> {
        if self.source.includes_link()
            || self.destination.includes_link()
            || self.version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0
        {
            return Err(changed());
        }
        let mut parents = Guards::default();
        parents.check(self)?;
        let file = copies::open(&self.from, false)?;
        if Version::inspect(&file)? != self.version
            || !self
                .to
                .symlink_metadata()
                .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        {
            return Err(changed());
        }
        Ok((parents, file))
    }

    pub(crate) fn moves_directory(&self) -> bool {
        self.moves_tags() && self.version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0
    }

    pub(crate) fn follows_folder(&self) -> bool {
        matches!(self.kind, Kind::CommandFolderMove)
            || (self.moves_directory() && self.from.parent() == self.to.parent())
    }

    pub fn changes_bin(&self) -> bool {
        matches!(self.kind, Kind::Recycled(_))
    }

    pub fn moves_tags(&self) -> bool {
        matches!(self.kind, Kind::Move | Kind::CommandFolderMove)
    }

    pub fn confirmed(&self) -> bool {
        Version::read(&self.to).ok() == Some(self.version)
    }

    // タグ保存の再試行では、取り消し・再移動・元の名前の再利用を見逃さない。
    // DB 確定まで移動先の差し替えを防ぎ、ファイルの内容には触れない。
    pub(crate) fn guard_tag_move(&self, forward: bool) -> io::Result<File> {
        let (from, to) = self.paths(forward);
        let file = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .open(to)?;
        if Version::inspect(&file)? != self.version {
            return Err(changed());
        }
        if from.parent() == to.parent() && crate::tags::key(from) == crate::tags::key(to) {
            // 大小文字だけの改名では、元の名前でも同じファイルを開ける場合がある。
            // 待機中に元の綴りへ戻された場合と、別の実体ができた場合を区別する。
            if from == to
                || std::fs::canonicalize(to)?.file_name() != to.file_name()
                || match Version::read(from) {
                    Ok(version) => version != self.version,
                    Err(e) => e.kind() != io::ErrorKind::NotFound,
                }
            {
                return Err(changed());
            }
        } else if !from
            .symlink_metadata()
            .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        {
            return Err(changed());
        }
        Ok(file)
    }

    // 「両方保持」の移動先はShellが決める。通知順も名前の採番規則も仮定せず、
    // 移動前のファイルIDと属性が一致したものだけを、元の選択順で記録する。
    pub fn renamed_moves(
        before: Vec<Self>,
        folder: &Path,
        created: &HashSet<OsString>,
    ) -> Vec<Self> {
        let mut targets = HashMap::new();
        for name in created {
            let path = folder.join(name);
            if let Ok(version) = Version::read(&path) {
                targets.insert(version.publication_key(), (path, version.created));
            }
        }
        before
            .into_iter()
            .filter_map(|mut step| {
                let (to, created) = targets.remove(&step.version.publication_key())?;
                if step.to.parent() != Some(folder)
                    || !matches!(step.from.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
                {
                    return None;
                }
                step.to = to;
                step.version.created = created;
                Some(step)
            })
            .collect()
    }

    pub fn paths(&self, redo: bool) -> (&Path, &Path) {
        if redo {
            (&self.from, &self.to)
        } else {
            (&self.to, &self.from)
        }
    }

    // ハンドルによる改名はUndo/Redoのたびに、元と先のどちらでも発生する。
    // 改名済みの実体を同じハンドルで調べ、他の変更を履歴に取り込まない。
    fn after_rename(&self, file: &File) -> Self {
        let mut next = self.clone();
        if let Ok(current) = Version::inspect(file)
            && current.publication_key() == self.version.publication_key()
        {
            next.version = current;
        }
        next
    }

    fn execute(&self, redo: bool, guards: &mut Guards) -> io::Result<Self> {
        guards.check(self)?;
        match &self.kind {
            Kind::Created => return self.replay_creation(redo),
            Kind::RemovedFolder(access) => return self.replay_merged(redo, access),
            Kind::Copy(snapshot) => {
                if redo {
                    return copies::redo_batch(std::slice::from_ref(self))
                        .pop_front()
                        .ok_or_else(changed)?;
                }
                return self.undo_copy(snapshot);
            }
            Kind::Recycled(row) => return self.replay_recycle(redo, row),
            Kind::Move | Kind::CommandFolderMove => {}
        }
        let (source, dest) = self.paths(redo);
        crate::app::watch::during_rename(source, self.follows_folder(), || {
            let file = handle(source, true)?;
            if Version::inspect(&file)? != self.version {
                return Err(io::Error::other("操作後に項目が変更されました"));
            }
            rename_handle(&file, dest)?;
            Ok(self.after_rename(&file))
        })
    }
}

// 展開時の親のすり替えを防ぐ。子ファイルへの書き込みは妨げない。
pub(crate) fn guard_directory(path: &Path, expected: Version) -> io::Result<File> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .open(path)?;
    if !Version::inspect(&file)?.same_directory(expected) {
        return Err(io::Error::other("展開先のフォルダーが入れ替わりました"));
    }
    Ok(file)
}

pub type Group = Arc<Vec<Step>>;

const MAX_HISTORY: usize = 50;

// スタックを読み書きするのは UI スレッドだけ。ワーカーには対象の操作と
// 再作成後の ID 照合に必要な履歴だけを Arc で渡し、I/O 中のロックを避ける。
#[derive(Clone, Default)]
pub struct History(Rc<RefCell<Stacks>>);

#[derive(Default)]
struct Stacks {
    undo: VecDeque<Group>,
    redo: VecDeque<Group>,
    // 予約中の操作は、結果を受け取るまで元のスタックの先頭に残しておく。
    reservation: Weak<()>,
    // 実行中に他方のペインで完了した操作。空の Some はやり直しの破棄だけを表す。
    pending: Option<VecDeque<Group>>,
}

pub struct Report {
    reservation: Arc<()>,
    pub done: Group,
    // 空集合は移動元だけが該当することを示す。移動先には成功した名前を入れる。
    pub affected: HashMap<PathBuf, Arc<HashSet<OsString>>>,
    failed: Group,
    redo: bool,
    first_error: Option<(PathBuf, String)>,
    following: Option<VecDeque<Group>>,
}

impl Report {
    /// バックグラウンドでの完了後、表示時の言語で件数と最初のエラーを組み立てる。
    pub fn note(&self) -> String {
        use crate::language::{fill, tr};
        if let Some((path, reason)) = &self.first_error {
            format!(
                "{} / {}  {} ({})",
                fill("{0} 件完了", self.done.len()),
                fill("{0} 件失敗", self.failed.len()),
                path.display(),
                tr(reason)
            )
        } else if self.redo {
            fill("{0} 件をやり直しました", self.done.len())
        } else {
            fill("{0} 件を元に戻しました", self.done.len())
        }
    }
}

#[cfg(test)]
pub fn replay(group: &[Step], redo: bool) -> Report {
    replay_steps(group, redo, VecDeque::new(), Arc::new(()))
}

fn replay_steps(
    group: &[Step],
    redo: bool,
    mut following: VecDeque<Group>,
    reservation: Arc<()>,
) -> Report {
    let mut rebound = HashMap::new();
    let mut restored = parents::Recreated::default();
    let mut done = Vec::new();
    let mut failed = Vec::new();
    let mut error = None;
    let mut guards = Guards::default();
    let mut copied = VecDeque::new();
    for i in 0..group.len() {
        let step = &group[if redo { i } else { group.len() - 1 - i }];
        let mut adjusted;
        let step = if restored.affects(step) {
            adjusted = step.clone();
            restored.update(&mut adjusted);
            &adjusted
        } else {
            step
        };
        if redo && copied.is_empty() && matches!(step.kind, Kind::Copy(_)) {
            copied = copies::redo_batch(&group[i..]);
        }
        let result = copied
            .pop_front()
            .unwrap_or_else(|| step.execute(redo, &mut guards));
        match result {
            Ok(next) => {
                // /mkdir でまとめて作った親も Redo で ID が変わる。
                // このグループで再作成に成功した親だけを後続の子へ引き継ぐ。
                if (matches!(step.kind, Kind::RemovedFolder(_)) && !redo)
                    || (matches!(step.kind, Kind::Created) && redo)
                {
                    restored.remember(step.version, next.version);
                }
                if next.version != step.version && !following.is_empty() {
                    rebound.insert(step.version, next.version);
                    if let (Kind::Copy(before), Kind::Copy(after)) = (&step.kind, &next.kind) {
                        before.rebind_descendants(after, &mut rebound);
                    }
                }
                done.push(next);
            }
            Err(e) => {
                error.get_or_insert_with(|| (step.paths(redo).0.to_owned(), e.to_string()));
                failed.push(step.clone());
            }
        }
    }
    if !redo {
        done.reverse();
        failed.reverse();
    }
    // 大量の取り消しでも、パスを整理する作業はここで完了させてから画面へ返す。
    let mut affected: HashMap<PathBuf, Arc<HashSet<OsString>>> = HashMap::new();
    for step in &done {
        let (from, to) = step.paths(redo);
        // ごみ箱から戻すのはUndo側。新規作成やコピーではRedo側に項目が現れる。
        let restored_by_undo = step.changes_bin() || matches!(step.kind, Kind::RemovedFolder(_));
        let disappears = restored_by_undo == redo;
        if (step.moves_tags() || disappears)
            && let Some(parent) = from.parent()
        {
            affected.entry(parent.to_owned()).or_default();
        }
        if !step.moves_tags() && disappears {
            continue;
        }
        if let (Some(parent), Some(name)) = (to.parent(), to.file_name()) {
            Arc::make_mut(affected.entry(parent.to_owned()).or_default()).insert(name.to_owned());
        }
    }
    // 「作成 → 名前変更」をまとめて取り消してから順にやり直すと、再作成時に
    // ファイルIDが変わる。自分が再作成した実体のIDだけを後続の履歴に引き継ぐ。
    if !rebound.is_empty() {
        parents::rebind(&mut following, &rebound);
    }
    Report {
        reservation,
        following: (!rebound.is_empty()).then_some(following),
        affected,
        done: Arc::new(done),
        failed: Arc::new(failed),
        redo,
        first_error: error,
    }
}

fn push(stack: &mut VecDeque<Group>, group: Group) {
    if !group.is_empty() {
        stack.push_back(group);
        if stack.len() > MAX_HISTORY {
            stack.pop_front();
        }
    }
}

impl Stacks {
    fn flush(&mut self) {
        if let Some(pending) = self.pending.take() {
            self.redo.clear();
            for group in pending {
                push(&mut self.undo, group);
            }
        }
    }

    fn executing(&mut self) -> bool {
        // キュー満杯やワーカーの異常終了でも、仕事と結果が破棄されると予約が切れる。
        // 元の操作は取り出していないので、そのまま再試行できる。
        if self.reservation.strong_count() != 0 {
            return true;
        }
        self.flush();
        false
    }

    fn record(&mut self, group: Option<Group>) {
        let target = if self.executing() {
            self.pending.get_or_insert_default()
        } else {
            self.redo.clear();
            &mut self.undo
        };
        if let Some(group) = group {
            push(target, group);
        }
    }

    fn source(&self, redo: bool) -> &VecDeque<Group> {
        if redo { &self.redo } else { &self.undo }
    }
}

impl History {
    pub fn record(&mut self, group: Group) {
        self.0.borrow_mut().record(Some(group));
    }
    pub fn is_executing(&self) -> bool {
        self.0.borrow_mut().executing()
    }
    // メニューの有効判定と実行時の予約で同じ条件を使う。判定だけなら履歴を複製しない。
    pub fn can_replay(&self, redo: bool) -> bool {
        let mut stacks = self.0.borrow_mut();
        !stacks.executing() && !stacks.source(redo).is_empty()
    }
    #[cfg(test)]
    pub fn next(&self, redo: bool) -> Option<Group> {
        self.can_replay(redo).then_some(())?;
        self.0.borrow().source(redo).back().cloned()
    }
    pub fn job(&self, redo: bool) -> Option<impl FnOnce() -> Report + use<>> {
        self.can_replay(redo).then_some(())?;
        let mut stacks = self.0.borrow_mut();
        let mut following = stacks.source(redo).clone();
        let group = following.pop_back()?;
        let reservation = Arc::new(());
        stacks.reservation = Arc::downgrade(&reservation);
        Some(move || replay_steps(&group, redo, following, reservation))
    }
    pub fn invalidate_redo(&mut self) {
        self.0.borrow_mut().record(None);
    }
    pub fn finish(&mut self, redo: bool, report: &Report) {
        let stacks = &mut *self.0.borrow_mut();
        // 同じ結果の二重通知や、別のウィンドウ・古い予約の結果では履歴を動かさない。
        if redo != report.redo
            || !stacks
                .reservation
                .ptr_eq(&Arc::downgrade(&report.reservation))
        {
            return;
        }
        stacks.reservation = Weak::new();
        let (from, to) = if redo {
            (&mut stacks.redo, &mut stacks.undo)
        } else {
            (&mut stacks.undo, &mut stacks.redo)
        };
        from.pop_back();
        if let Some(following) = &report.following {
            from.clone_from(following);
        }
        // 成功した項目だけを反対側に送り、失敗分は再試行できるよう残す。
        push(from, report.failed.clone());
        push(to, report.done.clone());
        stacks.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn renamed(root: &Path, from: &str, to: &str) -> io::Result<Step> {
        let a = root.join(from);
        let b = root.join(to);
        std::fs::write(&a, b"original")?;
        let before = Version::read(&a)?;
        let step = ParentCache::default()
            .prepare(&a, &b, before)
            .ok_or(io::Error::other("親を確認できません"))?;
        std::fs::rename(&a, &b)?;
        assert!(step.confirmed());
        Ok(step)
    }

    #[test]
    fn newest_fifty_groups_survive_even_if_a_queued_job_is_dropped() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let step = renamed(dir.path(), "before", "after")?;
        let mut history = History::default();
        let mut other = history.clone();
        let records: Vec<_> = (0..55).map(|_| Arc::new(vec![step.clone()])).collect();
        for entry in &records {
            history.record(entry.clone());
        }
        let check = |history: &History| {
            let state = history.0.borrow();
            assert_eq!(state.undo.len(), 50);
            assert!(Arc::ptr_eq(&state.undo[0], &records[5]));
            assert!(Arc::ptr_eq(&state.undo[49], &records[54]));
        };
        check(&other);
        let job = history.job(false).unwrap();
        for entry in &records {
            other.record(entry.clone());
        }
        // キューに入らなかった仕事は実行せず破棄される。予約と保留分の双方を確認する。
        drop(job);
        assert!(!other.is_executing());
        check(&history);
        Ok(())
    }

    #[test]
    fn only_the_reserved_result_can_advance_the_shared_stacks() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut left = History::default();
        left.record(Arc::new(vec![renamed(dir.path(), "before", "after")?]));
        let mut right = left.clone();
        let abandoned = left.job(false).unwrap();
        drop(abandoned);
        let job = right.job(false).unwrap();
        assert!(left.is_executing());
        assert!(left.job(false).is_none());
        let report = job();
        assert_eq!(report.done.len(), 1, "{}", report.note());
        // 通知の到着待ちも予約中。異なる方向や前回分の再通知では動かさない。
        left.finish(true, &report);
        assert!(left.job(false).is_none());
        right.finish(false, &report);
        assert!(left.next(false).is_none());
        let redo = left.job(true).unwrap();
        right.finish(false, &report);
        assert!(right.job(true).is_none());
        let applied = redo();
        left.finish(true, &applied);
        right.finish(true, &applied);
        assert!(!right.is_executing());
        assert_eq!(left.0.borrow().undo.len(), 1);
        assert!(right.next(true).is_none());
        assert_eq!(std::fs::read(dir.path().join("after"))?, b"original");
        Ok(())
    }

    #[test]
    fn a_failed_undo_can_be_retried_after_newer_peer_operations() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut left = History::default();
        let mut right = left.clone();
        left.record(Arc::new(vec![renamed(root, "before", "after")?]));
        std::fs::write(root.join("before"), b"occupied")?;

        let job = left.job(false).unwrap();
        right.record(Arc::new(vec![renamed(root, "one", "first")?]));
        let failed = job();
        assert_eq!(failed.failed.len(), 1);
        right.record(Arc::new(vec![renamed(root, "two", "second")?]));
        left.finish(false, &failed);
        assert!(right.next(true).is_none());
        assert_eq!(std::fs::read(root.join("before"))?, b"occupied");
        std::fs::rename(root.join("before"), root.join("elsewhere"))?;

        for name in ["two", "one", "before"] {
            let report = right.job(false).unwrap()();
            assert_eq!(report.done.len(), 1, "{}", report.note());
            right.finish(false, &report);
            assert_eq!(std::fs::read(root.join(name))?, b"original");
        }
        assert!(left.next(false).is_none());
        assert!(left.next(true).is_some());
        Ok(())
    }

    #[test]
    fn peer_writes_discard_redo_only_after_the_undo_result_is_applied() -> io::Result<()> {
        for tracked in [false, true] {
            let dir = tempfile::tempdir()?;
            let mut left = History::default();
            let mut right = left.clone();
            left.record(Arc::new(vec![renamed(dir.path(), "before", "after")?]));
            let report = left.job(false).unwrap()();
            assert_eq!(report.done.len(), 1);
            if tracked {
                right.record(Arc::new(vec![renamed(dir.path(), "one", "two")?]));
            } else {
                right.invalidate_redo();
            }
            left.finish(false, &report);
            assert!(right.next(true).is_none());
            assert_eq!(left.next(false).is_some(), tracked);
        }
        Ok(())
    }

    #[test]
    fn file_with_same_name_and_contents_is_not_the_original() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let step = renamed(root, "old", "new")?;
        std::fs::rename(root.join("new"), root.join("other"))?;
        std::fs::write(root.join("new"), b"original")?;
        assert!(step.execute(false, &mut Guards::default()).is_err());
        assert!(!root.join("old").exists());
        assert!(root.join("other").is_file() && root.join("new").is_file());
        Ok(())
    }

    #[test]
    fn undo_rejects_a_recreated_ancestor_even_when_the_original_parent_is_back() -> io::Result<()> {
        use std::fs;
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(root.join(r"元\内側"))?;
        fs::create_dir(root.join("先"))?;
        let step = renamed(root, r"元\内側\a", r"先\b")?;
        fs::rename(root.join("元"), root.join("退避"))?;
        fs::create_dir(root.join("元"))?;
        fs::rename(root.join(r"退避\内側"), root.join(r"元\内側"))?;
        assert!(step.execute(false, &mut Guards::default()).is_err());
        assert_eq!(fs::read(&step.to)?, b"original");
        assert!(!step.from.exists());
        Ok(())
    }

    #[test]
    fn redo_rejects_replaced_destination_but_allows_unrelated_siblings() -> io::Result<()> {
        use std::fs;
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir(root.join("先"))?;
        let step = renamed(root, "a", r"先\b")?;
        fs::write(root.join(r"先\隣"), b"other")?;
        step.execute(false, &mut Guards::default())?;
        fs::rename(root.join("先"), root.join("前"))?;
        fs::create_dir(root.join("先"))?;
        assert!(step.execute(true, &mut Guards::default()).is_err());
        assert_eq!(fs::read(&step.from)?, b"original");
        assert_eq!(fs::read(root.join(r"前\隣"))?, b"other");
        assert!(!step.to.exists());
        Ok(())
    }

    #[test]
    fn replay_message_follows_the_display_language_without_translating_the_path() -> io::Result<()>
    {
        use crate::language::Language;
        let root = tempfile::tempdir()?;
        let step = renamed(root.path(), "元", "コピー")?;
        let undo = replay(std::slice::from_ref(&step), false);
        let blocked = replay(&[step], false);
        let previous = Language::parse("en-US").activate();
        assert_eq!(undo.note(), "Undo completed (1)");
        assert!(blocked.note().contains("Failed (1)"));
        assert!(blocked.note().contains("コピー"));
        previous.activate();
        Ok(())
    }

    #[test]
    fn changed_volume_or_root_identity_rejects_attribute_save() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let id = Version::read(tmp.path())?;
        assert!(!id.same_directory(Version {
            volume: id.volume ^ 1,
            ..id
        }));
        assert!(!id.same_directory(Version {
            file: id.file ^ 1,
            ..id
        }));
        Ok(())
    }

    #[test]
    fn only_successful_items_can_be_redone() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut history = History::default();
        let steps = vec![
            renamed(root, "前📁.txt", "後📁.txt")?,
            renamed(root, "a", "b")?,
            renamed(root, "c", "d")?,
        ];
        std::fs::write(root.join("a"), b"occupied")?;
        std::fs::write(root.join("d"), b"changed after rename")?;
        history.record(Arc::new(steps));
        let undo = history.job(false).unwrap()();
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert_eq!(
            *undo.affected[root],
            HashSet::from([OsString::from("前📁.txt")])
        );
        history.finish(false, &undo);
        assert_eq!(std::fs::read(root.join("前📁.txt"))?, b"original");
        assert_eq!(std::fs::read(root.join("a"))?, b"occupied");
        assert_eq!(std::fs::read(root.join("d"))?, b"changed after rename");
        assert_eq!(history.next(false).unwrap().len(), 2);
        let redo = history.job(true).unwrap()();
        history.finish(true, &redo);
        assert!(history.next(true).is_none());
        assert_eq!(std::fs::read(root.join("後📁.txt"))?, b"original");
        Ok(())
    }
}
