//! WPFの淡いテーマ色と、文字・選択を読み取るための強調色を分ける。
use super::{Color, Palette, egui};
use crate::preferences::colors::Scheme;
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

thread_local! {
    static HIGH_CONTRAST: Cell<Option<bool>> = const { Cell::new(None) };
    static PALETTE: Cell<Option<(bool, Scheme, Palette)>> = const { Cell::new(None) };
}

// 配色だけが変わる通知でも、前のコントラスト設定を使い続けない。
pub(super) fn settings_changed(message: u32) -> bool {
    if matches!(
        message,
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE
    ) {
        invalidate();
        true
    } else {
        false
    }
}

fn invalidate() {
    HIGH_CONTRAST.set(None);
    PALETTE.set(None);
}

pub(super) fn high_contrast() -> bool {
    if let Some(on) = HIGH_CONTRAST.get() {
        return on;
    }
    let mut state = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SPI_GETHIGHCONTRAST はこの呼び出しの中で構造体に書き込む。OSの設定は変更しない。
    let on = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            state.cbSize,
            Some((&raw mut state).cast()),
            Default::default(),
        )
        .is_ok()
    } && state.dwFlags.contains(HCF_HIGHCONTRASTON);
    HIGH_CONTRAST.set(Some(on));
    on
}

fn luminance(c: Color) -> f32 {
    let [r, g, b, _] = egui::Rgba::from(c).to_array();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub(super) fn contrast(a: Color, b: Color) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn system_palette() -> Palette {
    let read = |id| {
        // COLORREF は下位から赤、緑、青の順。
        let [r, g, b, _] = unsafe { GetSysColor(id) }.to_le_bytes();
        Color::from_rgb(r, g, b)
    };
    contrast_palette(
        read(COLOR_WINDOW),
        read(COLOR_WINDOWTEXT),
        read(COLOR_HIGHLIGHT),
    )
}

fn contrast_palette(surface: Color, text: Color, highlight: Color) -> Palette {
    let accent = if contrast(highlight, surface) >= 3.5 {
        highlight
    } else {
        text
    };
    Palette {
        window: surface,
        bar: surface,
        header: surface,
        list: surface,
        stroke: text,
        text,
        muted: text,
        accent,
        active_tab: surface.lerp_to_gamma(accent, 0.22),
        selection: surface.lerp_to_gamma(accent, 0.22),
        hover: surface.lerp_to_gamma(text, 0.10),
    }
}

fn light_palette(mut colors: Scheme) -> Palette {
    // カスタム色が暗すぎる場合のみ表示用の下地を明るくし、設定のRGBは変えない。
    let source = colors.main;
    if colors.custom() {
        for base in [&mut colors.main, &mut colors.bar, &mut colors.secondary] {
            if luminance(*base) < 0.65 {
                *base = base.lerp_to_gamma(Color::WHITE, 0.85);
            }
        }
    }
    let mut p = Palette::base(false, colors);
    let mut tint = egui::ecolor::Hsva::from(source);
    if tint.s > 0. && colors != Scheme::default() {
        // 白に近いプリセットでも色相を残し、いずれの面でも文字が読める濃さにする。
        tint.s = (tint.s * 4.).clamp(0.45, 1.);
        let min_luminance = [p.window, p.bar, p.header, p.list]
            .into_iter()
            .map(luminance)
            .fold(1.0, f32::min);
        let limit = (min_luminance + 0.05) / 4.6 - 0.05;
        tint.v = (limit / luminance(egui::ecolor::Hsva { v: 1., ..tint }.into())).clamp(0., 1.);
        p.accent = tint.into();
        p.selection = p.accent.gamma_multiply(28. / 255.);
        p.active_tab = p.bar.lerp_to_gamma(p.accent, 0.20);
    }
    p
}

pub(super) fn palette(dark: bool, colors: Scheme) -> Palette {
    if let Some((was_dark, previous, result)) = PALETTE.get()
        && was_dark == dark
        && previous == colors
    {
        return result;
    }
    let result = if high_contrast() {
        system_palette()
    } else if dark {
        Palette::base(true, colors)
    } else {
        light_palette(colors)
    };
    PALETTE.set(Some((dark, colors, result)));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_color_notifications_discard_both_cached_values() {
        for message in [WM_SETTINGCHANGE, WM_THEMECHANGED, WM_SYSCOLORCHANGE] {
            HIGH_CONTRAST.set(Some(false));
            let _ = Palette::themed(false, Scheme::default());
            assert!(!settings_changed(0));
            assert!(PALETTE.get().is_some());
            assert_eq!(HIGH_CONTRAST.get(), Some(false));
            assert!(settings_changed(message));
            assert!(PALETTE.get().is_none());
            assert!(HIGH_CONTRAST.get().is_none());
        }
    }

    #[test]
    fn wpf_palette_follows_system_changes_independently_in_two_windows() -> std::io::Result<()> {
        use crate::{app::Explorer, interop::Shared};
        use egui::{Context, Theme, ThemePreference};
        // Windows の表示設定は参照・変更せず、egui に届く明暗の通知だけを再現する。
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                invalidate();
            }
        }
        let _reset = Reset;
        invalidate();
        HIGH_CONTRAST.set(Some(false));
        let temp = tempfile::tempdir()?;
        let settings = temp.path().join("window_settings.json");
        let local = temp.path().join("preferences-v1.txt");
        std::fs::write(
            &settings,
            serde_json::json!({
                "Theme":"System", "ThemeColorName":"Blue", "ThemeColorCode":"#FFF5CFD4",
                "ThemeSecondaryColorCode":"#FAEDEF", "ThemeThirdColorCode":"#F4DBE4"
            })
            .to_string(),
        )?;
        let mut a = Explorer::create(None);
        a.preferences = Shared::open(temp.path().into()).preferences(&local)?.0;
        let mut b = Explorer::create(None);
        b.preferences.theme = ThemePreference::Light;
        b.preferences.scheme = Scheme::default();
        let (first, second) = (Context::default(), Context::default());
        first.set_theme(a.preferences.theme);
        second.set_theme(b.preferences.theme);
        let draw = |ctx: &Context, app: &Explorer, system: Theme| {
            let input = egui::RawInput {
                system_theme: Some(system),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| super::super::apply_theme(ui, app))
                .textures_delta
                .clear();
            let style = ctx.global_style();
            let p = Palette::themed(ctx.theme() == Theme::Dark, app.preferences.scheme);
            assert_eq!(style.visuals.panel_fill, p.bar);
            assert_eq!(style.visuals.faint_bg_color, p.header);
            assert_eq!(style.visuals.window_fill, p.list);
            assert_eq!(style.visuals.selection.bg_fill, p.active_tab);
            assert_eq!(style.visuals.hyperlink_color, p.accent);
            p
        };
        for os in [Theme::Light, Theme::Dark, Theme::Light] {
            let p = draw(&first, &a, os);
            assert_eq!(first.theme(), os);
            if os == Theme::Light {
                assert_eq!(p.window, Color::from_rgb(245, 207, 212));
                assert_eq!(p.bar, Color::from_rgb(250, 237, 239));
                assert_eq!(p.header, Color::from_rgb(244, 219, 228));
                assert!(p.accent.r() > p.accent.b());
            } else {
                // WPF は暗色表示時のみ固定の背景色を使い、保存済みの 3 色は保持する。
                assert_eq!(p.window, Color::from_gray(30));
                assert_eq!(p.bar, Color::from_rgb(37, 37, 38));
            }
            let q = draw(&second, &b, os);
            assert_eq!(second.theme(), Theme::Light);
            assert_eq!(q.window, Scheme::default().main);
            assert_eq!(first.global_style().visuals.panel_fill, p.bar);
            assert_ne!(p.active_tab, q.active_tab);
        }
        second.set_theme(ThemePreference::Dark);
        let q = draw(&second, &b, Theme::Light);
        assert_eq!(second.theme(), Theme::Dark);
        assert_eq!(q.window, Color::from_gray(30));
        assert_eq!(first.theme(), Theme::Light);
        Ok(())
    }

    #[test]
    fn simulated_high_contrast_uses_readable_windows_colors_on_both_surfaces() {
        for (surface, text) in [(Color::WHITE, Color::BLACK), (Color::BLACK, Color::WHITE)] {
            let p = contrast_palette(surface, text, surface);
            assert_eq!(p.accent, text);
            assert_eq!(p.window, surface);
            assert_eq!(p.stroke, text);
            assert_ne!(p.selection, p.hover);
            assert!(contrast(p.text, p.active_tab) >= 4.5);
            let highlight = Color::from_rgb(60, 120, 182);
            assert_eq!(contrast_palette(surface, text, highlight).accent, highlight);
        }
    }

    #[test]
    fn theme_colors_remain_legible_for_presets_and_dark_custom_surfaces() {
        let custom = Scheme::from_colors(
            Color::from_rgb(0, 12, 40),
            Color::BLACK,
            Color::from_gray(32),
        );
        for &scheme in crate::preferences::colors::COLORS.iter().chain([&custom]) {
            let p = light_palette(scheme);
            for surface in [p.window, p.list, p.bar, p.header] {
                assert!(contrast(p.text, surface) >= 4.5);
                assert!(contrast(p.accent, surface) >= 3.5, "{}", scheme.key);
            }
        }
        let custom_palette = light_palette(custom);
        assert_ne!(custom_palette.bar, custom.bar);
        assert_eq!(custom.bar, Color::BLACK);
    }
}
