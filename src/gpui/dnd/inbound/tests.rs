use super::*;
use std::rc::Rc;

// 通常版と同じ、匿名パイプでつながった別プロセスの Shell データを使う。
#[path = "../../../file_drop/ole/peer.rs"]
mod peer;

#[test]
fn shift_never_removes_a_source_on_a_different_drive_or_share() {
    let folder = Path::new(r"C:\dst");
    let local = PathBuf::from(r"c:\src\local");
    let mixed = [local, PathBuf::from(r"D:\src\other")];
    assert_eq!(
        move_intent(&mixed[..1], folder, true, false),
        Some(Intent::Move)
    );
    assert_eq!(
        move_intent(&mixed[1..], folder, false, true),
        Some(Intent::Copy)
    );
    for paths in [mixed.clone(), [mixed[1].clone(), mixed[0].clone()]] {
        assert_eq!(move_intent(&paths, folder, false, true), Some(Intent::Move));
    }
    for paths in [&mixed[..], &mixed[1..]] {
        assert_eq!(move_intent(paths, folder, true, true), None);
        assert_eq!(move_intent(paths, folder, false, false), None);
    }
    let remote = [PathBuf::from(r"\\srv\資料\a.txt")];
    assert_eq!(
        move_intent(&remote, Path::new(r"\\SRV\資料\宛先"), false, true),
        Some(Intent::Move)
    );
    assert_eq!(
        move_intent(&remote, Path::new(r"\\srv\別名\宛先"), false, true),
        Some(Intent::Copy)
    );
}

#[test]
fn only_explicit_permitted_moves_use_shift() {
    let both = DROPEFFECT_COPY | DROPEFFECT_MOVE;
    let none = MODIFIERKEYS_FLAGS::default();
    for preferred in [DROPEFFECT_NONE, DROPEFFECT_COPY, DROPEFFECT_MOVE] {
        assert_eq!(action(both, none, preferred), Some(Intent::Copy));
        assert_eq!(action(both, MK_SHIFT, preferred), Some(Intent::Move));
        assert_eq!(action(DROPEFFECT_COPY, MK_SHIFT, preferred), None);
        assert_eq!(action(DROPEFFECT_MOVE, MK_CONTROL, preferred), None);
        assert_eq!(action(both, MK_SHIFT | MK_CONTROL, preferred), None);
        assert_eq!(action(both, MK_RBUTTON, preferred), None);
        assert_eq!(action(both, MODIFIERKEYS_FLAGS(MK_ALT), preferred), None);
    }
    assert_eq!(action(both, none, DROPEFFECT_LINK), None);
    assert_eq!(action(DROPEFFECT_LINK, MK_CONTROL, DROPEFFECT_COPY), None);
}

#[test]
fn cross_process_drop_requires_permission_and_consumes_each_offer_once() -> Result<()> {
    let _ole = peer::Apartment::enter()?;
    let dir = tempfile::tempdir()?;
    let paths = [dir.path().join("資料😀.txt"), dir.path().join("見積書.txt")];
    for p in &paths {
        std::fs::write(p, b"test")?;
    }
    let both = DROPEFFECT_COPY | DROPEFFECT_MOVE;
    for (keys, allowed, pending, expect) in [
        (MK_CONTROL, both, false, Some(Intent::Copy)),
        (MK_SHIFT, both, false, Some(Intent::Move)),
        (MK_SHIFT, DROPEFFECT_COPY, false, None),
        (MK_SHIFT, both, true, None),
        (MK_SHIFT | MK_CONTROL, both, false, None),
    ] {
        peer::with_sender(&paths, |data| {
            // Shell が一時ディレクトリの短い名前を展開する場合がある。
            // 実際の GPUI と同じく DragEnter で通知された表記のまま照合する。
            let offered = Files::read(data).unwrap().paths().collect::<Vec<_>>();
            let canonical = |items: &[PathBuf]| {
                items
                    .iter()
                    .map(|p| p.canonicalize().unwrap())
                    .collect::<Vec<_>>()
            };
            assert_eq!(canonical(&offered), canonical(&paths));
            let received = Rc::new(RefCell::new(None));
            let target = received.clone();
            let receiver: IDropTarget = Receiver {
                hwnd: HWND::default(),
                offer: Default::default(),
                helper: OnceCell::from(None),
                probe: Box::new(move |files, weak| {
                    if !pending {
                        capture(files, weak)
                    }
                }),
                dispatch: Box::new(move |input, _| {
                    if let Input::Submit(submission) = input {
                        target.replace(Some(submission));
                    }
                    true
                }),
            }
            .into();
            let pt = POINTL::default();
            let mut effect = allowed;
            unsafe { receiver.DragEnter(data, keys, pt, &mut effect).unwrap() };
            effect = allowed;
            unsafe { receiver.DragOver(keys, pt, &mut effect).unwrap() };
            assert_eq!(
                effect,
                match expect {
                    Some(Intent::Move) => DROPEFFECT_MOVE,
                    Some(Intent::Copy) => DROPEFFECT_COPY,
                    None => DROPEFFECT_NONE,
                }
            );
            effect = allowed;
            unsafe { receiver.Drop(data, keys, pt, &mut effect).unwrap() };
            // 通知後に送信元でも削除されないよう、移動でも戻り値は NONE。
            assert_eq!(
                effect,
                if expect == Some(Intent::Copy) {
                    DROPEFFECT_COPY
                } else {
                    DROPEFFECT_NONE
                }
            );
            let mut receipt = received.borrow_mut().take();
            assert_eq!(receipt.is_some(), expect.is_some());
            if let Some(ref mut r) = receipt {
                let folder = dir.path().join("宛先");
                assert!(r.claim(&offered[..1], &folder, false).is_none());
                let ids = r.claim(&offered, &folder, false).unwrap();
                assert_eq!(
                    ids.as_ref().map(|v| v.len()),
                    (expect == Some(Intent::Move)).then_some(2)
                );
                assert!(r.claim(&offered, &folder, false).is_none());
            }
            effect = allowed;
            unsafe { receiver.Drop(data, keys, pt, &mut effect).unwrap() };
            assert_eq!(effect, DROPEFFECT_NONE);
            assert!(received.borrow().is_none());
        })?;
        for path in &paths {
            assert_eq!(std::fs::read(path)?, b"test");
        }
    }
    Ok(())
}

#[test]
fn changed_objects_and_cancelled_drags_do_not_submit() -> Result<()> {
    let _ole = peer::Apartment::enter()?;
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("A.txt");
    let b = dir.path().join("B.txt");
    std::fs::write(&a, b"a")?;
    std::fs::write(&b, b"b")?;
    let received = Rc::new(RefCell::new(0));
    let target = received.clone();
    let receiver: IDropTarget = Receiver {
        hwnd: HWND::default(),
        offer: Default::default(),
        helper: OnceCell::from(None),
        probe: Box::new(capture),
        dispatch: Box::new(move |input, _| {
            if matches!(input, Input::Submit(_)) {
                *target.borrow_mut() += 1;
            }
            true
        }),
    }
    .into();
    let first = super::super::Prepared::new(&[a])?.drag_data()?;
    let second = super::super::Prepared::new(&[b])?.drag_data()?;
    for cancel in [false, true] {
        let pt = POINTL::default();
        let mut effect = DROPEFFECT_COPY;
        unsafe {
            receiver.DragEnter(&first, MK_CONTROL, pt, &mut effect)?;
            assert_eq!(effect, DROPEFFECT_COPY);
            if cancel {
                receiver.DragLeave()?;
            }
            receiver.Drop(
                if cancel { &first } else { &second },
                MK_CONTROL,
                pt,
                &mut effect,
            )?;
        }
        assert_eq!(effect, DROPEFFECT_NONE);
        assert_eq!(*received.borrow(), 0);
    }
    Ok(())
}
