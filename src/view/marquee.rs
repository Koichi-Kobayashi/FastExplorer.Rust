//! 矩形選択。押した時点ではクリックかドラッグか分からないため、
//! 一定以上動いてから枠を表示し、ボタンを離したときだけ選択を確定する。
use super::{Columns, Palette};
use crate::app::{Message, Tab};
use eframe::egui::{self, Event, PointerButton, Pos2, Rect, Ui, Vec2, vec2};
use fast_explorer::entries::Column;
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
    rows: Range<usize>,
    append: bool,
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
        let count = tab.order.visible.len();
        let extent = count as f32 * height;
        // バーは一覧に重なるので、開始判定からだけ除く。スクロール量は一覧全体で計算する。
        let mut start_area = area;
        if columns.total > area.width() {
            start_area.max.y -= 15.0;
        }
        if extent > area.height() {
            start_area.max.x -= 15.0;
        }
        let origin = area.min.to_vec2() - vec2(tab.horizontal_offset, tab.offset);
        let name_end = columns.left[Column::Name as usize] + columns.width[Column::Name as usize];
        let mut release = None;
        let (pointer, dt) = ui.input(|input| {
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
                        let allowed = start_area.contains(pos)
                            && (start.y >= extent || start.x >= name_end)
                            && !modifiers.alt
                            && !modifiers.mac_cmd;
                        self.drag = allowed.then_some(Drag {
                            tab_id: tab.id,
                            revision: tab.order_revision,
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
            (input.pointer.latest_pos(), input.stable_dt)
        });
        let mut drag = self.drag.take()?;
        if tab.id != drag.tab_id || tab.order_revision != drag.revision {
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

        // 端から18ポイント以内では、WPF版の30msに1行と同じ速さでスクロール。
        if release.is_none() {
            let margin = 18.0_f32.min(area.height() / 3.0);
            let direction = if pos.y < area.top() + margin {
                -1.0
            } else if pos.y >= area.bottom() - margin {
                1.0
            } else {
                0.0
            };
            let max = (extent - area.height()).max(0.0);
            let offset = (tab.offset + direction * height * dt.min(0.05) / 0.03).clamp(0.0, max);
            if offset != tab.offset {
                tab.offset = offset;
                ui.ctx().request_repaint();
            }
        }
        // 開始点を一覧内の座標で記録したので、画面外までスクロールしても範囲がずれない。
        let origin = area.min.to_vec2() - vec2(tab.horizontal_offset, tab.offset);
        let end = area.clamp(pos) - origin;
        let bounds = Rect::from_two_pos(drag.origin, end);
        let preview = Preview {
            bounds: bounds.translate(origin),
            rows: hit_rows(bounds, height, count),
            append: drag.append,
        };
        if release.is_some() {
            out.push(Message::Marquee {
                tab_id: drag.tab_id,
                revision: drag.revision,
                rows: preview.rows.clone(),
                append: drag.append,
                upwards: end.y < drag.origin.y,
            });
        } else {
            self.drag = Some(drag);
        }
        Some(preview)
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
