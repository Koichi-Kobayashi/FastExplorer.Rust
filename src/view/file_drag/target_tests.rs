//! 合成した行と入力だけでドロップ先と準備要求を検査する。Shellには渡さない。
use super::*;
use crate::{app::sections::Section, view::Column};
use egui::{Modifiers, pos2};
use fast_explorer::entries::Entry;
use std::{path::Path, sync::Arc};

fn grouped(full_row: bool) -> (Explorer, Columns, Rect) {
    let mut app = Explorer::create(None);
    let tab = &mut app.tabs[0];
    tab.history.visit(r"C:\受取".into());
    tab.entries = Arc::new(vec![
        Entry::new("子".into(), 0x10, 0, 0),
        Entry::new("資料.txt".into(), 0, 0, 0),
    ]);
    let order = Arc::get_mut(&mut tab.order).unwrap();
    order.visible = Arc::new(vec![0, 1]);
    order.sections = ["フォルダー", "文書"]
        .into_iter()
        .enumerate()
        .map(|(start, label)| Section {
            row: start * 2,
            label: label.into(),
            count: 1,
            start,
            folded: false,
        })
        .collect();
    tab.offset = tab.row_height() * 0.75;
    tab.horizontal_offset = 25.;
    let list = rect(25., 40., 820., 400.);
    let tab = &app.tabs[0];
    let columns = Columns::new(
        list,
        tab.font_size,
        app.current_layout(),
        app.columns.widths(tab.folder_key),
        full_row,
    );
    (app, columns, list)
}

fn areas<'a>(app: &Explorer, columns: &'a Columns, list: Rect) -> Areas<'a> {
    Areas {
        tabs: &[],
        list,
        body: list.with_max_x(list.right() - 15.),
        columns,
        external: None,
        colors: Palette::themed(false, app.preferences.scheme),
    }
}

#[test]
fn drop_skips_group_headers_and_targets_folders_only_in_the_name_column() {
    for full_row in [false, true] {
        let (app, columns, list) = grouped(full_row);
        let tab = &app.tabs[0];
        let areas = areas(&app, &columns, list);
        let name = list.left() + 30.;
        let other = columns.cell(list, Column::Name).right() + 10. - tab.horizontal_offset;
        let point = |x, line: f32| pos2(x, list.top() + line * tab.row_height() - tab.offset);
        let parent = Path::new(r"C:\受取");
        for x in [name, other, areas.body.right() - 2.] {
            // 先頭は一部だけ見える見出し。以降はフォルダー、見出し、ファイル、余白。
            for line in [0.875, 2.5] {
                assert!(areas.target(&app, point(x, line)).is_none());
            }
            for line in [3.5, 4.5] {
                assert_eq!(areas.target(&app, point(x, line)).unwrap().folder, parent);
            }
        }
        assert_eq!(
            areas.target(&app, point(name, 1.5)).unwrap().folder,
            parent.join("子")
        );
        assert_eq!(
            areas.target(&app, point(other, 1.5)).unwrap().folder,
            parent
        );
        assert!(matches!(
            areas.hit(tab, point(other, 1.5)),
            Some(Hit::Background)
        ));
        assert!(areas.target(&app, point(list.right() - 2., 1.5)).is_none());
    }
}

#[test]
fn outbound_drag_invalidates_pending_shell_request_on_focus_loss_escape_or_reorder() {
    for interrupt in [
        Some(Event::WindowFocused(false)),
        Some(Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }),
        None,
    ] {
        let (mut app, columns, list) = grouped(true);
        let ctx = egui::Context::default();
        let mut drag = FileDrag::default();
        let mut frame = |app: &Explorer, events| {
            let mut out = Vec::new();
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(rect(0., 0., 960., 500.)),
                    events,
                    ..Default::default()
                },
                |ui| drag.update(ui, app, areas(app, &columns, list), &mut out),
            )
            .textures_delta
            .clear();
            out
        };
        let tab = &app.tabs[0];
        let from = list.left_top() + vec2(30., 3.5 * tab.row_height() - tab.offset);
        let outside = Event::PointerMoved(pos2(1020., 170.));
        let start = frame(
            &app,
            vec![
                Event::PointerButton {
                    pos: from,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
                outside.clone(),
            ],
        );
        let [Message::PrepareDrag(token, _, _, 1)] = start.as_slice() else {
            panic!("外部への準備要求がありません")
        };
        assert_eq!(token.strong_count(), 1);
        if interrupt.is_none() {
            app.tabs[0].order_revision += 1;
        }
        assert!(frame(&app, interrupt.into_iter().collect()).is_empty());
        assert!(token.upgrade().is_none());
        assert!(frame(&app, vec![outside]).is_empty());
    }
}
