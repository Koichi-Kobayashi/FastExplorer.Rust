//! 名前から始まった操作はShellドラッグに任せる。他の列と余白は矩形選択に使う。
use super::*;
use crate::view::marquee::Preview;

impl Dialog {
    pub(super) fn band(
        &mut self,
        ui: &Ui,
        area: Rect,
        origin: egui::Vec2,
        step: f32,
        name_width: f32,
    ) -> Option<Preview> {
        if !ui.is_enabled()
            || self.pending()
            || self.blocked()
            || self.drag.is_some()
            || egui::Popup::is_any_open(ui.ctx())
        {
            self.marquee = Default::default();
            return None;
        }
        let count = self.data.rows.len();
        let extent = count as f32 * step;
        // 縦スクロールバーの操作領域を除く。名前の判定は横スクロール後の一覧内座標。
        let area = if extent > area.height() {
            area.with_max_x(area.right() - scroll::gutter(ui, area))
        } else {
            area
        };
        let source = (
            Arc::as_ptr(&self.request) as u64,
            u64::from(self.explorer_order),
        );
        let gesture = self.marquee.track(ui, area, origin, source, |start| {
            start.y >= extent || start.x >= name_width
        });
        let Some(gesture) = gesture else {
            // 項目のない余白を普通にクリックすると選択を解除する。
            if ui.input(|i| {
                i.pointer.primary_clicked()
                    && !i.modifiers.ctrl
                    && !i.modifiers.shift
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| area.contains(p) && p.y - origin.y >= extent)
            }) {
                self.clear_selection();
            }
            return None;
        };
        let (preview, upwards) = gesture.preview(area, origin, step, count);
        if gesture.released {
            let mut positions = preview.rows.clone();
            if !preview.append {
                self.selection = Arc::default();
            }
            if !positions.is_empty() {
                let end = if upwards {
                    positions.start
                } else {
                    positions.end - 1
                };
                self.cursor = Some(self.order.row(end, self.explorer_order));
                self.anchor = self.cursor;
                self.reveal = None;
                let selected = Arc::make_mut(&mut self.selection);
                selected.extend(
                    positions
                        .by_ref()
                        .map(|pos| self.order.row(pos, self.explorer_order)),
                );
            }
        } else {
            let y = gesture.pointer.y;
            let direction = if y <= area.top() + 18. && origin.y < area.top() {
                1.
            } else if y >= area.bottom() - 18. && origin.y + extent > area.bottom() {
                -1.
            } else {
                0.
            };
            if direction != 0. {
                let delta = step * ui.input(|i| i.stable_dt.min(0.05)) / 0.03;
                ui.scroll_with_delta(vec2(0., direction * delta));
                ui.ctx().request_repaint();
            }
        }
        Some(preview)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn sorted_marquee_rejects_name_and_scrollbar_and_commits_only_on_release() {
        let mut data = Snapshot::default();
        for n in [4, 1, 6, 2, 5, 3] {
            let mut row = recycle::Row::default();
            row.deleted = n;
            data.rows.push(row);
        }
        let mut bin = Dialog::default();
        bin.order = Arc::new(Order::new(&data, None));
        bin.data = Arc::new(data);
        // 削除日時の降順で元行は 2, 4, 0, 5, 3, 1。
        bin.select(0, false, false);
        let ctx = egui::Context::default();
        let area = rect(20., 20., 400., 120.);
        let draw = |bin: &mut Dialog, events| {
            let mut preview = None;
            ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    preview = bin.band(ui, area, area.min.to_vec2(), 25., 120.);
                },
            )
            .textures_delta
            .clear();
            preview
        };
        let button = |x, y, pressed, ctrl| Event::PointerButton {
            pos: pos2(x, y),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers {
                ctrl,
                ..Default::default()
            },
        };
        for x in [50., 418.] {
            assert!(
                draw(
                    &mut bin,
                    vec![
                        button(x, 50., true, false),
                        button(200., 100., false, false)
                    ]
                )
                .is_none()
            );
        }
        let preview = draw(
            &mut bin,
            vec![
                button(204., 100., true, true),
                Event::PointerMoved(pos2(180., 53.)),
            ],
        )
        .unwrap();
        assert_eq!(preview.rows, 1..4);
        assert_eq!(*bin.selection, [2].into());
        assert!(!bin.can_act());
        draw(&mut bin, vec![button(180., 53., false, false)]);
        assert_eq!(*bin.selection, [0, 2, 4, 5].into());
        assert_eq!(bin.anchor, Some(4));
        draw(
            &mut bin,
            vec![
                button(192., 83., true, false),
                Event::PointerMoved(pos2(175., 41.)),
            ],
        );
        draw(&mut bin, vec![Event::WindowFocused(false)]);
        draw(&mut bin, vec![button(175., 41., false, false)]);
        assert_eq!(*bin.selection, [0, 2, 4, 5].into());
    }
}
