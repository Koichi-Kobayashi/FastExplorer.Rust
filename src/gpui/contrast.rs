//! Windows のコントラストテーマ。ユーザーの選択したテーマ自体は変更しない。
use super::view::{Palette, mix};
use std::cell::Cell;
use windows::Win32::{
    Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor},
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{
            SPI_GETHIGHCONTRAST, SystemParametersInfoW, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE,
            WM_THEMECHANGED,
        },
    },
};

// UI スレッドで全窓が共有する。コントラストテーマがオフの場合も結果を記憶する。
thread_local! {
    static SYSTEM: Cell<Option<Option<Palette>>> = const { Cell::new(None) };
}

pub(super) fn changed(message: u32) -> bool {
    if matches!(
        message,
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE
    ) {
        SYSTEM.set(None);
        return true;
    }
    false
}

pub(super) fn system() -> Option<Palette> {
    if let Some(value) = SYSTEM.get() {
        return value;
    }
    let mut state = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SPI_GETHIGHCONTRAST は構造体に現在の設定を読み出すだけ。
    let active = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            state.cbSize,
            Some((&raw mut state).cast()),
            Default::default(),
        )
        .is_ok()
    } && state.dwFlags.contains(HCF_HIGHCONTRASTON);
    let value = active.then(|| {
        let read = |id| {
            // COLORREF の下位バイトから赤・緑・青の順。
            let [r, g, b, _] = unsafe { GetSysColor(id) }.to_le_bytes();
            u32::from_be_bytes([0, r, g, b])
        };
        build(
            read(COLOR_WINDOW),
            read(COLOR_WINDOWTEXT),
            read(COLOR_HIGHLIGHT),
        )
    });
    SYSTEM.set(Some(value));
    value
}

fn luminance(rgb: u32) -> f32 {
    let linear = |v: u8| {
        let x = f32::from(v) / 255.;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let [_, r, g, b] = rgb.to_be_bytes();
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn ratio(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn build(surface: u32, text: u32, highlight: u32) -> Palette {
    let accent = if ratio(highlight, surface) >= 4.5 {
        highlight
    } else {
        text
    };
    // 選択・ホバー中もファイル名と状態を読み取れる範囲でだけ背景色を混ぜる。
    let tint = |color, amount| {
        let candidate = mix(surface, color, amount);
        if ratio(candidate, text) >= 4.5 {
            candidate
        } else {
            surface
        }
    };
    Palette {
        text,
        sub: text,
        surface,
        rail: surface,
        bar: surface,
        line: text,
        select: tint(accent, 22),
        hover: tint(text, 10),
        accent,
        dark: luminance(surface) < luminance(text),
        contrast: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "検証窓だけに Windows の配色変更通知を送る"]
    fn settings_and_list_refresh_system_colors_without_altering_preferences() {
        use crate::gui::window_test;
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use std::time::Duration;
        use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::PostMessageW};
        window_test::desktop(async |cx| {
            let temp = tempfile::tempdir().unwrap();
            std::fs::write(temp.path().join("資料.txt"), []).unwrap();
            let win = window_test::folder(temp.path().to_owned(), cx).await;
            let original = system().map(|p| p.surface);
            let fake = if original == Some(0) {
                build(0xffffff, 0, 0x005392)
            } else {
                build(0, 0xffffff, 0xffee00)
            };
            let prefs = win
                .update(cx, |root, w, cx| {
                    root.install_window(w, cx);
                    SYSTEM.set(Some(Some(fake)));
                    root.settings(w, cx);
                    (root.scheme, root.dark)
                })
                .unwrap();
            cx.background_executor()
                .timer(Duration::from_millis(180))
                .await;
            win.update(cx, |_, w, _| {
                assert_eq!(system().unwrap().surface, fake.surface);
                let RawWindowHandle::Win32(handle) =
                    HasWindowHandle::window_handle(w).unwrap().as_raw()
                else {
                    panic!()
                };
                // 検証窓だけに通知し、Windows の配色は変えない。
                unsafe {
                    PostMessageW(
                        Some(HWND(handle.hwnd.get() as *mut _)),
                        WM_SYSCOLORCHANGE,
                        Default::default(),
                        Default::default(),
                    )
                    .unwrap();
                }
            })
            .unwrap();
            for _ in 0..60 {
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
                if SYSTEM.get().map(|p| p.map(|p| p.surface)) == Some(original) {
                    break;
                }
            }
            assert_eq!(SYSTEM.get().map(|p| p.map(|p| p.surface)), Some(original));
            window_test::key(win, "escape", false, cx);
            win.update(cx, |root, w, _| {
                assert_eq!((root.scheme, root.dark), prefs);
                w.remove_window();
            })
            .unwrap();
        });
    }

    #[test]
    fn contrast_surfaces_keep_text_legible_and_ignore_unreadable_highlights() {
        for (bg, fg, accent) in [
            (0xffffff, 0, 0x005392),
            (0, 0xffffff, 0xffee00),
            (0x202020, 0xf4f4f4, 0x85d2ff),
        ] {
            let p = build(bg, fg, accent);
            assert_eq!(
                (p.surface, p.bar, p.rail, p.line, p.accent),
                (bg, bg, bg, fg, accent)
            );
            assert_ne!(p.select, p.hover);
            assert!(ratio(p.accent, p.ink()) >= 4.5);
            for surface in [p.surface, p.select, p.hover] {
                assert!(ratio(p.text, surface) >= 4.5);
            }
            assert_eq!(build(bg, fg, bg).accent, fg);
        }
    }

    #[test]
    fn colors_refresh_even_when_light_dark_mode_is_unchanged() {
        for message in [WM_SETTINGCHANGE, WM_THEMECHANGED, WM_SYSCOLORCHANGE] {
            SYSTEM.set(Some(None));
            assert!(!changed(0));
            assert!(SYSTEM.get().is_some());
            assert!(changed(message));
            assert!(SYSTEM.get().is_none());
        }
    }
}
