//! 左右を別の Entity とし、片側の再読み込みがもう片側の入力・選択を奪わないようにする。
use super::{Explorer, Page, model::Action, profile::Saved, view::Palette};
use gpui::{
    Context, Div, Entity, EventEmitter, MouseButton, MouseDownEvent, MouseMoveEvent, Window,
    WindowBounds, div, prelude::*, px, relative, rgb,
};
use std::{collections::HashSet, path::PathBuf, time::Instant};

#[cfg(test)]
mod history_test;

pub(super) enum Event {
    Command(String),
    Settings,
    Focus,
    FocusLeft,
    Hide,
    Close,
    Send(u64, bool),
    Replayed(HashSet<PathBuf>),
    Sync,
}
impl EventEmitter<Event> for Explorer {}
#[derive(Default)]
pub struct Layout {
    pub secondary: bool,
    pub right: Option<Entity<Explorer>>,
    pub shown: bool,
    pub right_active: bool,
    pub ratio: f32,
    pub sidebar_width: f32,
    pub tab_width: f32,
    pub bounds: Option<WindowBounds>,
    pub(super) drag: Option<(Divider, f32, f32)>,
}
#[derive(Clone, Copy)]
pub enum Divider {
    Side,
    Tabs,
    Split,
}

impl Explorer {
    fn ensure_right(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Self> {
        if let Some(right) = &self.layout.right {
            return right.clone();
        }
        let data = &self.profile.data;
        let saved = if self.profile.preferences_only {
            None
        } else {
            Saved::load(data, "RightPane")
        }
        .unwrap_or_else(|| Saved::new(PathBuf::new()));
        let right = cx.new(|cx| {
            let mut pane = Self::new(
                saved,
                Instant::now(),
                true,
                self.workspace.clone(),
                window,
                cx,
            );
            // History の clone は同じ履歴と実行中の予約を共有する。
            // 別窓も使う Workspace には入れず、右を閉じても左に履歴を残す。
            pane.ops.history = self.ops.history.clone();
            pane.setup_appearance(data);
            pane.background = self.background.clone();
            pane.general = self.general;
            pane.columns.options = self.columns.options;
            pane.scheme = self.scheme;
            pane.dark = self.dark;
            pane.vertical = self.vertical;
            pane.go(Action::Refresh, cx);
            pane
        });
        cx.subscribe_in(&right, window, |this, right, event, window, cx| {
            match *event {
                Event::Command(ref input) => this.slash_left(input, window, cx),
                Event::Settings => this.settings(window, cx),
                Event::FocusLeft => {
                    this.layout.right_active = false;
                    this.focus_list(window, cx);
                }
                Event::Focus => this.layout.right_active = true,
                Event::Close | Event::Hide => {
                    if this.any_pane_blocked(cx) {
                        return;
                    }
                    right.update(cx, |pane, _| {
                        pane.watch.pause();
                        pane.special.pause_network();
                    });
                    this.layout.shown = false;
                    this.layout.right_active = false;
                    if matches!(event, Event::Close) {
                        this.layout.right = None;
                        this.profile.forget_right_tabs();
                    }
                    this.focus_list(window, cx);
                }
                Event::Send(id, copy) => {
                    if !this.layout.shown || this.any_pane_blocked(cx) {
                        return;
                    }
                    if let Some((page, group)) = right.update(cx, |other, ocx| {
                        let i = other.pages.iter().position(|p| p.tab.id == id)?;
                        other.take_copy(i, copy, window, ocx)
                    }) {
                        this.accept_page(page, group, window, cx);
                        this.layout.right_active = false;
                    }
                }
                Event::Replayed(ref folders) => this.refresh_peer(folders, cx),
                Event::Sync => {
                    let other = right.read(cx);
                    this.vertical = other.vertical;
                    this.scheme = other.scheme;
                    this.columns.options = other.columns.options;
                    this.general = other.general;
                    this.dark = other.dark;
                }
            }
            cx.notify();
        })
        .detach();
        // タイトルバーとサイドバーは左が描画する。右のタブ履歴と選択場所を反映する。
        cx.observe(&right, |this, _, cx| {
            if this.layout.shown && this.layout.right_active {
                cx.notify();
            }
        })
        .detach();
        self.layout.right = Some(right.clone());
        right
    }

    pub(super) fn refresh_replayed(&mut self, folders: HashSet<PathBuf>, cx: &mut Context<Self>) {
        self.refresh_transfer(&folders, None, cx);
        // 取り消しを指示した側とは反対の一覧だけが変わる場合もある。
        if self.layout.secondary {
            cx.emit(Event::Replayed(folders));
        } else if let Some(right) = &self.layout.right {
            right.update(cx, |pane, cx| pane.refresh_peer(&folders, cx));
        }
    }

    fn refresh_peer(&mut self, folders: &HashSet<PathBuf>, cx: &mut Context<Self>) {
        // 編集や転送中の一覧に割り込まず、その場合は既存の変更監視に任せる。
        if !self.ops.blocks_refresh() && !self.packing.modal() && !self.panels.blocks_refresh() {
            self.refresh_transfer(folders, None, cx);
        }
        cx.notify();
    }

    pub fn sync_appearance(&self, cx: &mut Context<Self>) {
        if self.layout.secondary {
            cx.emit(Event::Sync)
        }
        if let Some(r) = &self.layout.right {
            r.update(cx, |other, cx| {
                other.vertical = self.vertical;
                other.dark = self.dark;
                other.scheme = self.scheme;
                other.columns.options = self.columns.options;
                other.general = self.general;
                cx.notify();
            });
        }
        cx.notify();
    }
    pub fn split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.any_pane_blocked(cx) {
            return;
        }
        if self.layout.secondary {
            cx.emit(Event::Hide);
            return;
        }
        self.layout.shown = !self.layout.shown;
        if self.layout.shown {
            self.ensure_right(window, cx);
        } else if let Some(right) = &self.layout.right {
            right.update(cx, |pane, _| {
                pane.watch.pause();
                pane.special.pause_network();
            });
        }
        self.layout.right_active = false;
        self.focus_list(window, cx);
    }
    pub fn switch_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layout.secondary {
            cx.emit(Event::FocusLeft);
            return;
        }
        if self.layout.shown
            && let Some(right) = &self.layout.right
        {
            right.update(cx, |other, cx| other.focus_list(window, cx));
            self.layout.right_active = true;
            cx.notify()
        }
    }
    pub fn close_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 最後のタブからの終了は OS の「閉じる」を経由しない。両ペインを必ず照合する。
        if self.any_pane_blocked(cx) {
            return;
        }
        if self.layout.secondary {
            cx.emit(Event::Close)
        } else if self.layout.shown {
            // 左の最終タブを閉じたときは右のタブと読み込み済みの一覧を引き継ぐ。
            if let Some(right) = self.layout.right.take() {
                right.update(cx, |other, _| {
                    std::mem::swap(&mut self.pages, &mut other.pages);
                    std::mem::swap(&mut self.tab_ui, &mut other.tab_ui);
                    std::mem::swap(&mut self.columns, &mut other.columns);
                    self.next_id = self.next_id.max(other.next_id);
                    self.active = other.active;
                });
                self.layout.shown = false;
                self.layout.right_active = false;
                self.profile.forget_right_tabs();
                // 元の Entity 宛ての完了通知は使えないため、実行中の読み込みだけやり直す。
                for page in &mut self.pages {
                    if page.tab.loading {
                        page.tab.suspend()
                    }
                    page.tab.id = self.next_id;
                    self.next_id += 1;
                }
                self.reset_tabs();
                self.activate(self.active, window, cx);
            }
        } else if self.prepare_close(window, cx) {
            window.remove_window()
        }
    }

    fn take_copy(
        &mut self,
        i: usize,
        copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Page, Option<super::tabs::Group>)> {
        let source = self.pages.get(i)?;
        if !copy && !source.can_move() {
            return None;
        }
        let mut page = source.duplicate(0);
        page.tab.group = None;
        let group = source
            .tab
            .group
            .and_then(|id| self.tab_ui.groups.get(&id).cloned());
        if !copy {
            self.finish_tab_move(i, window, cx);
        }
        Some((page, group))
    }
    fn accept_page(
        &mut self,
        mut page: Page,
        group: Option<super::tabs::Group>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        page.tab.id = self.next_id;
        self.next_id += 1;
        if let Some(group) = group {
            let id = self
                .tab_ui
                .groups
                .iter()
                .find(|(_, g)| g.name == group.name && g.color == group.color)
                .map(|(&id, _)| id)
                .unwrap_or_else(|| {
                    self.tab_ui
                        .groups
                        .last_key_value()
                        .map_or(1, |(&id, _)| id + 1)
                });
            self.tab_ui.groups.insert(id, group);
            page.tab.group = Some(id);
        }
        self.insert_page(self.pages.len(), page, cx);
        self.focus_list(window, cx)
    }

    pub fn send_tab(&mut self, i: usize, copy: bool, cx: &mut Context<Self>) {
        // 左右どちらから送る場合も通知を受け取った時点で元の ID を検索し直す。
        let Some(id) = self.pages.get(i).map(|p| p.tab.id) else {
            return;
        };
        if self.layout.secondary {
            cx.emit(Event::Send(id, copy));
            return;
        }
        let weak = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = weak.update_in(cx, |this, window, cx| {
                let Some(i) = this.pages.iter().position(|p| p.tab.id == id) else {
                    return;
                };
                if this.any_pane_blocked(cx) || (!copy && !this.pages[i].can_move()) {
                    return;
                }
                this.layout.shown = true;
                let right = this.ensure_right(window, cx);
                // Context は同じ App を借りるため、宛先への更新は別のコールバックに渡す。
                if let Some((page, group)) = this.take_copy(i, copy, window, cx) {
                    right.update(cx, |to, cx| to.accept_page(page, group, window, cx));
                    this.layout.right_active = true;
                    cx.notify();
                }
            });
        });
    }
    pub fn splitter(&self, which: Divider, p: Palette, cx: &mut Context<Self>) -> Div {
        div()
            .relative()
            .flex_none()
            .w(px(1.))
            .h_full()
            .bg(rgb(p.line))
            .child(
                div()
                    .absolute()
                    .left(px(-2.))
                    .top_0()
                    .bottom_0()
                    .w(px(5.))
                    .id(("divider", which as usize))
                    .cursor_col_resize()
                    .hover(|s| s.bg(rgb(p.accent).opacity(0.36)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            let current = match which {
                                Divider::Side => this.layout.sidebar_width,
                                Divider::Tabs => this.layout.tab_width,
                                Divider::Split => this.layout.ratio,
                            };
                            this.layout.drag = Some((which, e.position.x.into(), current));
                            cx.stop_propagation()
                        }),
                    ),
            )
    }
    pub fn resize_pane(&mut self, e: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        let Some((which, x, value)) = self.layout.drag else {
            return;
        };
        if !e.dragging() {
            self.layout.drag = None;
            return;
        }
        let dx = f32::from(e.position.x) - x;
        match which {
            Divider::Side => self.layout.sidebar_width = (value + dx).clamp(160., 480.),
            Divider::Tabs => self.layout.tab_width = (value + dx).clamp(96., 320.),
            Divider::Split => {
                let available = f32::from(window.viewport_size().width)
                    - if self.sidebar {
                        self.layout.sidebar_width
                    } else {
                        52.
                    };
                self.layout.ratio = (value + dx / available.max(1.)).clamp(0.2, 0.8);
            }
        }
        cx.notify();
    }
    pub fn end_resize(&mut self) {
        self.layout.drag = None;
    }
    pub fn with_right(&self, main: Div, p: Palette, cx: &mut Context<Self>) -> Div {
        if self.layout.shown
            && let Some(right) = &self.layout.right
        {
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .h_full()
                        .w(relative(self.layout.ratio))
                        .flex_none()
                        .child(main),
                )
                .child(self.splitter(Divider::Split, p, cx))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(right.clone()),
                )
        } else {
            main
        }
    }
}
