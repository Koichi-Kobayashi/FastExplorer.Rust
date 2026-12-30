//! 全体検査の終了後、別グループの送出が終わるまでの差し替えを再現する。
use super::*;
use crate::transfer::Mode;
use std::io;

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
