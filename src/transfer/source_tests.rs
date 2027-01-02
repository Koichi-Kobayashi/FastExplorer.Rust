use super::*;
use std::{fs, io};

pub(crate) fn test_volumes() -> io::Result<(tempfile::TempDir, tempfile::TempDir)> {
    let here = std::env::current_dir()?.join("target");
    let there = std::env::var_os("FAST_EXPLORER_TEST_OTHER_VOLUME")
        .map(PathBuf::from)
        .expect("別ドライブの既存フォルダーを指定してください");
    assert!(there.is_absolute() && !same_root(&here, &there));
    assert!(merge::local_folder(&here) && merge::local_folder(&there));
    let mut builder = tempfile::Builder::new();
    builder.prefix("fe-mixed-");
    Ok((builder.tempdir_in(here)?, builder.tempdir_in(there)?))
}

// 別ドライブのコピーを先に確定し、同じドライブからの2件目の移動で
// 中止する。実際のShell通知、画面に渡す結果、Undo/Redoの対象を照合する。
#[test]
#[ignore = "別の固定ドライブにテスト専用の一時ディレクトリを作成する"]
fn mixed_volume_cancel_keeps_only_the_published_copy_and_first_move() -> io::Result<()> {
    let (local, remote) = test_volumes()?;
    let target = local.path().join("転送先");
    fs::create_dir(&target)?;
    let other = remote.path().join("コピー.txt");
    let first = local.path().join("移動A.txt");
    let second = local.path().join("移動B.txt");
    for path in [&first, &other, &second] {
        fs::write(path, path.file_name().unwrap().as_encoded_bytes())?;
    }
    let mut plan = Plan::for_drop(
        vec![first.clone(), other.clone(), second.clone()],
        target.clone(),
        true,
        0,
    );
    assert_eq!(
        plan.routing.mode,
        Mode::Mixed {
            moves: 2,
            copies: 1
        }
    );
    plan.track_moves = true;
    let mut receipts = plan.receipts(false);
    let check = receipts.check_source.take().unwrap();
    let progress = plan.layout.progress.clone();
    // 実際の転送元照合を通す。ShellがA/Bを入れ替えても後の方だけで中止。
    let started = OnceLock::new();
    receipts.check_source = Some(Arc::new(move |path| {
        let valid = check(path);
        if same_root(path, &target) && started.get_or_init(|| path.to_owned()) != path {
            progress.cancel();
        }
        valid
    }));
    let Message::DropDone(done) = plan.execute_batches(&[], receipts) else {
        panic!("転送結果がありません");
    };
    assert!(plan.layout.progress.cancelled() && done.mixed);
    let error = done.result.as_ref().unwrap_err();
    assert!(
        error.contains(&fill("転送先で確認した項目 {0} 件", 2)),
        "{error}"
    );
    assert_eq!((done.recorded_copies, done.unrecorded), (1, 0));
    assert_eq!(
        (done.history.len(), done.created.len(), done.tag_paths.len()),
        (2, 2, 1)
    );
    let (moved, pending) = if first.try_exists()? {
        (second, first)
    } else {
        (first, second)
    };
    let output = |path: &Path| done.destination.join(path.file_name().unwrap());
    assert_eq!(done.tag_paths[0], (moved.clone(), output(&moved)));
    let verify = |undone: bool| -> io::Result<()> {
        for path in [&other, &moved, &pending] {
            let copied_or_moved = !undone && path != &pending;
            assert_eq!(output(path).try_exists()?, copied_or_moved);
            assert_eq!(path.try_exists()?, undone || path != &moved);
            if copied_or_moved {
                assert!(done.created.contains(path.file_name().unwrap()));
                assert_eq!(
                    fs::read(output(path))?,
                    path.file_name().unwrap().as_encoded_bytes()
                );
            }
            if undone || path != &moved {
                assert_eq!(
                    fs::read(path)?,
                    path.file_name().unwrap().as_encoded_bytes()
                );
            }
        }
        Ok(())
    };
    verify(false)?;
    let undo = crate::journal::replay(&done.history, false);
    assert_eq!(undo.done.len(), 2, "{}", undo.note());
    verify(true)?;
    let redo = crate::journal::replay(&undo.done, true);
    assert_eq!(redo.done.len(), 2, "{}", redo.note());
    verify(false)
}

// A だけが競合し、B は比較画面に出ない。
fn files(root: &Path) -> io::Result<(PathBuf, PathBuf, PathBuf)> {
    let source = root.join("転送元");
    let target = root.join("転送先");
    fs::create_dir(&source)?;
    fs::create_dir(&target)?;
    let a = source.join("A.txt");
    let b = source.join("B.txt");
    fs::write(&a, b"first")?;
    fs::write(&b, b"second")?;
    fs::write(target.join("A.txt"), b"existing")?;
    Ok((a, b, target))
}

fn assert_rejected(plan: &Plan, choice: Choice) {
    // 未回答や比較待ちではなく、実行前の再照合で全体を止める。
    assert!(plan.ready(&[choice]));
    assert!(plan.batches(&[choice]).is_err());
    let Message::DropDone(done) = plan.execute(&[choice]) else {
        panic!("転送結果がありません");
    };
    assert!(done.result.is_err());
    assert!(done.created.is_empty());
    assert!(done.history.is_empty());
    assert!(done.tag_paths.is_empty());
    assert_eq!(done.unrecorded, 0);
}

#[test]
fn tab_destination_is_checked_again_after_a_conflict_prompt() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let (a, b, target) = files(temp.path())?;
    let paths = vec![a, b.clone()];
    let location = crate::journal::DropLocation::capture(&target, &paths, || false)?;
    let plan = Plan::for_drop(paths, target.clone(), true, 0).checked_tab(location);
    fs::rename(&target, temp.path().join("元の宛先"))?;
    fs::create_dir(&target)?;
    let Message::DropDone(done) = plan.execute(&[Choice::Skip]) else {
        panic!()
    };
    assert!(done.result.is_err());
    assert_eq!(fs::read(&b)?, b"second");
    assert_eq!(fs::read_dir(target)?.count(), 0);
    Ok(())
}

#[test]
fn a_single_move_preserves_new_occupants_of_the_source_or_destination() -> io::Result<()> {
    for swap_source in [true, false] {
        let root = tempfile::tempdir()?;
        let source = root.path().join("資料.txt");
        let target = root.path().join("転送先");
        fs::create_dir(&target)?;
        fs::write(&source, b"initial")?;
        let plan = Plan::new(vec![source.clone()], target.clone(), true, Some(17));
        let original = root.path().join("original");
        if swap_source {
            fs::rename(&source, &original)?;
            fs::write(&source, b"changed")?;
        } else {
            fs::rename(&target, &original)?;
            fs::create_dir(&target)?;
        }
        let Message::DropDone(done) = plan.execute(&[]) else {
            panic!()
        };
        assert!(done.result.is_err());
        assert!(done.history.is_empty() && done.tag_paths.is_empty());
        assert_eq!(fs::read_dir(&target)?.count(), 0);
        if swap_source {
            assert_eq!(fs::read(&original)?, b"initial");
            assert_eq!(fs::read(&source)?, b"changed");
        } else {
            assert_eq!(fs::read(&source)?, b"initial");
            assert_eq!(fs::read_dir(&original)?.count(), 0);
        }
    }
    Ok(())
}

#[test]
fn replaced_nonconflicting_source_blocks_paste_and_drop_before_any_transfer() -> io::Result<()> {
    for moving in [false, true] {
        for dropping in [false, true] {
            let temp = tempfile::tempdir()?;
            let (a, b, target) = files(temp.path())?;
            let c = b.with_file_name("C.txt");
            fs::write(&c, b"unchanged")?;
            // B より前の有効な C も転送しない。競合が最後に見つかる順序も試す。
            let plan = if dropping {
                Plan::for_drop(
                    vec![c.clone(), b.clone(), a.clone()],
                    target.clone(),
                    moving,
                    0,
                )
            } else {
                Plan::new(
                    vec![a.clone(), c.clone(), b.clone()],
                    target.clone(),
                    moving,
                    moving.then_some(7),
                )
            };
            let batches = plan.batches(&[Choice::Skip]).unwrap();
            assert_eq!(batches.normal, vec![c.clone(), b.clone()]);
            assert!(batches.both.is_empty() && batches.replacements.is_empty());
            let original = b.with_extension("original");
            fs::rename(&b, &original)?;
            fs::write(&b, b"switch")?;
            assert_rejected(&plan, Choice::Skip);
            assert_eq!(fs::read(&original)?, b"second");
            assert_eq!(fs::read(&b)?, b"switch");
            assert_eq!(fs::read(&c)?, b"unchanged");
            assert_eq!(fs::read(&a)?, b"first");
            assert_eq!(fs::read(target.join("A.txt"))?, b"existing");
            assert!(!target.join("B.txt").try_exists()?);
            assert!(!target.join("C.txt").try_exists()?);
        }
    }
    Ok(())
}

#[test]
fn scanning_destinations_cannot_refresh_a_replaced_selection() -> io::Result<()> {
    for merge in [false, true] {
        let temp = tempfile::tempdir()?;
        let (a, b, target) = files(temp.path())?;
        let source = a.parent().unwrap();
        let mut paths = if merge {
            let folder = target.join(source.file_name().unwrap());
            fs::create_dir(&folder)?;
            fs::write(folder.join("A.txt"), "existing")?;
            let other = temp.path().join("C.txt");
            fs::write(&other, "third")?;
            vec![source.to_owned(), other]
        } else {
            vec![b.clone(), a.clone()]
        };
        let routing = Routing::new(&mut paths, &target, true, Source::Explicit);
        let progress = Arc::new(TransferProgress::default());
        let originals = Originals::selected(&paths, &progress);
        // 転送先の照会が戻る前に、比較に出ないファイルまたは結合元ごと入れ替わる。
        if merge {
            fs::rename(source, temp.path().join("old"))?;
            fs::create_dir(source)?;
            fs::write(&a, "new")?;
        } else {
            fs::rename(&b, temp.path().join("old"))?;
        }
        fs::write(&b, "other")?;
        let plan = Plan::discover(paths, target, routing, originals, progress);
        assert_rejected(&plan, Choice::Skip);
        assert_eq!(fs::read(&b)?, b"other");
    }
    Ok(())
}

#[test]
fn replaced_source_parent_blocks_transfer_even_when_file_identity_matches() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let (a, initial, target) = files(temp.path())?;
    let parent = temp.path().join("別の転送元");
    fs::create_dir(&parent)?;
    let b = parent.join("B.txt");
    fs::rename(initial, &b)?;
    let old = temp.path().join("元の親");
    let before = Version::read(&b)?;
    let plan = Plan::for_drop(vec![a, b.clone()], target.clone(), true, 0);
    fs::rename(&parent, &old)?;
    fs::create_dir(&parent)?;
    fs::rename(old.join("B.txt"), &b)?;
    assert_eq!(Version::read(&b)?, before);
    assert_rejected(&plan, Choice::Skip);
    assert_eq!(fs::read(&b)?, b"second");
    assert!(!target.join("B.txt").try_exists()?);
    Ok(())
}

#[test]
fn replacement_before_details_load_cannot_be_authorized_by_late_comparison() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let (a, b, target) = files(temp.path())?;
    let plan = Plan::new(vec![a.clone(), b.clone()], target.clone(), false, None);
    let original = a.with_extension("original");
    fs::rename(&a, &original)?;
    fs::write(&a, b"other")?;
    // 比較ワーカーが差し替え後のファイルを読んだ場合、比較情報の再読込だけでは検出できない。
    let conflict = &plan.conflicts[0];
    conflict.details.set(conflict.read(&a)).unwrap();
    assert_rejected(&plan, Choice::Replace);
    assert_rejected(&plan, Choice::Both);
    assert_eq!(fs::read(original)?, b"first");
    assert_eq!(fs::read(a)?, b"other");
    assert_eq!(fs::read(b)?, b"second");
    assert_eq!(fs::read(target.join("A.txt"))?, b"existing");
    assert!(!target.join("B.txt").try_exists()?);
    Ok(())
}

#[test]
fn changed_skipped_source_does_not_block_an_unrelated_copy() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let (a, b, target) = files(temp.path())?;
    let plan = Plan::new(vec![a.clone(), b.clone()], target.clone(), false, None);
    let original = a.with_extension("original");
    fs::rename(&a, &original)?;
    fs::write(&a, b"other")?;
    let batches = plan.batches(&[Choice::Skip]).unwrap();
    assert_eq!(batches.normal, vec![b.clone()]);
    assert!(batches.both.is_empty() && batches.replacements.is_empty());
    let Message::DropDone(done) = plan.execute(&[Choice::Skip]) else {
        panic!("転送結果がありません");
    };
    assert!(done.result.is_ok(), "{:?}", done.result);
    assert_eq!(done.skipped, 1);
    assert_eq!(done.created.len(), 1);
    assert_eq!(fs::read(original)?, b"first");
    assert_eq!(fs::read(a)?, b"other");
    assert_eq!(fs::read(b)?, b"second");
    assert_eq!(fs::read(target.join("A.txt"))?, b"existing");
    assert_eq!(fs::read(target.join("B.txt"))?, b"second");
    Ok(())
}
