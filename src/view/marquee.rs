//! 矩形選択。押した時点ではクリックかドラッグか分からないため、
//! 一定以上動いてから枠を表示し、ボタンを離したときだけ選択を確定する。
use super::{Columns, Palette};
use crate::app::{Message, Tab};
use eframe::egui::{self, Event, PointerButton, Pos2, Rect, Ui, Vec2, vec2};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Marquee {
    drag: Option<Drag>,
}

struct Drag {
    tab_id: u64,
    revision: u64,
    press: Pos2,
    origin: Pos2,
    append: bool,
    moved: bool,
}

pub(super) struct Preview {
    bounds: Rect,
    pub(super) rows: Range<usize>,
    pub(super) append: bool,
}

pub(super) struct Gesture {
    start: Pos2,
    pub pointer: Pos2,
    pub released: bool,
    append: bool,
}

impl Gesture {
    pub(super) fn preview(
        &self,
        area: Rect,
        origin: Vec2,
        height: f32,
        count: usize,
    ) -> (Preview, bool) {
        let end = area.clamp(self.pointer) - origin;
        let bounds = Rect::from_two_pos(self.start, end);
        (
            Preview {
                bounds: bounds.translate(origin),
                rows: hit_rows(bounds, height, count),
                append: self.append,
            },
            end.y < self.start.y,
        )
    }
}

impl Preview {
    pub fn selected(&self, position: usize, previous: bool) -> bool {
        self.rows.contains(&position) || (self.append && previous)
    }

    pub fn paint(&self, ui: &Ui, viewport: Rect, colors: Palette) {
        let painter = ui.painter_at(viewport);
        painter.rect_filled(self.bounds, 0, colors.accent.gamma_multiply(0.13));
        painter.rect_stroke(
            self.bounds,
            0,
            (1.0, colors.accent),
            egui::StrokeKind::Inside,
        );
    }
}

// 下端がちょうど行の境界なら次の行は含めない。水平ドラッグはその行だけを選ぶ。
fn hit_rows(bounds: Rect, height: f32, count: usize) -> Range<usize> {
    let first = (bounds.top() / height).floor() as usize;
    let end = (bounds.bottom() / height).ceil() as usize;
    first.min(count)..end.max(first + 1).min(count)
}

impl Marquee {
    pub fn pressed(&self) -> bool {
        self.drag.is_some()
    }

    pub fn active(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.moved)
    }

    pub fn update(
        &mut self,
        ui: &Ui,
        tab: &mut Tab,
        area: Rect,
        columns: &Columns,
        out: &mut Vec<Message>,
    ) -> Option<Preview> {
        let height = tab.row_height();
        let count = tab.order.lines();
        let extent = count as f32 * height;
        let origin = area.min.to_vec2() - vec2(tab.horizontal_offset, tab.offset);
        let gesture = self.track(ui, area, origin, (tab.id, tab.order_revision), |start| {
            tab.order.section((start.y / height) as usize).is_none()
                && (start.y >= extent || !columns.item_at(start.x))
        })?;
        if !gesture.released {
            super::scroll_at_edge(ui, tab, area, gesture.pointer.y);
        }
        let origin = area.min.to_vec2() - vec2(tab.horizontal_offset, tab.offset);
        let (mut preview, upwards) = gesture.preview(area, origin, height, count);
        preview.rows = tab.order.before(preview.rows.start)..tab.order.before(preview.rows.end);
        if gesture.released {
            out.push(Message::Marquee {
                tab_id: tab.id,
                revision: tab.order_revision,
                rows: preview.rows.clone(),
                append: preview.append,
                upwards,
            });
        }
        Some(preview)
    }

    // 通常一覧とごみ箱でクリック・修飾キー・中止判定を共用する。
    // 行と操作対象の変換だけは、それぞれの表示順に任せる。
    pub fn track(
        &mut self,
        ui: &Ui,
        area: Rect,
        origin: Vec2,
        source: (u64, u64),
        allowed_at: impl Fn(Pos2) -> bool,
    ) -> Option<Gesture> {
        let mut release = None;
        let pointer = ui.input(|input| {
            // 押下と解放が同じフレームに届いても、開始した列とCtrlの状態を保つ。
            for event in &input.events {
                match *event {
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers,
                    } => {
                        let start = pos - origin;
                        let allowed = area.contains(pos)
                            && allowed_at(start)
                            && !modifiers.alt
                            && !modifiers.mac_cmd;
                        self.drag = allowed.then_some(Drag {
                            tab_id: source.0,
                            revision: source.1,
                            press: pos,
                            origin: start,
                            append: modifiers.ctrl,
                            moved: false,
                        });
                        release = None;
                    }
                    Event::PointerMoved(pos) => {
                        if let Some(drag) = &mut self.drag {
                            drag.moved |= past_threshold(pos - drag.press);
                        }
                    }
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        ..
                    } => {
                        release = Some(pos);
                    }
                    Event::WindowFocused(false) | Event::PointerButton { pressed: true, .. } => {
                        self.drag = None
                    }
                    _ => {}
                }
            }
            if input.key_pressed(egui::Key::Escape)
                || (release.is_none()
                    && (!input.pointer.primary_down() || input.pointer.latest_pos().is_none()))
            {
                self.drag = None;
            }
            input.pointer.latest_pos()
        });
        let mut drag = self.drag.take()?;
        if source != (drag.tab_id, drag.revision) {
            return None;
        }
        let pos = release.or(pointer)?;
        drag.moved |= past_threshold(pos - drag.press);
        if !drag.moved {
            if release.is_none() {
                self.drag = Some(drag);
            }
            return None;
        }

        let gesture = Gesture {
            start: drag.origin,
            pointer: pos,
            released: release.is_some(),
            append: drag.append,
        };
        if release.is_none() {
            self.drag = Some(drag);
        }
        Some(gesture)
    }
}

fn past_threshold(delta: Vec2) -> bool {
    delta.x.abs() >= 4.0 || delta.y.abs() >= 4.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_edges_and_blank_space_do_not_select_an_extra_item() {
        let rows = |y, height| hit_rows(super::super::rect(0.0, y, 20.0, height), 24.0, 5);
        assert_eq!(rows(24.0, 0.0), 1..2);
        assert_eq!(rows(24.0, 48.0), 1..3);
        assert_eq!(rows(24.0, 48.1), 1..4);
        assert_eq!(rows(120.0, 30.0), 5..5);
    }
}
