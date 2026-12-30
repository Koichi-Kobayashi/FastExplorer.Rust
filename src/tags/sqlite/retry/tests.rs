use super::*;
use crate::journal::{ParentCache, Version};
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

impl Fixture {
    fn moved() -> io::Result<Self> {
        let tmp = tempfile::tempdir()?;
        let from = tmp.path().join("元.txt");
        let to = tmp.path().join("先.txt");
        fs::write(&from, "移動")?;
        let path = tmp.path().join("data.db");
        let peer = connect(&path)?;
        peer.execute(
            "INSERT INTO tag_assignments SELECT ?1,t.tag_id,'2001'
             FROM tags t JOIN tag_keys k USING(tag_key_id) WHERE k.key='home' AND t.owner IS NULL",
            [from.to_str().unwrap()],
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
        fs::rename(&from, &to)?;
        peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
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
    f.peer.execute_batch("ROLLBACK").map_err(db)?;
    let _ = f.writer.read(f.tmp.path(), &f.tmp.path().join("unused"))?;
    f.check(&f.step.from, "2001")
}
