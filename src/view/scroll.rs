//! スクロールの入力、慣性、行の仮想化は egui に任せ、つまみだけを細く描く。
use super::title::RESIZE_EDGE;
use eframe::egui::{
    self, Color32, FadeOut, HighlightState, Rect, Ui, Vec2, scroll_area::ScrollAreaOutput,
};

// egui の座標は DPI 補正済み。表示が変化しても判定幅と列の配置は固定する。
const HIT_WIDTH: f32 = 12.0;
const NORMAL: f32 = 3.0;
const EXPANDED: f32 = 6.0;
pub(super) const LIST_GUTTER: f32 = HIT_WIDTH + RESIZE_EDGE;

pub(super) fn gutter(ui: &Ui, area: Rect) -> f32 {
    // ウィンドウの右端は Windows がサイズ変更に使うので、その分だけ内側に寄せる。
    let gap = ui.ctx().content_rect().right() - area.right();
    HIT_WIDTH + (RESIZE_EDGE - gap).clamp(0., RESIZE_EDGE)
}

/// 一覧・タブ・設定・ダイアログに同じ描画を適用する。
#[must_use]
pub(crate) struct ScrollArea(egui::ScrollArea);

impl ScrollArea {
    pub fn vertical() -> Self {
        Self(egui::ScrollArea::vertical())
    }
    pub fn horizontal() -> Self {
        Self(egui::ScrollArea::horizontal())
    }
    pub fn both() -> Self {
        Self(egui::ScrollArea::both())
    }
    pub fn id_salt(self, salt: impl egui::AsIdSalt) -> Self {
        Self(self.0.id_salt(salt))
    }
    pub fn animated(self, animated: bool) -> Self {
        Self(self.0.animated(animated))
    }
    pub fn auto_shrink(self, shrink: [bool; 2]) -> Self {
        Self(self.0.auto_shrink(shrink))
    }
    pub fn list_body(self, list: Rect, body: Rect) -> Self {
        // 最後の行・列をバーの手前までスクロールできるようにする。
        // バー自体も表示範囲に合わせ、右下で縦横のつまみが交差するのを防ぐ。
        let margin = egui::Margin {
            right: (list.right() - body.right()).round() as i8,
            bottom: (list.bottom() - body.bottom()).round() as i8,
            ..Default::default()
        };
        Self(self.0.content_margin(margin).scroll_bar_rect(body))
    }
    pub fn max_height(self, height: f32) -> Self {
        Self(self.0.max_height(height))
    }
    pub fn scroll_offset(self, offset: Vec2) -> Self {
        Self(self.0.scroll_offset(offset))
    }
    pub fn vertical_scroll_offset(self, offset: f32) -> Self {
        Self(self.0.vertical_scroll_offset(offset))
    }
    pub fn show<R>(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
        show(ui, self.0, |area, ui| area.show(ui, contents))
    }
    pub fn show_rows<R>(
        self,
        ui: &mut Ui,
        height: f32,
        rows: usize,
        contents: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
    ) -> ScrollAreaOutput<R> {
        show(ui, self.0, |area, ui| {
            area.show_rows(ui, height, rows, contents)
        })
    }
}

fn show<R>(
    ui: &mut Ui,
    mut area: egui::ScrollArea,
    draw: impl FnOnce(egui::ScrollArea, &mut Ui) -> ScrollAreaOutput<R>,
) -> ScrollAreaOutput<R> {
    // show_rows は描画を終えてからつまみの位置が分かる。短いドラッグの
    // 補正値は同じスクロール領域の次の描画で一度だけ使う。
    let key = ui.next_auto_id().with("quick-scroll");
    if let Some((pass, offset)) = ui.data_mut(|d| d.remove_temp::<(u64, Vec2)>(key))
        && pass == ui.ctx().cumulative_pass_nr()
        && ui.is_enabled()
    {
        area = area.scroll_offset(offset);
    }
    let original = ui.spacing().scroll;
    let inset = gutter(ui, ui.max_rect().intersect(ui.clip_rect())) - HIT_WIDTH;
    // egui は押した位置がつまみの外なら、つまみの中心までジャンプする。
    // 透明な標準つまみを常に操作幅いっぱいにして、端をつかんでも位置を保つ。
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        floating: true,
        floating_allocated_width: 0.,
        bar_outer_margin: inset,
        bar_width: HIT_WIDTH,
        floating_width: HIT_WIDTH,
        dormant_handle_opacity: 0.,
        active_handle_opacity: 0.,
        interact_handle_opacity: 0.,
        dormant_background_opacity: 0.,
        active_background_opacity: 0.,
        interact_background_opacity: 0.,
        ..original
    };
    let output = draw(area, ui);
    ui.spacing_mut().scroll = original;
    for axis in 0..2 {
        paint_thumb(ui, &output, axis, key);
    }
    output
}

pub(super) fn track<R>(ui: &Ui, area: &ScrollAreaOutput<R>, axis: usize) -> Option<egui::Response> {
    let visible = area.inner_rect.size()[axis];
    let content = area.content_size[axis];
    // read_response は直前のフレームも参照する。全件が収まったら直ちに消す。
    if visible <= 0. || content <= visible.ceil() {
        return None;
    }
    // egui 0.38 の ScrollArea は横に 0usize、縦に 1usize を使う。
    // 既存の判定を参照し、行やつまみに重なる別の操作領域は登録しない。
    ui.ctx()
        .read_response(area.id.with(axis))
        .filter(|r| ui.is_rect_visible(r.rect))
}

// egui はボタンが押されている間のポインター位置から移動量を計算する。
// 押下から解放までが同一フレームに届いたときだけ、イベントの両端を拾う。
fn quick_drag(ui: &Ui, thumb: Rect) -> Option<Vec2> {
    let (start, end) = ui.input(|input| {
        if !input.pointer.primary_pressed() || !input.pointer.primary_released() {
            return None;
        }
        let mut start = None;
        for event in &input.events {
            match *event {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    if !pressed {
                        return start.map(|s| (s, pos));
                    }
                    start = Some(pos);
                }
                egui::Event::WindowFocused(false) => return None,
                _ => {}
            }
        }
        None
    })?;
    (thumb.contains(start) && ui.ctx().layer_id_at(start) == Some(ui.layer_id()))
        .then_some(end - start)
}

fn paint_thumb<R>(ui: &Ui, area: &ScrollAreaOutput<R>, axis: usize, key: egui::Id) {
    let Some(track) = track(ui, area, axis) else {
        return;
    };
    let visible = area.inner_rect.size()[axis];
    let content = area.content_size[axis];
    let t = ui.delayed_highlight(
        track.id.with("thumb"),
        HighlightState::new(
            track.hovered(),
            track.is_pointer_button_down_on() || track.dragged(),
        ),
        FadeOut::Animated,
    );
    let width = egui::lerp(NORMAL..=EXPANDED, t);
    let length = track.rect.size()[axis];
    let thumb = (length * visible / content)
        .max(ui.spacing().scroll.handle_min_length)
        .min(length);
    let fraction = area.state.clamped_offset()[axis] / (content - visible);
    let mut rect = track.rect;
    rect.min[axis] += (length - thumb) * fraction;
    rect.max[axis] = rect.min[axis] + thumb;
    if ui.is_enabled()
        && length > thumb
        && track.interact_pointer_pos().is_none()
        && let Some(delta) = quick_drag(ui, rect.intersect(ui.clip_rect()))
        && delta[axis].abs() >= 4.
    {
        let mut offset = area.state.clamped_offset();
        let max = content - visible;
        offset[axis] = (offset[axis] + delta[axis] * max / (length - thumb)).clamp(0., max);
        let pass = ui.ctx().cumulative_pass_nr() + 1;
        ui.data_mut(|d| d.insert_temp(key, (pass, offset)));
        ui.ctx().request_repaint();
    }
    let cross = 1 - axis;
    rect.min[cross] = track.rect.center()[cross] - width * 0.5;
    rect.max[cross] = rect.min[cross] + width;
    // 半透明の中間色。文字色をそのまま使うと、ホバー中に黒や白が強く出る。
    let color = if ui.visuals().dark_mode {
        Color32::from_white_alpha(egui::lerp(96.0..=122.0, t) as u8)
    } else {
        Color32::from_black_alpha(egui::lerp(88.0..=110.0, t) as u8)
    };
    ui.painter().rect_filled(rect, width * 0.5, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput, Shape, ViewportId, vec2};

    #[test]
    fn quick_drag_within_a_frame_moves_only_the_pressed_thumb_once() {
        let ctx = egui::Context::default();
        let draw = |events| {
            let mut offset = Vec2::ZERO;
            let mut frame = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 300.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    offset = ScrollArea::both()
                        .auto_shrink([false; 2])
                        .show(ui, |ui| ui.set_min_size(vec2(1600., 1200.)))
                        .state
                        .clamped_offset();
                },
            );
            frame.textures_delta.clear();
            offset
        };
        let start = egui::pos2(389., 25.);
        let end = egui::pos2(370., 125.);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        };
        draw(vec![]);
        draw(vec![Event::PointerMoved(start)]);
        draw(vec![
            button(start, true),
            Event::PointerMoved(end),
            button(end, false),
        ]);
        for _ in 0..2 {
            assert_eq!(draw(vec![]), vec2(0., 400.));
        }
    }

    #[test]
    fn thumb_animates_without_resizing_the_view_or_its_hit_area() {
        for dark in [false, true] {
            for dpi in [1., 1.25, 1.5, 2.] {
                for axis in 0..2 {
                    exercise(dark, dpi, axis);
                }
            }
        }
    }

    fn exercise(dark: bool, dpi: f32, axis: usize) {
        let ctx = egui::Context::default();
        ctx.set_visuals(if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
        ctx.all_styles_mut(|s| s.animation_time = 0.08);
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400., 320.));
        let cross = 1 - axis;
        let frame = |time: f64, events: Vec<Event>| {
            let mut input = RawInput {
                screen_rect: Some(screen),
                time: Some(time),
                events,
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(dpi);
            let mut result = None;
            let mut output = ctx.run_ui(input, |ui| {
                let body = screen
                    .with_max_x(screen.right() - LIST_GUTTER)
                    .with_max_y(screen.bottom() - LIST_GUTTER);
                let area = ScrollArea::both()
                    .auto_shrink([false; 2])
                    .list_body(screen, body)
                    .show(ui, |ui| {
                        ui.set_min_size(vec2(1600., 1280.));
                    });
                let track = ctx.read_response(area.id.with(axis)).unwrap().rect;
                assert_eq!(track.max[axis], body.max[axis]);
                assert!(track.min[cross] >= body.max[cross]);
                assert_eq!(area.inner_rect, screen);
                assert_eq!(track.size()[cross], HIT_WIDTH);
                result = Some((track, area.state.clamped_offset()));
            });
            output.textures_delta.clear();
            let (track, offset) = result.unwrap();
            let mut thumbs = output.shapes.iter().filter_map(|shape| match &shape.shape {
                Shape::Rect(r)
                    if r.fill.a() > 0
                        && r.rect.size()[axis] > HIT_WIDTH
                        && r.rect.size()[cross] <= HIT_WIDTH
                        && track.contains(r.rect.center()) =>
                {
                    Some(r)
                }
                _ => None,
            });
            let thumb = thumbs.next().expect("つまみが描画される");
            assert!(thumbs.next().is_none(), "標準の太いつまみを重ねない");
            assert!(thumb.corner_radius.nw > 0);
            assert!(thumb.fill.a() < 128);
            assert_eq!(thumb.fill.r() > 0, dark);
            (track, offset, thumb.rect)
        };
        frame(0., vec![]);
        let (track, _, idle) = frame(0.2, vec![]);
        assert_eq!(idle.size()[cross], NORMAL);
        // 細いつまみの外でも、操作領域の端をつかんでドラッグできる。
        let mut pos = idle.min + vec2(4., 4.);
        pos[cross] = track.min[cross] + 1.;
        let moved = Event::PointerMoved(pos);
        frame(0.3, vec![moved]);
        let (_, _, middle) = frame(0.34, vec![]);
        assert!((NORMAL..EXPANDED).contains(&middle.size()[cross]));
        let (hover_track, offset, hovered) = frame(0.5, vec![]);
        assert_eq!(track, hover_track);
        assert_eq!(hovered.size()[cross], EXPANDED);
        assert_eq!(idle.center(), hovered.center());
        assert_eq!(offset, Vec2::ZERO);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Default::default(),
        };
        assert_eq!(frame(0.6, vec![button(pos, true)]).1, Vec2::ZERO);
        pos[axis] += 60.;
        pos[cross] -= 25.;
        let (_, offset, dragging) = frame(0.7, vec![Event::PointerMoved(pos)]);
        assert!(offset[axis] > 0. && offset[cross] == 0.);
        assert_eq!(dragging.size()[cross], EXPANDED);
        frame(0.8, vec![button(pos, false)]);
        for i in 0..10 {
            let (_, _, bar) = frame(0.9 + i as f64 * 0.03, vec![]);
            if i == 9 {
                assert_eq!(bar.size()[cross], NORMAL);
            }
        }
    }
}
