use crate::{
    background::Design,
    dates::Format,
    language::Language,
    preferences::{
        BackgroundRefresh, Density, Preferences,
        colors::{COLORS, Scheme},
        menu,
    },
};
use eframe::egui::{Color32, ThemePreference};
use serde_json::{Value, json};

fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn read(d: &Value, p: &mut Preferences, design: &mut Design) {
    macro_rules! flag {
        ($name:literal,$field:ident,$inverse:expr) => {
            if let Some(v) = super::boolean(&d[$name]) {
                p.$field = v ^ $inverse;
            }
        };
    }
    // WPF専用の KeepRunningInBackground は読み込まず、保存差分にも含めない。
    flag!("IsTouchpadHistorySwipeEnabled", swipe, false);
    flag!("IsCommandBarVisible", show_command, false);
    flag!("IsRowSelectionFirstColumnOnly", full_row, true);
    flag!("IsPaneToggleOnEmptySpaceEnabled", toggle_blank, false);
    flag!("ShowLegacyContextMenu", hide_legacy, true);
    flag!("ShowHorizontalGridLines", horizontal_lines, false);
    flag!("ShowVerticalGridLines", vertical_lines, false);
    flag!("IsNetworkPlacesWidgetEnabled", hide_network, true);
    flag!("IsQuickAccessWidgetEnabled", hide_quick, true);
    if let Some(limit) = super::quick_access::limit(d) {
        p.recent_folders = limit;
    }
    flag!("IsRecentFilesWidgetEnabled", hide_recent, true);
    if let Some(s) = d["LanguageCode"].as_str().filter(|s| !s.trim().is_empty()) {
        p.language = Language::shared(s);
    }
    if let Some(s) = d["Theme"].as_str() {
        p.theme = match s {
            "Light" => ThemePreference::Light,
            "Dark" => ThemePreference::Dark,
            _ => ThemePreference::System,
        }
    }
    let color = |key: &str| d[key].as_str().and_then(Scheme::rgb_code);
    let main = color("ThemeColorCode");
    let named = COLORS
        .iter()
        .find(|s| d["ThemeColorName"] == s.name || d["ThemeColorName"] == s.key);
    let preset = COLORS
        .iter()
        .find(|s| Some(s.main) == main)
        .or(named)
        .copied()
        .unwrap_or(p.scheme);
    let primary = main.unwrap_or(preset.main);
    let secondary = color("ThemeSecondaryColorCode").unwrap_or(preset.bar);
    let third = color("ThemeThirdColorCode").unwrap_or_else(|| {
        if primary == preset.main {
            preset.secondary
        } else {
            // WPF の ThemeColor.CalculateLightColor と同じ白70%の補完。
            let light = |channel: u8| ((u16::from(channel) * 3 + 255 * 7) / 10) as u8;
            Color32::from_rgb(light(primary.r()), light(primary.g()), light(primary.b()))
        }
    });
    if named.is_some()
        || main.is_some()
        || d.get("ThemeSecondaryColorCode").is_some()
        || d.get("ThemeThirdColorCode").is_some()
    {
        p.scheme = Scheme::from_colors(primary, secondary, third);
    }
    let enumeration = |key: &str, names: &[&str]| {
        super::unsigned(&d[key]).or_else(|| {
            let name = d[key].as_str()?;
            names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
                .map(|i| i as u64)
        })
    };
    if let Some(v) = enumeration("DisplayDensity", &["Compact", "Standard", "Comfortable"]) {
        p.density = match v {
            0 => Density::Compact,
            2 => Density::Comfortable,
            _ => Density::Standard,
        };
    }
    if let Some(v) = enumeration(
        "BackgroundTabRefreshMode",
        &["AlwaysUpdate", "WhenManyTabs", "AlwaysPause"],
    ) {
        p.refresh.mode = match v {
            0 => BackgroundRefresh::AlwaysUpdate,
            2 => BackgroundRefresh::AlwaysPause,
            _ => BackgroundRefresh::WhenManyTabs,
        };
    }
    if let Some(v) = super::unsigned(&d["BackgroundTabRefreshThreshold"]) {
        p.refresh.threshold = v.clamp(2, 100) as usize;
    }
    if let Some(v) = enumeration("DateFormat", &["App", "System", "Universal"]) {
        p.dates = match v {
            1 => Format::System,
            2 => Format::Universal,
            _ => Format::App,
        };
    }
    if let Some(v) = enumeration("SideTabInsertionPosition", &["End", "AfterSelected"]) {
        p.after_selected = v == 1;
    }
    if let Some(v) = enumeration("FolderSortMode", &["AlwaysFoldersFirst", "Explorer"]) {
        p.explorer_order = v == 1;
    }
    if let Some(list) = d["ContextMenuFavorites"].as_array() {
        p.menu = menu::Favorites::parse(
            &list
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    design.read_shared(d);
}

// Rust専用の種類はこの一覧に加えない。差分は変換前後の同じ表現どうしで比較する。
pub fn snapshot(p: &Preferences, design: &Design) -> Value {
    let mut d = json!({
        "Theme":format!("{:?}",p.theme),"LanguageCode":p.language.code(),
        "ThemeColorName":p.scheme.name,"ThemeColorCode":hex(p.scheme.main),
        "ThemeSecondaryColorCode":hex(p.scheme.bar),"ThemeThirdColorCode":hex(p.scheme.secondary),
        "IsTouchpadHistorySwipeEnabled":p.swipe,
        "IsCommandBarVisible":p.show_command,"IsRowSelectionFirstColumnOnly":!p.full_row,
        "IsPaneToggleOnEmptySpaceEnabled":p.toggle_blank,"ShowLegacyContextMenu":!p.hide_legacy,
        "ShowHorizontalGridLines":p.horizontal_lines,"ShowVerticalGridLines":p.vertical_lines,
        "IsNetworkPlacesWidgetEnabled":!p.hide_network,"IsQuickAccessWidgetEnabled":!p.hide_quick,
        "QuickAccessRecentFoldersMaxCount":p.recent_folders.get(),
        "IsRecentFilesWidgetEnabled":!p.hide_recent,
        "DisplayDensity":format!("{:?}",p.density),"BackgroundTabRefreshMode":p.refresh.mode as u8,
        "BackgroundTabRefreshThreshold":p.refresh.threshold,"DateFormat":p.dates as u8,
        "SideTabInsertionPosition":u8::from(p.after_selected),"FolderSortMode":u8::from(p.explorer_order),
        "ContextMenuFavorites":p.menu.encode().split(',').filter(|s|!s.is_empty()).collect::<Vec<_>>()
    });
    design.write_shared(&mut d);
    d
}

pub fn merge(d: &mut Value, old: &Value, new: &Value) {
    // WPF の SharedPersistence と同じ単位で保存する。別窓の配色と一部の色が
    // 共通でも、プリセット名と 3 色が別々の窓から混ざらないようにする。
    const PALETTE: [&str; 4] = [
        "ThemeColorName",
        "ThemeColorCode",
        "ThemeSecondaryColorCode",
        "ThemeThirdColorCode",
    ];
    let palette_changed = PALETTE.iter().any(|key| old.get(*key) != new.get(*key));
    for (key, value) in new.as_object().into_iter().flatten() {
        if old.get(key) == Some(value) && !(palette_changed && PALETTE.contains(&key.as_str())) {
            continue;
        }
        if key == "ContextMenuFavorites" {
            let mut entries = value.as_array().cloned().unwrap_or_default();
            for entry in d[key].as_array().into_iter().flatten() {
                if !old[key]
                    .as_array()
                    .is_some_and(|known| known.contains(entry))
                    && !entries.contains(entry)
                {
                    entries.push(entry.clone());
                }
            }
            d[key] = Value::Array(entries);
        } else {
            d[key] = value.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wpf_background_flag_survives_save_reset_and_concurrent_changes() -> std::io::Result<()> {
        use crate::interop::Shared;
        use std::fs;
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("window_settings.json");
        let local = temp.path().join("preferences-v1.txt");
        let key = "KeepRunningInBackground";
        for flag in [
            None,
            Some(json!(true)),
            Some(json!(false)),
            Some(json!(null)),
            Some(json!("future")),
        ] {
            let mut original = json!({});
            if let Some(value) = &flag {
                original[key] = value.clone();
            }
            fs::write(&path, original.to_string())?;
            let mut shared = Shared::open(temp.path().into());
            let (mut prefs, design) = shared.preferences(&local)?;
            assert_eq!(prefs, Preferences::read(&local)?.0);
            assert!(snapshot(&prefs, &design).get(key).is_none());
            prefs.swipe = true;
            shared.save_preferences(&prefs, &design)?;
            let saved: Value = serde_json::from_slice(&fs::read(&path)?)?;
            assert_eq!(saved.get(key), flag.as_ref());
            assert_eq!(saved["IsTouchpadHistorySwipeEnabled"], true);
            shared.save_preferences(&Preferences::default(), &Design::default())?;
            let mut reset: Value = serde_json::from_slice(&fs::read(&path)?)?;
            assert_eq!(reset.get(key), flag.as_ref());
            assert_eq!(reset["IsTouchpadHistorySwipeEnabled"], false);

            // 起動後にWPF版で切り替えた場合も、古い値で上書きしない。
            reset[key] = json!(flag != Some(json!(true)));
            fs::write(&path, reset.to_string())?;
            shared.save_preferences(&prefs, &design)?;
            let latest: Value = serde_json::from_slice(&fs::read(&path)?)?;
            assert_eq!(latest.get(key), reset.get(key));
            assert_eq!(latest["IsTouchpadHistorySwipeEnabled"], true);
        }
        Ok(())
    }

    #[test]
    fn windows_save_palette_as_a_unit_without_overwriting_a_peers_theme() -> std::io::Result<()> {
        use crate::interop::Shared;
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("window_settings.json");
        let local = temp.path().join("preferences-v1.txt");
        // Gray と Overcast は副色と第三色を共有している。
        let original = json!({
            "Theme": "System", "ThemeColorName": "Gray", "ThemeColorCode": "#E2E1E1",
            "ThemeSecondaryColorCode": "#F6F6F6", "ThemeThirdColorCode": "#F0F0F0",
            "Future": 42
        });
        std::fs::write(&path, original.to_string())?;
        let mut first = Shared::open(temp.path().into());
        let mut second = Shared::open(temp.path().into());
        let (mut a, design) = first.preferences(&local)?;
        let (mut b, _) = second.preferences(&local)?;
        assert_eq!(b.scheme.key, "Gray");
        a.theme = ThemePreference::Dark;
        a.scheme = Scheme::default();
        first.save_preferences(&a, &design)?;
        b.scheme = *COLORS.iter().find(|s| s.key == "Overcast").unwrap();
        second.save_preferences(&b, &design)?;
        // 先に起動した窓が配色に無関係の項目だけを変更しても、後の選択を残す。
        a.horizontal_lines = !a.horizontal_lines;
        first.save_preferences(&a, &design)?;
        let (loaded, _) = Shared::open(temp.path().into()).preferences(&local)?;
        assert_eq!(loaded.theme, ThemePreference::Dark);
        assert_eq!(loaded.scheme, b.scheme);
        assert_eq!(loaded.horizontal_lines, a.horizontal_lines);
        let result: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        assert_eq!(result["ThemeColorName"], b.scheme.name);
        assert_eq!(result["Future"], 42);
        Ok(())
    }

    #[test]
    fn wpf_first_column_only_keeps_the_same_selection_area_on_round_trip() {
        for first in [false, true] {
            let mut p = Preferences::default();
            let mut design = Design::default();
            let d = json!({"IsRowSelectionFirstColumnOnly": first});
            read(&d, &mut p, &mut design);
            assert_eq!(p.full_row, !first);
            assert_eq!(
                snapshot(&p, &design)["IsRowSelectionFirstColumnOnly"],
                first
            );
        }
    }

    #[test]
    fn custom_palette_and_fractional_opacity_survive_an_unrelated_save() -> std::io::Result<()> {
        use crate::interop::Shared;
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("window_settings.json");
        let local = temp.path().join("preferences-v1.txt");
        let original = json!({
            "ThemeColorName":"Blue",
            "ThemeColorCode":"#FFcaE2F4",
            "ThemeSecondaryColorCode":"#a1B2c3",
            "ThemeThirdColorCode":"#c0ffee",
            "BackgroundImageOpacity":0.125,
            "Unknown":{"keep":true}
        });
        std::fs::write(&path, original.to_string())?;
        let mut shared = Shared::open(temp.path().to_owned());
        let (mut prefs, design) = shared.preferences(&local)?;
        assert_eq!(hex(prefs.scheme.main), "#CAE2F4");
        assert_eq!(hex(prefs.scheme.bar), "#A1B2C3");
        assert_eq!(hex(prefs.scheme.secondary), "#C0FFEE");
        assert!(prefs.scheme.custom());
        assert_eq!(snapshot(&prefs, &design)["BackgroundImageOpacity"], 0.125);
        prefs.horizontal_lines = !prefs.horizontal_lines;
        shared.save_preferences(&prefs, &design)?;
        let result: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        for (key, value) in original.as_object().unwrap() {
            assert_eq!(&result[key], value);
        }
        prefs.scheme = COLORS[2];
        shared.save_preferences(&prefs, &design)?;
        assert_eq!(shared.preferences(&local)?.0.scheme, COLORS[2]);
        Ok(())
    }

    #[test]
    fn custom_theme_defaults_and_invalid_color_components_are_independent() {
        let mut prefs = Preferences::default();
        let mut design = Design::default();
        read(
            &json!({"ThemeColorCode":"#000000", "ThemeThirdColorCode":"#00ZZ99", "ThemeSecondaryColorCode":"#ffaabbee"}),
            &mut prefs,
            &mut design,
        );
        assert_eq!(prefs.scheme.main, Color32::BLACK);
        assert_eq!(prefs.scheme.secondary, Color32::from_gray(178));
        assert_eq!(hex(prefs.scheme.bar), "#AABBEE");
        assert!(Scheme::rgb_code("#00AA7733").is_none());
        assert!(Scheme::rgb_code("#aあbb").is_none());
        read(&json!({"ThemeColorName":"Blue"}), &mut prefs, &mut design);
        assert_eq!(prefs.scheme, Scheme::default());
    }
}
