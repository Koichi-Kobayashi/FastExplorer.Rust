//! 検証専用。通常の data.db は開かない。既存の共有タグへの割り当てだけが対象。
//! 終了時に初回の読み取りから他プロセスによる変更がないことを確認し、差分を一括反映する。
use super::{Library, Profile, tag_import};
use crate::{
    interop::file::invalid,
    journal::Version,
    tags::{
        key,
        sqlite::reading::{self, db},
    },
};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsStr,
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

pub(super) const OPT_IN: &str = "FAST_EXPLORER_GPUI_TEST_TAG_WRITES";
pub(super) const DB: &str = "gpui-test-data.db";
pub(super) const SESSION: &str = "gpui-test-session-v1.json";

impl Profile {
    pub(super) fn testing_tags(&self) -> bool {
        self.path.as_deref().and_then(Path::file_name) == Some(OsStr::new(SESSION))
    }

    pub(super) fn save_with_tags(&mut self, next: Value, lib: &Library) -> io::Result<()> {
        if !self.testing_tags() || self.warning.is_some() {
            return self.write(next);
        }
        let Some(snapshot) = lib.tag_copy.as_ref() else {
            if lib.tag_import_pending && lib.tags.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "検証用の共有タグを読み込んでいます。読み込み後に再試行してください",
                ));
            }
            return Err(io::Error::other("検証用の共有タグが読み込まれていません"));
        };
        let path = self.path.as_ref().ok_or_else(invalid)?.with_file_name(DB);
        // JSON の排他取得と比較に失敗した窓は、SQLite にも書き込まない。
        self.write_checked(next, || snapshot.apply(&path, lib))
    }
}

// JSON も DB も通常版から完全に分ける。リンク経由で既存の DB を参照することも許可しない。
pub(super) fn check_root(root: &Path) -> io::Result<()> {
    if !root.is_absolute() || root.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(invalid());
    }
    for part in root.ancestors() {
        let meta = fs::symlink_metadata(part)?;
        if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(invalid());
        }
    }
    let path = root.join(SESSION);
    if path.try_exists()? {
        Version::read(&path)?;
    }
    if !root.join(DB).is_file() {
        return Err(io::Error::other("検証用の gpui-test-data.db がありません"));
    }
    Ok(())
}

fn guarded_file(path: &Path, writing: bool) -> io::Result<File> {
    if path.file_name() != Some(OsStr::new(DB)) {
        return Err(invalid());
    }
    check_root(path.parent().ok_or_else(invalid)?)?;
    let file = File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode(FILE_SHARE_READ.0 | if writing { FILE_SHARE_WRITE.0 } else { 0 })
        .open(path)?;
    Version::inspect(&file)?;
    // 別の SQLite 接続や未回収のジャーナルがあれば、回復処理さえ開始せず中止する。
    for suffix in ["wal", "shm", "journal"] {
        match fs::symlink_metadata(path.with_extension(format!("db-{suffix}"))) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
            Ok(_) => return Err(conflict()),
        }
    }
    Ok(file)
}

fn conflict() -> io::Error {
    io::Error::other("検証用の共有タグが変更されたか、別のプロセスで使用中です")
}

#[derive(Debug, Eq, PartialEq)]
struct Revision(Version, [u8; 32]);

fn revision(mut file: &File) -> io::Result<Revision> {
    let version = Version::inspect(file)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 16384];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(Revision(version, hash.finalize().into()))
}

#[derive(Debug)]
pub(super) struct Snapshot {
    revision: Revision,
    tags: BTreeMap<String, Arc<Vec<PathBuf>>>,
    labels: BTreeMap<String, String>,
    colors: BTreeMap<String, u32>,
}

pub(super) fn load(path: &Path) -> io::Result<Library> {
    let file = guarded_file(path, false)?;
    let mut library = tag_import::read(path)?;
    library.tag_copy = Some(Arc::new(Snapshot {
        revision: revision(&file)?,
        tags: library.tags.clone(),
        labels: library.tag_labels.clone(),
        colors: library.tag_colors.clone(),
    }));
    Ok(library)
}

fn by_path(paths: &[PathBuf]) -> io::Result<HashMap<PathBuf, &Path>> {
    let mut result = HashMap::new();
    for p in paths {
        if !p.is_absolute() || result.insert(key(p), p.as_path()).is_some() {
            return Err(invalid());
        }
    }
    Ok(result)
}

impl Snapshot {
    fn apply(&self, path: &Path, lib: &Library) -> io::Result<()> {
        if !self.tags.keys().eq(lib.tags.keys())
            || self.labels != lib.tag_labels
            || self.colors != lib.tag_colors
        {
            return Err(io::Error::other(
                "検証版では既存の共有タグへのファイルの追加・解除だけを保存できます",
            ));
        }
        let changed = || {
            self.tags.iter().filter(|(name, before)| {
                let after = &lib.tags[*name];
                !Arc::ptr_eq(before, after) && *before != after
            })
        };
        if changed().next().is_none() {
            return Ok(());
        }
        let file = guarded_file(path, true)?;
        if Version::inspect(&file)? != self.revision.0 {
            return Err(conflict());
        }
        // CREATE を指定せず、検証コピーの SQLite ファイルが消えていた場合にも新規作成しない。
        let mut c = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(db)?;
        c.busy_timeout(Duration::ZERO).map_err(db)?;
        c.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")
            .map_err(db)?;
        reading::register(&c)?;
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db)?;
        if revision(&file)? != self.revision || !reading::version(&tx)? {
            return Err(conflict());
        }
        // トリガー、未知カラム、参照元の連鎖削除によって、対象外の行が変更される可能性があれば中止。
        // 通常の v1 では tags.tag_id が INTEGER PRIMARY KEY。非標準のコピーでも
        // 個人用を含めて ID が一意でなければ、割り当ての所有者を特定できない。
        let supported: bool = tx
            .query_row(
                "SELECT NOT EXISTS(SELECT 1 FROM sqlite_master WHERE type='trigger')
             AND (SELECT COUNT(*) FROM pragma_table_list WHERE schema='main' AND type='table'
                  AND name IN ('tag_assignments','tags','tag_keys'))=3
             AND (SELECT COUNT(*) FROM pragma_table_xinfo('tag_assignments'))=3
             AND NOT EXISTS(SELECT 1 FROM tags GROUP BY tag_id
                            HAVING COUNT(*)>1 OR typeof(tag_id)<>'integer')
             AND NOT EXISTS(SELECT 1 FROM sqlite_master m,pragma_foreign_key_list(m.name) f
                            WHERE m.type='table' AND f.[table]='tag_assignments' COLLATE NOCASE)",
                [],
                |r| r.get(0),
            )
            .map_err(db)?;
        if !supported {
            return Err(invalid());
        }
        for (name, before) in changed() {
            let old = by_path(before)?;
            let new = by_path(&lib.tags[name])?;
            let tag_id: i64 = tx
                .query_row(
                    "SELECT MIN(t.tag_id) FROM tags t JOIN tag_keys k USING(tag_key_id)
                 WHERE t.owner IS NULL AND k.key=? COLLATE BINARY HAVING COUNT(*)=1",
                    [name],
                    |r| r.get(0),
                )
                .map_err(db)?;
            for (k, p) in &old {
                if new.contains_key(k) {
                    continue;
                }
                let deleted = tx
                    .execute(
                        "DELETE FROM tag_assignments WHERE tag_id=? AND path=? COLLATE TAG_PATH",
                        params![tag_id, p.to_str().ok_or_else(invalid)?],
                    )
                    .map_err(db)?;
                if deleted == 0 {
                    return Err(conflict());
                }
            }
            for (k, p) in &new {
                if old.contains_key(k) {
                    continue;
                }
                let raw = p.to_str().ok_or_else(invalid)?;
                if reading::stored_path(raw) != raw
                    || p.components().any(|c| matches!(c, Component::ParentDir))
                {
                    return Err(invalid());
                }
                let inserted = tx.execute(
                    "INSERT OR ABORT INTO tag_assignments(path,tag_id,assigned_utc) VALUES(?,?,CURRENT_TIMESTAMP)",
                    params![raw, tag_id],
                ).map_err(db)?;
                if inserted != 1 {
                    return Err(conflict());
                }
            }
        }
        tx.commit().map_err(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;
    fn fixture(path: &Path) -> io::Result<()> {
        let c = Connection::open(path).map_err(db)?;
        c.execute_batch(include_str!("../../../docs/interoperability/data-v1.sql"))
            .map_err(db)?;
        // tags の採番順は tag_keys の ID 順とは限らない。WPF の固定キーでテストデータを作る。
        c.execute_batch(
            r#"INSERT INTO meta VALUES('schema_version','1');
            INSERT INTO tags SELECT 900,tag_key_id,'private' FROM tag_keys WHERE key='home';
            INSERT INTO tag_assignments VALUES ('C:\タグ\元.txt',900,'private');
            INSERT INTO tag_assignments
             SELECT '"C:/タグ/元.txt"',t.tag_id,'original' FROM tags t JOIN tag_keys k USING(tag_key_id)
             WHERE k.key='home' AND t.owner IS NULL;
            INSERT INTO tag_assignments
             SELECT 'C:\残す.txt',t.tag_id,'preserved' FROM tags t JOIN tag_keys k USING(tag_key_id)
             WHERE k.key='hobby' AND t.owner IS NULL;
            CREATE TABLE unrelated(entry TEXT);
            INSERT INTO unrelated VALUES('keep');"#,
        ).map_err(db)
    }
    fn edit(lib: &mut Library) {
        Arc::make_mut(lib.tags.get_mut("home").unwrap()).clear();
        Arc::make_mut(lib.tags.get_mut("work").unwrap()).push(PathBuf::from(r"C:\タグ\新😀.txt"));
    }
    fn submit(p: &mut Profile, lib: &Library) -> io::Result<()> {
        let mut d = json!({"TabPaths":["tag:work"]});
        lib.save(&mut d)?;
        p.save_with_tags(d, lib)
    }

    #[test]
    fn pending_copy_cannot_report_a_successful_save_before_the_snapshot_arrives() -> io::Result<()>
    {
        let dir = tempdir()?;
        let path = dir.path().join(DB);
        fixture(&path)?;
        let before = fs::read(&path)?;
        let mut profile = Profile::read_profile(dir.path(), SESSION)?;
        let pending = Library {
            tag_import_pending: true,
            ..Default::default()
        };
        assert_eq!(
            submit(&mut profile, &pending).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert!(!dir.path().join(SESSION).exists());
        assert_eq!(fs::read(&path)?, before);
        submit(&mut profile, &load(&path)?)?;
        assert_eq!(
            Profile::read_profile(dir.path(), SESSION)?.data["TabPaths"],
            json!(["tag:work"])
        );
        Ok(())
    }

    #[test]
    fn test_copy_only_persists_public_delta_and_reloads_from_database() -> io::Result<()> {
        let dir = tempdir()?;
        let root = dir.path();
        let path = root.join(DB);
        fs::write(root.join("data.db"), b"not a test copy")?;
        fs::write(root.join(super::super::FILE), b"normal profile")?;
        assert!(Profile::read_profile(root, SESSION).is_err());
        assert!(!path.exists());
        fixture(&path)?;
        let mut p = Profile::read_profile(root, SESSION)?;
        let mut lib = load(&path)?;
        edit(&mut lib);
        submit(&mut p, &lib)?;
        drop(p);
        let again = Profile::read_profile(root, SESSION)?;
        assert!(!again.data.as_object().unwrap().contains_key("Tags"));
        let reloaded = load(&path)?;
        assert!(reloaded.tags["home"].is_empty());
        assert_eq!(
            reloaded.tags["work"].as_slice(),
            [PathBuf::from(r"C:\タグ\新😀.txt")]
        );
        let c = Connection::open(&path).map_err(db)?;
        let count:i64=c.query_row(
            r"SELECT COUNT(*) FROM tag_assignments a JOIN tags t USING(tag_id) JOIN tag_keys k USING(tag_key_id)
              WHERE (t.owner='private' AND k.key='home' AND a.path='C:\タグ\元.txt' AND a.assigned_utc='private')
                 OR (t.owner IS NULL AND k.key='hobby' AND a.path='C:\残す.txt' AND a.assigned_utc='preserved')",
            [],|r|r.get(0)
        ).map_err(db)?;
        assert_eq!(count, 2);
        assert_eq!(
            c.query_row("SELECT entry FROM unrelated", [], |r| r.get::<_, String>(0))
                .map_err(db)?,
            "keep"
        );
        assert_eq!(fs::read(root.join("data.db"))?, b"not a test copy");
        assert_eq!(fs::read(root.join(super::super::FILE))?, b"normal profile");
        Ok(())
    }

    #[test]
    fn failed_insert_rolls_back_previous_unassignment_in_wal_copy() -> io::Result<()> {
        let dir = tempdir()?;
        let root = dir.path();
        let path = root.join(DB);
        fixture(&path)?;
        Connection::open(&path)
            .map_err(db)?
            .execute_batch(
                r"PRAGMA journal_mode=WAL;
          INSERT INTO tag_assignments VALUES('C:\タグ\新😀.txt',900,'other');
          CREATE UNIQUE INDEX one_per_path ON tag_assignments(path);",
            )
            .map_err(db)?;
        let mut p = Profile::read_profile(root, SESSION)?;
        let mut lib = load(&path)?;
        edit(&mut lib);
        let error = submit(&mut p, &lib).unwrap_err();
        assert!(error.to_string().contains("UNIQUE"), "{error}");
        assert!(!root.join(SESSION).exists());
        let reloaded = load(&path)?;
        assert!(!reloaded.tags["home"].is_empty());
        assert!(reloaded.tags["work"].is_empty());
        Ok(())
    }

    #[test]
    fn stale_json_or_sqlite_never_overwrites_other_windows() -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join(DB);
        fixture(&path)?;
        let mut p = Profile::read_profile(dir.path(), SESSION)?;
        let mut lib = load(&path)?;
        edit(&mut lib);
        fs::write(dir.path().join(SESSION), br#"{"Foreign":1}"#)?;
        let before = fs::read(&path)?;
        assert!(submit(&mut p, &lib).is_err());
        assert_eq!(before, fs::read(&path)?);
        let mut p = Profile::read_profile(dir.path(), SESSION)?;
        Connection::open(&path)
            .map_err(db)?
            .execute(
                "UPDATE tag_assignments SET assigned_utc='changed' WHERE assigned_utc='original'",
                [],
            )
            .map_err(db)?;
        let before = fs::read(&path)?;
        assert!(submit(&mut p, &lib).is_err());
        assert_eq!(before, fs::read(&path)?);
        assert_eq!(fs::read(dir.path().join(SESSION))?, br#"{"Foreign":1}"#);
        Ok(())
    }

    #[test]
    fn test_copy_rejects_tag_ids_shared_with_private_owners() -> io::Result<()> {
        // 正規スキーマの主キーと外部キーは重複を許さない。テスト用コピーだけ制約を外し、
        // SQLite の外部キーエラーではなく、アプリの検査で解除・追加の両方を拒否させる。
        for name in ["home", "work"] {
            let dir = tempdir()?;
            let path = dir.path().join(DB);
            fixture(&path)?;
            {
                let db_copy = Connection::open(&path).map_err(db)?;
                db_copy
                    .execute_batch(
                        "CREATE TABLE loose_assignments AS SELECT * FROM tag_assignments;
                         DROP TABLE tag_assignments;
                         ALTER TABLE loose_assignments RENAME TO tag_assignments;
                         CREATE TABLE loose_tags AS SELECT * FROM tags;
                         DROP TABLE tags;
                         ALTER TABLE loose_tags RENAME TO tags;",
                    )
                    .map_err(db)?;
                let inserted = db_copy
                    .execute(
                        "INSERT INTO tags(tag_id,tag_key_id,owner)
                         SELECT t.tag_id,t.tag_key_id,'private' FROM tags t
                         JOIN tag_keys k USING(tag_key_id) WHERE k.key=? AND t.owner IS NULL",
                        [name],
                    )
                    .map_err(db)?;
                assert_eq!(inserted, 1);
            }
            let mut p = Profile::read_profile(dir.path(), SESSION)?;
            let mut lib = load(&path)?;
            edit(&mut lib);
            let before = fs::read(&path)?;
            let error = submit(&mut p, &lib).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{error}");
            assert_eq!(fs::read(&path)?, before);
            assert!(!dir.path().join(SESSION).exists());
        }
        Ok(())
    }

    #[test]
    fn test_copy_rejects_hardlink_to_original_database() -> io::Result<()> {
        let dir = tempdir()?;
        let original = dir.path().join("data.db");
        let copy = dir.path().join(DB);
        fixture(&original)?;
        fs::hard_link(&original, &copy)?;
        assert!(load(&copy).is_err());
        Ok(())
    }

    #[test]
    fn test_copy_rejects_sidecars_unknown_triggers_and_definition_edits() -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join(DB);
        fixture(&path)?;
        let mut p = Profile::read_profile(dir.path(), SESSION)?;
        let mut lib = load(&path)?;
        lib.tags.remove("home");
        assert!(submit(&mut p, &lib).is_err());
        Connection::open(&path).map_err(db)?.execute_batch("CREATE TRIGGER extra AFTER DELETE ON tag_assignments BEGIN DELETE FROM unrelated; END;").map_err(db)?;
        let mut lib = load(&path)?;
        edit(&mut lib);
        assert!(submit(&mut p, &lib).is_err());
        assert!(!load(&path)?.tags["home"].is_empty());
        let dir3 = tempdir()?;
        let copy = dir3.path().join(DB);
        fixture(&copy)?;
        fs::write(copy.with_extension("db-journal"), b"pending")?;
        assert!(load(&copy).is_err());
        Ok(())
    }
}
