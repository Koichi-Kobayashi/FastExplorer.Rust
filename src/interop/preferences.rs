use crate::{
    background::Design,
    dates::Format,
    language::Language,
    preferences::{BackgroundRefresh, Density, Preferences, colors::COLORS, menu},
};
use eframe::egui::{Color32, ThemePreference};
use serde_json::{Value, json};

fn hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub fn read(d: &Value, p: &mut Preferences, design: &mut Design) {
    macro_rules! flag {
        ($name:literal,$field:ident,$inverse:expr) => {
            if let Some(v) = d[$name].as_bool() {
                p.$field = v ^ $inverse;
            }
        };
    }
    flag!("KeepRunningInBackground", resident, false);
    flag!("IsTouchpadHistorySwipeEnabled", swipe, false);
    flag!("IsCommandBarVisible", hide_command, true);
    flag!("IsRowSelectionFirstColumnOnly", full_row, true);
    flag!("IsPaneToggleOnEmptySpaceEnabled", toggle_blank, false);
    flag!("ShowLegacyContextMenu", hide_legacy, true);
    flag!("ShowHorizontalGridLines", horizontal_lines, false);
    flag!("ShowVerticalGridLines", vertical_lines, false);
    flag!("IsNetworkPlacesWidgetEnabled", hide_network, true);
    flag!("IsQuickAccessWidgetEnabled", hide_quick, true);
    flag!("IsRecentFilesWidgetEnabled", hide_recent, true);
    if let Some(s) = d["LanguageCode"].as_str() {
        p.language = Language::parse(s);
    }
    if let Some(s) = d["Theme"].as_str() {
        p.theme = match s {
            "Light" => ThemePreference::Light,
            "Dark" => ThemePreference::Dark,
            _ => ThemePreference::System,
        }
    }
    if let Some(s) = COLORS.iter().find(|s| {
        d["ThemeColorName"] == s.name
            || d["ThemeColorName"] == s.key
            || d["ThemeColorCode"] == hex(s.main)
    }) {
        p.scheme = *s;
    }
    if let Some(v) = d["DisplayDensity"].as_str() {
        p.density = if v.eq_ignore_ascii_case("Compact") {
            Density::Compact
        } else if v.eq_ignore_ascii_case("Comfortable") {
            Density::Comfortable
        } else {
            Density::Standard
        };
    } else if let Some(v) = d["DisplayDensity"].as_u64() {
        p.density = match v {
            0 => Density::Compact,
            2 => Density::Comfortable,
            _ => Density::Standard,
        }
    }
    if let Some(v) = d["BackgroundTabRefreshMode"].as_u64() {
        p.refresh.mode = match v {
            0 => BackgroundRefresh::AlwaysUpdate,
            2 => BackgroundRefresh::AlwaysPause,
            _ => BackgroundRefresh::WhenManyTabs,
        }
    }
    if let Some(v) = d["BackgroundTabRefreshThreshold"].as_u64() {
        p.refresh.threshold = v.clamp(2, 100) as usize;
    }
    if let Some(v) = d["DateFormat"].as_u64() {
        p.dates = match v {
            1 => Format::System,
            2 => Format::Universal,
            _ => Format::App,
        }
    }
    if let Some(v) = d["SideTabInsertionPosition"].as_u64() {
        p.after_selected = v == 1
    }
    if let Some(v) = d["FolderSortMode"].as_u64() {
        p.explorer_order = v == 1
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
        "KeepRunningInBackground":p.resident,"IsTouchpadHistorySwipeEnabled":p.swipe,
        "IsCommandBarVisible":!p.hide_command,"IsRowSelectionFirstColumnOnly":!p.full_row,
        "IsPaneToggleOnEmptySpaceEnabled":p.toggle_blank,"ShowLegacyContextMenu":!p.hide_legacy,
        "ShowHorizontalGridLines":p.horizontal_lines,"ShowVerticalGridLines":p.vertical_lines,
        "IsNetworkPlacesWidgetEnabled":!p.hide_network,"IsQuickAccessWidgetEnabled":!p.hide_quick,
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
    for (key, value) in new.as_object().into_iter().flatten() {
        if old.get(key) == Some(value) {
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
