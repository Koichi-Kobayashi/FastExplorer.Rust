//! 別プロセスの Shell データから通常の Drop → 転送 → 履歴まで検査する。
//! マウスを動かさず、描画による着地点の確定だけをここから呼ぶ。
use super::*;
use crate::{app::Message, journal};
use sha2::{Digest, Sha256};
use std::fs;
use windows::Win32::System::{
    Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
    DataExchange::RegisterClipboardFormatW,
    Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    Ole::ReleaseStgMedium,
};
use windows::Win32::UI::Shell::CFSTR_PERFORMEDDROPEFFECT;

fn performed(data: &IDataObject) -> Option<DROPEFFECT> {
    let request = FORMATETC {
        cfFormat: unsafe { RegisterClipboardFormatW(CFSTR_PERFORMEDDROPEFFECT) } as u16,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    };
    // SetData を受けた相手側から実際に値を読み戻す。
    unsafe {
        let mut value = data.GetData(&request).ok()?;
        let effect = (|| {
            if value.tymed != TYMED_HGLOBAL.0 as u32 {
                return None;
            }
            let handle = value.u.hGlobal;
            if GlobalSize(handle) < 4 {
                return None;
            }
            let p = GlobalLock(handle).cast::<u32>();
            if p.is_null() {
                return None;
            }
            let effect = DROPEFFECT(p.read_unaligned());
            let _ = GlobalUnlock(handle);
            Some(effect)
        })();
        ReleaseStgMedium(&mut value);
        effect
    }
}

fn receive(
    paths: &[PathBuf],
    folder: &Path,
    keys: MODIFIERKEYS_FLAGS,
    action: Effect,
) -> Result<Transfer> {
    let mut queued = None;
    peer::with_sender(paths, |data| {
        let state = Rc::new(RefCell::new(State::default()));
        let receiver: IDropTarget = Receiver {
            state: state.clone(),
            ctx: Context::default(),
        }
        .into();
        let allowed = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
        let point = POINTL::default();
        let mut effect = allowed;
        unsafe { receiver.DragEnter(data, keys, point, &mut effect).unwrap() };
        let mut hover = Hover {
            pos: Pos2::ZERO,
            drag: state.borrow().current.clone().expect("CF_HDROP"),
            released: false,
        };
        assert_eq!(hover.confirm(folder, false), Some(action));
        wait_origins(&hover.drag);
        effect = allowed;
        unsafe { receiver.DragOver(keys, point, &mut effect).unwrap() };
        assert_eq!(effect, native(action));
        effect = allowed;
        unsafe { receiver.Drop(data, keys, point, &mut effect).unwrap() };
        if action == Effect::Move {
            assert_eq!(effect, DROPEFFECT_NONE);
            assert_eq!(performed(data), Some(DROPEFFECT_NONE));
        } else {
            assert_eq!(effect, DROPEFFECT_COPY);
            assert_ne!(performed(data), Some(DROPEFFECT_MOVE));
        }
        hover.drag = state.borrow_mut().dropped.take().unwrap();
        hover.released = true;
        assert_eq!(hover.confirm(folder, false), Some(action));
        queued = hover.transfer(folder.to_owned(), false, action);
        assert!(state.borrow().current.is_none());
    })?;
    Ok(queued.unwrap())
}

// 相対名、空フォルダー、バイト数、SHA-256 を含む木全体。順序は列挙順によらない。
type Tree = std::collections::BTreeMap<PathBuf, (u64, Vec<u8>)>;

fn tree(dir: &Path) -> std::io::Result<Tree> {
    let mut result = std::collections::BTreeMap::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(folder) = pending.pop() {
        for item in fs::read_dir(folder)? {
            let item = item?;
            let path = item.path();
            let key = path.strip_prefix(dir).unwrap().to_owned();
            let value = if item.file_type()?.is_dir() {
                pending.push(path);
                (0, Vec::new())
            } else {
                (
                    item.metadata()?.len(),
                    Sha256::digest(fs::read(path)?).to_vec(),
                )
            };
            assert!(result.insert(key, value).is_none());
        }
    }
    Ok(result)
}

#[test]
fn remote_shell_copy_and_move_keep_tree_contents_and_history() -> Result<()> {
    let _ole = sender_tests::Apartment::enter()?;
    for (keys, action) in [(MK_CONTROL, Effect::Copy), (MK_SHIFT, Effect::Move)] {
        let temp = tempfile::tempdir()?;
        let src = temp.path().join("転送元");
        let dst = temp.path().join("転送先");
        fs::create_dir_all(src.join("資料/内側/空"))?;
        fs::create_dir(&dst)?;
        fs::create_dir(src.join("空フォルダー"))?;
        for n in 0..64 {
            fs::write(
                src.join(format!("資料/内側/{n}.txt")),
                format!("照合用 {n}"),
            )?;
        }
        let first = src.join("日本語😀.txt");
        fs::write(&first, b"original")?;
        let original = tree(&src)?;
        let id = journal::Version::read(&first)?;
        let paths = [first.clone(), src.join("資料"), src.join("空フォルダー")];
        let transfer = receive(&paths, &dst, keys, action)?;
        // 相手側が終了してからワーカーを動かす。通知だけで削除されていない。
        assert_eq!(tree(&src)?, original);
        assert!(tree(&dst)?.is_empty());
        let Message::DropDone(done) = transfer.run(true) else {
            panic!("転送未完了")
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(tree(&dst)?, original);
        assert_eq!(done.history.len(), paths.len());
        if action == Effect::Move {
            assert!(tree(&src)?.is_empty());
            assert_eq!(
                journal::Version::read(&dst.join(first.file_name().unwrap()))?,
                id
            );
        } else {
            assert_eq!(tree(&src)?, original);
            assert_eq!(journal::Version::read(&first)?, id);
        }
        let undo = journal::replay(&done.history, false);
        assert_eq!(undo.done.len(), paths.len(), "{}", undo.note());
        assert!(tree(&dst)?.is_empty());
        assert_eq!(tree(&src)?, original);
        let redo = journal::replay(&undo.done, true);
        assert_eq!(redo.done.len(), paths.len(), "{}", redo.note());
        assert_eq!(tree(&dst)?, original);
        if action == Effect::Move {
            assert!(tree(&src)?.is_empty());
        } else {
            assert_eq!(tree(&src)?, original);
        }
    }
    Ok(())
}

#[test]
fn replacing_a_name_after_ole_returns_never_moves_the_new_file() -> Result<()> {
    let _ole = sender_tests::Apartment::enter()?;
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("資料.txt");
    let saved = temp.path().join("元のファイル");
    let target = temp.path().join("移動先");
    fs::create_dir(&target)?;
    fs::write(&file, b"before")?;
    let transfer = receive(std::slice::from_ref(&file), &target, MK_SHIFT, Effect::Move)?;
    fs::rename(&file, &saved)?;
    fs::write(&file, b"second")?;
    let new_id = journal::Version::read(&file)?;
    let Message::DropDone(done) = transfer.run(true) else {
        panic!("差し替え")
    };
    assert!(done.result.is_err());
    assert!(done.history.is_empty() && done.created.is_empty());
    assert_eq!(journal::Version::read(&file)?, new_id);
    assert_eq!(fs::read(&file)?, b"second");
    assert_eq!(fs::read(&saved)?, b"before");
    assert!(tree(&target)?.is_empty());
    Ok(())
}

#[test]
fn cancel_before_dispatch_keeps_both_ends_unchanged() -> Result<()> {
    let _ole = sender_tests::Apartment::enter()?;
    let temp = tempfile::tempdir()?;
    let src = temp.path().join("原本");
    let target = temp.path().join("受取");
    fs::write(&src, b"same")?;
    fs::create_dir(&target)?;
    let before = tree(temp.path())?;
    let transfer = receive(&[src], &target, MK_SHIFT, Effect::Move)?;
    let progress = Arc::new(fast_explorer::shell::TransferProgress::default());
    progress.cancel();
    let Message::DropDone(done) = transfer.run_tracked(true, progress) else {
        panic!("取消")
    };
    assert!(done.result.is_err() && done.history.is_empty());
    assert_eq!(tree(temp.path())?, before);
    Ok(())
}
