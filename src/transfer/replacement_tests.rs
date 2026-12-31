use super::*;
use std::{
    fs::{self, File},
    io::{self, Write},
};

// 比較結果が届き、利用者が置換を選ぶ直前まで進める。
// タグの追従用に移動先の通知も要求する。クリップボードは使用しない。
fn compared(root: &Path, moving: bool, mixed: bool) -> io::Result<Arc<Plan>> {
    let destination = root.join("転送先");
    fs::create_dir(&destination)?;
    let source = root.join("資料.txt");
    fs::write(&source, b"new")?;
    fs::write(root.join("資料.txt:extra"), b"abc")?;
    fs::write(destination.join("資料.txt"), b"old")?;
    fs::write(destination.join("資料.txt:extra"), b"def")?;
    let mut paths = Vec::new();
    if mixed {
        let other = root.join("新規.txt");
        fs::write(&other, b"unrelated")?;
        paths.push(other);
    }
    paths.push(source.clone());
    let Message::ReviewTransfer(plan) = Plan::new(paths, destination, moving, None).start(true)
    else {
        panic!("競合確認がありません");
    };
    assert_eq!(plan.conflicts.len(), 1);
    let conflict = &plan.conflicts[0];
    conflict.details.set(conflict.read(&source)).unwrap();
    assert!(plan.ready(&[Choice::Replace]));
    Ok(plan)
}

#[test]
fn same_size_and_time_edits_to_either_file_or_stream_block_replacement() -> io::Result<()> {
    for moving in [false, true] {
        for edit_source in [false, true] {
            for edit_stream in [false, true] {
                let dir = tempfile::tempdir()?;
                let root = dir.path();
                let plan = compared(root, moving, true)?;
                let destination = root.join("転送先");
                let folder = if edit_source { root } else { &destination };
                let file = folder.join("資料.txt");
                let stream = folder.join("資料.txt:extra");
                let version = Version::read(&file)?;
                let modified = fs::metadata(&file)?.modified()?;
                // 切り詰めずに3バイトだけ変更し、ほかのストリームには触れない。
                File::options()
                    .write(true)
                    .open(if edit_stream { &stream } else { &file })?
                    .write_all(b"own")?;
                File::options()
                    .write(true)
                    .open(&file)?
                    .set_modified(modified)?;
                assert_eq!(Version::read(&file)?, version);

                let Message::DropDone(done) = plan.execute(&[Choice::Replace]) else {
                    panic!("転送結果がありません");
                };
                assert!(done.result.is_err());
                assert!(done.created.is_empty());
                assert!(done.history.is_empty());
                assert!(done.tag_paths.is_empty());
                assert_eq!(done.skipped, 0);
                assert_eq!(done.unrecorded, 0);
                assert_eq!(fs::read(root.join("新規.txt"))?, b"unrelated");
                assert!(!destination.join("新規.txt").try_exists()?);
                for (parent, body, data) in [
                    (root, b"new", b"abc"),
                    (destination.as_path(), b"old", b"def"),
                ] {
                    let edited = parent == folder;
                    let body = if edited && !edit_stream { b"own" } else { body };
                    let data = if edited && edit_stream { b"own" } else { data };
                    assert_eq!(fs::read(parent.join("資料.txt"))?, body);
                    assert_eq!(fs::read(parent.join("資料.txt:extra"))?, data);
                }
                assert_eq!(destination.read_dir()?.count(), 1);
            }
        }
    }
    Ok(())
}

#[test]
fn checked_files_cannot_be_edited_between_preflight_and_publication() -> io::Result<()> {
    for moving in [false, true] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let plan = compared(root, moving, false)?;
        let batches = plan.batches(&[Choice::Replace]).unwrap();
        for parent in [root.to_owned(), root.join("転送先")] {
            for name in ["資料.txt", "資料.txt:extra"] {
                let path = parent.join(name);
                assert!(File::options().write(true).open(&path).is_err());
            }
            assert!(fs::rename(parent.join("資料.txt"), parent.join("別名.txt")).is_err());
        }
        // 計画を破棄すれば、元のファイルのままで通常の編集に戻れる。
        drop(batches);
        for parent in [root.to_owned(), root.join("転送先")] {
            File::options().write(true).open(parent.join("資料.txt"))?;
            File::options()
                .write(true)
                .open(parent.join("資料.txt:extra"))?;
        }
    }
    Ok(())
}

#[test]
fn cancelled_comparison_and_locked_target_allow_no_destructive_choice() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let source = root.join("資料.txt");
    let folder = root.join("転送先");
    fs::create_dir(&folder)?;
    let target = folder.join("資料.txt");
    fs::write(&source, b"new")?;
    fs::write(&target, b"old")?;
    for cancelled in [true, false] {
        let plan = Plan::new(vec![source.clone()], folder.clone(), false, None);
        let writer = (!cancelled)
            .then(|| File::options().write(true).open(&target))
            .transpose()?;
        let conflict = &plan.conflicts[0];
        conflict
            .details
            .set(conflict.compare(&source, &AtomicBool::new(cancelled)))
            .unwrap();
        drop(writer);
        assert!(!plan.ready(&[Choice::Replace]));
        assert!(plan.batches(&[Choice::Replace]).is_err());
        assert!(plan.ready(&[Choice::Skip]));
        assert!(plan.ready(&[Choice::Both]));
        assert_eq!(fs::read(&source)?, b"new");
        assert_eq!(fs::read(&target)?, b"old");
    }
    Ok(())
}

#[test]
fn cancelling_locked_replacement_keeps_both_files() -> io::Result<()> {
    for moving in [false, true] {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let plan = compared(root, moving, false)?;
        let destination = root.join("転送先").join("資料.txt");
        let before = fs::read(&destination)?;
        let mut batch = plan.batches(&[Choice::Replace]).map_err(io::Error::other)?;
        let replacement = batch.replacements.pop().unwrap();
        plan.layout.progress.cancel();
        assert!(
            matches!(replacement.publish(&plan.layout.progress), Err(e) if e.kind() == io::ErrorKind::Interrupted)
        );
        assert_eq!(fs::read(root.join("資料.txt"))?, b"new");
        assert_eq!(fs::read(destination)?, before);
    }
    Ok(())
}

#[test]
fn replacement_publishes_streams_and_only_new_items_enter_history() -> io::Result<()> {
    for moving in [false, true] {
        for mixed in [false, true] {
            let dir = tempfile::tempdir()?;
            let root = dir.path();
            let plan = compared(root, moving, mixed)?;
            let Message::DropDone(done) = plan.execute(&[Choice::Replace]) else {
                panic!("転送結果がありません");
            };
            assert!(done.result.is_ok(), "{:?}", done.result);
            let destination = root.join("転送先");
            let source = root.join("資料.txt");
            let target = destination.join("資料.txt");
            assert_eq!(fs::read(&target)?, b"new");
            assert_eq!(fs::read(destination.join("資料.txt:extra"))?, b"abc");
            assert_eq!(done.skipped, 0);
            assert_eq!(done.unrecorded, 0);
            assert_eq!(done.created.len(), 1 + usize::from(mixed));
            assert!(done.created.contains(target.file_name().unwrap()));
            assert_eq!(destination.read_dir()?.count(), done.created.len());
            if moving {
                assert!(!source.try_exists()?);
                assert!(done.tag_paths.contains(&(source, target)));
            } else {
                assert_eq!(fs::read(source)?, b"new");
                assert_eq!(fs::read(root.join("資料.txt:extra"))?, b"abc");
                assert!(done.tag_paths.is_empty());
            }

            // 置換前のデータは履歴にない。混在した新規項目だけが取り消せる。
            assert_eq!(done.history.len(), usize::from(mixed));
            if mixed {
                let from = root.join("新規.txt");
                let to = destination.join("新規.txt");
                assert!(done.created.contains(to.file_name().unwrap()));
                assert_eq!(fs::read(&to)?, b"unrelated");
                assert_eq!(from.try_exists()?, !moving);
                assert_eq!(done.history[0].paths(true), (from.as_path(), to.as_path()));
            }
        }
    }
    Ok(())
}
