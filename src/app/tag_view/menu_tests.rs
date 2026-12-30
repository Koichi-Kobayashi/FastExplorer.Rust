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
    assert_eq!(f.app.tag_view.as_ref().unwrap().selected, Some(1));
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
