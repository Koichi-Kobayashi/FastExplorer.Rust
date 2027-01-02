//! 隔離先に用意された data.db の静的コピーから、共有タグだけを一度取り込む。
//! 通常版の初期化・移行・更新用の接続を使わず、空の DB や WAL も生成しない。
use super::{Explorer, Library, Profile, tag_writeback};
use crate::{
    interop::{file::invalid, values::color},
    tags::{
        key,
        sqlite::reading::{self, db},
    },
};
use gpui::{AppContext, Context};
use rusqlite::{Connection, OpenFlags};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Arc,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
};

impl Profile {
    fn tag_source(&self) -> Option<PathBuf> {
        if self.warning.is_some()
            || ["Tags", "TagColors", "TagLabels"]
                .into_iter()
                .any(|key| self.original.get(key).is_some())
        {
            return None;
        }
        let path = self.path.as_ref()?;
        Some(path.with_file_name(if self.testing_tags() {
            tag_writeback::DB
        } else {
            "data.db"
        }))
    }
}

impl Explorer {
    pub(in crate::gui) fn import_shared_tags(&mut self, cx: &mut Context<Self>) {
        // ベンチマークや別ウィンドウでは保存先を持たない。通常版の保存先も探索しない。
        let Some(source) = self.profile.tag_source() else {
            return;
        };
        if std::env::var_os("FAST_EXPLORER_SETTINGS_DIR").is_none() {
            return;
        }
        self.library.borrow_mut().tag_import_pending = true;
        let testing = self.profile.testing_tags();
        let task = cx.background_spawn(async move {
            if testing {
                tag_writeback::load(&source)
            } else {
                read(&source)
            }
        });
        // 開始した窓の寿命に依存せず、最後の窓を閉じた後の結果は捨てる。
        let workspace = self.workspace.downgrade();
        cx.spawn(async move |_, cx| {
            let result = task.await;
            let _ = workspace.update(cx, |shared, cx| {
                shared.library.borrow_mut().finish_tag_import(result);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Library {
    fn finish_tag_import(&mut self, result: io::Result<Self>) {
        self.tag_import_pending = false;
        // 読み取り中に追加されたタグやお気に入りを上書きしない。
        if !self.tags.is_empty() || !self.tag_colors.is_empty() {
            return;
        }
        match result {
            Ok(imported) => {
                self.tags = imported.tags;
                self.tag_colors = imported.tag_colors;
                self.tag_labels = imported.tag_labels;
                self.rules = imported.rules;
                self.tag_copy = imported.tag_copy;
            }
            Err(e) => {
                self.tag_import_error = Some(format!(
                    "data.db の共有タグを読み込めませんでした（{e}）。次回起動時に再試行します。"
                ))
            }
        }
    }
}

// SQLITE_OPEN_READ_ONLY だけでは WAL モードの DB に -shm が作られることがある。
// immutable=1 は変更されない単体コピーに限定し、URI の制御文字はエスケープする。
fn immutable_uri(path: &Path) -> io::Result<String> {
    let path = path.to_str().ok_or_else(invalid)?;
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let bytes = path.as_bytes();
    if !matches!(bytes,[drive,b':',b'\\'|b'/',..] if drive.is_ascii_alphabetic()) {
        return Err(io::Error::other(
            "ローカルドライブ上のコピーを指定してください",
        ));
    }
    let mut uri = String::from("file:///");
    for &b in bytes {
        match b {
            b'\\' => uri.push('/'),
            b'#' | b'%' | b'?' | 0..=32 | 127..=255 => {
                use std::fmt::Write;
                write!(uri, "%{b:02X}").map_err(io::Error::other)?;
            }
            _ => uri.push(char::from(b)),
        }
    }
    uri.push_str("?immutable=1&mode=ro");
    Ok(uri)
}

pub(super) fn read(path: &Path) -> io::Result<Library> {
    // immutable 接続は SQLite のロック機構に頼れない。副ファイルを調べる前から
    // 読み終わるまで原本の書き込み・置換を許さず、既に書き手がいる場合も中止する。
    let guard = match fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Library::default()),
        Err(e) => return Err(e),
    };
    let metadata = guard.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(invalid());
    }
    for suffix in ["wal", "journal"] {
        let other = path.with_extension(format!("db-{suffix}"));
        if other.try_exists()? && fs::metadata(other)?.len() != 0 {
            return Err(io::Error::other("更新中のデータベースは取り込めません"));
        }
    }
    let flags = OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let c = Connection::open_with_flags(immutable_uri(path)?, flags).map_err(db)?;
    c.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")
        .map_err(db)?;
    reading::register(&c)?;
    if !reading::version(&c)? {
        return Err(invalid());
    }
    let mut lib = Library::default();
    let mut names = HashMap::new();
    let mut keys = HashMap::new();
    let mut stmt = c
        .prepare(
            "SELECT k.tag_key_id,k.key,k.display_name,k.color,k.is_system,k.sort_order FROM tag_keys k
         WHERE EXISTS (SELECT 1 FROM tags t WHERE t.tag_key_id = k.tag_key_id AND t.owner IS NULL)",
        )
        .map_err(db)?;
    let mut rows = stmt.query([]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let id = u64::try_from(row.get::<_, i64>(0).map_err(db)?).map_err(|_| invalid())?;
        let key: String = row.get(1).map_err(db)?;
        let label: String = row.get(2).map_err(db)?;
        let raw: String = row.get(3).map_err(db)?;
        if key.trim().is_empty()
            || key != key.trim()
            || key.contains(char::is_control)
            || label.trim().is_empty()
        {
            return Err(invalid());
        }
        let [r, g, b] = color(&raw).unwrap_or([59, 130, 246]);
        lib.tag_colors
            .insert(key.clone(), u32::from_be_bytes([0, r, g, b]));
        if row.get::<_, bool>(4).map_err(db)? {
            lib.rules.system.insert(key.clone());
        }
        lib.rules.order.insert(key.clone(), row.get(5).map_err(db)?);
        lib.tags.insert(key.clone(), Arc::default());
        *names.entry(label.to_lowercase()).or_insert(0usize) += 1;
        lib.tag_labels.insert(key.clone(), label);
        keys.insert(id, key);
    }
    // 同じ表示名でも tag: の識別子は別。通常版と同じくキーを添えて区別する。
    for (key, label) in &mut lib.tag_labels {
        if names[&label.to_lowercase()] > 1 {
            *label = format!("{label} ({key})");
        }
    }
    // 非公開や無効なパスの割り当ても削除を保護する。全体の件数だけと照合し、
    // 個人用のパスは読み出さない。表記違いの重複を除く前に数える。
    let mut visible = HashMap::new();
    let mut seen = HashSet::new();
    reading::assignments(&c, |id, path| {
        *visible.entry(id).or_insert(0_i64) += 1;
        if seen.insert((id, key(&path))) {
            let name = keys.get(&id).ok_or_else(invalid)?;
            let paths = lib.tags.get_mut(name).ok_or_else(invalid)?;
            Arc::make_mut(paths).push(path);
        }
        Ok(())
    })?;
    let mut usage=c.prepare("SELECT t.tag_key_id, COUNT(*) FROM tags t JOIN tag_assignments a USING(tag_id) GROUP BY t.tag_key_id").map_err(db)?;
    let mut rows = usage.query([]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let id = u64::try_from(row.get::<_, i64>(0).map_err(db)?).map_err(|_| invalid())?;
        if let Some(name) = keys.get(&id)
            && row.get::<_, i64>(1).map_err(db)? > visible.get(&id).copied().unwrap_or_default()
        {
            lib.rules.hidden_usage.insert(name.clone());
        }
    }
    lib.sort_tags();
    Ok(lib)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    fn fixture(path: &Path) -> io::Result<()> {
        let c = Connection::open(path).map_err(db)?;
        c.execute_batch("PRAGMA journal_mode=WAL;").map_err(db)?;
        c.execute_batch(include_str!("../../../docs/interoperability/data-v1.sql"))
            .map_err(db)?;
        c.execute_batch(
            r#"INSERT INTO meta VALUES('schema_version','1');
            INSERT INTO tag_keys(tag_key_id,key,display_name,color,sort_order,created_utc) VALUES
            (101,'品質/重要','品質','#CCABCDEF',6,''),
            (102,'qa','品質','#111111',7,''),
            (103,'internal','非公開','#222222',8,'');
            INSERT INTO tags VALUES(101,101,NULL),(102,102,NULL),(103,103,'owner'),(104,101,'owner');
            INSERT INTO tag_assignments VALUES
              ('"C:/作業/図面😀.pdf"',101,''),
              ('c:\作業\図面😀.pdf',101,''),
              ('C:\個人用.txt',103,''),
              ('C:\個人用2.txt',104,'');"#,
        ).map_err(db)?;
        Ok(())
    }

    #[test]
    fn writable_copy_is_rejected_even_before_a_journal_is_created() -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("data.db");
        fixture(&path)?;
        let original = fs::read(&path)?;
        let writer = fs::File::options().write(true).open(&path)?;
        assert!(!dir.path().join("data.db-wal").exists());
        assert!(!dir.path().join("data.db-journal").exists());
        assert!(read(&path).is_err());
        drop(writer);
        assert!(read(&path)?.tags.contains_key("品質/重要"));
        assert_eq!(fs::read(path)?, original);
        Ok(())
    }

    #[test]
    fn copy_import_keeps_key_color_and_public_members_without_writing_sqlite() -> io::Result<()> {
        let dir = tempdir()?;
        let root = dir.path().join("テスト # 100%");
        fs::create_dir(&root)?;
        let mut profile = Profile::read(&root)?;
        let path = profile.tag_source().unwrap();
        assert!(read(&path)?.tags.is_empty());
        assert!(!path.exists());
        fixture(&path)?;
        let before = fs::read(&path)?;
        let mut lib = Library::default();
        lib.finish_tag_import(Ok(read(&path)?));
        let key = "品質/重要";
        assert_eq!(lib.tag_label(key), "品質 (品質/重要)");
        assert_eq!(lib.tag_label("qa"), "品質 (qa)");
        assert_eq!(lib.tag_color(key), 0xabcdef);
        assert_eq!(
            lib.tags[key].as_slice(),
            [PathBuf::from(r"C:\作業\図面😀.pdf")]
        );
        assert!(lib.tags["qa"].is_empty());
        assert!(!lib.tags.contains_key("internal"));
        assert!(lib.rename_tag(key, "確認済み"));
        let mut next = json!({"TabPaths":["tag:品質/重要"]});
        lib.save(&mut next)?;
        profile.write(next)?;
        let reopened = Profile::read(&root)?;
        assert!(reopened.tag_source().is_none());
        let after = Library::load(&reopened.data);
        assert_eq!(after.tag_label(key), "確認済み");
        assert_eq!(after.tags[key], lib.tags[key]);
        assert_eq!(after.tag_color(key), 0xabcdef);
        assert_eq!(before, fs::read(&path)?);
        for name in ["data.db-shm", "data.db-wal", "data.db-journal"] {
            assert!(!root.join(name).exists(), "{name}");
        }
        Ok(())
    }

    #[test]
    fn imported_permissions_order_and_hidden_usage_survive_json_without_private_paths()
    -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("data.db");
        fixture(&path)?;
        Connection::open(&path)
            .map_err(db)?
            .execute_batch("INSERT INTO tag_assignments VALUES('relative.txt',102,'');")
            .map_err(db)?;
        let before = fs::read(&path)?;
        let mut lib = read(&path)?;
        assert_eq!(
            lib.ordered_tags()
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>(),
            [
                "home",
                "hobby",
                "work",
                "photos",
                "important",
                "品質/重要",
                "qa"
            ]
        );
        let system = lib.target("home").unwrap();
        assert!(system.rename(&mut lib, "変更").is_err());
        assert!(system.cycle_color(&mut lib).is_err());
        assert!(system.remove(&mut lib).is_err());
        system
            .toggle(&mut lib, vec![r"C:\sample.txt".into()])
            .unwrap();
        assert_eq!(lib.tags["home"].len(), 1);
        let key = "品質/重要";
        let visible = lib.tags[key].as_ref().clone();
        lib.target(key).unwrap().toggle(&mut lib, visible).unwrap();
        assert!(lib.tags[key].is_empty());
        assert!(lib.can_remove(key).is_err());
        assert!(lib.can_remove("qa").is_err());
        let mut doc = json!({});
        lib.save(&mut doc)?;
        Library::validate(&doc)?;
        assert!(!doc.to_string().contains("個人用"));
        assert!(!doc.to_string().contains("relative.txt"));
        let after = Library::load(&doc);
        assert!(after.can_edit("home").is_err());
        assert!(after.can_remove(key).is_err());
        assert!(after.can_remove("qa").is_err());
        assert_eq!(after.ordered_tags().next().unwrap().0, "home");
        assert_eq!(fs::read(&path)?, before);
        Ok(())
    }

    #[test]
    fn incomplete_or_failed_import_retries_and_never_replaces_user_tags() -> io::Result<()> {
        let dir = tempdir()?;
        let mut profile = Profile::read(dir.path())?;
        let path = profile.tag_source().unwrap();
        fixture(&path)?;
        fs::write(path.with_file_name("data.db-wal"), b"pending")?;
        let mut lib = Library {
            tag_import_pending: true,
            ..Library::default()
        };
        let mut next = json!({});
        lib.save(&mut next)?;
        assert!(next.get("Tags").is_none());
        lib.finish_tag_import(read(&path));
        assert!(lib.tag_import_error.is_some());
        lib.save(&mut next)?;
        profile.write(next)?;
        assert!(Profile::read(dir.path())?.tag_source().is_some());

        let mut existing = Library::load(&json!({"Tags":{"GPUI":[]}}));
        existing.finish_tag_import(Ok(Library::load(&json!({"Tags":{"WPF":[]}}))));
        assert!(existing.tags.contains_key("GPUI"));
        assert!(!existing.tags.contains_key("WPF"));

        profile.write(json!({"Tags":{}}))?;
        assert!(Profile::read(dir.path())?.tag_source().is_none());
        assert!(Profile::empty().tag_source().is_none());
        Ok(())
    }
}
