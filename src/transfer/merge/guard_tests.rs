//! 全体検査の終了後、別グループの送出が終わるまでの差し替えを再現する。
use super::*;
use crate::transfer::Mode;
use std::io;

#[test]
#[ignore = "scripts/Test-MergedPermissions.ps1 で専用の結合元を用意して実行する"]
fn delegated_merge_keeps_protected_descendants_before_and_after_review() -> io::Result<()> {
    let special = PathBuf::from(
        std::env::var_os("FAST_EXPLORER_TEST_INHERITANCE")
            .ok_or_else(|| io::Error::other("専用の継承元が必要です"))?,
    );
    let source = special.parent().unwrap();
    let destination = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
    let target = destination.path().join(source.file_name().unwrap());
    let to = target.join(special.file_name().unwrap());
    fs::create_dir_all(&to)?;
    let probe = tempfile::tempdir_in(&special)?;
    let expected = Version::read(&special)?;
    let mut layout = Layout {
        visited: LOCAL_LIMIT,
        ..Layout::default()
    };
    assert!(layout.expand(source, &target).is_none());
    // 通常の親ごと委譲するときと、追加比較で個別権限付きの子だけ委譲するときの両方。
    for branch in [source, special.as_path()] {
        assert!(layout.is_delegated(branch));
        layout.validate(Mode::Copy).map_err(io::Error::other)?;
        let paths = [branch.to_owned()];
        for error in [
            layout.validate(Mode::Move).unwrap_err(),
            layout.recheck_trees(&paths, true).unwrap_err(),
        ] {
            assert!(error.contains(&special.display().to_string()), "{error}");
            assert!(error.contains("アクセス権"), "{error}");
        }
        assert_eq!(Version::read(&special)?, expected);
        assert!(probe.path().is_dir());
        assert!(fs::read_dir(&to)?.next().is_none());
        if branch == source {
            layout.extend();
            layout.visited = EXTENDED_LIMIT - 3;
            let leaves = layout
                .retry(source, destination.path())
                .map_err(io::Error::other)?
                .unwrap();
            assert_eq!(leaves.len(), 1);
            assert_eq!(leaves[0].source, special);
        }
    }
    Ok(())
}

#[test]
#[ignore = "scripts/Test-MergedPermissions.ps1 で異なる継承元を用意して実行する"]
fn first_delegated_move_rechecks_changed_child_permissions() -> io::Result<()> {
    let special = tempfile::tempdir_in(
        std::env::var_os("FAST_EXPLORER_TEST_INHERITANCE")
            .ok_or_else(|| io::Error::other("専用の継承元が必要です"))?,
    )?;
    let tmp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
    let source = tmp.path().join("元/資料");
    let target = tmp.path().join("先/資料");
    fs::create_dir_all(source.join("下位"))?;
    fs::create_dir_all(target.join("下位/追加"))?;
    let mut layout = Layout {
        visited: LOCAL_LIMIT,
        ..Default::default()
    };
    assert!(layout.expand(&source, &target).is_none());
    layout.validate(Mode::Move).map_err(io::Error::other)?;

    // 事前検査の後に、別の親から権限を引き継いだ子を差し込む。
    let before = Version::read(&source)?;
    let child = source.join("下位").join("追加");
    let original = special.path().join("追加");
    fs::create_dir(&original)?;
    fs::write(original.join("残す"), b"data")?;
    fs::rename(&original, &child)?;
    assert_eq!(Version::read(&source)?, before);
    let mut completed = Completed {
        // 検査が退行した場合でも実際には移動させない。
        check_source: Some(std::sync::Arc::new(|_| false)),
        ..Default::default()
    };
    let err = layout
        .transfer(
            std::slice::from_ref(&source),
            target.parent().unwrap(),
            true,
            false,
            &mut completed,
        )
        .unwrap_err();
    assert!(
        err.contains("アクセス権") && err.contains(&child.display().to_string()),
        "{err}"
    );
    assert_eq!(completed.submitted, 0);
    assert_eq!(fs::read(child.join("残す"))?, b"data");
    assert!(fs::read_dir(target.join("下位/追加"))?.next().is_none());
    Ok(())
}

#[test]
fn extended_review_reindexes_conflicts_and_never_starts_the_transfer() -> io::Result<()> {
    use crate::transfer::{Choice, Message, ParentCache, Plan, Review};
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("元/資料");
    let destination = tmp.path().join("先");
    let target = destination.join("資料");
    fs::create_dir_all(&source)?;
    fs::create_dir_all(&target)?;
    fs::write(source.join("同名"), b"new")?;
    fs::write(source.join("追加"), b"add")?;
    fs::write(target.join("同名"), b"keep")?;
    let last = tmp.path().join("後続");
    fs::write(&last, b"last")?;
    fs::write(destination.join("後続"), b"keep")?;

    // 経過時間やディスクの速度に依存せず、最初の結合だけが上限に達した状態を作る。
    let mut plan = Plan::new(vec![last.clone()], destination.clone(), false, None);
    plan.layout.visited = LOCAL_LIMIT;
    assert!(plan.layout.expand(&source, &target).is_none());
    std::sync::Arc::get_mut(plan.originals.as_mut().unwrap())
        .unwrap()
        .capture(&source, &mut ParentCache::default());
    plan.paths.insert(0, source.clone());
    plan.conflicts[0].index = 1;
    let workers = crate::worker::Workers::new(Default::default());
    let mut review = Review::new(std::sync::Arc::new(plan), workers.ctx());
    assert!(review.plan.layout.can_extend());
    review.retry = true;
    review.submit(&workers);
    let deadline = Instant::now() + Duration::from_secs(10);
    let result = loop {
        if let Some(message) = workers.next() {
            break message;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    let Message::ReviewTransfer(plan) = result else {
        panic!("転送前の再確認が必要")
    };
    assert!(plan.has_notice() && !plan.layout.can_extend());
    assert_eq!(plan.layout.delegated().len(), 0);
    assert_eq!(plan.conflicts.len(), 2);
    assert_eq!(plan.paths[plan.conflicts[0].index], source.join("同名"));
    assert_eq!(plan.paths[plan.conflicts[1].index], last);
    let batch = plan
        .batches(&[Choice::Skip, Choice::Skip])
        .map_err(io::Error::other)?;
    assert_eq!(batch.normal, [source.join("追加")]);
    assert_eq!(fs::read(target.join("同名"))?, b"keep");
    assert!(!target.join("追加").try_exists()?);
    Ok(())
}

#[test]
fn extended_review_delegates_only_whole_unfinished_branches() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("元/資料");
    let destination = tmp.path().join("先");
    let target = destination.join("資料");
    for branch in ["春", "秋"] {
        fs::create_dir_all(source.join(branch))?;
        fs::create_dir_all(target.join(branch))?;
        for file in ["前半", "後半"] {
            fs::write(source.join(branch).join(file), b"source")?;
            fs::write(target.join(branch).join(file), b"target")?;
        }
    }
    fs::write(source.join("競合"), b"new")?;
    fs::write(target.join("競合"), b"keep")?;
    fs::write(source.join("追加"), b"add")?;
    let mut layout = Layout {
        visited: LOCAL_LIMIT,
        ..Layout::default()
    };
    assert!(layout.expand(&source, &target).is_none());
    layout.extend();
    // 親1件＋直下4件＋子2件の実体照合＋先に開いた子の中の1件だけが収まる。
    // どちらの子が先でも、途中の競合を個別処理と Shell の両方に渡さない。
    layout.visited = EXTENDED_LIMIT - 8;
    let leaves = layout
        .retry(&source, &destination)
        .map_err(io::Error::other)?
        .unwrap();
    assert_eq!(layout.visited, EXTENDED_LIMIT);
    assert_eq!(leaves.len(), 4);
    assert_eq!(layout.delegated().len(), 2);
    assert_eq!(layout.folders.len(), 1);
    assert_eq!(layout.targets.len(), 2);
    assert_eq!(
        leaves
            .iter()
            .filter_map(|i| i.conflict.as_ref())
            .collect::<Vec<_>>(),
        [&target.join("競合")]
    );
    for item in &leaves {
        assert_eq!(item.source.parent(), Some(source.as_path()));
        assert_eq!(layout.destination(&item.source, &destination), target);
        assert_eq!(layout.is_delegated(&item.source), item.directory);
        if item.directory {
            let dest = target.join(item.source.file_name().unwrap());
            assert!(
                !layout
                    .fresh(&item.source, &dest, false)
                    .map_err(io::Error::other)?
            );
            assert!(
                layout
                    .guard_batch(&target, std::slice::from_ref(&item.source))
                    .is_ok()
            );
        }
    }
    layout.validate(Mode::Copy).map_err(io::Error::other)?;
    assert_eq!(fs::read(target.join("競合"))?, b"keep");
    assert!(!target.join("追加").exists());
    // 親自体が無傷でも、詳細確認中に未展開の子だけ入れ替われば中止する。
    let child = target.join("春");
    fs::rename(&child, target.join("旧"))?;
    fs::create_dir(&child)?;
    assert!(layout.guard_batch(&target, &[source.join("春")]).is_err());
    assert!(layout.validate(Mode::Copy).is_err());
    Ok(())
}

#[test]
fn extended_review_rejects_replaced_roots_and_cancelled_scans() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("元");
    let target = tmp.path().join("先");
    fs::create_dir(&source)?;
    fs::create_dir(&target)?;
    for cancel in [true, false] {
        let mut layout = Layout {
            visited: LOCAL_LIMIT,
            ..Layout::default()
        };
        assert!(layout.expand(&source, &target).is_none());
        layout.extend();
        if cancel {
            layout.progress.cancel();
        } else {
            fs::rename(&source, tmp.path().join("旧"))?;
            fs::create_dir(&source)?;
        }
        assert!(layout.retry(&source, tmp.path()).is_err());
        assert!(layout.targets.is_empty());
    }
    Ok(())
}

#[test]
fn empty_tree_merge_keeps_the_destination_and_replays_only_the_source() -> io::Result<()> {
    // 履歴に戻せる継承権限を持つ親の下でのみ、空の木の整理を試す。
    let tmp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
    let source = tmp.path().join("元").join("資料");
    let child = source.join("月別");
    let destination = tmp.path().join("先");
    let target = destination.join("資料").join("月別");
    fs::create_dir_all(&child)?;
    fs::create_dir_all(&target)?;
    let keep = target.join("既存.txt");
    fs::write(&keep, b"keep")?;
    let previous = Version::read(&target)?;
    for moving in [false, true] {
        let plan =
            crate::transfer::Plan::new(vec![source.clone()], destination.clone(), moving, None);
        assert!(plan.paths.is_empty() && !plan.has_notice());
        let crate::app::Message::DropDone(done) = plan.start(true) else {
            panic!("空の木に Windows 側の結合は不要");
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        if !moving {
            assert!(child.is_dir());
            assert!(done.history.is_empty() && done.tag_paths.is_empty());
            continue;
        }
        assert!(!source.try_exists()?);
        assert_eq!(done.history.len(), 2);
        assert!(done.tag_paths.contains(&(child.clone(), target.clone())));
        let mut group = done.history.clone();
        for redo in [false, true] {
            let report = crate::journal::replay(&group, redo);
            assert_eq!(report.done.len(), 2, "{}", report.note());
            assert_eq!(source.is_dir(), !redo);
            assert_eq!(child.is_dir(), !redo);
            assert_eq!(Version::read(&target)?, previous);
            assert_eq!(fs::read(&keep)?, b"keep");
            group = report.done;
        }
    }
    Ok(())
}

#[test]
fn cancelled_merge_does_not_start_cleaning_empty_parents() -> io::Result<()> {
    let tmp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
    let source = tmp.path().join("元");
    let target = tmp.path().join("先");
    fs::create_dir_all(source.join("子"))?;
    fs::create_dir_all(target.join("子"))?;
    let mut layout = Layout::default();
    assert!(layout.expand(&source, &target).unwrap().is_empty());
    layout.validate(Mode::Move).map_err(io::Error::other)?;
    layout.progress.cancel();
    let mut completed = Completed::default();
    assert!(layout.finish_move(Mode::Move, &mut completed).is_err());
    assert!(source.join("子").is_dir() && target.join("子").is_dir());
    assert!(completed.removed.is_empty() && completed.tag_paths.is_empty());
    Ok(())
}

#[test]
fn empty_tree_rechecks_ancestors_even_without_a_shell_batch() -> io::Result<()> {
    for swap_destination in [false, true] {
        let tmp = tempfile::tempdir()?;
        let source = tmp.path().join("元").join("資料");
        let target = tmp.path().join("先").join("資料");
        fs::create_dir_all(&source)?;
        fs::create_dir_all(&target)?;
        let mut layout = Layout::default();
        assert!(layout.expand(&source, &target).unwrap().is_empty());
        layout.validate(Mode::Move).map_err(io::Error::other)?;
        let leaf = if swap_destination { &target } else { &source };
        let parent = leaf.parent().unwrap();
        let old = tmp.path().join("旧");
        // 末端は同一のまま親だけを差し替える。末端の ID と作成時刻だけでは検出できない。
        fs::rename(parent, &old)?;
        fs::create_dir(parent)?;
        fs::rename(old.join("資料"), leaf)?;
        let mut completed = Completed::default();
        assert!(layout.finish_move(Mode::Move, &mut completed).is_err());
        assert!(source.is_dir() && target.is_dir());
        assert!(completed.removed.is_empty() && completed.tag_paths.is_empty());
    }
    Ok(())
}

#[test]
fn fixed_drive_merge_compares_conflicts_beyond_the_initial_budget() -> io::Result<()> {
    assert!(!fixed_drive(Path::new(r"\\test-server\folder")));
    let tmp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
    if !fixed_drive(tmp.path()) {
        return Ok(());
    }
    let source = tmp.path().join("元").join("資料");
    let destination = tmp.path().join("先");
    let target = destination.join("資料");
    fs::create_dir_all(&source)?;
    fs::create_dir_all(&target)?;
    for i in 0..ENTRY_LIMIT {
        fs::write(source.join(format!("{i:04}")), [])?;
    }
    fs::write(source.join("末尾.txt"), b"new")?;
    fs::write(target.join("末尾.txt"), b"keep")?;
    let plan = crate::transfer::Plan::new(vec![source], destination, false, None);
    assert_eq!(plan.layout.delegated().len(), 0);
    assert_eq!(plan.paths.len(), ENTRY_LIMIT + 1);
    assert_eq!(plan.conflicts.len(), 1);
    assert_eq!(plan.conflicts[0].target, target.join("末尾.txt"));
    let batches = plan
        .batches(&[crate::transfer::Choice::Skip])
        .map_err(io::Error::other)?;
    assert_eq!(batches.normal.len(), ENTRY_LIMIT);
    assert_eq!(fs::read(target.join("末尾.txt"))?, b"keep");
    Ok(())
}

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
fn delegated_merge_rechecks_descendants_in_first_and_later_batches() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let source = tmp.path().join("元/資料");
    let target = tmp.path().join("先/資料");
    fs::create_dir_all(source.join("下位"))?;
    fs::create_dir_all(target.join("下位"))?;
    fs::write(source.join("下位/項目"), b"old")?;
    let mut layout = Layout {
        visited: LOCAL_LIMIT,
        ..Layout::default()
    };
    assert!(layout.expand(&source, &target).is_none());
    layout.validate(Mode::Copy).map_err(io::Error::other)?;
    fs::create_dir(target.join("下位/項目"))?;
    for submitted in [0, 1] {
        let mut completed = Completed {
            submitted,
            check_source: Some(std::sync::Arc::new(|_| false)),
            ..Completed::default()
        };
        let error = layout
            .transfer(
                std::slice::from_ref(&source),
                &tmp.path().join("先"),
                false,
                false,
                &mut completed,
            )
            .unwrap_err();
        assert!(
            error.contains(&target.join("下位").join("項目").display().to_string()),
            "{error}"
        );
        assert_eq!(completed.submitted, submitted);
    }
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
fn merge_rechecks_child_kind_with_the_parent_pinned() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let (layout, from, to) = prepare(tmp.path())?;
    let path = from.join("新規");
    fs::rename(&path, from.join("退避"))?;
    fs::create_dir(&path)?;
    assert!(layout.guard_batch(&to, &[path]).is_err());
    assert_eq!(fs::read(from.join("退避"))?, b"new");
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
