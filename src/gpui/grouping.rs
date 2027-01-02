//! タブグループとは別に、一覧をファイル名・種類・更新日時でまとめる。
//! 見出しは uniform_list の行として扱い、ファイル操作には項目の行番号だけを渡す。
use super::{
    Explorer,
    columns::{Mode, TabStyle},
    model::{Action, Tab},
    view::{Palette, glyph},
};
use crate::{language::tr, sections::By};
use gpui::{
    Context, Div, KeyDownEvent, MouseButton, ScrollStrategy, Stateful, div, prelude::*, px, rgb,
};
use serde_json::Value;

pub(super) const CHOICES: [(By, &str); 4] = [
    (By::None, "なし"),
    (By::Name, "名前"),
    (By::Kind, "種類"),
    (By::Date, "更新日時"),
];

// 見出し行の番号は開閉のたびに変わる。非同期処理後も同じ見出しだけを選択する。
pub(super) struct HeaderFocus {
    label: String,
    select_on_open: bool,
}

impl Tab {
    pub(super) fn header_focused(&self, label: &str) -> bool {
        self.header
            .as_ref()
            .is_some_and(|focus| focus.label == label)
    }

    pub(super) fn restore_header(&mut self, mut focus: HeaderFocus) {
        let Some(index) = self.sections().iter().position(|s| s.label == focus.label) else {
            return;
        };
        if std::mem::take(&mut focus.select_on_open) {
            self.select_section(index);
        }
        self.header = Some(focus);
    }

    // 戻り値はスクロール先の見出し行と、必要な場合だけ実行する開閉ジョブ。
    pub(super) fn move_header(&mut self, key: &str) -> Option<(usize, Option<Action>)> {
        let groups = self.sections();
        if self.loading || groups.is_empty() || (key == "enter" && self.header.is_none()) {
            return None;
        }
        let current = if let Some(focus) = &self.header {
            groups.iter().position(|s| s.label == focus.label)?
        } else {
            self.cursor.map_or(0, |row| {
                groups.partition_point(|s| s.start <= row).saturating_sub(1)
            })
        };
        let index = match key {
            "up" => current.saturating_sub(1),
            "down" => (current + 1).min(groups.len() - 1),
            "left" | "right" | "enter" => current,
            _ => return None,
        };
        let group = &groups[index];
        let row = group.row;
        let toggle = match key {
            "left" => !group.folded,
            "right" | "enter" => group.folded,
            _ => false,
        };
        let focus = HeaderFocus {
            label: group.label.clone(),
            select_on_open: key == "enter",
        };
        self.row_focus = false;
        if toggle {
            let action = Action::Fold(focus.label.clone());
            self.header = Some(focus);
            Some((row, Some(action)))
        } else {
            self.restore_header(focus);
            Some((row, None))
        }
    }
}

// 未指定の場合だけダウンロードを日付でまとめる。「なし」を選んだタブは再起動後もそのまま。
pub(super) fn read(tab: &mut Tab, value: &Value, style: &TabStyle) {
    tab.details = style.details();
    tab.by = match value.as_str() {
        Some("name") => Some(By::Name),
        Some("kind") => Some(By::Kind),
        Some("date") => Some(By::Date),
        Some("none") => Some(By::None),
        _ => None,
    };
}

pub(super) fn write(by: Option<By>) -> &'static str {
    match by {
        Some(By::Name) => "name",
        Some(By::Kind) => "kind",
        Some(By::Date) => "date",
        Some(By::None) => "none",
        None => "auto",
    }
}

impl Explorer {
    pub(super) fn section_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if !m.control
            || !m.shift
            || m.alt
            || m.platform
            || !matches!(key, "up" | "down" | "left" | "right" | "enter")
            || self.columns.mode() != Mode::Details
        {
            return false;
        }
        let page = &mut self.pages[self.active];
        if let Some((line, action)) = page.tab.move_header(key) {
            page.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
            if let Some(action) = action {
                self.go(action, cx);
            }
            cx.notify();
        }
        true
    }

    pub(super) fn toggle_icons(&mut self, cx: &mut Context<Self>) {
        self.columns.toggle_icons();
        self.apply_display_mode(cx);
    }

    pub(super) fn display_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.columns.switch_mode(mode);
        self.apply_display_mode(cx);
    }

    fn apply_display_mode(&mut self, cx: &mut Context<Self>) {
        let tab = &mut self.pages[self.active].tab;
        tab.details = self.columns.mode() == Mode::Details;
        if !tab.details && (tab.grouped_by() != By::None || tab.loading) {
            // タイル内に見出しを混在させない。畳んでいた項目も再度表示する。
            self.go(Action::Group(By::None), cx);
        }
        cx.notify();
    }

    pub(super) fn group_by(&mut self, by: By, cx: &mut Context<Self>) {
        if by != By::None {
            self.display_mode(Mode::Details, cx);
        }
        self.go(Action::Group(by), cx);
    }

    pub(super) fn section_header(
        &self,
        index: usize,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let item = &self.tab().sections()[index];
        let tab_id = self.tab().id;
        let label = item.label.clone();
        let title = format!("{} ({})", tr(&label), item.count);
        // 分割ペインで列全体が収まらなくても見出しと「すべて選択」は表示範囲内に置く。
        let scroll = &self.columns.horizontal;
        let max = scroll.max_offset().x.max(px(0.));
        let left = (-scroll.offset().x).clamp(px(0.), max);
        div()
            .id(("section", index))
            .role(gpui::Role::Button)
            .aria_label(title.clone())
            .aria_expanded(!item.folded)
            .flex()
            .items_center()
            .h(px(self.columns.row_height()))
            .w_full()
            .pl(px(8.) + left)
            .pr(px(8.) + max - left)
            .gap(px(8.))
            .text_size(px(self.columns.font_size()))
            .text_color(rgb(p.accent))
            .bg(rgb(p.bar))
            .hover(|s| s.bg(rgb(p.hover)))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                glyph(if item.folded { "\u{e76c}" } else { "\u{e70d}" })
                    .text_size(px(11.))
                    .text_color(rgb(p.text)),
            )
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when(self.tab().header_focused(&label), |d| {
                d.child(super::list_keys::focus_outline(p))
            })
            .when(!item.folded, |d| {
                let label = label.clone();
                d.child(
                    div()
                        .id(("select-section", index))
                        .role(gpui::Role::Button)
                        .aria_label(tr("すべて選択"))
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .hover(|s| s.underline())
                        .child(tr("すべて選択"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            if this.current_section(tab_id, index, &label) {
                                this.focus_list(window, cx);
                                this.pages[this.active].tab.select_section(index);
                                cx.notify();
                            }
                        })),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if this.current_section(tab_id, index, &label) {
                    this.focus_list(window, cx);
                    this.pages[this.active].tab.header = None;
                    this.go(Action::Fold(label.clone()), cx);
                }
            }))
    }

    fn current_section(&self, tab_id: u64, index: usize, label: &str) -> bool {
        let tab = self.tab();
        tab.id == tab_id
            && !tab.loading
            && tab.sections().get(index).is_some_and(|s| s.label == label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouping_round_trip_distinguishes_disabled_from_automatic() {
        let mut tab = Tab::new(1, Default::default());
        for by in [
            None,
            Some(By::None),
            Some(By::Date),
            Some(By::Kind),
            Some(By::Name),
        ] {
            read(&mut tab, &Value::from(write(by)), &TabStyle::default());
            assert_eq!(tab.by, by);
            assert!(tab.details);
        }
        let style = TabStyle::from_json(&serde_json::json!({"Mode":"Medium"}), &Value::Null);
        read(&mut tab, &Value::Null, &style);
        assert_eq!(tab.by, None);
        assert!(!tab.details);
    }
}
