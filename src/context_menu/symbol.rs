//! 標準のWindowsメニューにFluentアイコンを添える。
//! 文字はWindowsに描画させ、追加したビットマップは親メニューの終了時に破棄する。
use crate::preferences::menu::Item;
use windows::{
    Win32::{
        Foundation::{COLORREF, RECT},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

pub(super) fn glyph(item: Item) -> char {
    use Item::*;
    match item {
        Open => '\u{e8e5}',
        OpenWith => '\u{e8f1}',
        OpenInNewTab => '\u{e710}',
        OpenInNewWindow => '\u{e8a7}',
        Cut => '\u{e8c6}',
        Copy => '\u{e8c8}',
        CopyPath => '\u{e71b}',
        Tag => '\u{e8ec}',
        Compress => '\u{f012}',
        Extract => '\u{e8b7}',
        Rename => '\u{e8ac}',
        Delete => '\u{e74d}',
        Properties => '\u{e946}',
        Refresh => '\u{e72c}',
        Paste => '\u{e77f}',
        PasteShortcut => '\u{e71b}',
        PinToStart => '\u{e80a}',
        OpenTerminal => '\u{e756}',
        PinToSidebar => '\u{e718}',
    }
}

pub(super) struct Bitmap(HBITMAP);
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

struct Drawing(HDC, HFONT);
impl Drop for Drawing {
    fn drop(&mut self) {
        // DCを先に解放すると、選択中だったフォントと画像を安全に破棄できる。
        unsafe {
            let _ = DeleteDC(self.0);
            let _ = DeleteObject(self.1.into());
        }
    }
}

impl Bitmap {
    pub fn attach(menu: HMENU, icon: char) -> Option<Self> {
        unsafe {
            let count = GetMenuItemCount(Some(menu));
            if count <= 0 {
                return None;
            }
            let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
            let header = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size,
                    biHeight: -size,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut data = std::ptr::null_mut();
            let image =
                Self(CreateDIBSection(None, &header, DIB_RGB_COLORS, &mut data, None, 0).ok()?);
            if data.is_null() {
                return None;
            }
            let dc = Drawing(
                CreateCompatibleDC(None),
                CreateFontW(
                    -(size - 2),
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
                    ANTIALIASED_QUALITY,
                    0,
                    w!("Segoe Fluent Icons"),
                ),
            );
            if dc.0.is_invalid() || dc.1.is_invalid() {
                return None;
            }
            let len = (size * size * 4) as usize;
            data.cast::<u8>().write_bytes(0, len);
            if SelectObject(dc.0, image.0.into()).is_invalid()
                || SelectObject(dc.0, dc.1.into()).is_invalid()
            {
                return None;
            }
            let _ = SetTextColor(dc.0, COLORREF(0xffffff));
            let _ = SetBkMode(dc.0, TRANSPARENT);
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: size,
                bottom: size,
            };
            if DrawTextW(
                dc.0,
                icon.encode_utf16(&mut [0; 2]),
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            ) == 0
            {
                return None;
            }
            let _ = GdiFlush();
            drop(dc);
            // 白文字の濃淡をアルファとして使い、テーマの文字色を重ねる。
            // 32ビットDIBはBGRAの順で、RGBにあらかじめアルファを掛けておく。
            let [r, g, b, _] = super::theme::ink()
                .map_or_else(|| GetSysColor(COLOR_MENUTEXT), |color| color.0)
                .to_le_bytes();
            for pixel in std::slice::from_raw_parts_mut(data.cast::<u8>(), len)
                .as_chunks_mut::<4>()
                .0
            {
                let a = pixel[0];
                let tint = |c: u8| ((c as u16 * a as u16) / 255) as u8;
                pixel.copy_from_slice(&[tint(b), tint(g), tint(r), a]);
            }
            let info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_BITMAP,
                hbmpItem: image.0,
                ..Default::default()
            };
            SetMenuItemInfoW(menu, count as u32 - 1, true, &info).ok()?;
            Some(image)
        }
    }
}
