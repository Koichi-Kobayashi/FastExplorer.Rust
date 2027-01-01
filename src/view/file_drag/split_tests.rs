//! 左右の描画を実際の順序で通し、転送要求だけを取り出す。Shellや転送実行には渡さない。
use super::*;
use crate::{
    file_drop::Items,
    view::{Screen, install_fonts},
    worker::Workers,
};
use egui::{Modifiers, UiBuilder, pos2};
use fast_explorer::entries::Entry;
use std::{fs, io, path::Path, sync::Arc};

struct Pane {
    app: Explorer,
    view: Screen,
}

impl Pane {
    fn new(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder.join("受取"))?;
        fs::write(folder.join("資料.txt"), b"test")?;
        let mut app = Explorer::create(None);
        let tab = &mut app.tabs[0];
        tab.history.visit(folder.into());
        tab.entries = Arc::new(vec![
            Entry::new("受取".into(), 0x10, 0, 0),
            Entry::new("資料.txt".into(), 0, 4, 0),
        ]);
        Arc::get_mut(&mut tab.order).unwrap().visible = Arc::new(vec![0, 1]);
        Ok(Self {
            app,
            view: Screen::default(),
        })
    }

    fn row(&self, index: usize) -> Pos2 {
        let list = self.view.swipe_area.unwrap();
        pos2(
            list.left() + 40.,
            list.top() + (index as f32 + 0.5) * self.app.tabs[0].row_height(),
        )
    }
}

fn frame(
    ctx: &egui::Context,
    panes: &mut [Pane; 2],
    source: usize,
    events: Vec<Event>,
) -> Vec<Message> {
    let mut input = egui::RawInput {
        screen_rect: Some(rect(0., 0., 1320., 680.)),
        events,
        ..Default::default()
    };
    panes[source].view.shortcuts(&mut input, ctx);
    let mut out = Vec::new();
    ctx.run_ui(input, |ui| {
        for (i, pane) in panes.iter_mut().enumerate() {
            let bounds = rect(i as f32 * 664., 0., 656., 680.);
            let mut child = ui.new_child(UiBuilder::new().id_salt(i).max_rect(bounds));
            child.set_clip_rect(bounds);
            pane.view.split = true;
            pane.view.inactive = i != source;
            for message in pane.view.draw(&mut child, &mut pane.app) {
                assert!(!matches!(
                    message,
                    Message::DropFiles(_) | Message::PrepareDrag(..)
                ));
            }
        }
        let [left, right] = panes;
        let (from, to) = if source == 0 {
            (left, right)
        } else {
            (right, left)
        };
        out.extend(
            from.view
                .transfer_files(ui, &from.app, &to.view, &mut to.app),
        );
        assert!(
            from.view
                .transfer_files(ui, &from.app, &to.view, &mut to.app)
                .is_none()
        );
    })
    .textures_delta
    .clear();
    out
}

fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    }
}

fn start(from: Pos2, to: Pos2) -> Vec<Event> {
    vec![button(from, true, Modifiers::NONE), Event::PointerMoved(to)]
}

#[test]
fn split_file_drag_uses_the_opposite_folder_row_list_and_tab_in_both_directions() -> io::Result<()>
{
    let temp = tempfile::tempdir()?;
    let folders = [temp.path().join("左"), temp.path().join("右")];
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let workers = Workers::new(ctx.clone());
    for source in [0, 1] {
        let mut panes = [Pane::new(&folders[0])?, Pane::new(&folders[1])?];
        let dest = 1 - source;
        panes[source]
            .app
            .update(Message::Keyboard(crate::keyboard::Key::SelectAll), &workers);
        frame(&ctx, &mut panes, source, vec![]);
        let from = panes[source].row(0);
        let to = panes[dest].row(0);
        // 左右のタブID・行番号が同じでも、別ペインのフォルダー行に渡せる。
        assert!(frame(&ctx, &mut panes, source, start(from, to)).is_empty());
        let messages = frame(
            &ctx,
            &mut panes,
            source,
            vec![button(to, false, Modifiers::CTRL)],
        );
        let [Message::DropFiles(transfer)] = messages.as_slice() else {
            panic!("フォルダー行への転送要求なし")
        };
        assert_eq!(transfer.destination, folders[dest].join("受取"));
        assert_eq!(transfer.effect, Effect::Copy);
        assert!(
            transfer
                .tab_probe
                .as_ref()
                .is_some_and(|probe| probe.matches(transfer))
        );
        let Items::Selection(selected) = &transfer.items else {
            panic!("選択が失われました")
        };
        assert_eq!(
            selected.clone().collect(),
            [
                folders[source].join("受取"),
                folders[source].join("資料.txt")
            ]
        );

        let list = panes[dest].view.swipe_area.unwrap().center();
        let tab = panes[dest].view.tab_rect(0).center();
        for point in [list, tab] {
            let mut events = start(from, point);
            events.push(button(point, false, Modifiers::NONE));
            let messages = frame(&ctx, &mut panes, source, events);
            assert!(matches!(messages.as_slice(), [Message::DropFiles(t)]
                if t.destination == folders[dest] && t.effect == Effect::Move && t.tab_probe.is_some()));
        }
        assert_eq!(fs::read_dir(folders[dest].join("受取"))?.count(), 0);
        assert_eq!(fs::read(folders[source].join("資料.txt"))?, b"test");
    }
    Ok(())
}

#[test]
fn split_file_drag_scrolls_only_the_destination_body_until_release() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let locations = [temp.path().join("左"), temp.path().join("右")];
    for source in [0, 1] {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let dest = 1 - source;
        let mut panes = [Pane::new(&locations[0])?, Pane::new(&locations[1])?];
        let tab = &mut panes[dest].app.tabs[0];
        let entries = Arc::get_mut(&mut tab.entries).unwrap();
        entries.extend((2..100).map(|i| Entry::new(format!("資料{i}.txt").into(), 0, 0, 0)));
        Arc::get_mut(&mut tab.order).unwrap().visible = Arc::new((0..100).collect());
        frame(&ctx, &mut panes, source, vec![]);
        let from = panes[source].row(1);
        let body = panes[dest].view.list_body();
        let list = panes[dest].view.swipe_area.unwrap();
        assert!(body.bottom() < list.bottom());
        let bottom = pos2(body.center().x, body.bottom() - 1.);
        let top = pos2(bottom.x, body.top() + 1.);
        let bar = pos2(bottom.x, (list.bottom() + body.bottom()) / 2.);
        let mut advance = |events| {
            assert!(frame(&ctx, &mut panes, source, events).is_empty());
            assert_eq!(panes[source].app.tabs[0].offset, 0.);
            panes[dest].app.tabs[0].offset
        };
        let down = advance(start(from, bottom));
        assert!(down > 0.);
        assert_eq!(advance(vec![Event::PointerMoved(bar)]), down);
        assert!(advance(vec![Event::PointerMoved(top)]) < down);
        let before_release = advance(vec![Event::PointerMoved(bottom)]);
        let messages = frame(
            &ctx,
            &mut panes,
            source,
            vec![button(bottom, false, Modifiers::CTRL)],
        );
        assert!(matches!(messages.as_slice(), [Message::DropFiles(t)]
            if t.destination == locations[dest] && t.effect == Effect::Copy));
        assert!(frame(&ctx, &mut panes, source, vec![]).is_empty());
        assert_eq!(panes[dest].app.tabs[0].offset, before_release);
    }
    Ok(())
}

#[test]
fn split_file_drag_cancels_on_escape_stale_source_or_changed_destination() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let left = temp.path().join("元");
    let mut panes = [Pane::new(&left)?, Pane::new(&temp.path().join("先"))?];
    frame(&ctx, &mut panes, 0, vec![]);
    let from = panes[0].row(1);
    let to = panes[1].view.swipe_area.unwrap().center();
    let release = || vec![button(to, false, Modifiers::NONE)];
    frame(&ctx, &mut panes, 0, start(from, to));
    panes[0].app.tabs[0].order_revision += 1;
    assert!(frame(&ctx, &mut panes, 0, release()).is_empty());
    frame(&ctx, &mut panes, 0, start(from, to));
    panes[1].app.tabs[0].request.advance();
    assert!(frame(&ctx, &mut panes, 0, release()).is_empty());
    frame(&ctx, &mut panes, 0, start(from, to));
    frame(
        &ctx,
        &mut panes,
        0,
        vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    assert!(frame(&ctx, &mut panes, 0, release()).is_empty());
    panes[1].app.tabs[0].history.visit(left);
    let mut events = start(from, to);
    events.extend(release());
    assert!(frame(&ctx, &mut panes, 0, events).is_empty());
    Ok(())
}
