//! 全体検査の終了後、別グループの送出が終わるまでの差し替えを再現する。
use super::*;
use crate::transfer::Mode;
use std::io;

#[test]
fn merge_without_file_conflicts_tracks_children_and_preserves_existing_files() -> io::Result<()> {
    for moving in [false, true] {
        let tmp = tempfile::tempdir()?;
        // Shell に渡すパスは親を一段ずつ結合して Windows の区切りを使う。
        let from = tmp.path().join("元").join("資料");
        let root = tmp.path().join("先");
        let to = root.join("資料").join("月別");
        fs::create_dir_all(from.join("月別"))?;
        fs::create_dir_all(&to)?;
        let input = from.join("月別").join("項目");
        let output = to.join("項目");
        let unrelated = to.join("既存");
        fs::write(&input, b"new")?;
        fs::write(&unrelated, b"keep")?;
        let plan = crate::transfer::Plan::new(vec![from], root, moving, None);
        assert!(plan.conflicts.is_empty() && plan.layout.delegated().len() == 0);
        assert_eq!(plan.paths.as_slice(), std::slice::from_ref(&input));
        let crate::app::Message::DropDone(done) = plan.start(false) else {
            panic!("競合も上限超過もない結合");
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(fs::read(&output)?, b"new");
        assert_eq!(input.try_exists()?, !moving);
        assert_eq!(done.unrecorded, 0);
        assert!(done.history.iter().any(|step| step.to == output));
        let undo = crate::journal::replay(&done.history, false);
        assert_eq!(undo.done.len(), done.history.len(), "{}", undo.note());
        assert_eq!(fs::read(input)?, b"new");
        assert!(!output.try_exists()?);
        assert_eq!(fs::read(unrelated)?, b"keep");
    }
    Ok(())
}

#[test]
fn a_late_conflict_in_a_previously_clear_merge_stops_before_dispatch() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("元");
    let target = tmp.path().join("先");
    fs::create_dir(&source)?;
    fs::create_dir(&target)?;
    fs::write(source.join("項目"), b"new")?;
    let mut layout = Layout::default();
    let leaves = layout.expand(&source, &target).unwrap();
    assert_eq!(leaves[0].size, 3);
    layout.validate(Mode::Copy).map_err(io::Error::other)?;
    fs::write(target.join("項目"), b"keep")?;
    for moving in [false, true] {
        let mut completed = Completed::default();
        assert!(
            layout
                .transfer(
                    &[source.join("項目")],
                    tmp.path(),
                    moving,
                    false,
                    &mut completed
                )
                .is_err()
        );
        assert_eq!(completed.submitted, 0);
    }
    assert_eq!(fs::read(source.join("項目"))?, b"new");
    assert_eq!(fs::read(target.join("項目"))?, b"keep");
    Ok(())
}

#[test]
fn later_delegated_merge_rechecks_descendants_after_earlier_batches() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("元/資料");
    let target = tmp.path().join("先/資料");
    fs::create_dir_all(source.join("下位"))?;
    fs::create_dir_all(target.join("下位"))?;
    fs::write(source.join("下位/項目"), b"old")?;
    let mut layout = Layout {
        visited: ENTRY_LIMIT,
        ..Layout::default()
    };
    assert!(layout.expand(&source, &target).is_none());
    layout.validate(Mode::Copy).map_err(io::Error::other)?;
    fs::create_dir(target.join("下位/項目"))?;
    let mut completed = Completed {
        submitted: 1,
        ..Completed::default()
    };
    assert!(
        layout
            .transfer(
                std::slice::from_ref(&source),
                &tmp.path().join("先"),
                false,
                false,
                &mut completed
            )
            .is_err()
    );
    assert_eq!(completed.submitted, 1);
    assert_eq!(fs::read(source.join("下位/項目"))?, b"old");
    assert!(target.join("下位/項目").is_dir());
    Ok(())
}

fn prepare(root: &Path) -> io::Result<(Layout, PathBuf, PathBuf)> {
    let source = root.join("元/資料");
    let target = root.join("先/資料");
    let from = source.join("月別");
    let to = target.join("月別");
    fs::create_dir_all(&from)?;
    fs::create_dir_all(&to)?;
    fs::write(from.join("新規"), b"new")?;
    fs::write(from.join("競合"), b"input")?;
    fs::write(to.join("競合"), b"keep")?;
    let mut layout = Layout::default();
    assert!(layout.expand(&source, &target).is_some());
    layout.validate(Mode::Move).map_err(io::Error::other)?;
    Ok((layout, from, to))
}

#[test]
fn late_merge_swap_blocks_copy_move_and_keep_both_before_submission() -> io::Result<()> {
    for parent_only in [false, true] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let (layout, from, to) = prepare(root)?;
        let old = root.join("退避");
        if parent_only {
            // 転送先そのものは同じ実体。祖先だけを差し替える。
            let previous = Version::read(&to)?;
            let parent = to.parent().unwrap();
            fs::rename(parent, &old)?;
            fs::create_dir(parent)?;
            fs::rename(old.join("月別"), &to)?;
            assert!(Version::read(&to)?.same_directory(previous));
        } else {
            fs::rename(&to, &old)?;
            fs::create_dir(&to)?;
        }
        for moving in [false, true] {
            for both in [false, true] {
                let mut sent = Completed::default();
                let item = from.join(if both { "競合" } else { "新規" });
                assert!(
                    layout
                        .transfer(&[item], &root.join("先"), moving, both, &mut sent)
                        .is_err()
                );
                assert_eq!(sent.submitted, 0);
                assert!(sent.created.is_empty() && sent.history.is_empty());
            }
        }
        assert_eq!(fs::read(from.join("新規"))?, b"new");
        assert_eq!(fs::read(from.join("競合"))?, b"input");
        assert_eq!(fs::read_dir(&to)?.count(), usize::from(parent_only));
        assert_eq!(
            fs::read(if parent_only { &to } else { &old }.join("競合"))?,
            b"keep"
        );
    }
    Ok(())
}

#[test]
fn merge_pins_parents_only_during_submission_and_allows_child_moves() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let (layout, from, to) = prepare(root)?;
    let paths = [from.join("新規")];
    let held = layout.guard_batch(&to, &paths).map_err(io::Error::other)?;
    let other = root.join("別名");
    assert!(fs::rename(&to, &other).is_err());
    assert!(fs::rename(&from, &other).is_err());
    fs::rename(&paths[0], to.join("新規"))?;
    drop(held);
    // 先行した子の移動で親の更新日時が変わっても、同じ親なら次を送れる。
    let next = [from.join("競合")];
    let held = layout.guard_batch(&to, &next).map_err(io::Error::other)?;
    fs::rename(&next[0], to.join("別名"))?;
    drop(held);
    assert_eq!(fs::read(to.join("新規"))?, b"new");
    assert_eq!(fs::read(to.join("別名"))?, b"input");
    assert_eq!(fs::read(to.join("競合"))?, b"keep");
    // 元の整理を開始する時点では親の移動も妨げない。
    fs::rename(&from, &other)?;
    fs::rename(&to, &from)?;
    Ok(())
}
