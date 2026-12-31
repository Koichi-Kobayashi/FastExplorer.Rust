//! WPFの淡いテーマ色と、文字・選択を読み取るための強調色を分ける。
use super::{Color, Palette, egui};
use crate::preferences::colors::Scheme;
use std::cell::Cell;
use windows::Win32::{
    Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor},
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    },
};

thread_local! {
    static HIGH_CONTRAST: Cell<Option<bool>> = const { Cell::new(None) };
    static PALETTE: Cell<Option<(bool, Scheme, Palette)>> = const { Cell::new(None) };
}

pub(super) fn invalidate() {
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
    let surface = read(COLOR_WINDOW);
    let text = read(COLOR_WINDOWTEXT);
    let highlight = read(COLOR_HIGHLIGHT);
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
