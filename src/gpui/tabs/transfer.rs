//! 同一プロセスではページを複製する。別プロセスには一つのタブだけを渡し、
//! どちらの方法でも相手が受け取ったことを確認してから元タブを閉じる。
mod drag;
pub(super) mod guide;
mod packet;
mod pane;
pub(super) mod peer;
pub(super) mod remote;
pub(super) mod slot;

use super::{Explorer, Group, Page, TabUi, index};
use crate::{
    gui::{columns::Columns, model::Action, profile::Saved, startup_error, window_options},
    language::{current, fill},
};
use gpui::{Context, Window, WindowOptions, prelude::*};
use std::{path::PathBuf, time::Instant};

impl Page {
    fn offset_y(&self) -> f32 {
        if self.restore_y > 0. {
            self.restore_y
        } else {
            (-f32::from(self.scroll.0.borrow().base_handle.offset().y)).max(0.)
        }
    }

    pub(in crate::gui) fn duplicate(&self, id: u64) -> Self {
        let mut copy = Self {
            tab: self.tab.duplicate(id),
            list_style: self.list_style.duplicate(),
            scroll: gpui::UniformListScrollHandle::new(),
            restore_y: self.offset_y(),
        };
        if !copy.tab.needs_load() {
            copy.restore_scroll();
        }
        copy
    }

    pub(in crate::gui) fn can_move(&self) -> bool {
        !self.tab.locked && !self.tab.loading && self.tab.error.is_none()
    }

    fn isolated_pane(&self, tabs: &TabUi) -> Saved {
        let mut page = self.duplicate(1);
        let mut groups = Default::default();
        if let Some((id, group)) = group(self, tabs) {
            groups = [(id, group.clone())].into();
        } else {
            page.tab.group = None;
        }
        Saved {
            pages: vec![page],
            active: 0,
            groups,
        }
    }
}

fn group<'a>(page: &Page, tabs: &'a TabUi) -> Option<(u64, &'a Group)> {
    let id = page.tab.group?;
    Some((id, tabs.groups.get(&id)?))
}

// open_window の完了直後、同じ UI スレッド上で受領先を再確認してから元を閉じる。
// 待ち時間にタブを閉じたり、並べ替えたり、内容を変更した場合は添字だけを信用しない。
fn acknowledged(
    source: &Page,
    source_ui: &TabUi,
    target: &Page,
    target_ui: &TabUi,
    offset: f32,
) -> bool {
    source.can_move()
        && target.tab.id == 1
        && source.tab.matches_copy(&target.tab)
        && source.offset_y() == offset
        && source.list_style.to_json() == target.list_style.to_json()
        && group(source, source_ui) == group(target, target_ui)
}

impl Explorer {
    pub(in crate::gui) fn open_window(&mut self, i: usize, cx: &mut Context<Self>) {
        self.transfer_window(i, false, cx);
    }

    pub(super) fn transfer_window(&mut self, i: usize, moving: bool, cx: &mut Context<Self>) {
        self.open_transferred_tab(i, moving, window_options(), cx);
    }

    fn open_transferred_tab(
        &mut self,
        i: usize,
        moving: bool,
        placement: WindowOptions,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.pages.get(i) else {
            return;
        };
        if source.tab.loading || (moving && !source.can_move()) {
            return;
        }
        let original = moving.then(|| (source.tab.id, source.offset_y()));
        self.open_pane_window(source.isolated_pane(&self.tab_ui), original, placement, cx);
    }

    pub(in crate::gui) fn open_folder_window(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // 行から開いたフォルダーには、親タブのロック・グループ・選択を引き継がない。
        self.open_pane_window(Saved::new(path), None, window_options(), cx);
    }

    fn open_pane_window(
        &mut self,
        pane: Saved,
        original: Option<(u64, f32)>,
        placement: WindowOptions,
        cx: &mut Context<Self>,
    ) {
        if self.any_pane_blocked(cx)
            || self.editing
            || self.dialog_open()
            || self.special.applying()
        {
            return;
        }
        let selected = self.tab().id;
        let owner = self.window;
        // 親や途中のウィンドウが先に閉じても、共有データの保存は最後の窓まで待つ。
        let workspace = self.workspace.clone();
        let background = self.background.clone();
        let general = self.general;
        let scheme = self.scheme;
        let dark = self.dark;
        let vertical = self.vertical;
        let sidebar = self.sidebar;
        let sidebar_width = self.layout.sidebar_width;
        let tab_width = self.layout.tab_width;
        let ratio = self.layout.ratio;
        let columns = self.columns.to_json();
        let options = self.columns.options;
        let opening = cx.open_window(placement, move |window, cx| {
            cx.new(|cx| {
                let mut child = Self::new(pane, Instant::now(), false, workspace, window, cx);
                child.background = background;
                child.general = general;
                child.scheme = scheme;
                child.dark = dark;
                child.vertical = vertical;
                child.sidebar = sidebar;
                child.layout.sidebar_width = sidebar_width;
                child.layout.tab_width = tab_width;
                child.layout.ratio = ratio;
                child.columns = Columns::from_json(&columns);
                child.columns.options = options;
                child.profile.data = serde_json::json!({
                    "LanguageCode": current().code(),
                    "RightSideTabWidth": tab_width,
                    "RightPaneGPUIColumns": columns,
                });
                child.install_window(window, cx);
                // 未読タブも、受領確認までは元の条件と同じ状態にしておく。
                child
            })
        });
        cx.spawn(async move |this, cx| {
            let new_window = match opening.await {
                Ok(handle) => handle,
                Err(error) => {
                    startup_error(fill("新しいウィンドウで開けませんでした（{0}）", error));
                    return;
                }
            };
            if let Some((id, offset)) = original {
                let _ = owner.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |app, cx| {
                        let Some(i) = index(&app.pages, id) else {
                            return;
                        };
                        if app.any_pane_blocked(cx)
                            || app.editing
                            || app.dialog_open()
                            || app.special.applying()
                            || app.tab_ui.popup.is_some()
                            || app.tab().id != selected
                        {
                            return;
                        }
                        let accepted = new_window.read(cx).is_ok_and(|child| {
                            child.pages.len() == 1
                                && !child.layout.shown
                                && !child.any_pane_blocked(cx)
                                && acknowledged(
                                    &app.pages[i],
                                    &app.tab_ui,
                                    &child.pages[0],
                                    &child.tab_ui,
                                    offset,
                                )
                        });
                        if accepted {
                            app.finish_tab_move(i, window, cx);
                        }
                    });
                });
            }
            let _ = new_window.update(cx, |child, _, cx| {
                if child.tab().needs_load() {
                    child.go(Action::Refresh, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::gui) fn finish_tab_move(
        &mut self,
        i: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pages.len() > 1 {
            self.close(i, window, cx);
        } else {
            // セッションを保存する最後のウィンドウは残し、移動したタブも閉じた履歴から戻せる。
            let home = Page::new(self.next_id, PathBuf::new());
            let old = std::mem::replace(&mut self.pages[0], home);
            self.tab_ui.remember(old, 0, self.next_id);
            self.next_id += 1;
            self.normalize_pages();
            self.activate(0, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gui::columns::TabStyle, sections::By};
    use fast_explorer::entries::Column;
    use serde_json::json;

    fn source() -> (Page, TabUi) {
        let mut page = Page::new(17, r"C:\work".into());
        page.tab.history.visit("tag:品質".into());
        page.tab.filter = "資料😀".into();
        page.tab.group = Some(8);
        page.tab.sort.column = Column::Modified;
        page.tab.sort.descending = true;
        page.tab.by = Some(By::Kind);
        page.tab.show_hidden = true;
        page.list_style = TabStyle::from_json(&json!({"Mode":"Medium", "Zoom":145}), &json!({}));
        page.tab.details = page.list_style.details();
        page.restore_y = 314.25;
        let mut tabs = TabUi::new(17);
        tabs.groups.insert(
            8,
            Group {
                name: "仕事".into(),
                color: [15, 45, 70],
                expanded: true,
            },
        );
        tabs.groups.insert(9, Group::default());
        (page, tabs)
    }

    #[test]
    fn only_the_selected_tab_and_its_group_are_copied_into_the_new_window() {
        let (mut source, tabs) = source();
        source.tab.locked = true;
        let saved = source.isolated_pane(&tabs);
        assert_eq!(saved.active, 0);
        assert_eq!(saved.pages.len(), 1);
        assert_eq!(saved.groups.len(), 1);
        assert_eq!(saved.groups.get(&8), tabs.groups.get(&8));
        let copy = &saved.pages[0];
        assert_eq!(copy.tab.id, 1);
        assert!(copy.tab.locked);
        assert!(!copy.can_move());
        assert_eq!(copy.tab.path().to_str(), Some("tag:品質"));
        assert_eq!(copy.tab.history.back().unwrap().to_str(), Some(r"C:\work"));
        assert_eq!(copy.tab.filter, "資料😀");
        assert!(copy.tab.show_hidden);
        assert_eq!(copy.tab.by, Some(By::Kind));
        assert_eq!(copy.tab.sort, source.tab.sort);
        assert_eq!(copy.offset_y(), 314.25);
        assert_eq!(copy.list_style.to_json(), source.list_style.to_json());
        assert_ne!(copy.list_style.to_json(), TabStyle::default().to_json());
        source.restore_y = 0.;
        assert_eq!(copy.offset_y(), 314.25);
    }

    #[test]
    fn changed_source_or_destination_never_closes_the_original_tab() {
        let (mut source, tabs) = source();
        let mut saved = source.isolated_pane(&tabs);
        let mut destination = TabUi::new(1);
        destination.groups = saved.groups;
        let copy = &mut saved.pages[0];
        let accepted = |a: &Page, b: &Page| acknowledged(a, &tabs, b, &destination, 314.25);
        assert!(accepted(&source, copy));
        source.tab.locked = true;
        assert!(!accepted(&source, copy));
        source.tab.locked = false;
        source.tab.loading = true;
        assert!(!accepted(&source, copy));
        source.tab.loading = false;
        copy.tab.filter.clear();
        assert!(!accepted(&source, copy));
        copy.tab.filter = source.tab.filter.clone();
        copy.tab.id = 2;
        assert!(!accepted(&source, copy));
        copy.tab.id = 1;
        source.tab.history.visit("tag:後".into());
        assert!(!accepted(&source, copy));
    }

    #[test]
    fn inactive_saved_folder_retains_pending_scroll_and_loads_independently() {
        let mut source = Page::new(21, r"C:\書類".into());
        source.restore_y = 711.;
        let saved = source.isolated_pane(&TabUi::new(21));
        let mut child = saved.pages.into_iter().next().unwrap();
        assert!(child.tab.needs_load());
        assert_eq!(child.restore_y, 711.);
        let _job = child.tab.request(Action::Refresh).unwrap();
        assert!(child.tab.loading);
        assert!(!source.tab.loading);
        assert!(source.tab.needs_load());
    }
}
