//! 非表示のウィンドウに実際のポップアップ通知を送り、拡張を実行せずに描画の切替を調べる。
use super::*;
use windows::core::Result;

// egui / GPUI の親メニュー実装へ依存せず、合成した項目だけで検証する。
struct Popup(HMENU);
impl Drop for Popup {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

fn item(menu: HMENU, pos: u32) -> MENUITEMINFOW {
    let mut info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_ID | MIIM_FTYPE | MIIM_DATA | MIIM_STATE | MIIM_BITMAP,
        ..Default::default()
    };
    unsafe { GetMenuItemInfoW(menu, pos, true, &mut info) }.unwrap();
    info
}

fn background(menu: HMENU) -> HBRUSH {
    let mut info = MENUINFO {
        cbSize: size_of::<MENUINFO>() as u32,
        fMask: MIM_BACKGROUND,
        ..Default::default()
    };
    unsafe { GetMenuInfo(menu, &mut info) }.unwrap();
    info.hbrBack
}

// メニューが表示されていなくても実際の描画通知を経由させ、文字のない余白を比較する。
fn painted_color(owner: HWND, menu: HMENU, selected: bool) -> COLORREF {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let target = CreateBitmap(320, 40, 1, 32, None);
        let old = SelectObject(dc, target.into());
        let entry = item(menu, 0);
        let draw = DRAWITEMSTRUCT {
            CtlType: ODT_MENU,
            hwndItem: HWND(menu.0),
            itemID: entry.wID,
            itemData: entry.dwItemData,
            itemState: if selected {
                ODS_SELECTED
            } else {
                Default::default()
            },
            hDC: dc,
            rcItem: RECT {
                left: 0,
                top: 0,
                right: 320,
                bottom: 40,
            },
            ..Default::default()
        };
        let result = SendMessageW(
            owner,
            WM_DRAWITEM,
            None,
            Some(LPARAM(std::ptr::from_ref(&draw) as isize)),
        );
        let color = GetPixel(dc, 16, 20);
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(target.into());
        assert_eq!(result, LRESULT(1));
        color
    }
}

// IContextMenu2/3と同様、下位のメニューが開かれた瞬間にだけ項目を用意する。
unsafe extern "system" fn delayed(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    child: usize,
) -> LRESULT {
    unsafe {
        if msg == WM_INITMENUPOPUP && w.0 == child {
            let menu = HMENU(child as _);
            if GetMenuItemCount(Some(menu)) == 0 {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING | MF_CHECKED,
                    0x4010,
                    w!("&Open && View\tCtrl+K"),
                );
            }
            return LRESULT(7);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

#[test]
fn standalone_shell_root_restores_data_and_background_before_use() -> Result<()> {
    unsafe {
        let owner = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            None,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?;
        let root = Popup(CreatePopupMenu()?);
        AppendMenuW(root.0, MF_STRING, 0x4001, w!("テスト"))?;
        AppendMenuW(root.0, MF_OWNERDRAW, 0x4002, None)?;
        let before = background(root.0);
        let text = item(root.0, 0);
        let custom = item(root.0, 1);
        for (scale, fill) in [
            (1.0, Color32::from_rgb(245, 247, 255)),
            (1.5, Color32::from_rgb(32, 36, 44)),
        ] {
            update(scale, [fill; 6]);
            let skin = Skin::apply(owner, root.0, Some(root.0), None).unwrap();
            assert_eq!(item(root.0, 0).dwItemData, text.dwItemData);
            SendMessageW(
                owner,
                WM_INITMENUPOPUP,
                Some(WPARAM(root.0.0 as usize)),
                None,
            );
            assert!(item(root.0, 0).fType.contains(MFT_OWNERDRAW));
            assert_eq!(item(root.0, 1).dwItemData, custom.dwItemData);
            assert_eq!(painted_color(owner, root.0, false), rgb(fill));
            drop(skin);
            assert_eq!(item(root.0, 0).dwItemData, text.dwItemData);
            assert_eq!(item(root.0, 0).fType, text.fType);
            assert_eq!(item(root.0, 0).wID, text.wID);
            assert_eq!(background(root.0), before);
        }
        THEME.set(None);
        DestroyWindow(owner)?;
    }
    Ok(())
}

#[test]
fn shell_popups_follow_theme_only_while_open() -> Result<()> {
    unsafe {
        let owner = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            None,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?;
        let root = Popup(CreatePopupMenu()?);
        let shell = CreatePopupMenu()?;
        let child = CreatePopupMenu()?;
        AppendMenuW(root.0, MF_POPUP, shell.0 as usize, w!("Shell extensions"))?;
        AppendMenuW(shell, MF_POPUP, child.0 as usize, w!("拡張(&E)"))?;
        AppendMenuW(shell, MF_GRAYED, 0x4001, w!("準備中"))?;
        let bitmap = CreateBitmap(20, 18, 1, 32, None);
        let original = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_DATA | MIIM_BITMAP,
            dwItemData: 0x1234,
            hbmpItem: bitmap,
            ..Default::default()
        };
        SetMenuItemInfoW(shell, 1, true, &original)?;
        AppendMenuW(shell, MF_OWNERDRAW, 0x4002, None)?;
        SetMenuItemInfoW(
            shell,
            2,
            true,
            &MENUITEMINFOW {
                fMask: MIIM_DATA,
                dwItemData: 0x5678,
                ..original
            },
        )?;
        AppendMenuW(shell, MF_STRING, 0x4003, w!("コールバック"))?;
        SetMenuItemInfoW(
            shell,
            3,
            true,
            &MENUITEMINFOW {
                hbmpItem: HBMMENU_CALLBACK,
                ..original
            },
        )?;
        let original_brush = background(shell);
        let disabled = item(shell, 1).fState;
        // AppendMenuW(MF_GRAYED) では無効状態の2ビットのうち片方だけ立つ場合もある。
        assert_ne!(disabled.0 & MFS_DISABLED.0, 0);
        SetWindowSubclass(owner, Some(delayed), 1, child.0 as usize).ok()?;
        let popup =
            |menu: HMENU, msg| SendMessageW(owner, msg, Some(WPARAM(menu.0 as usize)), None);
        let fill = Color32::from_rgb(251, 236, 242);
        let hover = Color32::from_rgb(255, 207, 223);
        update(
            1.25,
            [
                fill,
                hover,
                Color32::from_rgb(128, 128, 128),
                Color32::from_rgb(0, 0, 0),
                Color32::from_rgb(128, 128, 128),
                Color32::from_rgb(255, 0, 0),
            ],
        );
        let skin = Skin::apply(owner, root.0, Some(shell), None).unwrap();
        let renderer = &skin.renderer;
        assert_eq!(item(shell, 1).dwItemData, 0x1234);
        let permanent = renderer.rows.borrow().len();
        for _ in 0..2 {
            popup(shell, WM_INITMENUPOPUP);
            assert_eq!(background(shell), renderer.brush);
            let row = item(shell, 1);
            assert!(row.fType.contains(MFT_OWNERDRAW));
            assert_eq!(row.fState, disabled);
            assert_eq!(row.wID, 0x4001);
            assert_eq!(
                renderer.rows.borrow()[&row.dwItemData].source,
                Some((20, 18, true))
            );
            assert_eq!(item(shell, 2).dwItemData, 0x5678);
            assert_eq!(item(shell, 3).hbmpItem, HBMMENU_CALLBACK);
            assert!(!item(shell, 3).fType.contains(MFT_OWNERDRAW));
            assert_eq!(popup(child, WM_INITMENUPOPUP), LRESULT(7));
            let nested = item(child, 0);
            assert!(nested.fState.contains(MFS_CHECKED));
            assert_eq!(nested.wID, 0x4010);
            {
                let rows = renderer.rows.borrow();
                let row = &rows[&nested.dwItemData];
                assert_eq!(String::from_utf16_lossy(&row.name), "Open & View");
                assert_eq!(String::from_utf16_lossy(&row.key), "Ctrl+K");
            }
            let mut measure = MEASUREITEMSTRUCT {
                CtlType: ODT_MENU,
                itemData: nested.dwItemData,
                ..Default::default()
            };
            SendMessageW(
                owner,
                WM_MEASUREITEM,
                None,
                Some(LPARAM(std::ptr::from_mut(&mut measure) as isize)),
            );
            assert_eq!(measure.itemHeight, 40);
            assert_eq!(painted_color(owner, child, false), rgb(fill));
            assert_eq!(painted_color(owner, child, true), rgb(hover));
            popup(child, WM_UNINITMENUPOPUP);
            assert!(!item(child, 0).fType.contains(MFT_OWNERDRAW));
            assert!(item(shell, 1).fType.contains(MFT_OWNERDRAW));
            popup(shell, WM_UNINITMENUPOPUP);
            assert_eq!(item(shell, 1).dwItemData, 0x1234);
            assert_eq!(item(shell, 1).hbmpItem, bitmap);
            assert_eq!(background(shell), original_brush);
            assert_eq!(renderer.rows.borrow().len(), permanent);
        }
        popup(shell, WM_INITMENUPOPUP);
        InsertMenuW(
            shell,
            0,
            MF_BYPOSITION | MF_STRING,
            0x4004,
            w!("後から追加"),
        )?;
        drop(skin);
        assert_eq!(item(shell, 0).wID, 0x4004);
        assert_eq!(item(shell, 2).dwItemData, 0x1234);
        assert_eq!(item(shell, 2).hbmpItem, bitmap);
        drop(root);
        let _ = DeleteObject(bitmap.into());
        THEME.set(None);
        DestroyWindow(owner)?;
    }
    Ok(())
}
