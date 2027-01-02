//! 画面の配置と配色。ファイル列挙や選択処理はモデル側にまとめる。
mod transfer;

use super::{
    Explorer, model::Action, sidebar::drive_name, split::Divider, tabs::tab_location,
    toolbar::with_hint,
};
use crate::language::{status_size, tr};
use crate::preferences::colors::Scheme;
use fast_explorer::{navigation, shell::Place};
use gpui::{
    Context, Div, ElementId, MouseButton, NavigationDirection, Stateful, Window, WindowAppearance,
    WindowControlArea, div, img, prelude::*, px, rgb,
};
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub struct Palette {
    pub text: u32,
    pub sub: u32,
    pub surface: u32,
    pub rail: u32,
    pub bar: u32,
    pub line: u32,
    pub hover: u32,
    pub select: u32,
    pub accent: u32,
    pub dark: bool,
    pub contrast: bool,
}

pub(super) fn mix(base: u32, tint: u32, percent: u32) -> u32 {
    let channel =
        |n: u32| (((base >> n) & 255) * (100 - percent) + ((tint >> n) & 255) * percent + 50) / 100;
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

// 設定画面は下書き、本体は確定済みの配色を渡す。ホバー色はどちらも同じ下地から作る。
pub(super) fn palette(dark: bool, scheme: Scheme) -> Palette {
    if dark {
        return Palette {
            dark,
            contrast: false,
            text: 0xf4f4f4,
            sub: 0xbebebe,
            surface: 0x2e2e2f,
            rail: 0x1e1e1e,
            bar: 0x252526,
            line: 0x3f3f46,
            hover: 0x333334,
            select: 0x3b3b3b,
            accent: 0x6ec1ff,
        };
    }
    let mut bar = scheme.bar.0;
    if scheme.custom() {
        bar = mix(bar, 0xffffff, 85);
    }
    let source = scheme.main;
    let min = source.r().min(source.g()).min(source.b());
    let max = source.r().max(source.g()).max(source.b());
    // 淡いテーマ色の色相を保ちつつ、白いボタン文字を読める濃さにする。
    let accent = if scheme == Scheme::default() || min == max {
        0x0064af
    } else {
        let channel = |x: u8| u32::from(x - min) * 123 / u32::from(max - min);
        (channel(source.r()) << 16) | (channel(source.g()) << 8) | channel(source.b())
    };
    Palette {
        dark,
        contrast: false,
        text: 0x1d1d1d,
        sub: 0x5a5a5a,
        rail: scheme.main.0,
        bar,
        surface: mix(bar, 0xffffff, 50),
        line: mix(bar, 0, 14),
        select: mix(bar, accent, 11),
        hover: mix(bar, 0, 4),
        accent,
    }
}

impl Palette {
    pub(super) fn ink(self) -> u32 {
        if self.contrast {
            self.surface
        } else if self.dark {
            0
        } else {
            0xffffff
        }
    }

    fn for_main(dark: bool, scheme: Scheme) -> Self {
        let mut p = palette(dark, scheme);
        if dark {
            return p;
        }

        // 灰色系のわずかな RGB 差を拡大すると、赤や青に偏った強調色になる。
        let c = scheme.main;
        if c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b()) <= 4 {
            p.accent = 0x565656;
            p.select = mix(p.bar, p.accent, 11);
        }
        // WPF から取り込んだ独自の選択色はプリセットで置き換えない。
        if scheme.custom() {
            p.select = scheme.secondary.0;
        }
        p
    }
}

pub fn glyph(code: impl Into<gpui::SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(18.))
        .font_family("Segoe Fluent Icons")
        .text_size(px(15.))
        .child(code.into())
}

pub(super) fn button(id: impl Into<ElementId>, code: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .size(px(32.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(p.hover)))
        .child(glyph(code))
}

pub(super) fn bar(p: Palette, height: f32) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(height))
        .bg(rgb(p.bar))
        .border_b_1()
        .border_color(rgb(p.line))
        .px(px(8.))
        .gap(px(3.))
}

pub(super) fn place_icon(place: &Place) -> &'static str {
    if place.cloud {
        return "\u{e753}";
    }
    match place.label.as_str() {
        "デスクトップ" => "\u{e7f4}",
        "ダウンロード" => "\u{e896}",
        "ドキュメント" => "\u{e8a5}",
        "ピクチャ" => "\u{eb9f}",
        "ミュージック" => "\u{e8d6}",
        "ビデオ" => "\u{e8b2}",
        "ユーザーフォルダー" => "\u{e77b}",
        _ => "\u{eda2}",
    }
}

// クイックアクセスの既知フォルダーは固定文言。クラウド名やユーザーが設定した
// ボリューム名が辞書のキーと一致しても、別の名前で表示しない。
fn home_label(place: &Place, quick: bool) -> String {
    if !quick {
        drive_name(place)
    } else if place.cloud {
        place.label.clone()
    } else {
        tr(&place.label).to_owned()
    }
}

impl Explorer {
    fn title(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut bar = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(44.))
            .bg(rgb(p.rail))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .h_full()
                    .pl(px(14.))
                    .gap(px(10.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(img(self.logo.clone()).size(px(21.)))
                    .child("Fast Explorer")
                    .child(
                        div().text_xs().text_color(rgb(p.sub)).child(
                            self.identity
                                .visible_number()
                                .map_or_else(|| "GPUI".to_string(), |id| format!("GPUI   #{id}")),
                        ),
                    ),
            );
        let history = if self.layout.shown
            && self.layout.right_active
            && let Some(right) = &self.layout.right
        {
            right.update(cx, |pane, cx| pane.tab_history_controls(p, cx))
        } else {
            self.tab_history_controls(p, cx)
        };
        bar = bar
            .child(history)
            .child(
                with_hint(button("commands", "\u{e756}", p), tr("コマンドを入力"), p).on_click(
                    cx.listener(|this, _, window, cx| {
                        if this.layout.shown
                            && this.layout.right_active
                            && let Some(right) = &this.layout.right
                        {
                            right.update(cx, |pane, cx| pane.commands_panel(window, cx));
                        } else {
                            this.commands_panel(window, cx)
                        }
                    }),
                ),
            )
            .child(
                with_hint(
                    button("split", "\u{e89f}", p),
                    tr(if self.layout.shown {
                        "分割を解除"
                    } else {
                        "左右分割"
                    }),
                    p,
                )
                .when(self.layout.shown, |d| d.bg(rgb(p.select)))
                .on_click(cx.listener(|this, _, window, cx| this.split(window, cx))),
            )
            .child(
                with_hint(button("settings", "\u{e713}", p), tr("設定"), p)
                    .on_click(cx.listener(|this, _, window, cx| this.settings(window, cx))),
            );
        for (index, (area, icon, label)) in [
            (WindowControlArea::Min, "\u{e921}", "最小化"),
            (
                WindowControlArea::Max,
                if window.is_maximized() {
                    "\u{e923}"
                } else {
                    "\u{e922}"
                },
                if window.is_maximized() {
                    "元のサイズに戻す"
                } else {
                    "最大化"
                },
            ),
            (WindowControlArea::Close, "\u{e8bb}", "閉じる"),
        ]
        .into_iter()
        .enumerate()
        {
            // 交差判定を Windows に渡し、最大化ボタンのスナップにも対応する。
            bar = bar.child(
                div()
                    .id(("caption", index))
                    .role(gpui::Role::Button)
                    .aria_label(tr(label))
                    .window_control_area(area)
                    .flex()
                    .justify_center()
                    .items_center()
                    .h_full()
                    .w(px(46.))
                    .hover(move |s| {
                        if index == 2 {
                            s.bg(rgb(0xc42b1c)).text_color(rgb(0xffffff))
                        } else {
                            s.bg(rgb(p.hover))
                        }
                    })
                    .child(glyph(icon).text_size(px(11.))),
            );
        }
        bar
    }

    fn pathbar(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let root = bar(p, 44.);
        if self.editing {
            return root.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(32.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(5.))
                    .bg(rgb(p.surface))
                    .border_b_2()
                    .border_color(rgb(p.accent))
                    .relative()
                    .child(self.address.clone())
                    .child(self.suggestions(p, cx)),
            );
        }
        let mut trail = div()
            .id("breadcrumbs")
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .h_full()
            .flex()
            .items_center()
            .child(
                with_hint(button("home", "\u{e80f}", p), tr("ホーム"), p).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.focus_list(window, cx);
                        this.go(Action::Visit(PathBuf::new()), cx);
                    },
                )),
            );
        if self.tab().history.is_home() {
            trail = trail.child(div().pl(px(8.)).child(tr("ホーム")));
        }
        // Shell とタグの仮想パスには通常の「親ディレクトリ」がない。
        // キーに / が含まれても複数のパンくずへ分解しない。
        let path = self.tab().path();
        let crumbs = if self.tab().history.special().is_some() {
            vec![navigation::Breadcrumb {
                label: navigation::tag_key(path)
                    .map(|key| self.library.borrow().tag_label(key).to_owned())
                    .unwrap_or_else(|| tab_location(path)),
                path: path.to_owned(),
            }]
        } else {
            navigation::breadcrumbs(path)
        };
        let skip = crumbs.len().saturating_sub(4);
        if skip > 0 {
            trail = trail.child("…");
        }
        for (i, crumb) in crumbs.into_iter().skip(skip).enumerate() {
            trail = trail
                .child(glyph("\u{e76c}").text_size(px(9.)).text_color(rgb(p.sub)))
                .child(
                    div()
                        .id(("crumb", i))
                        .flex()
                        .items_center()
                        .h(px(30.))
                        .px(px(6.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(p.hover)))
                        .min_w_0()
                        .overflow_hidden()
                        .child(div().truncate().child(crumb.label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus_list(window, cx);
                            this.go(Action::Visit(crumb.path.clone()), cx);
                        })),
                );
        }
        root.child(
            trail.child(
                div()
                    .id("path-space")
                    .flex_1()
                    .h_full()
                    .cursor_text()
                    .on_click(cx.listener(|this, _, window, cx| this.edit(true, window, cx))),
            ),
        )
        .child(
            with_hint(button("edit", "\u{e70f}", p), tr("パスを入力"), p)
                .on_click(cx.listener(|this, _, window, cx| this.edit(true, window, cx))),
        )
    }

    pub(super) fn home_header(
        &self,
        section: usize,
        title: &'static str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(("home-section", section))
            .flex()
            .items_center()
            .cursor_pointer()
            .gap(px(5.))
            .mt(px(14.))
            .mb(px(6.))
            .py(px(4.))
            .text_size(px(15.))
            .child(
                glyph(if self.folded_home[section] {
                    "\u{e76c}"
                } else {
                    "\u{e70d}"
                })
                .text_size(px(10.))
                .text_color(rgb(p.sub)),
            )
            .child(tr(title))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.folded_home[section] = !this.folded_home[section];
                cx.notify();
            }))
    }

    fn home(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut content = div()
            .id("home-content")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(20.))
            .pb(px(20.));
        if !(self.general.quick || self.general.pc || self.general.network || self.general.recent) {
            return content.child(
                div()
                    .mt(px(18.))
                    .text_color(rgb(p.sub))
                    .child(tr("「設定」の「ホーム」で表示する項目を選べます。")),
            );
        }
        for (section, (title, items)) in [("クイック アクセス", &self.places), ("PC", &self.drives)]
            .into_iter()
            .enumerate()
        {
            if (section == 0 && !self.general.quick) || (section == 1 && !self.general.pc) {
                continue;
            }
            content = content.child(self.home_header(section, title, p, cx));
            if self.folded_home[section] {
                continue;
            }
            let mut cards = div().flex().flex_wrap().gap(px(9.));
            for (i, item) in items.iter().enumerate() {
                let path = item.path.clone();
                let mut card = div()
                    .id(("card", section * 100 + i))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(8.))
                    .w(px(if section == 0 { 115. } else { 218. }))
                    .h(px(if section == 0 { 101. } else { 91. }))
                    .px(px(if section == 0 { 5. } else { 12. }))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .bg(rgb(p.bar))
                    .border_1()
                    .border_color(rgb(p.line))
                    .hover(|s| s.bg(rgb(p.hover)))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .items_center()
                            .when(section == 0, |d| d.flex_col().gap(px(12.)))
                            .child(
                                glyph(place_icon(item))
                                    .when(section == 0, |d| {
                                        d.size(px(32.)).text_size(px(28.)).line_height(px(32.))
                                    })
                                    .text_color(rgb(p.accent)),
                            )
                            .child(div().truncate().child(home_label(item, section == 0))),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus_list(window, cx);
                        this.go(Action::Visit(path.clone()), cx);
                    }));
                if let Some((free, total)) = item.capacity {
                    let used = 1. - free as f32 / total.max(1) as f32;
                    card = card
                        .child(
                            div()
                                .w_full()
                                .h(px(4.))
                                .rounded(px(2.))
                                .bg(rgb(p.line))
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(used.clamp(0., 1.)))
                                        .rounded(px(2.))
                                        .bg(rgb(p.accent)),
                                ),
                        )
                        .child(div().text_xs().text_color(rgb(p.sub)).child(format!(
                            "{} {} / {}",
                            tr("空き領域"),
                            status_size(free.into()),
                            status_size(total.into())
                        )));
                }
                cards = cards.child(card);
            }
            content = content.child(cards);
        }
        if self.general.network {
            content = content.child(self.home_header(2, "ネットワークの場所", p, cx));
            if !self.folded_home[2] {
                content = content.child(
                    div()
                        .id("network-home")
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(14.))
                        .h(px(54.))
                        .rounded_md()
                        .bg(rgb(p.bar))
                        .border_1()
                        .border_color(rgb(p.line))
                        .hover(|s| s.bg(rgb(p.hover)))
                        .cursor_pointer()
                        .child(glyph("\u{e774}").text_color(rgb(p.accent)))
                        .child(tr("ネットワーク"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.focus_list(window, cx);
                            this.go(Action::Visit(navigation::NETWORK.into()), cx);
                        })),
                );
            }
        }
        content.child(self.recent_view(p, cx))
    }

    fn status(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let bar = div()
            .flex_none()
            .flex()
            .items_center()
            .h(px(27.))
            .bg(rgb(p.bar))
            .border_t_1()
            .border_color(rgb(p.line))
            .px(px(11.))
            .gap(px(12.))
            .text_color(rgb(p.sub));
        // 転送はペイン単位。ホームやごみ箱などに移っても中止できるようにする。
        if let Some(progress) = self.ops.transfer_progress() {
            return transfer::status(bar, progress, p, cx);
        }
        let tab = self.tab();
        let count = tab.selection_count();
        let status = if self.editing
            && let Some(message) = &self.completion.status
        {
            message.clone()
        } else if let Some(err) = &self.profile.warning {
            err.clone()
        } else if let Some(s) = self.remote.status() {
            s.to_owned()
        } else if tab.history.special().is_some() {
            self.special.status()
        } else if let Some(s) = self.ops.status() {
            s.to_owned()
        } else if let Some(err) = &tab.error {
            err.clone()
        } else if tab.loading {
            tr("読み込み中…").into()
        } else if tab.history.is_home() {
            tr("ホーム").into()
        } else if count > 0 {
            format!(
                "{}　　 {}",
                crate::language::item_count(tab.len()),
                crate::language::selected_count(count)
            )
        } else {
            crate::language::item_count(tab.len())
        };
        bar.child(div().flex_1().truncate().child(status))
            .when(tab.filtered(), |d| {
                let label = if tab.scope == super::model::Scope::All {
                    tr("絞り込み中…")
                } else {
                    tab.scope.label()
                };
                d.child(div().truncate().child(label))
            })
    }

    pub fn scrollbar(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        // End などによる移動は uniform_list のレイアウト中に確定する。
        // 描画とマウス判定のそれぞれで最新の位置を参照し、前のフレームの座標を使わない。
        let scroll = self.pages[self.active].scroll.clone();
        let color = rgb(p.sub).opacity(if self.dragging.is_some() { 0.85 } else { 0.48 });
        div()
            .absolute()
            .right_0()
            .top_0()
            .bottom_0()
            .w(px(10.))
            .child(
                div()
                    .id("scroll-track")
                    .size_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &gpui::MouseDownEvent, _, cx| {
                            let Some(thumb) = ScrollThumb::read(&this.pages[this.active].scroll)
                            else {
                                return;
                            };
                            let y = f32::from(e.position.y);
                            let pos = if (thumb.top..=thumb.top + thumb.height).contains(&y) {
                                thumb.offset
                            } else {
                                ((y - thumb.origin - thumb.height / 2.) / thumb.scale)
                                    .clamp(0., thumb.max)
                            };
                            this.dragging = Some((y, pos, thumb.scale));
                            this.scroll_to(pos, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        gpui::canvas(
                            |_, _, _| (),
                            move |bounds, (), window, _| {
                                if let Some(thumb) = ScrollThumb::read(&scroll) {
                                    let rect = gpui::Bounds::new(
                                        gpui::point(bounds.right() - px(7.), px(thumb.top)),
                                        gpui::size(px(5.), px(thumb.height)),
                                    );
                                    window
                                        .paint_quad(gpui::fill(rect, color).corner_radii(px(2.5)));
                                }
                            },
                        )
                        .size_full(),
                    ),
            )
    }
    pub(super) fn scroll_to(&self, y: f32, cx: &mut Context<Self>) {
        let state = self.pages[self.active].scroll.0.borrow();
        let handle = &state.base_handle;
        handle.set_offset(gpui::point(
            px(0.),
            px(-y.clamp(0., f32::from(handle.max_offset().y).max(0.))),
        ));
        cx.notify();
    }
}

struct ScrollThumb {
    origin: f32,
    top: f32,
    height: f32,
    scale: f32,
    offset: f32,
    max: f32,
}

impl ScrollThumb {
    fn read(scroll: &gpui::UniformListScrollHandle) -> Option<Self> {
        let state = scroll.0.borrow();
        let handle = &state.base_handle;
        let viewport = f32::from(handle.bounds().size.height);
        let max = f32::from(handle.max_offset().y);
        if viewport <= 0. || max <= 0. {
            return None;
        }
        let height = (viewport * viewport / (viewport + max))
            .max(24.)
            .min(viewport);
        let scale = (viewport - height).max(1.) / max;
        let offset = (-f32::from(handle.offset().y)).clamp(0., max);
        let origin = f32::from(handle.bounds().origin.y);
        Some(Self {
            origin,
            top: origin + offset * scale,
            height,
            scale,
            offset,
            max,
        })
    }
}

impl Render for Explorer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_identity(window, false);
        self.columns.use_tab(&self.pages[self.active].list_style);
        self.watch_folder(cx);
        let system = super::contrast::system();
        if system.is_none() {
            self.sync_background(cx);
        }
        if self.tab().history.special().is_none() {
            self.special.reset()
        }
        self.track_window_bounds(window, cx);
        let dark = self.dark.unwrap_or(matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ));
        let p = system.unwrap_or_else(|| Palette::for_main(dark, self.scheme));
        if self.save_failure.is_some() {
            return self.save_failure_view(p, cx).into_any_element();
        }
        let mut main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.pathbar(p, cx))
            .when(self.general.toolbar, |d| d.child(self.commands(p, cx)));
        let mut body = div().flex_1().min_h_0().flex();
        if self.vertical {
            body = body
                .child(self.tabs(p, cx))
                .child(self.splitter(Divider::Tabs, p, cx));
        } else {
            main = main.child(self.tabs(p, cx));
        }
        let mut right = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .relative()
            .overflow_hidden()
            .when(!p.contrast, |d| d.child(self.background.layer()));
        right = if self.tab().history.is_home() {
            right.child(self.home(p, cx))
        } else if self.tab().history.special().is_some() {
            right.child(self.special_view(p, cx))
        } else {
            let list = self.listing(p, cx);
            right.child(self.with_preview(list, p, cx))
        };
        body = body.child(right.child(self.status(p, cx)));
        self.confirm_tab_frame(window, cx);
        let main = self.with_right(main.child(body), p, cx);
        div()
            .id("explorer-pane")
            .role(gpui::Role::Group)
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .font_family("Yu Gothic UI")
            .text_size(px(13.))
            .line_height(px(19.))
            .text_color(rgb(p.text))
            .child(self.ops.paste_wait.watch_input())
            .capture_key_down(cx.listener(|this, event, _, _| this.ops.paste_wait.key_down(event)))
            .on_key_down(cx.listener(Self::key))
            .on_drag_move(cx.listener(Self::file_drag_move))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    if !this.dialog_open() {
                        this.focus_list(window, cx);
                        this.go(this.tab().mouse_back(this.general.mouse_history), cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    if !this.dialog_open() {
                        this.focus_list(window, cx);
                        this.go(Action::Forward, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, window, cx| {
                this.resize_pane(e, window, cx);
                if let Some((start, offset, scale)) = this.dragging {
                    if e.dragging() {
                        this.scroll_to(offset + (f32::from(e.position.y) - start) / scale, cx);
                    } else {
                        this.dragging = None;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.end_resize();
                    if this.dragging.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .when(!self.layout.secondary, |d| {
                d.child(self.title(p, window, cx))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(!self.layout.secondary, |d| {
                        d.child(self.sidebar(p, cx)).when(self.sidebar, |d| {
                            d.child(self.splitter(Divider::Side, p, cx))
                        })
                    })
                    .child(main),
            )
            .children(self.tab_overlay(p, cx))
            .children(self.panel_overlay(p, window, cx))
            .children(self.operation_overlay(p, window.viewport_size(), cx))
            .children(self.archive_overlay(p, cx))
            .when_some(
                self.identity
                    .visible_number()
                    .filter(|_| !p.contrast && self.background.show_border()),
                |d, id| {
                    let hue = ((id.saturating_sub(1) as f64 * 137.507764) % 360.) as f32 / 360.;
                    // 枠を上に重ねて描き、複数ウィンドウになっても一覧の位置をずらさない。
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .border_2()
                            .border_color(gpui::hsla(hue, 0.665, 0.5525, 1.)),
                    )
                },
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::colors::COLORS;
    use serde_json::json;

    #[test]
    fn main_hover_matches_settings_for_every_theme() {
        for &scheme in COLORS {
            for dark in [false, true] {
                let main = Palette::for_main(dark, scheme);
                let preview = palette(dark, scheme);
                assert_eq!(main.hover, preview.hover, "{}", scheme.key);
                assert_ne!(main.hover, main.bar, "{}", scheme.key);
                assert_ne!(main.hover, main.select, "{}", scheme.key);
                if dark {
                    assert_eq!(main.hover, 0x333334);
                }
            }
        }
    }

    #[test]
    fn switching_the_window_theme_does_not_leave_a_blue_highlight() {
        let theme =
            |key: &str| Palette::for_main(false, Explorer::scheme(&json!({"ThemeColorName":key})));
        let blue = theme("Blue");
        let red = theme("Red");
        let green = theme("Green");
        assert_eq!(blue.hover, 0xe5ecf2);
        assert_eq!(red.hover, 0xf3e5eb);
        assert_eq!(green.hover, 0xe6ece6);
        for other in [green, red, theme("Gray"), theme("Default")] {
            assert_ne!(other.accent, blue.accent);
            assert_ne!(other.select, blue.select);
        }
        assert_eq!(theme("Gray").hover, 0xececec);
        assert_eq!(theme("Blue").hover, blue.hover);
    }

    #[test]
    fn custom_hover_uses_the_preview_background_and_preserves_the_saved_selection() {
        let scheme = Explorer::scheme(&json!({
            "ThemeColorCode":"#E0BDDE",
            "ThemeSecondaryColorCode":"#FFB052A8",
            "ThemeThirdColorCode":"#F2DEF6"
        }));
        let p = Palette::for_main(false, scheme);
        assert_eq!(p.hover, palette(false, scheme).hover);
        assert_ne!(p.hover, Palette::for_main(false, Scheme::default()).hover);
        assert_eq!(p.select, 0xf2def6);
    }
}
