//! 両ペインで共有する設定。ジェスチャーの途中経過だけは個別に持つ。
use super::{
    Explorer,
    model::Action,
    profile::flag,
    view::{Palette, glyph},
};
use crate::language::tr;
use gpui::{Context, Div, ScrollDelta, ScrollEvent, div, prelude::*, px, rgb};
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
    pub toolbar: bool,
    pub quick: bool,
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
    pub fn load(d: &Value) -> Self {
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
            name_only: flag(&d["IsRowSelectionFirstColumnOnly"], false),
            after: flag(
                &d["SideTabInsertionPosition"],
                d["SideTabInsertionPosition"] == "AfterSelected",
            ),
            toolbar: flag(&d["IsCommandBarVisible"], true),
            quick: flag(&d["IsQuickAccessWidgetEnabled"], true),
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
        d["IsCommandBarVisible"] = json!(self.toolbar);
        d["IsQuickAccessWidgetEnabled"] = json!(self.quick);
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
    pub(super) fn general_options(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        type Toggle = fn(&mut General) -> &mut bool;
        let toggles: [(&str, Toggle); 10] = [
            ("戻るボタンでフォルダーの履歴を戻る", |g| {
                &mut g.mouse_history
            }),
            ("タッチパッドで戻る・進む", |g| &mut g.swipe),
            ("サイドバーの余白クリックで開閉", |g| {
                &mut g.toggle_blank
            }),
            ("コマンドバーを表示", |g| &mut g.toolbar),
            ("名前列のみで行を選択", |g| &mut g.name_only),
            ("縦タブを選択中のタブの後ろに追加", |g| {
                &mut g.after
            }),
            ("クイック アクセス", |g| &mut g.quick),
            ("ネットワークの場所", |g| &mut g.network),
            ("最近使用したファイル", |g| &mut g.recent),
            ("Windows の右クリックメニューを利用", |g| {
                &mut g.legacy
            }),
        ];
        let mut root = div().flex_none().flex().flex_col().gap(px(5.));
        for (i, (label, field)) in toggles.into_iter().enumerate() {
            if i == 0 || i == 6 {
                root = root.child(div().mt(px(6.)).child(tr(if i == 0 {
                    "全般"
                } else {
                    "ホーム"
                })));
            }
            let mut snapshot = self.general;
            let on = *field(&mut snapshot);
            root =
                root.child(
                    div()
                        .id(("setting", i))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .px(px(6.))
                        .h(px(29.))
                        .rounded_md()
                        .hover(|s| s.bg(rgb(p.hover)))
                        .child(
                            glyph(if on { "\u{e73a}" } else { "\u{e739}" })
                                .text_color(rgb(if on { p.accent } else { p.sub })),
                        )
                        .child(tr(label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let flag = field(&mut this.general);
                            *flag = !*flag;
                            this.sync_appearance(cx);
                        })),
                );
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
