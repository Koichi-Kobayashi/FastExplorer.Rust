//! 常駐へ切り替える1フレームだけ、アプリ自身が描いた画面を縮小する。
//! フルサイズの画像はコールバック内で解放し、ディスクには書き込まない。
use crate::{
    context_menu::theme,
    language::{fill, tr},
    view::location_label,
};
use eframe::{
    egui::{self, ColorImage},
    egui_glow::CallbackFn,
};
use std::{cell::RefCell, sync::Arc};
use windows::Win32::{
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODT_MENU},
        WindowsAndMessaging::*,
    },
};
use windows::core::w;

pub(super) struct Summary {
    title: String,
    path: String,
    details: String,
}

impl Summary {
    pub(super) fn new(tab: &crate::app::Tab, count: usize, split: bool) -> Self {
        let location = tab
            .pending_path
            .as_deref()
            .or_else(|| tab.history.location())
            .unwrap_or_else(|| std::path::Path::new(""));
        let title = location_label(location).into_owned();
        let path = if location.as_os_str().is_empty()
            || fast_explorer::navigation::virtual_place(location).is_some()
        {
            title.clone()
        } else {
            location.to_string_lossy().into_owned()
        };
        let mut details = fill("タブ {0} 件", count);
        if split {
            details.push_str(" · ");
            details.push_str(tr("左右分割"));
        }
        Self {
            title,
            path,
            details,
        }
    }

    pub(super) fn tooltip(&self, number: usize) -> String {
        format!(
            "Fast Explorer #{number} · {}\n{}\n{}",
            self.details, self.title, self.path
        )
    }
}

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
            .min(200.0 * scale / h as f32)
            .min(1.0);
        let width = (w as f32 * ratio).round().max(1.0) as usize;
        let height = (h as f32 * ratio).round().max(1.0) as usize;
        let [r, g, b, _] = super::super::identity::color(number).to_array();
        let border = (2.0 * scale).round() as usize;
        let stride = width + border * 2;
        let rows = height + border * 2;
        let mut pixels = vec![[b, g, r, 255]; stride * rows];
        for y in 0..height {
            for x in 0..width {
                // 間引きだけでは一覧の罫線や細い文字が消えるため、対応する領域を平均する。
                let xs = x * w / width..(x + 1) * w / width;
                let ys = y * h / height..(y + 1) * h / height;
                let n = xs.len() * ys.len();
                let (mut red, mut green, mut blue) = (0usize, 0usize, 0usize);
                for row in ys {
                    for c in &image.pixels()[row * w + xs.start..row * w + xs.end] {
                        red += c.r() as usize;
                        green += c.g() as usize;
                        blue += c.b() as usize;
                    }
                }
                pixels[(y + border) * stride + x + border] =
                    [(blue / n) as u8, (green / n) as u8, (red / n) as u8, 255];
            }
        }
        Some(Self {
            width: stride as i32,
            height: rows as i32,
            pixels,
        })
    }
}

struct Card {
    summary: Summary,
    image: Option<Preview>,
    scale: f32,
}

// Glow の描画とトレイの通知処理はどちらもメインウィンドウの UI スレッドで動く。
thread_local! {static CARD:RefCell<Option<Card>>=const {RefCell::new(None)};}
const ITEM: usize = 0x46455056;

pub(super) fn prepare(summary: Summary) {
    CARD.set(Some(Card {
        summary,
        image: None,
        scale: 1.0,
    }));
}

pub(super) fn capture(ctx: &egui::Context, output: &mut egui::FullOutput, number: usize) {
    // request_screenshot は次のフレームを読む。その時点で本体は非表示なので、
    // 今のフレームの最後に、自分のウィンドウの描画バッファだけを読み取る。
    let rect = ctx.content_rect();
    let callback = CallbackFn::new(move |info, painter| {
        let [w, h] = info.screen_size_px;
        if w == 0 || h == 0 || w.checked_mul(h).and_then(|n| n.checked_mul(4)).is_none() {
            return;
        }
        let frame = painter.read_screen_rgba([w, h]);
        CARD.with_borrow_mut(|data| {
            if let Some(card) = data {
                card.scale = info.pixels_per_point.clamp(1.0, 3.0);
                card.image = Preview::shrink(&frame, number, card.scale);
            }
        });
    });
    output.shapes.push(egui::epaint::ClippedShape::new(
        rect,
        egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        },
    ));
}

pub(super) fn clear() {
    CARD.set(None);
}

pub(super) fn append(menu: HMENU) -> bool {
    let item = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_DATA | MIIM_FTYPE | MIIM_STATE,
        fType: MFT_OWNERDRAW,
        fState: MFS_DISABLED,
        dwItemData: ITEM,
        ..Default::default()
    };
    unsafe { InsertMenuItemW(menu, 0, true, &item) }.is_ok()
}

impl Card {
    fn px(&self, logical: i32) -> i32 {
        (logical as f32 * self.scale).round() as i32
    }

    fn draw_summary(&self, dc: HDC, bounds: RECT) {
        let left = (bounds.left + bounds.right - self.px(320)) / 2;
        let mut line = RECT {
            left,
            right: left + self.px(320),
            top: bounds.top + self.px(8),
            ..bounds
        };
        let info = &self.summary;
        unsafe {
            let saved = SaveDC(dc);
            if saved == 0 {
                return;
            }
            let _ = SetBkMode(dc, TRANSPARENT);
            for (text, size, weight, color, ellipsis) in [
                (&info.title, 14, 600, theme::ink(), DT_END_ELLIPSIS),
                (&info.path, 14, 400, theme::ink(), DT_PATH_ELLIPSIS),
                (&info.details, 12, 400, theme::hint(), DT_END_ELLIPSIS),
            ] {
                let font = CreateFontW(
                    -self.px(size),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    Default::default(),
                    Default::default(),
                    CLEARTYPE_QUALITY,
                    0,
                    w!("Yu Gothic UI"),
                );
                let old = SelectObject(dc, font.into());
                if let Some(color) = color {
                    let _ = SetTextColor(dc, color);
                }
                line.bottom = line.top + self.px(21);
                let mut chars: Vec<_> = text.encode_utf16().collect();
                DrawTextW(
                    dc,
                    &mut chars,
                    &mut line,
                    DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | ellipsis,
                );
                line.top = line.bottom + self.px(2);
                SelectObject(dc, old);
                let _ = DeleteObject(font.into());
            }
            let _ = RestoreDC(dc, saved);
        }
    }
}

// OSからメニューのサイズ・描画を問い合わせられた間だけ構造体を参照する。
pub(super) unsafe fn render(msg: u32, l: LPARAM) -> bool {
    if l.0 == 0 || !matches!(msg, WM_MEASUREITEM | WM_DRAWITEM) {
        return false;
    }
    CARD.with_borrow(|data| {
        let Some(card) = data else {
            return false;
        };
        if msg == WM_MEASUREITEM {
            let item = unsafe { &mut *(l.0 as *mut MEASUREITEMSTRUCT) };
            if item.CtlType != ODT_MENU || item.itemData != ITEM {
                return false;
            }
            item.itemWidth = card.px(340) as u32;
            item.itemHeight =
                (card.px(84) + card.image.as_ref().map_or(0, |i| i.height + card.px(10))) as u32;
        } else {
            let item = unsafe { &*(l.0 as *const DRAWITEMSTRUCT) };
            if item.CtlType != ODT_MENU || item.itemData != ITEM {
                return false;
            }
            card.draw_summary(item.hDC, item.rcItem);
            let Some(image) = &card.image else {
                return true;
            };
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
                    item.rcItem.bottom - card.px(8) - image.height,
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

#[test]
fn preview_keeps_thin_rows_and_scales_the_border() {
    let mut image = ColorImage::filled([800, 800], egui::Color32::WHITE);
    for x in 0..800 {
        image[(x, 1)] = egui::Color32::BLACK;
    }
    let thumb = Preview::shrink(&image, 1, 2.0).unwrap();
    assert_eq!((thumb.width, thumb.height), (408, 408));
    assert_eq!(thumb.pixels[4 * 408 + 4], [127, 127, 127, 255]);
    assert_eq!(thumb.pixels[5 * 408 + 4], [255; 4]);
}

#[test]
fn summary_uses_the_active_location_and_split_tab_count() {
    let mut app = crate::app::Explorer::create(None);
    let tab = &mut app.tabs[0];
    let home = Summary::new(tab, 1, false);
    assert_eq!(home.path, "ホーム");
    assert_eq!(home.details, "タブ 1 件");
    tab.history.visit(r"C:\資料\写真📁".into());
    let folder = Summary::new(tab, 5, true);
    assert_eq!(folder.title, "写真📁");
    assert_eq!(folder.path, r"C:\資料\写真📁");
    assert_eq!(folder.details, "タブ 5 件 · 左右分割");
    tab.pending_path = Some(fast_explorer::navigation::BIN.into());
    assert_eq!(Summary::new(tab, 1, false).path, "ごみ箱");
}

#[test]
fn capture_is_the_last_shape_of_the_visible_frame() {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(Default::default(), |ui| {
        ui.label("一覧");
    });
    output.textures_delta.clear();
    let before = output.shapes.len();
    capture(&ctx, &mut output, 1);
    assert!(before > 0);
    assert_eq!(output.shapes.len(), before + 1);
    assert!(
        matches!(&output.shapes[before].shape, egui::Shape::Callback(cb)
        if cb.callback.is::<CallbackFn>())
    );
}
