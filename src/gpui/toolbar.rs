//! 操作バーの順序と表示設定は従来版と同じ形式で保持する。
//! ペインの実幅に収まらない項目だけを「…」へ送り、ユーザー設定は書き換えない。
use super::{
    Explorer,
    model::{Action, Scope},
    operations::Command,
    view::{Palette, bar, button, glyph},
};
use crate::{
    language::tr,
    preferences::toolbar::{Button, Toolbar},
};
use fast_explorer::shell::Operation;
use gpui::{
    Context, Div, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Point, Stateful, Window,
    anchored, deferred, div, prelude::*, px, rgb,
};

#[derive(Default)]
pub(super) struct State {
    slots: usize,
    popup: Option<Point<Pixels>>,
    scope_menu: Option<(u64, Point<Pixels>)>,
}

impl Scope {
    pub(super) fn label(self) -> &'static str {
        tr(match self {
            Self::All => "ファイルとフォルダー",
            Self::Files => "ファイルのみ",
            Self::Folders => "フォルダーのみ",
        })
    }
}

// 非表示ファイルと縦タブは GPUI 版の既存ショートカット。従来版の保存形式には追加しない。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Tool {
    Standard(Button),
    Vertical,
    Hidden,
    Customize,
}

use Button::*;
use Tool::*;

impl Tool {
    fn command(self) -> Option<Command> {
        Some(match self {
            Standard(Folder) => Command::NewFolder,
            Standard(Text) => Command::NewFile,
            Standard(Copy) => Command::Copy,
            Standard(Cut) => Command::Cut,
            Standard(Paste) => Command::Paste,
            Standard(Rename) => Command::Rename,
            Standard(Recycle) => Command::Recycle,
            _ => return None,
        })
    }

    fn label(self, active: bool) -> &'static str {
        match self {
            Standard(Split) if active => tr("分割を解除"),
            Standard(Favorite) if active => tr("お気に入りから削除"),
            Standard(b) => b.label(),
            Vertical if active => tr("横タブに切り替え"),
            Vertical => tr("縦タブに切り替え"),
            Hidden => tr("隠しファイルの表示を切り替え"),
            Customize => tr("設定"),
        }
    }

    fn icon(self, active: bool) -> Div {
        match self {
            Standard(Favorite) if active => glyph("\u{e735}"),
            Standard(b) => div()
                .font_family("Segoe Fluent Icons")
                .text_size(px(15.))
                .child(b.icon().to_string()),
            Vertical => glyph("\u{e8a9}"),
            Hidden => glyph("\u{e890}"),
            Customize => glyph("\u{e713}"),
        }
    }
}

// 32 px のボタンと 3 px の間隔。左右の余白、絞り込み欄、「…」の領域を必ず先に引く。
fn slots(width: f32) -> usize {
    (((width - 150.) / 35.).floor() as usize).min(18)
}

fn tools(settings: &Toolbar, folder: bool) -> impl Iterator<Item = (Tool, bool)> + '_ {
    let available = move |b: &Button| folder || matches!(b, Back | Up | Forward | Refresh | Split);
    let enabled = settings.ordered().take(settings.count());
    enabled
        .filter(available)
        .map(|b| (Standard(b), true))
        .chain(std::iter::once((Vertical, true)))
        .chain(folder.then_some((Hidden, true)))
        .chain(
            settings
                .0
                .iter()
                .filter(move |(b, on)| !on && available(b))
                .map(|(b, _)| (Standard(*b), false)),
        )
}

struct Hint(&'static str, Palette);
impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(7.))
            .rounded_md()
            .shadow_md()
            .bg(rgb(self.1.surface))
            .text_color(rgb(self.1.text))
            .text_size(px(13.))
            .child(self.0)
    }
}

// 表示中の言語で解決した同じボタン名をヒントとアクセシビリティの双方で使う。
pub(super) fn with_hint(item: Stateful<Div>, label: &'static str, p: Palette) -> Stateful<Div> {
    item.role(gpui::Role::Button)
        .aria_label(label)
        .tooltip(move |_, cx| cx.new(|_| Hint(label, p)).into())
}

impl Explorer {
    fn tool_enabled(&self, tool: Tool) -> bool {
        if let Some(command) = tool.command() {
            return self.can_operate(command);
        }
        let history = &self.tab().history;
        match tool {
            Standard(Back) => history.back().is_some(),
            Standard(Up) => history.parent().is_some(),
            Standard(Forward) => history.forward().is_some(),
            Standard(Refresh) => !history.is_home(),
            Standard(Split) | Vertical | Customize => true,
            _ => history.current().is_some(),
        }
    }

    fn tool_active(&self, tool: Tool) -> bool {
        match tool {
            Standard(Favorite) => self
                .library
                .borrow()
                .favorites
                .iter()
                .any(|(path, _, _)| path == self.tab().path()),
            Standard(Split) => self.layout.secondary || self.layout.shown,
            Standard(Preview) => self.preview.visible,
            Standard(View) => !self.pages[self.active].list_style.details(),
            Hidden => self.tab().show_hidden,
            Vertical => self.vertical,
            _ => false,
        }
    }

    fn run_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        self.toolbar.popup = None;
        cx.notify();
        if !self.tool_enabled(tool) {
            return;
        }
        if let Some(command) = tool.command() {
            self.operation(command, window, cx);
            return;
        }
        self.focus_list(window, cx);
        match tool {
            Standard(Back) => self.go(Action::Back, cx),
            Standard(Up) => self.go(Action::Up, cx),
            Standard(Forward) => self.go(Action::Forward, cx),
            Standard(Refresh) => self.go(Action::Refresh, cx),
            Standard(Split) => self.split(window, cx),
            Standard(Favorite) => self.favorite(false, cx),
            Standard(CopyPath) => {
                self.run_shell(Operation::CopyPath(self.tab().path().to_owned()), cx)
            }
            Standard(View) => self.toggle_icons(cx),
            Standard(Preview) => self.preview.toggle(cx),
            Vertical => {
                self.vertical = !self.vertical;
                self.sync_appearance(cx);
            }
            Hidden => self.go(Action::ToggleHidden, cx),
            Customize => self.settings(window, cx),
            _ => {}
        }
    }

    fn tool_button(
        &self,
        tool: Tool,
        index: usize,
        menu: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let active = self.tool_active(tool);
        let label = tool.label(active);
        let enabled = self.tool_enabled(tool);
        let item = div()
            .id(("operation-bar", index))
            .flex_none()
            .flex()
            .items_center()
            .h(px(32.))
            .rounded(px(5.))
            .when(active, |d| d.bg(rgb(p.select)))
            .child(tool.icon(active))
            .when(!enabled, |d| d.opacity(0.38))
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(|s| s.bg(rgb(p.hover)))
                    .on_click(cx.listener(move |this, _, w, cx| this.run_tool(tool, w, cx)))
            });
        if menu {
            item.px(px(8.))
                .gap(px(10.))
                .child(div().truncate().child(label))
        } else {
            with_hint(item.w(px(32.)).justify_center(), label, p)
        }
    }

    pub(super) fn toolbar_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if self.toolbar.popup.take().is_some() || self.toolbar.scope_menu.take().is_some() {
            cx.notify();
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                return true;
            }
        }
        false
    }

    // Ctrl+クリックでカーソル位置の選択だけを解除した場合も、他の選択を壊さない。
    fn toolbar_file_menu(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.toolbar.popup = None;
        let row = self.tab().selected_row();
        self.file_menu(row, e.position, w, cx);
    }

    fn choose_scope(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.focus_list(w, cx);
        self.toolbar.popup = None;
        self.toolbar.scope_menu = Some((self.tab().id, e.position));
    }

    fn scope_menu(&self, id: u64, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut menu = div()
            .id("scope-menu")
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.toolbar.scope_menu = None;
                cx.stop_propagation();
                cx.notify();
            }))
            .flex()
            .flex_col()
            .p(px(5.))
            .min_w(px(192.))
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .rounded_md()
            .shadow_md();
        for scope in [Scope::All, Scope::Files, Scope::Folders] {
            let active = self.tab().scope == scope;
            menu = menu.child(
                div()
                    .id(("filter-scope", scope as usize))
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded_sm()
                    .cursor_pointer()
                    .when(active, |d| d.bg(rgb(p.select)))
                    .when(!active, |d| d.hover(|s| s.bg(rgb(p.hover))))
                    .child(
                        glyph(if active { "\u{e73e}" } else { "" })
                            .w(px(16.))
                            .text_color(rgb(p.accent)),
                    )
                    .child(scope.label())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.toolbar.scope_menu = None;
                        if this.tab().id == id {
                            this.focus_list(window, cx);
                            this.go(Action::Scope(scope), cx);
                        }
                        cx.notify();
                    })),
            );
        }
        menu
    }

    pub(super) fn commands(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let folder = self.tab().history.current().is_some();
        let mut row = bar(p, 44.).w_full().min_w_0().overflow_hidden();
        let mut popup = self.toolbar.popup.map(|_| {
            div()
                .id("toolbar-overflow")
                .occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.toolbar.popup = None;
                    cx.stop_propagation();
                    cx.notify();
                }))
                .flex()
                .flex_col()
                .w(px(330.))
                .max_h(px(375.))
                .overflow_y_scroll()
                .bg(rgb(p.surface))
                .border_1()
                .border_color(rgb(p.line))
                .p(px(5.))
                .rounded_md()
                .shadow_md()
                .when(folder, |d| {
                    d.child(
                        div()
                            .id("toolbar-menu")
                            .flex_none()
                            .flex()
                            .items_center()
                            .h(px(32.))
                            .px(px(8.))
                            .gap(px(10.))
                            .rounded(px(5.))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(p.hover)))
                            .child(glyph("\u{e712}"))
                            .child(tr("右クリックメニュー"))
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::toolbar_file_menu)),
                    )
                })
        });
        for (i, (tool, visible)) in tools(&self.general.toolbar_buttons, folder)
            .chain(std::iter::once((Customize, false)))
            .enumerate()
        {
            if visible && i < self.toolbar.slots {
                row = row.child(self.tool_button(tool, i, false, p, cx));
            } else if let Some(menu) = popup.take() {
                popup = Some(menu.child(self.tool_button(tool, i, true, p, cx)));
            }
        }
        if !self.tab().history.is_home() {
            let scope = self.tab().scope;
            let active = self.tab().filtered();
            row = row.child(
                div()
                    .ml(px(5.))
                    .flex()
                    .items_center()
                    .w(px(200.))
                    .min_w_0()
                    .h(px(31.))
                    .px(px(9.))
                    .gap(px(5.))
                    .bg(rgb(p.surface))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(if active { p.accent } else { p.line }))
                    .overflow_hidden()
                    .when(folder, |d| {
                        d.on_mouse_down(MouseButton::Right, cx.listener(Self::choose_scope))
                    })
                    .when(scope != Scope::All, |d| {
                        d.child(
                            with_hint(div().id("scope-label"), scope.label(), p)
                                .flex_none()
                                .text_color(rgb(p.accent))
                                .cursor_pointer()
                                .child(
                                    glyph(if scope == Scope::Files {
                                        "\u{e7c3}"
                                    } else {
                                        "\u{e8b7}"
                                    })
                                    .text_size(px(14.)),
                                )
                                .on_mouse_down(MouseButton::Left, cx.listener(Self::choose_scope)),
                        )
                    })
                    .child(div().flex_1().min_w_0().child(self.filter.clone()))
                    .when(active, |d| {
                        d.child(
                            with_hint(div().id("clear-filter"), tr("絞り込みを解除"), p)
                                .cursor_pointer()
                                .rounded_sm()
                                .p(px(3.))
                                .hover(|s| s.bg(rgb(p.hover)))
                                .child(glyph("\u{e711}").text_size(px(12.)))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.go(Action::ClearFilter, cx);
                                    this.focus_list(window, cx);
                                })),
                        )
                    })
                    .when(!active, |d| {
                        d.child(
                            div()
                                .id("scope-icon")
                                .when(folder, |icon| {
                                    with_hint(
                                        icon,
                                        tr("右クリックでファイルとフォルダーを絞り込み"),
                                        p,
                                    )
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(Self::choose_scope),
                                    )
                                })
                                .child(glyph("\u{e721}").text_size(px(12.)).text_color(rgb(p.sub))),
                        )
                    }),
            );
        }
        let more = with_hint(button("toolbar-more", "\u{e712}", p), tr("その他の操作"), p)
            .when(folder, |d| {
                d.on_mouse_down(MouseButton::Right, cx.listener(Self::toolbar_file_menu))
            })
            .on_click(cx.listener(|this, e: &gpui::ClickEvent, w, cx| {
                this.focus_list(w, cx);
                this.toolbar.scope_menu = None;
                this.toolbar.popup = Some(e.position());
            }));
        row = row.child(div().flex_1().min_w_0()).child(more);
        // 分割比・ペイン幅・DPI を推測しない。確定した幅で表示可能数が変わった時だけ再描画する。
        let mut root = div()
            .flex_none()
            .min_w_0()
            .w_full()
            .on_children_prepainted(cx.processor(
                |this, rects: Vec<gpui::Bounds<Pixels>>, _, cx| {
                    if let Some(rect) = rects.first() {
                        let capacity = slots(f32::from(rect.size.width));
                        if this.toolbar.slots != capacity {
                            this.toolbar.slots = capacity;
                            cx.notify();
                        }
                    }
                },
            ))
            .child(row);
        let anchored_menu = self.toolbar.popup.zip(popup).or_else(|| {
            let (id, at) = self.toolbar.scope_menu?;
            (folder && id == self.tab().id).then(|| (at, self.scope_menu(id, p, cx)))
        });
        if let Some((at, menu)) = anchored_menu {
            root = root.child(
                deferred(
                    anchored()
                        .position(at)
                        .snap_to_window_with_margin(px(6.))
                        .child(menu),
                )
                .priority(3),
            );
        }
        root
    }

    pub(super) fn toolbar_options(
        &self,
        toolbar: &Toolbar,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut root = div().flex_none().flex().flex_col().gap(px(3.));
        root = root.child(div().text_color(rgb(p.sub)).child(tr(
            "チェックを外した操作や、幅に収まらない操作は「…」に入ります。",
        )));
        let items = &toolbar.0;
        for (i, &(b, on)) in items.iter().enumerate() {
            let mut row =
                div().flex().items_center().gap(px(5.)).child(
                    div()
                        .id(("toolbar-check", i))
                        .flex()
                        .items_center()
                        .flex_1()
                        .min_w_0()
                        .h(px(32.))
                        .px(px(6.))
                        .gap(px(10.))
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(p.hover)))
                        .child(
                            glyph(if on { "\u{e73a}" } else { "\u{e739}" })
                                .text_color(rgb(if on { p.accent } else { p.sub })),
                        )
                        .child(Standard(b).icon(false))
                        .child(div().truncate().child(b.label()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_general(cx, |g| g.toolbar_buttons.0[i].1 = !on);
                        })),
                );
            for (id, icon, to, label) in [
                ("toolbar-up", "\u{e74a}", i.checked_sub(1), "上へ"),
                (
                    "toolbar-down",
                    "\u{e74b}",
                    (i + 1 < items.len()).then_some(i + 1),
                    "下へ",
                ),
            ] {
                let arrow = with_hint(button((id, i), icon, p), tr(label), p);
                row = row.child(if let Some(j) = to {
                    arrow.on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_general(cx, |g| g.toolbar_buttons.0.swap(i, j));
                    }))
                } else {
                    arrow.opacity(0.3)
                });
            }
            root = root.child(row);
        }
        root.child(
            div()
                .id("reset-toolbar")
                .rounded_md()
                .p(px(7.))
                .bg(rgb(p.bar))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(p.hover)))
                .child(tr("操作バーを既定に戻す"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.edit_general(cx, |g| g.toolbar_buttons = Toolbar::default());
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_hints_follow_language_and_describe_the_result() {
        for language in crate::language::Language::all().skip(1) {
            language.with_active(|| {
                assert_eq!(Vertical.label(false), tr("縦タブに切り替え"));
                assert_eq!(Vertical.label(true), tr("横タブに切り替え"));
                assert_eq!(Standard(Split).label(true), tr("分割を解除"));
                for tool in [Vertical, Hidden, Standard(Favorite), Standard(Split)] {
                    for active in [false, true] {
                        assert_ne!(
                            tool.label(active),
                            crate::language::Language::default().with_active(|| tool.label(active))
                        );
                    }
                }
            });
        }
    }

    #[test]
    fn narrow_panes_keep_filter_and_more_and_preserve_custom_order() {
        let settings = Toolbar::parse("Rename,-Copy,Back,Up,-Favorite");
        let items: Vec<_> = tools(&settings, true).collect();
        assert_eq!(items[0], (Standard(Rename), true));
        assert_eq!(items[1], (Standard(Back), true));
        assert_eq!(items.len(), settings.0.len() + 2);
        assert_eq!(
            items.iter().filter(|(_, on)| *on).count(),
            settings.count() + 2
        );
        for width in [24., 149., 150., 180., 240., 512., 840.] {
            let capacity = slots(width);
            assert!(capacity == 0 || 35. * capacity as f32 + 150. <= width);
            let (shown, overflow): (Vec<_>, Vec<_>) = items
                .iter()
                .enumerate()
                .partition(|(i, (_, on))| *on && *i < capacity);
            assert!(overflow.iter().any(|(_, pair)| pair.0 == Standard(Copy)));
            assert_eq!(shown.len() + overflow.len(), items.len());
        }
    }

    #[test]
    fn virtual_folders_exclude_file_commands_even_if_enabled() {
        let settings = Toolbar::parse("Copy,Rename,Cut,Split,-Back");
        let items: Vec<_> = tools(&settings, false).collect();
        assert_eq!(items.first(), Some(&(Standard(Split), true)));
        assert!(items.contains(&(Standard(Back), false)));
        assert!(items.iter().all(|(tool, _)| tool.command().is_none()));
        assert!(!items.iter().any(|(tool, _)| *tool == Hidden));
    }
}
