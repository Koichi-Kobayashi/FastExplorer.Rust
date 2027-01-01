//! 操作バーの配置。ペインが狭いときも絞り込みを残し、入りきらない操作を「…」にまとめる。
use super::*;
use crate::preferences::toolbar::Button::{self, *};

struct Bar<'a> {
    app: &'a Explorer,
    tab: &'a Tab,
    ready: bool,
    count: usize,
    saved: bool,
    split: bool,
}

impl Bar<'_> {
    fn enabled(&self, b: Button) -> bool {
        let history = &self.tab.history;
        match b {
            Back => self.tab.can_go_back(),
            Up => history.parent().is_some(),
            Forward => history.forward().is_some(),
            Refresh => history.location().is_some(),
            Favorite => {
                (self.ready || history.is_home())
                    && self.app.library_ready
                    && self
                        .app
                        .edit
                        .as_ref()
                        .is_none_or(|e| matches!(e.kind, EditKind::Rename(_)))
            }
            Split | View => true,
            Copy | Cut | Recycle => self.ready && self.count > 0,
            Rename => self.ready && self.count == 1,
            _ => self.ready,
        }
    }
    fn title(&self, b: Button) -> &'static str {
        match b {
            Favorite if self.tab.history.is_home() => tr("お気に入り"),
            Favorite if self.saved => tr("お気に入りの編集"),
            Favorite => tr("お気に入りに追加"),
            Split if self.split => tr("分割を解除"),
            _ => b.label(),
        }
    }
    fn run(&self, b: Button, out: &mut Vec<Message>) {
        let message = match b {
            Back => Message::History(Direction::Back),
            Up => Message::Up,
            Forward => Message::History(Direction::Forward),
            Refresh => Message::Refresh,
            Favorite => Message::Favorites(self.tab.history.current().map(Path::to_owned)),
            Split => Message::ToggleSplit,
            Preview => Message::Keyboard(keyboard::Key::Preview),
            View => {
                let Some(pos) = context_menu::cursor_position() else {
                    return;
                };
                Message::ViewMenu(pos)
            }
            CopyPath => Message::Action(Action::CopyPath),
            Folder => Message::Action(Action::Create(NewItem::Folder)),
            Text => Message::Action(Action::Create(NewItem::TextFile)),
            Copy => Message::Action(Action::Copy),
            Cut => Message::Action(Action::Cut),
            Paste => Message::Action(Action::Paste),
            Rename => Message::Action(Action::Rename),
            Recycle => Message::Action(Action::Recycle),
        };
        out.push(message);
    }
}

// 幅はDPI補正後の単位。最大200の検索欄と、右端の「…」の領域を別々に確保する。
fn layout(area: Rect, requested: usize) -> (usize, Rect, Rect) {
    let count = requested.min(((area.width() - 150.0) / 35.0).floor() as usize);
    let x = area.left() + 8.0 + 35.0 * count as f32 + 8.0;
    let y = area.top() + 6.0;
    let more = rect(area.right() - 40.0, y, 32.0, 32.0);
    (
        count,
        rect(x, y, (more.left() - 8.0 - x).clamp(0., 200.), 32.),
        more,
    )
}

pub(super) fn draw(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    r: Rect,
    split: bool,
    out: &mut Vec<Message>,
) -> Rect {
    let tab = &app.tabs[app.active];
    let current = tab.history.current();
    let bar = Bar {
        app,
        tab,
        split,
        saved: current.is_some_and(|path| app.library.find(path).is_some()),
        count: tab.selection.count(tab.order.visible.len()),
        ready: !tab.loading
            && !tab.filtering()
            && !app.busy
            && current.is_some()
            && app
                .edit
                .as_ref()
                .is_none_or(|e| matches!(e.kind, EditKind::Filter | EditKind::Rename(_))),
    };
    let buttons = &app.preferences.toolbar;
    let home = tab.history.is_home() || tab.history.special().is_some();
    let allowed =
        |b: &Button| !home || matches!(b, Back | Up | Forward | Refresh | Favorite | Split);
    let wanted = buttons
        .ordered()
        .take(buttons.count())
        .filter(allowed)
        .count();
    let (count, field, more) = layout(r, wanted);
    let mut ordered = buttons.ordered().filter(allowed).peekable();
    for (i, b) in ordered.by_ref().take(count).enumerate() {
        let area = rect(r.left() + 8.0 + i as f32 * 35.0, field.top(), 32., 32.);
        let enabled = bar.enabled(b);
        let title = bar.title(b);
        let response = if enabled {
            hit(ui, area, ui.scope_id().with(("operation", title)), title)
        } else {
            ui.interact(
                area,
                ui.scope_id().with(("operation", title)),
                Sense::hover(),
            )
        };
        let active = match b {
            Preview => tab.preview.is_some(),
            View => tab.mode != grid::Mode::Details,
            Split => split,
            _ => false,
        };
        if active || (enabled && response.hovered()) {
            ui.painter()
                .rect_filled(area, 5, if active { p.selection } else { p.hover });
        }
        let icon = if b == Favorite && bar.saved {
            '\u{e735}'
        } else {
            b.icon()
        };
        glyph(
            ui,
            area,
            icon,
            if enabled {
                p.text
            } else {
                p.muted.gamma_multiply(0.42)
            },
            16.,
        );
        if enabled && (response.clicked() || (b == View && response.secondary_clicked())) {
            bar.run(b, out);
        }
        response.on_hover_text(title);
    }
    if ordered.peek().is_some() {
        let response = hit(
            ui,
            more,
            ui.scope_id().with("toolbar-more"),
            tr("その他の操作"),
        )
        .on_hover_text(tr("その他の操作"));
        if response.hovered() {
            ui.painter().rect_filled(more, 5, p.hover);
        }
        glyph(ui, more, '\u{e712}', p.text, 16.);
        egui::Popup::menu(&response).show(|ui| {
            ui.spacing_mut().item_spacing = vec2(4., 3.);
            for b in ordered {
                if ui
                    .add_enabled(bar.enabled(b), egui::Button::new(bar.title(b)).frame(false))
                    .clicked()
                {
                    ui.close();
                    bar.run(b, out);
                }
            }
        });
    }
    field
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_filter_is_distinct_and_can_be_cleared_in_a_narrow_pane() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut app = Explorer::create(None);
        app.tabs[0].history.visit(r"C:\一覧".into());
        let area = rect(10., 10., 340., COMMANDS);
        for dark in [false, true] {
            let p = Palette::new(dark);
            let draw = |app: &Explorer, events| {
                let mut actions = Vec::new();
                let mut frame = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        command_bar(ui, app, p, area, false, true, &mut actions);
                    },
                );
                frame.textures_delta.clear();
                let (field, border) = frame
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Rect(field)
                            if field.rect.width() > 60.
                                && field.rect.height() == 32.
                                && field.stroke.width > 0. =>
                        {
                            Some((field.rect, field.stroke.color))
                        }
                        _ => None,
                    })
                    .expect("絞り込み欄");
                (field, border, actions)
            };
            app.tabs[0].filter.clear();
            let (before, normal, _) = draw(&app, vec![]);
            assert_eq!(normal, p.stroke);
            app.tabs[0].filter = "前回の長い検索条件で一致しない*.log".into();
            let (field, border, _) = draw(&app, vec![]);
            assert_eq!(before, field);
            assert_eq!(border, p.accent);
            let pos = pos2(field.right() - 15., field.center().y);
            let click = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let (_, _, actions) = draw(
                &app,
                vec![egui::Event::PointerMoved(pos), click(true), click(false)],
            );
            assert!(matches!(actions.as_slice(), [Message::ClearFilter]));
        }
    }

    #[test]
    fn keeps_search_and_more_separate_in_split_view() {
        for width in [180., 250., 332., 470., 640., 960.] {
            let r = rect(240., 0., width, 44.);
            let (n, field, more) = layout(r, 9);
            assert!(field.width() >= 78. && field.width() <= 200.);
            assert!(field.right() < more.left() && more.right() <= r.right());
            assert!(field.left() > r.left() + 35. * n as f32);
            if width >= 640. {
                assert_eq!(n, 9);
                assert_eq!(field.width(), 200.);
            }
        }
    }
}
