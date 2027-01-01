//! 名前列から始めたドラッグと、Explorerから届いたファイルのドロップ先を判定する。
use super::{Columns, Palette, grid, label, rect};
use crate::{
    app::{Explorer, Message, Tab},
    file_drop::{DragPolicy, Effect, Transfer, ole::Hover, same_folder},
};
use eframe::egui::{self, Event, PointerButton, Pos2, Rect, Ui, Vec2, vec2};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

mod split;
#[cfg(test)]
mod split_tests;
#[cfg(test)]
mod target_tests;

#[derive(Default)]
pub(super) struct FileDrag {
    feedback: Feedback,
    outgoing: Option<split::Outgoing>,
    landing: Option<split::Landing>,
    press: Option<Press>,
    // ボタンを離すかウィンドウ内に戻ったら破棄する。準備中の処理は弱参照だけを持つ。
    exporting: Option<std::sync::Arc<crate::file_drop::DragTicket>>,
}

#[derive(Default)]
struct Feedback {
    across: bool,
    tab_probe: Option<(
        u64,
        fast_explorer::navigation::Generation,
        crate::file_drop::TabProbe,
    )>,
    hover: Option<(u64, Instant)>,
}

struct Drag<'a> {
    source: Option<(&'a Tab, usize)>,
    external: Option<&'a Hover>,
    pos: Pos2,
    modifiers: egui::Modifiers,
    released: bool,
    colors: Palette,
    across: bool,
}

#[derive(Clone, Copy)]
struct Press {
    tab: u64,
    revision: u64,
    index: usize,
    origin: Pos2,
    threshold: Vec2,
    moved: bool,
}

impl Press {
    fn moved_by(delta: Vec2, threshold: Vec2) -> bool {
        delta.x.abs() >= threshold.x || delta.y.abs() >= threshold.y
    }
}

// 押下時だけOSの縦横別の設定を読む。ドラッグ途中の倍率切替で開始判定を変えない。
pub(super) fn drag_threshold(scale: f32) -> Vec2 {
    use windows::Win32::UI::{
        HiDpi::GetSystemMetricsForDpi,
        WindowsAndMessaging::{SM_CXDRAG, SM_CYDRAG},
    };
    let dpi = (scale * 96.).round() as u32;
    let metric = |axis| unsafe { GetSystemMetricsForDpi(axis, dpi) }.max(1) as f32 / scale;
    vec2(metric(SM_CXDRAG), metric(SM_CYDRAG))
}

fn hover_remaining(elapsed: Duration) -> Duration {
    Duration::from_millis(700).saturating_sub(elapsed)
}

#[test]
fn tab_hover_does_not_switch_before_the_wpf_deadline() {
    assert_eq!(
        hover_remaining(Duration::from_millis(625)),
        Duration::from_millis(75)
    );
    assert_eq!(
        hover_remaining(Duration::from_millis(699)),
        Duration::from_millis(1)
    );
    assert_eq!(hover_remaining(Duration::from_millis(700)), Duration::ZERO);
}

#[test]
fn drag_starts_on_either_os_axis_with_an_independent_threshold() {
    let threshold = vec2(6., 4.);
    assert!(!Press::moved_by(vec2(5., -3.), threshold));
    assert!(Press::moved_by(vec2(-6., 0.), threshold));
    assert!(Press::moved_by(vec2(0., 4.), threshold));
    for scale in [1., 1.25, 1.5, 2.] {
        assert!(drag_threshold(scale).min_elem() > 0.);
    }
}

pub(super) struct Areas<'a> {
    pub tabs: &'a [(usize, Rect)],
    pub list: Rect,
    pub body: Rect,
    pub columns: &'a Columns,
    pub external: Option<&'a Hover>,
    pub colors: Palette,
}

struct Target {
    folder: PathBuf,
    outline: Rect,
    tab: Option<usize>,
    row: Option<usize>,
}

// 本文の余白は現在のフォルダー宛。見出しやスクロールバーは宛先にしない。
enum Hit {
    Background,
    Item(usize, Rect),
}

impl Areas<'_> {
    fn body(&self, tab: &Tab) -> Rect {
        if let Some(grid) = grid::Grid::new(tab, self.list) {
            return self
                .list
                .with_max_x(self.list.left() + grid.width * grid.stride as f32);
        }
        self.body
    }

    fn hit(&self, tab: &Tab, pos: Pos2) -> Option<Hit> {
        let body = self.body(tab);
        if !body.contains(pos) {
            return None;
        }
        if let Some(grid) = grid::Grid::new(tab, self.list) {
            return Some(match grid.at(self.list, tab.offset, pos) {
                Some((position, area)) if position < tab.order.visible.len() => {
                    Hit::Item(tab.order.visible[position], area.intersect(body))
                }
                _ => Hit::Background,
            });
        }
        let height = tab.row_height();
        let row = ((pos.y - self.list.top() + tab.offset) / height).floor() as usize;
        if tab.order.section(row).is_some() {
            return None;
        }
        // 全行選択でも、ドラッグ開始とフォルダー宛の判定は名前列だけ。
        let x = pos.x - self.list.left() + tab.horizontal_offset;
        if !self.columns.name_at(x) {
            return Some(Hit::Background);
        }
        let Some(&index) = tab.order.visible.get(tab.order.before(row)) else {
            return Some(Hit::Background);
        };
        let line = rect(
            self.list.left() - tab.horizontal_offset,
            self.list.top() + row as f32 * height - tab.offset,
            self.columns.total,
            height,
        );
        Some(Hit::Item(
            index,
            self.columns.selection_rect(line).intersect(body),
        ))
    }

    fn tab_target(app: &Explorer, tabs: &[(usize, Rect)], pos: Pos2) -> Option<Target> {
        let &(idx, outline) = tabs.iter().find(|(_, r)| r.contains(pos))?;
        let tab = app.tabs.get(idx)?;
        if tab.loading {
            return None;
        }
        Some(Target {
            folder: tab.history.current()?.to_owned(),
            outline,
            tab: Some(idx),
            row: None,
        })
    }

    fn target(&self, app: &Explorer, pos: Pos2) -> Option<Target> {
        if let Some(target) = Self::tab_target(app, self.tabs, pos) {
            return Some(target);
        }
        let tab = &app.tabs[app.active];
        if tab.loading || tab.filtering() {
            return None;
        }
        let parent = tab.history.current()?;
        if let Hit::Item(index, outline) = self.hit(tab, pos)?
            && tab.entries[index].directory
        {
            return Some(Target {
                folder: parent.join(&tab.entries[index].name),
                outline,
                tab: None,
                row: Some(index),
            });
        }
        Some(Target {
            folder: parent.to_owned(),
            outline: self.list,
            tab: None,
            row: None,
        })
    }
}

impl FileDrag {
    pub fn scroll(&self, ui: &Ui, tab: &mut Tab, body: Rect, external: Option<Pos2>) {
        let pos = if self.press.is_some_and(|press| press.moved) {
            // 描画後の pointer() で押下状態を破棄する前に、取消フレームから停止する。
            ui.input(|i| {
                i.pointer.latest_pos().filter(|_| {
                    i.pointer.primary_down() && i.focused && !i.key_pressed(egui::Key::Escape)
                })
            })
        } else {
            external
        };
        if let Some(pos) = pos.filter(|pos| body.contains(*pos)) {
            super::scroll_at_edge(ui, tab, body, pos.y);
        }
    }

    // 押下と解放が同じフレームに来る場合もある。開始した行を保存し、移動先の行と区別する。
    fn pointer(
        &mut self,
        ui: &Ui,
        tab: &Tab,
        areas: &Areas<'_>,
    ) -> Option<(Press, Pos2, egui::Modifiers, bool)> {
        let scale = ui.pixels_per_point();
        let (pos, modifiers, released) = ui.input(|i| {
            let mut release = None;
            for event in &i.events {
                match *event {
                    Event::PointerButton {
                        button: PointerButton::Primary,
                        pos,
                        pressed: true,
                        ..
                    } => {
                        release = None;
                        self.press = match areas.hit(tab, pos) {
                            Some(Hit::Item(index, _)) => Some(Press {
                                tab: tab.id,
                                revision: tab.order_revision,
                                index,
                                origin: pos,
                                threshold: drag_threshold(scale),
                                moved: false,
                            }),
                            _ => None,
                        };
                    }
                    Event::PointerMoved(pos) => {
                        if let Some(press) = &mut self.press {
                            press.moved |= Press::moved_by(pos - press.origin, press.threshold);
                        }
                    }
                    Event::PointerButton {
                        button: PointerButton::Primary,
                        pos,
                        pressed: false,
                        modifiers,
                    } => {
                        release = Some((pos, modifiers));
                    }
                    Event::WindowFocused(false) | Event::PointerButton { pressed: true, .. } => {
                        self.press = None
                    }
                    _ => {}
                }
            }
            if i.key_pressed(egui::Key::Escape) || (release.is_none() && !i.pointer.primary_down())
            {
                self.press = None;
            }
            match release {
                Some((pos, modifiers)) => (Some(pos), modifiers, true),
                None => (i.pointer.latest_pos(), i.modifiers, false),
            }
        });
        let mut press = self.press.take()?;
        let pos = pos.or_else(|| crate::file_drop::captured_pointer(ui))?;
        press.moved |= Press::moved_by(pos - press.origin, press.threshold);
        if !released {
            self.press = Some(press);
        }
        press.moved.then_some((press, pos, modifiers, released))
    }

    pub fn update(&mut self, ui: &Ui, app: &Explorer, areas: Areas<'_>, out: &mut Vec<Message>) {
        self.outgoing = None;
        self.landing = None;
        let mut old_feedback = std::mem::take(&mut self.feedback);
        let mut exporting = self.exporting.take();
        if exporting
            .as_ref()
            .is_some_and(|ticket| ticket.get().is_some())
        {
            self.press = None;
            exporting = None;
        }
        if ui.input(|i| i.pointer.primary_pressed()) {
            exporting = None;
            old_feedback = Feedback::default();
        }
        let tab = &app.tabs[app.active];
        if app.busy
            || app.edit.is_some()
            || tab.loading
            || tab.filtering()
            || out
                .iter()
                .any(|m| matches!(m, Message::Keyboard(_) | Message::TypeAhead(..)))
        {
            self.press = None;
            return;
        }
        let (source, pos, modifiers, released) = if let Some(hover) = areas.external {
            self.press = None;
            let dropped = hover.released;
            if !dropped {
                ui.ctx().request_repaint_after(Duration::from_millis(30));
            }
            (None, hover.pos, egui::Modifiers::NONE, dropped)
        } else {
            let Some((press, pos, modifiers, released)) = self.pointer(ui, tab, &areas) else {
                self.landing = split::Landing::capture(ui, app, &areas);
                return;
            };
            out.retain(|m| !matches!(m, Message::Row(..) | Message::BlankListClick(..)));
            let Some(source) = app.tabs.iter().find(|t| {
                t.id == press.tab
                    && t.order_revision == press.revision
                    && !t.loading
                    && !t.filtering()
            }) else {
                self.press = None;
                return;
            };
            if !released && !ui.ctx().content_rect().contains(pos) {
                if exporting.is_none() {
                    let token = std::sync::Arc::default();
                    out.push(Message::PrepareDrag(
                        std::sync::Arc::downgrade(&token),
                        press.tab,
                        press.revision,
                        press.index,
                    ));
                    exporting = Some(token);
                }
                self.exporting = exporting;
                return;
            }
            if !ui.max_rect().contains(pos) && ui.ctx().content_rect().contains(pos) {
                self.outgoing = Some(split::Outgoing {
                    press,
                    pos,
                    modifiers,
                    released,
                });
                self.feedback = old_feedback;
                ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
                return;
            }
            (Some((source, press.index)), pos, modifiers, released)
        };
        // 現在のフォルダーへの転送が無効でも、端に近づけば別の行を探せる。
        let body = areas.body;
        if !released
            && body.contains(pos)
            && ((pos.y < body.top() + 18.0 && tab.offset > 0.0)
                || (pos.y >= body.bottom() - 18.0
                    && tab.offset + body.height() < super::content_height(tab, body)))
        {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        }
        let Some(target) = areas.target(app, pos) else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
            return;
        };
        self.feedback = old_feedback;
        self.feedback.offer(
            ui,
            app,
            &target,
            Drag {
                source,
                pos,
                modifiers,
                released,
                colors: areas.colors,
                external: areas.external,
                across: false,
            },
            out,
        );
    }
}

impl Feedback {
    fn offer(
        &mut self,
        ui: &Ui,
        app: &Explorer,
        target: &Target,
        drag: Drag<'_>,
        out: &mut Vec<Message>,
    ) {
        let Drag {
            source,
            external,
            pos,
            modifiers,
            released,
            colors,
            across,
        } = drag;
        let previous = std::mem::take(self);
        let old = if previous.across == across {
            previous
        } else {
            Feedback::default()
        };
        self.across = across;
        let tab = &app.tabs[app.active];

        // 短く通過しただけではタブを切り替えず、直接離したときはそのタブに転送する。
        if let Some(idx) = target.tab
            && idx != app.active
            && !released
        {
            let id = app.tabs[idx].id;
            let since = old
                .hover
                .filter(|(i, _)| *i == id)
                .map_or_else(Instant::now, |(_, t)| t);
            let remaining = hover_remaining(since.elapsed());
            if remaining.is_zero() {
                out.push(Message::Switch(Some(idx)));
            } else {
                self.hover = Some((id, since));
                ui.ctx().request_repaint_after(remaining);
            }
        }

        let on_tab = target.tab.is_some();
        let effect = if let Some((source, index)) = source {
            let Some(parent) = source.history.current() else {
                return;
            };
            // 左右のペインではタブIDと行番号が重複する。
            let same_tab = std::ptr::eq(source, tab);
            let selected_target = same_tab
                && source.selection.contains(index)
                && target.row.is_some_and(|i| source.selection.contains(i));
            if same_folder(parent, &target.folder)
                || selected_target
                || (same_tab && target.row == Some(index))
            {
                ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
                return;
            }
            DragPolicy::from_keys(modifiers.ctrl, modifiers.shift, modifiers.alt, on_tab)
                .and_then(|policy| policy.effect(parent, &target.folder))
        } else {
            external.and_then(|h| h.confirm(&target.folder, on_tab))
        };
        let Some(effect) = effect else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
            return;
        };
        if released || on_tab || across {
            let transfer = if let Some((tab, index)) = source {
                Transfer::from_row(tab, index, target.folder.clone(), effect)
            } else {
                external.and_then(|h| h.transfer(target.folder.clone(), on_tab, effect))
            };
            let Some(mut transfer) = transfer else { return };
            if on_tab || across {
                let dest = &app.tabs[target.tab.unwrap_or(app.active)];
                let probe = match old.tab_probe {
                    Some((id, generation, probe))
                        if id == dest.id
                            && generation == dest.request
                            && probe.matches(&transfer) =>
                    {
                        probe
                    }
                    Some(_) if released => return,
                    _ => crate::file_drop::TabProbe::start(&transfer, ui.ctx()),
                };
                if let Some(hover) = external {
                    hover.set_probe(probe.clone());
                }
                if released {
                    transfer.tab_probe = Some(probe);
                } else {
                    let ready = probe.ready();
                    if probe.rejected() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
                    }
                    self.tab_probe = Some((dest.id, dest.request, probe));
                    if !ready {
                        return;
                    }
                }
            }
            if released {
                out.push(Message::DropFiles(transfer));
                return;
            }
        }
        paint_target(ui, colors, target.outline, &target.folder, pos, effect);
    }
}

pub(super) fn paint_target(
    ui: &Ui,
    p: Palette,
    outline: Rect,
    folder: &std::path::Path,
    pos: Pos2,
    effect: Effect,
) {
    ui.painter()
        .rect_stroke(outline, 3, (2.0, p.accent), egui::StrokeKind::Inside);
    let (verb, cursor) = match effect {
        Effect::Copy => ("コピー", egui::CursorIcon::Copy),
        Effect::Move => ("移動", egui::CursorIcon::Move),
    };
    ui.ctx().set_cursor_icon(cursor);
    let name = folder
        .file_name()
        .unwrap_or(folder.as_os_str())
        .to_string_lossy();
    let text = format!("{} → {name}", super::tr(verb));
    let width = (ui
        .painter()
        .layout_no_wrap(text.clone(), egui::FontId::proportional(13.0), p.text)
        .size()
        .x
        + 20.0)
        .min(ui.max_rect().width() - 4.0);
    let tip = rect(
        (pos.x + 16.0).min(ui.max_rect().right() - width - 2.0),
        (pos.y + 17.0).min(ui.max_rect().bottom() - 30.0),
        width,
        28.0,
    );
    ui.painter().rect_filled(tip, 5, p.bar);
    ui.painter()
        .rect_stroke(tip, 5, (1.0, p.accent), egui::StrokeKind::Inside);
    label(ui, tip.shrink2(vec2(10.0, 0.0)), &text, p.text, 13.0);
}
