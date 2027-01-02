//! 通常版と同じく左側でページを切り替え、右側の本文だけをスクロールする。
//! 設定の下書きはウィンドウで一つ。タグとお気に入りは既存の編集画面を共用する。
use super::super::{
    background::Background,
    columns::Options,
    general::General,
    scrollbar::Vertical,
    split,
    view::{mix, palette},
};
use super::{Explorer, Language, Palette, Panel, button, glyph, line, tr};
use crate::{
    dates::Format,
    preferences::{
        Density,
        colors::{COLORS, Scheme},
    },
};
use gpui::{
    AnyElement, Context, Div, KeyDownEvent, MouseButton, Stateful, Window, WindowAppearance, div,
    prelude::*, px, rgb, rgba,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Section {
    #[default]
    General,
    Appearance,
    List,
    Home,
    Menu,
    Tags,
    Favorites,
    Guide,
    Changes,
    About,
}
use Section::{About, Appearance, Changes, Favorites, Guide, Home, List, Menu, Tags};

impl Section {
    const ALL: [Self; 10] = [
        Self::General,
        Appearance,
        List,
        Home,
        Menu,
        Tags,
        Favorites,
        Guide,
        Changes,
        About,
    ];

    fn info(self) -> (&'static str, &'static str) {
        let (icon, label) = match self {
            Self::General => ("\u{e713}", "全般"),
            Appearance => ("\u{e790}", "外観"),
            List => ("\u{e8a5}", "一覧とタブ"),
            Home => ("\u{e80f}", "ホーム"),
            Menu => ("\u{e712}", "右クリックメニュー"),
            Tags => ("\u{e8ec}", "タグ"),
            Favorites => ("\u{e734}", "お気に入り"),
            Guide => ("\u{e8a5}", "操作ガイド"),
            Changes => ("\u{e81c}", "更新履歴"),
            About => ("\u{e946}", "Fast Explorer について"),
        };
        (icon, tr(label))
    }

    fn panel(self) -> Panel {
        match self {
            Tags => Panel::Tags,
            Favorites => Panel::Favorites,
            Guide => Panel::Guide,
            Changes => Panel::Changes,
            _ => Panel::Settings,
        }
    }
}

#[derive(Default)]
struct Draft {
    general: General,
    options: Options,
    vertical: bool,
    scheme: Scheme,
    dark: Option<bool>,
    background: Background,
}

#[derive(Default)]
pub(super) struct Dialog {
    draft: Draft,
    page: Section,
    languages: bool,
    customize: bool,
    nav: Vertical,
    body: Vertical,
}

impl Dialog {
    pub(super) fn reset_scroll(&mut self) {
        self.body = Vertical::default();
    }

    fn reset(&mut self) {
        // 読み込み済みのタグやお気に入り、保存済みの列幅、タブ自体は消さない。
        self.draft = Draft::default();
        self.languages = false;
    }
}

fn group() -> Div {
    div().flex().flex_none().flex_col().gap(px(9.))
}
fn rule(p: Palette) -> Div {
    div().h(px(1.)).flex_none().my(px(8.)).bg(rgb(p.line))
}
fn hint(label: &'static str, p: Palette) -> Div {
    div().text_color(rgb(p.sub)).child(tr(label))
}

// スクロール外の選択肢も座標を経由せず、表示中の設定の下書きだけに反映する。
fn setting(
    item: Stateful<Div>,
    cx: &Context<Explorer>,
    edit: impl Fn(&mut Draft) + Copy + 'static,
) -> Stateful<Div> {
    let app = cx.weak_entity();
    item.on_a11y_action(gpui::AccessibleAction::Click, move |_, _, cx| {
        let _ = app.update(cx, |this, cx| this.edit_dialog(cx, |d| edit(&mut d.draft)));
    })
    .on_click(cx.listener(move |this, _, _, cx| this.edit_dialog(cx, |d| edit(&mut d.draft))))
}

fn checked(on: bool) -> gpui::Toggled {
    if on {
        gpui::Toggled::True
    } else {
        gpui::Toggled::False
    }
}

fn radio(id: &'static str, selected: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::RadioButton)
        .aria_label(tr(id))
        .aria_toggled(checked(selected))
        .cursor_pointer()
        .flex()
        .items_center()
        .min_h(px(28.))
        .gap(px(6.))
        .child(
            div()
                .flex_none()
                .size(px(16.))
                .rounded_full()
                .border_1()
                .border_color(rgb(if selected { p.accent } else { p.line }))
                .bg(rgb(p.bar))
                .flex()
                .items_center()
                .justify_center()
                .when(selected, |d| {
                    d.child(div().size(px(6.)).rounded_full().bg(rgb(p.text)))
                }),
        )
        .child(tr(id))
}

fn toggle(id: &'static str, on: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Switch)
        .aria_label(tr(id))
        .aria_toggled(checked(on))
        .cursor_pointer()
        .flex()
        .items_center()
        .min_h(px(28.))
        .gap(px(9.))
        .child(
            div()
                .flex_none()
                .w(px(40.))
                .h(px(20.))
                .flex()
                .items_center()
                .rounded_full()
                .px(px(4.))
                .border_1()
                .border_color(rgb(if on { p.accent } else { p.sub }))
                .bg(rgb(if on { p.accent } else { p.bar }))
                .when(on, |d| d.justify_end())
                .child(div().size(px(12.)).rounded_full().bg(rgb(if on {
                    p.ink()
                } else {
                    p.sub
                }))),
        )
        .child(div().flex_1().min_w_0().child(tr(id)))
}

fn field_button(id: &'static str, label: &'static str, p: Palette, primary: bool) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .accessibility_id(id)
        .aria_label(tr(label))
        .min_h(px(34.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(if primary { p.accent } else { p.line }))
        .text_color(rgb(if primary { p.ink() } else { p.text }))
        .bg(rgb(if primary { p.accent } else { p.bar }))
        .hover(move |d| {
            d.bg(rgb(if primary {
                mix(p.accent, p.surface, 8)
            } else {
                p.hover
            }))
        })
        .child(tr(label))
}

impl Explorer {
    pub(in crate::gui) fn save_failure_view(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        use crate::gui::profile::SaveFailure;
        use crate::language::fill;
        let (message, recovered) = match &self.save_failure {
            Some(SaveFailure::Pending(error)) => {
                (fill("設定を保存できません（{0}）", error), false)
            }
            Some(SaveFailure::Recovered(path)) => {
                (fill("別名で保存しました。{0}", path.display()), true)
            }
            None => return div(),
        };
        let mut actions = div().flex().flex_wrap().gap(px(8.)).justify_end();
        if !recovered {
            actions = actions
                .child(
                    field_button("retry-save", "再試行", p, true)
                        .px(px(14.))
                        .on_click(cx.listener(|this, _, w, cx| this.retry_close(w, cx))),
                )
                .child(
                    field_button("recover-settings", "設定のコピーを保存", p, false)
                        .px(px(14.))
                        .on_click(cx.listener(|this, _, _, cx| this.recover_settings(cx))),
                );
        }
        actions = actions
            .child(
                field_button(
                    "discard-settings",
                    if recovered {
                        "閉じる"
                    } else {
                        "保存せずに閉じる"
                    },
                    p,
                    false,
                )
                .px(px(14.))
                .on_click(|_, w, _| w.remove_window()),
            )
            .child(
                field_button("cancel-close", "キャンセル", p, false)
                    .px(px(14.))
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.save_failure = None;
                        this.focus_list(w, cx);
                    })),
            );
        div()
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .font_family("Yu Gothic UI")
            .text_size(px(14.))
            .text_color(rgb(p.text))
            .bg(rgb(p.bar))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                cx.stop_propagation();
                if event.keystroke.key == "escape" {
                    this.save_failure = None;
                    this.focus_list(w, cx);
                }
            }))
            .child(
                div()
                    .w_full()
                    .max_w(px(660.))
                    .p(px(22.))
                    .rounded(px(10.))
                    .bg(rgb(p.surface))
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(
                        div()
                            .id("settings-save-message")
                            .max_h(px(150.))
                            .overflow_y_scroll()
                            .child(message),
                    )
                    .child(actions),
            )
    }

    pub fn settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 分割表示中もダイアログは親に一つだけ表示し、左右とも入力を遮断する。
        if self.layout.secondary {
            cx.emit(split::Event::Settings);
            return;
        }
        if self.any_pane_blocked(cx) {
            return;
        }
        self.panels.settings = Some(Box::new(Dialog {
            draft: Draft {
                general: self.general,
                options: self.columns.options,
                vertical: self.vertical,
                scheme: self.scheme,
                dark: self.dark,
                background: self.background.draft(),
            },
            ..Dialog::default()
        }));
        self.show_panel(Panel::Settings, window, cx);
    }

    fn choose_page(&mut self, page: Section, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dialog) = &mut self.panels.settings {
            if page != dialog.page || self.panels.chapter.is_some() {
                dialog.reset_scroll();
            }
            dialog.page = page;
            dialog.languages = false;
            self.show_panel(page.panel(), window, cx);
        }
    }
    pub(super) fn settings_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_page(Section::General, window, cx);
    }

    pub(in crate::gui) fn accept_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(dialog) = self.panels.settings.take() else {
            return false;
        };
        let draft = dialog.draft;
        self.dark = draft.dark;
        self.scheme = draft.scheme;
        self.vertical = draft.vertical;
        self.columns.options = draft.options;
        self.general = draft.general;
        self.background.apply(&draft.background);
        self.close_panel(window, cx);
        self.sync_appearance(cx);
        cx.refresh_windows();
        true
    }

    pub(in crate::gui) fn choose_language(&mut self, lang: Language, cx: &mut Context<Self>) {
        lang.activate();
        self.edit_dialog(cx, |d| d.languages = false);
        cx.refresh_windows();
    }

    fn edit_dialog(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Dialog)) {
        if let Some(dialog) = &mut self.panels.settings {
            f(dialog);
            cx.notify();
        }
    }

    pub(in crate::gui) fn edit_general(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut General),
    ) {
        self.edit_dialog(cx, |d| f(&mut d.draft.general));
    }

    pub(in crate::gui) fn settings_image(&self) -> Background {
        self.panels
            .settings
            .as_ref()
            .map(|d| d.draft.background.clone())
            .unwrap_or_default()
    }

    pub(super) fn settings_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if let Some(dialog) = &mut self.panels.settings
            && dialog.languages
            && e.keystroke.key == "escape"
        {
            dialog.languages = false;
            cx.stop_propagation();
            cx.notify();
            return true;
        }
        false
    }

    fn general_switch(
        label: &'static str,
        general: General,
        field: fn(&mut General) -> &mut bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let mut snapshot = general;
        setting(toggle(label, *field(&mut snapshot), p), cx, move |draft| {
            *field(&mut draft.general) ^= true
        })
    }

    fn general_page(&self, dialog: &Dialog, p: Palette, cx: &mut Context<Self>) -> Div {
        let g = dialog.draft.general;
        let mut body = group().child(tr("言語")).child(
            div()
                .id("settings-language")
                .role(gpui::Role::Button)
                .aria_label(format!(
                    "{}  {}",
                    tr("言語"),
                    crate::language::current().name()
                ))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .w(px(220.))
                .h(px(29.))
                .px(px(10.))
                .bg(rgb(p.bar))
                .rounded(px(5.))
                .border_1()
                .border_color(rgb(p.line))
                .hover(move |d| d.bg(rgb(p.hover)))
                .child(crate::language::current().name())
                .child(
                    glyph(if dialog.languages {
                        "\u{e70e}"
                    } else {
                        "\u{e70d}"
                    })
                    .text_size(px(11.)),
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.edit_dialog(cx, |d| d.languages ^= true)),
                ),
        );
        if dialog.languages {
            let mut choices = div()
                .flex()
                .flex_col()
                .flex_none()
                .w(px(220.))
                .p(px(3.))
                .rounded(px(6.))
                .bg(rgb(p.bar))
                .border_1()
                .border_color(rgb(p.line));
            for (i, lang) in Language::all().enumerate() {
                choices = choices.child(
                    line(100 + i, lang.name(), p)
                        .role(gpui::Role::RadioButton)
                        .aria_label(lang.name())
                        .aria_toggled(checked(lang == crate::language::current()))
                        .when(lang == crate::language::current(), |d| d.bg(rgb(p.select)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.choose_language(lang, cx);
                        })),
                );
            }
            body = body.child(choices);
        }
        body.child(rule(p))
            .child(tr("サイドバー"))
            .child(Self::general_switch(
                "余白をクリックしてサイドバーを開閉する",
                g,
                |g| &mut g.toggle_blank,
                p,
                cx,
            ))
            .child(rule(p))
            .child(tr("マウス"))
            .child(Self::general_switch(
                "戻るボタンでフォルダーの履歴を戻る",
                g,
                |g| &mut g.mouse_history,
                p,
                cx,
            ))
            .child(hint(
                "オフの場合は親フォルダーへ移動します。進むボタンは履歴を進みます。",
                p,
            ))
            .child(rule(p))
            .child(tr("タッチパッド"))
            .child(Self::general_switch(
                "2本指スワイプで戻る・進む",
                g,
                |g| &mut g.swipe,
                p,
                cx,
            ))
            .child(hint("Windows 11 24H2以降の高精度タッチパッドで、右にスワイプすると戻り、左にスワイプすると進みます。", p))
    }

    fn appearance_page(&self, draft: &Draft, p: Palette, cx: &mut Context<Self>) -> Div {
        let mut body = group().child(tr("テーマ"));
        for (label, dark) in [
            ("システムに合わせる", None),
            ("ライト", Some(false)),
            ("ダーク", Some(true)),
        ] {
            body = body.child(setting(radio(label, draft.dark == dark, p), cx, move |d| {
                d.dark = dark
            }));
        }
        let mut colors = div().flex().flex_none().flex_wrap().gap(px(8.));
        for (i, scheme) in COLORS.iter().copied().enumerate() {
            let swatch = div()
                .id(("theme-color", i))
                .role(gpui::Role::RadioButton)
                .aria_label(scheme.display_name().to_owned())
                .aria_toggled(checked(draft.scheme == scheme))
                .size(px(40.))
                .flex_none()
                .rounded(px(5.))
                .bg(rgb(scheme.main.0))
                .border_1()
                .border_color(rgba(0x00000078))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|d| d.border_2())
                .when(draft.scheme == scheme, |d| {
                    d.child(
                        glyph("\u{e73e}")
                            .size(px(24.))
                            .text_size(px(14.))
                            .rounded_full()
                            .bg(rgba(0x00000090))
                            .text_color(rgb(0xffffff)),
                    )
                });
            colors = colors.child(setting(swatch, cx, move |draft| {
                draft.scheme = scheme;
                if p.dark && !p.contrast {
                    draft.dark = Some(false);
                }
            }));
        }
        body.child(rule(p))
            .child(tr("テーマカラー"))
            .child(div().text_color(rgb(p.sub)).child(format!(
                "{}  ({})",
                tr("ライトテーマで使用するアクセントカラーを選択してください。"),
                draft.scheme.display_name()
            )))
            .child(colors)
            .child(rule(p))
            .child(Self::general_switch(
                "コマンドバーを表示",
                draft.general,
                |g| &mut g.toolbar,
                p,
                cx,
            ))
            .child(setting(
                toggle(
                    "複数のウィンドウを開いたときに識別枠を表示",
                    draft.background.show_border(),
                    p,
                ),
                cx,
                |draft| draft.background.toggle_border(),
            ))
            .child(rule(p))
            .child(self.background_options(&draft.background, p, cx))
    }

    fn list_page(&self, dialog: &Dialog, p: Palette, cx: &mut Context<Self>) -> Div {
        let draft = &dialog.draft;
        let opts = draft.options;
        let mut body = group().child(
            div()
                .id("settings-toolbar")
                .flex()
                .items_center()
                .cursor_pointer()
                .gap(px(6.))
                .min_h(px(28.))
                .child(
                    glyph(if dialog.customize {
                        "\u{e70d}"
                    } else {
                        "\u{e76c}"
                    })
                    .text_size(px(10.)),
                )
                .child(tr("操作バーのボタンをカスタマイズ"))
                .on_click(
                    cx.listener(|this, _, _, cx| this.edit_dialog(cx, |d| d.customize ^= true)),
                ),
        );
        if dialog.customize {
            body = body.child(self.toolbar_options(&draft.general.toolbar_buttons, p, cx));
        }
        let choices = || div().flex_none().flex().flex_wrap().gap(px(14.));
        let mut density = choices();
        for (label, mode) in [
            ("コンパクト", Density::Compact),
            ("標準", Density::Standard),
            ("ゆったり", Density::Comfortable),
        ] {
            density = density.child(setting(
                radio(label, mode == opts.density, p),
                cx,
                move |d| d.options.density = mode,
            ));
        }
        let mut dates = choices();
        for (label, mode) in [
            ("アプリ", Format::App),
            ("システム", Format::System),
            ("汎用（秒付き）", Format::Universal),
        ] {
            dates = dates.child(setting(radio(label, mode == opts.dates, p), cx, move |d| {
                d.options.dates = mode
            }));
        }
        let mut order = group().child(tr("フォルダーの並び順"));
        for (label, explorer) in [
            ("常にフォルダーを先頭に表示（既定）", false),
            ("エクスプローラーと同じ順序にする", true),
        ] {
            order = order.child(setting(
                radio(label, draft.general.explorer_order == explorer, p),
                cx,
                move |d| d.general.explorer_order = explorer,
            ));
        }
        let mut select = choices();
        for (label, name_only) in [("先頭列のみ", true), ("行全体", false)] {
            select = select.child(setting(
                radio(label, draft.general.name_only == name_only, p),
                cx,
                move |d| d.general.name_only = name_only,
            ));
        }
        let mut tabs = choices();
        for (label, vertical) in [("横タブ", false), ("縦タブ", true)] {
            tabs = tabs.child(setting(
                radio(label, draft.vertical == vertical, p),
                cx,
                move |d| d.vertical = vertical,
            ));
        }
        body.child(tr("詳細一覧"))
            .child(density)
            .child(setting(toggle("横罫線を表示", opts.horizontal, p), cx, |draft| {
                draft.options.horizontal ^= true
            }))
            .child(setting(toggle("縦罫線を表示", opts.vertical, p), cx, |draft| {
                draft.options.vertical ^= true
            }))
            .child(rule(p))
            .child(order)
            .child(hint(
                if draft.general.explorer_order {
                    "昇順ではフォルダーを先頭、降順ではファイルを先頭に表示します。"
                } else {
                    "昇順・降順に関係なく、フォルダーを先頭に表示します。"
                },
                p,
            ))
            .child(rule(p))
            .child(tr("選択する列"))
            .child(select)
            .child(hint(if draft.general.name_only {
                "名前列を強調します。サイズや日時の列からドラッグすると矩形選択できます。"
            } else {
                "選択した行全体を強調します。項目の右クリックやダブルクリックは名前列で操作します。"
            },p))
            .child(rule(p))
            .child(tr("日時の表示形式"))
            .child(dates)
            .child(div().text_color(rgb(p.sub)).child(crate::language::fill("例　{0}", crate::dates::Clock::new(opts.dates).example())))
            .child(rule(p))
            .child(tr("タブの配置"))
            .child(tabs)
            .child(Self::general_switch(
                "新規タブを選択中のタブの直後に追加",
                draft.general,
                |g| &mut g.after,
                p,
                cx,
            ))
    }

    fn recent_folder_limit(g: General, p: Palette, cx: &Context<Self>) -> Div {
        let adjust = |id, label, delta: i32| {
            let next = g.recent_folders.saturating_add_signed(delta as isize);
            let enabled = (1..=General::MAX_RECENT_FOLDERS).contains(&next);
            field_button(id, label, p, false)
                .w(px(34.))
                .when(enabled, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_general(cx, |g| g.set_recent_folders(next));
                    }))
                })
                .when(!enabled, |d| d.opacity(0.45).cursor_default())
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(tr("最近使用したフォルダーの記憶数（1～10）")),
            )
            .child(adjust("recent-less", "−", -1))
            .child(
                div()
                    .w(px(28.))
                    .text_center()
                    .child(g.recent_folders.to_string()),
            )
            .child(adjust("recent-more", "+", 1))
    }

    fn settings_location(&self, p: Palette) -> Div {
        let mut section = group().child(rule(p)).child(tr("設定の保存先"));
        if let Some(file) = self.profile.session_path() {
            section = section.child(
                div()
                    .text_color(rgb(p.sub))
                    .child(file.display().to_string()),
            );
            if let Some(path) = file.to_str() {
                let path = path.to_owned();
                section = section.child(
                    field_button("copy-settings-path", "パスをコピー", p, false)
                        .w(px(160.))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(path.clone()));
                        }),
                );
            }
        }
        if (self.profile.session_path().is_none() || self.profile.preferences_only)
            && self.profile.warning.is_none()
        {
            section = section.child(hint("このウィンドウのセッションは保存されません。", p));
        }
        if let Some(warning) = &self.profile.warning {
            section = section.child(div().child(warning.clone()));
        }
        section
    }

    fn settings_content(&self, dialog: &Dialog, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let section = dialog.page;
        let draft = &dialog.draft;
        let g = draft.general;
        let body = div()
            .id(("settings-body", section as usize))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(9.))
            .pt(px(14.))
            .pb(px(9.));
        let fields = match section {
            Section::General => self.general_page(dialog, p, cx),
            Appearance => self.appearance_page(draft, p, cx),
            List => self.list_page(dialog, p, cx),
            Home => group()
                .child(tr("ホームに表示する"))
                .child(Self::general_switch(
                    "クイック アクセス",
                    g,
                    |g| &mut g.quick,
                    p,
                    cx,
                ))
                .when(g.quick, |d| d.child(Self::recent_folder_limit(g, p, cx)))
                .child(Self::general_switch("PC", g, |g| &mut g.pc, p, cx))
                .child(Self::general_switch(
                    "ネットワークの場所",
                    g,
                    |g| &mut g.network,
                    p,
                    cx,
                ))
                .child(Self::general_switch(
                    "最近使用したファイル",
                    g,
                    |g| &mut g.recent,
                    p,
                    cx,
                )),
            Menu => group()
                .child(Self::general_switch(
                    "従来のWindowsメニューを表示",
                    g,
                    |g| &mut g.legacy,
                    p,
                    cx,
                ))
                .child(rule(p))
                .child(self.menu_options(g.menu, p, cx)),
            Tags | Favorites => {
                let panel = section.panel();
                let items = div()
                    .id("settings-library")
                    .child(self.edit_library(panel, p, cx));
                return self
                    .panel_input(body, panel, p)
                    .child(dialog.body.wrap(items, p))
                    .into_any_element();
            }
            Guide | Changes => {
                return self
                    .help(body, &dialog.body, section == Guide, p, cx)
                    .into_any_element();
            }
            About => group()
                .child(
                    div()
                        .text_size(px(19.))
                        .child(concat!("Fast Explorer  ", env!("CARGO_PKG_VERSION"))),
                )
                .child(
                    div()
                        .text_color(rgb(p.sub))
                        .child("Rust  /  GPUI  /  Windows 11"),
                )
                .child(
                    field_button("about-changelog", "更新履歴", p, false)
                        .w(px(160.))
                        .on_click(cx.listener(|this, _, w, cx| this.choose_page(Changes, w, cx))),
                )
                .child(self.settings_location(p)),
        };
        dialog.body.wrap(body.child(fields), p).into_any_element()
    }

    pub(super) fn settings_overlay(
        &self,
        dialog: &Dialog,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let size = window.viewport_size();
        let width = dimension(size.width.into(), 680., 1170.);
        let height = dimension(size.height.into(), 345., 900.);
        let compact = width < 630.;
        let nav_width = if compact {
            48.
        } else {
            (width * 0.225).clamp(186., 248.)
        };
        let gutter = if compact { 10. } else { 24. };
        let dark = dialog.draft.dark.unwrap_or(matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ));
        let p =
            crate::gui::contrast::system().unwrap_or_else(|| palette(dark, dialog.draft.scheme));
        let head = div()
            .flex()
            .flex_none()
            .h(px(48.))
            .items_center()
            .pl(px(15.))
            .pr(px(4.))
            .gap(px(13.))
            .child(glyph("\u{e8b7}"))
            .child(div().flex_1().child(tr("設定")))
            .child(
                button("settings-x", "\u{e8bb}", p)
                    .role(gpui::Role::Button)
                    .aria_label(tr("閉じる"))
                    .w(px(42.))
                    .h(px(34.))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.accept_settings(window, cx);
                    })),
            );
        let mut nav = div()
            .id("settings-nav")
            .role(gpui::Role::TabList)
            .aria_label(tr("設定"))
            .aria_orientation(gpui::Orientation::Vertical)
            .flex()
            .flex_col()
            .p(px(4.))
            .gap(px(2.));
        for section in Section::ALL {
            let (icon, title) = section.info();
            let active = section == dialog.page;
            let pane = cx.weak_entity();
            nav = nav.child(
                div()
                    .id(("settings-page", section as usize))
                    .role(gpui::Role::Tab)
                    .accessibility_id(format!("Settings.Page.{}", section as usize))
                    .aria_label(title)
                    .aria_selected(active)
                    .on_a11y_action(gpui::AccessibleAction::Click, move |_, w, cx| {
                        let _ = pane.update(cx, |this, cx| this.choose_page(section, w, cx));
                    })
                    .flex()
                    .flex_none()
                    .min_h(px(38.))
                    .items_center()
                    .gap(px(8.))
                    .pr(px(6.))
                    .py(px(5.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(active, |d| d.bg(rgb(p.select)))
                    .when(!active, |d| d.hover(move |s| s.bg(rgb(p.hover))))
                    .child(
                        div()
                            .w(px(3.))
                            .h(px(16.))
                            .rounded_full()
                            .when(active, |d| d.bg(rgb(p.accent))),
                    )
                    .child(glyph(icon))
                    .when(!compact, |d| d.child(div().min_w_0().flex_1().child(title)))
                    .on_click(cx.listener(move |this, _, w, cx| this.choose_page(section, w, cx))),
            );
        }
        let nav = div()
            .flex()
            .w(px(nav_width))
            .flex_none()
            .child(dialog.nav.wrap(nav, p));
        let mut footer = div()
            .flex()
            .flex_none()
            .min_h(px(58.))
            .items_center()
            .px(px(gutter))
            .gap(px(12.))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(
                field_button("settings-reset", "既定値に戻す", p, false)
                    .w(px(125.))
                    .on_click(cx.listener(|this, _, _, cx| this.edit_dialog(cx, Dialog::reset))),
            );
        let mut note = div()
            .flex_1()
            .min_w_0()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(rgb(p.sub));
        if width - nav_width > 560. {
            note = note
                .child(
                    div()
                        .truncate()
                        .child(tr("閉じる・×・Alt+F4 で全ページを保存")),
                )
                .child(div().truncate().child(tr(
                    "Esc・外側クリックで取消（言語・タグ・お気に入りを除く）",
                )));
        }
        footer = footer.child(note).child(
            field_button("settings-close", "閉じる", p, true)
                .w(px(112.))
                .on_click(cx.listener(|this, _, w, cx| {
                    this.accept_settings(w, cx);
                })),
        );
        let area = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .bg(rgb(p.surface))
            .border_l_1()
            .border_color(rgb(p.line))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .flex_col()
                    .px(px(gutter))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .h(px(62.))
                            .pt(px(9.))
                            .border_b_1()
                            .border_color(rgb(p.line))
                            .text_size(px(21.))
                            .line_height(px(28.))
                            .child(dialog.page.info().1),
                    )
                    .child(self.settings_content(dialog, p, cx)),
            )
            .child(footer);
        let panel = div()
            .id("settings-panel")
            .role(gpui::Role::Dialog)
            .accessibility_id("Settings")
            .aria_label(tr("設定"))
            .flex()
            .flex_col()
            .w(px(width))
            .h(px(height))
            .bg(rgb(p.bar))
            .text_color(rgb(p.text))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(p.line))
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(head)
            .child(div().flex().flex_1().min_h_0().child(nav).child(area));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000055))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, w, cx| {
                    this.close_panel(w, cx);
                    cx.stop_propagation();
                }),
            )
            .child(panel)
            .into_any_element()
    }
}

fn dimension(available: f32, minimum: f32, maximum: f32) -> f32 {
    (available - 44.)
        .clamp(minimum, maximum)
        .min((available - 16.).max(1.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_pages_and_notice_use_the_active_language() {
        for language in Language::all().skip(1) {
            language.with_active(|| {
                for page in Section::ALL {
                    let original = Language::parse("ja-JP").with_active(|| page.info().1);
                    assert_ne!(page.info().1, original);
                }
                for label in [
                    "コマンドバーを表示",
                    "適用",
                    "Esc・外側クリックで取消（言語・タグ・お気に入りを除く）",
                ] {
                    assert_ne!(tr(label), label);
                }
            });
        }
    }

    #[test]
    fn settings_fit_the_window_and_keep_both_footer_buttons_visible() {
        for (size, expected) in [(500., 484.), (680., 664.), (1100., 1056.), (1800., 1170.)] {
            assert_eq!(dimension(size, 680., 1170.), expected);
        }
        assert_eq!(dimension(1080., 345., 900.), 900.);
    }

    #[test]
    fn dialog_reset_and_cancel_do_not_mutate_the_shared_background() {
        let saved = Background::default();
        let mut dialog = Dialog::default();
        dialog.draft.background = saved.draft();
        dialog.draft.background.toggle_border();
        assert_ne!(dialog.draft.background.show_border(), saved.show_border());
        dialog.reset();
        assert_eq!(dialog.draft.background.show_border(), saved.show_border());
        dialog.draft.background.toggle_border();
        saved.apply(&dialog.draft.background);
        assert!(!saved.show_border());
    }

    #[test]
    fn theme_changes_affect_the_draft_palette_and_keep_dark_mode_neutral() {
        let blue = palette(false, Scheme::default());
        assert_eq!(blue.accent, 0x0064af);
        assert_eq!(blue.surface, 0xf7fbfe);
        for &scheme in COLORS {
            let light = palette(false, scheme);
            assert_ne!(light.surface, light.bar);
            assert_eq!(palette(true, scheme).surface, 0x2e2e2f);
            assert_ne!(light.accent, light.surface);
        }
    }
}
