use super::*;
use std::{fs, io};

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
