//! 両ペインで共有する設定。ジェスチャーの途中経過だけは個別に持つ。
use super::{Explorer, model::Action, profile::flag};
use gpui::{Context, ScrollDelta, ScrollEvent, px};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct General {
    pub menu: crate::preferences::menu::Favorites,
    pub toolbar_buttons: crate::preferences::toolbar::Toolbar,
    pub legacy: bool,
    pub toggle_blank: bool,
    pub name_only: bool,
    pub after: bool,
    pub explorer_order: bool,
    pub toolbar: bool,
    pub quick: bool,
    pub pc: bool,
    pub recent_folders: usize,
    pub network: bool,
    pub recent: bool,
    pub swipe: bool,
    pub mouse_history: bool,
}
impl Default for General {
    fn default() -> Self {
        Self::load(&Value::Null)
    }
}
impl General {
    pub const MAX_RECENT_FOLDERS: usize = 10;

    pub fn set_recent_folders(&mut self, count: usize) {
        self.recent_folders = count.clamp(1, Self::MAX_RECENT_FOLDERS);
    }

    pub fn explorer_order(d: &Value) -> bool {
        crate::interop::values::enumeration(
            &d["FolderSortMode"],
            &["AlwaysFoldersFirst", "Explorer"],
        ) == Some(1)
    }

    pub fn load(d: &Value) -> Self {
        // 通常版の QuickAccessRecentFoldersMaxCount は旧版由来の文字列や負数も受け付ける。
        let limit = &d["QuickAccessRecentFoldersMaxCount"];
        let recent_folders = limit
            .as_i64()
            .or_else(|| limit.as_str()?.parse().ok())
            .map(|n| n.clamp(1, Self::MAX_RECENT_FOLDERS as i64) as usize)
            .unwrap_or(Self::MAX_RECENT_FOLDERS);
        Self {
            menu: crate::preferences::menu::Favorites::parse(
                &d["ContextMenuFavorites"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            toolbar_buttons: d["GpuiToolbar"]
                .as_str()
                .map(crate::preferences::toolbar::Toolbar::parse)
                .unwrap_or_default(),
            legacy: flag(&d["ShowLegacyContextMenu"], true),
            toggle_blank: flag(&d["IsPaneToggleOnEmptySpaceEnabled"], false),
            // 通常版の full_row は既定で false。共有 JSON のフラグは逆向き。
            name_only: flag(&d["IsRowSelectionFirstColumnOnly"], true),
            after: flag(
                &d["SideTabInsertionPosition"],
                d["SideTabInsertionPosition"]
                    .as_str()
                    .is_some_and(|v| v.eq_ignore_ascii_case("AfterSelected")),
            ),
            explorer_order: Self::explorer_order(d),
            toolbar: flag(&d["IsCommandBarVisible"], true),
            quick: flag(&d["IsQuickAccessWidgetEnabled"], true),
            pc: flag(&d["GpuiShowPc"], true),
            recent_folders,
            network: flag(&d["IsNetworkPlacesWidgetEnabled"], true),
            recent: flag(&d["IsRecentFilesWidgetEnabled"], true),
            swipe: flag(&d["IsTouchpadHistorySwipeEnabled"], false),
            mouse_history: flag(&d["GpuiMouseHistory"], true),
        }
    }
    pub fn save(&self, d: &mut Value) {
        d["ContextMenuFavorites"] = json!(
            self.menu
                .encode()
                .split(',')
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        );
        d["GpuiToolbar"] = json!(self.toolbar_buttons.encode());
        d["ShowLegacyContextMenu"] = json!(self.legacy);
        d["IsPaneToggleOnEmptySpaceEnabled"] = json!(self.toggle_blank);
        d["IsRowSelectionFirstColumnOnly"] = json!(self.name_only);
        d["SideTabInsertionPosition"] = json!(u8::from(self.after));
        d["FolderSortMode"] = json!(u8::from(self.explorer_order));
        d["IsCommandBarVisible"] = json!(self.toolbar);
        d["IsQuickAccessWidgetEnabled"] = json!(self.quick);
        // PC の表示は通常版でも Rust 専用。共通のウィジェット設定とは分けて保存する。
        d["GpuiShowPc"] = json!(self.pc);
        d["QuickAccessRecentFoldersMaxCount"] = json!(self.recent_folders);
        d["IsNetworkPlacesWidgetEnabled"] = json!(self.network);
        d["IsRecentFilesWidgetEnabled"] = json!(self.recent);
        d["IsTouchpadHistorySwipeEnabled"] = json!(self.swipe);
        d["GpuiMouseHistory"] = json!(self.mouse_history);
    }
}
#[derive(Default)]
pub struct Gesture {
    at: Option<Instant>,
    distance: f32,
    moved: bool,
}
impl Gesture {
    fn change(&mut self, x: f32, y: f32, now: Instant) -> Option<Action> {
        if self
            .at
            .is_none_or(|at| now.duration_since(at) > Duration::from_millis(230))
        {
            *self = Self::default();
        }
        self.at = Some(now);
        if self.moved || x.abs() < y.abs() * 2. {
            return None;
        }
        if x.signum() != self.distance.signum() {
            self.distance = 0.;
        }
        self.distance += x;
        if self.distance.abs() < 84. {
            return None;
        }
        self.moved = true;
        Some(if self.distance > 0. {
            Action::Back
        } else {
            Action::Forward
        })
    }
}

impl Explorer {
    pub(super) fn swipe_history(&mut self, e: &ScrollEvent, cx: &mut Context<Self>) -> bool {
        // Windows バックエンドの通常ホイールは Lines、精密タッチパッドは Pixels。
        let ScrollDelta::Pixels(delta) = e.delta else {
            return false;
        };
        if !self.general.swipe
            || e.modifiers.control
            || e.modifiers.shift
            || e.modifiers.alt
            || self.ops.blocks_refresh()
            || self.panels.blocks_refresh()
            || self.packing.modal()
            || delta.x == px(0.)
            || delta.x.abs() < delta.y.abs() * 2.
        {
            return false;
        }
        if let Some(action) = self
            .gesture
            .change(delta.x.into(), delta.y.into(), Instant::now())
        {
            self.go(action, cx);
        }
        cx.stop_propagation();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_defaults_to_name_only_and_preserves_explicit_row_choice() {
        assert!(General::default().name_only);
        for (raw, first) in [
            (Value::Null, true),
            (json!(true), true),
            (json!(false), false),
            (json!(0), false),
            (json!("1"), true),
            (json!("False"), false),
        ] {
            let mut data = json!({"IsRowSelectionFirstColumnOnly": raw});
            let settings = General::load(&data);
            assert_eq!(settings.name_only, first);
            settings.save(&mut data);
            assert_eq!(data["IsRowSelectionFirstColumnOnly"], first);
            assert_eq!(General::load(&data).name_only, first);
        }
    }

    #[test]
    fn sort_order_is_shared_and_defaults_to_folders_first() {
        assert!(!General::default().explorer_order);
        for raw in [json!(1), json!("1"), json!("eXplorer")] {
            let mut data =
                json!({"FolderSortMode": raw, "SideTabInsertionPosition":"AFTERSELECTED"});
            let prefs = General::load(&data);
            assert!(prefs.explorer_order && prefs.after);
            prefs.save(&mut data);
            assert_eq!(data["FolderSortMode"], 1);
        }
        assert!(!General::explorer_order(
            &json!({"FolderSortMode":"future"})
        ));
    }

    #[test]
    fn general_options_use_compatible_keys_and_defaults() {
        let mut value = json!({"SideTabInsertionPosition":"AfterSelected","IsCommandBarVisible":0,"Unknown":42,"KeepRunningInBackground":true});
        let mut prefs = General::load(&value);
        assert!(prefs.mouse_history);
        prefs.mouse_history = false;
        assert!(prefs.after && !prefs.toolbar && !prefs.swipe);
        prefs.save(&mut value);
        assert_eq!(prefs, General::load(&value));
        assert_eq!(value["Unknown"], 42);
        assert_eq!(value["KeepRunningInBackground"], true);
    }
    #[test]
    fn home_settings_match_the_shared_folder_limit_and_keep_history() {
        assert!(General::default().pc);
        for (raw, expected) in [
            (Value::Null, 10),
            (json!("invalid"), 10),
            (json!("3"), 3),
            (json!(-1), 1),
            (json!(42), 10),
        ] {
            let mut data = json!({
                "QuickAccessRecentFoldersMaxCount":raw,
                "QuickAccessRecentFolderPaths":["C:\\A","C:\\B","C:\\C"],
                "GpuiShowPc":false,
            });
            let paths = data["QuickAccessRecentFolderPaths"].clone();
            let mut prefs = General::load(&data);
            assert_eq!(prefs.recent_folders, expected);
            assert!(!prefs.pc);
            prefs.set_recent_folders(usize::MAX);
            assert_eq!(prefs.recent_folders, 10);
            prefs.set_recent_folders(0);
            prefs.save(&mut data);
            assert_eq!(data["QuickAccessRecentFoldersMaxCount"], 1);
            assert_eq!(data["QuickAccessRecentFolderPaths"], paths);
            assert_eq!(General::load(&data), prefs);
        }
    }
    #[test]
    fn only_one_navigation_per_swipe() {
        let t = Instant::now();
        let mut gesture = Gesture::default();
        assert!(gesture.change(22., 60., t).is_none());
        assert!(gesture.change(70., 1., t).is_none());
        assert!(matches!(gesture.change(25., 1., t), Some(Action::Back)));
        assert!(gesture.change(100., 0., t).is_none());
        assert!(matches!(
            gesture.change(-100., 0., t + Duration::from_secs(1)),
            Some(Action::Forward)
        ));
    }
}
