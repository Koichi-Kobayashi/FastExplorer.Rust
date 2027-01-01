//! タブのドラッグ中だけ有効な分割線と、縦タブ端での自動スクロール。
use super::*;

pub(super) fn tooltip<'a>(path: &Path, tags: impl Iterator<Item = &'a str>) -> String {
    let mut tip = path.to_string_lossy().into_owned();
    for (i, name) in tags.enumerate() {
        if i == 0 {
            tip.push_str("\n\n");
            tip.push_str(tr("タグ"));
        }
        tip.push('\n');
        tip.push_str(name);
    }
    tip
}

pub(super) fn splitter(
    ui: &Ui,
    from: &mut Explorer,
    to: &mut Explorer,
    unit: TabUnit,
    divider: Rect,
    released: bool,
) -> bool {
    let TabUnit::Single(id) = unit else {
        return false;
    };
    if from.vertical
        || to.vertical
        || from.busy
        || to.busy
        || from.edit.is_some()
        || to.edit.is_some()
        || from.modal_open()
        || to.modal_open()
        || !ui.is_enabled()
    {
        return false;
    }
    let Some(source) = from
        .tabs
        .iter()
        .find(|t| t.id == id && !t.loading && !t.filtering())
    else {
        return false;
    };
    if !released {
        ui.painter()
            .rect_filled(divider, 0, ui.visuals().selection.stroke.color);
        return false;
    }
    // WPFと同じく、移動先で同じロック状態の最初のタブの直前へ挿入する。
    let anchor = to
        .tabs
        .iter()
        .find(|t| t.locked == source.locked)
        .map(|t| (t.id, false));
    from.move_to(unit, to, anchor)
}

impl Strip {
    pub(super) fn edge_scroll(&self, ui: &Ui, app: &mut Explorer, pos: egui::Pos2) {
        if !app.vertical
            || !ui.is_enabled()
            || app.busy
            || app.edit.is_some()
            || self.max_scroll <= 0.
            || self.drag.is_some_and(|(_, start)| start.distance(pos) < 6.)
        {
            return;
        }
        let Some(zone) = self.zone.filter(|z| z.contains(pos)) else {
            return;
        };
        let band = (zone.height() * 0.5).min(24.);
        let direction = if pos.y < zone.top() + band {
            -1.
        } else if pos.y > zone.bottom() - band {
            1.
        } else {
            return;
        };
        let dt = ui.input(|i| i.stable_dt.clamp(1. / 120., 0.05));
        let next = (app.tab_scroll + direction * dt * 340.).clamp(0., self.max_scroll);
        if app.tab_scroll != next {
            app.tab_scroll = next;
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton};

    fn vertical(count: u64) -> Explorer {
        let mut app = Explorer::create(None);
        app.vertical = true;
        app.tabs.extend((1..count).map(|id| {
            let mut tab = Explorer::create(None).tabs.remove(0);
            tab.id = id;
            tab
        }));
        app
    }

    fn button(pos: egui::Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn draw(
        ctx: &egui::Context,
        app: &mut Explorer,
        strip: &mut Strip,
        events: Vec<Event>,
    ) -> Vec<Message> {
        let mut out = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(rect(0., 0., 600., 300.)),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            strip.draw(
                ui,
                app,
                Palette::themed(false, app.preferences.scheme),
                rect(0., 0., 600., TABS),
                Some(rect(0., 0., 200., 280.)),
                &mut out,
            );
        })
        .textures_delta
        .clear();
        out
    }

    #[test]
    fn vertical_drag_scrolls_both_edges_then_appends_outside_group_and_keeps_selection() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let workers = crate::worker::Workers::new(ctx.clone());
        let mut app = vertical(30);
        app.tabs[0].group = Some(7);
        app.groups.insert(7, Default::default());
        app.active = 1;
        let mut strip = Strip::default();
        for _ in 0..2 {
            draw(&ctx, &mut app, &mut strip, vec![]);
        }
        let start = strip.areas[0].1.center();
        let zone = strip.zone.unwrap();
        let end = strip.append.unwrap().center();
        assert!(start.y < zone.bottom() && end.y > zone.bottom());
        draw(
            &ctx,
            &mut app,
            &mut strip,
            vec![
                Event::PointerMoved(start),
                button(start, PointerButton::Primary, true),
            ],
        );
        let top = zone.center_top() + vec2(0., 4.);
        let bottom = zone.center_bottom() - vec2(0., 4.);
        for _ in 0..4 {
            draw(
                &ctx,
                &mut app,
                &mut strip,
                vec![Event::PointerMoved(bottom)],
            );
        }
        let scrolled = app.tab_scroll;
        assert!(scrolled > 0.);
        draw(&ctx, &mut app, &mut strip, vec![Event::PointerMoved(top)]);
        assert!(app.tab_scroll < scrolled);
        let messages = draw(
            &ctx,
            &mut app,
            &mut strip,
            vec![
                Event::PointerMoved(end),
                button(end, PointerButton::Primary, false),
            ],
        );
        assert!(matches!(messages.as_slice(), [Message::AppendTab(0, 29)]));
        app.update(Message::AppendTab(0, 28), &workers);
        assert_eq!(app.tabs[0].id, 0);
        app.tabs[0].locked = true;
        app.update(Message::AppendTab(0, 29), &workers);
        assert_eq!(app.tabs[0].id, 0);
        app.tabs[0].locked = false;
        for message in messages {
            app.update(message, &workers);
        }
        assert_eq!(app.tabs[29].id, 0);
        assert_eq!(app.tabs[29].group, None);
        assert_eq!(app.tabs[app.active].id, 1);
        assert!(app.groups.is_empty());
        draw(&ctx, &mut app, &mut strip, vec![]);
        assert_eq!(app.tab_scroll, strip.max_scroll);
    }

    #[test]
    fn vertical_blank_menu_and_add_button_history_are_distinct_even_with_overflow() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        for count in [1, 30] {
            let mut app = vertical(count);
            let mut strip = Strip::default();
            for _ in 0..2 {
                draw(&ctx, &mut app, &mut strip, vec![]);
            }
            let blank = strip.append.unwrap();
            // 呼び出し側の固定座標でも、短い一覧の追加ボタンは1行目の直後にある。
            let add = if count == 1 {
                pos2(35., TABS + 34. + 12. + 16.)
            } else {
                blank.center_top() - vec2(0., 16.)
            };
            for (pos, is_blank) in [(blank.center(), true), (add, false)] {
                let messages = draw(
                    &ctx,
                    &mut app,
                    &mut strip,
                    vec![
                        Event::PointerMoved(pos),
                        button(pos, PointerButton::Secondary, true),
                        button(pos, PointerButton::Secondary, false),
                    ],
                );
                if is_blank {
                    assert!(matches!(messages.as_slice(), [Message::TabStripMenu]));
                } else {
                    assert!(matches!(messages.as_slice(), [Message::ClosedTabMenu]));
                }
            }
        }
    }

    #[test]
    fn splitter_moves_released_horizontal_tabs_to_the_matching_lock_region() {
        for locked in [false, true] {
            check_splitter(locked);
        }
    }

    fn check_splitter(locked: bool) {
        let mut from = Explorer::create(None);
        let mut to = Explorer::create(None);
        from.tabs[0].history.visit(r"C:\test".into());
        to.tabs[0].locked = true;
        let mut tail = Explorer::create(None).tabs.remove(0);
        tail.id = 51;
        to.tabs.push(tail);
        let ctx = egui::Context::default();
        let divider = rect(300., 0., 4., 240.);
        ctx.run_ui(Default::default(), |ui| {
            let single = TabUnit::Single(0);
            assert!(!splitter(
                ui,
                &mut from,
                &mut to,
                TabUnit::Group(9),
                divider,
                true
            ));
            from.vertical = true;
            assert!(!splitter(ui, &mut from, &mut to, single, divider, true));
            from.vertical = false;
            from.tabs[0].locked = locked;
            assert!(!splitter(ui, &mut from, &mut to, single, divider, false));
            assert_eq!(to.tabs.len(), 2);
            assert!(splitter(ui, &mut from, &mut to, single, divider, true));
        })
        .textures_delta
        .clear();
        assert_eq!(to.active, usize::from(!locked));
        assert_eq!(to.tabs.len(), 3);
        assert!(to.tabs[0].locked);
        assert_eq!(to.tabs[2].id, 51);
        assert_eq!(to.tabs[to.active].locked, locked);
        assert_eq!(
            to.tabs[to.active].history.current(),
            Some(Path::new(r"C:\test"))
        );
    }

    #[test]
    fn tab_tooltip_preserves_path_and_each_assigned_tag_in_order() {
        let path = Path::new(r"C:\テスト");
        assert_eq!(tooltip(path, std::iter::empty()), r"C:\テスト");
        assert_eq!(
            tooltip(path, ["品質", "Home", "Work"].into_iter()),
            format!("C:\\テスト\n\n{}\n品質\nHome\nWork", tr("タグ"))
        );
    }
}
