//! 縦タブの横スクロールは文字だけを動かす。ボタンやドロップ先は行の座標に固定する。
use super::*;
use std::borrow::Cow;

#[derive(Default)]
pub(super) struct Titles {
    offset: f32,
    limit: f32,
    measured: f32,
}

impl Titles {
    // 各タイトルの表示幅はインデントやタグの数でも変わる。前回の実測値でバーの
    // 領域を先に確保すれば、名前やタグを測るためだけに全タブを再走査せずに済む。
    pub fn reserve(&mut self, ui: &mut Ui, area: Rect) -> Rect {
        self.measured = 0.;
        let height = scroll::gutter(ui, area).ceil();
        let bottom = area.bottom() - title::RESIZE_EDGE;
        if self.limit == 0. || bottom - height <= area.top() {
            self.offset = 0.;
            return area;
        }
        let bar = rect(area.left(), bottom - height, area.width(), height);
        let mut sub = child(ui, bar, "tab-title-bar");
        let scroll = ScrollArea::horizontal()
            .id_salt("tab-titles")
            .auto_shrink([false; 2])
            .scroll_offset(vec2(self.offset, 0.))
            .animated(false)
            .show(&mut sub, |ui| ui.set_min_width(bar.width() + self.limit));
        self.offset = scroll.state.clamped_offset().x;
        area.with_max_y(bar.top())
    }

    pub fn paint(&mut self, ui: &Ui, area: Rect, name: Cow<'_, str>, color: Color, vertical: bool) {
        let width = area.width() - 6.;
        if width <= 0. {
            return;
        }
        let font = FontId::proportional(14.);
        if vertical {
            let text = ui
                .painter()
                .layout_no_wrap(name.to_string(), font.clone(), color);
            let extra = (text.size().x - width).max(0.);
            self.measured = self.measured.max(extra);
            // WPF と同じく、短い名前は動かさず、それぞれの末尾までで止める。
            // 先頭位置だけは省略記号を出し、スクロールしたら全文をクリップして描く。
            if self.offset > 0. || extra <= 0.5 {
                let pos = area.left_center() - vec2(self.offset.min(extra), text.size().y / 2.);
                ui.painter_at(area.with_max_x(area.left() + width))
                    .galley(pos, text, color);
                return;
            }
        }
        let mut job = egui::text::LayoutJob::simple(name.into_owned(), font, color, width);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let text = ui.painter().layout_job(job);
        let pos = area.left_center() - vec2(0., text.size().y / 2.);
        ui.painter_at(area).galley(pos, text, color);
    }

    // 初回にバーが現れる場合、縦位置は表示領域が確定してから復元する。
    pub fn finish(&mut self, ui: &Ui) -> bool {
        let limit = if self.measured > 0.5 {
            self.measured.ceil()
        } else {
            0.
        };
        let appeared = self.limit == 0. && limit > 0.;
        if self.limit != limit {
            self.limit = limit;
            self.offset = self.offset.min(limit);
            ui.ctx().request_repaint();
        }
        appeared
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput, Shape};

    const LONG: &str = "long-folder-0123456789-0123456789-0123456789-0123456789";

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn the_shared_offset_stops_at_each_title_end_and_resets_when_it_fits() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let draw = |offset, width| {
            let mut titles = Titles {
                offset,
                ..Default::default()
            };
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                for (i, text) in [LONG, "medium-folder-0123456789", "A"]
                    .into_iter()
                    .enumerate()
                {
                    titles.paint(
                        ui,
                        rect(20., i as f32 * 34., width, 30.),
                        text.into(),
                        Color::BLACK,
                        true,
                    );
                }
                titles.finish(ui);
            });
            output.textures_delta.clear();
            let positions = output
                .shapes
                .iter()
                .filter_map(|item| match &item.shape {
                    Shape::Text(text) => Some((text.pos.x, text.galley.elided)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (positions, titles.limit)
        };
        let (start, max) = draw(0., 84.);
        assert!(max > 0.);
        assert_eq!(start, [(20., true), (20., true), (20., false)]);
        let (end, _) = draw(max, 84.);
        assert!(end[0].0 < end[1].0 && end[1].0 < 20.);
        assert_eq!(end[2], (20., false));
        assert!(end.iter().all(|(_, elided)| !elided));
        let (wide, max) = draw(max, 900.);
        assert_eq!(max, 0.);
        assert_eq!(wide, [(20., false); 3]);
    }

    #[test]
    fn dragging_title_bar_keeps_vertical_scroll_and_tab_targets_fixed() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let mut app = Explorer::create(None);
        app.vertical = true;
        app.tabs[0].history.visit(PathBuf::from(LONG));
        for id in 1..12 {
            let mut tab = Explorer::create(None).tabs.remove(0);
            tab.id = id;
            tab.locked = id == 1;
            tab.history
                .visit(PathBuf::from(if id == 1 { LONG } else { "B" }));
            app.tabs.push(tab);
        }
        app.tab_scroll = 34.;
        let mut strip = Strip::default();
        let draw = |app: &mut Explorer, strip: &mut Strip, events| {
            let mut messages = Vec::new();
            let input = RawInput {
                screen_rect: Some(rect(0., 0., 600., 300.)),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                let palette = Palette::themed(false, app.preferences.scheme);
                strip.draw(
                    ui,
                    app,
                    palette,
                    Rect::NOTHING,
                    Some(rect(0., 0., 200., 280.)),
                    &mut messages,
                );
            })
            .textures_delta
            .clear();
            messages
        };
        for _ in 0..3 {
            assert!(draw(&mut app, &mut strip, vec![]).is_empty());
        }
        let before = strip.areas.clone();
        let start = pos2(18., 269.);
        let end = pos2(145., 269.);
        assert!(!strip.zone.unwrap().contains(start));
        assert!(strip.target(start).is_none());
        for events in [
            vec![Event::PointerMoved(start)],
            vec![button(start, true)],
            vec![Event::PointerMoved(end)],
            vec![button(end, false)],
            vec![],
        ] {
            assert!(draw(&mut app, &mut strip, events).is_empty());
            assert!(strip.drag.is_none());
        }
        assert!(strip.titles.offset > 0.);
        assert_eq!(app.tab_scroll, 34.);
        assert_eq!(before, strip.areas);
        // 横スクロール後もロック表示は反応せず、次の行の閉じるボタンは同じ位置。
        let click = |app: &mut Explorer, strip: &mut Strip, pos| {
            draw(
                app,
                strip,
                vec![Event::PointerMoved(pos), button(pos, true)],
            );
            draw(app, strip, vec![button(pos, false)])
        };
        let action = |i: usize| before[i].1.right_center() + vec2(12., 0.);
        assert!(click(&mut app, &mut strip, action(1)).is_empty());
        assert!(matches!(
            click(&mut app, &mut strip, action(2)).as_slice(),
            [Message::CloseTab(2)]
        ));
        assert!(matches!(
            click(&mut app, &mut strip, before[1].1.center()).as_slice(),
            [Message::Switch(Some(1))]
        ));
    }
}
