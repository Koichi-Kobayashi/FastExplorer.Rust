//! GPUI のスクロール領域と同じオフセットを使い、レイアウト確定後にだけつまみを描く。
use super::view::Palette;
use gpui::{
    Bounds, DispatchPhase, Div, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ScrollHandle, Stateful, canvas, div, fill, point, prelude::*, px, rgb, size,
};
use std::{cell::Cell, rc::Rc, time::Instant};

// 通常版と同じ論理ピクセル。操作幅は一定で、ホバー時も本文の折り返しは変わらない。
const HIT: f32 = 12.;
const NORMAL: f32 = 3.;
const EXPANDED: f32 = 6.;

#[derive(Clone, Copy)]
struct Thumb {
    start: f32,
    height: f32,
    travel: f32,
    max: f32,
}

impl Thumb {
    fn new(view: f32, max: f32, offset: f32) -> Option<Self> {
        if max <= 0. || view <= 1. {
            return None;
        }
        let height = (view * view / (view + max)).max(24_f32.min(view * 0.8));
        let travel = view - height;
        (travel > 0.).then_some(Self {
            start: offset.clamp(0., max) / max * travel,
            height,
            travel,
            max,
        })
    }

    // つまみの端をつかんでも飛ばない。空いたレールを押したときだけ中央に合わせる。
    fn grab(self, y: f32) -> f32 {
        if (self.start..=self.start + self.height).contains(&y) {
            y - self.start
        } else {
            self.height * 0.5
        }
    }

    fn position(self, y: f32, grab: f32) -> f32 {
        ((y - grab) / self.travel).clamp(0., 1.) * self.max
    }
}

#[derive(Default)]
struct Interaction {
    grab: Cell<Option<f32>>,
    animation: Cell<Option<(Instant, bool, f32)>>,
}

impl Interaction {
    fn highlight(&self, active: bool, instant: bool, now: Instant) -> f32 {
        let goal: f32 = if active { 1. } else { 0. };
        let t = match self.animation.get() {
            // 画面が静止していた時間をホバーのアニメーションに含めない。
            Some((_, before, value)) if !instant && before != active => value,
            Some((last, _, value)) if !instant => {
                let step = now.duration_since(last).as_secs_f32() / 0.12;
                goal.clamp(value - step, value + step)
            }
            _ => goal,
        };
        self.animation.set(Some((now, active, t)));
        t
    }
}

#[derive(Clone, Default)]
pub(super) struct Vertical {
    scroll: ScrollHandle,
    interaction: Rc<Interaction>,
}

impl Vertical {
    fn seek(&self, thumb: Thumb, y: f32, grab: f32) {
        self.scroll
            .set_offset(point(self.scroll.offset().x, px(-thumb.position(y, grab))));
    }

    pub fn wrap(&self, body: Stateful<Div>, p: Palette) -> Div {
        let measure = self.scroll.clone();
        let bar = self.clone();
        let strip = canvas(
            move |bounds, window, _| {
                let thumb = Thumb::new(
                    bounds.size.height.into(),
                    measure.max_offset().y.into(),
                    -f32::from(measure.offset().y),
                )?;
                // ホイールはつまみ上でも直下の GPUI スクロール領域に任せる。
                let hit = window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll);
                Some((thumb, hit.id))
            },
            move |bounds, measured, window, cx| {
                let Some((thumb, hit)) = measured else {
                    bar.interaction.grab.set(None);
                    bar.interaction.animation.set(None);
                    return;
                };
                let hovering = hit.is_hovered(window);
                let dragging = bar.interaction.grab.get().is_some();
                let active = hovering || dragging;
                let t = bar.interaction.highlight(
                    active,
                    dragging || cx.reduce_motion(),
                    Instant::now(),
                );
                if (active && t < 1.) || (!active && t > 0.) {
                    window.request_animation_frame();
                }
                let width = NORMAL + t * (EXPANDED - NORMAL);
                let color = if p.dark {
                    rgb(0xffffff).opacity((96. + t * 26.) / 255.)
                } else {
                    rgb(0).opacity((88. + t * 22.) / 255.)
                };
                let origin = f32::from(bounds.top());
                let rect = Bounds::new(
                    point(
                        bounds.center().x - px(width * 0.5),
                        px(origin + thumb.start),
                    ),
                    size(px(width), px(thumb.height)),
                );
                window.paint_quad(fill(rect, color).corner_radii(px(width * 0.5)));

                let view = window.current_view();
                let press = bar.clone();
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && e.button == MouseButton::Left
                        && hit.is_hovered(window)
                    {
                        let y = f32::from(e.position.y) - origin;
                        let grab = thumb.grab(y);
                        press.interaction.grab.set(Some(grab));
                        press.seek(thumb, y, grab);
                        cx.stop_propagation();
                        cx.notify(view);
                    }
                });
                // 細い判定領域を横にはみ出しても同じつまみを追い、離した位置まで反映する。
                let drag = bar.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    if let Some(grab) = drag.interaction.grab.get() {
                        if e.dragging() {
                            drag.seek(thumb, f32::from(e.position.y) - origin, grab);
                            cx.stop_propagation();
                        } else {
                            drag.interaction.grab.set(None);
                        }
                        cx.notify(view);
                    } else if hit.is_hovered(window) != hovering {
                        cx.notify(view);
                    }
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture
                        && e.button == MouseButton::Left
                        && let Some(grab) = bar.interaction.grab.take()
                    {
                        bar.seek(thumb, f32::from(e.position.y) - origin, grab);
                        cx.stop_propagation();
                        cx.notify(view);
                    }
                });
            },
        )
        .absolute()
        .right_0()
        .top(px(2.))
        .bottom(px(2.))
        .w(px(HIT));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .relative()
            .child(
                body.flex_1()
                    .min_h_0()
                    .pr(px(HIT + 2.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll),
            )
            .child(strip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idle_window_animates_from_the_current_width_on_hover() {
        let hover = Interaction::default();
        let start = Instant::now();
        let at = |ms| start + std::time::Duration::from_millis(ms);
        assert_eq!(hover.highlight(false, false, start), 0.);
        assert_eq!(hover.highlight(true, false, at(2000)), 0.);
        let halfway = hover.highlight(true, false, at(2060));
        assert!((halfway - 0.5).abs() < 0.001);
        assert_eq!(hover.highlight(false, false, at(2070)), halfway);
        assert_eq!(hover.highlight(false, false, at(2190)), 0.);
        assert_eq!(hover.highlight(true, true, at(2200)), 1.);
    }

    #[test]
    fn hides_if_content_fits_and_clamps_after_resize() {
        assert!(Thumb::new(200., 0., 0.).is_none());
        assert!(Thumb::new(0., 90., 0.).is_none());
        let t = Thumb::new(200., 100., 500.).unwrap();
        assert!((t.start + t.height - 200.).abs() < 0.001);
    }

    #[test]
    fn thumb_preserves_grab_point_and_reaches_both_ends() {
        for height in [18., 250., 700.] {
            let t = Thumb::new(height, 1500., 750.).unwrap();
            let y = t.start + t.height * 0.9;
            let grip = t.grab(y);
            assert!((t.position(y, grip) - 750.).abs() < 0.001);
            assert_eq!(t.position(-1., grip), 0.);
            assert_eq!(t.position(height + 1., grip), 1500.);
            assert_eq!(t.grab(0.), t.height * 0.5);
        }
    }
}
