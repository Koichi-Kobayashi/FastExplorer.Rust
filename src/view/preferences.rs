//! 言語は選択時に保存し、それ以外の表示設定は画面を閉じるときに全ページまとめて保存する。
mod profile;
mod restart;
use super::*;
use crate::preferences::{Density, Preferences, RecentFolderLimit};
use egui::ThemePreference;
pub(crate) use restart::RestartAction;

#[derive(Default)]
pub struct Dialog {
    pub draft: Preferences,
    // 配置は共有セッションの一部。明示的に閉じたときだけタイトルバーと同じ操作を送る。
    vertical: Option<bool>,
    design: crate::background::Design,
    picker: crate::background::Picker,
    section: usize,
    tags: tags::Dialog,
    profile: profile::Panel,
    gesture: Option<Gesture>,
    text_area: Option<Rect>,
    pending_selection: Vec<egui::Event>,
    restart: Option<restart::State>,
    resume_focus: Option<Id>,
}

/// 親ウィンドウの中央からのずれと幅・高さをDPI非依存の単位で記録する。
/// 前回より小さなウィンドウで開いても、保存や閉じるボタンを画面内に残す。
fn placement(screen: Rect, saved: Option<[i32; 4]>) -> Rect {
    let max = (screen.size() - vec2(16., 16.)).max(vec2(1., 1.));
    let requested = saved.map_or_else(
        || (screen.size() - vec2(44., 44.)).min(vec2(1170., 900.)),
        |[_, _, w, h]| vec2(w as f32, h as f32),
    );
    let size = requested.max(vec2(680., 345.)).min(max);
    let offset = saved.map_or(egui::Vec2::ZERO, |[x, y, _, _]| vec2(x as f32, y as f32));
    let limit = (max - size) * 0.5;
    Rect::from_center_size(screen.center() + offset.clamp(-limit, limit), size)
}

fn remember(screen: Rect, area: Rect) -> [i32; 4] {
    let offset = area.center() - screen.center();
    [offset.x, offset.y, area.width(), area.height()].map(|v| v.round() as i32)
}

struct Gesture {
    origin: egui::Pos2,
    initial: Rect,
    resize: bool,
}

// 1フレームに押下と解放が両方届く場合も、最後の座標まで処理する。
// ドラッグ開始時の矩形を基準にし、フレームごとの丸め誤差を蓄積しない。
fn drag_bounds(
    gesture: &mut Option<Gesture>,
    screen: Rect,
    area: Rect,
    events: &[egui::Event],
) -> Option<[i32; 4]> {
    let mut result = None;
    for event in events {
        match *event {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                ..
            } => {
                let resize = Rect::from_min_max(area.max - vec2(18., 18.), area.max).contains(pos);
                let title = strip(area, area.top(), 48.).with_max_x(area.right() - 50.);
                *gesture = (resize || title.contains(pos)).then_some(Gesture {
                    origin: pos,
                    initial: area,
                    resize,
                });
            }
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                ..
            }
            | egui::Event::PointerMoved(pos) => {
                if let Some(g) = gesture.as_ref() {
                    let delta = pos - g.origin;
                    if delta.length_sq() >= 4. {
                        let requested = if g.resize {
                            let available =
                                (screen.max - g.initial.min - vec2(8., 8.)).max(vec2(1., 1.));
                            let size = (g.initial.size() + delta)
                                .max(vec2(680., 345.))
                                .min(available);
                            Rect::from_min_size(g.initial.min, size)
                        } else {
                            g.initial.translate(delta)
                        };
                        let bounds = placement(screen, Some(remember(screen, requested)));
                        result = Some(remember(screen, bounds));
                    }
                }
                if matches!(event, egui::Event::PointerButton { .. }) {
                    *gesture = None;
                }
            }
            egui::Event::PointerGone | egui::Event::WindowFocused(false) => *gesture = None,
            _ => {}
        }
    }
    result
}

impl Dialog {
    pub fn help(draft: Preferences, design: crate::background::Design) -> Self {
        Self {
            section: 6,
            ..Self::new(draft, design)
        }
    }
    pub fn new(draft: Preferences, design: crate::background::Design) -> Self {
        Self {
            draft,
            design,
            ..Default::default()
        }
    }

    // egui のラベルは押したフレームの最後の座標を文字選択の起点にする。
    // 本文を素早くドラッグしたときだけ、押下の後の移動と解放を次の描画に回す。
    pub(crate) fn prepare_input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        use egui::{Event, PointerButton};
        if !self.pending_selection.is_empty() {
            input.events.splice(..0, self.pending_selection.drain(..));
        }
        let Some(area) = self.text_area else { return };
        if !input.focused || input.viewport().close_requested() || self.restart.is_some() {
            return;
        }
        let mut press = None;
        for (index, event) in input.events.iter().enumerate() {
            match *event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } if area.contains(pos) => press = Some((index, pos)),
                Event::PointerMoved(pos) => {
                    if let Some((start, origin)) = press
                        && pos != origin
                    {
                        self.pending_selection = input.events.split_off(start + 1);
                        ctx.request_repaint();
                        break;
                    }
                }
                Event::PointerButton { .. } | Event::PointerGone | Event::WindowFocused(false) => {
                    press = None
                }
                _ => {}
            }
        }
    }

    fn other_changes(&self, app: &Explorer) -> bool {
        self.draft != app.preferences || self.design != app.background.design()
    }
    pub fn show(&mut self, ui: &Ui, app: &mut Explorer, out: &mut Vec<Message>) -> bool {
        self.vertical.get_or_insert(app.vertical);
        // 描画後に保存結果を読むと、完了したフレームでも設定画面が無効表示になる。
        self.poll_restart(app);
        let dark = match self.draft.theme {
            ThemePreference::Light => false,
            ThemePreference::Dark => true,
            ThemePreference::System => ui
                .ctx()
                .system_theme()
                .map_or(ui.visuals().dark_mode, |t| t == egui::Theme::Dark),
        };
        let p = Palette::themed(dark, self.draft.scheme);
        let id = Id::unique("settings");
        let frame = egui::Frame::NONE
            .fill(p.bar)
            .corner_radius(9)
            .stroke((1., p.stroke))
            .shadow(ui.visuals().window_shadow);
        let screen = ui.ctx().content_rect();
        let bounds = placement(screen, self.draft.dialog_bounds);
        let before = self.draft.language;
        let response = egui::Modal::new(id)
            .frame(frame)
            .area(
                egui::Modal::default_area(id)
                    .anchor(Align2::CENTER_CENTER, bounds.center() - screen.center())
                    .fade_in(false),
            )
            .backdrop_color(Color::from_black_alpha(60))
            .show(ui.ctx(), |ui| {
                if self.restart.is_some() {
                    let opacity = ui.opacity();
                    ui.disable();
                    if matches!(self.restart, Some(restart::State::Saving(_))) {
                        // 言語の二重変更を防ぎつつ、保存待ちの間も見た目は変えない。
                        ui.set_opacity(opacity);
                    }
                }
                self.body(ui, app, out, p, dark)
            });
        if before != self.draft.language && self.draft.language != app.preferences.language {
            self.save_language(app);
        }
        if self.restart.is_some() {
            // Esc と背景クリックは一番手前の確認だけに渡す。
            self.show_restart(ui, app, bounds, p, dark);
            return false;
        }
        // egui は Esc や背面の無効化でフォーカスを解除する。子画面を閉じた
        // フレームではまだ設定が無効なので、親を再描画してから操作元に戻す。
        if let Some(id) = self.resume_focus.take() {
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
        // 明示的な「閉じる」・×・Alt+F4 だけで全ページを保存する。
        // Esc と画面外クリックは下書きを破棄する。保存済みの言語やタグには触れない。
        let commit = response.inner || ui.input(|i| i.viewport().close_requested());
        if commit && self.other_changes(app) {
            out.push(Message::Preferences(self.draft, self.design.clone()));
        }
        if commit
            && let Some(vertical) = self.vertical
            && vertical != app.vertical
        {
            out.push(Message::Vertical(vertical));
        }
        commit || response.should_close()
    }

    fn body(
        &mut self,
        ui: &mut Ui,
        app: &Explorer,
        out: &mut Vec<Message>,
        p: Palette,
        dark: bool,
    ) -> bool {
        let mut close = false;
        // ヘッダー・フッターも含め、保存前の配色をこの画面だけに反映する。
        if ui.visuals().dark_mode != dark {
            *ui.visuals_mut() = if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
        }
        p.style(ui.style_mut());
        let screen = ui.ctx().content_rect();
        let size = placement(screen, self.draft.dialog_bounds).size();
        let (_, area) = ui.allocate_space(size);
        let pages = [
            ('\u{e713}', tr("全般")),
            ('\u{e790}', tr("外観")),
            ('\u{e8a5}', tr("一覧とタブ")),
            ('\u{e80f}', tr("ホーム")),
            ('\u{e712}', tr("右クリックメニュー")),
            ('\u{e8ec}', tr("タグ")),
            ('\u{e8a5}', tr("操作ガイド")),
            ('\u{e81c}', tr("更新履歴")),
            ('\u{e946}', tr("Fast Explorer について")),
        ];
        let w = (size.x * 0.225).clamp(186., 248.);
        let head = strip(area, area.top(), 48.);
        let drag = ui
            .interact(
                head.with_max_x(head.right() - 50.),
                ui.scope_id().with("move-settings"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::Move);
        if drag.double_clicked() {
            self.draft.dialog_bounds = None;
            ui.ctx().request_repaint();
            self.gesture = None;
        } else if self.restart.is_none()
            && let Some(bounds) =
                ui.input(|input| drag_bounds(&mut self.gesture, screen, area, &input.events))
        {
            self.draft.dialog_bounds = Some(bounds);
            ui.ctx().request_repaint();
        }
        glyph(
            ui,
            rect(head.left() + 8., head.top(), 32., 48.),
            '\u{e8b7}',
            p.text,
            15.,
        );
        label(
            ui,
            head.with_min_x(head.left() + 46.),
            tr("設定"),
            p.text,
            13.,
        );
        close |= tool(
            ui,
            p,
            rect(head.right() - 46., head.top() + 3., 42., 34.),
            '\u{e8bb}',
            tr("閉じる"),
            true,
        );
        let panel = area.with_min_x(area.left() + w).with_min_y(head.bottom());
        ui.painter().rect_filled(
            panel,
            egui::CornerRadius {
                se: 8,
                ..Default::default()
            },
            p.list,
        );
        ui.painter()
            .vline(panel.left(), panel.y_range(), (1., p.stroke));
        let nav = area
            .with_min_y(head.bottom() + 5.)
            .with_max_x(panel.left())
            .shrink2(vec2(4., 0.));
        ScrollArea::vertical().id_salt("settings-pages").show(
            &mut child(ui, nav, "settings-nav"),
            |ui| {
                for (i, &(icon, text)) in pages.iter().enumerate() {
                    // 翻訳で長くなる項目は左ペイン内で折り返す。
                    let width = ui.available_width();
                    let title = ui.painter().layout(
                        text.to_owned(),
                        FontId::proportional(13.),
                        p.text,
                        (width - 46.).max(1.),
                    );
                    let (r, b) = ui.allocate_exact_size(
                        vec2(width, (title.size().y + 12.).max(40.)),
                        Sense::click(),
                    );
                    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
                    if b.clicked() {
                        self.section = i;
                    }
                    if self.section == i || b.hovered() {
                        ui.painter().rect_filled(
                            r.shrink2(vec2(0., 1.)),
                            5,
                            if self.section == i {
                                p.selection
                            } else {
                                p.hover
                            },
                        );
                    }
                    if self.section == i {
                        ui.painter().rect_filled(
                            rect(r.left(), r.center().y - 8., 3., 16.),
                            2,
                            p.accent,
                        );
                    }
                    glyph(
                        ui,
                        rect(r.left() + 8., r.top(), 24., 40.),
                        icon,
                        p.text,
                        15.,
                    );
                    ui.painter().galley(
                        pos2(r.left() + 39., r.center().y - title.size().y * 0.5),
                        title,
                        p.text,
                    );
                }
            },
        );
        let body = panel.shrink2(vec2(24., 0.));
        let title = strip(body, body.top() + 9., 53.);
        let section = self.section;
        ui.painter().text(
            title.left_center(),
            Align2::LEFT_CENTER,
            pages[section].1,
            FontId::proportional(21.),
            p.text,
        );
        ui.painter()
            .hline(body.x_range(), title.bottom(), (1., p.stroke));
        let footer = strip(panel, panel.bottom() - 58., 58.);
        let content = body
            .with_min_y(title.bottom() + 14.)
            .with_max_y(footer.top() - 9.);
        // 操作ガイドと更新履歴の本文に限る。タイトルバーや設定項目の操作は待たせない。
        self.text_area = matches!(section, 6 | 7).then_some(content);
        let mut page = child(ui, content, "settings-content");
        // 行頭のラジオボタンは円の輪郭が配置枠の左に少しはみ出す。
        // 文字やクリック位置は動かさず、線とアンチエイリアスの分だけ左余白にも描画する。
        let clip = content.with_min_x(content.left() - 3.);
        page.set_clip_rect(ui.clip_rect().intersect(clip));
        page.spacing_mut().item_spacing = vec2(9., 9.);
        page.spacing_mut().interact_size.y = 28.;
        page.spacing_mut().button_padding = vec2(10., 5.);
        ScrollArea::vertical()
            .id_salt(("settings-page", section))
            .auto_shrink([false, false])
            .show(&mut page, |ui| {
                ui.set_width((ui.available_width() - 5.).max(1.));
                ui.push_id(section, |ui| self.render_section(ui, app, out, p));
            });
        ui.painter()
            .hline(footer.x_range(), footer.top(), (1., p.stroke));
        let corner = area.right_bottom();
        let handle = Rect::from_min_max(corner - vec2(18., 18.), corner);
        for n in [5., 9., 13.] {
            ui.painter()
                .line_segment([corner - vec2(n, 4.), corner - vec2(4., n)], (1., p.muted));
        }
        ui.interact(handle, ui.scope_id().with("resize-settings"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
        let y = footer.top() + 12.;
        let button = |x, w| rect(x, y, w, 34.);
        // 左右のボタンを動かさず、収まらない言語や幅ではホバーで全文を表示する。
        save_hint(
            ui,
            footer
                .with_min_x(body.left() + 137.)
                .with_max_x(body.right() - 124.),
            p,
        );
        let reset = ui.place(
            button(body.left(), 125.),
            egui::Button::new(egui::RichText::new(tr("既定値に戻す")).color(p.text)).fill(p.bar),
        );
        if reset.clicked() {
            let defaults = Preferences::default();
            if self.draft.language != defaults.language {
                self.resume_focus = Some(reset.id);
            }
            self.draft = defaults;
            self.design = Default::default();
            self.vertical = Some(false);
        }
        if ui
            .place(
                button(body.right() - 112., 112.),
                egui::Button::new(egui::RichText::new(tr("閉じる")).color(
                    if super::theme::high_contrast() {
                        p.window
                    } else if dark {
                        Color::BLACK
                    } else {
                        Color::WHITE
                    },
                ))
                .fill(p.accent),
            )
            .clicked()
        {
            close = true;
        }
        close
    }

    fn render_section(&mut self, ui: &mut Ui, app: &Explorer, out: &mut Vec<Message>, p: Palette) {
        match self.section {
            0 => {
                heading(ui, tr("言語"));
                let language = egui::ComboBox::from_id_salt("settings-language")
                    .width(220.)
                    .selected_text(self.draft.language.name())
                    .show_ui(ui, |ui| {
                        let mut chosen = false;
                        for language in crate::language::Language::all() {
                            chosen |= ui
                                .selectable_value(
                                    &mut self.draft.language,
                                    language,
                                    language.name(),
                                )
                                .clicked();
                        }
                        if chosen {
                            // キーボードで選択した場合も、確認画面の背後に一覧を残さない。
                            ui.close();
                        }
                        chosen || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    });
                if language.inner == Some(true) {
                    self.resume_focus = Some(language.response.id);
                }
                rule(ui);
                heading(ui, tr("高速な再起動"));
                toggle(
                    ui,
                    p,
                    &mut self.draft.resident,
                    "KeepRunningInBackgroundToggle",
                    tr("閉じた後もバックグラウンドで待機する"),
                );
                ui.colored_label(p.muted,tr("タブとウィンドウを保持して次回の起動を速くします。待機中もメモリを使用します。通知領域から完全に終了できます。"));
                rule(ui);
                use crate::preferences::BackgroundRefresh::*;
                heading(ui, tr("非表示タブの自動更新"));
                let policy = &mut self.draft.refresh;
                ui.radio_value(&mut policy.mode, AlwaysUpdate, tr("常に更新する"));
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut policy.mode, WhenManyTabs, tr("タブの合計が"));
                    ui.add_enabled(
                        policy.mode == WhenManyTabs,
                        egui::DragValue::new(&mut policy.threshold).range(2..=100),
                    );
                    ui.label(tr("枚以上のときに停止する"));
                });
                ui.radio_value(&mut policy.mode, AlwaysPause, tr("常に停止する"));
                ui.colored_label(
                    p.muted,
                    tr("停止中の変更はタブを再表示したときに読み込みます。"),
                );
                rule(ui);
                heading(ui, tr("サイドバー"));
                toggle(
                    ui,
                    p,
                    &mut self.draft.toggle_blank,
                    "PaneToggleOnEmptySpaceToggle",
                    tr("余白をクリックしてサイドバーを開閉する"),
                );
                rule(ui);
                heading(ui, tr("マウス"));
                let mut history = !self.draft.mouse_parent;
                toggle(
                    ui,
                    p,
                    &mut history,
                    "MouseHistoryBackToggle",
                    tr("戻るボタンでフォルダーの履歴を戻る"),
                );
                self.draft.mouse_parent = !history;
                ui.colored_label(
                    p.muted,
                    tr("オフの場合は親フォルダーへ移動します。進むボタンは履歴を進みます。"),
                );
                rule(ui);
                heading(ui, tr("タッチパッド"));
                toggle(
                    ui,
                    p,
                    &mut self.draft.swipe,
                    "TouchpadHistorySwipeToggle",
                    tr("2本指スワイプで戻る・進む"),
                );
                ui.colored_label(p.muted,tr("Windows 11 24H2以降の高精度タッチパッドで、右にスワイプすると戻り、左にスワイプすると進みます。"));
            }
            1 => {
                appearance(ui, &mut self.draft, p);
                toggle(
                    ui,
                    p,
                    &mut self.design.border,
                    "ShowWindowBorderToggle",
                    tr("複数のウィンドウを開いたときに識別枠を表示"),
                );
                self.design.edit(ui, &mut self.picker);
            }
            2 => list_settings(ui, &mut self.draft, self.vertical.get_or_insert(false)),
            3 => {
                heading(ui, tr("ホームに表示する"));
                for (hidden, id, name) in [
                    (
                        &mut self.draft.hide_quick,
                        "QuickAccessWidgetToggle",
                        tr("クイック アクセス"),
                    ),
                    (&mut self.draft.hide_pc, "PcWidgetToggle", "PC"),
                    (
                        &mut self.draft.hide_network,
                        "NetworkPlacesWidgetToggle",
                        tr("ネットワークの場所"),
                    ),
                    (
                        &mut self.draft.hide_recent,
                        "RecentFilesWidgetToggle",
                        tr("最近使用したファイル"),
                    ),
                ] {
                    let mut show = !*hidden;
                    toggle(ui, p, &mut show, id, name);
                    *hidden = !show;
                }
                rule(ui);
                heading(ui, tr("クイック アクセス"));
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("最近使用したフォルダーの記憶数（1～10）"));
                    let mut count = self.draft.recent_folders.get();
                    if ui
                        .add(egui::DragValue::new(&mut count).range(1..=RecentFolderLimit::MAX))
                        .changed()
                    {
                        self.draft.recent_folders = RecentFolderLimit::new(count as i64);
                    }
                });
                rule(ui);
                heading(ui, tr("最近使用したファイル"));
                toggle(
                    ui,
                    p,
                    &mut self.draft.hide_windows_history,
                    "AppHistoryOnlyToggle",
                    tr("アプリ内の履歴に限定する"),
                );
            }
            4 => menu_settings(ui, &mut self.draft),
            5 => {
                self.tags.content(ui, &app.tags, out, true);
            }
            6 => guide(ui),
            7 => history(ui, p),
            _ => {
                ui.label(
                    egui::RichText::new(concat!("Fast Explorer  ", env!("CARGO_PKG_VERSION")))
                        .size(19.)
                        .strong(),
                );
                ui.colored_label(p.muted, "Rust  /  Windows 11");
                if ui.button(tr("更新履歴")).clicked() {
                    self.section = 7;
                }
                self.profile.show(ui, app);
            }
        }
    }
}

const SAVE_DRAFT: &str = "閉じる・×・Alt+F4 で全ページを保存";
const DISCARD_DRAFT: &str = "Esc・外側クリックで取消（保存済みの言語・タグを除く）";

fn save_hint(ui: &mut Ui, bounds: Rect, p: Palette) {
    if bounds.width() < 16. {
        return;
    }
    let save = tr(SAVE_DRAFT);
    let cancel = tr(DISCARD_DRAFT);
    let text = format!("{save}\n{cancel}");
    // フォントとDPIによって行の高さが変わる。実際に描く2行の中心をボタンの中心に揃える。
    let lines = [save, cancel].map(|message| {
        egui::WidgetText::from(egui::RichText::new(message).size(12.).color(p.muted)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            bounds.width(),
            egui::TextStyle::Body,
        )
    });
    let height = lines.iter().map(|line| line.size().y).sum::<f32>();
    let top = (bounds.center().y - height / 2.).max(bounds.top());
    let mut hint = child(ui, bounds.with_min_y(top), "settings-save-hint");
    for line in lines {
        hint.add(egui::Label::new(line)).on_hover_text(&text);
    }
}

fn rule(ui: &mut Ui) {
    ui.add_space(7.);
    ui.separator();
    ui.add_space(5.);
}
fn heading(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).strong().size(15.));
}
fn toggle(ui: &mut Ui, p: Palette, on: &mut bool, id: &'static str, text: &str) {
    let (r, mut b) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::click());
    // Windows の Toggle は AccessKit の Click として届く。Space と同じ経路で一度だけ反転する。
    if b.enabled() && b.clicked() {
        // 通常のマウスクリックでも直後の Space と Tab をこのスイッチから始める。
        b.request_focus();
        *on = !*on;
        b.mark_changed();
    }
    b.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, b.enabled(), *on, text));
    ui.ctx().accesskit_node_builder(b.id, |node| {
        node.set_author_id(id);
    });
    let track = rect(r.left(), r.center().y - 10., 40., 20.);
    if b.has_focus() {
        ui.painter().rect_stroke(
            track.expand(2.),
            12,
            (1., p.text),
            egui::StrokeKind::Outside,
        );
    }
    let (fill, thumb) = if *on {
        (
            p.accent,
            if ui.visuals().dark_mode {
                Color::BLACK
            } else {
                Color::WHITE
            },
        )
    } else {
        (if b.hovered() { p.hover } else { p.header }, p.muted)
    };
    ui.painter().rect_filled(track, 10, fill);
    if !*on {
        ui.painter()
            .rect_stroke(track, 10, (1., p.muted), egui::StrokeKind::Inside);
    }
    ui.painter().circle_filled(
        pos2(track.left() + if *on { 29. } else { 11. }, track.center().y),
        if b.hovered() { 6.8 } else { 6. },
        thumb,
    );
    label(ui, r.with_min_x(track.right() + 9.), text, p.text, 14.);
}

// WPF の SelectThemeColor と同じく、色を選んだ時だけライトへ切り替える。
// システムが既にライトの場合は OS への追従を維持する。
fn color_theme(current: ThemePreference, system_dark: bool) -> ThemePreference {
    if current == ThemePreference::Dark || (current == ThemePreference::System && system_dark) {
        ThemePreference::Light
    } else {
        current
    }
}

fn appearance(ui: &mut Ui, draft: &mut Preferences, p: Palette) {
    heading(ui, tr("テーマ"));
    for (value, label) in [
        (ThemePreference::System, tr("システムに合わせる")),
        (ThemePreference::Light, tr("ライト")),
        (ThemePreference::Dark, tr("ダーク")),
    ] {
        ui.radio_value(&mut draft.theme, value, label);
    }
    rule(ui);
    heading(ui, tr("テーマカラー"));
    ui.colored_label(
        p.muted,
        format!(
            "{}  ({})",
            tr("ライトテーマで使用するアクセントカラーを選択してください。"),
            draft.scheme.display_name()
        ),
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        for &scheme in crate::preferences::colors::COLORS {
            let (r, b) = ui.allocate_exact_size(vec2(40., 40.), Sense::click());
            b.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, scheme.display_name())
            });
            ui.painter().rect_filled(r, 5, scheme.main);
            ui.painter().rect_stroke(
                r,
                5,
                (
                    if b.hovered() { 2. } else { 1. },
                    Color::from_black_alpha(120),
                ),
                egui::StrokeKind::Inside,
            );
            if draft.scheme == scheme {
                ui.painter()
                    .circle_filled(r.center(), 12., Color::from_black_alpha(144));
                glyph(ui, r, '\u{e73e}', Color::WHITE, 14.);
            }
            if b.on_hover_text(scheme.display_name()).clicked() {
                let dark = ui
                    .ctx()
                    .system_theme()
                    .map_or(ui.visuals().dark_mode, |theme| theme == egui::Theme::Dark);
                draft.theme = color_theme(draft.theme, dark);
                draft.scheme = scheme;
            }
        }
    });
    rule(ui);
    toggle(
        ui,
        p,
        &mut draft.show_command,
        "CommandBarVisibleToggle",
        tr("タイトルバーにコマンド入力欄を表示"),
    );
}

fn list_settings(ui: &mut Ui, draft: &mut Preferences, vertical: &mut bool) {
    ui.collapsing(tr("操作バーのボタンをカスタマイズ"), |ui| {
        ui.weak(tr(
            "チェックを外した操作や、幅に収まらない操作は「…」に入ります。",
        ));
        let buttons = &mut draft.toolbar.0;
        let total = buttons.len();
        let mut change = None;
        for (i, (b, on)) in buttons.iter_mut().enumerate() {
            ui.push_id(*b as u8, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(i > 0, egui::Button::new("↑"))
                        .on_hover_text(tr("上へ"))
                        .clicked()
                    {
                        change = Some((i, i - 1));
                    }
                    if ui
                        .add_enabled(i + 1 < total, egui::Button::new("↓"))
                        .on_hover_text(tr("下へ"))
                        .clicked()
                    {
                        change = Some((i, i + 1));
                    }
                    let (r, _) = ui.allocate_exact_size(vec2(18., 20.), Sense::hover());
                    glyph(ui, r, b.icon(), ui.visuals().text_color(), 15.);
                    ui.checkbox(on, b.label());
                });
            });
        }
        if let Some((a, b)) = change {
            buttons.swap(a, b);
        }
        if ui.button(tr("操作バーを既定に戻す")).clicked() {
            draft.toolbar = Default::default();
        }
    });
    ui.strong(tr("詳細一覧"));
    ui.horizontal(|ui| {
        for (value, label) in [
            (Density::Compact, tr("コンパクト")),
            (Density::Standard, tr("標準")),
            (Density::Comfortable, tr("ゆったり")),
        ] {
            ui.radio_value(&mut draft.density, value, label);
        }
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut draft.horizontal_lines, tr("横罫線を表示"));
        ui.checkbox(&mut draft.vertical_lines, tr("縦罫線を表示"));
    });

    rule(ui);
    heading(ui, tr("フォルダーの並び順"));
    ui.radio_value(
        &mut draft.explorer_order,
        false,
        tr("常にフォルダーを先頭に表示（既定）"),
    );
    ui.radio_value(
        &mut draft.explorer_order,
        true,
        tr("エクスプローラーと同じ順序にする"),
    );
    ui.weak(if draft.explorer_order {
        tr("昇順ではフォルダーを先頭、降順ではファイルを先頭に表示します。")
    } else {
        tr("昇順・降順に関係なく、フォルダーを先頭に表示します。")
    });
    rule(ui);
    ui.strong(tr("選択する列"));
    ui.horizontal(|ui| {
        ui.radio_value(&mut draft.full_row, false, tr("先頭列のみ"));
        ui.radio_value(&mut draft.full_row, true, tr("行全体"));
    });
    ui.label(tr(if draft.full_row {
        "選択した行全体を強調します。項目の右クリックやダブルクリックは名前列で操作します。"
    } else {
        "名前列を強調します。サイズや日時の列からドラッグすると矩形選択できます。"
    }));
    ui.strong(tr("日時の表示形式"));
    ui.horizontal_wrapped(|ui| {
        use crate::dates::Format::*;
        for (mode, label) in [
            (App, tr("アプリ")),
            (System, tr("システム")),
            (Universal, tr("汎用（秒付き）")),
        ] {
            ui.radio_value(&mut draft.dates, mode, label);
        }
    });
    ui.add(
        egui::Label::new(crate::language::fill(
            "例　{0}",
            crate::dates::Clock::new(draft.dates).example(),
        ))
        .wrap(),
    );
    ui.strong(tr("タブの配置"));
    ui.horizontal_wrapped(|ui| {
        ui.radio_value(vertical, false, tr("横タブ"));
        ui.radio_value(vertical, true, tr("縦タブ"));
    });
    ui.checkbox(
        &mut draft.after_selected,
        tr("新規タブを選択中のタブの直後に追加"),
    );
}

fn menu_settings(ui: &mut Ui, draft: &mut Preferences) {
    use crate::preferences::menu::Item;
    let mut classic = !draft.hide_legacy;
    if ui
        .checkbox(&mut classic, tr("従来のWindowsメニューを表示"))
        .changed()
    {
        draft.hide_legacy = !classic;
    }
    ui.separator();
    ui.strong(tr("よく使う操作"));
    ui.label(tr("右クリックした場所で使える操作だけを表示します。"));
    egui::ComboBox::from_id_salt("add-menu")
        .selected_text(tr("操作を選択…"))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(240.0)
        .show_ui(ui, |ui| {
            for &item in Item::ALL {
                let mut selected = draft.menu.items().any(|i| i == item);
                if ui.checkbox(&mut selected, item.title()).changed() {
                    draft.menu.select(item, selected);
                }
            }
        });
    let current = draft.menu;
    for (index, item) in current.items().enumerate() {
        ui.horizontal(|ui| {
            ui.add_sized([210.0, 26.0], egui::Label::new(item.title()));
            if ui
                .add_enabled(index > 0, egui::Button::new(tr("上へ")))
                .clicked()
            {
                draft.menu.move_up(index);
            }
            if ui
                .add_enabled(
                    index + 1 < current.items().count(),
                    egui::Button::new(tr("下へ")),
                )
                .clicked()
            {
                draft.menu.move_up(index + 1);
            }
            if ui.button(tr("外す")).clicked() {
                draft.menu.remove(index);
            }
        });
    }
}

// 見出しと箇条書きは設定画面でも使う。補足の段落やリンクは GitHub だけに表示する。
// ビルド時に埋め込むので、起動時に Markdown ファイルを探す必要はない。
const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

fn history(ui: &mut Ui, p: Palette) {
    let mut first = true;
    for line in CHANGELOG.lines() {
        if let Some(release) = line.strip_prefix("## ") {
            if !first {
                rule(ui);
            }
            first = false;
            let (version, date) = release.split_once(" — ").unwrap_or((release, ""));
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(version)
                        .size(20.)
                        .strong()
                        .color(p.accent),
                );
                ui.colored_label(p.muted, date);
            });
        } else if let Some(title) = line.strip_prefix("### ") {
            ui.add_space(5.);
            heading(ui, tr(title));
        } else if let Some(note) = line.strip_prefix("- ") {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.colored_label(p.accent, "•");
                ui.add(egui::Label::new(tr(note)).wrap());
            });
        }
    }
    ui.add_space(6.);
}

fn guide(ui: &mut Ui) {
    crate::app::commands::guide(ui);
    ui.separator();
    // キー表記を翻訳文と分けると、長い言語でも操作ごとに折り返せる。
    let keys = |ui: &mut Ui, key: &str, label: &str| {
        ui.label(format!("{key}    {}", tr(label)));
    };
    ui.strong(tr("タブと移動"));
    keys(ui, "Ctrl+T", "新しいタブ");
    keys(ui, "Ctrl+W", "タブを閉じる");
    ui.label(tr("閉じたタブを開き直す\tCtrl+Shift+T"));
    keys(ui, "Ctrl+Tab", "次のタブ");
    keys(ui, "Ctrl+L", "パスを編集");
    keys(ui, "Alt+↑", "上位フォルダー");
    keys(ui, "F5", "更新");
    ui.label(tr(
        "タブの右クリックでロック・複製。縦タブでは上下キーで選択。",
    ));
    ui.strong(tr("一覧"));
    ui.label(tr("名前の先頭を入力して検索。"));
    keys(ui, "Ctrl+F", "絞り込み");
    keys(ui, "Esc", "絞り込みを解除");
    keys(ui, "F2", "名前の変更");
    keys(ui, "Ctrl+K", "タグの割り当てを編集");
    ui.label(tr(
        "WPF版のタグ編集はCtrl+Tです。Rust版ではCtrl+Tで新しいタブを開きます。",
    ));
    ui.label(tr("サイドメニューのタグは左クリックで現在のタブに表示、中クリックで新しいタブに表示、右クリックで管理します。"));
    keys(ui, "Ctrl+N", "新しいフォルダー");
    keys(ui, "Delete", "ごみ箱に移動");
    keys(ui, "Shift+Delete", "完全削除");
    keys(ui, "Ctrl+Z", "ファイル操作を元に戻す");
    keys(ui, "Ctrl+Y", "やり直し");
    keys(ui, &format!("Ctrl+{}", tr("ホイール")), "拡大・縮小");
    keys(ui, "Ctrl+0", "標準倍率に戻す");
    ui.label(tr("名前列からドラッグで転送。"));
    keys(ui, "Ctrl", "コピー");
    keys(ui, "Shift", "移動");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_hint_is_centered_between_buttons_at_each_dpi() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        let mut dialog = Dialog::new(app.preferences, Default::default());
        for scale in [1., 1.25, 1.5, 2.] {
            ctx.set_pixels_per_point(scale);
            for width in [780., 1220.] {
                let screen = rect(0., 0., width, 950.);
                for pass in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| {
                            apply_theme(ui, &app);
                            dialog.show(ui, &mut app, &mut Vec::new());
                        },
                    );
                    output.textures_delta.clear();
                    if pass < 2 {
                        continue;
                    }
                    let line = |prefix: &str| {
                        output
                            .shapes
                            .iter()
                            .find_map(|s| match &s.shape {
                                egui::Shape::Text(t) if t.galley.text().starts_with(prefix) => {
                                    Some(Rect::from_min_size(t.pos, t.galley.size()))
                                }
                                _ => None,
                            })
                            .unwrap_or_else(|| panic!("{scale} {width} {prefix}"))
                    };
                    let footer = line("既定値に戻す").center().y;
                    let a = line("閉じる・");
                    let b = line("Esc・");
                    assert!(
                        (a.union(b).center().y - footer).abs() <= 1.,
                        "{scale} {width} {a:?} {b:?} {footer}"
                    );
                    assert_eq!(a.left(), b.left());
                    assert!(a.bottom() <= b.top() + 1.);
                }
            }
        }
    }

    #[test]
    fn color_choice_preserves_system_tracking_when_already_light() {
        use ThemePreference::{Dark, Light, System};
        assert_eq!(color_theme(Dark, false), Light);
        assert_eq!(color_theme(System, true), Light);
        assert_eq!(color_theme(System, false), System);
        assert_eq!(color_theme(Light, true), Light);
    }

    #[test]
    fn explicit_close_saves_all_pages_but_escape_and_backdrop_discard_changes() {
        let screen = rect(0., 0., 960., 620.);
        let bounds = placement(screen, None);
        let corner = bounds.right_top() + vec2(-24., 22.);
        let footer = bounds.right_bottom() - vec2(80., 29.);
        let outside = pos2(5., screen.center().y);
        for (how, point, dirty, save) in [
            ("×", Some(corner), true, true),
            ("閉じる", Some(footer), true, true),
            ("変更なし", Some(footer), false, false),
            ("画面外", Some(outside), true, false),
            ("Esc", None, true, false),
            ("Alt+F4", None, true, true),
        ] {
            let ctx = egui::Context::default();
            let mut app = Explorer::create(None);
            let mut dialog = Dialog::new(app.preferences, app.background.design());
            if dirty {
                dialog.draft.resident = !app.preferences.resident;
                dialog.draft.show_command = !app.preferences.show_command;
                dialog.draft.hide_recent = !app.preferences.hide_recent;
            }
            dialog.section = 2;
            let mut messages = Vec::new();
            let mut closed = false;
            for frame in 0..4 {
                let mut input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                if let Some(pos) = point {
                    input.events.push(egui::Event::PointerMoved(pos));
                    if frame >= 2 {
                        input.events.push(egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: frame == 2,
                            modifiers: Default::default(),
                        });
                    }
                } else if frame == 3 {
                    if how == "Alt+F4" {
                        input
                            .viewports
                            .get_mut(&input.viewport_id)
                            .unwrap()
                            .events
                            .push(egui::ViewportEvent::Close);
                    } else {
                        input.events.push(egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Default::default(),
                        });
                    }
                }
                ctx.run_ui(input, |ui| {
                    closed |= dialog.show(ui, &mut app, &mut messages);
                })
                .textures_delta
                .clear();
            }
            assert!(closed, "{how}");
            if save {
                assert!(
                    matches!(messages.as_slice(), [Message::Preferences(p, _)] if p == &dialog.draft),
                    "{how}"
                );
            } else {
                assert!(messages.is_empty(), "{how}");
            }
        }
    }

    #[test]
    fn layout_is_applied_only_on_explicit_close() {
        for save in [false, true] {
            let ctx = egui::Context::default();
            let mut app = Explorer::create(None);
            let mut dialog = Dialog::new(app.preferences, app.background.design());
            let changed = !app.vertical;
            dialog.vertical = Some(changed);
            dialog.section = 2;
            let mut out = Vec::new();
            let mut closed = false;
            for frame in 0..3 {
                let mut input = egui::RawInput {
                    screen_rect: Some(rect(0., 0., 960., 620.)),
                    ..Default::default()
                };
                if frame == 2 {
                    if save {
                        input
                            .viewports
                            .get_mut(&input.viewport_id)
                            .unwrap()
                            .events
                            .push(egui::ViewportEvent::Close);
                    } else {
                        input.events.push(egui::Event::Key {
                            key: egui::Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Default::default(),
                        });
                    }
                }
                ctx.run_ui(input, |ui| {
                    closed |= dialog.show(ui, &mut app, &mut out);
                })
                .textures_delta
                .clear();
            }
            assert!(closed);
            if save {
                assert!(matches!(out.as_slice(),[Message::Vertical(v)] if *v==changed));
            } else {
                assert!(out.is_empty());
            }
        }
    }

    #[test]
    fn quick_drag_updates_both_position_and_size() {
        let screen = rect(0., 0., 1160., 760.);
        let bounds = placement(screen, Some([-45, 5, 870, 560]));
        let press = |x, y, pressed| egui::Event::PointerButton {
            button: egui::PointerButton::Primary,
            pressed,
            pos: pos2(x, y),
            modifiers: Default::default(),
        };
        let mut gesture = None;
        let moved = drag_bounds(
            &mut gesture,
            screen,
            bounds,
            &[press(530., 130., true), press(605., 155., false)],
        );
        assert_eq!(moved, Some([30, 30, 870, 560]));
        assert!(gesture.is_none());
        let resized = drag_bounds(
            &mut gesture,
            screen,
            bounds,
            &[press(959., 655., true), press(1102., 725., false)],
        );
        assert_eq!(placement(screen, resized).size(), vec2(1013., 630.));
        assert!(gesture.is_none());
        assert!(
            drag_bounds(
                &mut gesture,
                screen,
                bounds,
                &[press(600., 340., true), press(605., 155., false)]
            )
            .is_none()
        );
    }

    #[test]
    fn saved_position_is_relative_to_parent_and_clamped_when_it_shrinks() {
        let screen = rect(0., 0., 1600., 900.);
        let saved = Some([-260, 95, 800, 520]);
        assert_eq!(placement(screen, saved), rect(140., 285., 800., 520.));
        let small = rect(50., 30., 770., 440.);
        for bounds in [saved, Some([i32::MAX, i32::MIN, 100, 50000]), None] {
            let area = placement(small, bounds);
            assert!(small.shrink(7.).contains_rect(area));
            assert_eq!(placement(small, Some(remember(small, area))), area);
        }
        assert_eq!(placement(small, None).center(), small.center());
    }

    #[test]
    fn radio_outlines_fit_inside_the_settings_clip_at_each_dpi() {
        let mut app = Explorer::create(None);
        let mut dialog = Dialog::new(app.preferences, Default::default());
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            // 「全般」「外観」「一覧とタブ」のラジオボタン。背景画像の配置も含む。
            // 一覧とタブでは密度3、並び順2、選択範囲2、日時3、タブ配置2を検査。
            for (section, expected) in [(0, 3), (1, 9), (2, 12)] {
                dialog.section = section;
                let mut input = egui::RawInput {
                    screen_rect: Some(rect(0., 0., 1240., 980.)),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&input.viewport_id)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                // モーダルの初回はサイズ計測なので、次のフレームで描画結果を確認する。
                let mut draw = |ui: &mut Ui| {
                    apply_theme(ui, &app);
                    dialog.show(ui, &mut app, &mut Vec::new());
                };
                ctx.run_ui(input.clone(), &mut draw).textures_delta.clear();
                let mut output = ctx.run_ui(input, draw);
                output.textures_delta.clear();
                let radius = ctx.global_style().spacing.icon_width * 0.5;
                let mut count = 0;
                for shape in &output.shapes {
                    if let egui::Shape::Circle(circle) = &shape.shape
                        && !circle.stroke.is_empty()
                        && (circle.radius - radius).abs() < 0.01
                    {
                        count += 1;
                        let left = circle.visual_bounding_rect().left();
                        assert!(
                            left >= shape.clip_rect.left(),
                            "section={section}, scale={scale}, left={left}, clip={:?}",
                            shape.clip_rect
                        );
                    }
                }
                assert_eq!(count, expected, "section={section}, scale={scale}");
            }
        }
    }

    #[test]
    fn history_starts_with_package_version_and_has_all_translations() {
        // 番号だけを上げて前の版の説明をそのまま表示する事故を防ぐ。
        let latest = CHANGELOG
            .lines()
            .find_map(|line| line.strip_prefix("## "))
            .and_then(|release| release.split_once(" — "))
            .expect("更新履歴の見出しは「## バージョン — YYYY-MM-DD」");
        assert_eq!(latest.0, env!("CARGO_PKG_VERSION"));
        let previous = crate::language::current();
        for language in crate::language::Language::all().skip(1) {
            language.activate();
            for line in CHANGELOG.lines() {
                if let Some(key) = line
                    .strip_prefix("### ")
                    .or_else(|| line.strip_prefix("- "))
                {
                    assert_ne!(tr(key), key, "{} の翻訳がありません", language.code());
                }
            }
        }
        previous.activate();
    }

    #[test]
    fn history_text_can_be_selected_and_copied_over_the_file_list() {
        use egui::Event;
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        app.tabs[0].history.visit("テスト".into());
        app.options = Some(Dialog {
            section: 7,
            ..Dialog::new(app.preferences, app.background.design())
        });
        let mut screen = Screen::default();
        let mut draw = |events| {
            let mut input = egui::RawInput {
                screen_rect: Some(rect(0., 0., 1240., 760.)),
                events,
                ..Default::default()
            };
            app.options
                .as_mut()
                .unwrap()
                .prepare_input(&ctx, &mut input);
            let mut output = ctx.run_ui(input, |ui| {
                assert!(screen.draw(ui, &mut app).is_empty());
            });
            output.textures_delta.clear();
            output
        };
        // フォントや履歴の内容が変わっても、実際に描画された本文の位置を使う。
        draw(vec![]);
        let frame = draw(vec![]);
        let note = CHANGELOG
            .lines()
            .find_map(|line| line.strip_prefix("- "))
            .unwrap();
        let text = frame
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == note => Some(t),
                _ => None,
            })
            .unwrap();
        let line = text.galley.rows[0].rect().translate(text.pos.to_vec2());
        let from = line.left_center() + vec2(line.width() * 0.2, 0.);
        let to = line.left_center() + vec2(line.width() * 0.7, 0.);
        // 空の選択でもラベル全体がコピーされるため、行の途中の文字列と照合する。
        let range = egui::text::CCursorRange::two(
            text.galley.cursor_from_pos(from - text.pos),
            text.galley.cursor_from_pos(to - text.pos),
        );
        let expected = range.slice_str(note);
        assert!(!expected.is_empty() && expected != note);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for fast in [true, false] {
            let mut events = vec![Event::PointerMoved(from), button(from, true)];
            let drag = vec![Event::PointerMoved(to), button(to, false)];
            if fast {
                // 高速なドラッグでは、押下・移動・解放が同じフレームに届く。
                events.extend(drag);
                draw(events);
                draw(vec![]);
            } else {
                draw(events);
                draw(drag);
            }
            // OSのクリップボードには書き込まず、egui の出力だけを検証する。
            let copy = draw(vec![Event::Copy]);
            assert!(
                copy.platform_output.commands.iter().any(|cmd| {
                    matches!(cmd, egui::OutputCommand::CopyText(s) if s == expected)
                }),
                "fast={fast}"
            );
        }
    }

    #[test]
    fn all_languages_render_settings_guide_and_history_without_saving() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        let first_topic = CHANGELOG
            .lines()
            .find_map(|line| line.strip_prefix("### "))
            .expect("更新履歴の項目");
        for language in crate::language::Language::all() {
            app.preferences.language = language;
            app.display_language = language;
            let mut dialog = Dialog::new(app.preferences, Default::default());
            let mut out = Vec::new();
            for (page, key) in [
                (0, "言語"),
                (1, "テーマ"),
                (2, "詳細一覧"),
                (3, "ホームに表示する"),
                (4, "よく使う操作"),
                (5, "＋ 新しいタグ"),
                (6, "コマンド（/ で入力）"),
                (7, first_topic),
                (8, concat!("Fast Explorer  ", env!("CARGO_PKG_VERSION"))),
            ] {
                dialog.section = page;
                for frame in 0..2 {
                    let input = egui::RawInput {
                        screen_rect: Some(rect(0., 0., 970., 620.)),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        apply_theme(ui, &app);
                        dialog.show(ui, &mut app, &mut out);
                    });
                    output.textures_delta.clear();
                    if frame != 0 {
                        if page == 6 {
                            let left = |label| {
                                output
                                    .shapes
                                    .iter()
                                    .find_map(|shape| match &shape.shape {
                                        egui::Shape::Text(t) if t.galley.text() == tr(label) => {
                                            Some(t.pos.x)
                                        }
                                        _ => None,
                                    })
                                    .expect("コマンド説明")
                            };
                            assert_eq!(
                                left("エクスプローラーでファイルやフォルダーを開く"),
                                left("フォルダーへ移動"),
                                "{}",
                                language.code()
                            );
                        }
                        let visible = |key: &str| {
                            output.shapes.iter().any(|s| {
                                matches!(
                                    &s.shape, egui::Shape::Text(t) if t.galley.text() == tr(key)
                                )
                            })
                        };
                        for key in ["全般", key, "閉じる"] {
                            assert!(visible(key), "{} {key}", language.code());
                        }
                        if page == 7 {
                            assert!(visible(env!("CARGO_PKG_VERSION")));
                        }
                    }
                }
            }
            assert!(out.is_empty());
        }
        crate::language::Language::default().activate();
    }
}
