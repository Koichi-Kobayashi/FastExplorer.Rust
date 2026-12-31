use super::*;
use crate::journal::{ParentCache, Version};
use crate::settings::{ResultMessage, Save, Store};
use crate::tags::Targets;
use crate::worker::Workers;
use std::{fs, sync::Arc};

// 実際のロックと二つの接続を使い、再試行の境界でロックを解く。
// 待ち時間やスケジューラの順序に依存しない。
struct Fixture {
    writer: Database,
    peer: Connection,
    before: Tags,
    step: Step,
    tmp: tempfile::TempDir,
}

#[test]
fn delayed_edit_accepts_other_tags_and_private_assignments_without_a_move_notice() -> io::Result<()>
{
    let mut f = Fixture::moved()?;
    let work = f.before.id_for_key("work").unwrap();
    let hobby = f.before.id_for_key("hobby").unwrap();
    let item = &f.step.to;
    let mut waits = 0;
    let (saved, move_notice) = f.writer.save_with_status(
        f.tmp.path(),
        &f.before,
        Edit::Set(item.clone(), BTreeMap::from([(work, true)])),
        |interval, _| {
            assert!(!interval.is_zero());
            waits += 1;
            if waits == 1 {
                return true;
            }
            // 同じパス・同じキーの個人用タグと、別の共有タグを並行して付ける。
            f.peer
                .execute(
                    "INSERT INTO tags(tag_key_id,owner) VALUES(?,'private')",
                    [work as i64],
                )
                .unwrap();
            f.peer
                .execute(
                    "INSERT INTO tag_assignments SELECT ?1,tag_id,'2002' FROM tags
                 WHERE owner='private' OR tag_key_id=?2",
                    params![item.to_str().unwrap(), hobby as i64],
                )
                .unwrap();
            f.peer.execute_batch("COMMIT").unwrap();
            true
        },
    )?;
    assert_eq!(waits, 2);
    assert!(!move_notice);
    assert!(saved.has(item, work) && saved.has(item, hobby));
    let preserved: i64 = f
        .peer
        .query_row(
            "SELECT count(*) FROM tag_assignments JOIN tags USING(tag_id)
         WHERE path=? AND assigned_utc='2002' AND (tag_key_id=? OR owner='private')",
            params![item.to_str().unwrap(), hobby as i64],
            |r| r.get(0),
        )
        .map_err(db)?;
    assert_eq!(preserved, 2);
    Ok(())
}

#[test]
fn delayed_toggle_rejects_replaced_files_and_concurrent_assignment_changes() -> io::Result<()> {
    for replaced in [true, false] {
        let mut f = Fixture::moved()?;
        let item = &f.step.to;
        let id = f.before.id_for_key("home").unwrap();
        let result = f.writer.save_with_pause(
            f.tmp.path(),
            &f.before,
            Edit::Toggle(id, Targets::Single(item.clone())),
            || {
                if replaced {
                    fs::rename(item, f.tmp.path().join("退避.txt")).unwrap();
                    fs::write(item, "移動").unwrap();
                } else {
                    f.peer.execute(
                        "INSERT INTO tag_assignments SELECT ?,tag_id,'2002' FROM tag_assignments",
                        [item.to_str().unwrap()],
                    ).unwrap();
                }
                f.peer.execute_batch("COMMIT").unwrap();
            },
        );
        assert!(result.is_err());
        let saved = load(&f.peer)?;
        assert_eq!(saved.has(item, id), !replaced);
        assert!(saved.has(&f.step.from, id));
    }
    Ok(())
}

#[test]
fn delayed_definition_rechecks_the_key_and_can_resume_after_an_interruption() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    let new = || {
        Edit::Add(
            Tag {
                name: "資料".into(),
                ..Tag::default()
            },
            None,
        )
    };
    let mut interrupted = false;
    assert!(
        f.writer
            .save_with_status(f.tmp.path(), &f.before, new(), |_, _| {
                interrupted = true;
                false
            })
            .is_err()
    );
    assert!(interrupted);
    f.peer.execute_batch("COMMIT").map_err(db)?;
    assert!(load(&f.peer)?.id_for_key("資料").is_none());
    f.peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
    let (before, notice) = f
        .writer
        .save_with_status(f.tmp.path(), &f.before, new(), |_, _| {
            f.peer.execute_batch("COMMIT").unwrap();
            true
        })?;
    assert!(!notice);
    let id = before.id_for_key("資料").unwrap();
    f.peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
    let result = f
        .writer
        .save_with_pause(f.tmp.path(), &before, Edit::Remove(id), || {
            f.peer
                .execute(
                    "UPDATE tag_keys SET display_name='別の名前' WHERE tag_key_id=?",
                    [id as i64],
                )
                .unwrap();
            f.peer.execute_batch("COMMIT").unwrap();
        });
    assert!(result.is_err());
    assert_eq!(load(&f.peer)?.definitions[&id].name, "別の名前");
    Ok(())
}

impl Fixture {
    fn moved() -> io::Result<Self> {
        Self::prepare(None)
    }

    fn prepare(child: Option<&Path>) -> io::Result<Self> {
        Self::prepare_rename(child, false)
    }

    fn prepare_rename(child: Option<&Path>, case_only: bool) -> io::Result<Self> {
        let tmp = tempfile::tempdir()?;
        let from = tmp.path().join("元.txt");
        let to = if case_only {
            tmp.path().join("元.TXT")
        } else if child.is_some() {
            tmp.path().join("移動先").join("先.txt")
        } else {
            tmp.path().join("先.txt")
        };
        fs::create_dir_all(to.parent().unwrap())?;
        let item = child.map_or_else(|| from.clone(), |name| from.join(name));
        fs::create_dir_all(item.parent().unwrap())?;
        fs::write(&item, "移動")?;
        let path = tmp.path().join("data.db");
        let peer = connect(&path)?;
        peer.execute(
            "INSERT INTO tag_assignments SELECT ?1,t.tag_id,'2001'
             FROM tags t JOIN tag_keys k USING(tag_key_id) WHERE k.key='home' AND t.owner IS NULL",
            [item.to_str().unwrap()],
        )
        .map_err(db)?;
        let before = load(&peer)?;
        let mut writer = Database::default();
        writer
            .connection(&path)?
            .busy_timeout(Duration::ZERO)
            .map_err(db)?;
        let step = ParentCache::default()
            .prepare(&from, &to, Version::read(&from)?)
            .unwrap();
        peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
        fs::rename(&from, &to)?;
        Ok(Self {
            writer,
            peer,
            before,
            step,
            tmp,
        })
    }

    fn edit(&self) -> Edit {
        Edit::Moved(Arc::new(vec![self.step.clone()]), true)
    }

    fn check(&self, path: &Path, time: &str) -> io::Result<()> {
        let row: (String, String) = self
            .peer
            .query_row("SELECT path, assigned_utc FROM tag_assignments", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(db)?;
        assert_eq!(row, (path.to_str().unwrap().to_owned(), time.to_owned()));
        let count: i64 = self
            .peer
            .query_row("SELECT count(*) FROM tag_assignments", [], |r| r.get(0))
            .map_err(db)?;
        assert_eq!(count, 1);
        Ok(())
    }
}

#[test]
fn case_only_tag_rename_retries_and_preserves_spelling_on_undo_and_redo() -> io::Result<()> {
    for child in [None, Some(Path::new(r"子\資料📁.txt"))] {
        let mut f = Fixture::prepare_rename(child, true)?;
        let steps = Arc::new(vec![f.step.clone()]);
        for (index, forward) in [true, false, true].into_iter().enumerate() {
            let (source, target) = f.step.paths(forward);
            if index > 0 {
                fs::rename(source, target)?;
                f.peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
            }
            let edit = Edit::Moved(steps.clone(), forward);
            let (saved, retry) = f
                .writer
                .save_with_pause(f.tmp.path(), &f.before, edit, || {
                    f.peer.execute_batch("COMMIT").unwrap();
                })?;
            assert!(retry);
            f.check(
                &child.map_or_else(|| target.to_owned(), |p| target.join(p)),
                "2001",
            )?;
            f.before = saved;
        }
    }
    Ok(())
}

#[test]
fn case_only_tag_rename_refuses_reverted_name_or_replaced_item() -> io::Result<()> {
    for replaced in [true, false] {
        let mut f = Fixture::prepare_rename(None, true)?;
        let edit = f.edit();
        let mut paused = false;
        let result = f.writer.save_with_pause(f.tmp.path(), &f.before, edit, || {
            paused = true;
            if replaced {
                fs::rename(&f.step.to, f.tmp.path().join("退避")).unwrap();
                fs::write(&f.step.to, "移動").unwrap();
            } else {
                fs::rename(&f.step.to, &f.step.from).unwrap();
            }
            f.peer.execute_batch("COMMIT").unwrap();
        });
        assert!(paused && result.is_err());
        f.check(&f.step.from, "2001")?;
    }
    Ok(())
}

#[test]
fn extended_wait_rechecks_assignments_and_children_against_the_original_move() -> io::Result<()> {
    let child = Path::new(r"子\資料📁.txt");
    for change in ["none", "tag", "file"] {
        let mut f = Fixture::prepare(Some(child))?;
        let edit = f.edit();
        let source = f.step.from.join(child);
        let dest = f.step.to.join(child);
        let mut waits = 0;
        let result = f
            .writer
            .save_with_status(f.tmp.path(), &f.before, edit, |wait, _| {
                assert!(!wait.is_zero());
                waits += 1;
                if waits == 1 {
                    return true;
                }
                assert_eq!(waits, 2);
                match change {
                    "tag" => f
                        .peer
                        .execute_batch("UPDATE tag_assignments SET assigned_utc='2002'")
                        .unwrap(),
                    "file" => {
                        // 待機中にハンドルを残さず、同じ名前・内容の別ファイルも検出する。
                        fs::rename(&dest, f.tmp.path().join("元の子")).unwrap();
                        fs::write(&dest, "移動").unwrap();
                    }
                    _ => {}
                }
                f.peer.execute_batch("COMMIT").unwrap();
                true
            });
        assert_eq!(waits, 2);
        if change == "none" {
            assert!(result?.1);
            f.check(&dest, "2001")?;
        } else {
            assert!(result.is_err());
            f.check(&source, if change == "tag" { "2002" } else { "2001" })?;
        }
    }
    Ok(())
}

#[test]
fn extended_wait_stops_without_a_deferred_write_when_another_save_arrives() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    let edit = f.edit();
    let mut waits = 0;
    let result = f
        .writer
        .save_with_status(f.tmp.path(), &f.before, edit, |_, _| {
            waits += 1;
            waits == 1
        });
    assert_eq!(waits, 2);
    assert!(result.is_err());
    f.peer.execute_batch("COMMIT").map_err(db)?;
    let _ = f.writer.read(f.tmp.path(), &f.tmp.path().join("unused"))?;
    f.check(&f.step.from, "2001")
}

fn start_store(root: &Path) -> io::Result<(Store, Arc<Tags>)> {
    let store = Store::start_in(Workers::prepare(), true, root.into(), root.into())?;
    let deadline = Instant::now() + Duration::from_secs(10);
    let tags = loop {
        if let Some(ResultMessage::Tags(result)) = store.poll() {
            break Arc::new(result?);
        }
        assert!(
            Instant::now() < deadline,
            "タグの初回読み込みが完了しません"
        );
        std::thread::sleep(Duration::from_millis(2));
    };
    Ok((store, tags))
}

#[test]
fn tag_retry_survives_focus_refresh_and_navigation_history() -> io::Result<()> {
    let f = Fixture::moved()?;
    let root = f.tmp.path();
    let (store, tags) = start_store(root)?;
    assert!(store.save(Save::Tags(tags, f.edit())));
    assert!(store.save(Save::RefreshTags));
    assert!(store.save(Save::Library(crate::library::Edit::Folder(root.into()))));
    assert!(store.save(Save::Library(crate::library::Edit::File(f.step.to.clone()))));
    // DB を解放する前に両方の履歴が書かれ、解放後にタグが一度だけ追従する。
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut released = false;
    loop {
        match store.poll() {
            Some(ResultMessage::Library(result)) => {
                let history = result?;
                assert!(history.folders.contains(&root.to_owned()));
                if history.files.contains(&f.step.to) {
                    assert!(!released);
                    f.peer.execute_batch("COMMIT").map_err(db)?;
                    released = true;
                }
            }
            Some(ResultMessage::TagMove(result)) => {
                let saved = result?;
                assert!(released && saved.has(&f.step.to, f.before.id_for_key("home").unwrap()));
                break;
            }
            _ => std::thread::sleep(Duration::from_millis(2)),
        }
        assert!(Instant::now() < deadline, "履歴とタグの保存が完了しません");
    }
    drop(store);
    f.check(&f.step.to, "2001")
}

#[test]
fn closing_store_drains_following_sessions_in_order_while_the_tag_writer_is_locked()
-> io::Result<()> {
    use crate::session::Session;
    use std::sync::mpsc;

    let f = Fixture::moved()?;
    let root = f.tmp.path();
    let (store, tags) = start_store(root)?;
    let (sent, received) = mpsc::channel();
    let started = Instant::now();
    assert!(store.save(Save::Tags(tags, f.edit())));
    // 延長待ちで受け取る1件目を捨てたり、2件目より後に書いたりしないこと。
    for name in ["最初", "最後"] {
        let folder = root.join(name);
        fs::create_dir(&folder)?;
        let session = Session::parse(&format!(
            "0 false true\n-\n0\tfalse\t13\t{}\t\n",
            folder.display()
        ))?;
        assert!(store.save(Save::FinishSession(session, sent.clone())));
    }
    // 通常の約4秒の待機中でも、終了時にはロック待ちを中断する。
    drop(store);
    assert!(started.elapsed() < Duration::from_secs(3));
    received.try_recv().unwrap()?;
    received.try_recv().unwrap()?;
    let last = Session::read(&root.join("session-v1.txt"))?.unwrap();
    assert_eq!(last.tabs[0].path, root.join("最後"));
    f.peer.execute_batch("COMMIT").map_err(db)?;
    f.check(&f.step.from, "2001")
}

#[test]
fn real_lock_beyond_four_seconds_retains_the_moved_assignment() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    f.writer
        .0
        .as_ref()
        .unwrap()
        .busy_timeout(Duration::from_secs(2))
        .map_err(db)?;
    let edit = f.edit();
    let started = Instant::now();
    let mut released = false;
    let mut waited_initial = false;
    let mut waited_extended = false;
    let (_, retried) =
        f.writer
            .save_with_status(f.tmp.path(), &f.before, edit, |interval, initial| {
                waited_initial |= initial;
                waited_extended |= !initial;
                if started.elapsed() < Duration::from_millis(4100) {
                    std::thread::sleep(interval);
                } else {
                    assert!(!released);
                    f.peer.execute_batch("COMMIT").unwrap();
                    released = true;
                }
                true
            })?;
    assert!(released && retried && waited_initial && waited_extended);
    let timeout: i64 = f
        .writer
        .0
        .as_ref()
        .unwrap()
        .pragma_query_value(None, "busy_timeout", |row| row.get(0))
        .map_err(db)?;
    assert_eq!(timeout, 2000);
    f.check(&f.step.to, "2001")
}

#[test]
fn locked_folder_move_undo_and_redo_keep_descendant_assignment() -> io::Result<()> {
    let child = Path::new(r"子\資料📁.txt");
    let mut f = Fixture::prepare(Some(child))?;
    let steps = Arc::new(vec![f.step.clone()]);
    for forward in [true, false, true] {
        let (source, target) = f.step.paths(forward);
        if !target.try_exists()? {
            fs::rename(source, target)?;
            f.peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
        }
        let edit = Edit::Moved(steps.clone(), forward);
        let (saved, retry) = f
            .writer
            .save_with_pause(f.tmp.path(), &f.before, edit, || {
                f.peer.execute_batch("COMMIT").unwrap();
            })?;
        assert!(retry);
        f.check(&target.join(child), "2001")?;
        f.before = saved;
    }
    Ok(())
}

#[test]
fn shell_child_receipt_requires_the_same_destination_as_the_verified_parent() -> io::Result<()> {
    let child = Path::new(r"子\資料.txt");
    for same in [true, false] {
        let mut f = Fixture::prepare(Some(child))?;
        let old = f.step.from.join(child);
        let dest = f.step.to.join(child);
        let reported = if same {
            dest.clone()
        } else {
            let other = f.step.to.join(r"子\資料 (2).txt");
            fs::write(&other, "移動")?;
            other
        };
        let edit = Edit::Transferred(
            Arc::new(vec![f.step.clone()]),
            Arc::new(vec![(old.clone(), reported)]),
        );
        let result = f.writer.save_with_pause(f.tmp.path(), &f.before, edit, || {
            assert!(same, "確認できない移動先は再試行しない");
            f.peer.execute_batch("COMMIT").unwrap();
        });
        if same {
            assert!(result?.1);
            f.check(&dest, "2001")?;
        } else {
            assert!(result.is_err());
            f.peer.execute_batch("ROLLBACK").map_err(db)?;
            f.check(&old, "2001")?;
        }
    }
    Ok(())
}

#[test]
fn locked_folder_move_rejects_descendant_replacement_during_wait() -> io::Result<()> {
    let child = Path::new(r"子\資料.txt");
    let mut f = Fixture::prepare(Some(child))?;
    let destination = f.step.to.join(child);
    let edit = f.edit();
    let result = f.writer.save_with_pause(f.tmp.path(), &f.before, edit, || {
        fs::rename(&destination, f.tmp.path().join("旧版")).unwrap();
        fs::write(&destination, "移動").unwrap();
        f.peer.execute_batch("COMMIT").unwrap();
    });
    assert!(result.is_err());
    f.check(&f.step.from.join(child), "2001")
}

#[test]
fn lock_shorter_than_timeout_rechecks_the_destination_and_restores_timeout() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    f.writer
        .0
        .as_ref()
        .unwrap()
        .busy_timeout(Duration::from_millis(50))
        .map_err(db)?;
    let edit = f.edit();
    let mut inspected = false;
    let result = f.writer.save_with_pause(f.tmp.path(), &f.before, edit, || {
        inspected = true;
        f.peer
            .execute(
                "INSERT INTO tag_assignments SELECT ?1,tag_id,'2002' FROM tag_assignments",
                [f.step.to.to_str().unwrap()],
            )
            .unwrap();
        f.peer.execute_batch("COMMIT").unwrap();
    });
    assert!(inspected);
    assert!(result.is_err());
    let c = f.writer.0.as_ref().unwrap();
    let timeout: i64 = c
        .pragma_query_value(None, "busy_timeout", |r| r.get(0))
        .map_err(db)?;
    assert_eq!(timeout, 50);
    let count: i64 = c
        .query_row("SELECT count(*) FROM tag_assignments", [], |r| r.get(0))
        .map_err(db)?;
    assert_eq!(count, 2);
    Ok(())
}

#[test]
fn missing_source_tag_prevents_partial_relocation() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    f.peer
        .execute(
            "INSERT INTO tag_assignments SELECT ?1,t.tag_id,'2002'
         FROM tags t JOIN tag_keys k USING(tag_key_id) WHERE k.key='work' AND t.owner IS NULL",
            [f.step.from.to_str().unwrap()],
        )
        .map_err(db)?;
    f.before = load(&f.peer)?;
    f.peer
        .execute_batch(
            "COMMIT; DELETE FROM tag_assignments WHERE assigned_utc='2002'; BEGIN IMMEDIATE",
        )
        .map_err(db)?;
    let edit = f.edit();
    let result = f
        .writer
        .save_with_pause(f.tmp.path(), &f.before, edit, || panic!("stale selection"));
    assert!(result.is_err());
    f.peer.execute_batch("ROLLBACK").map_err(db)?;
    f.check(&f.step.from, "2001")
}

#[test]
fn locked_move_and_undo_retry_once_and_keep_assignment_date() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    let steps = Arc::new(vec![f.step.clone()]);
    let edit = Edit::Transferred(steps.clone(), Arc::default());
    let (moved, retried) = f
        .writer
        .save_with_pause(f.tmp.path(), &f.before, edit, || {
            f.peer
                .execute_batch("INSERT INTO meta VALUES('unrelated','x'); COMMIT")
                .unwrap();
        })?;
    assert!(retried);
    f.check(&f.step.to, "2001")?;
    fs::rename(&f.step.to, &f.step.from)?;
    f.peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
    let (_, retried) =
        f.writer
            .save_with_pause(f.tmp.path(), &moved, Edit::Moved(steps, false), || {
                f.peer.execute_batch("ROLLBACK").unwrap();
            })?;
    assert!(retried);
    f.check(&f.step.from, "2001")
}

#[test]
fn locked_rename_rejects_new_source_or_replaced_destination() -> io::Result<()> {
    for replace in [false, true] {
        let mut f = Fixture::moved()?;
        let edit = f.edit();
        let result = f.writer.save_with_pause(f.tmp.path(), &f.before, edit, || {
            if replace {
                fs::rename(&f.step.to, f.tmp.path().join("退避")).unwrap();
                fs::write(&f.step.to, "別の内容").unwrap();
            } else {
                fs::write(&f.step.from, "別の内容").unwrap();
            }
            f.peer.execute_batch("COMMIT").unwrap();
        });
        assert!(result.is_err());
        f.check(&f.step.from, "2001")?;
        f.peer
            .execute_batch("BEGIN IMMEDIATE; ROLLBACK")
            .map_err(db)?;
    }
    Ok(())
}

#[test]
fn retry_does_not_move_an_assignment_replaced_by_another_window() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    let edit = f.edit();
    let result = f.writer.save_with_pause(f.tmp.path(), &f.before, edit, || {
        f.peer
            .execute_batch("UPDATE tag_assignments SET assigned_utc='2002'; COMMIT")
            .unwrap();
    });
    assert!(result.is_err());
    f.check(&f.step.from, "2002")
}

#[test]
fn repeated_busy_has_no_deferred_write_and_unconfirmed_paths_are_not_retried() -> io::Result<()> {
    let mut f = Fixture::moved()?;
    let edit = f.edit();
    let mut attempts = 0;
    assert!(
        f.writer
            .save_with_pause(f.tmp.path(), &f.before, edit, || attempts += 1)
            .is_err()
    );
    assert_eq!(attempts, 1);
    // 実運用と同じく接続側の待機を有効にしても、裏付けのない通知を
    // SQLite 内で遅延実行しない。
    f.writer
        .0
        .as_ref()
        .unwrap()
        .busy_timeout(Duration::from_secs(5))
        .map_err(db)?;
    let started = Instant::now();
    for edit in [
        Edit::Rename(f.step.from.clone(), f.step.to.clone()),
        Edit::Transferred(
            Arc::default(),
            Arc::new(vec![(f.step.from.clone(), f.step.to.clone())]),
        ),
        Edit::Set(f.step.from.clone(), BTreeMap::new()),
    ] {
        assert!(
            f.writer
                .save_with_pause(f.tmp.path(), &f.before, edit, || panic!("unexpected retry"))
                .is_err()
        );
    }
    assert!(started.elapsed() < Duration::from_secs(3));
    f.peer.execute_batch("ROLLBACK").map_err(db)?;
    let _ = f.writer.read(f.tmp.path(), &f.tmp.path().join("unused"))?;
    f.check(&f.step.from, "2001")
}
