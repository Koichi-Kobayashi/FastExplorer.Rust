//! WPF の NativeBackgroundSharingMenu と同様、余白の Windows.Share が空のときだけ
//! フォルダー項目のサブメニューを使う。描画通知と実行先も元の COM オブジェクトへ戻す。
use super::*;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODT_MENU};

pub(super) const FIRST: u32 = 0x6000;
pub(super) const LAST: u32 = 0x7fff;

pub(super) struct Sharing {
    context: IContextMenu,
    ids: std::ops::Range<u32>,
    pub(super) handler: Handler,
    child: HMENU,
    _folder: Menu,
    _empty: Menu,
}

fn visible(menu: HMENU) -> bool {
    unsafe {
        (0..GetMenuItemCount(Some(menu))).any(|pos| {
            let mut info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE,
                ..Default::default()
            };
            if GetMenuItemInfoW(menu, pos as u32, true, &mut info).is_err()
                || info.fType.contains(MFT_SEPARATOR)
            {
                return false;
            }
            let mut label = [0u16; 64];
            let n = GetMenuStringW(menu, pos as u32, Some(&mut label), MF_BYPOSITION);
            info.fType.contains(MFT_OWNERDRAW)
                || (n > 0
                    && !String::from_utf16_lossy(&label[..n as usize])
                        .trim()
                        .is_empty())
        })
    }
}

fn find(menu: HMENU, context: &IContextMenu, ids: &std::ops::Range<u32>) -> Option<(u32, HMENU)> {
    unsafe {
        for pos in 0..GetMenuItemCount(Some(menu)) {
            // GetMenuItemID はサブメニューの場合 -1 を返すため、MIIM_ID で照会する。
            let mut info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_ID | MIIM_SUBMENU,
                ..Default::default()
            };
            if GetMenuItemInfoW(menu, pos as u32, true, &mut info).is_ok()
                && !info.hSubMenu.is_invalid()
                && ids.contains(&info.wID)
                && extensions::verb(context, info.wID - ids.start)
                    .is_some_and(|v| v.eq_ignore_ascii_case("Windows.Share"))
            {
                return Some((pos as u32, info.hSubMenu));
            }
        }
    }
    None
}

fn initialize(handler: &Handler, (pos, child): (u32, HMENU)) {
    handler.handle(
        WM_INITMENUPOPUP,
        WPARAM(child.0 as usize),
        LPARAM(pos as isize),
    );
}

fn replace(root: HMENU, position: u32, folder: HMENU, index: u32) -> Result<HMENU> {
    unsafe {
        let child = GetSubMenu(folder, index as i32);
        if child.is_invalid() || !visible(child) {
            return Err(E_INVALIDARG.into());
        }
        // RemoveMenu はハンドルを破棄しない。付け替えに成功した後は root の解放時に破棄される。
        RemoveMenu(folder, index, MF_BYPOSITION)?;
        let info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_SUBMENU,
            hSubMenu: child,
            ..Default::default()
        };
        if let Err(e) = SetMenuItemInfoW(root, position, true, &info) {
            drop(Menu(child));
            return Err(e);
        }
        Ok(child)
    }
}

fn contains(root: HMENU, menu: HMENU, depth: u8) -> bool {
    if root.is_invalid() || menu.is_invalid() || depth == 0 {
        return false;
    }
    root == menu
        || unsafe {
            (0..GetMenuItemCount(Some(root)))
                .any(|i| contains(GetSubMenu(root, i), menu, depth - 1))
        }
}

impl Sharing {
    pub(super) fn supplement(
        prepared: &Prepared,
        menu: HMENU,
        base: &IContextMenu,
        primary: &Handler,
        base_ids: &std::ops::Range<u32>,
    ) -> Option<Self> {
        let (position, empty) = find(menu, base, base_ids)?;
        if visible(empty) {
            return None;
        }
        initialize(primary, (position, empty));
        if visible(empty) {
            return None;
        }
        // 解析済みの PIDL を再利用して背景ではなくフォルダーそのものを問い合わせる。
        let context: IContextMenu =
            unsafe { prepared.items().ok()?.BindToHandler(None, &BHID_SFUIObject) }.ok()?;
        let handler = Handler::new(&context);
        let folder = Menu(unsafe { CreatePopupMenu() }.ok()?);
        let ids = command_ids(
            unsafe { context.QueryContextMenu(folder.0, 0, FIRST, LAST, CMF_NORMAL | CMF_EXPLORE) },
            FIRST,
            LAST,
        )
        .ok()?;
        let item = find(folder.0, &context, &ids)?;
        initialize(&handler, item);
        let child = replace(menu, position, folder.0, item.0).ok()?;
        Some(Self {
            context,
            ids,
            handler,
            child,
            _folder: folder,
            _empty: Menu(empty),
        })
    }

    pub(super) fn execute(&self, id: u32, parent: HWND) -> Result<()> {
        // 問い合わせ先はフォルダー全体だが、余白に載せたのは共有の枝だけ。
        if !self.ids.contains(&id) || !has_command(self.child, id) {
            return Err(E_INVALIDARG.into());
        }
        invoke(&self.context, (id - FIRST) as usize, parent)
    }

    // WM_DRAWITEM と WM_MEASUREITEM の LPARAM はコールバック中だけ有効な Windows の構造体。
    pub(super) unsafe fn owns_message(&self, msg: u32, w: WPARAM, l: LPARAM) -> bool {
        match msg {
            WM_INITMENUPOPUP => contains(self.child, HMENU(w.0 as _), 32),
            WM_MENUCHAR => contains(self.child, HMENU(l.0 as _), 32),
            WM_DRAWITEM if l.0 != 0 => {
                let item = unsafe { &*(l.0 as *const DRAWITEMSTRUCT) };
                item.CtlType == ODT_MENU && self.ids.contains(&item.itemID)
            }
            WM_MEASUREITEM if l.0 != 0 => {
                let item = unsafe { &*(l.0 as *const MEASUREITEMSTRUCT) };
                item.CtlType == ODT_MENU && self.ids.contains(&item.itemID)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_only_with_populated_submenu_and_keep_folder_command_ids() -> Result<()> {
        unsafe {
            let background = Menu(CreatePopupMenu()?);
            let folder = Menu(CreatePopupMenu()?);
            let empty = CreatePopupMenu()?;
            let shared = CreatePopupMenu()?;
            AppendMenuW(background.0, MF_POPUP, empty.0 as usize, w!("共有"))?;
            AppendMenuW(folder.0, MF_POPUP, shared.0 as usize, w!("共有"))?;
            AppendMenuW(shared, MF_SEPARATOR, 0, None)?;
            assert!(replace(background.0, 0, folder.0, 0).is_err());
            assert_eq!(GetSubMenu(background.0, 0), empty);
            AppendMenuW(shared, MF_STRING, (FIRST + 9) as usize, w!("テスト専用"))?;
            assert_eq!(replace(background.0, 0, folder.0, 0)?, shared);
            let _empty = Menu(empty);
            assert_eq!(GetMenuItemCount(Some(folder.0)), 0);
            assert!(contains(background.0, shared, 32));
            assert!(!contains(folder.0, shared, 32));
            assert_eq!(GetMenuItemID(GetSubMenu(background.0, 0), 1), FIRST + 9);
        }
        Ok(())
    }
}
