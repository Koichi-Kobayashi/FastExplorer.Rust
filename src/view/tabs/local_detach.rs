//! 実ウィンドウは開かず、タブを描画してから移動要求が届くところまで検証する。
use super::*;
use egui::{Event, PointerButton, RawInput, ViewportId};

#[test]
fn dragging_out_of_a_window_on_the_left_monitor_respects_dpi_and_cancellation() {
    for vertical in [false, true] {
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            crate::view::install_fonts(&ctx);
            let mut app = Explorer::create(None);
            app.vertical = vertical;
            app.tabs[0].history.visit(PathBuf::from(r"C:\First"));
            let mut tab = Explorer::create(None).tabs.remove(0);
            tab.id = 19;
            tab.history.visit(PathBuf::from(r"C:\Second"));
            app.tabs.push(tab);
            let mut strip = Strip::default();

            let draw = |app: &mut Explorer, strip: &mut Strip, events| {
                let mut input = RawInput {
                    screen_rect: Some(rect(0., 0., 600., 300.)),
                    events,
                    ..Default::default()
                };
                let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
                viewport.inner_rect = Some(rect(-800., 100., 600., 300.));
                viewport.native_pixels_per_point = Some(scale);
                let mut out = Vec::new();
                ctx.run_ui(input, |ui| {
                    strip.draw(
                        ui,
                        app,
                        Palette::themed(false, app.preferences.scheme),
                        rect(0., 0., 600., TABS),
                        vertical.then(|| rect(0., 0., 200., 280.)),
                        &mut out,
                    );
                })
                .textures_delta
                .clear();
                out
            };
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            for _ in 0..2 {
                draw(&mut app, &mut strip, vec![]);
            }
            let end = pos2(-20., 40.);
            for (locked, cancel) in [
                (true, None),
                (false, Some(Event::WindowFocused(false))),
                (
                    false,
                    Some(Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Default::default(),
                    }),
                ),
                (false, None),
            ] {
                app.tabs[1].locked = locked;
                let start = strip
                    .areas
                    .iter()
                    .find(|(i, _)| *i == 1)
                    .unwrap()
                    .1
                    .center();
                let mut messages = draw(
                    &mut app,
                    &mut strip,
                    vec![Event::PointerMoved(start), button(start, true)],
                );
                messages.extend(draw(&mut app, &mut strip, vec![Event::PointerMoved(end)]));
                let cancelled = locked || cancel.is_some();
                if let Some(event) = cancel {
                    messages.extend(draw(&mut app, &mut strip, vec![event]));
                }
                messages.extend(draw(&mut app, &mut strip, vec![button(end, false)]));
                messages.extend(draw(&mut app, &mut strip, vec![]));
                assert!(strip.drag.is_none());
                let moves: Vec<_> = messages
                    .into_iter()
                    .filter_map(|msg| match msg {
                        Message::DetachTab(id, p) => Some((id, p.x, p.y)),
                        Message::MoveTab(..) => panic!("ウィンドウ外では並べ替えない"),
                        _ => None,
                    })
                    .collect();
                if cancelled {
                    assert!(moves.is_empty());
                } else {
                    assert_eq!(
                        moves,
                        [(
                            19,
                            (-820. * scale).round() as i32,
                            (140. * scale).round() as i32
                        )]
                    );
                }
            }
        }
    }
}
