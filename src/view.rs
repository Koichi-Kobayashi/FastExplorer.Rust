//! eguiの座標はDPI補正済み。見出しと各行は同じ列幅を使う。
use crate::language::tr;
mod accessibility;
mod archive_progress;
mod breadcrumbs;
mod cloud_status;
mod delete;
mod divider;
pub mod favorites;
mod file_drag;
pub mod grid;
pub mod groups;
mod home;
mod marquee;
pub mod preferences;
pub mod recycle;
mod rename;
mod scroll;
mod sidebar;
pub mod sort_file;
mod tabs;
pub mod tags;
mod theme;
pub mod title;
mod toolbar;

use crate::{
    app::{Action, Edit, EditKind, Explorer, IconCache, Message, RowClick, Tab},
    columns::{self, Change, Layout, Widths},
    context_menu, keyboard,
    type_ahead::Input,
};
use eframe::egui::{
    self, Align2, Color32 as Color, FontFamily, FontId, Id, Rect, Response, Sense, TextEdit, Ui,
    UiBuilder, pos2, vec2,
};
use fast_explorer::{
    entries::{Column, Entry, display_size},
    navigation::{Direction, breadcrumbs},
    shell::NewItem,
};
pub(crate) use scroll::ScrollArea;
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

pub(crate) const PANE: f32 = 250.0;
const TABS: f32 = 40.0;
const ADDRESS: f32 = 42.0;
const COMMANDS: f32 = 44.0;
const HEADER: f32 = 29.0;
const STATUS: f32 = 27.0;
const ICON_FONT: &str = "Fluent";

fn load_font(fonts: &mut egui::FontDefinitions, name: &str, files: &[(&str, u32)]) {
    // Windowsにあるフォントを利用し、配布物には含めない。
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
        .join("Fonts");
    // TTCには複数の書体が入っている。各ファイルのUI用の書体を番号で選ぶ。
    if let Some((bytes, index)) = files
        .iter()
        .find_map(|&(f, index)| Some((std::fs::read(dir.join(f)).ok()?, index)))
    {
        let mut data = egui::FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert(name.into(), data.into());
    }
}

// 表示言語の復元を待たずに読み込める4種類。起動時は既存のワーカーで準備する。
pub fn common_fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    for (name, files) in [
        ("Emoji", &[("seguiemj.ttf", 0)][..]),
        (
            "Japanese",
            &[("YuGothM.ttc", 1), ("meiryo.ttc", 2), ("msgothic.ttc", 1)][..],
        ),
        ("UI", &[("segoeui.ttf", 0)][..]),
        (ICON_FONT, &[("SegoeIcons.ttf", 0), ("segmdl2.ttf", 0)][..]),
    ] {
        load_font(&mut fonts, name, files);
    }
    fonts
}

pub fn install_fonts(ctx: &egui::Context) {
    install_prepared_fonts(ctx, common_fonts());
}

// Segoe UI や日本語書体にない補助平面の文字（例：𐐀）を使う窓だけが対象。
// 字形の検索中はフォントのロックがあるので、読み込みは描画後に一度だけ依頼する。
pub fn enable_symbol_fallback(ctx: &egui::Context) {
    use egui::epaint::text::{FallbackRequest, FontInsert, FontPriority, InsertFontFamily};
    use std::sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    };
    const IDLE: u8 = 0;
    const REQUESTED: u8 = 1;
    const STARTED: u8 = 2;

    let state = Arc::new(AtomicU8::new(IDLE));
    let missing = state.clone();
    ctx.add_font_provider(Arc::new(move |request: &FallbackRequest<'_>| {
        if *request.family == FontFamily::Proportional
            && matches!(
                request.cluster.chars().next(),
                Some('\u{10000}'..='\u{1ffff}')
            )
        {
            let _ = missing.compare_exchange(IDLE, REQUESTED, Ordering::Relaxed, Ordering::Relaxed);
        }
        None
    }));
    ctx.on_end_pass(
        "symbol_fallback",
        Arc::new(move |ui| {
            if state.load(Ordering::Relaxed) != REQUESTED {
                return;
            }
            state.store(STARTED, Ordering::Relaxed);
            let ctx = ui.ctx().clone();
            let _ = std::thread::Builder::new()
                .name("symbol-font".into())
                .spawn(move || {
                    let path = PathBuf::from(
                        std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()),
                    )
                    .join("Fonts")
                    .join("seguisym.ttf");
                    if let Ok(bytes) = std::fs::read(path) {
                        ctx.add_font(FontInsert::new(
                            "Segoe UI Symbol",
                            egui::FontData::from_owned(bytes),
                            vec![InsertFontFamily {
                                family: FontFamily::Proportional,
                                priority: FontPriority::Lowest,
                            }],
                        ));
                        ctx.request_repaint();
                    }
                });
        }),
    );
}

pub fn install_prepared_fonts(ctx: &egui::Context, mut fonts: egui::FontDefinitions) {
    let language = crate::language::current();
    if let Some(font) = language.font() {
        load_font(&mut fonts, "Language", &[font]);
    }
    if language.code() == "hi-IN" {
        load_font(&mut fonts, "Hindi", &[("Nirmala.ttf", 0)]);
    }
    // 読込順と検索順は別。従来どおりSegoe UI、言語固有の書体、日本語、絵文字の順に探す。
    for name in ["Emoji", "Japanese", "Language", "Hindi", "UI", ICON_FONT] {
        if !fonts.font_data.contains_key(name) {
            continue;
        }
        let family = if name == ICON_FONT {
            FontFamily::Name(ICON_FONT.into())
        } else {
            FontFamily::Proportional
        };
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, name.into());
    }
    ctx.set_fonts(fonts);
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        style.animation_time = 0.08;
        style.override_font_id = Some(FontId::proportional(14.0));
    });
}

#[derive(Clone, Copy)]
struct Palette {
    window: Color,
    bar: Color,
    header: Color,
    list: Color,
    stroke: Color,
    selection: Color,
    active_tab: Color,
    text: Color,
    muted: Color,
    accent: Color,
    hover: Color,
}

impl Palette {
    // 設定と確認画面で一覧と同じテーマを使う。明暗が変わるときにも再適用する。
    fn style(self, style: &mut egui::Style) {
        let v = &mut style.visuals;
        v.window_fill = self.list;
        v.panel_fill = self.bar;
        v.window_stroke = (1., self.stroke).into();
        v.extreme_bg_color = if v.dark_mode || theme::high_contrast() {
            self.window
        } else {
            Color::WHITE
        };
        v.faint_bg_color = self.header;
        v.hyperlink_color = self.accent;
        v.selection.bg_fill = self.active_tab;
        v.selection.stroke = (1., self.text).into();
        for (w, fill) in [
            (&mut v.widgets.noninteractive, self.list),
            (&mut v.widgets.inactive, self.bar),
            (&mut v.widgets.hovered, self.header),
            (&mut v.widgets.active, self.active_tab),
            (&mut v.widgets.open, self.active_tab),
        ] {
            w.weak_bg_fill = fill;
            w.bg_fill = fill;
            w.bg_stroke = (1., self.stroke).into();
            w.fg_stroke = (1., self.text).into();
            w.corner_radius = 5.into();
            w.expansion = 0.;
        }
        v.widgets.hovered.bg_stroke.color = self.accent;
    }

    // WPF版のUpdateFileDetailsPaletteに合わせる。
    #[cfg(test)]
    fn new(dark: bool) -> Self {
        Self::themed(dark, Default::default())
    }

    fn themed(dark: bool, colors: crate::preferences::colors::Scheme) -> Self {
        theme::palette(dark, colors)
    }

    fn base(dark: bool, colors: crate::preferences::colors::Scheme) -> Self {
        if dark {
            Self {
                window: Color::from_gray(30),
                bar: Color::from_rgb(37, 37, 38),
                header: Color::from_rgb(41, 41, 42),
                list: Color::from_rgb(46, 46, 47),
                stroke: Color::from_rgb(63, 63, 70),
                selection: Color::from_white_alpha(25),
                active_tab: Color::from_white_alpha(32),
                text: Color::from_gray(244),
                muted: Color::from_gray(190),
                accent: Color::from_rgb(110, 193, 255),
                hover: Color::from_white_alpha(16),
            }
        } else {
            Self {
                window: colors.main,
                bar: colors.bar,
                header: colors.secondary,
                list: colors.bar.lerp_to_gamma(Color::WHITE, 0.5),
                stroke: colors.bar.lerp_to_gamma(Color::BLACK, 0.14),
                selection: Color::from_rgba_unmultiplied(0, 100, 175, 28),
                active_tab: colors.bar.lerp_to_gamma(Color::from_rgb(0, 120, 212), 0.20),
                text: Color::from_gray(29),
                muted: Color::from_gray(90),
                accent: Color::from_rgb(0, 100, 175),
                hover: Color::from_black_alpha(10),
            }
        }
    }
}

pub fn apply_theme(ui: &Ui, app: &Explorer) {
    let language = app.display_language;
    if language.activate().font() != language.font() {
        install_fonts(ui.ctx());
    }
    let dark = ui.visuals().dark_mode;
    let p = Palette::themed(dark, app.preferences.scheme);
    let selected = if theme::high_contrast() {
        p.active_tab
    } else if dark {
        Color::from_gray(73)
    } else {
        p.window
    };
    crate::context_menu::theme::update(
        ui.pixels_per_point(),
        [p.bar, selected, p.stroke, p.text, p.muted, p.accent],
    );
    if ui.ctx().global_style().visuals.window_fill != p.list
        || ui.ctx().global_style().visuals.panel_fill != p.bar
        || ui.ctx().global_style().visuals.faint_bg_color != p.header
        || ui.ctx().global_style().visuals.hyperlink_color != p.accent
    {
        ui.ctx().global_style_mut(|style| p.style(style));
    }
}

pub fn same_click_area(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= 4.0 && (a.1 - b.1).abs() <= 4.0
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.0), h.max(0.0)))
}
fn strip(r: Rect, y: f32, h: f32) -> Rect {
    rect(r.left(), y, r.width(), h)
}

fn label(ui: &Ui, r: Rect, value: &str, color: Color, size: f32) {
    if r.is_positive() {
        ui.painter_at(r).text(
            r.left_center(),
            Align2::LEFT_CENTER,
            value,
            FontId::proportional(size),
            color,
        );
    }
}

// 描画が返す実幅を再利用する。日本語・絵文字でもバイト数や文字数から幅を推測しない。
fn file_name_label(ui: &Ui, field: Rect, name: &str, color: Color, size: f32) -> bool {
    if !field.is_positive() {
        return true;
    }
    let bounds = ui.painter_at(field).text(
        field.left_center(),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(size),
        color,
    );
    bounds.width() > field.width()
}

pub(crate) fn glyph(ui: &Ui, r: Rect, icon: char, color: Color, size: f32) {
    // 左右分割の記号はフォントによって矢印になるため、枠と中央線で描く。
    if icon == '\u{e89f}' {
        let frame = Rect::from_center_size(r.center(), vec2(size, size * 0.8));
        ui.painter_at(r)
            .rect_stroke(frame, 2., (1., color), egui::StrokeKind::Inside);
        ui.painter_at(r)
            .vline(frame.center().x, frame.y_range(), (1., color));
        return;
    }
    ui.painter_at(r).text(
        r.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::new(size, FontFamily::Name(ICON_FONT.into())),
        color,
    );
}

fn hit(ui: &Ui, r: Rect, id: Id, name: &str) -> Response {
    let response = ui.interact(r, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response
}

fn tool(ui: &Ui, p: Palette, r: Rect, icon: char, name: &str, enabled: bool) -> bool {
    tool_response(ui, p, r, icon, name, enabled).clicked() && enabled
}

fn tool_response(ui: &Ui, p: Palette, r: Rect, icon: char, name: &str, enabled: bool) -> Response {
    let b = if enabled {
        hit(ui, r, ui.scope_id().with(name), name)
    } else {
        ui.interact(r, ui.scope_id().with(name), Sense::hover())
    };
    if enabled && b.hovered() {
        ui.painter().rect_filled(r, 5, p.hover);
    }
    glyph(
        ui,
        r,
        icon,
        if enabled {
            p.text
        } else {
            p.muted.gamma_multiply(0.42)
        },
        16.0,
    );
    b.on_hover_text(name)
}

fn child(ui: &mut Ui, r: Rect, id: &str) -> Ui {
    let mut sub = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    sub.set_clip_rect(ui.clip_rect().intersect(r));
    sub.spacing_mut().item_spacing = egui::Vec2::ZERO;
    sub
}

// 背景はダイアログ側で暗くするので、ここでは操作だけを無効にする。
// disable() 後も生のマウスイベントは読める。独自のドラッグ処理でも
// is_enabled() を確認し、手前のダイアログにイベントを残す。
pub(super) fn disable_background(ui: &mut Ui) {
    let opacity = ui.opacity();
    ui.disable();
    ui.set_opacity(opacity);
}

#[derive(Default)]
pub struct Screen {
    title_icon: Option<egui::TextureHandle>,
    pub swipe_area: Option<Rect>,
    pub split: bool,
    pub inactive: bool,
    pub external: Option<crate::file_drop::ole::Hover>,
    file_drag: file_drag::FileDrag,
    sidebar_divider: divider::Divider,
    tab_divider: divider::Divider,
    tabs: tabs::Strip,
    delete_focus: delete::Focus,
    trail: Trail,
    column_drag: Option<ColumnDrag>,
    marquee: marquee::Marquee,
    focused_edit: Option<u64>,
    // 前フレームで実際に描画した編集枠。ペインごとに管理し、画面外の部分は含めない。
    rename_field: std::cell::Cell<Option<(Id, Rect)>>,
    focused_command: Option<u64>,
    published: Option<(u64, u64)>,
    first_layout_logged: bool,
    pub(crate) composing: bool,
    modal_ime: Option<Id>,
    preedit: String,
    shortcuts: Vec<Message>,
    page: isize,
    stride: isize,
    pub visible_rows: std::ops::Range<usize>,
}

impl Screen {
    #[cfg(test)]
    pub(crate) fn list_body(&self) -> Rect {
        // 描画した本文だけを返す。swipe_area と違い、縦横のバーは含まない。
        self.delete_focus.body.expect("一覧を描画してから参照する")
    }

    // eguiは画面を描く前にEscでフォーカスを外す。IMEの変換中だけは先に
    // Enter・Esc・Tabを取り除き、変換候補や確定文字はそのまま入力欄に渡す。
    pub fn edit_input(&self, input: &mut egui::RawInput) {
        // egui は Ctrl+W を単語削除としても扱う。アプリの「タブを閉じる」を
        // 編集中に押しても、タブと入力途中の文字の両方を残す。
        input.events.retain(|event| {
            !matches!(event, egui::Event::Key { key: egui::Key::W, modifiers, pressed: true, .. }
                if modifiers.ctrl && !modifiers.alt && !modifiers.shift)
        });
        if self.composing
            || input
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::Ime(_)))
        {
            Self::protect_ime_keys(input);
        }
    }

    // ダイアログの入力欄は一覧のインライン編集とは別。変換を開始した欄だけを
    // 記憶し、次のフレームで候補移動キーだけが届いた場合も欄外への移動を防ぐ。
    pub(crate) fn modal_input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        use egui::{Event, ImeEvent, text_edit::TextEditState};
        let previous = self.modal_ime.take();
        let received = input.events.iter().any(|e| matches!(e, Event::Ime(_)));
        if previous.is_none() && !received {
            return;
        }
        let Some(id) = ctx.memory(|m| m.focused()) else {
            return;
        };
        if previous == Some(id) {
            self.modal_ime = previous;
        } else if !received || TextEditState::load(ctx, id).is_none() {
            return;
        }
        for event in &input.events {
            match event {
                Event::Ime(ImeEvent::Preedit { text, .. }) => {
                    self.modal_ime = (!text.is_empty()).then_some(id);
                }
                Event::Ime(_) | Event::WindowFocused(false) => self.modal_ime = None,
                _ => {}
            }
        }
        Self::protect_ime_keys(input);
    }

    fn protect_ime_keys(input: &mut egui::RawInput) {
        use egui::{Event, Key};
        input.events.retain(|event| {
            !matches!(
                event,
                Event::Key {
                    key: Key::Enter | Key::Escape | Key::Tab,
                    pressed: true,
                    ..
                }
            )
        });
    }

    pub fn shortcuts(&mut self, input: &mut egui::RawInput, ctx: &egui::Context) {
        // 省略した階層のメニューを操作中は、Enter や Esc を背後の一覧に送らない。
        if self.trail.menu_open {
            return;
        }
        use egui::{Event, ImeEvent, Key};
        let mut modifiers = ctx.input(|i| i.modifiers);
        let mut nav = sidebar::focus(ctx);
        let delete_here = self
            .delete_focus
            .input(input, ctx, self.focused_edit.is_some());
        let when = Instant::now();
        let ime =
            !self.preedit.is_empty() || input.events.iter().any(|e| matches!(e, Event::Ime(_)));
        // 変換中のEnterやBackspaceは一覧に渡さない。確定文字だけを通常入力と同じ順で渡す。
        input.events.retain(|event| {
            if matches!(
                event,
                Event::PointerButton { pressed: true, .. } | Event::WindowFocused(false)
            ) {
                nav = None;
            }
            if let Some(focus) = nav
                && !ime
                && let Event::Key {
                    key,
                    pressed: true,
                    modifiers: keys,
                    ..
                } = event
                && keys.is_none()
            {
                self.tabs.focused = false;
                modifiers = *keys;
                match key {
                    Key::ArrowLeft | Key::ArrowRight if focus == sidebar::Focus::Toggle => {
                        self.shortcuts.push(Message::Pane(*key == Key::ArrowRight));
                        return false;
                    }
                    // egui がフォーカス移動とボタンの実行を行う。一覧では開かない。
                    Key::Enter | Key::Space | Key::ArrowUp | Key::ArrowDown => return true,
                    Key::Escape => {
                        if !egui::Popup::is_any_open(ctx) {
                            self.shortcuts.push(Message::Pane(false));
                        }
                        return true;
                    }
                    _ => {}
                }
            }
            if self.tabs.handle(event, &mut self.shortcuts) {
                if !self.tabs.focused {
                    self.delete_focus.return_to_list();
                }
                return false;
            }
            if let Event::ModifiersChanged(m) | Event::Key { modifiers: m, .. } = event {
                modifiers = *m;
            }
            let text = match event {
                // サイドボタンは押下だけで移動する。対応する解放も一覧に渡さない。
                Event::PointerButton {
                    button: egui::PointerButton::Extra1 | egui::PointerButton::Extra2,
                    pressed: false,
                    ..
                } => return false,
                Event::Key {
                    key: Key::Space,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } if !ime && modifiers.is_none() => {
                    if !repeat {
                        self.shortcuts.push(Message::SortSpace(when));
                    }
                    return false;
                }
                // 同じ打鍵から生成された文字イベントを先頭一致検索に二重で渡さない。
                Event::Text(text) if !ime && text == " " && modifiers.is_none() => return false,
                Event::WindowFocused(false) => {
                    self.preedit.clear();
                    self.shortcuts.push(Message::TypeAhead(Input::Reset, when));
                    return true;
                }
                Event::Ime(ImeEvent::Preedit { text, .. }) => {
                    self.preedit.clone_from(text);
                    return false;
                }
                Event::Ime(ImeEvent::Commit(text)) => {
                    self.preedit.clear();
                    text
                }
                Event::Text(text) if !ime && !modifiers.ctrl && !modifiers.alt && text == "/" => {
                    self.shortcuts.push(Message::Command);
                    return false;
                }
                Event::Text(text) if !ime && !modifiers.ctrl && !modifiers.alt => text,
                Event::Key { pressed: true, .. } if ime => return false,
                Event::Key {
                    key: Key::Backspace,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.is_none() => {
                    self.tabs.focused = false;
                    self.shortcuts
                        .push(Message::TypeAhead(Input::Backspace, when));
                    return false;
                }
                _ => {
                    if let Some(key) = keyboard::command(event, self.page.max(1), self.stride) {
                        // ドラッグ中は元の選択を残す。Esc 自体は各ドラッグ処理にも渡す。
                        if matches!(key, keyboard::Key::ClearSelection) {
                            if !self.marquee.active() && self.column_drag.is_none() {
                                self.shortcuts.push(Message::Keyboard(key));
                            }
                            return true;
                        }
                        if matches!(key, keyboard::Key::PermanentDelete | keyboard::Key::Recycle)
                            && (!delete_here
                                || nav.is_some()
                                || self.tabs.focused
                                || !self.shortcuts.is_empty())
                        {
                            return false;
                        }
                        if matches!(
                            key,
                            keyboard::Key::MouseBack
                                | keyboard::Key::Up
                                | keyboard::Key::Forward
                                | keyboard::Key::Back
                                | keyboard::Key::Refresh
                        ) {
                            self.tabs.focused = false;
                            self.delete_focus.return_to_list();
                        }
                        self.shortcuts.push(Message::Keyboard(key));
                        return false;
                    }
                    return true;
                }
            };
            if !text.is_empty() && !text.chars().any(char::is_control) {
                self.shortcuts
                    .push(Message::TypeAhead(Input::Text(text.clone()), when));
            }
            false
        });
    }

    pub fn draw(&mut self, ui: &mut Ui, app: &mut Explorer) -> Vec<Message> {
        if self.modal_ime.is_some() && !app.modal_open() {
            self.modal_ime = None;
        }
        if ui.is_enabled() && app.modal_open() {
            disable_background(ui);
        }
        let (mut out, tab_grip) = self.draw_main(ui, app);
        if let Some(grip) = tab_grip {
            grip.draw(ui);
        }
        if !ui.is_enabled() {
            out.clear();
        }
        // 一覧の公開時間だけでは初回レイアウトに間に合ったか区別できない。
        // 計測起動だけ、最初の描画を組み立てた直後にナビゲーションと行の数を残す。
        if app.probe.benchmark && !self.first_layout_logged {
            self.first_layout_logged = true;
            app.probe.write(&format!(
                "first_layout,{},{},{},{}",
                app.places.0.len(),
                app.places.1.len(),
                app.tabs[app.active].entries.len(),
                self.visible_rows.len()
            ));
        }
        if let Some(edit) = &app.edit
            && matches!(
                edit.kind,
                EditKind::Recycle(_) | EditKind::Permanent(_) | EditKind::DeleteFailure
            )
        {
            let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
            return delete::show(ui, edit, p).into_iter().collect();
        }
        if let Some(prompt) = &app.command_prompt {
            let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
            let dialog = egui::Modal::new(ui.scope_id().with("command-confirm")).show(ui.ctx(), |ui| {
                let (title, icon, action) = match prompt.creation() {
                    Some(NewItem::Folder) => ("新しいフォルダー", '\u{e8f4}', "作成"),
                    Some(NewItem::TextFile) => ("空のファイルを新規作成", '\u{e7c3}', "作成"),
                    None if prompt.renaming() => ("名前の変更", '\u{e8ac}', "名前の変更"),
                    None if prompt.moving() => ("移動", '\u{e8de}', "移動"),
                    None => ("コピー", '\u{e8c8}', "コピー"),
                };
                delete::heading(ui, tr(title), p, icon, 540.);
                if prompt.moving() {
                    ui.label(tr("移動後、元の場所には項目が残りません。両方のパスを確認してください。"));
                } else if prompt.source().is_some() && !prompt.renaming() {
                    ui.label(tr("別のフォルダーのファイルをコピーするときは、実行前に両方のパスを確認します。"));
                } else if !prompt.missing_parents().is_empty() {
                    ui.strong(crate::language::item_count(prompt.missing_parents().len() + 1));
                }
                ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.4).show(ui, |ui| {
                    if let Some(path) = prompt.source() {
                        ui.strong(tr("元の場所"));
                        ui.add(egui::Label::new(path.to_string_lossy()).wrap().selectable(true));
                        ui.strong(tr(if prompt.renaming() { "変更後のパス" } else { "転送先" }));
                    }
                    for parent in prompt.missing_parents() {
                        ui.add(egui::Label::new(parent.to_string_lossy()).wrap().selectable(true));
                    }
                    ui.add(egui::Label::new(prompt.destination().to_string_lossy()).wrap().selectable(true));
                });
                ui.separator();
                delete::choice(ui, false, action)
            });
            let decision =
                if dialog.should_close() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    Some(false)
                } else {
                    dialog.inner
                };
            if let Some(approved) = decision {
                out.push(Message::DecideCommand(prompt.clone(), approved));
            }
            return out;
        }
        if let Some(review) = &mut app.review {
            review.show(ui, &mut out, &mut app.icons);
            return out;
        }
        if let Some(bin) = &mut app.tabs[app.active].bin
            && bin.blocked()
        {
            bin.confirm(
                ui,
                Palette::themed(ui.visuals().dark_mode, app.preferences.scheme),
                &mut out,
            );
            return out;
        }
        if let Some(dialog) = &mut app.properties {
            return dialog
                .show(ui)
                .map(Message::PropertyAction)
                .into_iter()
                .collect();
        }
        if let Some(options) = &mut app.archive_options {
            return options
                .show(ui)
                .map(Message::ArchiveOptions)
                .into_iter()
                .collect();
        }
        if let Some(job) = app.archive.as_ref() {
            archive_progress::show(ui, job, app.preferences.scheme);
            return Vec::new();
        }
        if let Some(mut dialog) = app.sort_dialog.take() {
            if !dialog.show(ui, &mut out) {
                app.sort_dialog = Some(dialog);
            } else {
                ui.ctx().request_repaint();
            }
            return out;
        }
        if let Some(mut dialog) = app.tag_dialog.take() {
            if !dialog.show(ui, &app.tags, &mut out) {
                app.tag_dialog = Some(dialog);
            } else {
                ui.ctx().request_repaint();
            }
            return out;
        }
        if let Some(mut editor) = app.group_editor.take() {
            if !editor.show(ui, &mut out) {
                app.group_editor = Some(editor);
            } else {
                ui.ctx().request_repaint();
            }
        }
        if let Some(mut dialog) = app.options.take() {
            out.clear();
            if !dialog.show(ui, app, &mut out) {
                app.options = Some(dialog);
            } else {
                ui.ctx().request_repaint();
            }
        }
        if let Some(mut dialog) = app.favorites.take() {
            out.clear();
            if !dialog.show(ui, app, &mut out) {
                app.favorites = Some(dialog);
            } else {
                ui.ctx().request_repaint();
            }
        }
        out
    }

    fn draw_main(
        &mut self,
        ui: &mut Ui,
        app: &mut Explorer,
    ) -> (Vec<Message>, Option<divider::Grip>) {
        self.rename_field.set(None);
        app.visit_widths();
        let mut out = Vec::new();
        let editing = app.edit.is_some() || !ui.is_enabled();
        let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0, p.window);
        app.background.paint(ui, area);
        self.tabs.split = self.split;
        let mut main = if self.split {
            area
        } else {
            let (side, messages) = self.navigation(ui, app, false);
            out = messages;
            area.with_min_x(side.right())
        };
        let tabs = strip(main, area.top(), if app.vertical { 0. } else { TABS });
        let address = strip(main, tabs.bottom(), ADDRESS);
        let commands = strip(main, address.bottom(), COMMANDS);
        // 縦タブは一覧と並べる。アドレスバーとツールバーは幅いっぱいに使える。
        let (vertical, tab_grip) = if app.vertical {
            let body = main.with_min_y(commands.bottom());
            let (grip, width) =
                self.tab_divider
                    .layout(ui, body, divider::Kind::Tabs, app.tab_width, !editing, p);
            if let Some(width) = width {
                app.tab_width = width;
            }
            // 背景と横罫線は境界線まで描き、タブのボタンとスクロールバーだけを操作範囲の外に置く。
            let edge = grip.rect.center().x;
            let r = body.with_max_x(edge);
            ui.painter().rect_filled(r, 0, p.bar);
            app.background.paint(ui, r);
            ui.painter().hline(r.x_range(), r.top(), (1.0, p.stroke));
            main.min.x = edge;
            (Some(r.with_max_x(grip.rect.left())), Some(grip))
        } else {
            self.tab_divider = Default::default();
            (None, None)
        };
        let status = strip(main, area.bottom() - STATUS, STATUS);
        if app.tabs[app.active].preview.is_some()
            && app.tabs[app.active].history.current().is_some()
        {
            main.max.x = preview_pane(
                ui,
                app,
                p,
                main.with_min_y(commands.bottom()).with_max_y(status.top()),
                &mut out,
            );
        }
        // ごみ箱とネットワークは専用の見出しを描く。通常の列見出しの背景を重ねない。
        let tab = &app.tabs[app.active];
        let details = tab.mode == grid::Mode::Details && tab.history.special().is_none();
        let header = strip(main, commands.bottom(), if details { HEADER } else { 0.0 });
        let list = strip(main, header.bottom(), status.top() - header.bottom());
        for (r, fill) in [
            (address, p.bar),
            (commands, p.bar),
            (header, p.header),
            (list, p.list),
            (status, p.bar),
        ] {
            ui.painter().rect_filled(r, 0, fill);
            app.background.paint(ui, r);
            ui.painter().hline(r.x_range(), r.top(), (1.0, p.stroke));
        }

        // 編集中のキーはTextEditに任せ、変換中のEnterやEscでファイル操作を実行しない。
        let grid = grid::Grid::new(&app.tabs[app.active], list);
        self.stride = grid.map_or(0, |g| g.stride as isize);
        let row = grid.map_or_else(|| app.tabs[app.active].row_height(), |g| g.height);
        let overlap = isize::from(grid.is_some());
        self.page = ((list.height() / row).floor() as isize - overlap).max(1) * self.stride.max(1);
        let same_list = self.delete_focus.begin_frame(tab);
        if !self.shortcuts.is_empty() {
            self.shortcuts.retain(|msg| match msg {
                Message::Keyboard(keyboard::Key::Address) => can_edit_address(tab),
                Message::Keyboard(keyboard::Key::PermanentDelete | keyboard::Key::Recycle) => {
                    same_list && !self.inactive && !editing && out.is_empty()
                }
                _ => true,
            });
        }
        out.append(&mut self.shortcuts);
        if !app.completion.choices.is_empty() && !self.composing && ui.is_enabled() {
            ui.input_mut(|input| {
                if input
                    .events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Ime(_)))
                {
                    return;
                }
                let plain = egui::Modifiers::NONE;
                if input.consume_key(plain, egui::Key::ArrowDown) {
                    app.completion.step(true);
                }
                if input.consume_key(plain, egui::Key::ArrowUp) {
                    app.completion.step(false);
                }
            });
        }
        let mut finish = None;
        ui.ctx().input(|i| {
            if !ui.is_enabled() {
                return;
            }
            let mut ime = self.composing;
            let mut tab_forward = None;
            for event in &i.events {
                // consume_key(NONE, Tab) は Shift と Alt も許すため、
                // 通常の補完と逆方向の移動を修飾キーごとに区別する。
                if let egui::Event::Key {
                    key: egui::Key::Tab,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                    && (modifiers.is_none() || modifiers.shift_only())
                {
                    tab_forward = Some(!modifiers.shift);
                }
                if !editing
                    && let egui::Event::MouseWheel {
                        delta, modifiers, ..
                    } = event
                    && modifiers.ctrl
                    && !modifiers.shift
                    && !modifiers.alt
                    && delta.y != 0.0
                    && i.pointer.hover_pos().is_some_and(|pos| list.contains(pos))
                {
                    out.push(Message::Keyboard(keyboard::Key::Zoom(if delta.y > 0.0 {
                        1
                    } else {
                        -1
                    })));
                }
                if let egui::Event::Ime(e) = event {
                    ime = true;
                    self.composing =
                        matches!(e, egui::ImeEvent::Preedit{text,..} if !text.is_empty());
                }
            }
            if let Some(edit) = &app.edit
                && !ime
                && !self.marquee.active()
            {
                if i.key_pressed(egui::Key::Escape) {
                    finish = Some(Message::Cancel);
                } else if let Some(forward) = tab_forward {
                    finish = Some(if forward && !app.completion.choices.is_empty() {
                        Message::Complete(app.completion.selected.unwrap_or(0), false)
                    } else {
                        Message::LeaveEditor(edit.id)
                    });
                } else if i.key_pressed(egui::Key::Enter) {
                    finish = Some(
                        app.completion
                            .selected
                            .map_or(Message::Submit, |index| Message::Complete(index, true)),
                    );
                }
            }
        });
        if app.edit.is_none() || !ui.is_enabled() {
            self.composing = false;
        }
        let focus = app
            .edit
            .as_ref()
            .is_some_and(|e| self.focused_edit != Some(e.id));
        self.focused_edit = app.edit.as_ref().map(|e| e.id);
        if self.inactive {
            ui.painter().rect_filled(tabs, 0, p.header);
        }
        self.tabs.draw(ui, app, p, tabs, vertical, &mut out);
        address_bar(ui, app, p, address, focus, &mut self.trail, &mut out);
        command_bar(ui, app, p, commands, focus, self.split, &mut out);
        self.swipe_area = Some(list);
        // ホーム・仮想タブは一覧用のステータスバーを通らないため、警告は分岐前に描く。
        let status = restore_warning(ui, app, p, status);
        if app.tabs[app.active].history.special().is_some() {
            self.visible_rows = 0..0;
            let tag = app.active_tag_view().is_some();
            if !tag {
                self.column_drag = None;
            }
            self.marquee = Default::default();
            self.file_drag = Default::default();
            let tab = &mut app.tabs[app.active];
            let mut pane = child(ui, header.union(list).shrink(10.), "special");
            pane.push_id(tab.id, |ui| {
                if let Some(bin) = &mut tab.bin {
                    self.stride = 0;
                    self.page = bin.list(ui, p, &mut out, &mut self.delete_focus, &app.columns);
                }
                if let Some(network) = &mut tab.network {
                    home::network(ui, network, &mut out);
                }
                if tag
                    && let Some(key) = tab
                        .history
                        .location()
                        .and_then(fast_explorer::navigation::tag_key)
                    && let Some(view) = &mut app.tag_view
                {
                    self.stride = 0;
                    view.table.font_size = tab.font_size;
                    self.page = tags::tab(
                        ui,
                        p,
                        key,
                        view,
                        tags::Details {
                            delete_focus: &mut self.delete_focus,
                            edit: app.edit.as_ref(),
                            focus,
                            rename_field: &self.rename_field,
                            tags: &app.tags,
                            settings: &app.columns,
                            drag: &mut self.column_drag,
                            preferences: app.preferences,
                            external: self
                                .external
                                .as_ref()
                                .filter(|_| !app.busy && !tab.loading && !self.trail.menu_open),
                            can_resize: !app.columns_loading && app.edit.is_none(),
                        },
                        &mut out,
                    );
                }
            });
            if !transfer_status(ui, app, p, status) {
                let tab = &app.tabs[app.active];
                let info = tab.error.as_deref().unwrap_or(if tab.loading {
                    tr("読み込み中…")
                } else {
                    &app.note
                });
                label(ui, status.shrink2(vec2(12., 0.)), info, p.muted, 13.);
            }
            out.extend(finish);
            return (out, tab_grip);
        }
        if app.tabs[app.active].history.is_home() {
            self.visible_rows = 0..0;
            self.column_drag = None;
            self.marquee = Default::default();
            self.file_drag = Default::default();
            home::draw(ui, app, p, header.union(list), status, &mut out);
            out.extend(finish);
            return (out, tab_grip);
        }
        let layout = app.current_layout();
        let tab = &mut app.tabs[app.active];
        let mut columns = Columns::new(
            list,
            tab.font_size,
            layout,
            app.columns.editing_widths(
                tab.folder_key,
                app.edit
                    .as_ref()
                    .is_some_and(|e| matches!(e.kind, EditKind::Rename(_))),
            ),
            app.preferences.full_row,
        );
        let can_resize = details
            && !editing
            && !self.trail.menu_open
            && !tab.loading
            && !app.columns_loading
            && tab.history.current().is_some();
        if can_resize {
            columns.drag(ui, tab, header, &mut self.column_drag, &mut out);
        } else {
            self.column_drag = None;
        }
        // 描画とファイル操作で同じ範囲を使う。入力イベントの処理中は egui の
        // ロックを保持するので、ウィンドウ端を参照する計算はここで済ませる。
        let body = if details {
            columns.body(ui, list, tab.order.lines() as f32 * tab.row_height())
        } else {
            list
        };
        self.delete_focus.body = Some(body.intersect(ui.clip_rect()));
        // タブ移動やキー操作と同時に古い一覧の選択を確定しない。
        let preview = if details
            && ui.is_enabled()
            && !self.trail.menu_open
            && !app.busy
            && !tab.loading
            && !tab.filtering()
            && app
                .edit
                .as_ref()
                .is_none_or(|edit| matches!(edit.kind, EditKind::Filter))
            && out.is_empty()
        {
            self.marquee.update(ui, tab, body, &columns, &mut out)
        } else {
            self.marquee = marquee::Marquee::default();
            None
        };
        if !editing && !app.busy && !tab.loading && !tab.filtering() {
            self.file_drag.scroll(
                ui,
                tab,
                body,
                self.external
                    .as_ref()
                    .filter(|h| !h.released)
                    .map(|h| h.pos),
            );
        }
        let clock = crate::dates::Clock::new(app.preferences.dates);
        let mut table = accessibility::table(ui, tab, &columns, header.union(list));
        let accessible = table.is_some();
        let list_ui = table.as_mut().unwrap_or(&mut *ui);
        let range = ListView {
            accessible,
            clock: &clock,
            tags: &app.tags,
            preferences: app.preferences,
            preview,
            body,
            colors: p,
            columns: &columns,
            rect: list,
            focus,
            edit: app.edit.as_ref(),
            rename_field: &self.rename_field,
        }
        .draw(list_ui, tab, &mut app.icons, &mut out);
        if details
            && let Some(column) = columns.header(
                list_ui,
                Headers::Files(tab),
                p,
                header,
                self.column_drag,
                &mut out,
            )
            && can_resize
        {
            // show_rowsは画面外の予備の行も返す。実際に見える範囲に限って幅を測る。
            let row = tab.row_height();
            let first = (tab.offset / row).floor() as usize;
            let end = ((tab.offset + list.height()) / row).ceil() as usize;
            let visible =
                range.start.max(tab.order.before(first))..range.end.min(tab.order.before(end));
            let width = fit_width(ui, tab, column, visible, &clock, &app.tags, None);
            out.push(Message::Columns(Change::Width(
                tab.folder_key,
                column,
                width,
            )));
        }
        self.visible_rows = range.clone();
        if app.probe.path.is_some() && !app.probe.measure_frames {
            app.probe.rows += range.len() as u64;
            let key = (tab.id, tab.order_revision);
            if let Some((enumerate, sort)) = tab.timing
                && self.published != Some(key)
            {
                self.published = Some(key);
                app.probe.published.get_or_insert_with(Instant::now);
                app.probe.write(&format!(
                    "list_published,{},{},{},{:.3},{:.3},{:.3},{},{},{}",
                    tab.id,
                    tab.order_revision,
                    tab.entries.len(),
                    app.probe.start.elapsed().as_secs_f64() * 1000.0,
                    enumerate.as_secs_f64() * 1000.0,
                    sort.as_secs_f64() * 1000.0,
                    app.probe.rows,
                    range.start,
                    range.end
                ));
            }
        }
        // 入力欄がない一覧でもIMEを有効にし、候補の表示位置をステータスバーに固定する。
        let typing = !editing && !app.busy && !tab.loading && !tab.order.visible.is_empty();
        if typing {
            ui.ctx().output_mut(|o| {
                o.ime = Some(egui::output::IMEOutput {
                    purpose: egui::IMEPurpose::Normal,
                    rect: status,
                    cursor_rect: rect(
                        status.left() + 12.0,
                        status.top() + 4.0,
                        1.0,
                        status.height() - 8.0,
                    ),
                    should_interrupt_composition: false,
                });
            });
        } else {
            self.preedit.clear();
        }
        if self.preedit.is_empty() {
            status_bar(ui, app, p, status, &mut out);
        } else {
            label(
                ui,
                status.shrink2(vec2(12.0, 0.0)),
                &self.preedit,
                p.accent,
                13.0,
            );
        }
        if let Some(message) = finish {
            out.push(message);
        }
        if !ui.is_enabled() {
            self.file_drag = Default::default();
            return (out, tab_grip);
        }
        self.file_drag.update(
            ui,
            app,
            file_drag::Areas {
                tabs: &self.tabs.areas,
                list,
                body,
                columns: &columns,
                external: self.external.as_ref(),
                colors: p,
            },
            &mut out,
        );
        (out, tab_grip)
    }
}

// TextEditは文字数で範囲を受け取る。UTF-8のバイト数を渡すと日本語名でずれる。
fn editor(
    ui: &mut Ui,
    r: Rect,
    edit: &Edit,
    focus: bool,
    select: usize,
    font_size: f32,
    out: &mut Vec<Message>,
) -> (Id, Rect) {
    let id = ui.scope_id().with("active-editor");
    let rename = matches!(edit.kind, EditKind::Rename(_));
    let mut border = r;
    if focus {
        ui.ctx().memory_mut(|m| m.request_focus(id));
        let mut state = egui::text_edit::TextEditState::default();
        use egui::text::{CCursor, CCursorRange};
        // two の第1引数は固定端、第2引数は Shift で動くキャレット。
        // F2 では名前の先頭を固定し、拡張子の直前まで右向きに選択する。
        let (anchor, cursor) = if matches!(edit.kind, EditKind::Command)
            || (matches!(edit.kind, EditKind::Address)
                && edit.text.trim_end_matches('"').ends_with('\\'))
        {
            let end = select - usize::from(edit.text.ends_with('"'));
            (end, end)
        } else {
            (0, select)
        };
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(anchor),
            CCursor::new(cursor),
        )));
        state.store(ui.ctx(), id);
    }
    let mut value = edit.text.clone();
    let font = FontId::proportional(font_size);
    let filter = matches!(edit.kind, EditKind::Filter);
    let response = if rename || filter || matches!(edit.kind, EditKind::Address) {
        // 通常の label と同じ行の左中央を基準にする。枠の余白で文字を押し込まない。
        let color = ui.visuals().text_color();
        let mut layout = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| {
            ui.painter()
                .layout_no_wrap(text.as_str().to_owned(), font.clone(), color)
        };
        let galley = layout(ui, &value, r.width());
        let mut inner = match edit.kind {
            EditKind::Address => address_text(r),
            EditKind::Filter => filter_text(r),
            _ => r,
        };
        // 125%や150%でも通常描画と同じ物理ピクセルに揃えてから入力欄を配置する。
        use egui::emath::GuiRounding as _;
        inner.min = Align2::LEFT_CENTER
            .anchor_size(inner.left_center(), galley.size())
            .min
            .round_to_pixels(ui.pixels_per_point());
        let radius = if filter { 5 } else { 4 };
        if rename {
            border.min.x -= 4.0;
        } else {
            ui.painter()
                .rect_filled(border, radius, ui.visuals().extreme_bg_color);
        }
        ui.painter().rect_stroke(
            border,
            radius,
            (1.0, ui.visuals().hyperlink_color),
            egui::StrokeKind::Inside,
        );
        let mut field = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        field.set_clip_rect(ui.clip_rect().intersect(border));
        let keep_start = rename && rename::prepare(&field, id, &galley, focus, inner.width());
        field.add(
            TextEdit::singleline(&mut value)
                .id(id)
                .clip_text(!keep_start)
                .frame(egui::Frame::NONE)
                .align(Align2::LEFT_TOP)
                .font(font.clone())
                .layouter(&mut layout)
                .desired_width(inner.width().max(1.)),
        )
    } else {
        ui.place(
            r,
            TextEdit::singleline(&mut value)
                .id(id)
                .font(font)
                .margin(egui::Margin::symmetric(4, 1))
                .desired_width(r.width()),
        )
    };
    accessibility::editor(&response, edit);
    if response.changed() {
        if filter {
            out.push(Message::FilterText(edit.id, value));
        } else {
            out.push(Message::EditText(value));
        }
    }
    (id, border.intersect(ui.clip_rect()))
}

fn suggestions(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    field: Rect,
    out: &mut Vec<Message>,
) -> Option<Rect> {
    if !app.completion.choices.is_empty() {
        let width = field.width().clamp(235.0, 520.0);
        let height = (ui.max_rect().bottom() - field.bottom() - 24.0).clamp(90.0, 305.0);
        let popup = egui::Area::new(ui.scope_id().with("suggestions"))
            .order(egui::Order::Foreground)
            .fixed_pos(field.left_bottom() + vec2(0.0, 4.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).fill(p.list).show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_height((app.completion.choices.len() as f32 * 29.0).min(height));
                    ScrollArea::vertical().max_height(height).show(ui, |ui| {
                        for (index, choice) in app.completion.choices.iter().enumerate() {
                            let selected = app.completion.selected == Some(index);
                            let text = choice.label();
                            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 26.0));
                            let b = hit(ui, line, ui.scope_id().with(index), &text);
                            if selected || b.hovered() {
                                ui.painter().rect_filled(
                                    line,
                                    4,
                                    if selected { p.selection } else { p.hover },
                                );
                            }
                            label(ui, line.shrink2(vec2(10.0, 0.0)), &text, p.text, 13.0);
                            if selected {
                                b.scroll_to_me(None);
                            }
                            if b.on_hover_text(&choice.text).clicked() {
                                out.push(Message::Complete(index, true));
                            }
                        }
                    });
                });
            });
        return Some(popup.response.rect);
    }
    None
}

// 同じ場所を描き直すフレームではパスの分解も文字幅の計測も行わない。
// 親子・兄弟間の移動では同じ階層の計測幅を引き継ぐ。
#[derive(Default)]
struct Trail {
    layout: breadcrumbs::Layout,
    dpi: f32,
    parts: Vec<(fast_explorer::navigation::Breadcrumb, f32)>,
    menu_open: bool,
    editor: Option<(Id, Rect)>,
    choices: Option<Rect>,
}
impl Trail {
    fn update(&mut self, path: &Path, dpi: f32, mut measure: impl FnMut(&str) -> f32) {
        if self.dpi == dpi
            && self
                .parts
                .last()
                .is_some_and(|(last, _)| last.path.as_os_str() == path.as_os_str())
        {
            return;
        }
        let parts = breadcrumbs(path);
        self.parts = parts
            .into_iter()
            .enumerate()
            .map(|(i, crumb)| {
                let width = match self.parts.get(i) {
                    Some((prev, w)) if self.dpi == dpi && prev.label == crumb.label => *w,
                    _ => measure(&crumb.label) + 16.,
                };
                (crumb, width)
            })
            .collect();
        self.dpi = dpi;
        self.layout = breadcrumbs::Layout::default();
    }
}

// パンくずとパス入力で文字の左端と縦の中心を共有する。入力枠は外側に描く。
fn address_text(area: Rect) -> Rect {
    area.shrink2(vec2(7., 0.))
}

// WPF と同じく、タグの内部キーだけは編集欄へ渡さない。
fn can_edit_address(tab: &Tab) -> bool {
    tab.pending_path
        .as_deref()
        .or_else(|| tab.history.location())
        .and_then(fast_explorer::navigation::tag_key)
        .is_none()
}

fn address_bar(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    r: Rect,
    focus: bool,
    trail: &mut Trail,
    out: &mut Vec<Message>,
) {
    trail.menu_open = false;
    trail.editor = None;
    trail.choices = None;
    let tab = &app.tabs[app.active];
    let y = r.top() + 5.0;
    if tool(
        ui,
        p,
        rect(r.left() + 6.0, y, 32.0, 32.0),
        '\u{e80f}',
        tr("ホーム"),
        true,
    ) {
        out.push(Message::Home);
    }
    let field = rect(r.left() + 44.0, y, r.width() - 90.0, 32.0);
    if let Some(edit) = &app.edit
        && (matches!(edit.kind, EditKind::Address)
            || (matches!(edit.kind, EditKind::Command) && !app.preferences.show_command))
    {
        let (id, border) = editor(ui, field, edit, focus, edit.text.chars().count(), 14.0, out);
        let go = rect(r.right() - 39.0, y, 32.0, 32.0);
        // 移動ボタンと補完候補は、パス編集の一部として扱う。
        trail.editor = Some((id, border.union(go)));
        trail.choices = suggestions(ui, app, p, field, out);
        if tool(ui, p, go, '\u{e72a}', tr("移動"), true) {
            out.push(Message::Submit);
        }
        return;
    }
    let editable = can_edit_address(tab);
    if editable
        && tool(
            ui,
            p,
            rect(r.right() - 39.0, y, 32.0, 32.0),
            '\u{e70f}',
            tr("パスを編集（Ctrl+L）"),
            true,
        )
    {
        out.push(Message::EditAddress);
    }
    let Some(path) = tab
        .pending_path
        .as_deref()
        .or_else(|| tab.history.current())
        .filter(|_| editable)
    else {
        if editable && hit(ui, field, ui.scope_id().with("address"), tr("パスを入力")).clicked()
        {
            out.push(Message::EditAddress);
        }
        label(
            ui,
            address_text(field),
            &tab.pending_path
                .as_deref()
                .or_else(|| tab.history.location())
                .map(|p| tags::location_title(p, &app.tags))
                .unwrap_or_else(|| tr("フォルダーのパスを入力").into()),
            p.muted,
            14.0,
        );
        return;
    };
    // 長い階層は末尾を優先する。表示名が同じ階層でも、元のPathBufで移動できる。
    trail.update(path, ui.pixels_per_point(), |s| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), FontId::proportional(14.), p.text)
            .size()
            .x
    });
    let x = trail.draw_crumbs(ui, p, field, tab.id, out);
    if x < field.right()
        && hit(
            ui,
            rect(x, y, field.right() - x, 32.0),
            ui.scope_id().with("address"),
            tr("パスを入力"),
        )
        .clicked()
    {
        out.push(Message::EditAddress);
    }
}

fn preview_pane(
    ui: &mut Ui,
    app: &mut Explorer,
    p: Palette,
    area: Rect,
    out: &mut Vec<Message>,
) -> f32 {
    use crate::preview::Content;
    let tab = &mut app.tabs[app.active];
    let Some(width) = tab.preview.as_mut() else {
        return area.right();
    };
    let max = (area.width() - 150.0).max(0.0);
    if max < 98.0 {
        return area.right();
    }
    let grip_rect = |width: f32| {
        rect(
            area.right() - width.min(max) - 5.0,
            area.top(),
            5.0,
            area.height(),
        )
    };
    let divider = grip_rect(*width);
    let grip = ui
        .interact(
            divider,
            ui.scope_id().with("preview-width"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    // 押してから離すまでが1フレーム内に収まる速いドラッグも扱う。
    ui.input(|input| {
        if !ui.is_enabled() {
            app.preview.grip_offset = None;
            return;
        }
        for event in &input.events {
            match *event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    app.preview.grip_offset =
                        divider.contains(pos).then_some(divider.right() - pos.x);
                }
                egui::Event::PointerMoved(pos)
                | egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    if let Some(dx) = app.preview.grip_offset {
                        *width = (area.right() - pos.x - dx).clamp(98.0, max);
                    }
                    if matches!(event, egui::Event::PointerButton { .. }) {
                        app.preview.grip_offset = None
                    }
                }
                egui::Event::WindowFocused(false) | egui::Event::PointerGone => {
                    app.preview.grip_offset = None
                }
                _ => {}
            }
        }
    });
    if ui.is_enabled() && grip.double_clicked() {
        *width = 350.0
    }
    // 押した時点の仕切りをこのフレームの一覧の外に保つ。
    // 先に一覧を広げると、同じドラッグが余白からの矩形選択にもなる。
    if divider != grip_rect(*width) {
        ui.ctx().request_repaint();
    }
    let edge = divider.right();
    let panel = area.with_min_x(edge);
    ui.painter().rect_filled(panel, 0, p.list);
    ui.painter().vline(
        divider.center().x,
        divider.y_range(),
        (
            1.0,
            if grip.hovered() || grip.dragged() {
                p.accent
            } else {
                p.stroke
            },
        ),
    );
    let header = strip(panel, panel.top(), 40.0);
    ui.painter().rect_filled(header, 0, p.header);
    ui.painter()
        .hline(header.x_range(), header.bottom(), (1.0, p.stroke));
    let mut caption = header
        .with_min_x(edge + 12.)
        .with_max_x(header.right() - 35.);
    let mut title = tr("プレビュー");
    if let Content::Svg { skipped_images, .. } = app.preview.content.as_ref() {
        let info = rect(header.right() - 67., header.top() + 4., 32., 32.);
        caption.max.x = info.left();
        if caption.width() < 85. {
            title = "SVG";
            caption.min.x = edge + 5.;
        }
        let (icon, name) = if *skipped_images {
            ('\u{e7ba}', tr("リンク画像または埋め込み画像を省略しました"))
        } else {
            ('\u{e946}', tr("SVGのプレビュー"))
        };
        let response = tool_response(ui, p, info, icon, name, true);
        egui::Popup::menu(&response)
            .width((ui.ctx().content_rect().width() - 64.).clamp(120., 320.))
            .show(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(name).strong()).wrap());
                ui.add(egui::Label::new(tr("2 MiBまでのSVGを長辺800ピクセルの静止画で表示します。図形、パス、グラデーション、文字に対応し、外部参照や埋め込み画像は読み込みません。")).wrap());
            });
    }
    label(ui, caption, title, p.text, 14.0);
    if tool(
        ui,
        p,
        rect(header.right() - 35.0, header.top() + 4.0, 32.0, 32.0),
        '\u{e711}',
        tr("プレビューを閉じる"),
        true,
    ) {
        out.push(Message::Keyboard(keyboard::Key::Preview));
    }
    let content = panel.with_min_y(header.bottom()).shrink(12.0);
    if !content.is_positive() {
        return divider.left();
    }
    let mut sub = child(ui, content, "preview");
    match app.preview.content.as_ref() {
        Content::Image(texture) | Content::Svg { texture, .. } => {
            let size = texture.resolution_vec2();
            let scale = (content.width() / size.x).min(content.height() / size.y);
            sub.painter().image(
                texture.id(),
                Rect::from_center_size(content.center(), size * scale),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color::WHITE,
            );
        }
        Content::Text(text) => {
            text.show(
                &mut sub,
                p.text,
                app.preview.generation,
                &mut app.preview.page,
            );
        }
        other => {
            let error;
            let message = match other {
                Content::Note(s) => tr(s),
                Content::Error(s) => {
                    error = format!("{}\n{}", tr("読み込みに失敗しました"), tr(s));
                    &error
                }
                Content::Loading => tr("読み込み中…"),
                _ => tr("プレビューはありません"),
            };
            sub.centered_and_justified(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(message).color(p.muted)).wrap())
            });
        }
    }
    divider.left()
}

// 絞り込み欄は入力前・入力中・確定後でフォントと文字の開始位置を共有する。
const FILTER_FONT_SIZE: f32 = 13.;

fn filter_text(field: Rect) -> Rect {
    field.shrink2(vec2(8., 0.))
}

fn command_bar(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    r: Rect,
    focus: bool,
    split: bool,
    out: &mut Vec<Message>,
) {
    let t = &app.tabs[app.active];
    let y = r.top() + 6.0;
    let field = toolbar::draw(ui, app, p, r, split, out);
    if t.history.special().is_some() {
        return;
    }
    if t.history.is_home() {
        if !app.library.files.is_empty() || !app.library.folders.is_empty() {
            child(ui, field.shrink2(vec2(0., 4.)), "manage-history").menu_button(
                tr("履歴の管理"),
                |ui| {
                    if ui
                        .button(tr("アプリ内のファイル・フォルダー履歴を消去"))
                        .clicked()
                    {
                        out.push(Message::FavoriteEdit(crate::library::Edit::ClearRecent));
                        ui.close();
                    }
                },
            );
        }
        return;
    }
    if let Some(edit) = &app.edit
        && matches!(edit.kind, EditKind::Filter)
    {
        editor(
            ui,
            field,
            edit,
            focus,
            edit.text.chars().count(),
            FILTER_FONT_SIZE,
            out,
        );
    } else {
        // 名前の条件は再起動後も残る。種別はこのウィンドウでのみ保持する。
        // 確定済みの条件が効いている間も文字と枠を強調する。欄の寸法は変えない。
        use crate::app::sections::Scope;
        let scope = t.filter_scope();
        let active = t.has_filter();
        let show_clear = scope != Scope::All || !t.filter.is_empty();
        let (border, ink) = if active {
            (p.accent, p.text)
        } else {
            (p.stroke, p.muted)
        };
        ui.painter().rect_filled(field, 5, p.list);
        ui.painter()
            .rect_stroke(field, 5, (1.0, border), egui::StrokeKind::Inside);
        let mut text = filter_text(field);
        if !show_clear {
            glyph(
                ui,
                rect(text.right() - 18., text.top(), 18., text.height()),
                '\u{e721}',
                p.muted,
                13.,
            );
        }
        if show_clear {
            text.max.x -= 25.0;
            if tool(
                ui,
                p,
                rect(field.right() - 29.0, y + 2.0, 27.0, 28.0),
                '\u{e711}',
                tr("絞り込みを解除"),
                app.edit
                    .as_ref()
                    .is_none_or(|e| matches!(e.kind, EditKind::Rename(_))),
            ) {
                out.push(Message::ClearFilter);
            }
        }
        let combined;
        let value = if scope != Scope::All && !t.filter.is_empty() {
            combined = format!("{}  {}", scope.label(), t.filter);
            &combined
        } else if scope != Scope::All {
            scope.label()
        } else if t.filter.is_empty() {
            if text.width() < 150. {
                tr("検索")
            } else {
                tr("この一覧を絞り込む")
            }
        } else {
            &t.filter
        };
        label(ui, text, value, ink, FILTER_FONT_SIZE);
        let button = hit(ui, text, ui.scope_id().with("filter"), value);
        ui.ctx().accesskit_node_builder(button.id, |node| {
            node.set_author_id("FileListFilter");
            node.set_placeholder(tr("絞り込み（Ctrl+F）"));
        });
        button.context_menu(|ui| {
            for option in [Scope::All, Scope::Files, Scope::Folders] {
                if ui
                    .selectable_label(scope == option, option.label())
                    .clicked()
                {
                    out.push(Message::FilterScope(option));
                    ui.close();
                }
            }
        });
        if button
            .on_hover_ui(|ui| {
                ui.label(tr("絞り込み（Ctrl+F）"));
                ui.weak(tr("右クリックでファイルとフォルダーを絞り込み"));
                if active {
                    // 分割表示で末尾が見切れるときも、編集せずに条件を確認できる。
                    ui.add(egui::Label::new(value).wrap());
                }
            })
            .clicked()
        {
            out.push(Message::Filter);
        }
    }
}

impl Screen {
    // 分割時もサイドメニューはウィンドウに1つだけ。左右どちらが選択中でも同じ幅を使う。
    pub fn navigation(&mut self, ui: &mut Ui, app: &Explorer, split: bool) -> (Rect, Vec<Message>) {
        let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
        let area = ui.max_rect();
        let mut out = Vec::new();
        let (side, content, resized) = if app.pane {
            let (grip, width) = self.sidebar_divider.layout(
                ui,
                area,
                divider::Kind::Sidebar { split },
                app.preferences.sidebar_width.unwrap_or(PANE as u16),
                ui.is_enabled() && app.edit.is_none(),
                p,
            );
            let bar = grip.rect;
            ui.painter()
                .rect_filled(bar.with_max_x(bar.center().x), 0, p.window);
            ui.painter()
                .rect_filled(bar.with_min_x(bar.center().x), 0, p.bar);
            grip.draw(ui);
            (
                area.with_max_x(bar.right()),
                area.with_max_x(bar.left()),
                width,
            )
        } else {
            self.sidebar_divider = Default::default();
            let compact = area.with_max_x(area.left() + 52.);
            (compact, compact, None)
        };
        if split {
            ui.painter().rect_filled(content, 0, p.window);
            app.background.paint(ui, content);
        }
        sidebar::draw(ui, app, p, content, &mut out);
        // egui が前フレームの余白に対するクリックも返す場合がある。
        // 幅を確定したボタン解放でメニューを閉じたり、項目を開いたりしない。
        if let Some(width) = resized {
            out.clear();
            out.push(Message::SidebarWidth(width));
        }
        if !app.pane {
            ui.painter()
                .vline(side.right(), side.y_range(), (1.0, p.stroke));
        }
        (side, out)
    }
}

// タブとアドレスバーで同じ見出しを使う。実在する「ホーム」や「ごみ箱」は翻訳しない。
pub(crate) fn location_label(path: &Path) -> std::borrow::Cow<'_, str> {
    use fast_explorer::navigation::{Virtual, location_name, virtual_place};
    match virtual_place(path) {
        Some(Virtual::Network) => tr("ネットワーク").into(),
        Some(Virtual::RecycleBin) => tr("ごみ箱").into(),
        _ if path.as_os_str().is_empty() => tr("ホーム").into(),
        _ => location_name(path),
    }
}

fn place_name(place: &fast_explorer::shell::Place) -> &str {
    if place.cloud {
        &place.label
    } else {
        crate::language::tr(&place.label)
    }
}

fn place_glyph(place: &fast_explorer::shell::Place) -> char {
    if place.cloud {
        return '\u{e753}';
    }
    match place.label.as_str() {
        "ミュージック" => '\u{e8d6}',
        "ビデオ" => '\u{e714}',
        "デスクトップ" => '\u{e7f4}',
        "ダウンロード" => '\u{e896}',
        "ドキュメント" => '\u{e8a5}',
        "ピクチャ" => '\u{e8b9}',
        _ => '\u{e8b7}',
    }
}

#[derive(Clone, Copy)]
struct ColumnDrag {
    tab: u64,
    dataset: u64,
    column: Column,
    start: f32,
    resize: bool,
}

enum Headers<'a> {
    Files(&'a Tab),
    Tagged {
        view: &'a mut crate::app::tag_view::Results,
        visible: std::ops::Range<usize>,
        can_resize: bool,
    },
}

impl Headers<'_> {
    fn tab(&self) -> &Tab {
        match self {
            Self::Files(tab) => tab,
            Self::Tagged { view, .. } => &view.table,
        }
    }
}

// 列の位置は一覧の左端からの距離で持つ。横スクロール時も見出しと行で共用する。
struct Columns {
    full_row: bool,
    layout: Layout,
    // タグ検索結果だけは、非表示の状態列の枠をフルパス列として使う。
    // 通常の列設定には書き戻さず、描画と読み上げに同じ順序・座標を渡す。
    path_after: Option<Column>,
    left: [f32; columns::COLUMNS.len()],
    width: [f32; columns::COLUMNS.len()],
    total: f32,
}

impl Columns {
    fn new(list: Rect, font: f32, layout: Layout, saved: Widths, full_row: bool) -> Self {
        let scale = (font / 13.0).max(1.0);
        let mut width = [0.0_f32; columns::COLUMNS.len()];
        let mut left = [0.0; columns::COLUMNS.len()];
        let mut total = 6.0;
        for c in layout.order {
            let i = c as usize;
            left[i] = total;
            if !layout.visible(c) {
                continue;
            }
            // フォルダー別の幅、共有設定の幅がともにない列だけ WPF の
            // DetailsColumnSetting.Defaults を使う。分割時は幅を保って横にスクロールする。
            width[i] = if saved[i] != 0.0 {
                saved[i]
            } else {
                match c {
                    Column::Name => 350.0,
                    Column::Cloud => 56.0,
                    Column::Size => (82.0 * scale).max(100.0),
                    Column::Kind => 90.0,
                    Column::Modified => (137.0 * scale).max(200.0),
                    Column::Tags => 150.0,
                    // 作成日時は Rust 独自の列。従来の省スペース表示も残す。
                    Column::Created => {
                        (137.0 * scale).max(if list.width() < 710.0 { 137.0 } else { 180.0 })
                    }
                }
                .round()
            };
            total += width[i];
        }
        Self {
            full_row,
            layout,
            path_after: None,
            left,
            width,
            total,
        }
    }

    fn cell(&self, r: Rect, c: Column) -> Rect {
        let i = c as usize;
        rect(
            r.left() + self.left[i],
            r.top(),
            self.width[i] - 8.0,
            r.height(),
        )
    }

    // xはスクロール前の一覧左端からの距離。区切り線の中央で操作を切り替える。
    fn name_at(&self, x: f32) -> bool {
        let i = Column::Name as usize;
        x < self.left[i] + self.width[i] - 4.0
    }

    fn item_at(&self, x: f32) -> bool {
        self.full_row || self.name_at(x)
    }

    // 選択色とドロップ先の枠には同じ範囲を使う。名前の編集欄は常に先頭列内に収める。
    fn selection_rect(&self, line: Rect) -> Rect {
        if self.full_row {
            line
        } else {
            self.cell(line, Column::Name)
        }
    }

    // 一方のバーを置くともう一方も必要になる場合がある。太さのアニメーション
    // ではなく、判定幅とウィンドウのサイズ変更用の余白で表示範囲を決める。
    fn body(&self, ui: &Ui, list: Rect, extent: f32) -> Rect {
        let mut body = list;
        let gutter = scroll::gutter(ui, list).ceil();
        let horizontal = self.total > list.width();
        if extent > list.height() || (horizontal && extent > list.height() - gutter) {
            body.max.x -= gutter;
        }
        if self.total > body.width() {
            body.max.y -= gutter;
        }
        body
    }

    fn drag(
        &mut self,
        ui: &Ui,
        tab: &Tab,
        area: Rect,
        state: &mut Option<ColumnDrag>,
        out: &mut Vec<Message>,
    ) {
        if state.is_some_and(|s| (s.tab, s.dataset) != (tab.id, tab.dataset)) {
            *state = None;
        }
        let r = area.translate(vec2(-tab.horizontal_offset, 0.0));
        // 高速な操作では押下と解放が同じフレームに届く。元の押下位置を基準にする。
        let mut release = None;
        let pointer = ui.input(|input| {
            for event in &input.events {
                match event {
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        ..
                    } => {
                        *state = None;
                        if !area.contains(*pos) {
                            continue;
                        }
                        for column in self.layout.order {
                            if !self.layout.visible(column) {
                                continue;
                            }
                            let cell = self.cell(r, column);
                            let resize = (cell.right()..cell.right() + 8.0).contains(&pos.x);
                            if resize || (column != Column::Name && cell.contains(*pos)) {
                                *state = Some(ColumnDrag {
                                    tab: tab.id,
                                    dataset: tab.dataset,
                                    column,
                                    start: pos.x,
                                    resize,
                                });
                                break;
                            }
                        }
                    }
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        ..
                    } => release = Some(*pos),
                    egui::Event::WindowFocused(false) => *state = None,
                    _ => {}
                }
            }
            input.pointer.latest_pos()
        });
        let Some(drag) = *state else { return };
        if release.is_some() {
            *state = None;
        }
        let Some(pos) = release.or(pointer) else {
            return;
        };
        let delta = pos.x - drag.start;
        if delta.abs() < 2.0 {
            return;
        }
        if drag.resize {
            let i = drag.column as usize;
            let width = (self.width[i] + delta).clamp(columns::MIN_WIDTH, 10_000.0);
            let change = width - self.width[i];
            let left = self.left[i];
            for x in &mut self.left {
                if *x > left {
                    *x += change;
                }
            }
            self.width[i] = width;
            self.total += change;
            if release.is_some() {
                out.push(Message::Columns(Change::Width(
                    tab.folder_key,
                    drag.column,
                    width,
                )));
            }
        } else if release.is_some()
            && area.contains(pos)
            && let Some(to) = self.target(r, pos, drag.column)
        {
            out.push(Message::Columns(self.layout.move_request(drag.column, to)));
        }
    }

    fn target(&self, r: Rect, pos: egui::Pos2, from: Column) -> Option<Column> {
        self.layout.order.into_iter().find(|&to| {
            to != Column::Name
                && from != to
                && self.layout.visible(to)
                && self.cell(r, to).expand2(vec2(4.0, 0.0)).contains(pos)
        })
    }

    fn header(
        &self,
        ui: &mut Ui,
        mut source: Headers<'_>,
        p: Palette,
        area: Rect,
        drag: Option<ColumnDrag>,
        out: &mut Vec<Message>,
    ) -> Option<Column> {
        let mut fit = None;
        let ui = &mut child(ui, area, "column-headers");
        let accessible = accessibility::headers(ui, area, self);
        let r = area.translate(vec2(-source.tab().horizontal_offset, 0.0));
        let resizing = drag.filter(|d| d.resize).map(|d| d.column);
        for column in self.layout.order {
            if !self.layout.visible(column) {
                continue;
            }
            let cell = self.cell(r, column);
            let title = columns::title(column);
            let tab = source.tab();
            let id = ui.scope_id().with(("column", tab.id, tab.dataset, column));
            let sense = if column == Column::Name {
                Sense::click()
            } else {
                Sense::click_and_drag()
            };
            let resp = ui.interact(cell, id, sense);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
            if accessible {
                accessibility::header(&resp, tab.sort, self, column);
            }
            if resp.hovered() {
                ui.painter().rect_filled(cell, 3, p.hover);
            }
            label(ui, cell, title, p.text, 13.0);
            let extra = column == Column::Cloud;
            if extra && resp.hovered() {
                resp.clone().on_hover_text(tr("表示専用の列です"));
            }
            if column == tab.sort.column {
                glyph(
                    ui,
                    rect(cell.right() - 16.0, r.top(), 14.0, r.height()),
                    if tab.sort.descending {
                        '\u{e70d}'
                    } else {
                        '\u{e70e}'
                    },
                    p.accent,
                    10.0,
                );
            }
            if resp.clicked()
                && !extra
                && resp
                    .interact_pointer_pos()
                    .is_none_or(|pos| cell.contains(pos))
            {
                out.push(Message::Sort(column));
            }

            // 見出しのクリック領域と列幅のつまみは重ねない。幅変更でソートさせない。
            let grip = rect(cell.right(), r.top(), 8.0, r.height());
            let drag = ui
                .interact(grip, id.with("width"), Sense::click_and_drag())
                .on_hover_cursor(egui::CursorIcon::ResizeColumn);
            if drag.double_clicked() && !out.iter().any(|m| matches!(m, Message::Columns(_))) {
                fit = Some(column);
            }
            let active = resizing == Some(column);
            let x = grip.center().x;
            ui.painter().vline(
                x,
                r.top() + 5.0..=r.bottom() - 5.0,
                if drag.hovered() || active {
                    (2.0, p.accent)
                } else {
                    (1.0, p.stroke)
                },
            );
            // 列番号だけでなく、読み上げの巡回順も画面の左から右に揃える。
            if self.path_after == Some(column)
                && let Headers::Tagged {
                    view,
                    visible,
                    can_resize,
                } = &mut source
                && let Some(sort) =
                    tags::path_header(ui, view, self, p, area, visible.clone(), *can_resize)
            {
                out.push(sort);
            }
        }
        if let Some(drag) = drag.filter(|d| !d.resize)
            && let Some(pos) = ui.input(|i| i.pointer.latest_pos())
            && area.contains(pos)
            && let Some(to) = self.target(r, pos, drag.column)
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let cell = self.cell(r, to);
            let x = if cell.left() < self.cell(r, drag.column).left() {
                cell.left() - 4.0
            } else {
                cell.right() + 4.0
            };
            ui.painter().vline(x, r.y_range(), (2.0, p.accent));
        }
        if ui.input(|i| {
            ui.is_enabled()
                && i.pointer.secondary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|pos| area.contains(pos))
        }) && let Some(point) = context_menu::cursor_position()
        {
            out.push(Message::ColumnMenu(point));
        }
        fit
    }
}

fn kind_text(entry: &Entry) -> Option<String> {
    let suffix = entry.kind_suffix()?.to_string_lossy();
    Some(if suffix.starts_with('.') {
        suffix.into_owned()
    } else {
        format!(".{suffix}")
    })
}

// 文字数では日本語や絵文字の横幅を求められないので、描画時と同じフォントで測る。
fn fit_width(
    ui: &Ui,
    tab: &Tab,
    column: Column,
    visible: std::ops::Range<usize>,
    clock: &crate::dates::Clock,
    tags: &crate::tags::Tags,
    tagged: Option<&[crate::app::tag_view::Item]>,
) -> f32 {
    let measure = |text: String, size| {
        ui.painter()
            .layout_no_wrap(text, FontId::proportional(size), Color::WHITE)
            .size()
            .x
    };
    // ソートしていない列にも、後から矢印を表示できる余白を確保する。
    let mut width = measure(columns::title(column).to_owned(), 13.0) + 16.0;
    for pos in visible {
        let index = tab.order.visible[pos];
        let entry = &tab.entries[index];
        let size = tab.font_size;
        let content = match column {
            Column::Name => {
                tab.icon_side() + 8.0 + measure(entry.name.to_string_lossy().into_owned(), size)
            }
            Column::Size => measure(display_size(entry), size),
            Column::Kind => kind_text(entry).map_or(0.0, |s| measure(s, size)),
            Column::Tags => {
                let badges = |path: &Path| {
                    tags.badges(path)
                        .map(|tag| measure(tag.name.clone(), size) + 29.0)
                        .sum::<f32>()
                };
                if let Some(items) = tagged {
                    badges(&items[index].path)
                } else {
                    tab.history
                        .current()
                        .map_or(0.0, |parent| badges(&parent.join(&entry.name)))
                }
            }
            Column::Modified if entry.modified != 0 => measure(clock.text(entry.modified), size),
            Column::Created if entry.created != 0 => measure(clock.text(entry.created), size),
            _ => 0.0,
        };
        width = width.max(content);
    }
    // 8は列境界の操作領域、4は文字の末尾の余白。
    (width + 12.0).ceil().clamp(columns::MIN_WIDTH, 10_000.0)
}

fn rename_length(name: &str, directory: bool) -> usize {
    let stem = if directory {
        name
    } else {
        Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(name)
    };
    stem.chars().count()
}

// 名前を変更し始めたときとキーで移動したときだけ、見える範囲までスクロールする。
// 矩形選択とファイルのドラッグで、端から18ポイント以内では30msに1行分スクロールする。
fn content_height(tab: &Tab, area: Rect) -> f32 {
    grid::Grid::new(tab, area).map_or_else(
        || tab.order.lines() as f32 * tab.row_height(),
        |g| g.rows as f32 * g.height,
    )
}

fn scroll_at_edge(ui: &Ui, tab: &mut Tab, area: Rect, y: f32) {
    let margin = 18.0_f32.min(area.height() / 3.0);
    let direction = if y < area.top() + margin {
        -1.0
    } else if y >= area.bottom() - margin {
        1.0
    } else {
        return;
    };
    let row = tab.row_height();
    let max = (content_height(tab, area) - area.height()).max(0.0);
    let dt = ui.input(|i| i.stable_dt.min(0.05));
    let offset = (tab.offset + direction * row * dt / 0.03).clamp(0.0, max);
    if offset != tab.offset {
        tab.offset = offset;
        ui.ctx().request_repaint();
    }
}

fn reveal_offset(offset: f32, height: f32, position: usize, row: f32) -> f32 {
    let top = position as f32 * row;
    offset.clamp((top + row - height).max(0.0).min(top), top)
}

struct ListView<'a> {
    accessible: bool,
    clock: &'a crate::dates::Clock,
    tags: &'a crate::tags::Tags,
    preferences: crate::preferences::Preferences,
    preview: Option<marquee::Preview>,
    body: Rect,
    colors: Palette,
    columns: &'a Columns,
    rect: Rect,
    focus: bool,
    edit: Option<&'a Edit>,
    rename_field: &'a std::cell::Cell<Option<(Id, Rect)>>,
}

impl ListView<'_> {
    fn blank(&self, ui: &Ui, tab: &Tab, blank: Rect, out: &mut Vec<Message>) {
        let resp = ui.interact(
            blank,
            ui.scope_id()
                .with(("blank", tab.id, blank.left().to_bits())),
            Sense::click(),
        );
        if resp.secondary_clicked()
            && let Some(point) = context_menu::cursor_position()
        {
            out.push(Message::BlankMenu(tab.id, tab.dataset, point));
        } else if self.preview.is_none()
            && resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
            && ui.ctx().input(|i| i.modifiers.is_none())
        {
            out.push(Message::BlankListClick(
                tab.id,
                tab.dataset,
                (pos.x.into(), pos.y.into()),
                Instant::now(),
            ));
        }
    }

    fn draw(
        &self,
        ui: &mut Ui,
        tab: &mut Tab,
        icons: &mut IconCache,
        out: &mut Vec<Message>,
    ) -> std::ops::Range<usize> {
        if let Some(grid) = grid::Grid::new(tab, self.rect) {
            return self.cards(ui, tab, icons, grid, out);
        }
        let list = self.rect;
        let mut sub = child(ui, list, "files");
        let lines = tab.order.lines();
        let row = tab.row_height();
        let content_width = self.columns.total.max(list.width() - scroll::LIST_GUTTER);
        let viewport_height = self.body.height();
        if let Some(pos) = tab.reveal_position.take() {
            tab.offset = reveal_offset(tab.offset, viewport_height, tab.order.line(pos), row);
        }
        if let Some(focus) = &mut tab.section_focus
            && std::mem::take(&mut focus.reveal)
            && let Some(group) = tab.order.sections.get(focus.index)
        {
            tab.offset = reveal_offset(tab.offset, viewport_height, group.row, row);
        }
        // 一覧内の行高を統一すると、画面に必要な範囲だけがクロージャに渡される。
        let scroll = ScrollArea::both()
            .id_salt(("files", tab.id))
            .auto_shrink([false, false])
            .list_body(list, self.body)
            .scroll_offset(vec2(tab.horizontal_offset, tab.offset))
            .animated(false)
            .show_rows(&mut sub, row, lines, |ui, range| {
                ui.set_clip_rect(ui.clip_rect().intersect(self.body));
                ui.set_min_width(content_width);
                for pos in range.clone() {
                    let (_, line) = ui.allocate_space(vec2(content_width, row));
                    if let Some(index) = tab.order.section(pos) {
                        self.section(ui, tab, index, line, out);
                    } else {
                        self.row(ui, tab, icons, tab.order.before(pos), line, out);
                    }
                }
                tab.order.before(range.start)..tab.order.before(range.end)
            });
        let mut offset = scroll.state.clamped_offset();
        if self.accessible {
            accessibility::scrollbars(&mut sub, &scroll, &mut offset, row);
        }
        tab.offset = offset.y;
        tab.horizontal_offset = offset.x;
        let y = list.top() + lines as f32 * row - tab.offset;
        // eguiは前フレームの領域を使ってクリックを判定するため、選択中も余白を登録する。
        if y < self.body.bottom() {
            let blank = rect(list.left(), y, self.body.width(), self.body.bottom() - y);
            self.blank(ui, tab, blank, out);
        }
        if let Some(preview) = &self.preview {
            preview.paint(ui, self.body, self.colors);
        }
        scroll.inner
    }

    fn section(&self, ui: &mut Ui, tab: &Tab, index: usize, line: Rect, out: &mut Vec<Message>) {
        let item = &tab.order.sections[index];
        let p = self.colors;
        let line = line.intersect(self.body);
        if !line.is_positive() {
            return;
        }
        let id = ui
            .scope_id()
            .with(("section", tab.id, tab.order_revision, index));
        ui.painter().rect_filled(line, 0, p.header);
        let area = line.with_max_x(line.right() - if item.folded { 0.0 } else { 85.0 });
        let title = item.title();
        let fold = hit(ui, area, id, &title);
        if fold.hovered() {
            ui.painter().rect_filled(area, 2, p.hover);
        }
        if tab
            .section_focus
            .as_ref()
            .is_some_and(|focus| focus.index == index)
        {
            ui.painter()
                .rect_stroke(line, 2., (1., p.accent), egui::StrokeKind::Inside);
        }
        glyph(
            ui,
            rect(area.left() + 3.0, line.top(), 20.0, line.height()),
            if item.folded { '\u{e76c}' } else { '\u{e70d}' },
            p.text,
            11.0,
        );
        label(
            ui,
            area.with_min_x(area.left() + 26.0),
            &title,
            p.accent,
            tab.font_size,
        );
        if accessibility::toggle(&fold, !item.folded, || format!("ListGroup/{}", item.label)) {
            out.push(Message::Section(tab.id, tab.order_revision, index, false));
        }
        // グループ見出しは項目でも余白でもない。右クリックで背景メニューを開かない。
        if !item.folded {
            let select = line.with_min_x(area.right());
            label(ui, select, tr("すべて選択"), p.accent, 12.0);
            if hit(
                ui,
                select,
                id.with("select"),
                tr("このグループをすべて選択"),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
            {
                out.push(Message::Section(tab.id, tab.order_revision, index, true));
            }
        }
    }

    fn row(
        &self,
        ui: &mut Ui,
        tab: &Tab,
        icons: &mut IconCache,
        position: usize,
        line: Rect,
        out: &mut Vec<Message>,
    ) {
        let p = self.colors;
        let index = tab.order.visible[position];
        let entry = &tab.entries[index];
        let name = entry.name.to_string_lossy();
        let selected = tab.selection.contains(index);
        let selected = self
            .preview
            .as_ref()
            .map_or(selected, |preview| preview.selected(position, selected));
        let details = tab.mode == grid::Mode::Details;
        let mut first = if details {
            self.columns.cell(line, Column::Name)
        } else {
            line.shrink(5.0)
        };
        let editing = self.edit.filter(
            |e| matches!(&e.kind,EditKind::Rename(path) if path.file_name()==Some(&entry.name)),
        );
        let mut hovered_row = None;
        let mut name_hint = None;
        if editing.is_none() {
            let response = ui.interact(
                line.intersect(self.body),
                ui.scope_id()
                    .with(("row", tab.id, tab.dataset, &entry.name)),
                Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &name)
            });
            if self.accessible
                && let Some(path) = tab.path(index)
            {
                accessibility::Rows {
                    columns: self.columns,
                    body: self.body,
                    clock: self.clock,
                    tags: self.tags,
                    icons: Some(icons),
                    editing: self.edit.is_some(),
                }
                .publish_row(ui, tab, &path, position, line, &response);
            }
            if response.contains_pointer() {
                hovered_row = Some(response.id);
            }
            if response.hovered() {
                ui.painter().rect_filled(line, 3, p.hover);
            }
            if selected {
                ui.painter().rect_filled(
                    if details {
                        self.columns.selection_rect(line)
                    } else {
                        line.shrink(1.0)
                    },
                    3,
                    p.selection,
                );
                ui.painter().rect_filled(
                    rect(
                        first.left() - 4.0,
                        line.top() + 4.0,
                        2.5,
                        line.height() - 8.0,
                    ),
                    1,
                    p.accent,
                );
            }
            // 複数選択時は次の Shift+矢印の起点を、全行選択の背景と別に示す。
            // Ctrl+矢印で現在行だけを移した場合も、枠は名前の列にとどめる。
            if details
                && self.preview.is_none()
                && tab.section_focus.is_none()
                && tab.cursor == Some(index)
                && (tab.row_focus || tab.selection.count(tab.order.visible.len()) > 1)
            {
                ui.painter().rect_stroke(
                    first.expand2(vec2(2., 0.)),
                    1.,
                    (1., p.accent),
                    egui::StrokeKind::Inside,
                );
            }
            let pos = response.interact_pointer_pos().unwrap_or(first.center());
            let x = pos.x - line.left();
            if response.secondary_clicked()
                && let Some(point) = context_menu::cursor_position()
            {
                // 行全体を選択色で強調していても、右クリックの対象は名前列だけ。
                // サイズ・日時などで誤って選択中の複数ファイルを操作しないようにする。
                if !details || self.columns.name_at(x) {
                    out.push(Message::RowMenu(tab.id, tab.order_revision, index, point));
                } else {
                    out.push(Message::BlankMenu(tab.id, tab.dataset, point));
                }
            } else if self.preview.is_none() && response.clicked() {
                let m = accessibility::selection_modifiers(&response);
                out.push(Message::Row(
                    tab.id,
                    tab.order_revision,
                    index,
                    m.ctrl,
                    m.shift,
                    RowClick {
                        on_name: !details || self.columns.name_at(x),
                        name_cell: details
                            && m.is_none()
                            && first.contains(pos)
                            && response.interact_pointer_pos().is_some(),
                        position: (pos.x.into(), pos.y.into()),
                        when: Instant::now(),
                    },
                ));
            }
            if self.preview.is_none() && response.hovered() {
                name_hint = Some(response);
            }
        }
        if !details {
            if self.card(ui, tab, icons, index, line, out)
                && let Some(hint) = name_hint
            {
                hint.on_hover_text(name.as_ref());
            }
            return;
        }
        if self.preferences.horizontal_lines {
            ui.painter()
                .hline(line.x_range(), line.bottom(), (1.0, p.stroke));
        }
        if self.preferences.vertical_lines {
            for column in self.columns.layout.order {
                if self.columns.layout.visible(column) {
                    let x = self.columns.cell(line, column).right() + 4.0;
                    ui.painter().vline(x, line.y_range(), (1.0, p.stroke));
                }
            }
        }
        let side = tab.icon_side().min(first.width());
        let icon = rect(first.left() + 1.0, line.center().y - side / 2.0, side, side);
        let (image_alpha, name_alpha) = icons.cut.opacity(tab.history.current(), entry);
        if let Some(id) = icons
            .overlays
            .texture(tab, index)
            .or_else(|| icons.image(entry))
        {
            ui.painter().image(
                id,
                icon,
                rect(0.0, 0.0, 1.0, 1.0),
                Color::WHITE.gamma_multiply(image_alpha),
            );
        } else {
            glyph(
                ui,
                icon,
                if entry.directory {
                    '\u{e8b7}'
                } else {
                    '\u{e7c3}'
                },
                p.muted.gamma_multiply(image_alpha),
                14.0,
            );
        }
        first.min.x += side + 8.0;
        if let Some(edit) = editing {
            self.rename_field.set(Some(editor(
                ui,
                first,
                edit,
                self.focus,
                rename_length(&edit.text, entry.directory),
                tab.font_size,
                out,
            )));
        } else {
            if first.is_positive()
                && !self.columns.layout.visible(Column::Tags)
                && !self.tags.empty()
                && let Some(parent) = tab.history.current()
            {
                first = tags::badges(ui, self.tags, &parent.join(&entry.name), first);
            }
            if file_name_label(
                ui,
                first,
                &name,
                p.text.gamma_multiply(name_alpha),
                tab.font_size,
            ) && let Some(hint) = name_hint
            {
                hint.on_hover_text(name.as_ref());
            }
        }
        let tag_cell = self.columns.cell(line, Column::Tags);
        if tag_cell.is_positive()
            && ui.is_rect_visible(tag_cell)
            && !self.tags.empty()
            && let Some(parent) = tab.history.current()
        {
            tags::column(
                ui,
                self.tags,
                &parent.join(&entry.name),
                tag_cell,
                p.text,
                tab.font_size,
            );
        }
        let status = self.columns.cell(line, Column::Cloud);
        if status.is_positive() && ui.is_rect_visible(status) {
            let (state, sync, badges) = icons.overlays.status(tab, index);
            cloud_status::draw(
                ui,
                p,
                hovered_row,
                status,
                tab.font_size / self.preferences.density.sizes().1,
                (state, sync, badges),
            );
        }
        let size = self.columns.cell(line, Column::Size);
        if ui.is_rect_visible(size) && size.is_positive() {
            ui.painter_at(size).text(
                size.right_center(),
                Align2::RIGHT_CENTER,
                display_size(entry),
                FontId::proportional(tab.font_size),
                p.text,
            );
        }
        if self.columns.layout.visible(Column::Kind)
            && let Some(kind) = kind_text(entry)
        {
            label(
                ui,
                self.columns.cell(line, Column::Kind),
                &kind,
                p.muted,
                tab.font_size,
            );
        }
        // 画面内の日時だけを文字列に変換する。非表示の作成日時には変換コストをかけない。
        for (column, time) in [
            (Column::Modified, entry.modified),
            (Column::Created, entry.created),
        ] {
            let cell = self.columns.cell(line, column);
            if cell.is_positive() && ui.is_rect_visible(cell) && time != 0 {
                label(ui, cell, &self.clock.text(time), p.text, tab.font_size);
                if let Some(delay) = self.clock.refresh_after(time) {
                    ui.ctx().request_repaint_after(delay);
                }
            }
        }
    }
}

// 一覧のKB列は切り上げ表示だが、ステータスバーは元のバイト数を合計してから変換する。
pub(crate) fn status_size(bytes: u128) -> String {
    let (size, unit) = scaled_size(bytes as f64);
    let digits = if size >= 100.0 {
        0
    } else if size >= 10.0 {
        1
    } else {
        2
    };
    let mut text = format!("{size:.digits$} {unit}");
    if digits != 0
        && matches!(
            crate::language::current().code(),
            "de-DE" | "fr-FR" | "es-ES"
        )
        && let Some(pos) = text.find('.')
    {
        text.replace_range(pos..pos + 1, ",");
    }
    text
}

fn scaled_size(mut size: f64) -> (f64, &'static str) {
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = next;
    }
    (size, unit)
}

fn restore_warning(ui: &Ui, app: &mut Explorer, p: Palette, mut area: Rect) -> Rect {
    // 通常のステータスが更新された後も、復元に失敗した項目を確認できるようにする。
    if let Some(warning) = &app.restore_warning {
        let icon = Rect::from_min_size(area.min + vec2(12., 0.), vec2(20., area.height()));
        glyph(ui, icon, '\u{e7ba}', p.accent, 15.);
        let response = ui
            .interact(icon, ui.scope_id().with("restore-warning"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, warning));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_author_id("SessionWarning");
        });
        egui::Popup::from_toggle_button_response(&response)
            .align(egui::RectAlign::TOP_START)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(360.)
            .show(|ui| {
                ui.set_width(360.);
                ui.add(egui::Label::new(warning).wrap().selectable(true));
                if app.can_repair_session
                    && ui
                        .add_enabled(!app.busy, egui::Button::new(tr("タブの所属を修復")))
                        .clicked()
                {
                    app.repair_requested = true;
                    ui.close();
                }
                if app.session_protected
                    && ui
                        .add_enabled(
                            !app.busy,
                            egui::Button::new(tr("現在のタブを別フォルダーに保存")),
                        )
                        .clicked()
                {
                    app.export_requested = true;
                    ui.close();
                }
            });
        area.min.x += 24.;
    }
    area
}

// ホームやタグにタブを切り替えた後も、進捗と中止操作を同じ場所に残す。
fn transfer_status(ui: &mut Ui, app: &Explorer, p: Palette, r: Rect) -> bool {
    let Some(progress) = app.transfer_progress.as_ref().filter(|_| app.busy) else {
        let Some((summary, report)) = &app.transfer_report else {
            return false;
        };
        let tab = &app.tabs[app.active];
        // 別操作のメッセージや読み込み中の表示に、前の転送結果を重ねない。
        if app.busy || tab.loading || tab.filtering() || tab.error.is_some() || *summary != app.note
        {
            return false;
        }
        let area = r.shrink2(vec2(12., 0.));
        let button = area
            .with_min_x((area.right() - 98.).max(area.left()))
            .shrink2(vec2(0., 2.));
        if !button.is_positive() {
            return false;
        }
        let text = area.with_max_x(button.left() - 8.);
        accessibility::status(ui, area, || summary.clone());
        if text.is_positive() {
            label(ui, text, summary, p.muted, 13.);
            ui.interact(text, ui.scope_id().with("status-note"), Sense::hover())
                .on_hover_ui(|ui| crate::transfer::details(ui, summary));
        }
        let response = ui
            .place(button, egui::Button::new(tr("詳細")))
            .on_hover_text(report.title());
        egui::Popup::menu(&response)
            .width((ui.ctx().content_rect().width() - 64.).clamp(120., 560.))
            .show(|ui| report.show(ui));
        return true;
    };
    let mut area = r.shrink2(vec2(12.0, 0.0));
    let status: String = {
        use fast_explorer::shell::TransferStage;
        // 通知ごとに UI を起こさず、表示しているペインだけ最新の進捗を読む。
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
        if progress.cancelled() {
            tr("中止しています…").into()
        } else {
            let width = area.width().clamp(0., 106.);
            let button = Rect::from_min_max(pos2(area.right() - width, area.top()), area.max)
                .shrink2(vec2(0., 2.));
            area.max.x = button.left() - 8.;
            if button.is_positive() && ui.place(button, egui::Button::new(tr("キャンセル")))
                .on_hover_text(tr("中止後も転送済みの項目は残ります。記録が終わっていないコピーは元に戻せません。"))
                .clicked() {
                progress.cancel();
            }
            match progress.stage() {
                TransferStage::Preparing => tr("転送を準備しています…").into(),
                TransferStage::Shell(None) => tr("転送中…").into(),
                TransferStage::Shell(Some(percent)) => format!("{} {percent}%", tr("転送中…")),
                TransferStage::Recording { done, total } => {
                    format!("{} {done} / {total}", tr("コピー履歴を記録中…"))
                }
            }
        }
    };
    accessibility::status(ui, area, || status.clone());
    label(ui, area, &status, p.muted, 13.0);
    true
}

fn status_bar(ui: &mut Ui, app: &Explorer, p: Palette, r: Rect, out: &mut Vec<Message>) {
    if transfer_status(ui, app, p, r) {
        return;
    }
    let t = &app.tabs[app.active];
    let mut area = r.shrink2(vec2(12.0, 0.0));
    let status = if let Some(error) = &t.error {
        error.clone()
    } else if t.loading {
        tr("読み込み中…").into()
    } else if t.filtering() {
        tr("絞り込み中…").into()
    } else if app.busy {
        tr("処理中…").into()
    } else if !app.note.is_empty() {
        app.note.clone()
    } else if app.restoring_tab() {
        tr("閉じたタブを読み込み中…").into()
    } else {
        let text = if !t.has_filter() {
            crate::language::item_count(t.entries.len())
        } else {
            format!(
                "{} / {}",
                t.order.visible.len(),
                crate::language::item_count(t.entries.len())
            )
        };
        let n = t.selection.count(t.order.visible.len());
        accessibility::status(ui, r, || {
            if n == 0 {
                text.clone()
            } else {
                let mut selection = crate::language::selected_count(n);
                if let Some(bytes) = t.selection.file_bytes() {
                    selection.push_str("  ");
                    selection.push_str(&status_size(bytes));
                }
                selection
            }
        });
        let font = FontId::proportional(13.0);
        let count = ui.painter().text(
            area.left_center(),
            Align2::LEFT_CENTER,
            text,
            font.clone(),
            p.text,
        );
        area.min.x = count.right() + 16.0;
        if let Some(bytes) = t.selection.file_bytes() {
            let size = status_size(bytes);
            let value = if n > 1 {
                crate::language::fill("合計 {0}", size)
            } else {
                size
            };
            let bounds = ui.painter().text(
                area.right_center(),
                Align2::RIGHT_CENTER,
                value,
                font.clone(),
                p.text,
            );
            area.max.x = bounds.left() - 16.0;
        }
        if let Some(path) = t.single_path() {
            let full = path.to_string_lossy();
            // 末尾のファイル名が見えるように省略し、コピーには表示用文字列を使わない。
            let galley = ui.painter().layout_no_wrap(full.to_string(), font, p.muted);
            let width = galley.size().x.min(area.width());
            area.max.x = area.min.x + width;
            let pos = pos2(
                area.right() - galley.size().x,
                area.center().y - galley.size().y / 2.0,
            );
            let response = ui.interact(area, ui.scope_id().with("status-path"), Sense::click());
            if galley.size().x > width {
                label(ui, area, "…", p.muted, 13.0);
                area.min.x += 14.0;
            }
            ui.painter_at(area).galley(pos, galley, p.muted);
            if response.on_hover_text(full.as_ref()).secondary_clicked()
                && let Some(point) = context_menu::cursor_position()
            {
                out.push(Message::StatusMenu(point));
            }
            return;
        }
        if n == 0 {
            return;
        }
        label(ui, area, &crate::language::selected_count(n), p.muted, 13.0);
        return;
    };
    accessibility::status(ui, r, || status.clone());
    label(ui, area, &status, p.muted, 13.0);
    if area.is_positive() && !app.note.is_empty() && status == app.note {
        ui.interact(area, ui.scope_id().with("status-note"), Sense::hover())
            .on_hover_ui(|ui| crate::transfer::details(ui, &status));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_status_opens_details_only_for_the_matching_result() {
        use std::sync::Arc;
        let ctx = egui::Context::default();
        let mut app = Explorer::create(None);
        let mut outcome = crate::file_drop::Outcome::failed(r"C:\先".into());
        let issues = fast_explorer::shell::TransferIssues {
            failed: 4,
            examples: (1..=4)
                .map(|i| {
                    (
                        PathBuf::from(format!("file{i}.txt")),
                        windows::Win32::Foundation::E_ACCESSDENIED,
                    )
                })
                .collect(),
            ..Default::default()
        };
        outcome.issue_report = crate::transfer::IssueReport::new(&issues);
        app.update(
            Message::DropDone(Arc::new(outcome)),
            &crate::worker::Workers::new(ctx.clone()),
        );
        let draw = |app: &Explorer, pressed: Option<bool>| {
            let pos = pos2(450., 390.);
            let mut input = egui::RawInput {
                screen_rect: Some(rect(0., 0., 640., 420.)),
                events: vec![egui::Event::PointerMoved(pos)],
                ..Default::default()
            };
            if let Some(pressed) = pressed {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                });
            }
            let mut frame = ctx.run_ui(input, |ui| {
                transfer_status(ui, app, Palette::new(false), rect(0., 376., 512., 28.));
            });
            frame.textures_delta.clear();
            frame.shapes.iter().any(|shape| {
                matches!(&shape.shape,
                egui::Shape::Text(text) if text.galley.text() == "file4.txt")
            })
        };
        assert!(!draw(&app, None));
        draw(&app, Some(true));
        draw(&app, Some(false));
        assert!(draw(&app, None));
        app.note.clear();
        assert!(!draw(&app, None));
    }

    #[test]
    fn transfer_status_shows_the_batch_and_cancels_only_the_running_transfer() {
        use fast_explorer::shell::{TransferProgress, TransferStage};
        let ctx = egui::Context::default();
        let mut app = Explorer::create(None);
        let progress = std::sync::Arc::new(TransferProgress::default());
        app.transfer_progress = Some(progress.clone());
        let pos = pos2(450., 24.);
        let draw = |app: &Explorer, pressed: Option<bool>| {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::PointerMoved(pos));
            if let Some(pressed) = pressed {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                });
            }
            let mut frame = ctx.run_ui(input, |ui| {
                assert_eq!(
                    transfer_status(ui, app, Palette::new(false), rect(0., 10., 512., 28.)),
                    app.busy
                );
            });
            frame.textures_delta.clear();
            frame
                .shapes
                .into_iter()
                .filter_map(|shape| match shape.shape {
                    egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(draw(&app, None).is_empty());
        app.busy = true;
        progress.report(TransferStage::Shell(Some(33)));
        assert!(draw(&app, None).iter().any(|s| s.contains("33%")));
        progress.report(TransferStage::Recording { done: 2, total: 5 });
        assert!(draw(&app, Some(true)).iter().any(|s| s.contains("2 / 5")));
        assert!(!progress.cancelled());
        draw(&app, Some(false));
        assert!(progress.cancelled());
        assert!(draw(&app, None).iter().any(|s| s == tr("中止しています…")));
        app.busy = false;
        assert!(draw(&app, None).is_empty());
    }

    #[test]
    fn startup_fonts_keep_language_fallbacks_after_worker_preload() {
        use crate::{language::Language, worker::Workers};
        let workers = Workers::prepare();
        let shared = workers
            .preload(common_fonts)
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        assert!(!shared.font_data.contains_key("Language"));
        for language in Language::all() {
            let ctx = egui::Context::default();
            language.with_active(|| install_prepared_fonts(&ctx, shared.clone()));
            let mut frame = ctx.run_ui(Default::default(), |ui| {
                ui.ctx().fonts(|fonts| {
                    let defs = fonts.definitions();
                    let actual = &defs.families[&FontFamily::Proportional];
                    let order = ["UI", "Hindi", "Language", "Japanese", "Emoji"];
                    let expected: Vec<_> = order
                        .into_iter()
                        .filter(|name| defs.font_data.contains_key(*name))
                        .collect();
                    assert_eq!(&actual[..expected.len()], expected);
                    if language.font().is_none() {
                        assert!(!defs.font_data.contains_key("Language"));
                    }
                    if let Some((file, index)) = language.font()
                        && PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default())
                            .join("Fonts")
                            .join(file)
                            .is_file()
                    {
                        assert_eq!(defs.font_data["Language"].index, index);
                    }
                    if shared.font_data.contains_key(ICON_FONT) {
                        assert_eq!(
                            defs.families[&FontFamily::Name(ICON_FONT.into())][0],
                            ICON_FONT
                        );
                    }
                });
            });
            frame.textures_delta.clear();
        }
        assert!(workers.next().is_none());
    }

    #[test]
    fn kind_column_keeps_dotfile_suffix_and_original_case() {
        for (name, expected) in [
            (".Env", Some(".Env")),
            (".env.Local", Some(".Local")),
            ("資料.メモ", Some(".メモ")),
            ("abc", None),
            ("empty.", None),
        ] {
            let file = Entry::new(name.into(), 0, 0, 0);
            assert_eq!(kind_text(&file).as_deref(), expected);
        }
        let folder = Entry::new(
            ".config".into(),
            windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY.0,
            0,
            0,
        );
        assert_eq!(kind_text(&folder), None);
    }

    #[test]
    fn missing_supplementary_letter_loads_symbol_font_only_on_demand() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        enable_symbol_fallback(&ctx);
        let draw = |text: &str| {
            let mut valid = false;
            let mut frame = ctx.run_ui(Default::default(), |ui| {
                valid = ui.fonts_mut(|fonts| fonts.has_glyphs(&FontId::proportional(13.), text));
                ui.label(text);
            });
            frame.textures_delta.clear();
            valid
        };
        assert!(draw("資料.txt"));
        assert!(!ctx.fonts(|fonts| {
            fonts
                .definitions()
                .font_data
                .contains_key("Segoe UI Symbol")
        }));
        let until = Instant::now() + std::time::Duration::from_secs(5);
        while !draw("資料𐐀𐐨.txt") {
            assert!(Instant::now() < until, "補助平面の文字を描画できません");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn filename_hint_follows_measured_width_not_utf8_length() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        for scale in [1., 1.25, 1.5, 2.] {
            ctx.set_pixels_per_point(scale);
            ctx.run_ui(Default::default(), |ui| {
                for name in [
                    "日本語の報告書😀.txt",
                    "WIDE.txt",
                    "iiiiiiiiiiiiiiiiiiiiiiiiiiiii.txt",
                ] {
                    let measured = ui
                        .painter()
                        .layout_no_wrap(name.into(), FontId::proportional(13.), Color::WHITE)
                        .size()
                        .x;
                    for (margin, clipped) in [(2., false), (-2., true)] {
                        let field = rect(0., 0., measured + margin, 32.);
                        assert_eq!(
                            file_name_label(ui, field, name, Color::WHITE, 13.),
                            clipped,
                            "{name} {scale}"
                        );
                    }
                }
            })
            .textures_delta
            .clear();
        }
    }

    #[test]
    fn breadcrumbs_keep_the_leaf_and_reuse_common_widths() {
        let mut t = Trail::default();
        let a = Path::new(r"C:\親\子\長い名前");
        t.update(a, 1., |_| 34.);
        assert_eq!(t.visible(52.), 3);
        assert_eq!(t.visible(154.), 2);
        assert_eq!(t.visible(248.), 0);
        for _ in 0..1000 {
            t.update(a, 1., |_| panic!("同一パスを再計測"));
        }
        let mut count = 0;
        t.update(Path::new(r"C:\親\子\別名"), 1., |_| {
            count += 1;
            34.
        });
        assert_eq!(count, 1);
        t.update(a, 1.5, |_| {
            count += 1;
            34.
        });
        assert_eq!(count, 5);
    }

    // 実ファイルには触れず、アドレスバーの描画で確定した座標をクリックする。
    fn address_frame(
        ctx: &egui::Context,
        app: &Explorer,
        trail: &mut Trail,
        width: f32,
        click: Option<Id>,
    ) -> (Id, Vec<Message>) {
        address_click(ctx, app, trail, width, click, egui::PointerButton::Primary)
    }

    fn address_click(
        ctx: &egui::Context,
        app: &Explorer,
        trail: &mut Trail,
        width: f32,
        click: Option<Id>,
        button: egui::PointerButton,
    ) -> (Id, Vec<Message>) {
        let mut input = egui::RawInput {
            screen_rect: Some(rect(0., 0., 900., 560.)),
            ..Default::default()
        };
        if let Some(id) = click {
            let pos = ctx.read_response(id).unwrap().rect.center();
            input.events.push(egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
        }
        let mut scope = Id::NULL;
        let mut out = Vec::new();
        ctx.run_ui(input, |ui| {
            scope = ui.scope_id();
            let palette = Palette::new(ui.visuals().dark_mode);
            address_bar(
                ui,
                app,
                palette,
                rect(40., 60., width, ADDRESS),
                false,
                trail,
                &mut out,
            );
        })
        .textures_delta
        .clear();
        (scope, out)
    }

    #[test]
    fn breadcrumb_overflow_lists_every_hidden_parent_and_navigates_only_on_choice() {
        for dark in [false, true] {
            for scale in [1., 1.25, 1.5, 2.] {
                let ctx = egui::Context::default();
                ctx.set_pixels_per_point(scale);
                ctx.set_visuals(if dark {
                    egui::Visuals::dark()
                } else {
                    egui::Visuals::light()
                });
                let mut app = Explorer::create(None);
                app.tabs[0]
                    .history
                    .visit(r"C:\parent\child\parent\very-long-current-folder-資料".into());
                let mut trail = Trail::default();
                let width = 208.;
                let (scope, _) = address_frame(&ctx, &app, &mut trail, width, None);
                assert_eq!(trail.dpi, scale);
                let start = trail.visible(width - 90.);
                assert_eq!(start, 4);
                let id = scope.with(("ancestor", app.tabs[0].id, start));
                let leaf = scope.with(("crumb", start));
                let button = ctx.read_response(id).unwrap().rect;
                let current = ctx.read_response(leaf).unwrap().rect;
                assert_eq!(current.left() - button.right(), 16.);
                assert_eq!(current.width(), 80.);
                let (_, opened) = address_frame(&ctx, &app, &mut trail, width, Some(id));
                assert!(opened.is_empty() && trail.menu_open);
                address_frame(&ctx, &app, &mut trail, width, None);
                for index in 0..start {
                    assert!(ctx.read_response(id.with(index)).is_some());
                }
                let (_, chosen) =
                    address_frame(&ctx, &app, &mut trail, width, Some(id.with(1_usize)));
                assert!(
                    matches!(chosen.as_slice(), [Message::AddressAncestor(tab, path)] if *tab == app.tabs[0].id && path == Path::new(r"C:\parent"))
                );
                assert!(!trail.menu_open);
            }
        }
    }

    #[test]
    fn narrow_current_crumb_opens_hidden_ancestors_only_on_right_click() {
        let ctx = egui::Context::default();
        let mut app = Explorer::create(None);
        app.tabs[0]
            .history
            .visit(r"C:\parent\child\deep-current-folder".into());
        let mut trail = Trail::default();
        let width = 140.;
        let (scope, _) = address_frame(&ctx, &app, &mut trail, width, None);
        let leaf = scope.with(("crumb", 3_usize));
        let (_, opened) = address_click(
            &ctx,
            &app,
            &mut trail,
            width,
            Some(leaf),
            egui::PointerButton::Secondary,
        );
        assert!(opened.is_empty() && trail.menu_open);
        address_frame(&ctx, &app, &mut trail, width, None);
        let (_, chosen) = address_frame(&ctx, &app, &mut trail, width, Some(leaf.with(1_usize)));
        assert!(
            matches!(chosen.as_slice(), [Message::AddressAncestor(_, path)] if path == Path::new(r"C:\parent"))
        );
        assert!(!trail.menu_open);
    }

    #[test]
    fn clicking_the_current_crumb_edits_while_parent_crumbs_navigate() {
        let ctx = egui::Context::default();
        let mut app = Explorer::create(None);
        app.tabs[0].history.visit(r"C:\parent\child".into());
        let mut trail = Trail::default();
        let (scope, _) = address_frame(&ctx, &app, &mut trail, 720., None);
        let (_, current) = address_frame(
            &ctx,
            &app,
            &mut trail,
            720.,
            Some(scope.with(("crumb", 2_usize))),
        );
        assert!(matches!(current.as_slice(), [Message::EditAddress]));
        let (_, parent) = address_frame(
            &ctx,
            &app,
            &mut trail,
            720.,
            Some(scope.with(("crumb", 1_usize))),
        );
        assert!(
            matches!(parent.as_slice(), [Message::AddressAncestor(_, path)] if path == Path::new(r"C:\parent"))
        );
    }

    #[test]
    fn tag_location_blocks_address_editing_without_disabling_other_locations() {
        let mut app = Explorer::create(None);
        for location in [
            "",
            fast_explorer::navigation::BIN,
            fast_explorer::navigation::NETWORK,
            r"C:\",
        ] {
            app.tabs[0].history.visit(location.into());
            assert!(can_edit_address(&app.tabs[0]));
        }
        app.tabs[0].history.visit("tag:品質".into());
        assert!(!can_edit_address(&app.tabs[0]));
        let ctx = egui::Context::default();
        let (scope, _) = address_frame(&ctx, &app, &mut Trail::default(), 720., None);
        assert!(ctx.read_response(scope.with("address")).is_none());
        assert!(
            ctx.read_response(scope.with(tr("パスを編集（Ctrl+L）")))
                .is_none()
        );
    }

    #[test]
    fn type_ahead_waits_for_ime_commit_and_ignores_confirmation_keys() {
        use egui::{Event, ImeEvent, Key, Modifiers};
        let mut screen = Screen::default();
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let ctx = egui::Context::default();
        let mut send = |events| {
            let mut input = egui::RawInput {
                events,
                ..Default::default()
            };
            screen.shortcuts(&mut input, &ctx);
            std::mem::take(&mut screen.shortcuts)
        };
        assert!(
            send(vec![Event::Ime(ImeEvent::Preedit {
                text: "しりょう".to_owned(),
                active_range_chars: None,
            })])
            .is_empty()
        );
        assert!(send(vec![key(Key::Backspace)]).is_empty());
        let commit = send(vec![
            key(Key::Enter),
            Event::Ime(ImeEvent::Commit("資料".into())),
        ]);
        assert!(
            matches!(commit.as_slice(), [Message::TypeAhead(Input::Text(s), _)] if s == "資料")
        );
        assert!(matches!(
            send(vec![key(Key::Backspace)]).as_slice(),
            [Message::TypeAhead(Input::Backspace, _)]
        ));
        assert!(matches!(
            send(vec![Event::WindowFocused(false)]).as_slice(),
            [Message::TypeAhead(Input::Reset, _)]
        ));
        assert!(
            send(vec![
                Event::ModifiersChanged(Modifiers::CTRL),
                Event::Text("c".into())
            ])
            .is_empty()
        );
    }

    #[test]
    fn explicit_and_fitted_widths_override_only_the_intended_detail_column() {
        let mut app = Explorer::create(None);
        let tab = &mut app.tabs[0];
        tab.folder_key = 42;
        app.columns
            .apply_shared(&serde_json::json!({"DetailsColumns": [
                {"Id":"Name","Width":290}, {"Id":"CloudStatus","Width":56},
                {"Id":"Size","Width":"88.5"}, {"Id":"Extension","Width":0}
            ]}));
        // 見出しのダブルクリックで得られる幅を、そのフォルダーだけに反映する。
        let mut fitted = 0.;
        let ctx = egui::Context::default();
        let mut frame = ctx.run_ui(Default::default(), |ui| {
            fitted = fit_width(
                ui,
                tab,
                Column::Name,
                0..0,
                &crate::dates::Clock::new(Default::default()),
                &app.tags,
                None,
            );
        });
        frame.textures_delta.clear();
        assert!((columns::MIN_WIDTH..290.).contains(&fitted));
        app.columns
            .edit(Change::Width(42, Column::Name, fitted), None);
        let layout = app.columns.layout.for_cloud(true);
        for pane in [972., 310.] {
            for (key, name) in [(42, fitted), (43, 290.)] {
                let cols = Columns::new(
                    rect(0., 0., pane, 400.),
                    13.,
                    layout,
                    app.columns.widths(key),
                    false,
                );
                assert_eq!(cols.width[Column::Name as usize], name);
                assert_eq!(cols.width[Column::Cloud as usize], 56.);
                assert_eq!(cols.width[Column::Size as usize], 88.5);
                assert_eq!(cols.width[Column::Kind as usize], 90.);
            }
        }
        app.columns.edit(Change::ResetWidths(42), None);
        assert_eq!(app.columns.widths(42)[Column::Name as usize], 290.);
    }

    #[test]
    fn quick_header_drag_changes_only_the_requested_column() {
        for target in [310.0, 100.5, 12.0] {
            check_name_drag(target);
        }
    }

    fn check_name_drag(target: f32) {
        let ctx = egui::Context::default();
        let mut app = Explorer::create(None);
        let tab = &mut app.tabs[0];
        tab.folder_key = 42;
        let area = rect(200.0, 126.0, 960.0, HEADER);
        let mut columns = Columns::new(area, 13.0, Layout::default(), Widths::default(), false);
        let name = columns.cell(area, Column::Name);
        let width = columns.width[Column::Name as usize];
        let start = name.right_center() + vec2(4.0, 0.0);
        let mut state = None;
        let mut actions = Vec::new();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let input = egui::RawInput {
            events: vec![
                button(start, true),
                button(start + vec2(target - width, 0.0), false),
            ],
            ..Default::default()
        };
        let mut frame = ctx.run_ui(input, |ui| {
            columns.drag(ui, tab, area, &mut state, &mut actions);
        });
        frame.textures_delta.clear();
        assert!(state.is_none());
        let expected = target.max(24.0);
        assert!(
            matches!(actions.as_slice(),[Message::Columns(Change::Width(42,Column::Name,w))] if *w == expected)
        );
        assert_eq!(columns.cell(area, Column::Name).width(), expected - 8.0);
        assert_eq!(
            columns.cell(area, Column::Size).left(),
            name.left() + expected
        );
        assert_eq!(columns.cell(area, Column::Size).width(), 92.0);
        assert_eq!(columns.cell(area, Column::Created).width(), 0.0);
    }

    #[test]
    fn virtual_places_are_translated_without_renaming_real_folders() {
        let previous = crate::language::Language::parse("en-US").activate();
        assert_eq!(location_label(Path::new("")), "Home");
        assert_eq!(
            location_label(Path::new(fast_explorer::navigation::NETWORK)),
            "Network"
        );
        assert_eq!(
            location_label(Path::new(r"C:\ネットワーク")),
            "ネットワーク"
        );
        previous.activate();
    }

    // 画面に描く文字の頂点だけを物理ピクセルに変換し、枠・選択背景・カーソルを除いて比較する。
    fn text_pixels(
        ctx: &egui::Context,
        mut frame: egui::FullOutput,
        keep: impl Fn(&str) -> bool,
    ) -> Vec<egui::Pos2> {
        frame.textures_delta.clear();
        frame
            .shapes
            .retain(|s| matches!(&s.shape, egui::Shape::Text(t) if keep(t.galley.text())));
        let dpi = frame.pixels_per_point;
        let mut points = Vec::new();
        for item in ctx.tessellate(frame.shapes, dpi) {
            if let egui::epaint::Primitive::Mesh(mesh) = item.primitive {
                points.extend(
                    mesh.vertices
                        .iter()
                        .filter(|v| v.uv != egui::epaint::WHITE_UV)
                        .map(|v| (v.pos * dpi).round()),
                );
            }
        }
        points
    }

    #[test]
    fn address_edit_preserves_the_drive_origin_in_physical_pixels() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        let path = r"C:\検証用の階層\資料 12";
        app.tabs[0].history.visit(path.into());
        let mut trail = Trail::default();
        for dpi in [1., 1.25, 1.5, 1.75, 2.] {
            let mut origin = |editing: bool| {
                app.edit = editing.then(|| Edit {
                    id: 1,
                    kind: EditKind::Address,
                    text: path.into(),
                });
                let mut input = egui::RawInput::default();
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(dpi);
                let frame = ctx.run_ui(input, |ui| {
                    address_bar(
                        ui,
                        &app,
                        Palette::new(false),
                        rect(200., 89., 960., 42.),
                        editing,
                        &mut trail,
                        &mut Vec::new(),
                    );
                });
                text_pixels(&ctx, frame, |text| text.starts_with(r"C:\"))
                    .into_iter()
                    .next()
                    .expect("ドライブ文字が描画される")
            };
            assert_eq!(origin(false), origin(true), "DPI={dpi}");
        }
    }

    #[test]
    fn filter_keeps_text_pixels_on_focus_and_first_input() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        app.tabs[0].history.visit(r"C:\検証".into());
        let value = "資料7";
        for dpi in [1., 1.25, 1.5, 1.75, 2.] {
            for width in [960., 360.] {
                // 同じ文字を通常表示・再編集・空欄への入力直後で比較する。
                let mut pixels = |editing: bool, typing: bool| {
                    let initial = if typing { "" } else { value };
                    app.tabs[0].filter = initial.into();
                    app.edit = editing.then(|| Edit {
                        id: 1,
                        kind: EditKind::Filter,
                        text: initial.into(),
                    });
                    let mut input = egui::RawInput::default();
                    input
                        .viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(dpi);
                    if typing {
                        input.events.push(egui::Event::Text(value.into()));
                    }
                    let mut out = Vec::new();
                    let frame = ctx.run_ui(input, |ui| {
                        command_bar(
                            ui,
                            &app,
                            Palette::new(false),
                            rect(52., 91., width, COMMANDS),
                            editing,
                            width < 400.,
                            &mut out,
                        );
                    });
                    let points = text_pixels(&ctx, frame, |text| text == value);
                    if typing {
                        assert!(
                            out.iter()
                                .any(|m| matches!(m, Message::FilterText(1, s) if s == value))
                        );
                    }
                    points
                };
                let before = pixels(false, false);
                assert!(!before.is_empty());
                assert_eq!(
                    before,
                    pixels(true, false),
                    "focus: DPI={dpi}, width={width}"
                );
                assert_eq!(
                    before,
                    pixels(true, true),
                    "typing: DPI={dpi}, width={width}"
                );
            }
        }
    }

    #[test]
    fn rename_preserves_filename_pixels() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut out = Vec::new();
        for dpi in [1.0, 1.25, 1.5, 2.0] {
            for (size, height) in [(13.0, 24.0), (14.3, 26.0), (8.0, 15.0), (24.0, 44.0)] {
                let cell = rect(232.0, 179.0, if size > 20.0 { 90.0 } else { 360.0 }, height);
                let name = "2026_動作確認😀.txt";
                let edit = Edit {
                    id: 1,
                    kind: EditKind::Rename(name.into()),
                    text: name.into(),
                };
                // 枠や選択背景を除き、実際に描画される文字の頂点だけを比べる。
                let mut positions = |editing, focus| {
                    let mut input = egui::RawInput::default();
                    input
                        .viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(dpi);
                    let frame = ctx.run_ui(input, |ui| {
                        if editing {
                            editor(
                                ui,
                                cell,
                                &edit,
                                focus,
                                rename_length(name, false),
                                size,
                                &mut out,
                            );
                        } else {
                            label(ui, cell, name, Color::BLACK, size);
                        }
                    });
                    text_pixels(&ctx, frame, |_| true)
                };
                let before = positions(false, false);
                let after = positions(true, true);
                assert!(!before.is_empty());
                // キャレットを右端に置いても、操作前に次のフレームで横スクロールしない。
                assert_eq!(after, positions(true, false));
                assert_eq!(before.len(), after.len());
                for (a, b) in before.iter().zip(after) {
                    assert_eq!(*a, b, "DPI={dpi}, size={size}");
                }
            }
        }
    }

    #[test]
    fn ctrl_wheel_only_zooms_inside_file_list() {
        let mut app = Explorer::create(None);
        app.probe.path = None;
        let mut screen = Screen::default();
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut wheel = |x: f32, ctrl: bool, y: f32| {
            let modifiers = egui::Modifiers {
                ctrl,
                ..Default::default()
            };
            let input = egui::RawInput {
                screen_rect: Some(rect(0.0, 0.0, 1160.0, 760.0)),
                events: vec![
                    egui::Event::PointerMoved(pos2(x, 230.0)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: vec2(0.0, y),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers,
                    },
                ],
                ..Default::default()
            };
            let mut zoom = None;
            let mut frame = ctx.run_ui(input, |ui| {
                for message in screen.draw(ui, &mut app) {
                    if let Message::Keyboard(keyboard::Key::Zoom(direction)) = message {
                        zoom = Some(direction);
                    }
                }
            });
            // 実画面を開かないテストなので、GPUへ送る画像の更新はここで破棄する。
            frame.textures_delta.clear();
            zoom
        };
        assert_eq!(wheel(80.0, true, 1.0), None);
        assert_eq!(wheel(350.0, false, 1.0), None);
        assert_eq!(wheel(350.0, true, 1.0), Some(1));
        assert_eq!(wheel(350.0, true, -1.0), Some(-1));
    }

    #[test]
    fn status_uses_original_bytes() {
        assert_eq!(status_size(0), "0.00 B");
        assert_eq!(status_size(100), "100 B");
        assert_eq!(status_size(1234 * 5), "6.03 KB");
        assert_eq!(status_size(12 * 1024 * 1024), "12.0 MB");
    }
    #[test]
    fn selects_stem_in_characters() {
        assert_eq!(rename_length("日本😀.txt", false), 3);
        assert_eq!(rename_length("a.b.txt", false), 3);
        assert_eq!(rename_length(".env", false), 4);
        assert_eq!(rename_length("a.b", true), 3);
    }
    #[test]
    fn minimal_scroll_to_selection() {
        assert_eq!(reveal_offset(0.0, 240.0, 9, 24.0), 0.0);
        assert_eq!(reveal_offset(0.0, 240.0, 10, 24.0), 24.0);
        assert_eq!(reveal_offset(480.0, 240.0, 1, 24.0), 24.0);
        assert_eq!(reveal_offset(0.0, 240.0, 99_999, 24.0), 2_399_760.0);
    }
}
