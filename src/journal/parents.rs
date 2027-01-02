//! ファイルが元と同じでも、親が入れ替わると取り消し先が別の場所になる。
//! ルートから直接の親までの識別子を保存し、実行直前に同じ順で確認する。
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Identity {
    volume: u32,
    file: u64,
    created: u64,
}

fn directory(
    path: &Path,
    follow: bool,
    lock: bool,
    pin_link: bool,
) -> io::Result<(File, Identity, bool)> {
    let mut options = OpenOptions::new();
    let mut flags = FILE_FLAG_BACKUP_SEMANTICS;
    if !follow {
        flags |= FILE_FLAG_OPEN_REPARSE_POINT;
    }
    if pin_link {
        // 照合後にジャンクションの行き先を書き換えられないようにする。
        options.share_mode(FILE_SHARE_READ.0);
    } else if lock && path.parent().is_some() {
        // 取り消しの照合中だけ親自体の削除・移動を止める。子の読み書きは妨げない。
        options.share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0);
    }
    let file = options
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(flags.0)
        .open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)? };
    let id = Identity {
        volume: info.dwVolumeSerialNumber,
        file: pair(info.nFileIndexHigh, info.nFileIndexLow),
        created: pair(
            info.ftCreationTime.dwHighDateTime,
            info.ftCreationTime.dwLowDateTime,
        ),
    };
    if id.file == 0 || info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
        return Err(io::Error::other("親フォルダーの実体を確認できません"));
    }
    Ok((
        file,
        id,
        info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Parent {
    entry: Identity,
    target: Option<Identity>,
}

fn inspect(path: &Path, mut leases: Option<&mut Vec<File>>, pin_link: bool) -> io::Result<Parent> {
    let (file, entry, link) = directory(path, false, leases.is_some(), pin_link)?;
    if let Some(leases) = leases.as_mut() {
        leases.push(file);
    }
    // ジャンクションなどの場合は、リンク自体とリンク先の両方を比較する。
    let target = if link {
        let (file, target, _) = directory(path, true, leases.is_some(), false)?;
        if let Some(leases) = leases {
            leases.push(file);
        }
        Some(target)
    } else {
        None
    };
    Ok(Parent { entry, target })
}

fn chain(folder: &Path) -> impl Iterator<Item = &Path> {
    folder.ancestors().collect::<Vec<_>>().into_iter().rev()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Location(Arc<[Parent]>);

// タブのパスが同じでも、ホバーから確定までにフォルダーが替わることがある。
// 確認を待つ間はIDだけを保持し、転送中は祖先を移動できないようにする。
#[derive(Clone)]
pub(crate) struct DropLocation {
    location: Location,
    access: u32,
}

impl DropLocation {
    // 貼り付け・仕分けでは同じ親への複製も許す。ドロップ固有のアクセス検査を
    // 要求せず、実行までの祖先の差し替えを防ぐための情報だけを記録する。
    pub(crate) fn for_transfer(folder: &Path, cache: &mut ParentCache) -> Option<Self> {
        Some(Self {
            location: cache.capture(folder)?,
            access: 0,
        })
    }

    // 同じドライブ文字の配下でも、ジャンクションやマウント先が別ボリュームなら
    // 自動判定した移動を実行しない。実行直前に勝手にコピーへ変更することもしない。
    pub(crate) fn accepts(&self, item: &TransferSource, move_by_root: bool) -> bool {
        let resolved = |parent: &Parent| parent.target.unwrap_or(parent.entry);
        if item.kind & FILE_ATTRIBUTE_DIRECTORY.0 != 0
            && self
                .location
                .0
                .iter()
                .any(|p| p.entry == item.entry || resolved(p) == item.entry)
        {
            return false;
        }
        !move_by_root
            || self.location.0.last().is_some_and(|parent| {
                let dest = resolved(parent);
                dest.volume == item.entry.volume && item.parent.0.last().map(resolved) != Some(dest)
            })
    }

    fn ancestors(folder: &Path, cancelled: impl Fn() -> bool) -> io::Result<Vec<Parent>> {
        if !folder.is_absolute() || cancelled() {
            return Err(changed());
        }
        let mut ancestors = Vec::new();
        for part in chain(folder) {
            if matches!(
                part.components().next_back(),
                Some(std::path::Component::ParentDir)
            ) {
                return Err(changed());
            }
            let (_, entry, link) = directory(part, false, false, false)?;
            if link || cancelled() {
                return Err(changed());
            }
            ancestors.push(Parent {
                entry,
                target: None,
            });
        }
        Ok(ancestors)
    }

    // コマンド欄で別の作成先を指定した場合も、ドロップ先と同様に
    // リンクを経由しない親だけを確認し、必要な追加権限を検査する。
    pub(crate) fn for_creation(
        folder: &Path,
        kind: fast_explorer::shell::NewItem,
    ) -> io::Result<Self> {
        use fast_explorer::shell::NewItem;
        let result = Self {
            location: Location(Self::ancestors(folder, || false)?.into()),
            access: match kind {
                NewItem::Folder => FILE_ADD_SUBDIRECTORY.0,
                NewItem::TextFile => FILE_ADD_FILE.0,
            },
        };
        result.guard(folder)?;
        Ok(result)
    }

    pub(crate) fn capture(
        folder: &Path,
        paths: &[PathBuf],
        cancelled: impl Fn() -> bool,
    ) -> io::Result<Self> {
        if paths.is_empty() {
            return Err(changed());
        }
        let ancestors = Self::ancestors(folder, &cancelled)?;
        let ids: HashSet<_> = ancestors
            .iter()
            .map(|p| (p.entry.volume, p.entry.file))
            .collect();
        let dest = ancestors.last().ok_or_else(changed)?.entry;
        let mut checked = HashSet::new();
        let mut access = 0;
        for path in paths {
            if cancelled()
                || !path.is_absolute()
                || path.file_name().is_none()
                || crate::file_drop::blocked(path, folder)
            {
                return Err(changed());
            }
            let parent = path.parent().ok_or_else(changed)?;
            if checked.insert(parent) {
                let (_, id, _) = directory(parent, true, false, false)?;
                if (id.volume, id.file) == (dest.volume, dest.file) {
                    return Err(changed());
                }
            }
            let meta = std::fs::symlink_metadata(path)?;
            if meta.is_dir() {
                let (_, id, _) = directory(path, true, false, false)?;
                if ids.contains(&(id.volume, id.file)) {
                    return Err(changed());
                }
                access |= FILE_ADD_SUBDIRECTORY.0;
            } else {
                access |= FILE_ADD_FILE.0;
            }
        }
        let result = Self {
            location: Location(ancestors.into()),
            access,
        };
        result.guard(folder)?;
        Ok(result)
    }

    pub(crate) fn guard(&self, folder: &Path) -> io::Result<Vec<File>> {
        let mut leases = Vec::new();
        self.location.guard_folder(folder, &mut leases)?;
        // 実際の作成は行わず、必要な追加権限だけをOSに問い合わせる。
        if self.access != 0 {
            OpenOptions::new()
                .access_mode(self.access)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
                .open(folder)?;
        }
        Ok(leases)
    }
}

// 取り消し履歴を作れないハードリンクや再解析ポイントも、転送時は項目自体を照合する。
// 親の情報は同じ場所のファイルで共有し、確認画面が開いている間はロックを持たない。
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TransferSource {
    parent: Location,
    entry: Identity,
    kind: u32,
}

impl TransferSource {
    // タグ結果では、異なる親の同名ファイルも別々の対象になる。
    // 一覧を読み込んだ時点の ID と親を、削除計画に実際に保存した値と照合する。
    pub(super) fn matches_step(&self, step: &Step) -> bool {
        self.parent == step.source
            && self.entry == step.version.into()
            && self.kind
                == step.version.attrs
                    & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_REPARSE_POINT.0)
    }

    pub(crate) fn matches_destination(&self, location: &DropLocation) -> bool {
        let Some((dir, ancestors)) = location.location.0.split_last() else {
            return false;
        };
        self.kind == FILE_ATTRIBUTE_DIRECTORY.0
            && self.entry == dir.entry
            && self.parent.0.as_ref() == ancestors
    }

    pub(crate) fn capture(path: &Path, parents: &mut ParentCache) -> Option<Self> {
        let parent = parents.capture(path.parent()?)?;
        let version = Version::inspect_entry(&handle(path, false).ok()?, true).ok()?;
        Some(Self {
            parent,
            entry: version.into(),
            kind: version.attrs & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_REPARSE_POINT.0),
        })
    }
}

#[derive(Default)]
pub struct ParentCache(HashMap<PathBuf, Option<Location>>);
impl ParentCache {
    // 同じ場所からの一括移動では、親を開く回数と履歴のメモリが件数倍にならないよう共有する。
    pub(super) fn capture(&mut self, folder: &Path) -> Option<Location> {
        if let Some(saved) = self.0.get(folder) {
            return saved.clone();
        }
        let parents = chain(folder)
            .map(|p| inspect(p, None, false))
            .collect::<io::Result<Vec<_>>>();
        let saved = parents.ok().map(|parents| Location(parents.into()));
        self.0.insert(folder.into(), saved.clone());
        saved
    }

    pub fn prepare(&mut self, from: &Path, to: &Path, version: Version) -> Option<Step> {
        let source = self.capture(from.parent()?)?;
        let destination = self.capture(to.parent()?)?;
        Some(Step {
            from: from.into(),
            to: to.into(),
            version,
            kind: Kind::Move,
            source,
            destination,
        })
    }
}

impl From<Version> for Identity {
    fn from(v: Version) -> Self {
        Self {
            volume: v.volume,
            file: v.file,
            created: v.created,
        }
    }
}

// 結合の取り消しでは、親を作り直した直後に子の移動が続く。
// 当該操作で確認して再作成した親のIDだけを引き継ぎ、同名の別物は受け入れない。
#[derive(Default)]
pub(super) struct Recreated(HashMap<Identity, Version>);

impl Recreated {
    pub(super) fn remember(&mut self, old: Version, new: Version) {
        if old.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            self.0.insert(old.into(), new);
        }
    }

    fn changed(&self, location: &Location) -> bool {
        !self.0.is_empty() && location.0.iter().any(|p| self.0.contains_key(&p.entry))
    }

    pub(super) fn affects(&self, step: &Step) -> bool {
        !self.0.is_empty()
            && (self.0.contains_key(&step.version.into())
                || self.changed(&step.source)
                || self.changed(&step.destination))
    }

    pub(super) fn update(&self, step: &mut Step) {
        // 子の増減でディレクトリの更新日時は変わるため、作成時のIDで照合する。
        if let Some(&new) = self.0.get(&step.version.into()) {
            step.version = new;
        }
        for location in [&mut step.source, &mut step.destination] {
            if self.changed(location) {
                for parent in Arc::make_mut(&mut location.0) {
                    if let Some(&new) = self.0.get(&parent.entry) {
                        parent.entry = new.into();
                    }
                }
            }
        }
    }
}

pub(super) fn rebind(following: &mut VecDeque<Group>, rebound: &HashMap<Version, Version>) {
    let mut dirs = Recreated::default();
    for (&old, &new) in rebound {
        dirs.remember(old, new);
    }
    for group in following {
        if !group
            .iter()
            .any(|step| rebound.contains_key(&step.version) || dirs.affects(step))
        {
            continue;
        }
        for step in Arc::make_mut(group) {
            if let Some(&version) = rebound.get(&step.version) {
                step.version = version;
            }
            dirs.update(step);
        }
    }
}

impl Location {
    pub(super) fn includes_link(&self) -> bool {
        self.0.iter().any(|parent| parent.target.is_some())
    }

    // 一覧外の操作で、大文字・小文字や短い別名を使って現在の一覧の
    // 照合を迂回させない。表示中のフォルダー自身やその祖先も対象外とする。
    pub(super) fn allows_external_change(&self, source: &Location, item: Version) -> bool {
        !self.includes_link()
            && !source.includes_link()
            && self.0.last() != source.0.last()
            && !self.contains(item)
    }

    // 文字の大小や短い別名が違っても、実体が同じなら自分の配下には移動できない。
    pub(super) fn contains(&self, item: Version) -> bool {
        self.0.iter().any(|parent| parent.entry == item.into())
    }

    pub(super) fn on_same_volume(&self, item: Version) -> bool {
        self.0
            .last()
            .is_some_and(|parent| parent.entry.volume == item.volume)
    }

    // 同じ操作の準備時に取得した、同一の親と祖先の記録を共有しているか。
    pub(super) fn shared(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn guard(&self, path: &Path, leases: &mut Vec<File>) -> io::Result<()> {
        self.guard_folder(
            path.parent()
                .ok_or_else(|| io::Error::other("親フォルダーがありません"))?,
            leases,
        )
    }

    pub(super) fn guard_folder(&self, folder: &Path, leases: &mut Vec<File>) -> io::Result<()> {
        let changed = || io::Error::other("親フォルダーが入れ替わりました");
        let mut expected = self.0.iter();
        for parent in chain(folder) {
            let saved = expected.next().ok_or_else(changed)?;
            if inspect(parent, Some(leases), saved.target.is_some())? != *saved {
                return Err(changed());
            }
        }
        if expected.next().is_some() {
            return Err(changed());
        }
        Ok(())
    }
}

// 連続する同じ移動元・移動先の照合をまとめる。別の組に移る時点でハンドルを閉じる。
#[derive(Default)]
pub(crate) struct Guards {
    locations: Option<(Location, Location)>,
    files: Vec<File>,
}
impl Guards {
    pub(crate) fn check(&mut self, step: &Step) -> io::Result<()> {
        if let Some((from, to)) = &self.locations
            && from.shared(&step.source)
            && to.shared(&step.destination)
        {
            return Ok(());
        }
        self.locations = None;
        self.files.clear();
        let mut files = Vec::new();
        step.source.guard(&step.from, &mut files)?;
        if !step.source.shared(&step.destination) {
            step.destination.guard(&step.to, &mut files)?;
        }
        self.files = files;
        self.locations = Some((step.source.clone(), step.destination.clone()));
        Ok(())
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    #[test]
    fn physical_target_cannot_turn_an_implicit_move_into_cross_volume_deletion() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("移動先");
        std::fs::create_dir(&folder)?;
        let file = temp.path().join("元");
        std::fs::write(&file, b"keep")?;
        let mut parents = ParentCache::default();
        let mut item = TransferSource::capture(&file, &mut parents).unwrap();
        let target = DropLocation::for_transfer(&folder, &mut parents).unwrap();
        let same = DropLocation::for_transfer(temp.path(), &mut parents).unwrap();
        assert!(target.accepts(&item, true));
        assert!(!same.accepts(&item, true));
        assert!(same.accepts(&item, false));
        item.entry.volume ^= 1;
        assert!(!target.accepts(&item, true));
        assert!(target.accepts(&item, false));
        let parent = TransferSource::capture(temp.path(), &mut parents).unwrap();
        assert!(!target.accepts(&parent, false));
        assert!(!target.accepts(&parent, true));
        Ok(())
    }
}
