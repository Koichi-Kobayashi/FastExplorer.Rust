use super::*;
use crate::{
    journal::{ParentCache, Version},
    tags::sqlite::{Database, connect, db, load},
};
use rusqlite::{Connection, params};
use std::{fs, io, sync::Arc};

fn owner(c: &Connection, name: &str) -> io::Result<i64> {
    c.execute(
        "INSERT INTO tags(tag_key_id,owner) SELECT tag_key_id,? FROM tag_keys WHERE key='home'",
        [name],
    )
    .map_err(db)?;
    Ok(c.last_insert_rowid())
}

fn assign(c: &Connection, id: i64, path: &Path, date: &str) -> io::Result<()> {
    c.execute(
        "INSERT INTO tag_assignments VALUES(?,?,?)",
        params![path.to_str().unwrap(), id, date],
    )
    .map_err(db)?;
    Ok(())
}

fn check(c: &Connection, id: i64, path: &Path, date: &str) -> io::Result<()> {
    let row: (String, String, i64) = c
        .query_row(
            "SELECT path,assigned_utc,count(*) FROM tag_assignments WHERE tag_id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db)?;
    assert_eq!(row, (path.to_str().unwrap().into(), date.into(), 1));
    Ok(())
}

fn prepare(from: &Path, to: &Path) -> io::Result<Arc<Vec<Step>>> {
    let step = ParentCache::default()
        .prepare(from, to, Version::read(from)?)
        .unwrap();
    fs::rename(from, to)?;
    Ok(Arc::new(vec![step]))
}

#[test]
fn private_descendants_follow_moves_and_undo_without_becoming_shared() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let c = connect(&root.join("data.db"))?;
    let from = root.join("資料");
    let to = root.join("移動先");
    let child = Path::new(r"子\資料📁.txt");
    fs::create_dir_all(from.join(child).parent().unwrap())?;
    fs::write(from.join(child), "テスト")?;
    let a = owner(&c, "alice")?;
    let b = owner(&c, "bob")?;
    let folder = owner(&c, "")?;
    assign(&c, a, &from.join(child), "2001")?;
    assign(&c, b, &from.join(child), "2002")?;
    assign(&c, folder, &from, "2003")?;
    let mut database = Database::default();
    let mut before = database.read(root, &root.join("unused"))?;
    let steps = prepare(&from, &to)?;
    for forward in [true, false, true] {
        assert!(before.empty());
        assert!(before.follows_move(&steps, false));
        assert!(!before.follows_move(&[], true));
        let (source, target) = steps[0].paths(forward);
        if !target.try_exists()? {
            fs::rename(source, target)?;
        }
        before = database.save(root, &before, Edit::Moved(steps.clone(), forward))?;
        assert!(before.paths.is_empty() && before.search(None, "").is_empty());
        assert_eq!(before.badges(&target.join(child)).count(), 0);
        check(&c, a, &target.join(child), "2001")?;
        check(&c, b, &target.join(child), "2002")?;
        check(&c, folder, target, "2003")?;
    }
    Ok(())
}

#[test]
fn private_destination_wins_only_for_the_same_tag_id() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let c = connect(&root.join("data.db"))?;
    let from = root.join("元.txt");
    let to = root.join("先.txt");
    fs::write(&from, "テスト")?;
    let a = owner(&c, "alice")?;
    let b = owner(&c, "bob")?;
    assign(&c, a, &from, "2001")?;
    assign(&c, a, &to, "2002")?;
    assign(&c, b, &from, "2003")?;
    let shared = c.query_row(
        "SELECT tag_id FROM tags JOIN tag_keys USING(tag_key_id) WHERE key='home' AND owner IS NULL",
        [], |row| row.get(0)).map_err(db)?;
    assign(&c, shared, &from, "2004")?;
    let edit = Edit::Transferred(prepare(&from, &to)?, Arc::default());
    let saved = Database::default().save(root, &load(&c)?, edit)?;
    assert_eq!(saved.badges(&to).count(), 1);
    check(&c, a, &to, "2002")?;
    check(&c, b, &to, "2003")?;
    check(&c, shared, &to, "2004")
}

#[test]
fn private_paths_reject_unverified_notifications_and_replacements() -> io::Result<()> {
    for reason in ["notification", "replaced", "different_child"] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let c = connect(&root.join("data.db"))?;
        let from = root.join("元");
        let to = root.join("先");
        fs::create_dir(&from)?;
        let original = from.join("子.txt");
        fs::write(&original, "テスト")?;
        let id = owner(&c, "alice")?;
        assign(&c, id, &original, "2001")?;
        let steps = prepare(&from, &to)?;
        let edit = match reason {
            "notification" => Edit::Rename(from, to),
            "replaced" => {
                fs::rename(&to, root.join("退避"))?;
                fs::create_dir(&to)?;
                Edit::Moved(steps, true)
            }
            _ => Edit::Transferred(steps, Arc::new(vec![(original.clone(), to.join("別.txt"))])),
        };
        let saved = Database::default().save(root, &load(&c)?, edit)?;
        assert!(saved.paths.is_empty());
        check(&c, id, &original, "2001")?;
    }
    Ok(())
}

#[test]
fn private_assignment_changed_by_another_connection_is_preserved_during_move_retry()
-> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let c = connect(&root.join("data.db"))?;
    let from = root.join("元.txt");
    let to = root.join("先.txt");
    fs::write(&from, "テスト")?;
    let id = owner(&c, "alice")?;
    assign(&c, id, &from, "2001")?;
    let shared = c.query_row(
        "SELECT tag_id FROM tags JOIN tag_keys USING(tag_key_id) WHERE key='work' AND owner IS NULL",
        [], |row| row.get(0)).map_err(db)?;
    assign(&c, shared, &from, "2002")?;
    let before = load(&c)?;
    let edit = Edit::Moved(prepare(&from, &to)?, true);
    c.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
    let (saved, retried) = Database::default().save_with_pause(root, &before, edit, || {
        c.execute(
            "UPDATE tag_assignments SET assigned_utc='2003' WHERE tag_id=?",
            [id],
        )
        .unwrap();
        c.execute_batch("COMMIT").unwrap();
    })?;
    assert!(retried && saved.badges(&to).count() == 1 && saved.badges(&from).count() == 0);
    check(&c, id, &from, "2003")?;
    check(&c, shared, &to, "2002")
}

#[test]
fn private_retry_checks_each_sibling_and_requires_an_unchanged_database() -> io::Result<()> {
    for peer in ["rollback", "unlock", "owner", "unrelated"] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let c = connect(&root.join("data.db"))?;
        let from = root.join("元");
        let to = root.join("先");
        fs::create_dir(&from)?;
        let child = "共通の子.txt";
        let sibling = "別の子.txt";
        fs::write(from.join(child), "共有")?;
        fs::write(from.join(sibling), "個人用のみ")?;
        let id = owner(&c, "alice")?;
        let other = owner(&c, "bob")?;
        assign(&c, id, &from.join(child), "2001")?;
        assign(&c, other, &from.join(sibling), "2002")?;
        let shared = c.query_row(
            "SELECT tag_id FROM tags JOIN tag_keys USING(tag_key_id) WHERE key='work' AND owner IS NULL",
            [], |row| row.get(0)).map_err(db)?;
        assign(&c, shared, &from.join(child), "2003")?;
        let before = load(&c)?;
        let edit = Edit::Transferred(prepare(&from, &to)?, Arc::default());
        c.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
        let (saved, retried) = Database::default().save_with_pause(root, &before, edit, || {
            c.execute_batch(match peer {
                "rollback" => "UPDATE tags SET owner='temporary' WHERE owner='alice'; ROLLBACK",
                "unlock" => "COMMIT",
                "owner" => "UPDATE tags SET owner='different' WHERE owner='alice'; COMMIT",
                _ => "INSERT INTO meta(key,value) VALUES('other','change'); COMMIT",
            })
            .unwrap();
        })?;
        assert!(retried);
        let expected = if matches!(peer, "rollback" | "unlock") {
            &to
        } else {
            &from
        };
        check(&c, id, &expected.join(child), "2001")?;
        check(&c, other, &expected.join(sibling), "2002")?;
        check(&c, shared, &to.join(child), "2003")?;
        assert_eq!(saved.search(None, "").len(), 1);
        assert_eq!(saved.badges(&to.join(child)).count(), 1);
        assert_eq!(saved.badges(&to.join(sibling)).count(), 0);
    }
    Ok(())
}

#[test]
#[ignore = "別接続の書き込みロックを4秒以上維持し、タグだけの延長待機を検査する"]
fn private_only_real_lock_releases_after_initial_wait() -> io::Result<()> {
    use std::time::{Duration, Instant};
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let c = connect(&root.join("data.db"))?;
    let from = root.join("元");
    let to = root.join("先");
    fs::create_dir(&from)?;
    fs::write(from.join("個人用"), b"test")?;
    let tag = owner(&c, "alice")?;
    assign(&c, tag, &from.join("個人用"), "2001")?;
    let mut writer = Database::default();
    let before = writer.read(root, &root.join("unused"))?;
    let edit = Edit::Moved(prepare(&from, &to)?, true);
    c.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
    let started = Instant::now();
    let mut extended = false;
    let (saved, retried) = writer.save_with_status(root, &before, edit, |interval, initial| {
        if started.elapsed() < Duration::from_millis(4100) {
            std::thread::sleep(interval);
        } else {
            extended = !initial;
            c.execute_batch("COMMIT").unwrap();
        }
        true
    })?;
    assert!(retried && extended && saved.search(None, "").is_empty());
    check(&c, tag, &to.join("個人用"), "2001")
}

#[test]
fn private_only_paths_follow_verified_move_undo_and_redo_after_waiting() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let c = connect(&root.join("data.db"))?;
    let from = root.join("元");
    let to = root.join("先");
    let child = Path::new(r"子\資料📁.txt");
    fs::create_dir_all(from.join("子"))?;
    fs::write(from.join(child), "移動")?;
    let file = owner(&c, "alice")?;
    let folder = owner(&c, "bob")?;
    assign(&c, file, &from.join(child), "2001")?;
    assign(&c, folder, &from, "2002")?;
    let mut writer = Database::default();
    let mut before = writer.read(root, &root.join("unused"))?;
    let steps = prepare(&from, &to)?;
    for forward in [true, false, true] {
        let (source, target) = steps[0].paths(forward);
        if !target.try_exists()? {
            fs::rename(source, target)?;
        }
        c.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
        let edit = Edit::Moved(steps.clone(), forward);
        let (saved, retried) = writer.save_with_pause(root, &before, edit, || {
            c.execute_batch("COMMIT").unwrap();
        })?;
        assert!(retried && saved.paths.is_empty() && saved.search(None, "").is_empty());
        check(&c, file, &target.join(child), "2001")?;
        check(&c, folder, target, "2002")?;
        before = saved;
    }
    Ok(())
}

#[test]
fn private_only_retry_rejects_replaced_descendants_and_other_commits() -> io::Result<()> {
    for change in ["child", "owner", "unrelated"] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let c = connect(&root.join("data.db"))?;
        let from = root.join("元");
        let to = root.join("先");
        let child = Path::new(r"子\資料.txt");
        fs::create_dir_all(from.join("子"))?;
        fs::write(from.join(child), "移動")?;
        let id = owner(&c, "alice")?;
        assign(&c, id, &from.join(child), "2001")?;
        let mut writer = Database::default();
        let before = writer.read(root, &root.join("unused"))?;
        let edit = Edit::Transferred(prepare(&from, &to)?, Arc::default());
        c.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
        let mut waited = false;
        let result = writer.save_with_pause(root, &before, edit, || {
            waited = true;
            match change {
                "child" => {
                    // 待機中はハンドルを閉じる。同名・同じ本文でも別の実体は拒否する。
                    fs::rename(to.join(child), root.join("退避")).unwrap();
                    fs::write(to.join(child), "移動").unwrap();
                }
                "owner" => c
                    .execute_batch("UPDATE tags SET owner='bob' WHERE owner='alice'")
                    .unwrap(),
                _ => c
                    .execute_batch("INSERT INTO meta VALUES('other','change')")
                    .unwrap(),
            }
            c.execute_batch("COMMIT").unwrap();
        });
        assert!(waited && result.is_err());
        check(&c, id, &from.join(child), "2001")?;
    }
    Ok(())
}

#[test]
fn private_retry_never_follows_links_parent_references_or_conflicting_receipts() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let c = connect(&root.join("data.db"))?;
    let from = root.join("元");
    let to = root.join("先");
    fs::create_dir(&from)?;
    fs::write(root.join("外"), "保持")?;
    fs::hard_link(root.join("外"), from.join("リンク"))?;
    fs::write(from.join("子"), "移動")?;
    let paths = [from.join("リンク"), from.join(r"..\外"), from.join("子")];
    for (path, name) in paths.iter().zip(["alice", "bob", "carol"]) {
        assign(&c, owner(&c, name)?, path, "2001")?;
    }
    let mut writer = Database::default();
    let before = writer.read(root, &root.join("unused"))?;
    let edit = Edit::Transferred(
        prepare(&from, &to)?,
        Arc::new(vec![(from.join("子"), to.join("別"))]),
    );
    c.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
    assert!(
        writer
            .save_with_pause(root, &before, edit, || panic!("unexpected retry"))
            .is_err()
    );
    c.execute_batch("ROLLBACK").map_err(db)?;
    for path in paths {
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM tag_assignments WHERE path=?",
                [path.to_str().unwrap()],
                |row| row.get::<_, i64>(0)
            )
            .map_err(db)?,
            1
        );
    }
    Ok(())
}
