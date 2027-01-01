//! 左右を別の Entity とし、片側の再読み込みがもう片側の入力・選択を奪わないようにする。
use super::{Explorer, Page, model::Action, profile::Saved, view::Palette};
use gpui::{
    Context, Div, Entity, EventEmitter, MouseButton, MouseDownEvent, MouseMoveEvent, Window,
    WindowBounds, div, prelude::*, px, relative, rgb,
};
use std::{path::PathBuf, time::Instant};

pub(super) enum Event {
    Command(String),
    Focus,
    FocusLeft,
    Hide,
    Close,
    Send(usize, bool),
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
        let saved = Saved::load(data, "RightPane").unwrap_or_else(|| Saved::new(PathBuf::new()));
        let right = cx.new(|cx| {
            let mut pane = Self::new(saved, Instant::now(), true, window, cx);
            pane.setup_appearance(data);
            pane.background = self.background.clone();
            pane.general = self.general;
            pane.columns.options = self.columns.options;
            pane.library = self.library.clone();
            pane.scheme = self.scheme;
            pane.dark = self.dark;
            pane.vertical = self.vertical;
            pane.go(Action::Refresh, cx);
            pane
        });
        cx.subscribe_in(&right, window, |this, right, event, window, cx| {
            match *event {
                Event::Command(ref input) => this.slash_left(input, window, cx),
                Event::FocusLeft => {
                    this.layout.right_active = false;
                    this.focus_list(window, cx);
                }
                Event::Focus => this.layout.right_active = true,
                Event::Close | Event::Hide => {
                    if this.any_pane_blocked(cx) {
                        return;
                    }
                    right.update(cx, |pane, _| pane.watch.pause());
                    this.layout.shown = false;
                    this.layout.right_active = false;
                    if matches!(event, Event::Close) {
                        this.layout.right = None;
                        this.profile.data["RightPaneTabPaths"] = serde_json::json!([]);
                    }
                    this.focus_list(window, cx);
                }
                Event::Send(i, copy) => {
                    if let Some((page, group)) =
                        right.update(cx, |other, ocx| other.take_copy(i, copy, window, ocx))
                    {
                        this.accept_page(page, group, window, cx);
                        this.layout.right_active = false;
                    }
                }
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
            right.update(cx, |pane, _| pane.watch.pause());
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
                self.profile.data["RightPaneTabPaths"] = serde_json::json!([]);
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
        } else {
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
        let mut page = Page::new(0, source.tab.path().to_owned());
        page.list_style = source.list_style.duplicate();
        page.tab.by = source.tab.by;
        page.tab.filter = source.tab.filter.clone();
        page.tab.show_hidden = source.tab.show_hidden;
        page.tab.sort = source.tab.sort;
        page.tab.locked = source.tab.locked;
        page.restore_y = -f32::from(source.scroll.0.borrow().base_handle.offset().y);
        let group = source
            .tab
            .group
            .and_then(|id| self.tab_ui.groups.get(&id).cloned());
        if !copy {
            if self.pages.len() == 1 {
                self.pages[0] = Page::new(self.next_id, PathBuf::new());
                self.next_id += 1;
                self.reset_tabs();
                self.activate(0, window, cx);
            } else {
                self.close(i, window, cx)
            }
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
        if self.layout.secondary {
            cx.emit(Event::Send(i, copy));
            return;
        }
        let id = self.pages.get(i).map(|p| p.tab.id);
        let weak = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = weak.update_in(cx, |this, window, cx| {
                let Some(i) = this.pages.iter().position(|p| Some(p.tab.id) == id) else {
                    return;
                };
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
    pub fn open_window(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get(i) else {
            return;
        };
        let path = page.tab.path().to_owned();
        let task = cx.background_spawn(async move {
            let mut cmd = std::process::Command::new(std::env::current_exe()?);
            cmd.arg("--new-window");
            if !path.as_os_str().is_empty() {
                cmd.arg(path);
            }
            cmd.spawn().map(|_| ())
        });
        cx.spawn(async move |this, cx| {
            if let Err(e) = task.await {
                let _ = this.update(cx, |this, cx| {
                    this.pages[this.active].tab.error = Some(e.to_string());
                    cx.notify()
                });
            }
        })
        .detach();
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
