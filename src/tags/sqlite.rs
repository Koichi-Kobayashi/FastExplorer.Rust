//! 共有タグの正本は WPF の data.db。個人用は表示・編集せず、確認できた移動時のみパスを追従する。
use super::{Edit, Relocations, Tag, Tags, key};
use crate::interop::{file::invalid, tabs::color};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

mod private;
mod retry;

fn busy(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)
    )
}

fn db(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
const DDL: &str = include_str!("../../docs/interoperability/data-v1.sql");

// WPF の GetTaggedItemsAsync と同じく、引用符や Win32 で無効な C0 だけを除去。
// 絵文字をつなぐ U+200D は有効。拡張パスの末尾空白とルートの区切りは残す。
fn stored_path(raw: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    let path = if raw.starts_with(r"\\?\") {
        raw
    } else {
        raw.trim().trim_matches('"')
    };
    let mut result = if path.bytes().any(|b| b < b' ' || b == b'/') {
        Cow::Owned(
            path.chars()
                .filter(|c| *c >= ' ')
                .map(|c| if c == '/' { '\\' } else { c })
                .collect::<String>(),
        )
    } else {
        Cow::Borrowed(path)
    };
    if result.ends_with('\\') && Path::new(result.as_ref()).parent().is_some() {
        let len = result.trim_end_matches('\\').len();
        result.to_mut().truncate(len);
    }
    result
}

fn ordinal(a: &str, b: &str) -> std::cmp::Ordering {
    let a: Vec<_> = a.encode_utf16().collect();
    let b: Vec<_> = b.encode_utf16().collect();
    let result = unsafe { windows::Win32::Globalization::CompareStringOrdinal(&a, &b, true) };
    result.0.cmp(&2)
}

fn open(path: &Path) -> io::Result<Connection> {
    std::fs::create_dir_all(path.parent().ok_or_else(invalid)?)?;
    let c = Connection::open(path).map_err(db)?;
    c.busy_timeout(Duration::from_secs(2)).map_err(db)?;
    c.execute_batch("PRAGMA foreign_keys=ON;").map_err(db)?;
    for name in ["WINDOWS_PATH", "ORDINAL_NOCASE"] {
        c.create_collation(name, ordinal).map_err(db)?;
    }
    // 旧データの解除時だけ明示的に使う。WPF の照合順序・テーブル・索引は変えない。
    c.create_collation("TAG_PATH", |a, b| ordinal(&stored_path(a), &stored_path(b)))
        .map_err(db)?;
    Ok(c)
}

fn version(c: &Connection) -> io::Result<bool> {
    // 2回の問い合わせの間に他方が初期化を完了すると、正しい DB も未知と誤判定してしまう。
    let (meta, any): (bool, bool) = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='meta'),
                EXISTS(SELECT 1 FROM sqlite_master WHERE type='table')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(db)?;
    if !meta {
        return if any { Err(invalid()) } else { Ok(false) };
    }
    let v: Option<String> = c
        .query_row(
            "SELECT value FROM meta WHERE key='schema_version'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db)?;
    if v.as_deref() != Some("1") {
        return Err(invalid());
    }
    Ok(true)
}

fn connect(path: &Path) -> io::Result<Connection> {
    let mut c = open(path)?;
    if !version(&c)? {
        // WAL 切替はトランザクションの外。別プロセスが先に作成してもロック取得後に再確認。
        for retry in 0..=3 {
            match c.execute_batch("PRAGMA journal_mode=WAL;") {
                Ok(()) => break,
                Err(e) if retry < 3 && busy(&e) => std::thread::sleep(Duration::from_millis(25)),
                Err(e) => return Err(db(e)),
            }
        }
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db)?;
        if !version(&tx)? {
            tx.execute_batch(DDL).map_err(db)?;
            tx.execute_batch("INSERT INTO meta(key,value) VALUES ('schema_version','1'),('app_name','FastExplorer'),('app_version','1.0.0'),('created_utc',strftime('%Y-%m-%dT%H:%M:%f0000Z','now'));").map_err(db)?;
        }
        tx.commit().map_err(db)?;
    }
    Ok(c)
}

#[derive(PartialEq, Eq)]
pub(super) struct DefinitionVersion {
    created: String,
    color: String,
    order: i64,
}

fn load_definitions(c: &Connection) -> io::Result<Tags> {
    let mut tags = Tags::default();
    let mut stmt = c
        .prepare(
            "SELECT tag_key_id,display_name,color,sort_order,key,is_system,created_utc
         FROM tag_keys ORDER BY sort_order,display_name",
        )
        .map_err(db)?;
    let mut rows = stmt.query([]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let id = u64::try_from(row.get::<_, i64>(0).map_err(db)?).map_err(|_| invalid())?;
        let version = DefinitionVersion {
            created: row.get(6).map_err(db)?,
            color: row.get(2).map_err(db)?,
            order: row.get(3).map_err(db)?,
        };
        let tag = Tag {
            name: row.get(1).map_err(db)?,
            color: color(&version.color).unwrap_or([59, 130, 246]),
            order: version.order,
        };
        tags.versions.insert(id, version);
        tags.last = tags.last.max(id);
        tags.keys.insert(id, row.get(4).map_err(db)?);
        if row.get::<_, bool>(5).map_err(db)? {
            tags.system.insert(id);
        }
        tags.definitions.insert(id, tag);
        tags.ordered.push(id);
    }
    let mut names = BTreeMap::new();
    for (&id, tag) in &tags.definitions {
        if let Some(other) = names.insert(tag.name.to_lowercase(), id) {
            for key in [other, id] {
                let label = format!(
                    "{} ({})",
                    tags.definitions[&key].name,
                    tags.key_for_id(key).ok_or_else(invalid)?
                );
                tags.labels.insert(key, label);
            }
        }
    }
    Ok(tags)
}

fn load(c: &Connection) -> io::Result<Tags> {
    let mut tags = load_definitions(c)?;
    let mut stmt = c.prepare(
        "SELECT a.path,t.tag_key_id FROM tag_assignments a JOIN tags t USING(tag_id) WHERE t.owner IS NULL",
    ).map_err(db)?;
    let mut rows = stmt.query([]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let raw: String = row.get(0).map_err(db)?;
        let cleaned = stored_path(&raw);
        tags.aliases |= cleaned != raw;
        let path = PathBuf::from(cleaned.as_ref());
        if path.is_absolute() {
            tags.assign(
                u64::try_from(row.get::<_, i64>(1).map_err(db)?).map_err(|_| invalid())?,
                path,
                true,
            )?;
        }
    }
    Ok(tags)
}

// 変更後の状態を同じトランザクションで確認する。各行の描画で全パスを走査せず、
// 一覧に出さない owner 付きタグや読み取れないパスへの割り当ても削除から保護する。
fn load_usage(c: &Connection, tags: &mut Tags) -> io::Result<()> {
    let mut stmt = c
        .prepare(
            "SELECT k.tag_key_id FROM tag_keys k
             WHERE EXISTS (SELECT 1 FROM tags t JOIN tag_assignments a USING(tag_id)
                           WHERE t.tag_key_id=k.tag_key_id)",
        )
        .map_err(db)?;
    let mut rows = stmt.query([]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let id = u64::try_from(row.get::<_, i64>(0).map_err(db)?).map_err(|_| invalid())?;
        tags.in_use.insert(id);
    }
    Ok(())
}

fn add(c: &Connection, id: u64, tag: &Tag) -> io::Result<String> {
    let id = i64::try_from(id).map_err(|_| invalid())?;
    let base = tag.name.to_lowercase().replace([' ', '-'], "_");
    let mut key = base.clone();
    let mut index = 0;
    while c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM tag_keys WHERE key=? COLLATE ORDINAL_NOCASE)",
            [&key],
            |r| r.get::<_, bool>(0),
        )
        .map_err(db)?
    {
        index += 1;
        key = format!("{base}_{index}");
    }
    let [r, g, b] = tag.color;
    c.execute("INSERT INTO tag_keys(tag_key_id,key,display_name,color,sort_order,is_system,created_utc) VALUES(?,?,?,?,?,0,CURRENT_TIMESTAMP)",params![id,key,tag.name,format!("#{r:02X}{g:02X}{b:02X}"),tag.order]).map_err(db)?;
    c.execute("INSERT INTO tags(tag_key_id,owner) VALUES(?,NULL)", [id])
        .map_err(db)?;
    // 同名のキーがあれば連番を付けているので、表示名から再生成せず確定値を返す。
    Ok(key)
}

// WPF の UpdatePathAsync と同じく、元の行を確定してから一括で差し替える。
// 表示用に統合したパスでは、割当ごとの元の表記・日時・tag_id を復元できない。
fn relocate(
    c: &Connection,
    moves: Relocations<'_>,
    mut private: Option<&mut private::Moves<'_>>,
) -> io::Result<bool> {
    if moves.0.is_empty() {
        return Ok(false);
    }
    let mut sources = Vec::new();
    // 移動先にもともとある割当 (None) が最優先。移動元同士の重複は最古の日時を残す。
    let mut destinations: BTreeMap<(PathBuf, i64), Option<(String, String)>> = BTreeMap::new();
    {
        let mut stmt = c
            .prepare(
                "SELECT a.path,a.tag_id,a.assigned_utc,t.owner IS NOT NULL FROM tag_assignments a
             JOIN tags t USING(tag_id) WHERE t.owner IS NULL OR ?1",
            )
            .map_err(db)?;
        let mut rows = stmt.query([private.is_some()]).map_err(db)?;
        while let Some(row) = rows.next().map_err(db)? {
            let original: String = row.get(0).map_err(db)?;
            let cleaned = stored_path(&original);
            let path = Path::new(cleaned.as_ref());
            if !path.is_absolute() {
                continue;
            }
            let id: i64 = row.get(1).map_err(db)?;
            let old = key(path);
            let owned: bool = row.get(3).map_err(db)?;
            let Some(to) = moves.destination(&old, path).filter(|to| {
                !owned
                    || private
                        .as_mut()
                        .is_some_and(|p| p.permits(&original, &old, to))
            }) else {
                destinations.insert((old, id), None);
                continue;
            };
            if !to.is_absolute() {
                return Err(invalid());
            }
            let assigned: String = row.get(2).map_err(db)?;
            let target = (key(&to), id);
            if destinations
                .get(&target)
                .is_none_or(|entry| entry.as_ref().is_some_and(|(time, _)| assigned < *time))
            {
                destinations.insert(
                    target,
                    Some((assigned, to.to_str().ok_or_else(invalid)?.to_owned())),
                );
            }
            sources.push((original, id));
        }
    }
    if sources.is_empty() {
        return Ok(false);
    }
    let mut delete = c
        .prepare("DELETE FROM tag_assignments WHERE path=? AND tag_id=?")
        .map_err(db)?;
    for (path, id) in sources {
        if delete.execute(params![path, id]).map_err(db)? != 1 {
            return Err(invalid());
        }
    }
    let mut insert = c
        .prepare("INSERT INTO tag_assignments(path,tag_id,assigned_utc) VALUES(?,?,?)")
        .map_err(db)?;
    for ((_, id), destination) in destinations {
        if let Some((assigned, path)) = destination
            && insert.execute(params![path, id, assigned]).map_err(db)? != 1
        {
            return Err(invalid());
        }
    }
    Ok(true)
}

fn apply(c: &Connection, mut tags: Tags, edit: Edit) -> io::Result<Tags> {
    // 配置を変えなかった関連付けの日時や owner 付きタグを残すため、差分だけを書き込む。
    let old_paths = tags.paths.clone();
    let old_defs = tags.definitions.clone();
    tags.apply(edit)?;
    for id in old_defs
        .keys()
        .filter(|id| !tags.definitions.contains_key(id))
    {
        let n=c.execute("DELETE FROM tag_keys WHERE tag_key_id=?1 AND is_system=0 AND NOT EXISTS(SELECT 1 FROM tags JOIN tag_assignments USING(tag_id) WHERE tag_key_id=?1)",[*id as i64]).map_err(db)?;
        if n != 1 {
            return Err(io::Error::other(
                "システムタグまたは使用中のタグは削除できません",
            ));
        }
    }
    for (&id, tag) in &tags.definitions {
        match old_defs.get(&id) {
            None => tags.keys.insert(id, add(c, id, tag)?),
            Some(old) if tag != old => {
                let original = &tags.versions.get(&id).ok_or_else(invalid)?.color;
                let [r, g, b] = tag.color;
                let color = if tag.color == old.color {
                    original.clone()
                } else if color(original).is_some() && original.trim_start_matches('#').len() == 8 {
                    // 色を変更しても WPF 側で指定したアルファ値は失わない。
                    format!("{}{r:02X}{g:02X}{b:02X}", &original[..original.len() - 6])
                } else {
                    format!("#{r:02X}{g:02X}{b:02X}")
                };
                let changed = c
                    .execute(
                        "UPDATE tag_keys SET display_name=?,color=?,sort_order=?
                     WHERE tag_key_id=? AND is_system=0",
                        params![tag.name, color, tag.order, id as i64],
                    )
                    .map_err(db)?;
                if changed != 1 {
                    return Err(invalid());
                }
            }
            _ => {}
        }
    }
    // タグごとにパスの大小表記が違う場合や、同じタグに旧版の重複行がある場合も
    // WPF と同じ照合で対象の共有割当をすべて外す。未割当は差分自体が発生しない。
    let comparison = if tags.aliases {
        "TAG_PATH"
    } else {
        "WINDOWS_PATH"
    };
    let mut remove = c
        .prepare(&format!(
            "DELETE FROM tag_assignments WHERE path=? COLLATE {comparison}
         AND tag_id IN (SELECT tag_id FROM tags WHERE tag_key_id=? AND owner IS NULL)"
        ))
        .map_err(db)?;
    for (k, (path, ids)) in &old_paths {
        for id in ids {
            if !tags
                .paths
                .get(k)
                .is_some_and(|(p, v)| p == path && v.contains(id))
                && remove
                    .execute(params![path.to_str().ok_or_else(invalid)?, *id as i64])
                    .map_err(db)?
                    == 0
            {
                return Err(invalid());
            }
        }
    }
    let mut insert=c.prepare("INSERT INTO tag_assignments(path,tag_id,assigned_utc) SELECT ?,tag_id,CURRENT_TIMESTAMP FROM tags WHERE tag_key_id=? AND owner IS NULL LIMIT 1").map_err(db)?;
    for (k, (path, ids)) in &tags.paths {
        for id in ids {
            if !old_paths
                .get(k)
                .is_some_and(|(p, v)| p == path && v.contains(id))
                && insert
                    .execute(params![path.to_str().ok_or_else(invalid)?, *id as i64])
                    .map_err(db)?
                    != 1
            {
                return Err(invalid());
            }
        }
    }
    if old_defs != tags.definitions {
        // 新規作成・色の表記変更も含む、実際に保存された版を次の編集の基準にする。
        let mut saved = load_definitions(c)?;
        saved.paths = tags.paths;
        saved.aliases = tags.aliases;
        return Ok(saved);
    }
    Ok(tags)
}

// 他の窓で最大IDのタグを消すと、次のINSERTで同じ数値IDが再利用される。
// 編集開始時の固定キーと定義を、書込みロックを取ってから対象ごとに照合する。
fn check_targets(before: &Tags, current: &Tags, edit: &Edit) -> io::Result<()> {
    let check = |id: &u64| {
        if before.versions.contains_key(id)
            && before.versions.get(id) == current.versions.get(id)
            && before.key_for_id(*id) == current.key_for_id(*id)
            && before.definitions.get(id) == current.definitions.get(id)
            && before.system.contains(id) == current.system.contains(id)
        {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "タグが変更または削除されました。最新の一覧を確認してください",
            ))
        }
    };
    match edit {
        Edit::Update(id, _) | Edit::Remove(id) | Edit::Assign(id, ..) | Edit::Toggle(id, _) => {
            check(id)
        }
        Edit::Set(_, changes) | Edit::SetTagged(_, changes) => changes.keys().try_for_each(check),
        // これらの処理はUIの数値IDを使用せず、取引内の最新の関連付けを使う。
        Edit::Add(..) | Edit::Rename(..) | Edit::Moved(..) | Edit::Transferred(..) => Ok(()),
    }
}

// タグ結果の一括操作は、一覧やダイアログを開いてから1件でも対象が
// 入れ替わっていれば全体を中止する。ロック待ちが発生した場合だけ再確認する。
fn check_selection(edit: &Edit) -> io::Result<()> {
    if let Edit::Add(_, Some(super::Targets::Selection(selected)))
    | Edit::Assign(_, super::Targets::Selection(selected), _)
    | Edit::Toggle(_, super::Targets::Selection(selected)) = edit
        && !selected.tag_targets_present()
    {
        return Err(io::Error::other("選択内容を確認してください"));
    }
    if let Edit::Add(_, Some(super::Targets::Tagged(selected)))
    | Edit::Assign(_, super::Targets::Tagged(selected), _)
    | Edit::Toggle(_, super::Targets::Tagged(selected))
    | Edit::SetTagged(selected, _) = edit
        && !selected.unchanged()
    {
        return Err(io::Error::other("選択内容を確認してください"));
    }
    Ok(())
}

// 設定スレッドだけが保持する。作業中のトランザクションを描画や通知待ちに持ち越さない。
#[derive(Default)]
pub struct Database(Option<Connection>);

impl Database {
    // 新規プロファイルに限り、設定スレッドで WPF と同じ初期定義を作る。
    // 既存DBを見つけた場合は connect のトランザクションでも再確認して再投入しない。
    pub fn startup(&mut self, root: &Path, legacy: &Path, new_profile: bool) -> io::Result<Tags> {
        if new_profile {
            self.connection(&root.join("data.db"))?;
        }
        self.read(root, legacy)
    }
    fn connection(&mut self, path: &Path) -> io::Result<&mut Connection> {
        if self.0.is_none() {
            self.0 = Some(connect(path)?);
        }
        self.0.as_mut().ok_or_else(invalid)
    }

    pub fn read(&mut self, root: &Path, legacy: &Path) -> io::Result<Tags> {
        let path = root.join("data.db");
        let import = legacy.try_exists()?;
        if !import && !path.try_exists()? {
            return Ok(Tags::default());
        }
        let c = self.connection(&path)?;
        if import
            && !c
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM meta WHERE key='rust_tags_v1')",
                    [],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(db)?
        {
            let prior = Tags::read(legacy)?;
            let tx = c
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(db)?;
            if !version(&tx)? {
                return Err(invalid());
            }
            if tx
                .execute("INSERT OR IGNORE INTO meta VALUES('rust_tags_v1','1')", [])
                .map_err(db)?
                == 1
            {
                let mut current = load(&tx)?;
                let mut ids = BTreeMap::new();
                for (id, tag) in prior.definitions {
                    let found = current
                        .definitions
                        .iter()
                        .find(|(_, v)| v.name.eq_ignore_ascii_case(&tag.name))
                        .map(|(&id, _)| id);
                    let new_id = if let Some(n) = found {
                        n
                    } else {
                        current.last = current.last.checked_add(1).ok_or_else(invalid)?;
                        add(&tx, current.last, &tag)?;
                        current.last
                    };
                    ids.insert(id, new_id);
                }
                for (_, (path, keys)) in prior.paths {
                    for id in keys {
                        let dest = ids.get(&id).ok_or_else(invalid)?;
                        if !current.has(&path, *dest) {
                            tx.execute("INSERT OR IGNORE INTO tag_assignments SELECT ?,tag_id,CURRENT_TIMESTAMP FROM tags WHERE tag_key_id=? AND owner IS NULL LIMIT 1",params![path.to_str().ok_or_else(invalid)?,*dest as i64]).map_err(db)?;
                        }
                    }
                }
            }
            tx.commit().map_err(db)?;
        }
        let tx = c.transaction().map_err(db)?;
        if !version(&tx)? {
            return Err(invalid());
        }
        let mut result = load(&tx)?;
        load_usage(&tx, &mut result)?;
        tx.commit().map_err(db)?;
        Ok(result)
    }

    #[cfg(test)]
    pub fn save(&mut self, root: &Path, before: &Tags, edit: Edit) -> io::Result<Tags> {
        self.save_with_status(root, before, edit, |_, _| false)
            .map(|(tags, _)| tags)
    }

    pub fn save_with_status(
        &mut self,
        root: &Path,
        before: &Tags,
        edit: Edit,
        wait_if_idle: impl FnMut(Duration, bool) -> bool,
    ) -> io::Result<(Tags, bool)> {
        self.save_with_retry(
            root,
            before,
            edit,
            || std::thread::sleep(Duration::from_millis(25)),
            wait_if_idle,
        )
    }

    #[cfg(test)]
    fn save_with_pause(
        &mut self,
        root: &Path,
        before: &Tags,
        edit: Edit,
        pause: impl FnOnce(),
    ) -> io::Result<(Tags, bool)> {
        self.save_with_retry(root, before, edit, pause, |_, _| false)
    }

    fn save_with_retry(
        &mut self,
        root: &Path,
        before: &Tags,
        edit: Edit,
        pause: impl FnOnce(),
        wait_if_idle: impl FnMut(Duration, bool) -> bool,
    ) -> io::Result<(Tags, bool)> {
        check_selection(&edit)?;
        let c = self.connection(&root.join("data.db"))?;
        let (tx, guards) = retry::begin(c, before, &edit, pause, wait_if_idle)?;
        if !version(&tx)? {
            return Err(invalid());
        }
        let moves = edit.relocations();
        // 「再試行でタグの移動を保存」の通知は実際に移動した場合だけ。
        let retried_move = moves.is_some() && guards.is_some();
        let (mut tags, _private_guards) = if let Some(moves) = moves {
            let mut private = private::Moves::new(&edit, guards.as_ref());
            if !relocate(&tx, moves, private.as_mut())? && retried_move {
                // 待機中の変更で全件が対象外になった場合に成功通知を出さない。
                return Err(retry::conflict());
            }
            (load(&tx)?, private)
        } else {
            let current = load(&tx)?;
            check_targets(before, &current, &edit)?;
            (apply(&tx, current, edit)?, None)
        };
        load_usage(&tx, &mut tags)?;
        tx.commit().map_err(db)?;
        Ok((tags, retried_move))
    }
}

#[cfg(test)]
pub fn read(root: &Path, legacy: &Path) -> io::Result<Tags> {
    Database::default().read(root, legacy)
}

#[cfg(test)]
pub fn save(root: &Path, edit: Edit) -> io::Result<Tags> {
    let mut database = Database::default();
    let before = load_definitions(database.connection(&root.join("data.db"))?)?;
    database.save(root, &before, edit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::Targets;

    fn tag(name: &str) -> Tag {
        Tag {
            name: name.into(),
            ..Tag::default()
        }
    }

    #[test]
    fn startup_tags_only_seed_a_fresh_profile_and_keep_stored_keys() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let legacy = root.join("tags-v1.txt");
        let mut database = Database::default();
        assert!(
            database
                .startup(root, &legacy, false)?
                .definitions
                .is_empty()
        );
        assert!(!root.join("data.db").exists());
        let fresh = database.startup(root, &legacy, true)?;
        assert_eq!(fresh.definitions.len(), 5);
        for key in ["home", "hobby", "work", "photos", "important"] {
            assert!(!fresh.can_edit(fresh.id_for_key(key).unwrap()));
        }
        let c = database.0.as_ref().unwrap();
        c.execute(
            "UPDATE tag_keys SET display_name='家庭' WHERE key='home'",
            [],
        )
        .map_err(db)?;
        let next = database.startup(root, &legacy, true)?;
        assert_eq!(next.definitions.len(), 5);
        assert_eq!(
            next.definitions[&next.id_for_key("home").unwrap()].name,
            "家庭"
        );
        Ok(())
    }

    #[test]
    fn wpf_duplicate_names_keep_independent_keys_order_and_alpha() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        save(root, Edit::Add(tag("品質 QA"), None))?;
        let pair = save(root, Edit::Add(tag("品質 QA"), None))?;
        let first = pair.id_for_key("品質_qa").unwrap();
        let other = pair.id_for_key("品質_qa_1").unwrap();
        assert_ne!(pair.label(first), pair.label(other));
        let c = connect(&root.join("data.db"))?;
        c.execute(
            "UPDATE tag_keys SET color='8011aa33',sort_order=-25 WHERE tag_key_id=?",
            [first as i64],
        )
        .map_err(db)?;
        let old = load(&c)?;
        let mut edited = old.definitions[&first].clone();
        assert_eq!(edited.order, -25);
        edited.name = "品質管理".into();
        let renamed = save(root, Edit::Update(first, edited.clone()))?;
        assert_eq!(renamed.key_for_id(first), Some("品質_qa"));
        assert_eq!(renamed.versions[&first].color, "8011aa33");
        assert_eq!(renamed.definitions[&first].order, -25);
        assert_eq!(renamed.label(other), "品質 QA");
        edited.color = [23, 32, 39];
        let recolored = save(root, Edit::Update(first, edited))?;
        assert_eq!(recolored.versions[&first].color, "80172027");
        Ok(())
    }

    #[test]
    fn menu_toggle_uses_current_assignment_without_overwriting_a_reused_key() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let mut db = Database::default();
        let old = save(root, Edit::Add(tag("確認"), None))?;
        let id = old.id_for_key("確認").unwrap();
        let file = root.join("資料.txt");
        let toggle = || Edit::Toggle(id, Targets::Single(file.clone()));
        save(root, Edit::Assign(id, Targets::Single(file.clone()), true))?;
        let off = db.save(root, &old, toggle())?;
        assert!(!off.has(&file, id));
        let on = db.save(root, &off, toggle())?;
        assert!(on.has(&file, id));
        save(root, Edit::Update(id, tag("変更済み")))?;
        assert!(db.save(root, &old, toggle()).is_err());
        Ok(())
    }

    #[test]
    fn old_quoted_tag_paths_are_read_without_rewriting_unrelated_rows() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let c = connect(&root.join("data.db"))?;
        let raw = "  \"C:/資料/\u{001f}👩‍💻/\" ";
        let canonical = r"C:\資料\👩‍💻";
        seed(&c, "home", raw, "2001")?;
        seed(&c, "work", raw, "2002")?;
        let before = load(&c)?;
        let home = before.id_for_key("home").unwrap();
        let work = before.id_for_key("work").unwrap();
        assert!(before.has(Path::new(canonical), home));
        check_rows(&c, &[("home", raw, "2001"), ("work", raw, "2002")])?;
        let updated = save(
            root,
            Edit::Assign(home, Targets::Single(canonical.into()), false),
        )?;
        assert!(updated.has(Path::new(canonical), work));
        check_rows(&c, &[("work", raw, "2002")])?;
        save(root, Edit::Rename(canonical.into(), r"C:\移動先".into()))?;
        check_rows(&c, &[("work", r"C:\移動先", "2002")])
    }

    // WPF から受け取った表記違いと、旧版で重複した行を表示用に統合せず作る。
    fn seed(c: &Connection, key: &str, path: &str, time: &str) -> io::Result<()> {
        let n = c
            .execute(
                "INSERT INTO tag_assignments SELECT ?1,t.tag_id,?2 FROM tags t
             JOIN tag_keys k USING(tag_key_id) WHERE k.key=?3 AND t.owner IS NULL",
                params![path, time, key],
            )
            .map_err(db)?;
        assert_eq!(n, 1);
        Ok(())
    }

    fn check_rows(c: &Connection, expected: &[(&str, &str, &str)]) -> io::Result<()> {
        let mut query = c
            .prepare(
                "SELECT coalesce(t.owner,k.key),a.path,a.assigned_utc
             FROM tag_assignments a JOIN tags t USING(tag_id) JOIN tag_keys k USING(tag_key_id)
             ORDER BY 1,2,3",
            )
            .map_err(db)?;
        let mut rows = query.query([]).map_err(db)?;
        for &(name, path, time) in expected {
            let row = rows.next().map_err(db)?.unwrap();
            assert_eq!(row.get::<_, String>(0).map_err(db)?, name);
            assert_eq!(row.get::<_, String>(1).map_err(db)?, path);
            assert_eq!(row.get::<_, String>(2).map_err(db)?, time);
        }
        assert!(rows.next().map_err(db)?.is_none());
        Ok(())
    }

    #[test]
    fn unassign_removes_mixed_case_and_legacy_duplicates_but_not_private_tags() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let c = connect(&root.join("data.db"))?;
        let original = r"C:\Ärea\Report.txt";
        let variant = r"c:\äREA\REPORT.TXT";
        seed(&c, "home", original, "2001")?;
        seed(&c, "work", variant, "2002")?;
        let before = load(&c)?;
        let home = before.id_for_key("home").unwrap();
        let work = before.id_for_key("work").unwrap();
        let paths = before.search(None, "");
        assert_eq!(paths.len(), 1);
        // SQLite の列挙順に関係なく、一覧の代表表記とは違う方の割当を最初に外す。
        let (remove, keep) = if paths[0].as_ref() == Path::new(original) {
            (work, home)
        } else {
            (home, work)
        };
        let mut database = Database::default();
        database.save(
            root,
            &before,
            Edit::Assign(remove, Targets::Single(original.into()), false),
        )?;
        let reloaded = read(root, &root.join("unused"))?;
        assert!(!reloaded.has(Path::new(variant), remove));
        assert!(reloaded.has(Path::new(original), keep));

        let keep_key = reloaded.key_for_id(keep).unwrap();
        seed(&c, keep_key, r"C:\ÄREA\report.txt", "2003")?;
        seed(&c, "hobby", variant, "2004")?;
        c.execute(
            "INSERT INTO tags(tag_key_id,owner) VALUES(?,'private')",
            [keep as i64],
        )
        .map_err(db)?;
        c.execute(
            "INSERT INTO tag_assignments VALUES(?,?,'2005')",
            params![original, c.last_insert_rowid()],
        )
        .map_err(db)?;
        let changes = [(keep, false)].into();
        database.save(root, &reloaded, Edit::Set(variant.into(), changes))?;
        check_rows(
            &c,
            &[("hobby", variant, "2004"), ("private", original, "2005")],
        )?;
        let after = read(root, &root.join("unused"))?;
        assert!(!after.has(Path::new(variant), keep));
        assert_eq!(after.badges(Path::new(original)).count(), 1);
        Ok(())
    }

    #[test]
    fn ignored_unassignment_rolls_back_the_entire_set() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let c = connect(&root.join("data.db"))?;
        let path = r"C:\資料\file";
        seed(&c, "home", path, "2001")?;
        seed(&c, "work", path, "2002")?;
        let before = load(&c)?;
        let home = before.id_for_key("home").unwrap();
        let work = before.id_for_key("work").unwrap();
        c.execute_batch(
            "CREATE TRIGGER refuse BEFORE DELETE ON tag_assignments
             WHEN OLD.assigned_utc='2002' BEGIN SELECT RAISE(IGNORE); END;",
        )
        .map_err(db)?;
        let edit = || Edit::Set(path.into(), [(home, false), (work, false)].into());
        let mut database = Database::default();
        assert!(database.save(root, &before, edit()).is_err());
        check_rows(&c, &[("home", path, "2001"), ("work", path, "2002")])?;
        c.execute_batch("DROP TRIGGER refuse").map_err(db)?;
        assert!(database.save(root, &before, edit())?.empty());
        check_rows(&c, &[])
    }

    #[test]
    fn moving_shared_tags_keeps_assignment_times_and_existing_destinations() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let c = connect(&root.join("data.db"))?;
        let neighbor = r"C:\DocsExtra\資料.txt";
        seed(&c, "home", r"C:\Docs\資料.txt", "2003")?;
        seed(&c, "home", r"c:\DOCS\資料.txt", "2001")?;
        seed(&c, "work", r"C:\Docs\資料.txt", "2002")?;
        seed(&c, "work", r"D:\ARCHIVE\資料.TXT", "2004")?;
        seed(&c, "hobby", neighbor, "2005")?;
        let moved = save(root, Edit::Rename(r"c:\docs".into(), r"D:\Archive".into()))?;
        assert_eq!(moved.badges(Path::new(r"D:\archive\資料.txt")).count(), 2);
        check_rows(
            &c,
            &[
                ("hobby", neighbor, "2005"),
                ("home", r"D:\Archive\資料.txt", "2001"),
                ("work", r"D:\ARCHIVE\資料.TXT", "2004"),
            ],
        )?;
        let numbered = r"D:\archive\資料 (2).txt";
        let transfer = Edit::Transferred(
            std::sync::Arc::default(),
            std::sync::Arc::new(vec![
                (r"D:\Archive".into(), r"D:\archive".into()),
                (r"D:\Archive\資料.txt".into(), numbered.into()),
            ]),
        );
        save(root, transfer)?;
        check_rows(
            &c,
            &[
                ("hobby", neighbor, "2005"),
                ("home", numbered, "2001"),
                ("work", numbered, "2004"),
            ],
        )
    }

    #[test]
    fn stale_edits_never_touch_a_reused_tag_id() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let mut first = Database::default();
        let mut second = Database::default();
        let draft = first.save(root, &Tags::default(), Edit::Add(tag("品質"), None))?;
        let id = draft.id_for_key("品質").unwrap();
        let work = draft.id_for_key("work").unwrap();
        let deleted = second.save(root, &draft, Edit::Remove(id))?;
        let replacement = second.save(root, &deleted, Edit::Add(tag("検収"), None))?;
        assert_eq!(replacement.id_for_key("検収"), Some(id));
        let path = root.join("資料");
        for edit in [
            Edit::Update(id, tag("上書き")),
            Edit::Remove(id),
            Edit::Assign(id, Targets::Single(path.clone()), true),
            Edit::Set(path.clone(), [(work, true), (id, true)].into()),
        ] {
            let Err(error) = first.save(root, &draft, edit) else {
                panic!("古いIDを使った操作が成功しました");
            };
            assert!(error.to_string().contains("変更または削除"));
            let after = read(root, &root.join("unused"))?;
            assert_eq!(after.key_for_id(id), Some("検収"));
            assert_eq!(after.definitions, replacement.definitions);
            assert!(!after.has(&path, id) && !after.has(&path, work));
        }
        Ok(())
    }

    #[test]
    fn stale_definition_rejects_only_changes_to_the_same_tag() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let before = save(root, Edit::Add(tag("品質"), None))?;
        let id = before.id_for_key("品質").unwrap();
        let mut db = Database::default();
        let mut newer = tag("検収");
        newer.color = [0, 128, 255];
        let saved = db.save(root, &before, Edit::Update(id, newer.clone()))?;
        assert!(
            db.save(root, &before, Edit::Update(id, tag("競合")))
                .is_err()
        );
        assert!(db.save(root, &before, Edit::Remove(id)).is_err());
        let other = save(root, Edit::Add(tag("開発"), None))?;
        let mut ordered = newer;
        ordered.order = 77;
        let latest = db.save(root, &saved, Edit::Update(id, ordered.clone()))?;
        assert_eq!(latest.definitions[&id], ordered);
        assert_eq!(latest.id_for_key("開発"), other.id_for_key("開発"));
        Ok(())
    }

    #[test]
    fn system_tags_allow_assignment_but_never_definition_changes() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let legacy = root.join("tags-v1.txt");
        let c = connect(&root.join("data.db"))?;
        let before = read(root, &legacy)?;
        let id = before.id_for_key("work").unwrap();
        let item = root.join("資料.txt");
        assert!(!before.can_edit(id));
        assert!(!before.can_remove(id));
        let assigned = save(root, Edit::Assign(id, Targets::Single(item.clone()), true))?;
        assert!(assigned.has(&item, id));
        assert!(save(root, Edit::Update(id, tag("変更不可"))).is_err());
        let cleared = save(root, Edit::Set(item.clone(), [(id, false)].into()))?;
        assert!(!cleared.has(&item, id));
        assert!(!cleared.can_remove(id));
        assert!(save(root, Edit::Remove(id)).is_err());
        assert_eq!(
            read(root, &legacy)?.definitions[&id],
            before.definitions[&id]
        );

        // 名前や初期 ID では判別しない。古い読み込み結果を使っても SQL 側で保護する。
        let stale = save(root, Edit::Add(tag("追加"), None))?;
        let other = stale.id_for_key("追加").unwrap();
        assert!(stale.can_edit(other));
        c.execute(
            "UPDATE tag_keys SET is_system=1 WHERE tag_key_id=?",
            [i64::try_from(other).map_err(|_| invalid())?],
        )
        .map_err(db)?;
        assert!(apply(&c, stale, Edit::Update(other, tag("上書き"))).is_err());
        let latest = read(root, &legacy)?;
        assert!(!latest.can_edit(other));
        assert_eq!(latest.definitions[&other].name, "追加");
        Ok(())
    }

    #[test]
    fn only_unassigned_user_tags_can_be_removed_even_with_private_owners() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let legacy = root.join("tags-v1.txt");
        let tags = save(root, Edit::Add(tag("対象"), None))?;
        let id = tags.id_for_key("対象").unwrap();
        let path = root.join("共有");
        assert!(tags.can_remove(id));
        let active = save(root, Edit::Assign(id, Targets::Single(path.clone()), true))?;
        assert!(active.can_edit(id));
        assert!(!active.can_remove(id));
        assert!(save(root, Edit::Remove(id)).is_err());
        let renamed = save(root, Edit::Update(id, tag("別名")))?;
        assert!(renamed.has(&path, id));
        assert!(!renamed.can_remove(id));
        let unused = save(root, Edit::Assign(id, Targets::Single(path), false))?;
        assert!(unused.can_remove(id));

        // 確認画面を開いてから別プロセスが追加した個人用のパスは表示も削除もしない。
        let c = connect(&root.join("data.db"))?;
        c.execute(
            "INSERT INTO tags(tag_key_id,owner) VALUES(?,'private')",
            [i64::try_from(id).map_err(|_| invalid())?],
        )
        .map_err(db)?;
        let private = c.last_insert_rowid();
        c.execute(
            "INSERT INTO tag_assignments VALUES(?,?,CURRENT_TIMESTAMP)",
            params![root.join("個人用").to_string_lossy(), private],
        )
        .map_err(db)?;
        assert!(save(root, Edit::Remove(id)).is_err());
        let current = read(root, &legacy)?;
        assert!(current.search(Some(id), "").is_empty());
        assert!(!current.can_remove(id));
        assert_eq!(
            c.execute("DELETE FROM tag_assignments WHERE tag_id=?", [private])
                .map_err(db)?,
            1
        );
        assert!(read(root, &legacy)?.can_remove(id));
        let removed = save(root, Edit::Remove(id))?;
        assert!(!removed.can_edit(id));
        assert!(!removed.can_remove(id));
        Ok(())
    }

    #[test]
    fn tag_lookup_preserves_the_wpf_key_independently_of_name_and_assignments() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let legacy = root.join("tags-v1.txt");
        let path = root.join("data.db");
        assert_eq!(read(root, &legacy)?.id_for_key("品質"), None);
        assert!(!path.exists());

        // WPF で作成後、表示名だけ変更した場合を再現。DB 内のキーの大小も残す。
        let c = connect(&path)?;
        c.execute(
            "UPDATE tag_keys SET key='Qa_品質', display_name='品質管理' WHERE key='work'",
            [],
        )
        .map_err(db)?;
        drop(c);
        let tags = read(root, &legacy)?;
        let id = tags.id_for_key("qA_品質").unwrap();
        assert_eq!(tags.key_for_id(id), Some("Qa_品質"));
        assert_eq!(tags.definitions[&id].name, "品質管理");
        assert_eq!(tags.id_for_key("品質管理"), None);
        assert_eq!(tags.id_for_key("未登録"), None);
        assert!(tags.search(Some(id), "").is_empty());

        let item = root.join("資料😀.txt");
        let tags = save(root, Edit::Assign(id, Targets::Single(item.clone()), true))?;
        assert_eq!(tags.id_for_key("QA_品質"), Some(id));
        assert!(tags.has(&item, id));
        assert_eq!(tags.search(Some(id), "").len(), 1);
        assert_eq!(tags.id_for_key("未登録"), None);
        Ok(())
    }

    #[test]
    fn new_renamed_imported_and_removed_tags_keep_their_database_keys() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let legacy = root.join("tags-v1.txt");
        let first = save(root, Edit::Add(tag("品質 QA"), None))?;
        let id = first.id_for_key("品質_QA").unwrap();
        assert_eq!(first.key_for_id(id), Some("品質_qa"));
        let renamed = save(root, Edit::Update(id, tag("検証")))?;
        assert_eq!(renamed.key_for_id(id), Some("品質_qa"));
        assert_eq!(renamed.id_for_key("検証"), None);
        // 表示名は異なるが、キーの生成規則では衝突する。実際に保存した連番を使う。
        let second = save(root, Edit::Add(tag("品質-QA"), None))?;
        let other = second.id_for_key("品質_QA_1").unwrap();
        assert_ne!(id, other);
        assert_eq!(second.key_for_id(other), Some("品質_qa_1"));

        // 旧形式には固定キーがない。既存の表示名を再利用し、新規の分は取り込み後のキーを読む。
        let folder = root.join("取引先");
        for name in ["検証", "品質_QA"] {
            Tags::save(
                &legacy,
                Edit::Add(tag(name), Some(Targets::Single(folder.clone()))),
            )?;
        }
        let imported = read(root, &legacy)?;
        let third = imported.id_for_key("品質_qa_2").unwrap();
        assert_eq!(imported.id_for_key("品質_qa"), Some(id));
        assert!(imported.has(&folder, id) && imported.has(&folder, third));
        assert!(!imported.has(&folder, other));
        let removed = save(root, Edit::Remove(other))?;
        assert_eq!(removed.key_for_id(other), None);
        assert_eq!(removed.id_for_key("品質_QA_1"), None);
        let reloaded = read(root, &legacy)?;
        assert_eq!(reloaded.key_for_id(third), Some("品質_qa_2"));
        assert_eq!(reloaded.id_for_key("品質_QA_1"), None);
        Ok(())
    }
}
