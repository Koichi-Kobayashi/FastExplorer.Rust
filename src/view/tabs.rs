//! 横タブと縦タブは同じタブID、選択履歴、ファイルのドロップ先を使う。
use super::*;
use crate::app::{TabUnit, groups::GroupAction};

mod drag;
#[cfg(test)]
mod local_detach;
mod titles;

#[derive(Default)]
pub struct Strip {
    was_vertical: bool,
    titles: titles::Titles,
    pub(super) split: bool,
    pub(super) areas: Vec<(usize, Rect)>,
    active: Option<(u64, bool)>,
    pub(super) focused: bool,
    // 画面外の見出しも移動先に含め、折りたたんだグループのメンバーは除く。
    rows: Vec<(TabUnit, Rect, Id)>,
    focus: Option<TabUnit>,
    keyboard_focus: Option<Id>,
    reveal_focus: bool,
    headers: Vec<(usize, Rect)>,
    zone: Option<Rect>,
    side: Option<Rect>,
    append: Option<Rect>,
    max_scroll: f32,
    show_tail: Option<u64>,
    drag: Option<(TabUnit, egui::Pos2)>,
    last_click: Option<(u64, egui::Pos2, Instant)>,
    outside: Option<(TabUnit, egui::Pos2, bool)>,
}

impl Screen {
    pub(crate) fn vertical_tabs_at(&self, pos: egui::Pos2) -> bool {
        self.tabs.side.is_some_and(|strip| strip.contains(pos))
    }

    #[cfg(test)]
    pub(crate) fn tab_rect(&self, index: usize) -> Rect {
        self.tabs.areas.iter().find(|(i, _)| *i == index).unwrap().1
    }

    pub(crate) fn tab_slot(&self, app: &Explorer, pos: egui::Pos2) -> Option<crate::app::TabSlot> {
        if self.tabs.append.is_some_and(|area| area.contains(pos)) {
            return Some(crate::app::TabSlot {
                index: app.tabs.len(),
                group: None,
            });
        }
        self.tabs.zone.filter(|zone| zone.contains(pos))?;
        let axis = |p: egui::Pos2| if app.vertical { p.y } else { p.x };
        // WPFのPaneTabDropと同じく、余白では一番近い見出しを基準にする。
        // 画面外の見出しや折りたたんだグループのメンバーは対象外。
        let nearest = self
            .tabs
            .areas
            .iter()
            .filter(|(_, area)| area.is_positive())
            .min_by(|(_, a), (_, b)| {
                let distance = |r: &Rect| (axis(r.center()) - axis(pos)).abs();
                distance(a).total_cmp(&distance(b))
            });
        let Some(&(index, area)) = nearest else {
            return Some(crate::app::TabSlot {
                index: app.tabs.len(),
                group: None,
            });
        };
        Some(crate::app::TabSlot {
            index: index + usize::from(axis(pos) > axis(area.center())),
            group: app.tabs.get(index)?.group,
        })
    }

    pub(crate) fn dragging_tab(&self, press: Option<egui::Pos2>) -> bool {
        match press {
            Some(pos) => self.tabs.target(pos).is_some(),
            None => self.tabs.drag.is_some(),
        }
    }

    pub fn transfer_tabs(
        &self,
        ui: &Ui,
        from: &mut Explorer,
        target: &Screen,
        to: &mut Explorer,
        divider: Rect,
    ) -> bool {
        let Some((unit, pos, released)) = self.tabs.outside else {
            return false;
        };
        let strip = &target.tabs;
        if divider.contains(pos) {
            // 横タブだけが分割線を移動先として使える。ファイルやグループは対象外。
            return drag::splitter(ui, from, to, unit, divider, released);
        }
        let append = strip.append.is_some_and(|area| area.contains(pos));
        let Some(zone) = strip.zone.filter(|r| append || r.contains(pos)) else {
            return false;
        };
        if append && matches!(unit, TabUnit::Group(_)) {
            return false;
        }
        if !released {
            strip.edge_scroll(ui, to, pos);
        }
        let hit = strip.target(pos);
        let anchor = if let Some((idx, area)) = hit {
            let Some(tab) = to.tabs.get(idx) else {
                return false;
            };
            let after = trailing(area, pos, to.vertical);
            if after
                && !tab.locked
                && let TabUnit::Single(id) = unit
                && from.tabs.iter().any(|item| item.id == id && item.locked)
            {
                return false;
            }
            if !released {
                indicator(
                    ui,
                    area,
                    after,
                    to.vertical,
                    ui.visuals().selection.stroke.color,
                );
            }
            Some((tab.id, after))
        } else {
            if !released && append {
                indicator(ui, zone, true, true, ui.visuals().selection.stroke.color);
            } else if !released {
                ui.painter().rect_stroke(
                    zone.shrink(1.0),
                    4,
                    (2.0, ui.visuals().selection.stroke.color),
                    egui::StrokeKind::Inside,
                );
            }
            None
        };
        released && from.move_to(unit, to, anchor)
    }
}

fn trailing(area: Rect, pos: egui::Pos2, vertical: bool) -> bool {
    if vertical {
        pos.y >= area.center().y
    } else {
        pos.x >= area.center().x
    }
}

fn indicator(ui: &Ui, area: Rect, after: bool, vertical: bool, color: Color) {
    let line = if vertical {
        rect(
            area.left(),
            if after {
                area.bottom() - 2.0
            } else {
                area.top()
            },
            area.width(),
            2.0,
        )
    } else {
        rect(
            if after {
                area.right() - 2.0
            } else {
                area.left()
            },
            area.top(),
            2.0,
            area.height(),
        )
    };
    ui.painter().rect_filled(line, 1, color);
}

impl Strip {
    fn target(&self, pos: egui::Pos2) -> Option<(usize, Rect)> {
        self.headers
            .iter()
            .chain(&self.areas)
            .copied()
            .find(|(_, area)| area.contains(pos))
    }

    // 見出し上では横は左右、縦は上下で移動する。一覧を押したら行移動へ戻す。
    pub(super) fn handle(&mut self, event: &egui::Event, out: &mut Vec<Message>) -> bool {
        match event {
            egui::Event::PointerButton {
                pos,
                pressed: true,
                button,
                ..
            } => {
                self.focus = self
                    .rows
                    .iter()
                    .find(|(_, r, _)| r.contains(*pos))
                    .map(|(unit, _, _)| *unit);
                self.focused = *button == egui::PointerButton::Primary && self.focus.is_some();
                self.reveal_focus = false;
            }
            egui::Event::WindowFocused(false) => self.focused = false,
            egui::Event::Key {
                key: egui::Key::Tab,
                pressed: true,
                modifiers,
                ..
            } if !modifiers.ctrl => self.focused = false,
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } if self.focused && modifiers.is_none() => {
                let Some(i) = self
                    .rows
                    .iter()
                    .position(|(row, _, _)| Some(*row) == self.focus)
                else {
                    self.focused = false;
                    return false;
                };
                if matches!(key, egui::Key::Space | egui::Key::Enter) {
                    let message = match self.rows[i].0 {
                        TabUnit::Group(id) => Some(Message::Group(GroupAction::Toggle(id))),
                        TabUnit::Single(id) if !self.was_vertical => Some(Message::FocusTab(id)),
                        _ => None,
                    };
                    if let Some(message) = message {
                        if !matches!(event, egui::Event::Key { repeat: true, .. }) {
                            out.push(message);
                        }
                        return true;
                    }
                }
                let count = self.rows.len();
                let next = match key {
                    egui::Key::ArrowUp if self.was_vertical => i.saturating_sub(1),
                    egui::Key::ArrowDown if self.was_vertical => (i + 1).min(count - 1),
                    egui::Key::ArrowLeft if !self.was_vertical => (i + count - 1) % count,
                    egui::Key::ArrowRight if !self.was_vertical => (i + 1) % count,
                    egui::Key::Home if !self.was_vertical => 0,
                    egui::Key::End if !self.was_vertical => count - 1,
                    egui::Key::Enter | egui::Key::Escape => {
                        self.focused = false;
                        return true;
                    }
                    _ => return false,
                };
                let target = self.rows[next].0;
                self.focus = Some(target);
                self.reveal_focus = true;
                if let TabUnit::Single(id) = target {
                    out.push(Message::FocusTab(id));
                }
                return true;
            }
            _ => {}
        }
        false
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        app: &mut Explorer,
        p: Palette,
        bar: Rect,
        side: Option<Rect>,
        out: &mut Vec<Message>,
    ) {
        self.areas.clear();
        self.headers.clear();
        self.rows.clear();
        self.outside = None;
        self.append = None;
        self.max_scroll = 0.;
        self.side = side.map(|r| r.intersect(ui.clip_rect()));
        self.zone = Some(
            side.map_or_else(
                || bar.with_max_x(bar.right() - 44.0),
                |r| r.with_min_y(r.top() + TABS),
            )
            .intersect(ui.clip_rect()),
        );
        let selected = (app.tabs[app.active].id, app.vertical);
        let reveal = self.active != Some(selected);
        self.active = Some(selected);
        if reveal && self.focused && !self.reveal_focus {
            self.focus = Some(TabUnit::Single(selected.0));
        }
        if self.was_vertical != app.vertical || app.edit.is_some() || !ui.is_enabled() {
            self.focused = false;
        }
        if !app.vertical && self.was_vertical {
            self.was_vertical = false;
            self.titles = Default::default();
        }
        let button = |x| rect(x, bar.top() + 4.0, 32.0, 32.0);
        let left = bar.left() + 6.0;
        let scroll = if let Some(side) = side {
            label(
                ui,
                side.shrink2(vec2(16.0, 0.0)).with_max_y(side.top() + TABS),
                tr("タブ"),
                p.text,
                14.0,
            );
            // ナビゲーションとの境界に余白を取り、タブとグループ見出しをまとめて揃える。
            let area = side
                .with_min_y(side.top() + TABS)
                .with_min_x(side.left() + 6.);
            // 横バーをタブの外に置き、タブ間の移動・別ペインへのドロップからも除く。
            let area = self.titles.reserve(ui, area);
            // WPFのSideTabStripと同じく、追加ボタンと末尾用の余白は一覧の外に固定する。
            // 短い一覧ではコンテンツの直後まで詰め、ドラッグの有無で位置を変えない。
            let footer = (area.height() * 0.5).clamp(0., 63.);
            let mut sub = child(ui, area, "vertical-tabs");
            accessibility::tabs(&sub, true);
            let restore = app.tab_scroll > 0.0 && reveal && !self.was_vertical;
            self.was_vertical = true;
            let scroll = ScrollArea::vertical()
                .id_salt("tab-column")
                .max_height((area.height() - footer).max(0.))
                .vertical_scroll_offset(app.tab_scroll)
                .animated(false)
                .show(&mut sub, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let width = ui.available_width();
                    for idx in 0..app.tabs.len() {
                        if !show_member(self, ui, app, p, idx, vec2(width, 34.0), out) {
                            continue;
                        }
                        let (_, r) = ui.allocate_space(vec2(width, 34.0));
                        self.item(ui, app, p, idx, (r, reveal && !restore), out);
                    }
                });
            // eguiのinner_rectはauto_shrink適用前の領域。短い一覧では実際の
            // コンテンツの下端を用いないと、追加ボタンがペインの最下部へ離れてしまう。
            let bottom = (scroll.inner_rect.top() + scroll.content_size.y)
                .min(scroll.inner_rect.bottom())
                .min(area.bottom());
            let bounds = rect(area.left(), bottom + 12., area.width(), 35.).intersect(area);
            self.append = self.zone.map(|r| {
                r.with_min_y(bounds.bottom())
                    .with_max_y(area.bottom().min(r.bottom()))
            });
            self.zone = self.zone.map(|r| r.with_max_y(bottom.min(r.bottom())));
            if bounds.is_positive() {
                let ui = &mut sub;
                let add = hit(
                    ui,
                    bounds,
                    ui.scope_id().with("add-vertical"),
                    tr("新しいタブ"),
                );
                if add.hovered() {
                    ui.painter().rect_filled(bounds.shrink(2.0), 6, p.hover);
                }
                glyph(
                    ui,
                    rect(bounds.left() + 6.0, bounds.top(), 24.0, bounds.height()),
                    '\u{e710}',
                    p.text,
                    14.0,
                );
                label(
                    ui,
                    bounds.with_min_x(bounds.left() + 35.0),
                    tr("新しいタブ"),
                    p.text,
                    14.0,
                );
                add_button(add.on_hover_text(tr("新しいタブ（Ctrl+T）")), out);
            }
            if !self.titles.finish(ui) || !restore {
                app.tab_scroll = scroll.state.clamped_offset().y;
            }
            self.max_scroll = (scroll.content_size.y - scroll.inner_rect.height()).max(0.);
            if self
                .show_tail
                .take()
                .is_some_and(|id| app.tabs.last().is_some_and(|tab| tab.id == id))
            {
                app.tab_scroll = self.max_scroll;
                ui.ctx().request_repaint();
            }
            if let Some(blank) = self.append.filter(Rect::is_positive)
                && ui.is_enabled()
                && app.edit.is_none()
                && ui
                    .interact(blank, ui.scope_id().with("tab-strip-blank"), Sense::click())
                    .secondary_clicked()
            {
                out.push(Message::TabStripMenu);
            }
            scroll
        } else {
            let available = (bar.width() - 54.0).max(0.0);
            let width =
                (available / (app.tabs.len() + app.groups.len()) as f32).clamp(110.0, 226.0);
            let mut sub = child(ui, rect(left, bar.top(), available, bar.height()), "tabs");
            accessibility::tabs(&sub, false);
            let scroll = ScrollArea::horizontal()
                .id_salt("tab-strip")
                .animated(false)
                .show(&mut sub, |ui| {
                    ui.horizontal(|ui| {
                        for idx in 0..app.tabs.len() {
                            if !show_member(self, ui, app, p, idx, vec2(width, TABS - 3.0), out) {
                                continue;
                            }
                            let (_, r) = ui.allocate_space(vec2(width, TABS - 3.0));
                            self.item(ui, app, p, idx, (r, reveal), out);
                        }
                    });
                });
            let add = button(
                (left + width * (app.tabs.len() + app.groups.len()) as f32 + 3.0)
                    .min(bar.right() - 42.0),
            );
            add_button(
                tool_response(ui, p, add, '\u{e710}', tr("新しいタブ（Ctrl+T）"), true),
                out,
            );
            scroll
        };
        // 並べ替えやファイルのドロップは生の座標を使うため、egui が処理する
        // スクロールバーの操作領域を、重なるタブとグループ見出しから除く。
        let axis = usize::from(app.vertical);
        if let Some(track) = scroll::track(ui, &scroll, axis) {
            let edge = 1 - axis;
            for (_, rect) in self.areas.iter_mut().chain(&mut self.headers) {
                rect.max[edge] = rect.max[edge].min(track.rect.min[edge]);
            }
            for (_, rect, _) in &mut self.rows {
                rect.max[edge] = rect.max[edge].min(track.rect.min[edge]);
            }
        }
        // Tab / Shift+Tab でフォーカスした実際のボタンも拾う。閉じるボタンは除く。
        let keyboard = ui.memory(|m| m.focused());
        if self.keyboard_focus != keyboard
            && let Some(id) = keyboard
            && ui.is_enabled()
            && app.edit.is_none()
        {
            self.focus = self.rows.iter().find(|row| row.2 == id).map(|row| row.0);
            self.focused = self.focus.is_some();
        }
        self.keyboard_focus = keyboard;
        if self.focused && !self.rows.iter().any(|row| Some(row.0) == self.focus) {
            self.focus = app.tabs[app.active]
                .group
                .filter(|id| app.groups.get(id).is_some_and(|g| !g.expanded))
                .map(TabUnit::Group)
                .or(Some(TabUnit::Single(selected.0)));
        }
        self.reveal_focus = false;
        self.reorder(ui, app, p, out);
        if self.drag.is_some()
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            self.edge_scroll(ui, app, pos);
        }
    }

    // 押した位置がタブのときだけ並べ替えを開始し、ファイルのドロップとは区別する。
    fn reorder(&mut self, ui: &Ui, app: &Explorer, p: Palette, out: &mut Vec<Message>) {
        if app.edit.is_some() || !ui.is_enabled() {
            self.drag = None;
            return;
        }
        let mut guide = None;
        ui.input(|i| {
            let mut release = None;
            for event in &i.events {
                match event {
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        ..
                    } => {
                        if *pressed {
                            release = None;
                            self.drag = self.target(*pos).and_then(|(idx, _)| {
                                let tab = &app.tabs[idx];
                                let unit = if self.headers.iter().any(|(_, r)| r.contains(*pos)) {
                                    TabUnit::Group(tab.group?)
                                } else {
                                    TabUnit::Single(tab.id)
                                };
                                Some((unit, *pos))
                            });
                        } else {
                            release = Some(*pos);
                        }
                    }
                    egui::Event::WindowFocused(false)
                    | egui::Event::Key {
                        key: egui::Key::Escape,
                        pressed: true,
                        ..
                    } => self.drag = None,
                    _ => {}
                }
            }
            let Some((unit, start)) = self.drag else {
                return;
            };
            if release.is_some() || !i.pointer.primary_down() {
                self.drag = None;
            }
            let Some(pos) = release.or_else(|| i.pointer.interact_pos()) else {
                return;
            };
            if start.distance(pos) < 6.0 {
                return;
            }
            // ペインの端を越えても、アプリ内なら並べ替えや反対ペインへの移動を優先。
            if release.is_some() && outside_client(i.viewport_rect(), pos) {
                if let TabUnit::Single(id) = unit
                    && app.detachable(id).is_some()
                    && let Some(point) = drop_point(i, pos)
                {
                    out.push(Message::DetachTab(id, point));
                }
                return;
            }
            if app.vertical && self.append.is_some_and(|r| r.contains(pos)) {
                if let TabUnit::Single(id) = unit
                    && !app.busy
                    && let Some(last) = app.tabs.last()
                    && app
                        .tabs
                        .iter()
                        .any(|t| t.id == id && !t.locked && (id != last.id || t.group.is_some()))
                {
                    if release.is_some() {
                        out.push(Message::AppendTab(id, last.id));
                        self.show_tail = Some(id);
                    } else {
                        guide = self.zone.map(|zone| (zone, true));
                    }
                }
                return;
            }
            let Some((to, area)) = self.target(pos) else {
                if self.split {
                    self.outside = Some((unit, pos, release.is_some()));
                }
                return;
            };
            let target = &app.tabs[to];
            let (message, after) = match unit {
                TabUnit::Single(id) => {
                    let Some(from) = app.tabs.iter().position(|t| t.id == id) else {
                        return;
                    };
                    if from == to || app.tabs[from].locked != target.locked {
                        return;
                    }
                    (Message::MoveTab(id, target.id), from < to)
                }
                TabUnit::Group(id) => {
                    if target.group == Some(id) || (target.locked && target.group.is_none()) {
                        return;
                    }
                    let after = trailing(area, pos, app.vertical);
                    (
                        Message::Group(GroupAction::Place(id, target.id, after)),
                        after,
                    )
                }
            };
            if release.is_some() {
                out.push(message)
            } else {
                guide = Some((area, after))
            }
        });
        if let Some((area, after)) = guide {
            indicator(ui, area, after, app.vertical, p.accent);
        }
    }

    fn register_row(&mut self, ui: &mut Ui, unit: TabUnit, bounds: Rect, p: Palette) {
        let clipped = bounds.intersect(ui.clip_rect());
        let id = ui.scope_id().with(match unit {
            TabUnit::Single(id) => ("tab", id),
            TabUnit::Group(id) => ("group", id),
        });
        self.rows.push((unit, clipped, id));
        if self.focused && self.focus == Some(unit) {
            let rect = bounds.shrink(2.0);
            if self.reveal_focus {
                ui.memory_mut(|m| m.request_focus(id));
                if !ui.clip_rect().contains_rect(rect) {
                    ui.scroll_to_rect(rect, None);
                }
            }
            if matches!(unit, TabUnit::Group(_)) {
                ui.painter()
                    .rect_stroke(rect, 5, (1.0, p.accent), egui::StrokeKind::Inside);
            }
        }
    }

    fn item(
        &mut self,
        ui: &mut Ui,
        app: &Explorer,
        p: Palette,
        idx: usize,
        (bounds, reveal): (Rect, bool),
        out: &mut Vec<Message>,
    ) {
        let t = &app.tabs[idx];
        let mut r = bounds.shrink(2.0);
        if let Some(id) = t.group.filter(|id| app.groups.contains_key(id)) {
            let [red, green, blue] = groups::displayed_color(app, id);
            let color = Color::from_rgb(red, green, blue);
            if app.vertical {
                ui.painter()
                    .vline(bounds.left() + 8.0, bounds.y_range(), (2.0, color));
                r.min.x += 12.0;
            } else {
                ui.painter()
                    .hline(bounds.x_range(), bounds.top() + 1.0, (2.0, color));
            }
        }
        let close = rect(r.right() - 28.0, r.center().y - 12.0, 24.0, 24.0);
        let body = if app.tabs.len() > 1 || t.locked {
            r.with_max_x(close.left())
        } else {
            r
        };
        // 非表示のタブはまだ列挙していない。アイコンは読み込み結果ではなく保存先から判定する。
        let location = t.pending_path.as_deref().or_else(|| t.history.location());
        let special = location.and_then(fast_explorer::navigation::virtual_place);
        let path = location.filter(|p| !p.as_os_str().is_empty() && special.is_none());
        let known = path.and_then(|path| app.places.0.iter().find(|place| place.path == path));
        // サイドバーと同じ既知フォルダー名を使う。普通のフォルダーの実名は翻訳しない。
        let title = match known {
            Some(place) if app.vertical && !place.cloud && place.label != "ユーザーフォルダー" => {
                place_name(place).into()
            }
            _ => location
                .map(|p| tags::location_title(p, &app.tags))
                .unwrap_or_else(|| tr("ホーム").into()),
        };
        let resp = hit(ui, body, ui.scope_id().with(("tab", t.id)), &title);
        accessibility::tab(&resp, t, idx == app.active, location);
        self.areas.push((idx, body.intersect(ui.clip_rect())));
        self.register_row(ui, TabUnit::Single(t.id), body, p);
        if idx == app.active {
            ui.painter()
                .rect_filled(r, 6, if app.vertical { p.active_tab } else { p.bar });
            let line = if app.vertical {
                rect(r.left(), r.center().y - 8.0, 3.0, 16.0)
            } else {
                rect(r.left() + 12.0, r.bottom() - 2.0, r.width() - 24.0, 2.0)
            };
            ui.painter().rect_filled(line, 1, p.accent);
            // 手動スクロール中は追いかけない。別のタブを選び、隠れたときだけ最短距離を移動する。
            if reveal && !ui.clip_rect().contains_rect(r) {
                ui.scroll_to_rect(r, None);
            }
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 6, p.hover);
        }
        use fast_explorer::navigation::Virtual;
        let icon = match path {
            None if special == Some(Virtual::Tag) => '\u{e8ec}',
            None if special == Some(Virtual::RecycleBin) => '\u{e74d}',
            None if special.is_some() => '\u{e968}',
            None => '\u{e80f}',
            Some(path) if path.parent().is_none() => '\u{eda2}',
            Some(path) if !app.vertical && app.library.find(path).is_some() => '\u{e735}',
            Some(_) => known.map_or('\u{e8b7}', place_glyph),
        };
        glyph(
            ui,
            rect(body.left() + 5.0, body.top(), 24.0, body.height()),
            icon,
            if !app.vertical && idx == app.active {
                p.accent
            } else {
                p.muted
            },
            if app.vertical { 13.0 } else { 15.0 },
        );
        let mut text_area = body.with_min_x(body.left() + 33.0);
        if !app.tags.empty()
            && let Some(path) = path
        {
            text_area = tags::badges(ui, &app.tags, path, text_area);
        }
        self.titles
            .paint(ui, text_area, title, p.text, app.vertical);
        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            // タブが移動・閉鎖されて同じ位置に別のタブが来た場合は連打とみなさない。
            let now = Instant::now();
            if self.last_click.take().is_some_and(|(id, prev, when)| {
                id == t.id
                    && (pos - prev).abs().max_elem() <= 4.
                    && now.duration_since(when) <= crate::app::double_click_delay()
            }) {
                out.push(Message::ToggleTabLock(t.id));
            } else {
                self.last_click = Some((t.id, pos, now));
                out.push(Message::Switch(Some(idx)));
            }
        } else if resp.clicked() {
            out.push(Message::Switch(Some(idx)));
        }
        if resp.middle_clicked() && !t.locked {
            out.push(Message::CloseTab(t.id));
        }
        if resp.secondary_clicked()
            && let Some(point) = context_menu::cursor_position()
        {
            out.push(Message::TabMenu(t.id, point, self.split));
        }
        let hover = resp.hovered() || ui.rect_contains_pointer(close);
        if let Some(path) = location.filter(|p| !p.as_os_str().is_empty()) {
            // ホバー中だけ名前を集める。見出し上のバッジ個数によらず全タグを提示する。
            resp.on_hover_ui(|ui| {
                ui.label(drag::tooltip(
                    path,
                    app.tags.badges(path).map(|tag| tag.name.as_str()),
                ));
            });
        }
        if t.locked {
            glyph(ui, close, '\u{e72e}', p.muted, 12.0);
        } else if app.tabs.len() > 1 {
            let b = hit(
                ui,
                close,
                ui.scope_id().with(("close", t.id)),
                tr("タブを閉じる"),
            );
            if b.hovered() {
                ui.painter().rect_filled(close, 4, p.hover);
            }
            if hover || !app.vertical {
                glyph(ui, close, '\u{e711}', p.text, 11.0);
            }
            if b.clicked() {
                out.push(Message::CloseTab(t.id));
            }
        }
    }
}

// Win32 のクライアント領域は右端・下端の座標を含まない。
fn outside_client(area: Rect, pos: egui::Pos2) -> bool {
    !(area.left()..area.right()).contains(&pos.x) || !(area.top()..area.bottom()).contains(&pos.y)
}

#[test]
fn tab_drag_respects_the_win32_client_edges() {
    let area = rect(0., 0., 600., 450.);
    assert!(!outside_client(area, pos2(0., 0.)));
    assert!(!outside_client(area, pos2(599.5, 449.5)));
    assert!(outside_client(area, pos2(600., 0.)));
    assert!(outside_client(area, pos2(0., 450.)));
}

fn drop_point(
    input: &egui::InputState,
    pos: egui::Pos2,
) -> Option<windows::Win32::Foundation::POINT> {
    let Some(window) = input.viewport().inner_rect else {
        return context_menu::cursor_position();
    };
    // egui の論理座標から Windows のスクリーン座標へ。左側のモニターでは負にもなる。
    let screen = (window.min.to_vec2() + pos.to_vec2()) * input.pixels_per_point();
    Some(windows::Win32::Foundation::POINT {
        x: screen.x.round() as i32,
        y: screen.y.round() as i32,
    })
}

fn add_button(response: Response, out: &mut Vec<Message>) {
    if response.secondary_clicked() {
        out.push(Message::ClosedTabMenu);
    } else if response.clicked() {
        out.push(Message::AddTab);
    }
}

fn show_member(
    strip: &mut Strip,
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    idx: usize,
    size: egui::Vec2,
    out: &mut Vec<Message>,
) -> bool {
    let Some(id) = app.tabs[idx].group else {
        return true;
    };
    let Some(group) = app.groups.get(&id) else {
        return true;
    };
    if idx == 0 || app.tabs[idx - 1].group != Some(id) {
        let r = groups::header(ui, p, id, app, size, out);
        strip.headers.push((idx, r.intersect(ui.clip_rect())));
        strip.register_row(ui, TabUnit::Group(id), r, p);
    }
    group.expanded
}

#[cfg(test)]
mod navigation {
    use super::*;
    use crate::app::groups::Group;
    use crate::worker::Workers;
    use egui::{Event, Key, Modifiers, RawInput};

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn horizontal_headers_wrap_skip_folded_members_and_toggle_without_moving_selection() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let workers = Workers::new(ctx.clone());
        let mut app = Explorer::create(None);
        let mut screen = Screen::default();
        app.vertical = false;
        app.tabs[0].history.visit(PathBuf::new());
        for _ in 0..3 {
            app.update(Message::AddTab, &workers);
        }
        app.active = 0;
        app.groups.insert(7, Group::default());
        app.tabs[1].group = Some(7);
        app.tabs[2].group = Some(7);
        let draw = |screen: &mut Screen, app: &mut Explorer| {
            let input = RawInput {
                screen_rect: Some(rect(0., 0., 900., 400.)),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                screen.tabs.draw(
                    ui,
                    app,
                    Palette::themed(false, app.preferences.scheme),
                    rect(0., 0., 900., TABS),
                    None,
                    &mut Vec::new(),
                );
            })
            .textures_delta
            .clear();
        };
        draw(&mut screen, &mut app);
        let pos = screen.tab_rect(0).center();
        screen.tabs.handle(
            &Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            &mut Vec::new(),
        );
        use TabUnit::{Group as Header, Single};
        for (pressed, focus, selected, expanded) in [
            (Key::ArrowRight, Header(7), 0, true),
            (Key::Space, Header(7), 0, false),
            (Key::ArrowRight, Single(3), 3, false),
            (Key::ArrowRight, Single(0), 0, false),
            (Key::ArrowLeft, Single(3), 3, false),
            (Key::Home, Single(0), 0, false),
            (Key::End, Single(3), 3, false),
            (Key::ArrowLeft, Header(7), 3, false),
            (Key::Enter, Header(7), 3, true),
            (Key::ArrowRight, Single(1), 1, true),
        ] {
            let mut input = RawInput {
                events: vec![key(pressed)],
                ..Default::default()
            };
            screen.shortcuts(&mut input, &ctx);
            assert!(input.events.is_empty());
            for message in screen.shortcuts.drain(..) {
                assert!(matches!(message, Message::FocusTab(_) | Message::Group(_)));
                app.update(message, &workers);
            }
            draw(&mut screen, &mut app);
            assert!(screen.tabs.focus == Some(focus), "{pressed:?}");
            assert_eq!(app.active, selected);
            assert_eq!(app.groups[&7].expanded, expanded);
        }
    }

    #[test]
    fn tab_navigation_respects_axis_modifiers_repeat_and_focus_loss() {
        let mut strip = Strip::default();
        let group = TabUnit::Group(7);
        let area = rect(5., 10., 100., 30.);
        strip.rows.push((group, area, Id::unique("header-test")));
        strip.focused = true;
        strip.focus = Some(group);
        let mut out = Vec::new();
        let mut shifted = key(Key::End);
        if let Event::Key { modifiers, .. } = &mut shifted {
            *modifiers = Modifiers::SHIFT;
        }
        assert!(!strip.handle(&shifted, &mut out));
        assert!(!strip.handle(&key(Key::ArrowUp), &mut out));
        let mut held = key(Key::Space);
        if let Event::Key { repeat, .. } = &mut held {
            *repeat = true;
        }
        assert!(strip.handle(&held, &mut out));
        strip.was_vertical = true;
        assert!(!strip.handle(&key(Key::ArrowLeft), &mut out));
        assert!(strip.handle(&key(Key::ArrowDown), &mut out));
        strip.handle(&Event::WindowFocused(false), &mut out);
        assert!(!strip.handle(&key(Key::Enter), &mut out));
        assert!(out.is_empty());
    }
}
