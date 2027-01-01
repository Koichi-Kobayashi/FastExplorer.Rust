//! アプリの右クリックメニューをテーマ色で描画する。
//! Windowsにキー操作と位置調整を任せ、Shellの通常項目は開いている間だけ描画を借りる。
use eframe::egui::Color32;
#[cfg(test)]
mod tests;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM},
        Graphics::Gdi::*,
        UI::{
            Controls::{
                DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_CHECKED, ODS_DISABLED, ODS_GRAYED,
                ODS_SELECTED, ODT_MENU,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};

const HOOK: usize = 0x46454D4E;
// Shell拡張から届く描画通知と区別する。Windowsへ渡すのはポインターではなく通し番号。
const FIRST: usize = 0x4645000000000000;

#[derive(Clone, Copy)]
struct Colors {
    fill: COLORREF,
    selected: COLORREF,
    stroke: COLORREF,
    text: COLORREF,
    hint: COLORREF,
    accent: COLORREF,
    scale: f32,
}

thread_local! {
    static THEME:Cell<Option<Colors>>=const{Cell::new(None)};
}

fn rgb(c: Color32) -> COLORREF {
    COLORREF(u32::from_le_bytes([c.r(), c.g(), c.b(), 0]))
}

pub fn update(scale: f32, colors: [Color32; 6]) {
    let [fill, selected, stroke, text, hint, accent] = colors.map(rgb);
    THEME.set(Some(Colors {
        fill,
        selected,
        stroke,
        text,
        hint,
        accent,
        scale,
    }));
}

pub(crate) fn ink() -> Option<COLORREF> {
    THEME.get().map(|t| t.text)
}

pub(crate) fn hint() -> Option<COLORREF> {
    THEME.get().map(|t| t.hint)
}

struct Item {
    menu: HMENU,
    original_data: usize,
    name: Vec<u16>,
    key: Vec<u16>,
    bitmap: HBITMAP,
    source: Option<(i32, i32, bool)>,
    separator: bool,
    width: u32,
}

struct Renderer {
    colors: Colors,
    brush: HBRUSH,
    hover: HBRUSH,
    line: HBRUSH,
    font: HFONT,
    icons: HFONT,
    rows: RefCell<HashMap<usize, Item>>,
    next: Cell<usize>,
    apps: Option<Vec<HMENU>>,
    shell: Option<HMENU>,
    // 開いている拡張メニューと元の背景ブラシ。外部が所有するブラシは解放しない。
    opened: RefCell<Vec<(HMENU, HBRUSH)>>,
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            for object in [
                self.brush.into(),
                self.hover.into(),
                self.line.into(),
                self.font.into(),
                self.icons.into(),
            ] {
                let _ = DeleteObject(object);
            }
        }
    }
}

pub struct Skin {
    hwnd: HWND,
    // Box内のアドレスはSkinを移動しても変わらない。サブクラスを解除した後に解放する。
    renderer: Box<Renderer>,
}
impl Drop for Skin {
    fn drop(&mut self) {
        // 終了通知が来ない経路でも、InvokeCommandの前に拡張側のデータへ戻す。
        let opened = self.renderer.opened.take();
        for (menu, brush) in opened.into_iter().rev() {
            self.renderer.restore(menu, brush);
        }
        unsafe {
            let _ = RemoveWindowSubclass(self.hwnd, Some(notify), HOOK);
        }
    }
}

fn px(scale: f32, n: i32) -> i32 {
    (scale * n as f32).round() as i32
}
impl Skin {
    pub fn apply(
        hwnd: HWND,
        root: HMENU,
        shell: Option<HMENU>,
        apps: Option<Vec<HMENU>>,
    ) -> Option<Self> {
        let colors = THEME.get()?;
        let font = |name: PCWSTR, height| unsafe {
            CreateFontW(
                -px(colors.scale, height),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                Default::default(),
                Default::default(),
                CLEARTYPE_QUALITY,
                0,
                name,
            )
        };
        let renderer = Box::new(Renderer {
            colors,
            apps,
            shell,
            opened: RefCell::new(Vec::new()),
            font: font(w!("Yu Gothic UI"), 14),
            icons: font(w!("Segoe Fluent Icons"), 14),
            brush: unsafe { CreateSolidBrush(colors.fill) },
            hover: unsafe { CreateSolidBrush(colors.selected) },
            line: unsafe { CreateSolidBrush(colors.stroke) },
            rows: RefCell::new(HashMap::new()),
            next: Cell::new(FIRST),
        });
        if renderer.font.is_invalid()
            || renderer.icons.is_invalid()
            || renderer.brush.is_invalid()
            || renderer.hover.is_invalid()
            || renderer.line.is_invalid()
        {
            return None;
        }
        let data = std::ptr::from_ref(renderer.as_ref()) as usize;
        if !unsafe { SetWindowSubclass(hwnd, Some(notify), HOOK, data) }.as_bool() {
            return None;
        }
        let skin = Self { hwnd, renderer };
        skin.renderer.prepare(root, false);
        Some(skin)
    }
}

impl Renderer {
    // 展開中の親の直下だけを調べる。拡張が作る未展開の枝を再帰的に読まない。
    fn is_shell(&self, menu: HMENU) -> bool {
        self.shell == Some(menu)
            || self.opened.borrow().iter().any(|&(parent, _)| unsafe {
                (0..GetMenuItemCount(Some(parent))).any(|i| GetSubMenu(parent, i) == menu)
            })
    }

    fn close(&self, menu: HMENU) {
        let mut opened = self.opened.borrow_mut();
        if let Some(pos) = opened.iter().position(|&(m, _)| m == menu) {
            let (_, brush) = opened.remove(pos);
            drop(opened);
            self.restore(menu, brush);
        }
    }

    fn restore(&self, menu: HMENU, brush: HBRUSH) {
        unsafe {
            for i in 0..GetMenuItemCount(Some(menu)) {
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP,
                    ..Default::default()
                };
                // 開いた後に項目を追加・削除する拡張もある。位置やコマンドIDだけで戻さない。
                if GetMenuItemInfoW(menu, i as u32, true, &mut info).is_err() {
                    continue;
                }
                let rows = self.rows.borrow();
                let Some(row) = rows.get(&info.dwItemData).filter(|r| r.menu == menu) else {
                    continue;
                };
                info.dwItemData = row.original_data;
                info.fType &= !MFT_OWNERDRAW;
                if info.hbmpItem.0.is_null() {
                    info.hbmpItem = row.bitmap;
                }
                drop(rows);
                let _ = SetMenuItemInfoW(menu, i as u32, true, &info);
            }
            let _ = SetMenuInfo(
                menu,
                &MENUINFO {
                    cbSize: size_of::<MENUINFO>() as u32,
                    fMask: MIM_BACKGROUND,
                    hbrBack: brush,
                    ..Default::default()
                },
            );
        }
        self.rows.borrow_mut().retain(|_, row| row.menu != menu);
    }

    fn prepare(&self, menu: HMENU, shell: bool) {
        if !shell && self.shell == Some(menu) {
            return;
        }
        unsafe {
            let count = GetMenuItemCount(Some(menu));
            let mut background = MENUINFO {
                cbSize: size_of::<MENUINFO>() as u32,
                fMask: MIM_BACKGROUND,
                ..Default::default()
            };
            if count <= 0 || (shell && GetMenuInfo(menu, &mut background).is_err()) {
                return;
            }
            let dc = GetDC(None);
            if dc.is_invalid() {
                return;
            }
            let old = SelectObject(dc, self.font.into());
            if shell {
                self.opened.borrow_mut().push((menu, background.hbrBack));
            }
            background.hbrBack = self.brush;
            let _ = SetMenuInfo(menu, &background);
            for i in 0..count {
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP | MIIM_SUBMENU,
                    ..Default::default()
                };
                if GetMenuItemInfoW(menu, i as u32, true, &mut info).is_err()
                    || info.fType.contains(MFT_OWNERDRAW)
                    || info.fType.contains(MFT_BITMAP)
                {
                    continue;
                }
                if !shell && !info.hSubMenu.is_invalid() {
                    self.prepare(info.hSubMenu, false);
                }
                // HBMMENU_CALLBACKやシステムの疑似ハンドルを実ビットマップとして扱わない。
                let source = if info.hbmpItem.0.is_null() {
                    None
                } else if shell {
                    let mut bitmap = BITMAP::default();
                    if info.hbmpItem == HBMMENU_CALLBACK
                        || info.hbmpItem.0 as usize <= HBMMENU_POPUP_MINIMIZE.0 as usize
                        || GetObjectW(
                            info.hbmpItem.into(),
                            size_of::<BITMAP>() as i32,
                            Some(std::ptr::from_mut(&mut bitmap).cast()),
                        ) == 0
                        || bitmap.bmWidth <= 0
                        || bitmap.bmHeight <= 0
                    {
                        continue;
                    }
                    Some((bitmap.bmWidth, bitmap.bmHeight, bitmap.bmBitsPixel == 32))
                } else {
                    let side = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
                    Some((side, side, true))
                };
                let separator = info.fType.contains(MFT_SEPARATOR);
                let mut text = [0u16; 1024];
                let n = GetMenuStringW(menu, i as u32, Some(&mut text), MF_BYPOSITION);
                if n <= 0 && !separator {
                    continue;
                }
                let text = String::from_utf16_lossy(&text[..n.max(0) as usize]);
                let text = if shell {
                    shell_label(&text)
                } else {
                    text.replace("&&", "&")
                };
                let (title, shortcut) = text.split_once('\t').unwrap_or((&text, ""));
                let name: Vec<_> = title.encode_utf16().collect();
                let key: Vec<_> = shortcut.encode_utf16().collect();
                let measure = |text: &[u16]| {
                    let mut size = SIZE::default();
                    let _ = GetTextExtentPoint32W(dc, text, &mut size);
                    size.cx
                };
                let scale = self.colors.scale;
                let width = (measure(&name)
                    + measure(&key)
                    + px(scale, if key.is_empty() { 64 } else { 84 }))
                .clamp(px(scale, 176), px(scale, 700)) as u32;
                let item = Item {
                    menu,
                    original_data: info.dwItemData,
                    source,
                    name,
                    key,
                    width,
                    separator,
                    bitmap: info.hbmpItem,
                };
                info.dwItemData = self.next.get();
                self.next.set(info.dwItemData + 1);
                self.rows.borrow_mut().insert(info.dwItemData, item);
                // 画像は元のメニューの所有物。Windows側と二重に描かないよう表示を外す。
                info.fMask = MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP;
                info.hbmpItem = HBITMAP::default();
                info.fType |= MFT_OWNERDRAW;
                if SetMenuItemInfoW(menu, i as u32, true, &info).is_err() {
                    self.rows.borrow_mut().remove(&info.dwItemData);
                }
            }
            let _ = SelectObject(dc, old);
            let _ = ReleaseDC(None, dc);
        }
    }

    fn paint(&self, d: &DRAWITEMSTRUCT, row: &Item) {
        let dc = d.hDC;
        let c = self.colors;
        let px = |n| px(c.scale, n);
        let r = d.rcItem;
        let disabled = d.itemState.0 & (ODS_DISABLED.0 | ODS_GRAYED.0) != 0;
        let selected = !disabled && d.itemState.0 & ODS_SELECTED.0 != 0;
        unsafe {
            let saved = SaveDC(dc);
            if saved == 0 {
                return;
            }
            FillRect(dc, &r, self.brush);
            if row.separator {
                let y = (r.top + r.bottom) / 2;
                FillRect(
                    dc,
                    &RECT {
                        left: r.left + px(10),
                        top: y,
                        right: r.right - px(10),
                        bottom: y + 1,
                    },
                    self.line,
                );
            } else {
                if selected {
                    SelectObject(dc, self.hover.into());
                    SelectObject(dc, GetStockObject(NULL_PEN));
                    let _ = RoundRect(
                        dc,
                        r.left + px(4),
                        r.top + 1,
                        r.right - px(3),
                        r.bottom,
                        px(9),
                        px(9),
                    );
                }
                let _ = SetBkMode(dc, TRANSPARENT);
                let _ = SetTextColor(dc, if disabled { c.hint } else { c.text });
                SelectObject(dc, self.font.into());
                let mut area = RECT {
                    left: r.left + px(37),
                    right: r.right - px(17),
                    ..r
                };
                let flags = DT_NOPREFIX | DT_VCENTER | DT_SINGLELINE;
                if !row.key.is_empty() {
                    let mut key = row.key.clone();
                    let mut size = SIZE::default();
                    let _ = GetTextExtentPoint32W(dc, &key, &mut size);
                    let _ = SetTextColor(dc, c.hint);
                    DrawTextW(dc, &mut key, &mut area, flags | DT_RIGHT);
                    area.right -= size.cx + px(14);
                    let _ = SetTextColor(dc, if disabled { c.hint } else { c.text });
                }
                DrawTextW(
                    dc,
                    &mut row.name.clone(),
                    &mut area,
                    flags | DT_END_ELLIPSIS,
                );
                if d.itemState.0 & ODS_CHECKED.0 != 0 {
                    SelectObject(dc, self.icons.into());
                    let _ = SetTextColor(dc, c.accent);
                    let mut icon = RECT {
                        right: r.left + px(38),
                        ..r
                    };
                    DrawTextW(dc, &mut [0xe73e], &mut icon, flags | DT_CENTER);
                } else if let Some((width, height, alpha)) = row.source {
                    let src = CreateCompatibleDC(Some(dc));
                    if !src.is_invalid() {
                        let old = SelectObject(src, row.bitmap.into());
                        let side = px(16);
                        let blend = BLENDFUNCTION {
                            BlendOp: AC_SRC_OVER as u8,
                            BlendFlags: 0,
                            SourceConstantAlpha: if disabled { 100 } else { 255 },
                            AlphaFormat: if alpha { AC_SRC_ALPHA as u8 } else { 0 },
                        };
                        let _ = AlphaBlend(
                            dc,
                            r.left + px(12),
                            (r.top + r.bottom - side) / 2,
                            side,
                            side,
                            src,
                            0,
                            0,
                            width,
                            height,
                            blend,
                        );
                        SelectObject(src, old);
                        let _ = DeleteDC(src);
                    }
                }
            }
            let _ = RestoreDC(dc, saved);
        }
    }
}

// Shellの「開く(&O)」は「開く(O)」、エスケープされた「&&」は1文字の「&」。
fn shell_label(label: &str) -> String {
    let mut chars = label.chars().peekable();
    let mut out = String::with_capacity(label.len());
    while let Some(c) = chars.next() {
        if c != '&' || chars.next_if_eq(&'&').is_some() {
            out.push(c);
        }
    }
    out
}

unsafe extern "system" fn notify(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    // TrackPopupMenuExは同期呼び出し。通知の有効期間はSkinの生存中に限られる。
    let renderer = unsafe { &*(data as *const Renderer) };
    if msg == WM_INITMENUPOPUP {
        let menu = HMENU(w.0 as _);
        let shell = renderer.is_shell(menu);
        if shell
            || renderer
                .apps
                .as_ref()
                .is_some_and(|menus| menus.contains(&menu))
        {
            renderer.close(menu);
            // Shellや関連付け候補が項目を追加し終わってから、開く階層に配色を反映する。
            let result = unsafe { DefSubclassProc(hwnd, msg, w, l) };
            renderer.prepare(menu, shell);
            return result;
        }
    } else if msg == WM_UNINITMENUPOPUP {
        renderer.close(HMENU(w.0 as _));
    }
    if msg == WM_MEASUREITEM && l.0 != 0 {
        let d = unsafe { &mut *(l.0 as *mut MEASUREITEMSTRUCT) };
        if d.CtlType == ODT_MENU
            && let Some(row) = renderer.rows.borrow().get(&d.itemData)
        {
            d.itemWidth = row.width;
            d.itemHeight = px(renderer.colors.scale, if row.separator { 9 } else { 32 }) as u32;
            return LRESULT(1);
        }
    }
    if msg == WM_DRAWITEM && l.0 != 0 {
        let d = unsafe { &*(l.0 as *const DRAWITEMSTRUCT) };
        if d.CtlType == ODT_MENU
            && let Some(row) = renderer.rows.borrow().get(&d.itemData)
            && row.menu.0 == d.hwndItem.0
        {
            renderer.paint(d, row);
            return LRESULT(1);
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}
