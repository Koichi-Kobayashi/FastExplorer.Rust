//! eguiの座標はDPI補正済み。見出しと各行は同じ列幅を使う。
use crate::language::tr;
pub mod favorites;
mod file_drag;
pub mod grid;
pub mod groups;
mod home;
mod marquee;
pub mod preferences;
pub mod recycle;
pub mod sort_file;
mod tabs;
pub mod tags;
pub mod title;
mod toolbar;

use crate::{
    app::{Action, Edit, EditKind, Explorer, IconCache, Message, RowClick, Tab},
    columns::{self, Change, Layout, Widths},
    context_menu, keyboard,
    type_ahead::Input,
};
use eframe::egui::{
    self, Align2, Color32 as Color, FontFamily, FontId, Id, Rect, Response, ScrollArea, Sense,
    TextEdit, Ui, UiBuilder, pos2, vec2,
};
use fast_explorer::{
    entries::{Column, Entry, display_size},
    navigation::{Direction, breadcrumbs},
    shell::NewItem,
};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

const PANE: f32 = 200.0;
const TABS: f32 = 40.0;
const ADDRESS: f32 = 42.0;
const COMMANDS: f32 = 44.0;
const HEADER: f32 = 29.0;
const STATUS: f32 = 27.0;
const ICON_FONT: &str = "Fluent";

pub fn install_fonts(ctx: &egui::Context) {
    install_language_fonts(ctx, crate::language::Language::default());
}

fn install_language_fonts(ctx: &egui::Context, language: crate::language::Language) {
    // Windowsにあるフォントを利用し、配布物には含めない。
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
        .join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    // TTCには複数の書体が入っている。各ファイルのUI用の書体を番号で選ぶ。
    // 先頭に追加するため、欧文はSegoe UI、日本語はYu Gothic UIの順に探す。
    for (name, files) in [
        ("Emoji", &[("seguiemj.ttf", 0)][..]),
        (
            "Japanese",
            &[("YuGothM.ttc", 1), ("meiryo.ttc", 2), ("msgothic.ttc", 1)][..],
        ),
        ("Language", language.font().as_slice()),
        (
            "Hindi",
            if language.code() == "hi-IN" {
                &[("Nirmala.ttf", 0)][..]
            } else {
                &[]
            },
        ),
        ("UI", &[("segoeui.ttf", 0)][..]),
        (ICON_FONT, &[("SegoeIcons.ttf", 0), ("segmdl2.ttf", 0)][..]),
    ] {
        let Some((bytes, index)) = files
            .iter()
            .find_map(|&(f, index)| Some((std::fs::read(dir.join(f)).ok()?, index)))
        else {
            continue;
        };
        let mut data = egui::FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert(name.into(), data.into());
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
        v.extreme_bg_color = if v.dark_mode {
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
    fn new(dark: bool) -> Self {
        Self::themed(dark, Default::default())
    }

    fn themed(dark: bool, colors: crate::preferences::colors::Scheme) -> Self {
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
    let language = app.preferences.language;
    if language.activate().font() != language.font() {
        install_language_fonts(ui.ctx(), language);
    }
    let dark = ui.visuals().dark_mode;
    let p = Palette::themed(dark, app.preferences.scheme);
    let selected = if dark { Color::from_gray(73) } else { p.window };
    crate::context_menu::theme::update(
        ui.pixels_per_point(),
        [p.bar, selected, p.stroke, p.text, p.muted, p.accent],
    );
    if ui.ctx().global_style().visuals.window_fill != p.list
        || ui.ctx().global_style().visuals.panel_fill != p.bar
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

fn glyph(ui: &Ui, r: Rect, icon: char, color: Color, size: f32) {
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
    b.on_hover_text(name).clicked() && enabled
}

fn child(ui: &mut Ui, r: Rect, id: &str) -> Ui {
    let mut sub = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    sub.set_clip_rect(ui.clip_rect().intersect(r));
    sub.spacing_mut().item_spacing = egui::Vec2::ZERO;
    sub
}

#[derive(Default)]
pub struct Screen {
    pub swipe_area: Option<Rect>,
    pub split: bool,
    pub inactive: bool,
    pub external: Option<crate::file_drop::ole::Hover>,
    file_drag: file_drag::FileDrag,
    tabs: tabs::Strip,
    trail: Trail,
    column_drag: Option<ColumnDrag>,
    marquee: marquee::Marquee,
    focused_edit: Option<u64>,
    focused_command: Option<u64>,
    published: Option<(u64, u64)>,
    first_layout_logged: bool,
    composing: bool,
    preedit: String,
    shortcuts: Vec<Message>,
    page: isize,
    stride: isize,
    pub visible_rows: std::ops::Range<usize>,
}

impl Screen {
    // eguiは画面を描く前にEscでフォーカスを外す。IMEの変換中だけは先に
    // EnterとEscを取り除き、変換候補や確定文字はそのまま入力欄に渡す。
    pub fn edit_input(&self, input: &mut egui::RawInput) {
        use egui::{Event, Key};
        if self.composing || input.events.iter().any(|e| matches!(e, Event::Ime(_))) {
            input.events.retain(|event| {
                !matches!(
                    event,
                    Event::Key {
                        key: Key::Enter | Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            });
        }
    }

    pub fn shortcuts(&mut self, input: &mut egui::RawInput, mut modifiers: egui::Modifiers) {
        use egui::{Event, ImeEvent, Key};
        let when = Instant::now();
        let ime =
            !self.preedit.is_empty() || input.events.iter().any(|e| matches!(e, Event::Ime(_)));
        // 変換中のEnterやBackspaceは一覧に渡さない。確定文字だけを通常入力と同じ順で渡す。
        input.events.retain(|event| {
            if self.tabs.handle(event, &mut self.shortcuts) {
                return false;
            }
            if let Event::ModifiersChanged(m) | Event::Key { modifiers: m, .. } = event {
                modifiers = *m;
            }
            let text = match event {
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
                    self.shortcuts
                        .push(Message::TypeAhead(Input::Backspace, when));
                    return false;
                }
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => {
                    self.shortcuts.push(Message::TypeAhead(Input::Reset, when));
                    return true;
                }
                _ => {
                    if let Some(key) = keyboard::command(event, self.page.max(1), self.stride) {
                        if matches!(
                            key,
                            keyboard::Key::MouseBack
                                | keyboard::Key::Up
                                | keyboard::Key::Forward
                                | keyboard::Key::Back
                                | keyboard::Key::Refresh
                        ) {
                            self.tabs.focused = false;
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
        let mut out = self.draw_main(ui, app);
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
        if let Some(edit) = app.edit.as_ref()
            && matches!(edit.kind, EditKind::Recycle(_))
        {
            let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
            let tab = &app.tabs[app.active];
            let name = tab
                .single_path()
                .and_then(|path| path.file_name().map(|s| s.to_string_lossy().into_owned()))
                .unwrap_or_else(|| {
                    crate::language::selected_count(tab.selection.count(tab.order.visible.len()))
                });
            out.clear();
            let dialog = egui::Modal::new(Id::unique("recycle-question")).show(ui.ctx(), |ui| {
                ui.set_width(424.);
                ui.spacing_mut().item_spacing = vec2(8., 12.);
                egui::Frame::NONE
                    .fill(p.bar)
                    .inner_margin(14.)
                    .corner_radius(7)
                    .show(ui, |ui| {
                        ui.set_width(396.);
                        ui.horizontal(|ui| {
                            let (_, icon) = ui.allocate_space(vec2(25., 25.));
                            glyph(ui, icon, '\u{e74d}', p.accent, 20.);
                            ui.heading(tr("ごみ箱に移動"));
                        });
                    });
                ui.add(
                    egui::Label::new(crate::language::fill(
                        "「{0}」をごみ箱に移動しますか？",
                        name,
                    ))
                    .wrap(),
                );
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_sized([116., 34.], egui::Button::new(tr("キャンセル")))
                        .clicked()
                    {
                        out.push(Message::Cancel);
                    }
                    if ui
                        .add_sized([132., 34.], egui::Button::new(tr("ごみ箱に移動")))
                        .clicked()
                    {
                        out.push(Message::Submit);
                    }
                });
            });
            if dialog.should_close() {
                return vec![Message::Cancel];
            }
            return out;
        }
        if let Some(review) = &mut app.review {
            out.clear();
            review.show(ui, &mut out);
            return out;
        }
        if let Some(bin) = &mut app.tabs[app.active].bin
            && bin.blocked()
        {
            out.clear();
            bin.confirm(ui, &mut out);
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
            archive_progress(ui, job);
            return Vec::new();
        }
        if let Some(mut dialog) = app.sort_dialog.take() {
            out.clear();
            if !dialog.show(ui, &mut out) {
                app.sort_dialog = Some(dialog);
            } else {
                ui.ctx().request_repaint();
            }
            return out;
        }
        if let Some(mut dialog) = app.tag_dialog.take() {
            out.clear();
            if !dialog.show(ui, &app.tags, &mut out) {
                app.tag_dialog = Some(dialog);
            } else {
                ui.ctx().request_repaint();
            }
            return out;
        }
        if let Some(mut editor) = app.group_editor.take() {
            out.clear();
            if !editor.show(ui, &mut out) {
                app.group_editor = Some(editor);
            } else {
                ui.ctx().request_repaint();
            }
        }
        if let Some(mut dialog) = app.options.take() {
            out.clear();
            if !dialog.show(ui, &app.tags, &mut out) {
                app.options = Some(dialog);
            } else {
                ui.ctx().request_repaint();
            }
        }
        // ダイアログ内のクリックやキーは、背面にある一覧に渡さない。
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

    fn draw_main(&mut self, ui: &mut Ui, app: &mut Explorer) -> Vec<Message> {
        let mut out = Vec::new();
        let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0, p.window);
        app.background.paint(ui, area);
        let side = rect(
            area.left(),
            area.top(),
            if self.split {
                0.0
            } else if app.pane {
                PANE
            } else {
                52.0
            },
            area.height(),
        );
        if !self.split {
            navigation(ui, app, p, side, &mut out);
        }
        self.tabs.split = self.split;
        let mut main = area.with_min_x(side.right());
        let tabs = strip(main, area.top(), if app.vertical { 0. } else { TABS });
        let address = strip(main, tabs.bottom(), ADDRESS);
        let commands = strip(main, address.bottom(), COMMANDS);
        // 縦タブは一覧と並べる。アドレスバーとツールバーは幅いっぱいに使える。
        let vertical = app.vertical.then(|| {
            let r = self
                .tabs
                .resize(ui, app, main.with_min_y(commands.bottom()), p);
            ui.painter().rect_filled(r, 0, p.bar);
            app.background.paint(ui, r);
            ui.painter().hline(r.x_range(), r.top(), (1.0, p.stroke));
            main.min.x = r.right() + 5.0;
            r
        });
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
        ui.painter()
            .vline(side.right(), side.y_range(), (1.0, p.stroke));

        // 編集中のキーはTextEditに任せ、変換中のEnterやEscでファイル操作を実行しない。
        let editing = app.edit.is_some() || app.modal_open();
        let grid = grid::Grid::new(&app.tabs[app.active], list);
        self.stride = grid.map_or(0, |g| g.stride as isize);
        let row = grid.map_or_else(|| app.tabs[app.active].row_height(), |g| g.height);
        self.page = ((list.height() / row).floor() as isize - 1).max(1) * self.stride.max(1);
        out.append(&mut self.shortcuts);
        if !app.completion.choices.is_empty() && !self.composing && !app.modal_open() {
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
                if input.consume_key(plain, egui::Key::Tab) {
                    out.push(Message::Complete(
                        app.completion.selected.unwrap_or(0),
                        false,
                    ));
                }
            });
        }
        let mut finish = None;
        ui.ctx().input(|i| {
            let mut ime = self.composing;
            for event in &i.events {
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
            if editing && !ime && !self.marquee.active() {
                if i.key_pressed(egui::Key::Escape) {
                    finish = Some(Message::Cancel);
                } else if i.key_pressed(egui::Key::Enter) {
                    finish = Some(
                        app.completion
                            .selected
                            .map_or(Message::Submit, |index| Message::Complete(index, true)),
                    );
                }
            }
        });
        if !editing {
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
        if app.tabs[app.active].history.special().is_some() {
            self.visible_rows = 0..0;
            self.column_drag = None;
            self.marquee = Default::default();
            self.file_drag = Default::default();
            let tab = &mut app.tabs[app.active];
            let mut pane = child(ui, header.union(list).shrink(10.), "special");
            pane.push_id(tab.id, |ui| {
                if let Some(bin) = &mut tab.bin {
                    bin.list(ui, p, &mut out);
                }
                if let Some(network) = &tab.network {
                    home::network(ui, network, &mut out);
                }
            });
            let info = tab.error.as_deref().unwrap_or(if tab.loading {
                tr("読み込み中…")
            } else {
                &app.note
            });
            label(ui, status.shrink(6.), info, p.muted, 13.);
            out.extend(finish);
            return out;
        }
        if app.tabs[app.active].history.is_home() {
            self.visible_rows = 0..0;
            self.column_drag = None;
            self.marquee = Default::default();
            self.file_drag = Default::default();
            home::draw(ui, app, p, header.union(list), status, &mut out);
            out.extend(finish);
            return out;
        }
        let layout = app.current_layout();
        let tab = &mut app.tabs[app.active];
        let mut columns = Columns::new(
            list,
            tab.font_size,
            layout,
            app.columns.widths(tab.folder_key),
            app.preferences.full_row,
        );
        let can_resize = details
            && !editing
            && !tab.loading
            && !app.columns_loading
            && tab.history.current().is_some();
        if can_resize {
            columns.drag(ui, tab, header, &mut self.column_drag, &mut out);
        } else {
            self.column_drag = None;
        }
        // タブ移動やキー操作と同時に古い一覧の選択を確定しない。
        let preview = if details
            && !app.busy
            && !tab.loading
            && !tab.filtering()
            && app
                .edit
                .as_ref()
                .is_none_or(|edit| matches!(edit.kind, EditKind::Filter))
            && out.is_empty()
        {
            self.marquee.update(ui, tab, list, &columns, &mut out)
        } else {
            self.marquee = marquee::Marquee::default();
            None
        };
        if !editing && !app.busy && !tab.loading && !tab.filtering() {
            self.file_drag.scroll(
                ui,
                tab,
                list,
                self.external
                    .as_ref()
                    .filter(|h| !h.released)
                    .map(|h| h.pos),
            );
        }
        let clock = crate::dates::Clock::new(app.preferences.dates);
        let range = ListView {
            clock: &clock,
            tags: &app.tags,
            preferences: app.preferences,
            preview,
            body: if details {
                columns.body(ui, list, tab.order.lines() as f32 * tab.row_height())
            } else {
                list
            },
            colors: p,
            columns: &columns,
            rect: list,
            focus,
            edit: app.edit.as_ref(),
        }
        .draw(ui, tab, &mut app.icons, &mut out);
        if details
            && let Some(column) = columns.header(ui, tab, p, header, self.column_drag, &mut out)
            && can_resize
        {
            // show_rowsは画面外の予備の行も返す。実際に見える範囲に限って幅を測る。
            let row = tab.row_height();
            let first = (tab.offset / row).floor() as usize;
            let end = ((tab.offset + list.height()) / row).ceil() as usize;
            let visible =
                range.start.max(tab.order.before(first))..range.end.min(tab.order.before(end));
            let width = fit_width(ui, tab, column, visible, &clock, &app.tags);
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
        if app.modal_open() {
            self.file_drag = Default::default();
            self.marquee = Default::default();
            self.column_drag = None;
            return out;
        }
        self.file_drag.update(
            ui,
            app,
            file_drag::Areas {
                tabs: &self.tabs.areas,
                list,
                columns: &columns,
                external: self.external.as_ref(),
                colors: p,
            },
            &mut out,
        );
        out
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
) {
    let id = ui.scope_id().with("active-editor");
    let rename = matches!(edit.kind, EditKind::Rename(_));
    if focus {
        ui.ctx().memory_mut(|m| m.request_focus(id));
        let mut state = egui::text_edit::TextEditState::default();
        use egui::text::{CCursor, CCursorRange};
        // 長いファイル名でも、編集開始時に末尾まで横スクロールさせない。
        let (anchor, cursor) = if rename {
            (select, 0)
        } else if matches!(edit.kind, EditKind::Command)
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
    let address = matches!(edit.kind, EditKind::Address);
    let response = if rename || address {
        // 通常の label と同じ行の左中央を基準にする。枠の余白で文字を押し込まない。
        let color = ui.visuals().text_color();
        let mut layout = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| {
            ui.painter()
                .layout_no_wrap(text.as_str().to_owned(), font.clone(), color)
        };
        let galley = layout(ui, &value, r.width());
        let mut inner = if address { address_text(r) } else { r };
        // 125%や150%でも通常描画と同じ物理ピクセルに揃えてから入力欄を配置する。
        use egui::emath::GuiRounding as _;
        inner.min = Align2::LEFT_CENTER
            .anchor_size(inner.left_center(), galley.size())
            .min
            .round_to_pixels(ui.pixels_per_point());
        let mut border = r;
        if address {
            ui.painter()
                .rect_filled(border, 4, ui.visuals().extreme_bg_color);
        } else {
            border.min.x -= 4.0;
        }
        ui.painter().rect_stroke(
            border,
            4,
            (1.0, ui.visuals().hyperlink_color),
            egui::StrokeKind::Inside,
        );
        let mut field = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        field.set_clip_rect(ui.clip_rect().intersect(border));
        field.add(
            TextEdit::singleline(&mut value)
                .id(id)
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
    if response.changed() {
        if matches!(edit.kind, EditKind::Filter) {
            out.push(Message::FilterText(edit.id, value));
        } else {
            out.push(Message::EditText(value));
        }
    }
}

fn suggestions(ui: &mut Ui, app: &Explorer, p: Palette, field: Rect, out: &mut Vec<Message>) {
    if !app.completion.choices.is_empty() {
        let width = field.width().clamp(235.0, 520.0);
        let height = (ui.max_rect().bottom() - field.bottom() - 24.0).clamp(90.0, 305.0);
        egui::Area::new(ui.scope_id().with("suggestions"))
            .order(egui::Order::Foreground)
            .fixed_pos(field.left_bottom() + vec2(0.0, 4.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).fill(p.list).show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_height((app.completion.choices.len() as f32 * 29.0).min(height));
                    ScrollArea::vertical().max_height(height).show(ui, |ui| {
                        for (index, choice) in app.completion.choices.iter().enumerate() {
                            let selected = app.completion.selected == Some(index);
                            let text = if choice.text.starts_with('/') {
                                format!("{}    {}", choice.text, choice.description)
                            } else {
                                choice.description.clone()
                            };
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
    }
}

// 同じ場所を描き直すフレームではパスの分解も文字幅の計測も行わない。
// 親子・兄弟間の移動では同じ階層の計測幅を引き継ぐ。
#[derive(Default)]
struct Trail {
    dpi: f32,
    parts: Vec<(fast_explorer::navigation::Breadcrumb, f32)>,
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
    }

    fn visible(&self, width: f32) -> usize {
        let mut start = self.parts.len();
        let mut used = 0.;
        for (i, (_, w)) in self.parts.iter().enumerate().rev() {
            let reserve = if i == 0 { 0. } else { 22. };
            let next = used + w + if used == 0. { 0. } else { 16. };
            if used > 0. && next + reserve > width {
                break;
            }
            start = i;
            used = next;
        }
        start
    }
}

// パンくずとパス入力で文字の左端と縦の中心を共有する。入力枠は外側に描く。
fn address_text(area: Rect) -> Rect {
    area.shrink2(vec2(7., 0.))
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
            || (matches!(edit.kind, EditKind::Command) && app.preferences.hide_command))
    {
        editor(ui, field, edit, focus, edit.text.chars().count(), 14.0, out);
        suggestions(ui, app, p, field, out);
        if tool(
            ui,
            p,
            rect(r.right() - 39.0, y, 32.0, 32.0),
            '\u{e72a}',
            tr("移動"),
            true,
        ) {
            out.push(Message::Submit);
        }
        return;
    }
    if tool(
        ui,
        p,
        rect(r.right() - 39.0, y, 32.0, 32.0),
        '\u{e70f}',
        tr("パスを編集（Ctrl+L）"),
        true,
    ) {
        out.push(Message::EditAddress);
    }
    let Some(path) = tab
        .pending_path
        .as_deref()
        .or_else(|| tab.history.current())
    else {
        if hit(ui, field, ui.scope_id().with("address"), tr("パスを入力")).clicked() {
            out.push(Message::EditAddress);
        }
        label(
            ui,
            address_text(field),
            &tab.history
                .location()
                .map(location_label)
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
    let start = trail.visible(field.width());
    let mut x = field.left();
    if start > 0 {
        let b = rect(x, y, 22., 32.);
        let outer = &trail.parts[start - 1].0;
        if hit(ui, b, ui.scope_id().with("ancestor"), tr("上位フォルダー"))
            .on_hover_text(outer.path.to_string_lossy())
            .clicked()
        {
            out.push(Message::AddressAncestor(tab.id, outer.path.clone()));
        }
        label(ui, address_text(b), "…", p.muted, 14.);
        x += 22.;
    }
    for (i, (crumb, width)) in trail.parts[start..].iter().enumerate() {
        if i > 0 {
            glyph(ui, rect(x, y, 16., 32.), '\u{e76c}', p.muted, 10.);
            x += 16.;
        }
        let w = width.min((field.right() - x).max(0.));
        let b = rect(x, y, w, 32.);
        let resp = hit(
            ui,
            b,
            ui.scope_id().with(("crumb", start + i)),
            &crumb.label,
        );
        if resp.hovered() {
            ui.painter().rect_filled(b, 4, p.hover);
        }
        if resp.clicked() {
            out.push(Message::AddressAncestor(tab.id, crumb.path.clone()));
        }
        let text = address_text(b);
        if w < *width {
            resp.on_hover_text(crumb.path.to_string_lossy());
            let mut job = egui::text::LayoutJob::simple(
                crumb.label.clone(),
                FontId::proportional(14.),
                p.text,
                text.width().max(1.),
            );
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            let galley = ui.painter().layout_job(job);
            ui.painter_at(text).galley(
                text.left_center() - vec2(0., galley.size().y / 2.),
                galley,
                p.text,
            );
        } else {
            label(ui, text, &crumb.label, p.text, 14.);
        }
        x += w;
    }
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
    if grip.double_clicked() {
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
    label(
        ui,
        header
            .with_min_x(edge + 12.0)
            .with_max_x(header.right() - 32.0),
        tr("プレビュー"),
        p.text,
        14.0,
    );
    if tool(
        ui,
        p,
        rect(header.right() - 35.0, header.top() + 4.0, 32.0, 32.0),
        '\u{e711}',
        "プレビューを閉じる",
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
        Content::Image(texture) => {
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
            ScrollArea::vertical()
                .id_salt(("text", app.preview.generation))
                .show(&mut sub, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(text).color(p.text).size(14.0))
                            .wrap()
                            .selectable(false),
                    );
                });
        }
        other => {
            let message = match other {
                Content::Note(s) => s.as_str(),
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
        editor(ui, field, edit, focus, edit.text.chars().count(), 14.0, out);
    } else {
        ui.painter().rect_filled(field, 5, p.list);
        ui.painter()
            .rect_stroke(field, 5, (1.0, p.stroke), egui::StrokeKind::Inside);
        let mut text = field.shrink2(vec2(8.0, 0.0));
        if t.filter.is_empty() {
            glyph(
                ui,
                rect(text.right() - 18., text.top(), 18., text.height()),
                '\u{e721}',
                p.muted,
                13.,
            );
        }
        if !t.filter.is_empty() {
            text.max.x -= 25.0;
            if tool(
                ui,
                p,
                rect(field.right() - 29.0, y + 2.0, 27.0, 28.0),
                '\u{e711}',
                tr("絞り込みを解除"),
                app.edit.is_none(),
            ) {
                out.push(Message::ClearFilter);
            }
        }
        let value = if t.filter.is_empty() {
            if text.width() < 150. {
                tr("検索")
            } else {
                tr("この一覧を絞り込む")
            }
        } else {
            &t.filter
        };
        label(ui, text, value, p.muted, 13.0);
        if hit(ui, text, ui.scope_id().with("filter"), value)
            .on_hover_text(tr("絞り込み（Ctrl+F）"))
            .clicked()
        {
            out.push(Message::Filter);
        }
    }
}

pub fn shared_nav(ui: &mut Ui, app: &Explorer) -> (Rect, Vec<Message>) {
    let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
    let area = ui.max_rect();
    let side = rect(
        area.left(),
        area.top(),
        if app.pane { PANE } else { 52.0 },
        area.height(),
    );
    ui.painter().rect_filled(side, 0, p.window);
    app.background.paint(ui, side);
    let mut out = Vec::new();
    navigation(ui, app, p, side, &mut out);
    (side, out)
}

// タブとアドレスバーで同じ見出しを使う。実在する「ホーム」や「ごみ箱」は翻訳しない。
fn location_label(path: &Path) -> std::borrow::Cow<'_, str> {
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

// 余白だけにクリック領域を置く。アイコンやスクロールバーでは開閉しない。
fn blank_navigation(ui: &mut Ui, app: &Explorer, out: &mut Vec<Message>) {
    if !app.preferences.toggle_blank {
        return;
    }
    let area = ui.clip_rect().with_min_y(ui.next_widget_position().y);
    if area.is_positive()
        && hit(
            ui,
            area,
            ui.scope_id().with("nav-blank"),
            "ナビゲーションの開閉",
        )
        .clicked()
    {
        out.push(Message::Pane(!app.pane));
    }
}

fn navigation(ui: &mut Ui, app: &Explorer, p: Palette, r: Rect, out: &mut Vec<Message>) {
    let icon = |y| rect(r.left() + 6.0, y, 40.0, 36.0);
    if tool(
        ui,
        p,
        icon(r.top() + 2.0),
        '\u{e700}',
        tr("ナビゲーションペイン"),
        true,
    ) {
        out.push(Message::Pane(!app.pane));
    }
    let top = r.top() + 42.0;
    let bottom = r.bottom() - 46.0;
    for y in [top, bottom] {
        ui.painter()
            .hline(r.left() + 8.0..=r.right() - 8.0, y, (1.0, p.stroke));
    }
    let settings = r.with_min_y(bottom + 4.0).shrink2(vec2(6.0, 2.0));
    let response = hit(ui, settings, ui.scope_id().with("nav-settings"), tr("設定"));
    if response.hovered() {
        ui.painter().rect_filled(settings, 5, p.hover);
    }
    glyph(ui, icon(bottom + 5.0), '\u{e713}', p.text, 18.0);
    if app.pane {
        label(
            ui,
            settings.with_min_x(settings.left() + 44.0),
            tr("設定"),
            p.text,
            14.0,
        );
    }
    if response.on_hover_text(tr("設定と操作ガイド")).clicked() {
        out.push(Message::Settings);
    }
    let middle = r.with_min_y(top + 2.0).with_max_y(bottom - 2.0);
    if app.pane {
        sidebar(ui, app, p, middle, out);
        return;
    }
    let mut sub = child(ui, middle, "rail");
    ScrollArea::vertical()
        .id_salt("rail-scroll")
        .show(&mut sub, |ui| {
            let mut row = |icon, name: &str, selected: bool| {
                let (_, line) = ui.allocate_space(vec2(ui.available_width(), 40.0));
                let b = hit(ui, line, ui.next_auto_id(), name);
                let bounds = line.shrink2(vec2(5.0, 2.0));
                if selected || b.hovered() {
                    ui.painter().rect_filled(
                        bounds,
                        6,
                        if selected { p.selection } else { p.hover },
                    );
                }
                glyph(ui, bounds, icon, p.text, 18.0);
                b.on_hover_text(name)
            };
            let current = &app.tabs[app.active].history;
            let home = row('\u{e80f}', tr("ホーム"), current.is_home());
            if home.clicked() {
                out.push(Message::Home);
            }
            if home.middle_clicked() {
                out.push(Message::OpenInTab(PathBuf::new()));
            }
            if row('\u{e734}', tr("お気に入り"), false).clicked() && app.library_ready {
                out.push(Message::Favorites(None));
            }
            if row('\u{e8ec}', tr("タグ"), false).clicked() {
                out.push(Message::ShowTags);
            }
            let bin = row(
                '\u{e74d}',
                tr("ごみ箱"),
                current.special() == Some(fast_explorer::navigation::Virtual::RecycleBin),
            );
            if bin.middle_clicked() {
                out.push(Message::OpenInTab(fast_explorer::navigation::BIN.into()));
            }
            if bin.clicked() {
                out.push(Message::ShowBin);
            }
            for f in app.library.favorites.iter().filter(|f| f.pinned) {
                let b = row('\u{e718}', &f.name, current.current() == Some(&f.path));
                if b.clicked() {
                    out.push(Message::Navigate(f.path.clone()));
                }
                if b.middle_clicked() {
                    out.push(Message::OpenInTab(f.path.clone()));
                }
                if b.secondary_clicked() {
                    out.push(Message::Favorites(Some(f.path.clone())));
                }
            }
            for place in app
                .places
                .0
                .iter()
                .filter(|place| place.cloud)
                .chain(&app.places.1)
            {
                let b = row(
                    if place.cloud {
                        '\u{e753}'
                    } else if place.network {
                        '\u{e968}'
                    } else {
                        '\u{eda2}'
                    },
                    &place.label,
                    current.current() == Some(&place.path),
                );
                if b.clicked() {
                    out.push(Message::Navigate(place.path.clone()));
                }
                if b.middle_clicked() {
                    out.push(Message::OpenInTab(place.path.clone()));
                }
            }
            blank_navigation(ui, app, out);
        });
}

fn sidebar(ui: &mut Ui, app: &Explorer, p: Palette, r: Rect, out: &mut Vec<Message>) {
    let mut sub = child(ui, r.shrink2(vec2(6.0, 8.0)), "places");
    ScrollArea::vertical()
        .id_salt("navigation")
        .show(&mut sub, |ui| {
            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 39.0));
            let response = hit(ui, line, ui.scope_id().with("nav-home"), tr("ホーム"));
            if app.tabs[app.active].history.is_home() {
                ui.painter().rect_filled(line, 5, p.selection);
            } else if response.hovered() {
                ui.painter().rect_filled(line, 5, p.hover);
            }
            glyph(
                ui,
                rect(line.left() + 4.0, line.top(), 34.0, 39.0),
                '\u{e80f}',
                p.text,
                18.0,
            );
            label(
                ui,
                line.with_min_x(line.left() + 43.0),
                tr("ホーム"),
                p.text,
                14.0,
            );
            if response.clicked() {
                out.push(Message::Home)
            }
            if response.middle_clicked() {
                out.push(Message::OpenInTab(PathBuf::new()));
            }
            for (i, place) in app.places.0.iter().enumerate() {
                if place.label == "ユーザーフォルダー" {
                    continue;
                }
                let icon = place_glyph(place);
                let (_, line) = ui.allocate_space(vec2(ui.available_width(), 39.0));
                let resp = hit(
                    ui,
                    line,
                    ui.scope_id().with(("place", i)),
                    place_name(place),
                );
                if app.tabs[app.active].history.current() == Some(&place.path) {
                    ui.painter().rect_filled(line, 5, p.selection);
                    ui.painter().rect_filled(
                        rect(line.left(), line.top() + 10.0, 3.0, 19.0),
                        2,
                        p.accent,
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(line, 5, p.hover);
                }
                glyph(
                    ui,
                    rect(line.left() + 4.0, line.top(), 34.0, line.height()),
                    icon,
                    p.text,
                    18.0,
                );
                label(
                    ui,
                    rect(
                        line.left() + 43.0,
                        line.top(),
                        line.width() - 45.0,
                        line.height(),
                    ),
                    place_name(place),
                    p.text,
                    14.0,
                );
                if resp.clicked() {
                    out.push(Message::Navigate(place.path.clone()));
                }
            }
            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 39.0));
            let response = hit(
                ui,
                line,
                ui.scope_id().with("show-favorites"),
                tr("お気に入り"),
            );
            if response.hovered() {
                ui.painter().rect_filled(line, 5, p.hover);
            }
            glyph(
                ui,
                rect(line.left() + 4.0, line.top(), 34.0, 39.0),
                '\u{e734}',
                p.text,
                18.0,
            );
            label(
                ui,
                line.with_min_x(line.left() + 43.0),
                tr("お気に入り"),
                p.text,
                14.0,
            );
            if response.clicked() && app.library_ready {
                out.push(Message::Favorites(None));
            }
            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 39.0));
            let response = hit(ui, line, ui.scope_id().with("tags"), tr("タグ"));
            if response.hovered() {
                ui.painter().rect_filled(line, 5, p.hover);
            }
            glyph(
                ui,
                rect(line.left() + 4.0, line.top(), 34.0, 39.0),
                '\u{e8ec}',
                p.text,
                18.0,
            );
            label(
                ui,
                line.with_min_x(line.left() + 43.0),
                tr("タグ"),
                p.text,
                14.0,
            );
            if response.clicked() {
                out.push(Message::ShowTags);
            }
            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 39.));
            let response = hit(ui, line, ui.scope_id().with("recycle-bin"), tr("ごみ箱"));
            if response.hovered() {
                ui.painter().rect_filled(line, 5, p.hover);
            }
            glyph(
                ui,
                rect(line.left() + 4., line.top(), 34., 39.),
                '\u{e74d}',
                p.text,
                18.,
            );
            label(
                ui,
                line.with_min_x(line.left() + 43.),
                tr("ごみ箱"),
                p.text,
                14.,
            );
            if response.middle_clicked() {
                out.push(Message::OpenInTab(fast_explorer::navigation::BIN.into()));
            }
            if response.clicked() {
                out.push(Message::ShowBin);
            }
            for f in app.library.favorites.iter().filter(|f| f.pinned) {
                let (_, line) = ui.allocate_space(vec2(ui.available_width(), 35.0));
                let response = hit(ui, line, ui.scope_id().with(("pin", &f.path)), &f.name)
                    .on_hover_text(f.path.display().to_string());
                if app.tabs[app.active].history.current() == Some(&f.path) {
                    ui.painter().rect_filled(line, 5, p.selection);
                } else if response.hovered() {
                    ui.painter().rect_filled(line, 5, p.hover);
                }
                glyph(
                    ui,
                    rect(line.left() + 16.0, line.top(), 34.0, 35.0),
                    '\u{e718}',
                    p.muted,
                    15.0,
                );
                label(
                    ui,
                    line.with_min_x(line.left() + 51.0),
                    &f.name,
                    p.text,
                    14.0,
                );
                if response.clicked() {
                    out.push(Message::Navigate(f.path.clone()));
                }
                if response.middle_clicked() {
                    out.push(Message::OpenInTab(f.path.clone()));
                }
                if response.secondary_clicked() {
                    out.push(Message::Favorites(Some(f.path.clone())));
                }
            }
            ui.add_space(10.0);
            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 31.0));
            label(
                ui,
                line.shrink2(vec2(10.0, 0.0)),
                tr("ドライブ"),
                p.muted,
                13.0,
            );
            for place in &app.places.1 {
                tree(ui, app, p, &place.path, 0, out);
            }
            blank_navigation(ui, app, out);
        });
}

fn tree(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    path: &Path,
    depth: usize,
    out: &mut Vec<Message>,
) {
    let node = app.tree.get(path);
    let open = node.is_some_and(|n| n.expanded);
    let (_, mut line) = ui.allocate_space(vec2(ui.available_width(), 30.0));
    if ui.is_rect_visible(line) {
        line.min.x += (depth as f32 * 14.0).min(92.0);
        let arrow = rect(line.left(), line.top(), 22.0, line.height());
        if hit(
            ui,
            arrow,
            ui.scope_id().with(("expand", path)),
            "展開・折りたたみ",
        )
        .clicked()
        {
            out.push(Message::TreeExpand(path.to_owned(), !open));
        }
        glyph(
            ui,
            arrow,
            if open { '\u{e70d}' } else { '\u{e76c}' },
            p.muted,
            10.0,
        );
        line.min.x += 22.0;
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        let resp = hit(ui, line, ui.scope_id().with(("tree", path)), &name);
        if resp.hovered() || app.tabs[app.active].history.current() == Some(path) {
            ui.painter().rect_filled(line, 4, p.hover);
        }
        glyph(
            ui,
            rect(line.left(), line.top(), 26.0, line.height()),
            if depth == 0 { '\u{eda2}' } else { '\u{e8b7}' },
            p.text,
            15.0,
        );
        line.min.x += 30.0;
        label(ui, line, &name, p.text, 13.0);
        if resp.on_hover_text(path.to_string_lossy()).clicked() {
            out.push(Message::Navigate(path.to_owned()));
        }
    }
    if open {
        match node.and_then(|n| n.children.as_deref()) {
            Some(Ok(names)) => {
                for name in names {
                    tree(ui, app, p, &path.join(name), depth + 1, out);
                }
            }
            state => {
                let (_, line) = ui.allocate_space(vec2(ui.available_width(), 26.0));
                label(
                    ui,
                    line.shrink2(vec2(16.0, 0.0)),
                    if state.is_none() {
                        tr("読み込み中…")
                    } else {
                        "読み込めません"
                    },
                    p.muted,
                    12.0,
                );
            }
        }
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

// 列の位置は一覧の左端からの距離で持つ。横スクロール時も見出しと行で共用する。
struct Columns {
    full_row: bool,
    layout: Layout,
    left: [f32; columns::COLUMNS.len()],
    width: [f32; columns::COLUMNS.len()],
    total: f32,
}

impl Columns {
    fn new(list: Rect, font: f32, layout: Layout, saved: Widths, full_row: bool) -> Self {
        let narrow = list.width() < 710.0;
        let scale = (font / 13.0).max(1.0);
        let mut width = [0.0_f32; columns::COLUMNS.len()];
        for c in layout.order {
            if layout.visible(c) {
                width[c as usize] = match c {
                    Column::Name => 0.0,
                    Column::Cloud => 76.0,
                    Column::Tags => 134.0,
                    Column::Size => (82.0 * scale).max(if narrow { 82.0 } else { 100.0 }),
                    Column::Kind => {
                        if narrow {
                            62.0
                        } else {
                            90.0
                        }
                    }
                    Column::Modified | Column::Created => {
                        (137.0 * scale).max(if narrow { 137.0 } else { 180.0 })
                    }
                }
                .round();
            }
        }
        // 自動幅は標準の他列幅から計算する。サイズ列を広げた分だけ名前列が縮むのを防ぐ。
        width[Column::Name as usize] = (list.width() - 21.0 - width.iter().sum::<f32>()).max(160.0);
        let mut left = [0.0; columns::COLUMNS.len()];
        let mut total = 6.0;
        for c in layout.order {
            let i = c as usize;
            if layout.visible(c) && saved[i] != 0 {
                width[i] = saved[i] as f32;
            }
            left[i] = total;
            total += width[i];
        }
        Self {
            full_row,
            layout,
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
    fn item_at(&self, x: f32) -> bool {
        let i = Column::Name as usize;
        self.full_row || x < self.left[i] + self.width[i] - 4.0
    }

    // 選択色とドロップ先の枠には同じ範囲を使う。名前の編集欄は常に先頭列内に収める。
    fn selection_rect(&self, line: Rect) -> Rect {
        if self.full_row {
            line
        } else {
            self.cell(line, Column::Name)
        }
    }

    // 一覧に重なるスクロールバーを操作しても、背後の行や余白はクリックさせない。
    // スクロール量の計算や描画には、バーを含む一覧全体の大きさを使う。
    fn body(&self, ui: &Ui, list: Rect, extent: f32) -> Rect {
        let mut body = list;
        if self.total > list.width() {
            body.max.y -= ui.spacing().scroll.bar_width;
        }
        if extent > list.height() {
            body.max.x -= ui.spacing().scroll.bar_width;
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
            let width = (self.width[i] + delta)
                .round()
                .clamp(columns::minimum(drag.column) as f32, 10_000.0);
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
                    width as u16,
                )));
            }
        } else if release.is_some()
            && area.contains(pos)
            && let Some(to) = self.target(r, pos, drag.column)
        {
            out.push(Message::Columns(Change::Move(drag.column, to)));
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
        tab: &Tab,
        p: Palette,
        area: Rect,
        drag: Option<ColumnDrag>,
        out: &mut Vec<Message>,
    ) -> Option<Column> {
        let mut fit = None;
        let mut sub = child(ui, area, "column-headers");
        let ui = &mut sub;
        let r = area.translate(vec2(-tab.horizontal_offset, 0.0));
        let resizing = drag.filter(|d| d.resize).map(|d| d.column);
        for column in self.layout.order {
            if !self.layout.visible(column) {
                continue;
            }
            let cell = self.cell(r, column);
            let title = columns::title(column);
            let id = ui.scope_id().with(("column", tab.id, tab.dataset, column));
            let sense = if column == Column::Name {
                Sense::click()
            } else {
                Sense::click_and_drag()
            };
            let resp = ui.interact(cell, id, sense);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
            if resp.hovered() {
                ui.painter().rect_filled(cell, 3, p.hover);
            }
            label(ui, cell, title, p.text, 13.0);
            let extra = matches!(column, Column::Cloud | Column::Tags);
            if extra && resp.hovered() {
                resp.clone().on_hover_text("表示専用の列です");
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
            i.pointer.secondary_clicked()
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
    if entry.directory {
        return None;
    }
    let ext = Path::new(&entry.name)
        .extension()
        .filter(|s| !s.is_empty())?;
    Some(format!(".{}", ext.to_string_lossy()))
}

// 文字数では日本語や絵文字の横幅を求められないので、描画時と同じフォントで測る。
fn fit_width(
    ui: &Ui,
    tab: &Tab,
    column: Column,
    visible: std::ops::Range<usize>,
    clock: &crate::dates::Clock,
    tags: &crate::tags::Tags,
) -> u16 {
    let measure = |text: String, size| {
        ui.painter()
            .layout_no_wrap(text, FontId::proportional(size), Color::WHITE)
            .size()
            .x
    };
    // ソートしていない列にも、後から矢印を表示できる余白を確保する。
    let mut width = measure(columns::title(column).to_owned(), 13.0) + 16.0;
    for pos in visible {
        let entry = &tab.entries[tab.order.visible[pos]];
        let size = tab.font_size;
        let content = match column {
            Column::Name => {
                tab.icon_side() + 8.0 + measure(entry.name.to_string_lossy().into_owned(), size)
            }
            Column::Size => measure(display_size(entry), size),
            Column::Kind => kind_text(entry).map_or(0.0, |s| measure(s, size)),
            Column::Tags => tab.history.current().map_or(0.0, |parent| {
                tags.badges(&parent.join(&entry.name))
                    .map(|tag| measure(tag.name.clone(), size) + 29.0)
                    .sum()
            }),
            Column::Modified if entry.modified != 0 => measure(clock.text(entry.modified), size),
            Column::Created if entry.created != 0 => measure(clock.text(entry.created), size),
            _ => 0.0,
        };
        width = width.max(content);
    }
    // 8は列境界の操作領域、4は文字の末尾の余白。
    (width + 12.0)
        .ceil()
        .clamp(columns::minimum(column) as f32, 10_000.0) as u16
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
        let content_width = self.columns.total.max(list.width() - 15.0);
        let viewport_height = if self.columns.total > list.width() - 15.0 {
            list.height() - 15.0
        } else {
            list.height()
        };
        if let Some(pos) = tab.reveal_position.take() {
            tab.offset = reveal_offset(tab.offset, viewport_height, tab.order.line(pos), row);
        }
        // 一覧内の行高を統一すると、画面に必要な範囲だけがクロージャに渡される。
        let scroll = ScrollArea::both()
            .id_salt(("files", tab.id))
            .auto_shrink([false, false])
            .scroll_offset(vec2(tab.horizontal_offset, tab.offset))
            .animated(false)
            .show_rows(&mut sub, row, lines, |ui, range| {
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
        tab.offset = scroll.state.clamped_offset().y;
        tab.horizontal_offset = scroll.state.clamped_offset().x;
        let y = list.top() + lines as f32 * row - tab.offset;
        // eguiは前フレームの領域を使ってクリックを判定するため、選択中も余白を登録する。
        if y < self.body.bottom() {
            let blank = rect(list.left(), y, self.body.width(), self.body.bottom() - y);
            self.blank(ui, tab, blank, out);
        }
        if let Some(preview) = &self.preview {
            preview.paint(ui, scroll.inner_rect, self.colors);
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
        let title = format!("{} ({})", item.label, item.count);
        let fold = hit(ui, area, id, &title);
        if fold.hovered() {
            ui.painter().rect_filled(area, 2, p.hover);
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
        if fold.clicked() {
            out.push(Message::Section(tab.id, tab.order_revision, index, false));
        }
        if fold.secondary_clicked()
            && let Some(point) = context_menu::cursor_position()
        {
            out.push(Message::BlankMenu(tab.id, tab.dataset, point));
        }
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
            let pos = response.interact_pointer_pos().unwrap_or(first.center());
            let on_name = !details || self.columns.item_at(pos.x - line.left());
            if response.secondary_clicked()
                && let Some(point) = context_menu::cursor_position()
            {
                if on_name {
                    out.push(Message::RowMenu(tab.id, tab.order_revision, index, point));
                } else {
                    out.push(Message::BlankMenu(tab.id, tab.dataset, point));
                }
            } else if self.preview.is_none() && response.clicked() {
                let m = ui.ctx().input(|i| i.modifiers);
                out.push(Message::Row(
                    tab.id,
                    tab.order_revision,
                    index,
                    m.ctrl,
                    m.shift,
                    RowClick {
                        on_name,
                        position: (pos.x.into(), pos.y.into()),
                        when: Instant::now(),
                    },
                ));
            }
            if self.preview.is_none() && name.len() > 24 {
                response.on_hover_text(name.as_ref());
            }
        }
        if !details {
            return self.card(ui, tab, icons, index, line, out);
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
        let side = tab.icon_side();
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
            editor(
                ui,
                first,
                edit,
                self.focus,
                rename_length(&edit.text, entry.directory),
                tab.font_size,
                out,
            );
        } else {
            if !self.columns.layout.visible(Column::Tags)
                && !self.tags.empty()
                && let Some(parent) = tab.history.current()
            {
                first = tags::badges(ui, self.tags, &parent.join(&entry.name), first);
            }
            label(
                ui,
                first,
                &name,
                p.text.gamma_multiply(name_alpha),
                tab.font_size,
            );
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
            let (state, strip) = icons.overlays.status(tab, index);
            let badge = |x: f32, ch: char, color: Color, tip: &str| {
                let area = rect(status.left() + x, status.top(), 20.0, status.height());
                glyph(ui, area, ch, color, 15.0);
                if ui.rect_contains_pointer(area) {
                    ui.interact(
                        area,
                        ui.scope_id().with(("status", index, ch)),
                        Sense::hover(),
                    )
                    .on_hover_text(tip);
                }
            };
            let mut next = 23.0;
            // 幅の足りない列で同期アイコンだけが隠れないよう、全体を表示できるときに限る。
            if let Some(strip) = strip.filter(|s| s.fits(status.width(), state.shared())) {
                let area = rect(
                    status.left() + 1.,
                    status.center().y - 8.,
                    strip.count as f32 * 16.,
                    16.,
                );
                ui.painter_at(status).image(
                    strip.image.id(),
                    area,
                    rect(0., 0., 1., 1.),
                    Color::WHITE,
                );
                if ui.rect_contains_pointer(area) {
                    let sync = state.detail().map_or("", |s| s.1);
                    let tip = format!("{sync}\n{}", strip.labels);
                    ui.interact(
                        area,
                        ui.scope_id().with(("cloud-badges", index)),
                        Sense::hover(),
                    )
                    .on_hover_text(tip.trim());
                }
                next = area.width() + 2.;
            } else if let Some((ch, tip)) = state.detail() {
                let color = match state.0 & 127 {
                    2 | 3 => Color::from_rgb(32, 155, 79),
                    7 => Color::from_rgb(218, 64, 52),
                    8 => Color::from_rgb(208, 134, 14),
                    _ => p.accent,
                };
                badge(0.0, ch, color, tip);
            }
            if state.shared() {
                badge(next, '\u{e716}', p.muted, tr("Windowsで共有中"));
            }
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
    let mut size = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = next;
    }
    let digits = if size >= 100.0 {
        0
    } else if size >= 10.0 {
        1
    } else {
        2
    };
    format!("{size:.digits$} {unit}")
}

/// 圧縮や展開の進み方を直近の転送量で表示する。ワーカーへの問い合わせは不要。
#[derive(Clone, Default)]
struct TransferRate {
    start: Option<Instant>,
    previous: (f64, u64),
    samples: std::collections::VecDeque<f32>,
}

impl TransferRate {
    fn update(&mut self, start: Instant, elapsed: f64, bytes: u64) {
        if self.start != Some(start) {
            *self = Self {
                start: Some(start),
                ..Default::default()
            };
        }
        let dt = elapsed - self.previous.0;
        if dt < 0.2 {
            return;
        }
        let rate = bytes.saturating_sub(self.previous.1) as f64 / dt;
        self.previous = (elapsed, bytes);
        if self.samples.len() == 64 {
            self.samples.pop_front();
        }
        self.samples.push_back(rate as f32);
    }

    fn draw(ui: &mut Ui, start: Instant, elapsed: f64, bytes: u64) {
        let id = ui.scope_id().with("archive-rate");
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.), Sense::hover());
        let (rate, points) = ui.data_mut(|memory| {
            let series = memory.get_temp_mut_or_default::<Self>(id);
            series.update(start, elapsed, bytes);
            let peak = series.samples.iter().copied().fold(1.0, f32::max);
            let points = series
                .samples
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    egui::pos2(
                        rect.left() + i as f32 * rect.width() / 63.,
                        rect.bottom() - v / peak * (rect.height() - 6.) - 3.,
                    )
                })
                .collect::<Vec<_>>();
            (series.samples.back().copied().unwrap_or_default(), points)
        });
        ui.painter()
            .rect_filled(rect, 4, ui.visuals().faint_bg_color);
        if points.len() > 1 {
            ui.painter().add(egui::Shape::line(
                points,
                (2., ui.visuals().hyperlink_color),
            ));
        }
        ui.label(format!("現在 {}/秒", status_size(rate as u128)));
    }
}

#[test]
fn transfer_rate_is_bounded_and_resets_for_the_next_job() {
    let mut rate = TransferRate::default();
    let start = Instant::now();
    for i in 1..=100 {
        rate.update(start, i as f64 * 0.25, i * 256);
    }
    assert_eq!(rate.samples.len(), 64);
    assert_eq!(rate.samples.back(), Some(&1024.));
    rate.update(start + std::time::Duration::from_secs(30), 0.01, 0);
    assert!(rate.samples.is_empty());
}

fn archive_progress(ui: &Ui, job: &crate::archive::Job) {
    use std::sync::atomic::Ordering::Relaxed;
    let response = egui::Modal::new(Id::unique("archive-progress")).show(ui.ctx(), |ui| {
        ui.set_width(420.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
        ui.heading(job.mode.title());
        ui.separator();
        let elapsed = job.start.elapsed().as_secs_f64();
        let size = job.size.load(Relaxed);
        let bytes = job.bytes.load(Relaxed);
        let total = job.total.load(Relaxed);
        let done = job.done.load(Relaxed);
        let speed = bytes as f64 / elapsed.max(0.01);
        let pending = job.cancelled.load(Relaxed);
        if pending {
            ui.label(tr("中止しています…"));
        } else if job.finishing.load(Relaxed) {
            ui.label("出力を確定しています…");
        } else if job.split_total.load(Relaxed) != 0 {
            let total = job.split_total.load(Relaxed);
            let copied = job.split_done.load(Relaxed);
            ui.label(format!(
                "書庫を分割中…　{} / {}",
                status_size(copied.into()),
                status_size(total.into())
            ));
            ui.add(egui::ProgressBar::new(copied as f32 / total as f32).show_percentage());
        } else if job.confirm.load(Relaxed) {
            ui.label(format!(
                "展開後の容量は {}（{total} 項目）です。続けますか？",
                status_size(size.into())
            ));
            if ui.button("展開を続ける").clicked() {
                job.approved.store(true, Relaxed);
            }
        } else if job.ready.load(Relaxed) {
            let fraction = if size == 0 {
                done as f32 / total.max(1) as f32
            } else {
                bytes as f32 / size as f32
            };
            ui.add(egui::ProgressBar::new(fraction).show_percentage());
            TransferRate::draw(ui, job.start, elapsed, bytes);
            ui.label(format!(
                "{done} / {total} 項目　{} / {}",
                status_size(bytes.into()),
                status_size(size.into())
            ));
            let eta = if speed > 0.0 {
                format!("残り約 {:.0} 秒", size.saturating_sub(bytes) as f64 / speed)
            } else {
                String::new()
            };
            ui.label(format!(
                "平均 {}/秒　経過 {:.0} 秒　{eta}",
                status_size(speed as u128),
                elapsed
            ));
        } else {
            ui.label(format!("項目を確認しています…　{total} 件"));
        }
        if ui
            .add_enabled(
                !pending && !job.finishing.load(Relaxed),
                egui::Button::new(tr("キャンセル")),
            )
            .clicked()
        {
            job.cancelled.store(true, Relaxed);
        }
    });
    if response.should_close() && !job.finishing.load(Relaxed) {
        job.cancelled.store(true, Relaxed);
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(120));
}

fn status_bar(ui: &Ui, app: &Explorer, p: Palette, r: Rect, out: &mut Vec<Message>) {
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
        "閉じたタブを読み込み中…".into()
    } else {
        let text = if t.filter.trim().is_empty() {
            crate::language::item_count(t.entries.len())
        } else {
            format!(
                "{} / {}",
                t.order.visible.len(),
                crate::language::item_count(t.entries.len())
            )
        };
        let n = t.selection.count(t.order.visible.len());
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
        crate::language::selected_count(n)
    };
    label(ui, area, &status, p.muted, 13.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breadcrumbs_keep_the_leaf_and_reuse_common_widths() {
        let mut t = Trail::default();
        let a = Path::new(r"C:\親\子\長い名前");
        t.update(a, 1., |_| 34.);
        assert_eq!(t.visible(52.), 3);
        assert_eq!(t.visible(138.), 2);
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
        let mut send = |events| {
            let mut input = egui::RawInput {
                events,
                ..Default::default()
            };
            screen.shortcuts(&mut input, Modifiers::NONE);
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
    fn quick_header_drag_changes_only_the_requested_column() {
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
            events: vec![button(start, true), button(start - vec2(80.0, 0.0), false)],
            ..Default::default()
        };
        let mut frame = ctx.run_ui(input, |ui| {
            columns.drag(ui, tab, area, &mut state, &mut actions);
        });
        frame.textures_delta.clear();
        assert!(state.is_none());
        assert!(
            matches!(actions.as_slice(),[Message::Columns(Change::Width(42,Column::Name,w))] if *w == width as u16 - 80)
        );
        assert_eq!(
            columns.cell(area, Column::Name).width(),
            name.width() - 80.0
        );
        assert_eq!(
            columns.cell(area, Column::Size).left(),
            name.right() + 8.0 - 80.0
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
                let mut frame = ctx.run_ui(input, |ui| {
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
                frame.textures_delta.clear();
                // レイアウト上の枠ではなく、描画されるドライブ文字の頂点を比較する。
                frame.shapes.retain(|s| {
                    matches!(&s.shape, egui::Shape::Text(t)
                    if t.galley.text().starts_with(r"C:\"))
                });
                ctx.tessellate(frame.shapes, frame.pixels_per_point)
                    .into_iter()
                    .find_map(|s| match s.primitive {
                        egui::epaint::Primitive::Mesh(m) => m
                            .vertices
                            .iter()
                            .find(|v| v.uv != egui::epaint::WHITE_UV)
                            .map(|v| (v.pos * dpi).round()),
                        _ => None,
                    })
                    .expect("ドライブ文字が描画される")
            };
            assert_eq!(origin(false), origin(true), "DPI={dpi}");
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
                let mut positions = |editing| {
                    let mut input = egui::RawInput::default();
                    input
                        .viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(dpi);
                    let mut frame = ctx.run_ui(input, |ui| {
                        if editing {
                            editor(
                                ui,
                                cell,
                                &edit,
                                true,
                                rename_length(name, false),
                                size,
                                &mut out,
                            );
                        } else {
                            label(ui, cell, name, Color::BLACK, size);
                        }
                    });
                    frame.textures_delta.clear();
                    frame
                        .shapes
                        .retain(|s| matches!(&s.shape, egui::Shape::Text(_)));
                    let mut points = Vec::new();
                    for item in ctx.tessellate(frame.shapes, frame.pixels_per_point) {
                        if let egui::epaint::Primitive::Mesh(mesh) = item.primitive {
                            for v in mesh.vertices {
                                if v.uv != egui::epaint::WHITE_UV {
                                    points.push((v.pos * dpi).round());
                                }
                            }
                        }
                    }
                    points
                };
                let before = positions(false);
                let after = positions(true);
                assert!(!before.is_empty());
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
