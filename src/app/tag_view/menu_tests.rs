use super::*;
use crate::{
    language::tr,
    tags::{Edit, Tag, Targets, sqlite},
    view,
};
use eframe::egui::{self, Event, PointerButton};
use std::{
    fs, io,
    time::{Duration, Instant},
};

struct Fixture {
    root: tempfile::TempDir,
    app: Explorer,
    workers: Workers,
    first: PathBuf,
    second: PathBuf,
}

impl Fixture {
    fn new() -> io::Result<Self> {
        let root = tempfile::tempdir()?;
        let first = root.path().join("A").join("資料.txt");
        let second = root.path().join("B").join("資料.txt");
        for path in [&first, &second] {
            fs::create_dir(path.parent().unwrap())?;
            fs::write(path, b"test")?;
        }
        let tags = sqlite::save(
            root.path(),
            Edit::Add(
                Tag {
                    name: "確認".into(),
                    ..Default::default()
                },
                Some(Targets::Single(first.clone())),
            ),
        )?;
        let id = tags.id_for_key("確認").unwrap();
        let mut app = Explorer::create(None);
        app.tags = Arc::new(sqlite::save(
            root.path(),
            Edit::Assign(id, Targets::Single(second.clone()), true),
        )?);
        let workers = Workers::new(Default::default());
        app.tabs[0].history.visit("tag:確認".into());
        app.sync_tag_view(&workers);
        let mut fixture = Self {
            root,
            app,
            workers,
            first,
            second,
        };
        fixture.wait();
        assert_eq!(
            fixture
                .app
                .tag_view
                .as_ref()
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .len(),
            2
        );
        Ok(fixture)
    }

    fn wait(&mut self) {
        let limit = Instant::now() + Duration::from_secs(10);
        while self
            .app
            .tag_view
            .as_ref()
            .is_some_and(|v| v.loading() || v.pending.is_some())
            || self.app.tabs[self.app.active].loading
        {
            assert!(Instant::now() < limit);
            if let Some(message) = self.workers.next() {
                self.app.update(message, &self.workers);
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    fn request(&mut self, row: usize, action: Action) {
        let view = self.app.tag_view.as_mut().unwrap();
        view.select(row);
        let message = view.action(row, action);
        self.app.update(message, &self.workers);
    }
}

#[test]
fn right_click_uses_the_clicked_tag_result_even_when_names_are_identical() -> io::Result<()> {
    let mut f = Fixture::new()?;
    f.app.tag_view.as_mut().unwrap().select(0);
    let ctx = f.workers.ctx();
    view::install_fonts(&ctx);
    let mut screen = view::Screen::default();
    let mut draw = |events| {
        let mut out = vec![];
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1250., 680.),
                )),
                events,
                ..Default::default()
            },
            |ui| out = screen.draw(ui, &mut f.app),
        );
        frame.textures_delta.clear();
        (frame, out)
    };
    let locate = |frame: &egui::FullOutput, label: &str| {
        frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.pos + egui::vec2(4., 6.))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{label}"))
    };
    let click = |pos, button| {
        let press = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Default::default(),
        };
        vec![Event::PointerMoved(pos), press(true), press(false)]
    };
    draw(vec![]);
    let (frame, _) = draw(vec![]);
    let (_, header) = draw(click(locate(&frame, tr("サイズ")), PointerButton::Primary));
    assert!(
        header
            .iter()
            .any(|m| matches!(m, Message::TagSort(_, fast_explorer::entries::Column::Size)))
    );
    assert!(!header.iter().any(|m| matches!(m, Message::Sort(_))));
    let row = locate(&frame, f.second.to_str().unwrap());
    draw(click(row, PointerButton::Secondary));
    draw(vec![]);
    let (menu, _) = draw(vec![]);
    for label in ["上位フォルダー", "パスをコピー", "タグの割り当てを編集"] {
        locate(&menu, tr(label));
    }
    locate(&menu, &format!("{} (確認)", tr("選択項目から外す")));
    let pos = locate(&menu, tr("プロパティ"));
    let (_, messages) = draw(click(pos, PointerButton::Primary));
    let request = messages
        .into_iter()
        .find(|m| matches!(m, Message::TagRow(_, 1, Action::Properties)))
        .unwrap();
    f.app.update(request, &f.workers);
    f.wait();
    assert_eq!(f.app.properties.as_ref().unwrap().path, f.second);
    assert_eq!(f.app.tag_view.as_ref().unwrap().selected(), Some(1));
    assert!(f.app.tabs[0].single_path().is_none());
    Ok(())
}

#[test]
fn tag_menu_rejects_removed_replaced_and_superseded_rows() -> io::Result<()> {
    let mut f = Fixture::new()?;
    f.request(0, Action::Properties);
    f.app.tag_view.as_mut().unwrap().select(1);
    f.request(1, Action::Edit);
    f.wait();
    assert!(f.app.properties.is_none() && f.app.tag_dialog.is_some());
    f.app.tag_dialog = None;
    f.request(0, Action::Properties);
    f.app.tags = Arc::new(Tags::default());
    f.wait();
    assert!(f.app.properties.is_none());
    for replace in [false, true] {
        let mut f = Fixture::new()?;
        fs::rename(&f.first, f.root.path().join("original.txt"))?;
        if replace {
            fs::write(&f.first, b"test")?;
        }
        f.request(0, Action::Properties);
        f.wait();
        assert!(f.app.properties.is_none());
        assert!(f.app.tag_view.is_none());
    }
    Ok(())
}

#[test]
fn tag_row_removal_and_open_parent_use_only_the_selected_absolute_path() -> io::Result<()> {
    let mut f = Fixture::new()?;
    f.app.tag_view.as_mut().unwrap().select(1);
    assert!(f.app.tag_row(0).is_none());
    assert!(f.app.tag_row(9).is_none());
    let (_, item, id) = f.app.tag_row(1).unwrap();
    let tags = sqlite::Database::default().save(f.root.path(), &f.app.tags, item.unassign(id))?;
    assert!(tags.has(&f.first, id) && !tags.has(&f.second, id));
    assert!(f.first.is_file() && f.second.is_file());
    f.request(0, Action::Parent);
    f.wait();
    assert_eq!(f.app.tabs[0].history.current(), f.first.parent());
    assert_eq!(f.app.tabs[0].single_path(), Some(f.first));
    Ok(())
}

#[test]
fn sort_tag_results_by_metadata_keeps_absolute_selection_and_rejects_old_actions() -> io::Result<()>
{
    use fast_explorer::entries::Column;
    let mut f = Fixture::new()?;
    fs::write(&f.first, b"longer file")?;
    f.app.tag_view = None;
    f.app.sync_tag_view(&f.workers);
    f.wait();
    f.request(0, Action::Properties);
    let view = f.app.active_tag_view().unwrap();
    let stale = view.action(0, Action::Edit);
    let token = view.pending.as_ref().unwrap().token.clone();
    let old = view.ticket.clone();
    let initial = view.items.clone();
    let request = view.sort_request(Column::Size);
    f.app.update(request, &f.workers);
    f.app.update(stale, &f.workers);
    f.app.update(Message::TagRowReady(token, true), &f.workers);
    f.app.update(Message::Tagged(old, initial), &f.workers);
    assert!(f.app.active_tag_view().unwrap().loading());
    f.wait();
    assert!(f.app.properties.is_none() && f.app.tag_dialog.is_none());
    let view = f.app.active_tag_view().unwrap();
    assert_eq!(&*view.table.order.visible, &[1, 0]);
    assert_eq!(view.table.entries[0].size, 11);
    assert_ne!(view.table.entries[0].modified, 0);
    assert_ne!(view.table.entries[0].created, 0);
    assert_eq!(view.selected(), Some(0));
    assert_eq!(f.app.selected_tag_target().as_ref(), Some(&f.first));
    let request = view.sort_request(Column::Size);
    f.app.update(request, &f.workers);
    f.wait();
    let view = f.app.active_tag_view().unwrap();
    assert_eq!(&*view.table.order.visible, &[0, 1]);
    assert_eq!(view.table.sort.column, Column::Size);
    assert!(view.table.sort.descending);
    assert!(f.app.tabs[0].entries.is_empty());
    assert_eq!(f.app.tabs[0].sort.column, Column::Name);
    Ok(())
}

#[test]
fn tag_result_keyboard_and_range_use_visible_order_without_selecting_real_tab_rows()
-> io::Result<()> {
    use crate::keyboard::{Key, Movement};
    use fast_explorer::entries::Column;
    let mut f = Fixture::new()?;
    let extra = f.root.path().join("資料2.txt");
    fs::write(&extra, b"x")?;
    let id = f.app.tags.id_for_key("確認").unwrap();
    f.app.tags = Arc::new(sqlite::save(
        f.root.path(),
        Edit::Assign(id, Targets::Single(extra.clone()), true),
    )?);
    f.app.sync_tag_view(&f.workers);
    f.wait();
    let request = f.app.active_tag_view().unwrap().sort_request(Column::Size);
    f.app.update(request, &f.workers);
    f.wait();
    let view = f.app.tag_view.as_mut().unwrap();
    let order = view.table.order.visible.clone();
    assert_eq!(view.items.as_ref().unwrap()[order[0]].path.as_ref(), extra);
    view.select(order[0]);
    view.click(order[1], false, true);
    assert_eq!(view.table.selection.count(3), 2);
    assert!(!view.table.selection.contains(order[2]));
    view.click(order[0], true, false);
    assert_eq!(view.selected(), Some(order[1]));
    let mut press = |key| f.app.update(Message::Keyboard(key), &f.workers);
    press(Key::SelectAll);
    press(Key::Enter);
    press(Key::FocusRow(Movement::Last));
    press(Key::ToggleRow);
    let view = f.app.active_tag_view().unwrap();
    assert!(view.pending.is_none());
    assert_eq!(view.table.selection.count(3), 2);
    assert!(!view.table.selection.contains(order[2]));
    for key in [
        Key::Move(Movement::First, false),
        Key::Move(Movement::Last, true),
    ] {
        f.app.update(Message::Keyboard(key), &f.workers);
    }
    let view = f.app.active_tag_view().unwrap();
    assert_eq!(view.selected(), Some(order[2]));
    assert_eq!(view.table.selection.count(3), 3);
    assert_eq!(view.table.reveal_position, Some(2));
    f.app
        .update(Message::Keyboard(Key::ClearSelection), &f.workers);
    assert_eq!(f.app.active_tag_view().unwrap().selected(), None);
    assert!(f.app.tabs[0].cursor.is_none());
    assert!(f.app.tabs[0].single_path().is_none());
    Ok(())
}
