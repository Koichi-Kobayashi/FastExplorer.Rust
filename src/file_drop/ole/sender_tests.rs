//! 同じプロセス内の読み取り専用の送信元。実ファイル、クリップボード、外部ウィンドウは使わない。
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
        Err(E_FAIL.into())
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryGetData(&self, _: *const FORMATETC) -> HRESULT {
        E_NOTIMPL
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

#[test]
fn external_drop_rejects_changed_second_item_or_refused_move_but_allows_explicit_copy() -> Result<()>
{
    unsafe { OleInitialize(None)? };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { OleUninitialize() }
        }
    }
    let _ole = Apartment;
    let plain = MODIFIERKEYS_FLAGS(0);
    for (change, keys, refused, accepted) in [
        (true, plain, false, false),
        (false, plain, true, false),
        (false, MK_CONTROL, false, true),
    ] {
        let changed = Rc::new(Cell::new(false));
        let denied = Rc::new(Cell::new(false));
        let source: IDataObject = ReadOnlySender {
            changed: changed.clone(),
            refused: denied.clone(),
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
        assert_eq!(state.borrow().dropped.is_some(), accepted);
        assert!(state.borrow().current.is_none());
    }
    Ok(())
}
