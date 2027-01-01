//! 通知領域はタイトルバー・タスクバーとは別のサイズの HICON を所有する。
use windows::{
    Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{Owned, PCWSTR, Result, w},
};

pub(super) fn tray_dpi() -> u32 {
    // 退避前の本体が別モニターにあっても、通知領域を持つタスクバーの倍率を優先する。
    unsafe {
        FindWindowW(w!("Shell_TrayWnd"), None)
            .map(|taskbar| GetDpiForWindow(taskbar))
            .ok()
            .filter(|dpi| *dpi != 0)
            .unwrap_or_else(|| GetDpiForSystem())
    }
}

pub(super) fn load(dpi: u32) -> Result<Owned<HICON>> {
    // FastExplorer.rc.in の 1 ICON。サイズを明示して ICO から直接読み込む。
    // LR_SHARED は別の大きさのキャッシュを返し得るため、ここでは使わない。
    unsafe {
        let handle = LoadImageW(
            Some(GetModuleHandleW(None)?.into()),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            GetSystemMetricsForDpi(SM_CXSMICON, dpi),
            GetSystemMetricsForDpi(SM_CYSMICON, dpi),
            LR_DEFAULTCOLOR,
        )?;
        Ok(Owned::new(HICON(handle.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{Graphics::Gdi::*, System::Threading::*};

    // GetIconInfo が返す 2 枚のビットマップは HICON とは独立したコピー。
    fn pixels(icon: HICON, size: i32) -> Vec<[u8; 4]> {
        unsafe {
            let mut info = ICONINFO::default();
            GetIconInfo(icon, &mut info).unwrap();
            let color = Owned::new(info.hbmColor);
            let _mask = Owned::new(info.hbmMask);
            let mut bitmap = BITMAP::default();
            assert_ne!(
                GetObjectW(
                    (*color).into(),
                    size_of::<BITMAP>() as i32,
                    Some(std::ptr::from_mut(&mut bitmap).cast())
                ),
                0
            );
            assert_eq!(
                (bitmap.bmWidth, bitmap.bmHeight, bitmap.bmBitsPixel),
                (size, size, 32)
            );
            let mut header = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size,
                    biHeight: -size, // 上から順に BGRA で取得する
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut buf = vec![[0u8; 4]; (size * size) as usize];
            let dc = CreateCompatibleDC(None);
            assert!(!dc.is_invalid());
            let rows = GetDIBits(
                dc,
                *color,
                0,
                size as u32,
                Some(buf.as_mut_ptr().cast()),
                &mut header,
                DIB_RGB_COLORS,
            );
            let _ = DeleteDC(dc);
            assert_eq!(rows, size);
            buf
        }
    }

    #[test]
    fn notification_uses_centered_blue_folder_at_each_dpi() {
        for (dpi, side) in [(96, 16usize), (120, 20), (144, 24), (192, 32)] {
            let icon = load(dpi).unwrap();
            let data = pixels(*icon, side as i32);
            let mut bounds = [side, side, 0, 0];
            let mut blue = 0;
            let mut partial = false;
            for (i, &[b, g, r, a]) in data.iter().enumerate() {
                // GetIconInfo の色面は非乗算のまま返ることがある。半透明の縁に
                // RGB <= A は要求せず、色と面積は不透明に近い部分で判定する。
                partial |= (1..255).contains(&a);
                if a < 128 {
                    continue;
                }
                let (x, y) = (i % side, i / side);
                bounds = [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ];
                blue += usize::from(b.saturating_sub(r) > 32 && g > r);
            }
            let [left, top, right, bottom] = bounds;
            eprintln!("{dpi} DPI: {side}px, bounds={bounds:?}, blue={blue}");
            assert!(partial && blue > side * side / 3);
            assert!(right + 1 - left >= side * 4 / 5 && bottom + 1 - top >= side * 4 / 5);
            assert!(left.abs_diff(side - 1 - right) <= 1 && top.abs_diff(side - 1 - bottom) <= 1);
            // 左上の見出しが上にあり、上下が反転していないことも確認する。
            let y = side / 6;
            assert!(data[y * side + side / 4][3] > data[y * side + side * 3 / 4][3]);
        }
    }

    // 実際の通知領域を変更せず、Windows の描画結果を明暗 2 色の背景で調べる。
    fn composite(icon: HICON, side: i32, gray: u8) -> Vec<[u8; 4]> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let count = (side * side) as usize;
        unsafe {
            let bitmap = Owned::new(
                CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap(),
            );
            assert!(!bits.is_null());
            let bgra = bits.cast::<[u8; 4]>();
            std::slice::from_raw_parts_mut(bgra, count).fill([gray, gray, gray, 255]);
            let dc = CreateCompatibleDC(None);
            assert!(!dc.is_invalid());
            let old = SelectObject(dc, (*bitmap).into());
            let drawn = !old.is_invalid()
                && DrawIconEx(dc, 0, 0, icon, side, side, 0, None, DI_NORMAL).is_ok()
                && GdiFlush().as_bool();
            let _ = DeleteDC(dc);
            assert!(drawn);
            std::slice::from_raw_parts(bgra, count).to_vec()
        }
    }

    #[test]
    fn notification_draws_visible_folder_on_light_and_dark_backgrounds() {
        for dpi in [96, 120, 144, 192] {
            let icon = load(dpi).unwrap();
            let side = (dpi / 6) as usize;
            for gray in [32, 244] {
                let data = composite(*icon, side as i32, gray);
                let blue = |[b, g, r, _]: [u8; 4]| b.saturating_sub(r) > 32 && g > r;
                let colored = data.iter().filter(|&&pixel| blue(pixel)).count();
                assert!(
                    colored > side * side / 3,
                    "{dpi} DPI, gray={gray}: {colored}"
                );
                // 上部の見出しと本体の両方で、背景との明度・色の差が残っている。
                for (x, y) in [(side / 4, side / 6), (side / 2, side / 2)] {
                    let [b, g, r, _] = data[y * side + x];
                    assert!(
                        [b, g, r].iter().any(|c| c.abs_diff(gray) >= 24),
                        "{dpi} DPI, gray={gray}: ({x},{y})={:?}",
                        [b, g, r]
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "ほかのテストが同時に GUI リソースを使用しない状態で実行する"]
    fn repeated_icon_loads_release_user_and_gdi_handles() {
        let counts = || unsafe {
            let process = GetCurrentProcess();
            [
                GetGuiResources(process, GR_USEROBJECTS),
                GetGuiResources(process, GR_GDIOBJECTS),
            ]
        };
        let cycle = || {
            for dpi in [96, 120, 144, 192] {
                let icon = load(dpi).unwrap();
                let _ = pixels(*icon, (dpi / 6) as i32);
            }
        };
        cycle();
        let before = counts();
        for _ in 0..100 {
            cycle();
        }
        let after = counts();
        eprintln!("USER/GDI: {before:?} -> {after:?}");
        assert_eq!(before, after);
    }
}
