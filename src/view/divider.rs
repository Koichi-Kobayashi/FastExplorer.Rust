//! 左側のメニューと縦タブに共通の、横方向に動かす境界線。
use super::*;
use crate::preferences::{SIDEBAR_MAX, SIDEBAR_MIN};

#[derive(Default)]
pub(super) struct Divider {
    drag: Option<Drag>,
}

struct Drag {
    start_x: f32,
    start_width: f32,
    width: f32,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Sidebar { split: bool },
    Tabs,
}

impl Divider {
    // 境界線の左右に6ポイントずつ専用の余白を取り、隣の項目とは重ねない。
    // ドラッグ中は表示幅だけを変え、ボタンを離したときに確定値を返す。
    pub(super) fn draw(
        &mut self,
        ui: &Ui,
        area: Rect,
        kind: Kind,
        saved: u16,
        enabled: bool,
        p: Palette,
    ) -> (Rect, Option<u16>) {
        let (id, default, min, max, reserve, fill) = match kind {
            Kind::Tabs => ("tab-width", 180, 96., 320., 180., p.bar),
            Kind::Sidebar { split } => (
                "sidebar-width",
                PANE as u16,
                SIDEBAR_MIN as f32,
                SIDEBAR_MAX as f32,
                if split { 560. } else { 360. },
                p.window,
            ),
        };
        let limit = (area.width() - reserve).clamp(min, max);
        let grip = |width: f32| {
            rect(
                area.left() + width.min(limit) - 12.,
                area.top(),
                12.,
                area.height(),
            )
        };
        let width = self.drag.as_ref().map_or(saved as f32, |drag| drag.width);
        let bar = grip(width);
        let hit = bar.intersect(ui.clip_rect());
        let response = ui.interact(bar, ui.scope_id().with(id), Sense::click_and_drag());
        let mut commit = None;
        if !enabled {
            self.drag = None;
        } else {
            // 同じフレームで押下から解放まで届く場合も順番に処理する。移動後の
            // 境界を基準に、一覧の矩形選択やタブの移動を誤って始めないようにする。
            ui.input_mut(|input| {
                input.events.retain(|event| {
                    match *event {
                        egui::Event::PointerButton {
                            button: egui::PointerButton::Primary,
                            pos,
                            pressed: true,
                            ..
                        } => {
                            let visible = width.min(limit);
                            self.drag = hit.contains(pos).then_some(Drag {
                                start_x: pos.x,
                                start_width: visible,
                                width: visible,
                            });
                            return self.drag.is_none();
                        }
                        egui::Event::PointerMoved(pos)
                        | egui::Event::PointerButton {
                            button: egui::PointerButton::Primary,
                            pos,
                            pressed: false,
                            ..
                        } => {
                            if let Some(drag) = &mut self.drag {
                                drag.width = (drag.start_width + (pos.x - drag.start_x))
                                    .round()
                                    .clamp(min, limit);
                                if matches!(event, egui::Event::PointerButton { .. }) {
                                    if drag.width != drag.start_width {
                                        commit = Some(drag.width as u16);
                                    }
                                    self.drag = None;
                                }
                                return false;
                            }
                        }
                        egui::Event::PointerGone | egui::Event::WindowFocused(false) => {
                            self.drag = None;
                        }
                        _ => {}
                    }
                    true
                })
            });
        }
        // egui は細い部品の外側にもホバー判定を広げる。線の強調とドラッグの
        // 開始位置を同じ矩形で判定し、カーソルだけが変わる領域を作らない。
        let hover = enabled && response.hovered() && ui.rect_contains_pointer(hit);
        if hover && response.double_clicked() {
            commit = Some(default);
        }
        let active = hover || self.drag.is_some();
        if active {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let bar = grip(
            self.drag
                .as_ref()
                .map_or(commit.unwrap_or(saved) as f32, |drag| drag.width),
        );
        // 背景色が切り替わる位置と、ドラッグできる帯の中心を一致させる。
        ui.painter()
            .rect_filled(bar.with_max_x(bar.center().x), 0, fill);
        let right = match kind {
            Kind::Tabs => p.list,
            Kind::Sidebar { .. } => p.bar,
        };
        ui.painter()
            .rect_filled(bar.with_min_x(bar.center().x), 0, right);
        ui.painter().vline(
            bar.center().x,
            bar.y_range(),
            if active {
                (2., p.accent)
            } else {
                (1., p.stroke)
            },
        );
        (bar, commit.filter(|&width| width != saved))
    }
}
