//! 共有タグは data.db で管理し、既存の Rust 版のテキストは移行時に読む。
//! 表示名を変更しても関連付けが切れないよう、作成時に連番のキーを割り当てる。
pub(crate) mod sqlite;
use crate::{app::SelectedPaths, library::decode};
use std::sync::Arc;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
};
#[cfg(test)]
use {crate::library::encode, std::io::Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    // WPF の表示順は負数を許す。旧テキスト形式の u32 の上限も保持する。
    pub order: i64,
    pub color: [u8; 3],
}

impl Default for Tag {
    fn default() -> Self {
        Self {
            name: String::new(),
            order: 100,
            color: [59, 130, 246],
        }
    }
}

#[derive(Clone)]
pub enum Targets {
    Single(PathBuf),
    Selection(SelectedPaths),
    Tagged(crate::app::tag_view::TaggedSelection),
}

impl Targets {
    fn paths(self) -> Vec<PathBuf> {
        match self {
            Self::Single(path) => vec![path],
            Self::Selection(paths) => paths.collect(),
            Self::Tagged(selected) => selected.paths(),
        }
    }
}

#[derive(Clone)]
pub enum Edit {
    Add(Tag, Option<Targets>),
    Update(u64, Tag),
    Remove(u64),
    Assign(u64, Targets, bool),
    Toggle(u64, Targets),
    Set(PathBuf, BTreeMap<u64, bool>),
    SetTagged(crate::app::tag_view::TaggedSelection, BTreeMap<u64, bool>),
    Rename(PathBuf, PathBuf),
    Moved(Arc<Vec<crate::journal::Step>>, bool),
    Transferred(Arc<Vec<crate::journal::Step>>, Arc<Vec<(PathBuf, PathBuf)>>),
}

struct Relocations<'a>(HashMap<PathBuf, &'a Path>);

impl Edit {
    fn relocations(&self) -> Option<Relocations<'_>> {
        let paths = match self {
            Self::Rename(from, to) => [(key(from), to.as_path())].into(),
            Self::Moved(steps, forward) => steps
                .iter()
                .filter(|s| s.moves_tags())
                .map(|s| {
                    let (from, to) = s.paths(*forward);
                    (key(from), to)
                })
                .collect(),
            Self::Transferred(steps, pairs) => {
                // Shell の通知にファイル ID で再確認できた移動先を優先して重ねる。
                let paths = pairs.iter().map(|(from, to)| (key(from), to.as_path()));
                let verified = steps
                    .iter()
                    .filter(|s| s.moves_tags())
                    .map(|s| (key(&s.from), s.to.as_path()));
                paths.chain(verified).collect()
            }
            _ => return None,
        };
        Some(Relocations(paths))
    }
}

impl Relocations<'_> {
    // 親の移動と「両方保持」による子の採番が重なるときは、最も深い指定を使う。
    fn destination(&self, old: &Path, path: &Path) -> Option<PathBuf> {
        old.ancestors().find_map(|ancestor| {
            let mut to = self.0.get(ancestor)?.to_path_buf();
            to.extend(path.components().skip(ancestor.components().count()));
            Some(to)
        })
    }
}

#[derive(Default)]
pub struct Tags {
    last: u64,
    pub definitions: BTreeMap<u64, Tag>,
    ordered: Vec<u64>,
    // SQLite では表示名が同じでも固定キーが異なる。操作時だけキーを添える。
    labels: BTreeMap<u64, String>,
    // 旧表記を含まない通常のDBでは、元の WINDOWS_PATH 照合をそのまま使う。
    aliases: bool,
    keys: TagKeys,
    // 表示用のRGB・表示順へ変換すると元の値を区別できないので、DBの原文も保持する。
    versions: BTreeMap<u64, sqlite::DefinitionVersion>,
    // WPF のシステムタグもファイルには付けられる。保護するのは定義の編集と削除だけ。
    system: BTreeSet<u64>,
    // 個人用の割り当ても削除を妨げる。画面にはパスを渡さず使用中の ID だけを渡す。
    in_use: BTreeSet<u64>,
    // 比較用のキーとは別に、ユーザーに見せる元の大文字・小文字を保持する。
    paths: BTreeMap<PathBuf, (Arc<Path>, BTreeSet<u64>)>,
}

// WPF の tag: に続くキーは表示名の変更後も変わらない。
// SQLite の元の表記を残し、検索用にだけ Windows の大文字変換を使う。
#[derive(Default)]
struct TagKeys {
    by_id: BTreeMap<u64, String>,
    by_key: BTreeMap<String, u64>,
}

impl TagKeys {
    fn insert(&mut self, id: u64, key: String) {
        self.by_key.insert(crate::interop::file::upper(&key), id);
        self.by_id.insert(id, key);
    }

    fn remove(&mut self, id: u64) {
        if let Some(key) = self.by_id.remove(&id) {
            self.by_key.remove(&crate::interop::file::upper(&key));
        }
    }
}

pub(crate) fn key(path: &Path) -> PathBuf {
    match path.to_str() {
        Some(s) => PathBuf::from(crate::interop::file::upper(s)),
        None => path.to_owned(),
    }
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "タグの名前、番号、関連付けを確認してください",
    )
}

impl Tags {
    pub fn id_for_key(&self, key: &str) -> Option<u64> {
        self.keys
            .by_key
            .get(&crate::interop::file::upper(key))
            .copied()
    }

    pub fn key_for_id(&self, id: u64) -> Option<&str> {
        self.keys.by_id.get(&id).map(String::as_str)
    }

    pub fn label(&self, id: u64) -> &str {
        self.labels.get(&id).map_or_else(
            || {
                self.definitions
                    .get(&id)
                    .map_or("", |tag| tag.name.as_str())
            },
            String::as_str,
        )
    }

    pub fn can_edit(&self, id: u64) -> bool {
        self.definitions.contains_key(&id) && !self.system.contains(&id)
    }

    pub fn can_remove(&self, id: u64) -> bool {
        self.can_edit(id) && !self.in_use.contains(&id)
    }

    fn check_edit(&self, id: u64) -> io::Result<()> {
        if !self.definitions.contains_key(&id) {
            return Err(invalid());
        }
        if self.system.contains(&id) {
            return Err(io::Error::other("システムタグは編集・削除できません"));
        }
        Ok(())
    }

    // 一覧の各行でソートし直さず、定義の更新時にだけ表示用の順番を作る。
    pub fn ordered(&self) -> impl Iterator<Item = (&u64, &Tag)> {
        self.ordered
            .iter()
            .filter_map(|id| self.definitions.get_key_value(id))
    }

    pub fn badges(&self, path: &Path) -> impl Iterator<Item = &Tag> {
        self.paths.get(&key(path)).into_iter().flat_map(|(_, ids)| {
            self.ordered()
                .filter(move |(id, _)| ids.contains(id))
                .map(|(_, tag)| tag)
        })
    }

    pub fn has(&self, path: &Path, id: u64) -> bool {
        self.paths
            .get(&key(path))
            .is_some_and(|(_, ids)| ids.contains(&id))
    }

    // 選択数×タグ数の照合を避ける。表示中のフォルダーに割り当てがなければ、
    // 全選択時でも1件も名前を取り出さない。ファイルやDBへの問い合わせはしない。
    pub(crate) fn menu_counts<'a>(
        &self,
        folder: &Path,
        names: impl Iterator<Item = &'a std::ffi::OsStr>,
    ) -> BTreeMap<u64, usize> {
        let mut counts = BTreeMap::new();
        let parent = key(folder);
        let here = self
            .paths
            .range(parent.clone()..)
            .next()
            .is_some_and(|(path, _)| path.starts_with(&parent));
        if !here {
            return counts;
        }
        let mut path = parent;
        for name in names {
            path.push(key(Path::new(name)));
            if let Some((_, ids)) = self.paths.get(&path) {
                for id in ids {
                    *counts.entry(*id).or_default() += 1;
                }
            }
            path.pop();
        }
        counts
    }

    pub(crate) fn tagged_menu_counts<'a>(
        &self,
        paths: impl Iterator<Item = &'a Path>,
    ) -> BTreeMap<u64, usize> {
        let mut counts = BTreeMap::new();
        for path in paths {
            if let Some((_, ids)) = self.paths.get(&key(path)) {
                for id in ids {
                    *counts.entry(*id).or_default() += 1;
                }
            }
        }
        counts
    }

    pub fn empty(&self) -> bool {
        self.paths.is_empty()
    }

    // 表示用の一覧は共有タグだけ。履歴で確認した移動は個人用だけの DB でも
    // 保存する。定義削除の保護に使う集合を再利用し、起動時の問い合わせは増やさない。
    pub(crate) fn follows_move(&self, steps: &[crate::journal::Step], has_receipts: bool) -> bool {
        (!self.empty() && has_receipts)
            || ((!self.empty() || !self.in_use.is_empty()) && steps.iter().any(|s| s.moves_tags()))
    }

    pub fn search(&self, filter: Option<u64>, query: &str) -> Vec<Arc<Path>> {
        let q = query.trim().to_lowercase();
        self.paths
            .values()
            .filter(|(path, ids)| {
                filter.is_none_or(|id| ids.contains(&id))
                    && (q.is_empty()
                        || path.to_string_lossy().to_lowercase().contains(&q)
                        || ids
                            .iter()
                            .any(|id| self.definitions[id].name.to_lowercase().contains(&q)))
            })
            .map(|(p, _)| p.clone())
            .collect()
    }

    fn define(&mut self, id: u64, mut tag: Tag) -> io::Result<()> {
        tag.name = tag.name.trim().to_owned();
        if id == 0
            || id > self.last
            || tag.name.is_empty()
            || tag.name.contains(char::is_control)
            || tag.name.chars().count() > 80
        {
            return Err(invalid());
        }
        // 固定キーのない旧テキスト形式では同名のタグを識別できない。
        if self.versions.is_empty()
            && self
                .definitions
                .iter()
                .any(|(&k, t)| k != id && t.name.to_lowercase() == tag.name.to_lowercase())
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "同じ名前のタグがあります",
            ));
        }
        if self.definitions.contains_key(&id) {
            self.ordered.retain(|&key| key != id);
        }
        let index = self.ordered.partition_point(|key| {
            let other = &self.definitions[key];
            (other.order, &other.name) < (tag.order, &tag.name)
        });
        self.ordered.insert(index, id);
        self.definitions.insert(id, tag);
        Ok(())
    }

    fn assign(&mut self, id: u64, path: PathBuf, add: bool) -> io::Result<()> {
        if !self.definitions.contains_key(&id) || !path.is_absolute() {
            return Err(invalid());
        }
        let k = key(&path);
        if add {
            self.paths
                .entry(k)
                .or_insert_with(|| (path.into(), BTreeSet::new()))
                .1
                .insert(id);
        } else if let Some((_, ids)) = self.paths.get_mut(&k) {
            ids.remove(&id);
            if ids.is_empty() {
                self.paths.remove(&k);
            }
        }
        Ok(())
    }

    fn apply(&mut self, edit: Edit) -> io::Result<()> {
        match edit {
            Edit::Add(tag, targets) => {
                self.last = self.last.checked_add(1).ok_or_else(invalid)?;
                self.define(self.last, tag)?;
                if let Some(targets) = targets {
                    self.apply(Edit::Assign(self.last, targets, true))?
                }
            }
            Edit::Update(id, tag) => {
                self.check_edit(id)?;
                self.define(id, tag)?;
            }
            Edit::Remove(id) => {
                self.check_edit(id)?;
                // 保存時は画面を開いた時点の情報を信用せず、最新の割り当てで照合する。
                if self.paths.values().any(|(_, ids)| ids.contains(&id)) {
                    return Err(io::Error::other("使用中のタグは削除できません"));
                }
                self.definitions.remove(&id);
                self.keys.remove(id);
                self.ordered.retain(|&n| n != id);
            }
            Edit::Assign(id, targets, add) => {
                // 全選択の場合も、パスの展開は設定用スレッドで行う。
                for path in targets.paths() {
                    self.assign(id, path, add)?;
                }
            }
            Edit::Toggle(id, targets) => {
                // WPFと同じく書き込みロック下の最新の割り当てから一度だけ決定する。
                // 一部だけに付いている場合は全件に付け、全件に付いていれば外す。
                let paths = targets.paths();
                if paths.is_empty() {
                    return Err(invalid());
                }
                let add = !paths.iter().all(|path| self.has(path, id));
                for path in paths {
                    self.assign(id, path, add)?;
                }
            }
            Edit::SetTagged(selected, changes) => {
                let paths = selected.paths();
                let [path] = paths.as_slice() else {
                    return Err(invalid());
                };
                self.apply(Edit::Set(path.clone(), changes))?;
            }
            Edit::Set(path, changes) => {
                // ダイアログを開いている間に別ウィンドウで付いたタグは残す。
                if changes.keys().any(|id| !self.definitions.contains_key(id)) {
                    return Err(invalid());
                }
                for (id, add) in changes {
                    self.assign(id, path.clone(), add)?;
                }
            }
            Edit::Rename(..) | Edit::Moved(..) | Edit::Transferred(..) => {
                self.relocate(edit.relocations().ok_or_else(invalid)?);
            }
        }
        Ok(())
    }

    fn relocate(&mut self, mapping: Relocations<'_>) {
        for (old, (path, ids)) in std::mem::take(&mut self.paths) {
            let target = mapping.destination(&old, &path);
            let (k, p) = if let Some(to) = target {
                (key(&to), to.into())
            } else {
                (old, path)
            };
            self.paths
                .entry(k)
                .or_insert_with(|| (p, BTreeSet::new()))
                .1
                .extend(ids);
        }
    }

    pub fn read(file: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut lines = text.lines();
        let number = |n: &str| n.parse::<u64>().map_err(|_| invalid());
        let mut tags = Self {
            last: number(lines.next().ok_or_else(invalid)?)?,
            ..Self::default()
        };
        for line in lines {
            let fields: Vec<_> = line.split('\t').collect();
            match fields.as_slice() {
                ["T", id, rgb, name] | ["T", id, rgb, name, _] => {
                    let order = fields
                        .get(4)
                        .map(|n| n.parse::<i64>().map_err(|_| invalid()))
                        .transpose()?
                        .unwrap_or(100);
                    let id = number(id)?;
                    if tags.definitions.contains_key(&id) || rgb.len() != 6 {
                        return Err(invalid());
                    }
                    let [_, r, g, b] = u32::from_str_radix(rgb, 16)
                        .map_err(|_| invalid())?
                        .to_be_bytes();
                    tags.define(
                        id,
                        Tag {
                            name: name.to_string(),
                            order,
                            color: [r, g, b],
                        },
                    )?;
                }
                ["P", id, path] => tags.assign(number(id)?, decode(path)?, true)?,
                _ => return Err(invalid()),
            }
        }
        Ok(tags)
    }

    #[cfg(test)]
    pub fn save(file: &Path, edit: Edit) -> io::Result<Self> {
        let _lock = crate::settings::lock(file)?;
        let mut tags = Self::read(file)?;
        if matches!(
            edit,
            Edit::Rename(..) | Edit::Moved(..) | Edit::Transferred(..)
        ) && tags.empty()
        {
            return Ok(tags);
        }
        tags.apply(edit)?;
        let tmp = file.with_extension("tmp");
        let mut out = io::BufWriter::new(fs::File::create(&tmp)?);
        writeln!(out, "{}", tags.last)?;
        for (id, tag) in &tags.definitions {
            let [r, g, b] = tag.color;
            writeln!(
                out,
                "T\t{id}\t{r:02x}{g:02x}{b:02x}\t{}\t{}",
                tag.name, tag.order
            )?;
        }
        for (path, ids) in tags.paths.values() {
            let path = encode(path);
            for id in ids {
                writeln!(out, "P\t{id}\t{path}")?;
            }
        }
        out.flush()?;
        drop(out);
        fs::rename(tmp, file)?;
        Ok(tags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tag(name: &str) -> Tag {
        Tag {
            name: name.into(),
            ..Default::default()
        }
    }

    // 削除後のパスの再利用を隔離ファイルとメモリ上のタグで再現する。
    // 現行の互換形式はパスだけを保存し、ごみ箱からの復元と新規作成を区別できない。
    #[test]
    fn missing_then_recreated_path_inherits_the_existing_assignment() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("資料.txt");
        fs::write(&path, "元")?;
        let original = crate::journal::Version::read(&path)?;
        let mut tags = Tags::default();
        tags.apply(Edit::Add(tag("確認"), Some(Targets::Single(path.clone()))))?;
        let visible = || {
            tags.search(Some(1), "")
                .iter()
                .any(|p| p.metadata().is_ok())
        };
        assert!(visible());
        fs::rename(&path, tmp.path().join("退避"))?;
        assert!(!visible());
        assert!(tags.has(&path, 1));
        fs::write(&path, "別のファイル")?;
        assert_ne!(original, crate::journal::Version::read(&path)?);
        assert!(visible());
        assert_eq!(tags.badges(&path).next().unwrap().name, "確認");
        Ok(())
    }

    #[test]
    fn tags_follow_renamed_parent_and_search_by_name_or_path() -> io::Result<()> {
        let mut tags = Tags::default();
        let path = PathBuf::from(r"C:\work\見積😀.txt");
        tags.apply(Edit::Add(
            tag("要確認"),
            Some(Targets::Single(path.clone())),
        ))?;
        tags.apply(Edit::Add(tag("保留"), None))?;
        tags.apply(Edit::Assign(2, Targets::Single(path.clone()), true))?;
        tags.apply(Edit::Update(1, tag("確認中")))?;
        assert!(tags.apply(Edit::Update(2, tag("確認中"))).is_err());
        tags.apply(Edit::Rename(r"C:\WORK".into(), r"C:\資料".into()))?;
        let new = Path::new(r"c:\資料\見積😀.txt");
        assert!(!tags.has(&path, 1));
        assert_eq!(tags.badges(new).count(), 2);
        assert_eq!(tags.search(Some(1), "確認").len(), 1);
        assert_eq!(tags.search(None, "見積").len(), 1);
        assert!(tags.apply(Edit::Remove(1)).is_err());
        assert!(tags.has(new, 1));
        tags.apply(Edit::Assign(1, Targets::Single(new.into()), false))?;
        tags.apply(Edit::Remove(1))?;
        tags.apply(Edit::Assign(2, Targets::Single(new.into()), false))?;
        assert!(tags.empty());
        Ok(())
    }

    #[test]
    fn merge_uses_exact_numbered_name_before_folder_mapping() -> io::Result<()> {
        let mut tags = Tags::default();
        let file = PathBuf::from(r"C:\元\資料\項目.txt");
        let folder = PathBuf::from(r"C:\元\資料");
        let dest = PathBuf::from(r"D:\先\資料");
        let numbered = dest.join("項目 (2).txt");
        tags.apply(Edit::Add(
            tag("ファイル"),
            Some(Targets::Single(file.clone())),
        ))?;
        tags.apply(Edit::Add(
            tag("フォルダー"),
            Some(Targets::Single(folder.clone())),
        ))?;
        tags.apply(Edit::Transferred(
            Arc::default(),
            Arc::new(vec![(folder, dest.clone()), (file, numbered.clone())]),
        ))?;
        assert!(tags.has(&numbered, 1));
        assert!(tags.has(&dest, 2));
        assert!(!tags.has(&dest.join("項目.txt"), 1));
        Ok(())
    }

    #[test]
    fn legacy_tags_use_default_order_and_keep_assignment_when_reordered() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("tags.txt");
        fs::write(&file, "2\nT\t1\t112233\tB\nT\t2\t223344\tA\n")?;
        let tags = Tags::read(&file)?;
        assert_eq!(
            tags.ordered()
                .map(|(_, t)| t.name.as_str())
                .collect::<Vec<_>>(),
            ["A", "B"]
        );
        for id in [1, 2] {
            Tags::save(
                &file,
                Edit::Assign(id, Targets::Single(root.path().into()), true),
            )?;
        }
        let mut updated = tag("B");
        updated.order = 0;
        Tags::save(&file, Edit::Update(1, updated))?;
        let tags = Tags::read(&file)?;
        assert_eq!(
            tags.badges(root.path())
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>(),
            ["B", "A"]
        );
        Ok(())
    }

    #[test]
    fn assignment_changes_are_atomic_and_follow_move_undo_redo() -> io::Result<()> {
        use crate::journal::{ParentCache, Version};
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("tags.txt");
        let from = temp.path().join("資料😀.txt");
        let dir = temp.path().join("移動先");
        fs::create_dir(&dir)?;
        let to = dir.join("資料😀.txt");
        fs::write(&from, "test")?;
        for name in ["A", "B", "別窓で追加"] {
            Tags::save(
                &file,
                Edit::Add(tag(name), Some(Targets::Single(from.clone()))),
            )?;
        }
        let before = fs::read(&file)?;
        assert!(
            Tags::save(
                &file,
                Edit::Set(from.clone(), [(1, false), (33, true)].into())
            )
            .is_err()
        );
        assert_eq!(fs::read(&file)?, before);
        let mut data = Tags::save(
            &file,
            Edit::Set(from.clone(), [(1, false), (2, true)].into()),
        )?;
        assert!(!data.has(&from, 1) && data.has(&from, 2) && data.has(&from, 3));
        let version = Version::read(&from)?;
        let step = ParentCache::default().prepare(&from, &to, version).unwrap();
        fs::rename(&from, &to)?;
        assert!(step.confirmed());
        let steps = Arc::new(vec![step]);
        for forward in [true, false, true] {
            data.apply(Edit::Moved(steps.clone(), forward))?;
            assert_eq!(data.has(&to, 2), forward);
            assert_eq!(data.has(&from, 3), !forward);
        }
        Ok(())
    }

    #[test]
    fn tags_preserve_other_window_edits_and_invalid_data() -> io::Result<()> {
        // タグのテストデータと排他用の .lock を同じ一時フォルダーで片付ける。
        let root = tempfile::tempdir()?;
        let file = root.path().join("tags.txt");
        let path = Path::new(r"C:\データ\TEST");
        Tags::save(
            &file,
            Edit::Add(tag("赤"), Some(Targets::Single(path.into()))),
        )?;
        Tags::save(&file, Edit::Add(tag("青"), None))?;
        let tags = Tags::read(&file)?;
        assert!(tags.has(path, 1));
        assert_eq!(tags.definitions.len(), 2);
        fs::write(&file, "broken")?;
        assert!(Tags::save(&file, Edit::Remove(2)).is_err());
        assert_eq!(fs::read_to_string(file)?, "broken");
        Ok(())
    }
}
