//! eguiの座標はDPI補正済み。見出しと各行は同じ列幅を使う。
use crate::{
    app::{Action, Edit, EditKind, Explorer, IconCache, Message, Tab},
    context_menu, keyboard,
};
use eframe::egui::{
    self, Align2, Color32 as Color, FontFamily, FontId, Id, Rect, Response, ScrollArea, Sense,
    TextEdit, Ui, UiBuilder, pos2, vec2,
};
use fast_explorer::{
    entries::{Column, display_size, display_time},
    navigation::{Direction, breadcrumbs},
    shell::NewItem,
};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

const ROW: f32 = 24.0;
const PANE: f32 = 200.0;
const TABS: f32 = 40.0;
const ADDRESS: f32 = 42.0;
const COMMANDS: f32 = 44.0;
const HEADER: f32 = 29.0;
const STATUS: f32 = 27.0;
const ICON_FONT: &str = "Fluent";

pub fn install_fonts(ctx: &egui::Context) {
    // Windowsにあるフォントを利用し、配布物には含めない。
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
        .join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    for (name, files) in [
        ("Emoji", &["seguiemj.ttf"][..]),
        (
            "Japanese",
            &["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"][..],
        ),
        ("UI", &["segoeui.ttf"][..]),
        (ICON_FONT, &["SegoeIcons.ttf", "segmdl2.ttf"][..]),
    ] {
        let Some(bytes) = files.iter().find_map(|f| std::fs::read(dir.join(f)).ok()) else {
            continue;
        };
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_owned(bytes).into());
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
    text: Color,
    muted: Color,
    accent: Color,
    hover: Color,
}

impl Palette {
    // WPF版のUpdateFileDetailsPaletteに合わせる。
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                window: Color::from_gray(30),
                bar: Color::from_rgb(37, 37, 38),
                header: Color::from_rgb(41, 41, 42),
                list: Color::from_rgb(46, 46, 47),
                stroke: Color::from_rgb(63, 63, 70),
                selection: Color::from_white_alpha(25),
                text: Color::from_gray(244),
                muted: Color::from_gray(190),
                accent: Color::from_rgb(110, 193, 255),
                hover: Color::from_white_alpha(16),
            }
        } else {
            Self {
                window: Color::from_gray(245),
                bar: Color::from_gray(252),
                header: Color::from_gray(253),
                list: Color::from_gray(254),
                stroke: Color::from_gray(224),
                selection: Color::from_black_alpha(16),
                text: Color::from_gray(29),
                muted: Color::from_gray(90),
                accent: Color::from_rgb(0, 100, 175),
                hover: Color::from_black_alpha(10),
            }
        }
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
    focused_edit: Option<u64>,
    published: Option<(u64, u64)>,
    composing: bool,
    shortcuts: Vec<keyboard::Key>,
    page: isize,
    pub visible_rows: std::ops::Range<usize>,
}

impl Screen {
    pub fn shortcuts(&mut self, input: &mut egui::RawInput) {
        // 一覧のEnterなどを、以前クリックしたボタンでも二重に処理しないようにする。
        input.events.retain(|event| {
            if let Some(key) = keyboard::command(event, self.page.max(1)) {
                self.shortcuts.push(key);
                false
            } else {
                true
            }
        });
    }

    pub fn draw(&mut self, ui: &mut Ui, app: &mut Explorer) -> Vec<Message> {
        let mut out = Vec::new();
        let p = Palette::new(ui.visuals().dark_mode);
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0, p.window);
        let mut main = area;
        if app.pane {
            main.min.x += PANE;
            sidebar(
                ui,
                app,
                p,
                rect(area.left(), area.top(), PANE, area.height()),
                &mut out,
            );
        }
        let tabs = strip(main, area.top(), TABS);
        let address = strip(main, tabs.bottom(), ADDRESS);
        let commands = strip(main, address.bottom(), COMMANDS);
        let header = strip(main, commands.bottom(), HEADER);
        let status = strip(main, area.bottom() - STATUS, STATUS);
        let list = strip(main, header.bottom(), status.top() - header.bottom());
        for (r, fill) in [
            (address, p.bar),
            (commands, p.bar),
            (header, p.header),
            (list, p.list),
            (status, p.bar),
        ] {
            ui.painter().rect_filled(r, 0, fill);
            ui.painter().hline(r.x_range(), r.top(), (1.0, p.stroke));
        }
        if app.pane {
            ui.painter()
                .vline(main.left(), main.y_range(), (1.0, p.stroke));
        }

        // 編集中のキーはTextEditに任せ、変換中のEnterやEscでファイル操作を実行しない。
        let editing = app.edit.is_some();
        self.page = ((list.height() / ROW).floor() as isize - 1).max(1);
        out.extend(self.shortcuts.drain(..).map(Message::Keyboard));
        let mut finish = None;
        ui.ctx().input(|i| {
            let mut ime = self.composing;
            for event in &i.events {
                if let egui::Event::Ime(e) = event {
                    ime = true;
                    self.composing =
                        matches!(e, egui::ImeEvent::Preedit{text,..} if !text.is_empty());
                }
            }
            if editing && !ime {
                if i.key_pressed(egui::Key::Escape) {
                    finish = Some(Message::Cancel);
                } else if i.key_pressed(egui::Key::Enter) {
                    finish = Some(Message::Submit);
                }
            }
            if !editing && !app.busy && !i.raw.dropped_files.is_empty() {
                out.push(Message::DropFiles(
                    i.raw
                        .dropped_files
                        .iter()
                        .map(|f| f.path().to_owned())
                        .collect(),
                ));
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
        tab_bar(ui, app, p, tabs, &mut out);
        address_bar(ui, app, p, address, focus, &mut out);
        command_bar(ui, app, p, commands, focus, &mut out);
        let tab = &mut app.tabs[app.active];
        let columns = Columns::new(list);
        columns.header(ui, tab, p, header, &mut out);
        let range = ListView {
            colors: p,
            columns: &columns,
            rect: list,
            focus,
            edit: app.edit.as_ref(),
        }
        .draw(ui, tab, &mut app.icons, &mut out);
        self.visible_rows = range.clone();
        if app.probe.path.is_some() {
            app.probe.rows += range.len() as u64;
            let key = (tab.id, tab.order_revision);
            if let Some((enumerate, sort)) = tab.timing
                && self.published != Some(key)
            {
                self.published = Some(key);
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
        status_bar(ui, app, p, status);
        if let Some(message) = finish {
            out.push(message);
        }
        out
    }
}

// TextEditは文字数で範囲を受け取る。UTF-8のバイト数を渡すと日本語名でずれる。
fn editor(ui: &mut Ui, r: Rect, edit: &Edit, focus: bool, select: usize, out: &mut Vec<Message>) {
    let id = Id::unique("active-editor");
    if focus {
        ui.ctx().memory_mut(|m| m.request_focus(id));
        let mut state = egui::text_edit::TextEditState::default();
        use egui::text::{CCursor, CCursorRange};
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0_usize),
            CCursor::new(select),
        )));
        state.store(ui.ctx(), id);
    }
    let mut value = edit.text.clone();
    let response = ui.place(
        r,
        TextEdit::singleline(&mut value)
            .id(id)
            .font(FontId::proportional(14.0))
            .margin(egui::Margin::symmetric(4, 1))
            .desired_width(r.width()),
    );
    if response.changed() {
        if matches!(edit.kind, EditKind::Filter) {
            out.push(Message::FilterText(edit.id, value));
        } else {
            out.push(Message::EditText(value));
        }
    }
}

fn tab_bar(ui: &mut Ui, app: &Explorer, p: Palette, r: Rect, out: &mut Vec<Message>) {
    if tool(
        ui,
        p,
        rect(r.left() + 4.0, r.top() + 4.0, 32.0, 32.0),
        '\u{e700}',
        "ナビゲーションペイン",
        true,
    ) {
        out.push(Message::Pane(!app.pane));
    }
    let left = r.left() + 40.0;
    let width = ((r.width() - 80.0) / app.tabs.len() as f32).clamp(110.0, 226.0);
    let mut sub = child(
        ui,
        rect(left, r.top(), r.width() - 80.0, r.height()),
        "tabs",
    );
    ScrollArea::horizontal()
        .id_salt("tab-strip")
        .animated(false)
        .show(&mut sub, |ui| {
            ui.horizontal(|ui| {
                for (idx, t) in app.tabs.iter().enumerate() {
                    let (_, box_rect) = ui.allocate_space(vec2(width, TABS - 3.0));
                    let box_rect = box_rect.shrink2(vec2(2.0, 2.0));
                    let path = t.pending_path.as_deref().or_else(|| t.history.current());
                    let title = path
                        .map(|path| {
                            path.file_name()
                                .unwrap_or(path.as_os_str())
                                .to_string_lossy()
                        })
                        .unwrap_or_else(|| "ホーム".into());
                    let close = rect(
                        box_rect.right() - 28.0,
                        box_rect.center().y - 12.0,
                        24.0,
                        24.0,
                    );
                    let mut body = box_rect;
                    if app.tabs.len() > 1 {
                        body.max.x = close.left();
                    }
                    let resp = hit(ui, body, Id::unique(("tab", t.id)), &title);
                    if idx == app.active {
                        ui.painter().rect_filled(box_rect, 6, p.bar);
                        ui.painter().rect_filled(
                            rect(
                                box_rect.left() + 12.0,
                                box_rect.bottom() - 2.0,
                                box_rect.width() - 24.0,
                                2.0,
                            ),
                            1,
                            p.accent,
                        );
                        if !ui.clip_rect().contains_rect(box_rect) {
                            resp.scroll_to_me(Some(egui::Align::Center));
                        }
                    } else if resp.hovered() {
                        ui.painter().rect_filled(box_rect, 6, p.hover);
                    }
                    label(ui, body.shrink2(vec2(9.0, 0.0)), &title, p.text, 13.5);
                    if resp.clicked() {
                        out.push(Message::Switch(Some(idx)));
                    }
                    if resp.middle_clicked() {
                        out.push(Message::CloseTab(t.id));
                    }
                    if let Some(path) = path {
                        resp.on_hover_text(path.to_string_lossy());
                    }
                    if app.tabs.len() > 1 {
                        let b = hit(ui, close, Id::unique(("close", t.id)), "タブを閉じる");
                        if b.hovered() {
                            ui.painter().rect_filled(close, 4, p.hover);
                        }
                        glyph(ui, close, '\u{e711}', p.text, 11.0);
                        if b.clicked() {
                            out.push(Message::CloseTab(t.id));
                        }
                    }
                }
            });
        });
    if tool(
        ui,
        p,
        rect(
            (left + width * app.tabs.len() as f32 + 3.0).min(r.right() - 36.0),
            r.top() + 4.0,
            32.0,
            32.0,
        ),
        '\u{e710}',
        "新しいタブ（Ctrl+T）",
        true,
    ) {
        out.push(Message::AddTab);
    }
}

fn address_bar(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    r: Rect,
    focus: bool,
    out: &mut Vec<Message>,
) {
    let tab = &app.tabs[app.active];
    let y = r.top() + 5.0;
    if tool(
        ui,
        p,
        rect(r.left() + 6.0, y, 32.0, 32.0),
        '\u{e80f}',
        "ホーム",
        !app.places.0.is_empty(),
    ) {
        out.push(Message::Home);
    }
    if tool(
        ui,
        p,
        rect(r.right() - 39.0, y, 32.0, 32.0),
        '\u{e823}',
        "閉じたタブの履歴（Ctrl+Shift+T）",
        app.can_restore(),
    ) {
        out.push(Message::ClosedTabMenu);
    }
    let field = rect(r.left() + 44.0, y, r.width() - 130.0, 32.0);
    if let Some(edit) = &app.edit
        && matches!(edit.kind, EditKind::Address)
    {
        editor(ui, field, edit, focus, edit.text.chars().count(), out);
        if tool(
            ui,
            p,
            rect(r.right() - 79.0, y, 32.0, 32.0),
            '\u{e72a}',
            "移動",
            true,
        ) {
            out.push(Message::Submit);
        }
        return;
    }
    if tool(
        ui,
        p,
        rect(r.right() - 79.0, y, 32.0, 32.0),
        '\u{e70f}',
        "パスを編集（Ctrl+L）",
        true,
    ) {
        out.push(Message::EditAddress);
    }
    let Some(path) = tab
        .pending_path
        .as_deref()
        .or_else(|| tab.history.current())
    else {
        if hit(ui, field, Id::unique("address"), "パスを入力").clicked() {
            out.push(Message::EditAddress);
        }
        label(ui, field, "フォルダーのパスを入力", p.muted, 14.0);
        return;
    };
    // 長い階層は末尾を優先する。表示名が同じ階層でも、元のPathBufで移動できる。
    let mut items = Vec::new();
    let mut used = 0.0;
    for crumb in breadcrumbs(path).into_iter().rev() {
        let width = (ui
            .painter()
            .layout_no_wrap(crumb.label.clone(), FontId::proportional(14.0), p.text)
            .size()
            .x
            + 16.0)
            .min(field.width() - 30.0);
        if used + width + 22.0 > field.width() {
            break;
        }
        used += width + 16.0;
        items.push((crumb, width));
    }
    let mut x = field.left();
    if let Some((first, _)) = items.last()
        && let Some(parent) = first.path.parent()
    {
        let b = rect(x, y, 22.0, 32.0);
        if hit(ui, b, Id::unique("ancestor"), "上位フォルダー").clicked() {
            out.push(Message::Navigate(parent.to_path_buf()));
        }
        label(ui, b, "…", p.muted, 14.0);
        x += 22.0;
    }
    for (crumb, w) in items.into_iter().rev() {
        let b = rect(x, y, w, 32.0);
        let resp = hit(ui, b, Id::unique(("crumb", &crumb.path)), &crumb.label);
        if resp.hovered() {
            ui.painter().rect_filled(b, 4, p.hover);
        }
        label(ui, b.shrink2(vec2(7.0, 0.0)), &crumb.label, p.text, 14.0);
        if resp.clicked() {
            out.push(Message::AddressAncestor(tab.id, crumb.path));
        }
        x += w;
        if x < field.left() + used - 15.9 {
            glyph(ui, rect(x, y, 16.0, 32.0), '\u{e76c}', p.muted, 10.0);
            x += 16.0;
        }
    }
    if x < field.right()
        && hit(
            ui,
            rect(x, y, field.right() - x, 32.0),
            Id::unique("address"),
            "パスを入力",
        )
        .clicked()
    {
        out.push(Message::EditAddress);
    }
}

fn command_bar(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    r: Rect,
    focus: bool,
    out: &mut Vec<Message>,
) {
    let t = &app.tabs[app.active];
    let count = t.selection.count(t.order.visible.len());
    let y = r.top() + 6.0;
    let mut x = r.left() + 6.0;
    let ready = !t.loading
        && !t.filtering()
        && !app.busy
        && t.history.current().is_some()
        && app
            .edit
            .as_ref()
            .is_none_or(|e| matches!(e.kind, EditKind::Filter));
    let loc = t.history.current();
    if let Some(edit) = &app.edit
        && matches!(edit.kind, EditKind::Recycle(_))
    {
        label(
            ui,
            rect(x + 6.0, y, r.width() - 200.0, 32.0),
            "選択項目をごみ箱に移動しますか？",
            p.text,
            14.0,
        );
        if ui
            .place(
                rect(r.right() - 190.0, y, 76.0, 32.0),
                egui::Button::new("移動"),
            )
            .clicked()
        {
            out.push(Message::Submit);
        }
        if ui
            .place(
                rect(r.right() - 106.0, y, 96.0, 32.0),
                egui::Button::new("キャンセル"),
            )
            .clicked()
        {
            out.push(Message::Cancel);
        }
        return;
    }
    for (icon, name, on, msg) in [
        (
            '\u{e72b}',
            "戻る",
            t.history.back().is_some(),
            Message::History(Direction::Back),
        ),
        (
            '\u{e74a}',
            "上へ",
            loc.and_then(Path::parent).is_some(),
            Message::Up,
        ),
        (
            '\u{e72a}',
            "進む",
            t.history.forward().is_some(),
            Message::History(Direction::Forward),
        ),
        ('\u{e72c}', "更新（F5）", loc.is_some(), Message::Refresh),
    ] {
        if tool(ui, p, rect(x, y, 32.0, 32.0), icon, name, on) {
            out.push(msg);
        }
        x += 35.0;
    }
    ui.painter()
        .vline(x + 3.0, y + 5.0..=y + 27.0, (1.0, p.stroke));
    x += 10.0;
    for (icon, name, enabled, action) in [
        ('\u{e71b}', "現在のパスをコピー", true, Action::CopyPath),
        (
            '\u{e8f4}',
            "新しいフォルダー（Ctrl+N）",
            true,
            Action::Create(NewItem::Folder),
        ),
        (
            '\u{e7c3}',
            "新しいテキスト ドキュメント（Ctrl+Shift+N）",
            true,
            Action::Create(NewItem::TextFile),
        ),
        ('\u{e8c8}', "コピー（Ctrl+C）", count > 0, Action::Copy),
        ('\u{e8c6}', "切り取り（Ctrl+X）", count > 0, Action::Cut),
        ('\u{e77f}', "貼り付け（Ctrl+V）", true, Action::Paste),
        ('\u{e8ac}', "名前変更（F2）", count == 1, Action::Rename),
        ('\u{e74d}', "ごみ箱へ（Delete）", count > 0, Action::Recycle),
    ] {
        if tool(ui, p, rect(x, y, 32.0, 32.0), icon, name, ready && enabled) {
            out.push(Message::Action(action));
        }
        x += 35.0;
    }
    let field = rect(x + 6.0, y, (r.right() - x - 16.0).min(220.0), 32.0);
    if let Some(edit) = &app.edit
        && matches!(edit.kind, EditKind::Filter)
    {
        editor(ui, field, edit, focus, edit.text.chars().count(), out);
    } else {
        ui.painter().rect_filled(field, 5, p.list);
        ui.painter()
            .rect_stroke(field, 5, (1.0, p.stroke), egui::StrokeKind::Inside);
        let mut text = field.shrink2(vec2(8.0, 0.0));
        if !t.filter.is_empty() {
            text.max.x -= 25.0;
            if tool(
                ui,
                p,
                rect(field.right() - 29.0, y + 2.0, 27.0, 28.0),
                '\u{e711}',
                "絞り込みを解除",
                app.edit.is_none(),
            ) {
                out.push(Message::ClearFilter);
            }
        }
        let value = if t.filter.is_empty() {
            "この一覧を絞り込む"
        } else {
            &t.filter
        };
        label(ui, text, value, p.muted, 13.0);
        if hit(ui, text, Id::unique("filter"), value)
            .on_hover_text("絞り込み（Ctrl+F）")
            .clicked()
        {
            out.push(Message::Filter);
        }
    }
}

fn sidebar(ui: &mut Ui, app: &Explorer, p: Palette, r: Rect, out: &mut Vec<Message>) {
    let mut sub = child(ui, r.shrink2(vec2(6.0, 8.0)), "places");
    ScrollArea::vertical()
        .id_salt("navigation")
        .show(&mut sub, |ui| {
            for (i, place) in app.places.0.iter().enumerate() {
                let icon = match place.label.as_str() {
                    "ホーム" => '\u{e80f}',
                    "デスクトップ" => '\u{e7f4}',
                    "ダウンロード" => '\u{e896}',
                    "ドキュメント" => '\u{e8a5}',
                    "ピクチャ" => '\u{e8b9}',
                    _ => '\u{e8b7}',
                };
                let (_, line) = ui.allocate_space(vec2(ui.available_width(), 39.0));
                let resp = hit(ui, line, Id::unique(("place", i)), &place.label);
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
                    &place.label,
                    p.text,
                    14.0,
                );
                if resp.clicked() {
                    out.push(Message::Navigate(place.path.clone()));
                }
            }
            ui.add_space(10.0);
            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 31.0));
            label(ui, line.shrink2(vec2(10.0, 0.0)), "ドライブ", p.muted, 13.0);
            for place in &app.places.1 {
                tree(ui, app, p, &place.path, 0, out);
            }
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
        if hit(ui, arrow, Id::unique(("expand", path)), "展開・折りたたみ").clicked() {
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
        let resp = hit(ui, line, Id::unique(("tree", path)), &name);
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
                        "読み込み中…"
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

struct Columns([f32; 5]);

impl Columns {
    fn new(list: Rect) -> Self {
        let end = list.right() - 15.0;
        let narrow = list.width() < 710.0;
        let date = end - if narrow { 137.0 } else { 180.0 };
        let kind = date - if narrow { 62.0 } else { 90.0 };
        let size = kind - if narrow { 82.0 } else { 100.0 };
        Self([list.left() + 6.0, size, kind, date, end])
    }
    fn cell(&self, r: Rect, n: usize) -> Rect {
        rect(
            self.0[n],
            r.top(),
            self.0[n + 1] - self.0[n] - 7.0,
            r.height(),
        )
    }
    fn header(&self, ui: &Ui, tab: &Tab, p: Palette, r: Rect, out: &mut Vec<Message>) {
        for (n, (column, title)) in [
            (Column::Name, "名前"),
            (Column::Size, "サイズ"),
            (Column::Kind, "種類"),
            (Column::Modified, "更新日時"),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = self.cell(r, n);
            let resp = hit(ui, cell, Id::unique(("head", n)), title);
            if resp.hovered() {
                ui.painter().rect_filled(cell, 3, p.hover);
            }
            label(ui, cell, title, p.text, 13.5);
            if column == tab.sort.column {
                glyph(
                    ui,
                    rect(
                        cell.left() + title.chars().count() as f32 * 14.0 + 4.0,
                        r.top(),
                        15.0,
                        r.height(),
                    ),
                    if tab.sort.descending {
                        '\u{e70d}'
                    } else {
                        '\u{e70e}'
                    },
                    p.accent,
                    10.0,
                );
            }
            if resp.clicked() {
                out.push(Message::Sort(column));
            }
        }
    }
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
fn reveal_offset(offset: f32, height: f32, position: usize) -> f32 {
    let top = position as f32 * ROW;
    offset.clamp((top + ROW - height).max(0.0).min(top), top)
}

struct ListView<'a> {
    colors: Palette,
    columns: &'a Columns,
    rect: Rect,
    focus: bool,
    edit: Option<&'a Edit>,
}

impl ListView<'_> {
    fn draw(
        &self,
        ui: &mut Ui,
        tab: &mut Tab,
        icons: &mut IconCache,
        out: &mut Vec<Message>,
    ) -> std::ops::Range<usize> {
        let list = self.rect;
        let mut sub = child(ui, list, "files");
        let rows = &tab.order.visible;
        if let Some(index) = tab.reveal.take()
            && let Some(pos) = rows.iter().position(|&i| i == index)
        {
            tab.offset = reveal_offset(tab.offset, list.height(), pos);
        }
        // 24ポイントの固定行高で画面に必要な範囲だけがクロージャに渡される。
        let scroll = ScrollArea::vertical()
            .id_salt(("files", tab.id))
            .auto_shrink([false, false])
            .vertical_scroll_offset(tab.offset)
            .animated(false)
            .show_rows(&mut sub, ROW, rows.len(), |ui, range| {
                for pos in range.clone() {
                    let (_, line) = ui.allocate_space(vec2(list.width() - 15.0, ROW));
                    self.row(ui, tab, icons, rows[pos], line, out);
                }
                range
            });
        tab.offset = scroll.state.clamped_offset().y;
        let y = list.top() + rows.len() as f32 * ROW - tab.offset;
        if y < list.bottom() {
            let blank = rect(list.left(), y, list.width() - 15.0, list.bottom() - y);
            let resp = ui.interact(blank, Id::unique(("blank", tab.id)), Sense::click());
            if resp.secondary_clicked()
                && let Some(point) = context_menu::cursor_position()
            {
                out.push(Message::BlankMenu(tab.id, tab.dataset, point));
            } else if resp.clicked()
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
        scroll.inner
    }

    fn row(
        &self,
        ui: &mut Ui,
        tab: &Tab,
        icons: &mut IconCache,
        index: usize,
        line: Rect,
        out: &mut Vec<Message>,
    ) {
        let p = self.colors;
        let entry = &tab.entries[index];
        let name = entry.name.to_string_lossy();
        let selected = tab.selection.contains(index);
        let mut first = self.columns.cell(line, 0);
        let editing = self.edit.filter(
            |e| matches!(&e.kind,EditKind::Rename(path) if path.file_name()==Some(&entry.name)),
        );
        if editing.is_none() {
            let response = ui.interact(
                line,
                Id::unique(("row", tab.id, tab.dataset, &entry.name)),
                Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &name)
            });
            if response.hovered() {
                ui.painter().rect_filled(line, 3, p.hover);
            }
            if selected {
                ui.painter().rect_filled(first, 2, p.selection);
                ui.painter().rect_filled(
                    rect(first.left() - 4.0, line.top() + 4.0, 2.5, ROW - 8.0),
                    1,
                    p.accent,
                );
            }
            if response.secondary_clicked()
                && let Some(point) = context_menu::cursor_position()
            {
                out.push(Message::RowMenu(tab.id, tab.order_revision, index, point));
            } else if response.clicked() {
                let m = ui.ctx().input(|i| i.modifiers);
                out.push(Message::Row(
                    tab.id,
                    tab.order_revision,
                    index,
                    m.ctrl,
                    m.shift,
                    Instant::now(),
                ));
            }
            if name.len() > 24 {
                response.on_hover_text(name.as_ref());
            }
        }
        let icon = rect(first.left() + 1.0, line.center().y - 8.0, 16.0, 16.0);
        if let Some(id) = icons.image(entry) {
            ui.painter()
                .image(id, icon, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        } else {
            glyph(
                ui,
                icon,
                if entry.directory {
                    '\u{e8b7}'
                } else {
                    '\u{e7c3}'
                },
                p.muted,
                14.0,
            );
        }
        first.min.x += 26.0;
        if let Some(edit) = editing {
            editor(
                ui,
                first,
                edit,
                self.focus,
                rename_length(&edit.text, entry.directory),
                out,
            );
        } else {
            label(ui, first, &name, p.text, 13.5);
        }
        let size = self.columns.cell(line, 1);
        ui.painter_at(size).text(
            size.right_center(),
            Align2::RIGHT_CENTER,
            display_size(entry),
            FontId::proportional(13.0),
            p.text,
        );
        if !entry.directory
            && let Some(ext) = Path::new(&entry.name).extension().filter(|s| !s.is_empty())
        {
            label(
                ui,
                self.columns.cell(line, 2),
                &format!(".{}", ext.to_string_lossy()),
                p.muted,
                13.0,
            );
        }
        label(
            ui,
            self.columns.cell(line, 3),
            &display_time(entry.modified),
            p.text,
            13.0,
        );
    }
}

fn status_bar(ui: &Ui, app: &Explorer, p: Palette, r: Rect) {
    let t = &app.tabs[app.active];
    let status = if let Some(error) = &t.error {
        error.clone()
    } else if t.loading {
        "読み込み中…".into()
    } else if t.filtering() {
        "絞り込み中…".into()
    } else if app.busy {
        "処理中…".into()
    } else if !app.note.is_empty() {
        app.note.clone()
    } else if app.restoring_tab() {
        "閉じたタブを読み込み中…".into()
    } else {
        let mut text = if t.filter.trim().is_empty() {
            format!("{} 項目", t.entries.len())
        } else {
            format!("{} 件 / {} 項目", t.order.visible.len(), t.entries.len())
        };
        let n = t.selection.count(t.order.visible.len());
        if n > 0 {
            text.push_str(&format!("      {n} 項目を選択"));
        }
        text
    };
    label(ui, r.shrink2(vec2(12.0, 0.0)), &status, p.muted, 12.5);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_stem_in_characters() {
        assert_eq!(rename_length("日本😀.txt", false), 3);
        assert_eq!(rename_length("a.b.txt", false), 3);
        assert_eq!(rename_length(".env", false), 4);
        assert_eq!(rename_length("a.b", true), 3);
    }
    #[test]
    fn minimal_scroll_to_selection() {
        assert_eq!(reveal_offset(0.0, 240.0, 9), 0.0);
        assert_eq!(reveal_offset(0.0, 240.0, 10), 24.0);
        assert_eq!(reveal_offset(480.0, 240.0, 1), 24.0);
        assert_eq!(reveal_offset(0.0, 240.0, 99_999), 2_399_760.0);
    }
}
