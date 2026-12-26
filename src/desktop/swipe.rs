//! 高精度タッチパッドの2本指ジェスチャー。座標の単位は1/100 mm。
//! デバイスの入力部分と移動判定を分け、実機がなくても境界値を確認できるようにする。
mod native;
use super::{Desktop, Pane};
use eframe::egui::{self, Pos2, Rect, Ui, Vec2};
use fast_explorer::navigation::Direction;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Target {
    tab: u64,
    folder: u64,
    right: bool,
    area: Rect,
}

impl Target {
    fn get(pane: &Pane, right: bool) -> Option<Self> {
        let app = &pane.explorer;
        let tab = &app.tabs[app.active];
        if app.edit.is_some()
            || app.modal_open()
            || tab.loading
            || (tab.history.back().is_none() && tab.history.forward().is_none())
        {
            return None;
        }
        Some(Self {
            tab: tab.id,
            folder: tab.folder_key,
            right,
            area: pane.view.swipe_area?,
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Surfaces {
    panes: [Option<Target>; 2],
    scale: f32,
}
impl Surfaces {
    fn hit(self, pixel: Pos2) -> Option<Target> {
        self.panes
            .into_iter()
            .flatten()
            .find(|t| t.area.contains(pixel / self.scale))
    }
}

#[derive(Default)]
struct Motion {
    sign: f32,
    progress: f32,
    rejected: bool,
}
impl Motion {
    fn update(&mut self, a: Vec2, b: Vec2) {
        if self.rejected {
            return;
        }
        // 片方の指だけが動いた場合や、縦方向の操作は離すまで対象外。
        let delta = (a + b) * 0.5;
        let x = delta.x.abs();
        let y = delta.y.abs();
        if (a - b).length() > 550.0 || (y >= 300.0 && y > x) {
            self.rejected = true;
            self.progress = 0.0;
            return;
        }
        if self.sign == 0.0 && x >= 300.0 && x >= 1.5 * y {
            self.sign = delta.x.signum();
        }
        self.progress = (self.sign * delta.x / 1900.0).clamp(0.0, 1.0);
    }
}

#[derive(Clone, Copy)]
struct Feedback {
    target: Target,
    back: bool,
    progress: f32,
    released: bool,
}

#[derive(Default)]
pub(super) struct Swipe {
    hook: Option<native::Hook>,
    enabled: bool,
}
impl Desktop {
    pub(super) fn touchpad(&mut self, ui: &Ui, frame: &eframe::Frame) {
        let enabled = self.left.explorer.preferences.swipe;
        if self.swipe.enabled != enabled {
            self.swipe.enabled = enabled;
            if !enabled {
                self.swipe.hook = None;
                return;
            }
            self.swipe.hook = crate::session::hwnd(frame)
                .and_then(|hwnd| native::Hook::install(hwnd, ui.ctx().clone()));
            if self.swipe.hook.is_none() {
                self.active().explorer.note =
                    "高精度タッチパッドの履歴移動を有効にできませんでした".into();
            }
        }
        let Some(hook) = &self.swipe.hook else {
            return;
        };
        let mut surfaces = Surfaces::default();
        if !ui.ctx().egui_wants_keyboard_input()
            && !self.left.explorer.modal_open()
            && !(self.split && self.right.as_ref().is_some_and(|p| p.explorer.modal_open()))
            && ui.input(|i| i.focused && !i.pointer.any_down() && !i.modifiers.any())
        {
            surfaces.scale = ui.ctx().pixels_per_point();
            surfaces.panes[0] = Target::get(&self.left, false);
            if self.split
                && let Some(p) = &self.right
            {
                surfaces.panes[1] = Target::get(p, true);
            }
        }
        let Some(feedback) = hook.poll(surfaces) else {
            return;
        };
        let target = feedback.target;
        // 手を離す前に移動、タブ切り替え、ペイン分割などがあれば古い要求を破棄。
        if surfaces.panes[usize::from(target.right)] != Some(target) {
            return;
        }
        let pane = if target.right {
            let Some(right) = &mut self.right else {
                return;
            };
            right
        } else {
            &mut self.left
        };
        let history = &pane.explorer.tabs[pane.explorer.active].history;
        let back = feedback.back;
        if (if back {
            history.back()
        } else {
            history.forward()
        })
        .is_none()
        {
            return;
        }
        let ready = feedback.progress >= 1.0;
        if feedback.released {
            if ready {
                let direction = if back {
                    Direction::Back
                } else {
                    Direction::Forward
                };
                self.right_active = target.right;
                pane.explorer
                    .update(super::Message::History(direction), &pane.workers);
                ui.ctx().request_repaint();
            }
            return;
        }
        let area = target.area;
        let offset = feedback.progress * 52.0 - 18.0;
        let center = egui::pos2(
            if back {
                area.left() + offset
            } else {
                area.right() - offset
            },
            area.center().y,
        );
        let painter = ui.painter().with_clip_rect(area);
        let colors = ui.visuals();
        let (bg, fg) = if ready {
            (colors.selection.bg_fill, colors.selection.stroke.color)
        } else {
            (colors.panel_fill, colors.text_color())
        };
        painter.circle(center, 18.0, bg, (1.0, colors.weak_text_color()));
        let d = if back { 5.0 } else { -5.0 };
        let tip = center - egui::vec2(d, 0.);
        painter.line_segment([tip, center + egui::vec2(d, 0.)], (2.0, fg));
        for y in [-5.0, 5.0] {
            painter.line_segment([tip, center + egui::vec2(0.0, y)], (2.0, fg));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;
    #[test]
    fn threshold_and_reversal() {
        for sign in [1., -1.] {
            let mut m = Motion::default();
            for (x, ready) in [
                (299., false),
                (1899., false),
                (1900., true),
                (2500., true),
                (-2200., false),
            ] {
                let movement = vec2(x * sign, 0.);
                m.update(movement, movement);
                assert_eq!(m.progress >= 1., ready);
            }
            assert_eq!(m.sign, sign);
            assert_eq!(m.progress, 0.);
        }
    }
    #[test]
    fn rejects_pinch_and_vertical_until_release() {
        for (first, second) in [
            (vec2(300., 0.), vec2(-300., 0.)),
            (vec2(190., 300.), vec2(190., 300.)),
        ] {
            let mut m = Motion::default();
            m.update(first, second);
            m.update(vec2(2000., 0.), vec2(2000., 0.));
            assert!(m.rejected);
            assert_eq!(m.progress, 0.);
        }
    }
    #[test]
    fn hit_test_uses_dpi_and_pane() {
        let right = Target {
            right: true,
            tab: 3,
            folder: 4,
            area: Rect::from_min_max(egui::pos2(200., 50.), egui::pos2(380., 240.)),
        };
        let surfaces = Surfaces {
            scale: 2.,
            panes: [None, Some(right)],
        };
        assert_eq!(surfaces.hit(egui::pos2(480., 260.)), Some(right));
        assert!(surfaces.hit(egui::pos2(300., 160.)).is_none());
        assert!(surfaces.hit(egui::pos2(480., 75.)).is_none());
    }
}
