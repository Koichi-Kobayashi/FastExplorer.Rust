//! 同じプロセス内の模擬送信元と Shell の一時ファイル。クリップボードや外部ウィンドウは使わない。
use super::*;
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_NOTIMPL, GlobalFree},
        System::{
            Com::{
                FORMATETC, IAdviseSink, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, STGMEDIUM,
                STGMEDIUM_0, TYMED_HGLOBAL,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_HDROP,
        },
    },
    core::{BOOL, HRESULT},
};

#[implement(IDataObject)]
struct ReadOnlySender {
    changed: Rc<Cell<bool>>,
    refused: Rc<Cell<bool>>,
    effect_query: HRESULT,
    set_error: HRESULT,
}

impl IDataObject_Impl for ReadOnlySender_Impl {
    fn GetData(&self, format: *const FORMATETC) -> Result<STGMEDIUM> {
        if unsafe { format.as_ref() }.is_none_or(|f| f.cfFormat != CF_HDROP.0) {
            return Err(E_NOTIMPL.into());
        }
        // 先頭は別ドライブへのコピー、2件目は同じドライブ内の移動。
        let paths = if self.changed.get() {
            "D:\\元\\資料.txt\0C:\\元\\別の項目.txt\0\0"
        } else {
            "D:\\元\\資料.txt\0C:\\元\\写真.jpg\0\0"
        };
        let bytes: Vec<_> = [20u32, 0, 0, 0, 1]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .chain(paths.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        // 成功時は受信側の ReleaseStgMedium がブロックを解放する。
        unsafe {
            let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
            let ptr = GlobalLock(block).cast::<u8>();
            if ptr.is_null() {
                let _ = GlobalFree(Some(block));
                return Err(E_FAIL.into());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            let _ = GlobalUnlock(block);
            Ok(STGMEDIUM {
                tymed: TYMED_HGLOBAL.0 as u32,
                u: STGMEDIUM_0 { hGlobal: block },
                ..Default::default()
            })
        }
    }

    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> {
        self.refused.set(true);
        Err(self.set_error.into())
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, _: *const FORMATETC) -> HRESULT {
        self.effect_query
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
        E_NOTIMPL
    }
    fn EnumFormatEtc(&self, _: u32) -> Result<IEnumFORMATETC> {
        Err(E_NOTIMPL.into())
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<'_, IAdviseSink>) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }
    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(E_NOTIMPL.into())
    }
}

pub(super) struct Apartment;

impl Apartment {
    pub(super) fn enter() -> Result<Self> {
        unsafe { OleInitialize(None)? };
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

#[test]
fn external_drop_rejects_an_unreadable_advertised_effect() -> Result<()> {
    let _ole = Apartment::enter()?;
    for effect_query in [E_NOTIMPL, HRESULT(1), HRESULT(0)] {
        let source: IDataObject = ReadOnlySender {
            changed: Rc::new(Cell::new(false)),
            refused: Rc::new(Cell::new(false)),
            effect_query,
            set_error: E_FAIL,
        }
        .into();
        assert_eq!(
            drop_data::preferred(&source),
            (effect_query != HRESULT(0)).then_some(DROPEFFECT_NONE)
        );
    }
    Ok(())
}

#[test]
fn external_drop_rejects_changed_second_item_or_refused_move_but_allows_explicit_copy() -> Result<()>
{
    let _ole = Apartment::enter()?;
    let plain = MODIFIERKEYS_FLAGS(0);
    for (change, keys, refused, accepted, set_error) in [
        (true, plain, false, false, E_FAIL),
        (false, plain, true, false, E_FAIL),
        (false, MK_SHIFT, true, false, E_NOTIMPL),
        (false, MK_CONTROL, false, true, E_NOTIMPL),
    ] {
        let changed = Rc::new(Cell::new(false));
        let denied = Rc::new(Cell::new(false));
        let source: IDataObject = ReadOnlySender {
            changed: changed.clone(),
            refused: denied.clone(),
            effect_query: E_NOTIMPL,
            set_error,
        }
        .into();
        let state = Rc::new(RefCell::new(State::default()));
        let receiver: IDropTarget = Receiver {
            state: state.clone(),
            ctx: Context::default(),
        }
        .into();
        let point = POINTL::default();
        let allowed = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        let mut effect = allowed;
        unsafe { receiver.DragEnter(&source, keys, point, &mut effect)? };
        let hover = Hover {
            pos: Pos2::ZERO,
            drag: state.borrow().current.clone().unwrap(),
            released: false,
        };
        assert_eq!(
            hover.confirm(Path::new(r"C:\先"), false),
            Some(Effect::Copy)
        );
        wait_origins(&hover.drag);
        changed.set(change);
        effect = allowed;
        unsafe { receiver.Drop(&source, keys, point, &mut effect)? };
        assert_eq!(
            effect,
            if accepted {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            }
        );
        assert_eq!(denied.get(), refused);
        let notice = state.borrow_mut().refusal.take();
        assert_eq!(notice.is_some(), refused);
        if let Some((_, message)) = notice {
            assert!(message.contains("Ctrl"));
            assert!(message.contains(&format!("0x{:08X}", set_error.0)));
        }
        assert_eq!(state.borrow().dropped.is_some(), accepted);
        assert!(state.borrow().current.is_none());
    }
    Ok(())
}

#[test]
fn shell_sender_roundtrips_unicode_paths_without_deleting_sources_on_rejection_or_move()
-> Result<()> {
    use fast_explorer::shell::menu::Prepared;
    use std::fs;

    let _ole = Apartment::enter()?;
    let root = tempfile::tempdir()?;
    let folder = root.path().join("受け取り先");
    fs::create_dir(&folder)?;
    let paths = [
        root.path().join("元 😀.txt"),
        root.path().join("日本語の資料📄.txt"),
    ];
    fs::write(&paths[0], b"first")?;
    fs::write(&paths[1], b"second")?;
    let prepared = Prepared::new(&paths)?;
    for expected in [None, Some(Effect::Copy), Some(Effect::Move)] {
        let source = prepared.drag_data()?;
        let state = Rc::new(RefCell::new(State::default()));
        let receiver: IDropTarget = Receiver {
            state: state.clone(),
            ctx: Context::default(),
        }
        .into();
        let keys = if expected == Some(Effect::Copy) {
            MK_CONTROL
        } else {
            MK_SHIFT
        };
        let point = POINTL::default();
        let allowed = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        let mut effect = allowed;
        unsafe { receiver.DragEnter(&source, keys, point, &mut effect)? };
        let hover = Hover {
            pos: Pos2::ZERO,
            drag: state.borrow().current.clone().unwrap(),
            released: false,
        };
        // 元のフォルダーへの移動は拒否する。Shell が一時パスの短い表記を展開する場合もある。
        let target = if expected.is_none() {
            hover.drag.first.parent().unwrap()
        } else {
            &folder
        };
        assert_eq!(hover.confirm(target, false), expected);
        if expected.is_some() {
            wait_origins(&hover.drag);
        }
        effect = allowed;
        unsafe { receiver.DragOver(keys, point, &mut effect)? };
        assert_eq!(effect, expected.map_or(DROPEFFECT_NONE, native));
        effect = allowed;
        unsafe { receiver.Drop(&source, keys, point, &mut effect)? };
        drop(source);
        // 移動の実行は受信側のワーカーに委ねる。送信側には削除を依頼しない。
        assert_eq!(
            effect,
            if expected == Some(Effect::Copy) {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            }
        );
        let queued = state.borrow_mut().dropped.take();
        assert_eq!(queued.is_some(), expected.is_some());
        let received = queued.unwrap_or(hover.drag);
        let files: Vec<_> = received.files.paths().collect();
        assert_eq!(files.len(), paths.len());
        for (file, expected_path) in files.iter().zip(&paths) {
            assert_eq!(fs::canonicalize(file)?, fs::canonicalize(expected_path)?);
        }
        assert_eq!(fs::read(&paths[0])?, b"first");
        assert_eq!(fs::read(&paths[1])?, b"second");
        assert_eq!(fs::read_dir(&folder)?.count(), 0);
    }
    Ok(())
}

#[test]
#[ignore = "別の固定ドライブにテスト専用の一時ディレクトリを作成する"]
fn mixed_volume_shell_drop_does_not_ask_the_sender_to_delete_either_file() -> Result<()> {
    use fast_explorer::shell::menu::Prepared;
    use std::fs;

    let _ole = Apartment::enter()?;
    let (local, remote) = crate::transfer::source_tests::test_volumes()?;
    let folder = local.path().join("受け取り先");
    fs::create_dir(&folder)?;
    let first = remote.path().join("別ドライブ📄.txt");
    let second = local.path().join("同じドライブ.txt");
    fs::write(&first, b"copy")?;
    fs::write(&second, b"move")?;
    let paths = [first, second];
    for keys in [MK_CONTROL, MK_SHIFT] {
        let source = Prepared::new(&paths)?.drag_data()?;
        let state = Rc::new(RefCell::new(State::default()));
        let receiver: IDropTarget = Receiver {
            state: state.clone(),
            ctx: Context::default(),
        }
        .into();
        let point = POINTL::default();
        let allowed = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        let mut effect = allowed;
        unsafe { receiver.DragEnter(&source, keys, point, &mut effect)? };
        let mut hover = Hover {
            pos: Pos2::ZERO,
            drag: state.borrow().current.clone().expect("ShellのCF_HDROP"),
            released: false,
        };
        // 先頭の表示はコピーでも、後続の同一ドライブだけが移動になる。
        assert_eq!(hover.confirm(&folder, false), Some(Effect::Copy));
        wait_origins(&hover.drag);
        effect = allowed;
        unsafe { receiver.Drop(&source, keys, point, &mut effect)? };
        let mixed = keys == MK_SHIFT;
        assert_eq!(
            effect,
            if mixed {
                DROPEFFECT_NONE
            } else {
                DROPEFFECT_COPY
            }
        );
        drop(source);
        hover.drag = state.borrow_mut().dropped.take().expect("ドロップ受理");
        hover.released = true;
        assert_eq!(hover.confirm(&folder, false), Some(Effect::Copy));
        assert_eq!(hover.drag.files.paths().collect::<Vec<_>>(), paths);
        assert_eq!(fs::read(&paths[0])?, b"copy");
        assert_eq!(fs::read(&paths[1])?, b"move");
        let transfer = hover.transfer(folder.clone(), false, Effect::Copy).unwrap();
        let crate::app::Message::DropDone(done) = transfer.run(true) else {
            panic!("転送結果がありません");
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(done.mixed, mixed);
        assert_eq!(
            done.history.len(),
            2,
            "mixed={mixed} 記録済コピー={} 対象外={:?} 記録済={:?}",
            done.recorded_copies,
            done.unrecorded_paths,
            done.history.iter().map(|step| &step.to).collect::<Vec<_>>()
        );
        assert_eq!(done.tag_paths.len(), usize::from(mixed));
        assert_eq!(fs::read(&paths[0])?, b"copy");
        assert_eq!(paths[1].try_exists()?, !mixed);
        for (path, bytes) in paths.iter().zip([b"copy", b"move"]) {
            assert_eq!(fs::read(folder.join(path.file_name().unwrap()))?, bytes);
        }
        let undo = crate::journal::replay(&done.history, false);
        assert_eq!(undo.done.len(), 2, "{}", undo.note());
        assert_eq!(fs::read_dir(&folder)?.count(), 0);
        assert_eq!(fs::read(&paths[1])?, b"move");
        if mixed {
            let redo = crate::journal::replay(&undo.done, true);
            assert_eq!(redo.done.len(), 2, "{}", redo.note());
            assert_eq!(fs::read(&paths[0])?, b"copy");
            assert!(!paths[1].try_exists()?);
            assert_eq!(fs::read_dir(&folder)?.count(), 2);
        }
    }
    Ok(())
}

#[test]
fn tagged_drop_uses_final_ctrl_state_after_the_last_preview() -> Result<()> {
    use crate::{
        app::Message,
        file_drop::TabProbe,
        journal::{ParentCache, TransferSource},
    };
    use fast_explorer::shell::menu::Prepared;
    use std::fs;

    let _ole = Apartment::enter()?;
    let allowed = DROPEFFECT_COPY | DROPEFFECT_MOVE;
    for (before, after, final_allowed, expected) in [
        (MK_SHIFT, MK_CONTROL, allowed, Some(Effect::Copy)),
        (MK_CONTROL, MK_SHIFT, allowed, Some(Effect::Move)),
        // 送信元が移動限定に変わると検査対象が変わり得る。再確認がなければ拒否する。
        (MK_CONTROL, MK_SHIFT, DROPEFFECT_MOVE, None),
    ] {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("タグの宛先");
        let source = root.path().join("変更📄.txt");
        fs::create_dir(&folder)?;
        fs::write(&source, b"original")?;
        let destination = folder.join(source.file_name().unwrap());
        let tagged = TransferSource::capture(&folder, &mut ParentCache::default()).unwrap();
        let data = Prepared::new(std::slice::from_ref(&source))?.drag_data()?;
        let state = Rc::new(RefCell::new(State::default()));
        let ctx = Context::default();
        let receiver: IDropTarget = Receiver {
            state: state.clone(),
            ctx: ctx.clone(),
        }
        .into();
        let point = POINTL::default();
        let mut effect = allowed;
        unsafe { receiver.DragEnter(&data, before, point, &mut effect)? };
        let hover = Hover {
            pos: Pos2::ZERO,
            drag: state.borrow().current.clone().unwrap(),
            released: false,
        };
        let initial = hover.confirm(&folder, false).unwrap();
        wait_origins(&hover.drag);
        let preview = hover.transfer(folder.clone(), false, initial).unwrap();
        let probe = TabProbe::start_checked(&preview, &ctx, Some(tagged));
        hover.set_probe(probe.clone());
        effect = allowed;
        unsafe { receiver.DragOver(before, point, &mut effect)? };
        assert_eq!(effect, native(initial));

        // 次の描画や DragOver を待たずに操作を変更して解放する。
        effect = final_allowed;
        unsafe { receiver.Drop(&data, after, point, &mut effect)? };
        drop(data);
        assert_eq!(
            effect,
            if expected == Some(Effect::Copy) {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            }
        );
        let queued = state.borrow_mut().dropped.take();
        assert_eq!(fs::read(&source)?, b"original");
        let Some(expected) = expected else {
            assert!(queued.is_none() && !destination.try_exists()?);
            continue;
        };
        let released = Hover {
            pos: Pos2::ZERO,
            drag: queued.unwrap(),
            released: true,
        };
        let action = released.confirm(&folder, false).unwrap();
        assert_eq!(action, expected);
        assert_ne!(action, initial);
        let mut transfer = released.transfer(folder, false, action).unwrap();
        assert!(probe.matches(&transfer));
        transfer.tab_probe = Some(probe);
        let Message::DropDone(done) = transfer.run(false) else {
            panic!("競合のない専用フォルダー")
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(fs::read(destination)?, b"original");
        assert_eq!(source.try_exists()?, expected == Effect::Copy);
    }
    Ok(())
}
