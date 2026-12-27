//! 常駐へ切り替える1フレームだけ、アプリ自身が描いた画面を縮小する。
//! フルサイズの画像はコールバック内で解放し、ディスクには書き込まない。
use eframe::egui::{ColorImage, Context};
use std::{
    cell::RefCell,
    sync::{Arc, OnceLock},
};
use windows::Win32::{
    Foundation::LPARAM,
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODT_MENU},
        WindowsAndMessaging::*,
    },
};

struct Preview {
    width: i32,
    height: i32,
    pixels: Vec<[u8; 4]>,
}

impl Preview {
    fn shrink(image: &ColorImage, number: usize, scale: f32) -> Option<Self> {
        let [w, h] = image.resolution();
        if w == 0 || h == 0 || w.checked_mul(h)? != image.pixels().len() {
            return None;
        }
        let ratio = (320.0 * scale / w as f32)
            .min(210.0 * scale / h as f32)
            .min(1.0);
        let width = (w as f32 * ratio).round().max(1.0) as usize;
        let height = (h as f32 * ratio).round().max(1.0) as usize;
        let [r, g, b, _] = super::super::identity::color(number).to_array();
        let mut pixels = vec![[b, g, r, 255]; (width + 4) * (height + 4)];
        for y in 0..height {
            for x in 0..width {
                let sample = &image.pixels()[(y * h / height) * w + x * w / width];
                pixels[(y + 2) * (width + 4) + x + 2] = [sample.b(), sample.g(), sample.r(), 255];
            }
        }
        Some(Self {
            width: width as i32 + 4,
            height: height as i32 + 4,
            pixels,
        })
    }
}

thread_local! {static IMAGE:RefCell<Option<Arc<OnceLock<Preview>>>>=const {RefCell::new(None)};}
const ITEM: usize = 0x46455056;

pub(super) fn capture(ctx: &Context, number: usize) {
    let image = Arc::new(OnceLock::new());
    IMAGE.set(Some(image.clone()));
    let scale = ctx.pixels_per_point().clamp(1.0, 3.0);
    ctx.request_screenshot(move |frame| {
        if let Some(p) = Preview::shrink(&frame, number, scale) {
            let _ = image.set(p);
        }
    });
}

pub(super) fn clear() {
    IMAGE.set(None);
}

pub(super) fn append(menu: HMENU) {
    if IMAGE.with_borrow(|data| data.as_ref().is_some_and(|v| v.get().is_some())) {
        let item = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_DATA | MIIM_FTYPE | MIIM_STATE,
            fType: MFT_OWNERDRAW,
            fState: MFS_DISABLED,
            dwItemData: ITEM,
            ..Default::default()
        };
        unsafe {
            let _ = InsertMenuItemW(menu, 0, true, &item);
        }
    }
}

// OSからメニューのサイズ・描画を問い合わせられた間だけ構造体を参照する。
pub(super) unsafe fn render(msg: u32, l: LPARAM) -> bool {
    if l.0 == 0 || !matches!(msg, WM_MEASUREITEM | WM_DRAWITEM) {
        return false;
    }
    IMAGE.with_borrow(|data| {
        let Some(image) = data.as_ref().and_then(|v| v.get()) else {
            return false;
        };
        if msg == WM_MEASUREITEM {
            let item = unsafe { &mut *(l.0 as *mut MEASUREITEMSTRUCT) };
            if item.CtlType != ODT_MENU || item.itemData != ITEM {
                return false;
            }
            item.itemWidth = image.width as u32 + 16;
            item.itemHeight = image.height as u32 + 16;
        } else {
            let item = unsafe { &*(l.0 as *const DRAWITEMSTRUCT) };
            if item.CtlType != ODT_MENU || item.itemData != ITEM {
                return false;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: image.width,
                    biHeight: -image.height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let x = item.rcItem.left + (item.rcItem.right - item.rcItem.left - image.width) / 2;
            unsafe {
                StretchDIBits(
                    item.hDC,
                    x,
                    item.rcItem.top + 8,
                    image.width,
                    image.height,
                    0,
                    0,
                    image.width,
                    image.height,
                    Some(image.pixels.as_ptr().cast()),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            }
        }
        true
    })
}

#[test]
fn thumbnail_fits_menu_and_preserves_bgra() {
    let image = ColorImage::filled([800, 400], eframe::egui::Color32::from_rgb(17, 31, 67));
    let thumb = Preview::shrink(&image, 2, 1.0).unwrap();
    assert_eq!((thumb.width, thumb.height), (324, 164));
    assert_eq!(thumb.pixels[326 * 2], [67, 31, 17, 255]);
}
