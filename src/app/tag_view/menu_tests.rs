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
    fn selected_all(&mut self) -> TaggedSelection {
        let view = self.app.tag_view.as_mut().unwrap();
        view.table.select_all();
        TaggedSelection {
            rows: view.items.clone().unwrap(),
            selection: view.table.selection.clone(),
        }
    }

    fn new() -> io::Result<Self> {
        Self::pair("B", "資料.txt")
    }

    fn pair(parent: &str, name: &str) -> io::Result<Self> {
        let root = tempfile::tempdir()?;
        let first = root.path().join("A").join("資料.txt");
        let second = root.path().join(parent).join(name);
        for path in [&first, &second] {
            fs::create_dir_all(path.parent().unwrap())?;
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
            || self.app.busy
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
fn tag_rename_edits_one_absolute_path_inline_and_moves_only_its_tags() -> io::Result<()> {
    use crate::{app::EditKind, keyboard::Key, settings::Store};
    let mut f = Fixture::new()?;
    let id = f.app.tags.id_for_key("確認").unwrap();
    let view = f.app.tag_view.as_mut().unwrap();
    view.select(1);
    view.table.horizontal_offset = 200.;
    f.app.update(Message::Keyboard(Key::Rename), &f.workers);
    f.wait();
    let edit = f.app.edit.as_ref().unwrap();
    assert!(matches!(&edit.kind, EditKind::Rename(p) if p == &f.second));
    assert_eq!(edit.text, "資料.txt");
    let ctx = f.workers.ctx();
    view::install_fonts(&ctx);
    let mut screen = view::Screen::default();
    // 名前部分だけが選択され、同名のもう一方の行や拡張子に入力が及ばない。
    for events in [vec![], vec![Event::Text("更新😀".into())]] {
        let mut out = vec![];
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100., 640.),
                )),
                events,
                ..Default::default()
            },
            |ui| out = screen.draw(ui, &mut f.app),
        );
        frame.textures_delta.clear();
        for msg in out {
            f.app.update(msg, &f.workers);
        }
    }
    assert_eq!(f.app.edit.as_ref().unwrap().text, "更新😀.txt");
    let new = f.second.with_file_name("更新😀.txt");
    let root = f.root.path();
    f.app.store = Some(std::rc::Rc::new(Store::start_in(
        f.workers.for_pane(),
        false,
        root.into(),
        root.into(),
    )?));
    f.app.update(Message::Submit, &f.workers);
    f.wait();
    // 通常は設定スレッドから改名後のタグ情報が届く前にも描画が入る。
    f.app.sync_tag_view(&f.workers);
    f.wait();
    assert!(
        f.first.exists() && !f.second.exists() && new.exists(),
        "{}",
        f.app.note
    );
    let limit = Instant::now() + Duration::from_secs(10);
    while !f.app.tags.has(&new, id) {
        assert!(Instant::now() < limit, "{}", f.app.note);
        f.app.poll_settings(&f.workers);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(f.app.tags.has(&f.first, id) && !f.app.tags.has(&f.second, id));
    assert!(f.app.journal.job(false).is_some());
    f.app.sync_tag_view(&f.workers);
    f.wait();
    let rows = f.app.active_tag_view().unwrap().items.as_ref().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|i| i.path.as_ref() == new));
    assert_eq!(f.app.selected_tag_target().as_ref(), Some(&new));
    let table = &f.app.active_tag_view().unwrap().table;
    let selected = table.single_index().unwrap();
    assert_eq!(table.cursor, Some(selected));
    assert_eq!(
        table.order.visible[table.reveal_position.unwrap()],
        selected
    );
    f.app.store = None;
    Ok(())
}

#[test]
fn tag_rename_respects_later_selection_tab_switch_and_replacement() -> io::Result<()> {
    use crate::settings::Store;
    enum Change {
        SelectOther,
        Clear,
        Switch,
        Replace,
    }
    for change in [
        Change::SelectOther,
        Change::Clear,
        Change::Switch,
        Change::Replace,
    ] {
        let mut f = Fixture::new()?;
        let id = f.app.tags.id_for_key("確認").unwrap();
        f.request(1, Action::Rename);
        f.wait();
        let new = f.second.with_file_name("変更.txt");
        f.app
            .update(Message::EditText("変更.txt".into()), &f.workers);
        let root = f.root.path();
        f.app.store = Some(std::rc::Rc::new(Store::start_in(
            f.workers.for_pane(),
            false,
            root.into(),
            root.into(),
        )?));
        f.app.update(Message::Submit, &f.workers);
        f.wait();
        assert!(new.exists() && !f.second.exists());
        match change {
            Change::SelectOther => f.app.tag_view.as_mut().unwrap().select(0),
            Change::Clear => f.app.tag_view.as_mut().unwrap().clear(),
            Change::Switch => {
                let mut tab = Tab::new(2);
                tab.history.visit("tag:確認".into());
                f.app.tabs.push(tab);
                f.app.update(Message::Switch(Some(1)), &f.workers);
            }
            Change::Replace => {}
        }
        let limit = Instant::now() + Duration::from_secs(10);
        while !f.app.tags.has(&new, id) {
            assert!(Instant::now() < limit, "{}", f.app.note);
            f.app.poll_settings(&f.workers);
            std::thread::sleep(Duration::from_millis(2));
        }
        if matches!(change, Change::Replace) {
            fs::rename(&new, new.with_extension("bak"))?;
            fs::write(&new, b"test")?;
        }
        f.app.sync_tag_view(&f.workers);
        f.wait();
        assert_eq!(
            f.app
                .active_tag_view()
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .len(),
            2
        );
        if matches!(change, Change::SelectOther) {
            assert_eq!(f.app.selected_tag_target().as_ref(), Some(&f.first));
        } else {
            assert!(f.app.selected_tag_target().is_none());
        }
        f.app.store = None;
    }
    Ok(())
}

#[test]
fn tag_rename_rejects_changed_selection_and_replaced_parents() -> io::Result<()> {
    let mut f = Fixture::new()?;
    f.request(0, Action::Rename);
    f.wait();
    assert!(f.app.edit.is_some());
    f.app
        .update(Message::EditText("未確定.txt".into()), &f.workers);
    f.app.update(Message::Cancel, &f.workers);
    assert!(f.app.edit.is_none() && !f.app.busy && f.first.exists());
    f.request(0, Action::Rename);
    f.wait();
    f.app
        .update(Message::EditText("変更しない.txt".into()), &f.workers);
    f.app.tag_view.as_mut().unwrap().select(1);
    f.app.update(Message::Submit, &f.workers);
    assert!(!f.app.busy && f.first.exists() && f.second.exists());

    // 元ファイルを丸ごと新しい親へ戻す。名前・サイズ・日時・ファイル ID は全て同じ。
    f.request(0, Action::Rename);
    f.wait();
    let folder = f.first.parent().unwrap();
    let saved = f.root.path().join("元の親");
    fs::rename(folder, &saved)?;
    fs::create_dir(folder)?;
    fs::rename(saved.join(f.first.file_name().unwrap()), &f.first)?;
    f.app
        .update(Message::EditText("変更しない.txt".into()), &f.workers);
    f.app.update(Message::Submit, &f.workers);
    assert!(f.app.busy);
    f.wait();
    assert!(f.first.exists() && f.second.exists());
    assert!(!f.first.with_file_name("変更しない.txt").exists());
    assert!(f.app.journal.job(false).is_none());
    Ok(())
}

#[test]
fn batch_tag_operations_keep_both_parents_and_never_remove_files() -> io::Result<()> {
    let mut f = Fixture::new()?;
    let selected = f.selected_all();
    let view = f.app.tag_view.as_mut().unwrap();
    view.context_select(0);
    assert_eq!(view.table.selection.count(2), 2);
    assert_eq!(view.selected(), Some(0));
    assert!(selected.matches(view));
    let task = Task::default();
    for action in [
        Action::Copy,
        Action::DragCopy,
        Action::Cut,
        Action::Unassign,
    ] {
        assert!(selected.validate(&task, action));
    }
    assert_eq!(selected.paths(), [f.first.clone(), f.second.clone()]);
    let root = f.root.path();
    let original = f.app.tags.id_for_key("確認").unwrap();
    let mut db = sqlite::Database::default();
    let both = db.save(
        root,
        &f.app.tags,
        Edit::Add(
            Tag {
                name: "一括".into(),
                ..Default::default()
            },
            Some(Targets::Tagged(selected.clone())),
        ),
    )?;
    let added = both.id_for_key("一括").unwrap();
    let first = db.save(
        root,
        &both,
        Edit::Assign(added, Targets::Single(f.second.clone()), false),
    )?;
    let (count, assigned) = selected.tag_counts(&first);
    assert_eq!((count, assigned[&added], assigned[&original]), (2, 1, 2));
    let both = db.save(
        root,
        &first,
        Edit::Toggle(added, Targets::Tagged(selected.clone())),
    )?;
    assert_eq!(selected.tag_counts(&both).1[&added], 2);
    let updated = db.save(
        root,
        &both,
        Edit::Assign(original, Targets::Tagged(selected), false),
    )?;
    for path in [&f.first, &f.second] {
        assert!(!updated.has(path, original));
        assert!(updated.has(path, added));
        assert_eq!(fs::read(path)?, b"test");
    }
    Ok(())
}

#[test]
fn stale_tag_selection_and_replaced_member_cancel_the_whole_command() -> io::Result<()> {
    let mut f = Fixture::new()?;
    let selected = f.selected_all();
    let view = f.app.tag_view.as_mut().unwrap();
    view.context_select(0);
    let old = view.action(0, Action::Create);
    view.select(0);
    f.app.update(old, &f.workers);
    assert!(f.app.tag_view.as_ref().unwrap().pending.is_none());
    let task = Task::default();
    let original = f.root.path().join("保留.txt");
    fs::rename(&f.second, &original)?;
    fs::write(&f.second, b"test")?;
    for action in [
        Action::Copy,
        Action::DragCopy,
        Action::Cut,
        Action::Assign(1, false),
    ] {
        assert!(!selected.validate(&task, action));
    }
    assert!(selected.capture_delete(&task).is_err());
    let id = f.app.tags.id_for_key("確認").unwrap();
    let mut db = sqlite::Database::default();
    let edit = Edit::Assign(id, Targets::Tagged(selected), false);
    assert!(db.save(f.root.path(), &f.app.tags, edit).is_err());
    let view = f.app.tag_view.as_mut().unwrap();
    view.select(1);
    let one = TaggedSelection {
        rows: view.items.clone().unwrap(),
        selection: view.table.selection.clone(),
    };
    let edit = Edit::SetTagged(one, [(id, false)].into());
    assert!(db.save(f.root.path(), &f.app.tags, edit).is_err());
    let saved = db.read(f.root.path(), &f.root.path().join("legacy.json"))?;
    assert!(saved.has(&f.first, id) && saved.has(&f.second, id));
    assert!(original.is_file() && f.first.is_file() && f.second.is_file());
    Ok(())
}

#[test]
fn tag_arrows_scroll_the_full_path_without_moving_the_selection() -> io::Result<()> {
    use crate::keyboard::Key;
    let mut f = Fixture::new()?;
    f.app.tag_view.as_mut().unwrap().select(0);
    let initial = f.app.active_tag_view().unwrap().selected();
    assert_eq!(initial, Some(0));
    for (direction, offset) in [(1, 40.), (-1, 0.), (-1, 0.)] {
        f.app
            .update(Message::Keyboard(Key::Horizontal(direction)), &f.workers);
        let view = f.app.active_tag_view().unwrap();
        assert_eq!(view.table.horizontal_offset, offset);
        assert_eq!(view.selected(), initial);
    }
    Ok(())
}

#[test]
fn tag_refresh_preserves_sort_and_scroll_but_does_not_select_a_new_row() -> io::Result<()> {
    use fast_explorer::entries::Column;
    let mut f = Fixture::new()?;
    let message = f.app.tag_view.as_ref().unwrap().sort_request(Column::Size);
    f.app.update(message, &f.workers);
    f.wait();
    let view = f.app.tag_view.as_mut().unwrap();
    view.select(0);
    view.table.offset = 20.;
    view.table.horizontal_offset = 13.;
    let id = view.id.unwrap();
    f.app.tags = Arc::new(sqlite::save(
        f.root.path(),
        Edit::Assign(id, Targets::Single(f.first.clone()), false),
    )?);
    f.app.sync_tag_view(&f.workers);
    f.wait();
    let view = f.app.active_tag_view().unwrap();
    assert_eq!(view.table.sort.column, Column::Size);
    assert_eq!(
        (view.table.offset, view.table.horizontal_offset),
        (20., 13.)
    );
    assert_eq!(view.selected(), None);
    assert_eq!(view.items.as_ref().unwrap()[0].path.as_ref(), f.second);
    Ok(())
}

#[test]
fn tag_full_path_sort_and_marquee_respect_same_name_in_two_locations() -> io::Result<()> {
    let mut f = Fixture::new()?;
    for expected in [[0, 1], [1, 0]] {
        let sort = f.app.active_tag_view().unwrap().sort_request(FULL_PATH);
        f.app.update(sort, &f.workers);
        f.wait();
        let view = f.app.tag_view.as_mut().unwrap();
        assert_eq!(view.table.order.visible.as_slice(), expected);
        view.select_range(0..1, false, false);
        assert_eq!(view.selected(), Some(expected[0]));
        view.select_range(1..2, true, true);
        assert_eq!(view.table.selection.count(2), 2);
        assert_eq!(view.selected(), Some(expected[1]));
        assert!(f.app.tabs[0].entries.is_empty());
        assert_eq!(
            f.app.tabs[0].sort.column,
            fast_explorer::entries::Column::Name
        );
    }
    Ok(())
}

fn drag_screen(
    ctx: &egui::Context,
) -> impl FnMut(&mut Explorer, Vec<Event>) -> (egui::FullOutput, Vec<Message>) + '_ {
    view::install_fonts(ctx);
    let mut screen = view::Screen::default();
    move |app: &mut Explorer, events| {
        let mut out = vec![];
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1780., 720.),
                )),
                events,
                ..Default::default()
            },
            |ui| out = screen.draw(ui, app),
        );
        frame.textures_delta.clear();
        (frame, out)
    }
}

fn locate_text(frame: &egui::FullOutput, label: &str) -> egui::Pos2 {
    frame
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + egui::vec2(5., 6.)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label}"))
}

fn button(pos: egui::Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    }
}

#[test]
fn tag_marquee_and_file_drag_start_on_distinct_cells_and_released_drag_is_ignored() -> io::Result<()>
{
    let mut f = Fixture::new()?;
    let ctx = f.workers.ctx();
    let mut draw = drag_screen(&ctx);
    draw(&mut f.app, vec![]);
    let (frame, _) = draw(&mut f.app, vec![]);
    let locate = |label: &str| locate_text(&frame, label);
    let first = locate(f.first.to_str().unwrap());
    let second = locate(f.second.to_str().unwrap()) + egui::vec2(40., 0.);
    let name = locate("資料.txt");
    let full = locate(tr("フルパス"));
    assert!(full.x > name.x && full.x < locate(tr("サイズ")).x);
    let (_, out) = draw(
        &mut f.app,
        vec![
            Event::PointerMoved(full),
            button(full, true),
            button(full, false),
        ],
    );
    assert!(
        out.iter()
            .any(|m| matches!(m, Message::TagSort(_, FULL_PATH)))
    );
    draw(
        &mut f.app,
        vec![Event::PointerMoved(first), button(first, true)],
    );
    let (_, moving) = draw(&mut f.app, vec![Event::PointerMoved(second)]);
    assert!(
        !moving
            .iter()
            .any(|m| matches!(m, Message::TagSelection(..)))
    );
    draw(&mut f.app, vec![button(second, false)]);
    assert_eq!(f.app.active_tag_view().unwrap().table.selection.count(2), 2);

    // Shell に実データを渡さず、ドロップ済みのメッセージが破棄されることまで確認。
    let end = name + egui::vec2(50., 0.);
    draw(
        &mut f.app,
        vec![Event::PointerMoved(name), button(name, true)],
    );
    let (_, out) = draw(&mut f.app, vec![Event::PointerMoved(end)]);
    assert!(!out.iter().any(|m| matches!(m, Message::TagSelection(..))));
    let outside = egui::pos2(1810., name.y);
    let (_, out) = draw(&mut f.app, vec![Event::PointerMoved(outside)]);
    let drag = out
        .into_iter()
        .find(|m| matches!(m, Message::TagSelection(_, _, 0, Action::DragCopy)))
        .unwrap();
    assert_eq!(f.app.active_tag_view().unwrap().table.selection.count(2), 2);
    let (_, again) = draw(&mut f.app, vec![Event::PointerMoved(outside)]);
    assert!(!again.iter().any(|m| matches!(m, Message::TagSelection(..))));
    draw(&mut f.app, vec![button(outside, false)]);
    f.app.update(drag, &f.workers);
    assert!(f.app.active_tag_view().unwrap().pending.is_none());
    Ok(())
}

#[test]
fn tag_local_drag_copies_only_to_a_folder_name_and_respects_cancellation() -> io::Result<()> {
    use crate::file_drop::{Effect, Items};
    let mut f = Fixture::pair("B", "コピー元.txt")?;
    let folder = f.root.path().join("転送先");
    fs::create_dir(&folder)?;
    let id = f.app.tags.id_for_key("確認").unwrap();
    f.app.tags = Arc::new(sqlite::save(
        f.root.path(),
        Edit::Assign(id, Targets::Single(folder.clone()), true),
    )?);
    f.app.sync_tag_view(&f.workers);
    f.wait();
    let ctx = f.workers.ctx();
    let mut draw = drag_screen(&ctx);
    draw(&mut f.app, vec![]);
    let (frame, _) = draw(&mut f.app, vec![]);
    let start = locate_text(&frame, "コピー元.txt");
    let target = locate_text(&frame, "転送先");
    let full = locate_text(&frame, folder.to_str().unwrap());
    let file = locate_text(&frame, "資料.txt");
    let blank = file + egui::vec2(0., 160.);
    let mut gesture = |app: &mut Explorer, pos, cancel: Option<Event>| {
        draw(app, vec![Event::PointerMoved(start), button(start, true)]);
        let (_, first) = draw(app, vec![Event::PointerMoved(pos)]);
        assert!(
            !first
                .iter()
                .any(|m| matches!(m, Message::TagSelection(..) | Message::DropFiles(_)))
        );
        if let Some(event) = cancel {
            draw(app, vec![event]);
        }
        let (_, mut messages) = draw(app, vec![button(pos, false)]);
        messages.retain(|m| matches!(m, Message::TagSelection(..) | Message::DropFiles(_)));
        messages
    };
    for pos in [file, blank, full] {
        assert!(gesture(&mut f.app, pos, None).is_empty());
    }
    assert!(gesture(&mut f.app, target, Some(Event::WindowFocused(false))).is_empty());
    assert!(
        gesture(
            &mut f.app,
            target,
            Some(Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            })
        )
        .is_empty()
    );
    let messages = gesture(&mut f.app, target, None);
    assert!(
        matches!(messages.as_slice(), [Message::DropFiles(t)] if t.destination == folder
        && matches!(&t.items, Items::Tagged(_)) && t.effect == Effect::Copy && t.tab_probe.is_some())
    );
    // 別フレームの Esc は次の操作を妨げない。Windows では押下と移動が
    // 一緒に届き、解放だけ別になったり、3イベントとも同時に届いたりする。
    for combined in [false, true] {
        draw(
            &mut f.app,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        draw(
            &mut f.app,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        let mut events = vec![button(start, true), Event::PointerMoved(target)];
        if combined {
            events.push(button(target, false));
        }
        let (_, mut out) = draw(&mut f.app, events);
        if !combined {
            assert!(!out.iter().any(|m| matches!(m, Message::DropFiles(_))));
            out = draw(&mut f.app, vec![button(target, false)]).1;
        }
        assert!(
            matches!(out.as_slice(), [Message::DropFiles(t)] if t.destination == folder
            && matches!(&t.items, Items::Tagged(_)) && t.effect == Effect::Copy && t.tab_probe.is_some())
        );
    }
    for message in messages {
        f.app.update(message, &f.workers);
    }
    f.wait();
    assert_eq!(fs::read(folder.join("コピー元.txt"))?, b"test");
    assert_eq!(fs::read_dir(folder)?.count(), 1);
    assert!(f.first.exists() && f.second.exists());
    Ok(())
}

#[test]
fn tag_recycle_checks_every_parent_and_requires_confirmation() -> io::Result<()> {
    use crate::{app::EditKind, keyboard::Key};
    let mut f = Fixture::new()?;
    let selected = f.selected_all();
    let task = Task::default();
    let plan = selected.capture_delete(&task).map_err(io::Error::other)?;
    assert_eq!(plan.paths(), [f.first.clone(), f.second.clone()]);
    f.app.update(Message::Keyboard(Key::Recycle), &f.workers);
    let limit = Instant::now() + Duration::from_secs(10);
    loop {
        assert!(Instant::now() < limit);
        let edit = f.app.edit.as_ref().unwrap();
        let EditKind::Recycle(prompt) = &edit.kind else {
            panic!("ごみ箱の確認が必要です")
        };
        if prompt.ready() {
            break;
        }
        if let Some(message) = f.workers.next() {
            f.app.update(message, &f.workers);
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    // 実際のごみ箱は使わない。ダイアログでキャンセルしファイルを確認。
    f.app.update(Message::Cancel, &f.workers);
    assert!(f.app.edit.is_none() && !f.app.busy);
    assert!(f.first.is_file() && f.second.is_file());
    let folder = f.first.parent().unwrap();
    let id = f.app.tags.id_for_key("確認").unwrap();
    f.app.tags = Arc::new(sqlite::save(
        f.root.path(),
        Edit::Assign(id, Targets::Single(folder.into()), true),
    )?);
    f.app.sync_tag_view(&f.workers);
    f.wait();
    let nested = f.selected_all();
    assert_eq!(nested.paths().len(), 3);
    assert!(nested.capture_delete(&task).is_err());
    Ok(())
}

fn permanent_prompt(f: &mut Fixture) -> (u64, String) {
    use crate::{app::EditKind, keyboard::Key};
    f.app
        .update(Message::Keyboard(Key::PermanentDelete), &f.workers);
    f.wait();
    let edit = f.app.edit.as_ref().unwrap();
    let EditKind::Permanent(prompt) = &edit.kind else {
        panic!("完全削除の確認が必要です")
    };
    assert!(f.first.exists() && f.second.exists());
    (edit.id, prompt.question().1)
}

#[test]
fn tag_permanent_rejects_stale_prompts_and_selection_changes() -> io::Result<()> {
    use crate::keyboard::Key;
    let mut f = Fixture::new()?;
    f.selected_all();
    f.app
        .update(Message::Keyboard(Key::PermanentDelete), &f.workers);
    assert!(f.app.busy);
    f.app.tag_view.as_mut().unwrap().select(1);
    f.wait();
    assert!(f.app.edit.is_none());
    let (old, question) = permanent_prompt(&mut f);
    assert!(question.contains(f.second.to_str().unwrap()));
    f.app.update(Message::Cancel, &f.workers);
    f.selected_all();
    let (id, _) = permanent_prompt(&mut f);
    f.app.update(Message::ConfirmPermanent(old), &f.workers);
    assert!(f.app.modal_open() && !f.app.busy);
    f.app.tag_view.as_mut().unwrap().select(0);
    f.app.update(Message::ConfirmPermanent(id), &f.workers);
    assert!(!f.app.busy && !f.app.modal_open());
    assert!(f.first.exists() && f.second.exists());
    Ok(())
}

#[test]
fn tag_permanent_checks_every_parent_before_deleting_the_first_file() -> io::Result<()> {
    use crate::app::EditKind;
    for replace_parent in [false, true] {
        let mut f = Fixture::new()?;
        f.selected_all();
        let (id, _) = permanent_prompt(&mut f);
        let saved = f.root.path().join("差し替え前");
        if replace_parent {
            let folder = f.second.parent().unwrap();
            fs::rename(folder, &saved)?;
            fs::create_dir(folder)?;
            fs::rename(saved.join(f.second.file_name().unwrap()), &f.second)?;
        } else {
            fs::rename(&f.second, &saved)?;
            fs::write(&f.second, b"test")?;
        }
        f.app.update(Message::ConfirmPermanent(id), &f.workers);
        f.wait();
        assert!(matches!(
            f.app.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::DeleteFailure)
        ));
        assert!(f.first.exists() && f.second.exists());
        assert!(f.app.journal.next(false).is_none());
    }
    Ok(())
}

#[test]
fn tag_permanent_only_removes_confirmed_temp_files_in_mixed_parents() -> io::Result<()> {
    let mut f = Fixture::new()?;
    let unselected = f.first.with_file_name("選択外.txt");
    fs::write(&unselected, b"keep")?;
    f.selected_all();
    let (id, question) = permanent_prompt(&mut f);
    assert!(question.contains('2'));
    f.app.update(Message::ConfirmPermanent(id), &f.workers);
    f.wait();
    assert!(!f.first.try_exists()? && !f.second.try_exists()?);
    assert_eq!(fs::read(&unselected)?, b"keep");
    assert!(f.app.journal.next(false).is_none());
    f.app.sync_tag_view(&f.workers);
    f.wait();
    assert!(
        f.app
            .active_tag_view()
            .unwrap()
            .items
            .as_ref()
            .unwrap()
            .is_empty()
    );
    Ok(())
}

#[test]
fn tag_clipboard_shortcuts_capture_the_selection_before_work_starts() -> io::Result<()> {
    use crate::keyboard::Key;
    let mut f = Fixture::new()?;
    for (key, action) in [(Key::Copy, Action::Copy), (Key::Cut, Action::Cut)] {
        f.selected_all();
        f.app.update(Message::Keyboard(key), &f.workers);
        let view = f.app.tag_view.as_mut().unwrap();
        let pending = view.pending.as_ref().unwrap();
        assert_eq!(pending.action, action);
        assert_eq!(
            pending.batch.as_ref().unwrap().paths(),
            [f.first.clone(), f.second.clone()]
        );
        // 実クリップボードに渡す前に選択解除し、遅延応答も無視されることを検査。
        let token = pending.token.clone();
        view.clear();
        f.app.update(Message::TagRowReady(token, true), &f.workers);
        assert!(!f.app.busy);
    }
    Ok(())
}

#[test]
fn tag_shell_actions_keep_display_order_and_skip_changed_parents() -> io::Result<()> {
    use crate::keyboard::Key;
    let mut f = Fixture::new()?;
    for _ in 0..2 {
        let sort = f.app.active_tag_view().unwrap().sort_request(FULL_PATH);
        f.app.update(sort, &f.workers);
        f.wait();
    }
    for action in [Action::CopyPath, Action::GroupProperties] {
        f.selected_all();
        let view = f.app.tag_view.as_mut().unwrap();
        view.context_select(1);
        let message = if action == Action::GroupProperties {
            assert!(matches!(
                view.action(1, Action::Properties),
                Message::TagSelection(_, _, 1, Action::GroupProperties)
            ));
            Message::Keyboard(Key::Properties)
        } else {
            view.action(1, action)
        };
        f.app.update(message, &f.workers);
        let view = f.app.tag_view.as_mut().unwrap();
        let pending = view.pending.as_ref().unwrap();
        assert_eq!(pending.action, action);
        let selected = pending.batch.as_ref().unwrap();
        assert_eq!(selected.paths(), [f.second.clone(), f.first.clone()]);
        assert!(selected.validate(&Task::default(), action));
        // 同じ行を残して選択件数だけ変えた場合も、古い操作を実行しない。
        let token = pending.token.clone();
        view.select(1);
        f.app.update(Message::TagRowReady(token, true), &f.workers);
        assert!(!f.app.busy && f.app.properties.is_none());
    }
    let selected = f.selected_all();
    let original = f.first.parent().unwrap();
    let moved = f.root.path().join("別の親");
    fs::rename(original, &moved)?;
    fs::create_dir(original)?;
    fs::rename(moved.join("資料.txt"), &f.first)?;
    for action in [Action::GroupProperties, Action::CopyPath] {
        assert!(!selected.validate(&Task::default(), action));
    }
    Ok(())
}

#[test]
fn tag_open_commands_reject_wrong_kinds_and_multiple_selection_before_launch() -> io::Result<()> {
    use crate::context_menu::tagged::{Choice, Menu};
    let mut f = Fixture::new()?;
    let folder = f.first.parent().unwrap();
    let id = f.app.tags.id_for_key("確認").unwrap();
    f.app.tags = Arc::new(sqlite::save(
        f.root.path(),
        Edit::Assign(id, Targets::Single(folder.into()), true),
    )?);
    f.app.sync_tag_view(&f.workers);
    f.wait();
    let rows = f.app.active_tag_view().unwrap().items.clone().unwrap();
    let dir = rows.iter().position(|i| i.directory).unwrap();
    let file = rows.iter().position(|i| !i.directory).unwrap();
    let menu = Menu::build(&rows[dir], None, true, f.app.preferences, &f.app.tags, id).unwrap();
    assert!(menu.has_extensions());
    for expected in [
        Action::NewTab,
        Action::NewWindow,
        Action::Paste,
        Action::Rename,
        Action::Parent,
    ] {
        assert!(
            menu.commands()
                .iter()
                .any(|c| matches!(c, Choice::Action(action) if *action == expected))
        );
    }
    assert!(
        !menu
            .commands()
            .iter()
            .any(|c| matches!(c, Choice::Action(Action::OpenWith)))
    );
    for action in [
        Action::NewWindow,
        Action::Terminal,
        Action::Pin,
        Action::OpenWith,
    ] {
        let (valid, invalid) = if action == Action::OpenWith {
            (file, dir)
        } else {
            (dir, file)
        };
        f.request(invalid, action);
        assert!(f.app.active_tag_view().unwrap().pending.is_none());
        f.selected_all();
        let view = f.app.tag_view.as_mut().unwrap();
        view.context_select(valid);
        let message = view.action(valid, action);
        f.app.update(message, &f.workers);
        assert!(f.app.active_tag_view().unwrap().pending.is_none());
        f.request(valid, action);
        let view = f.app.tag_view.as_mut().unwrap();
        assert_eq!(view.pending.as_ref().unwrap().action, action);
        // 外部アプリや利用者の設定には渡さず、検証待ちで取り消す。
        view.clear();
    }
    Ok(())
}

#[test]
fn external_tag_drop_requires_a_preview_on_the_folder_name_cell() -> io::Result<()> {
    use crate::file_drop::{Effect, ole::test_drop};
    let mut f = Fixture::new()?;
    let folder = f.root.path().join("転送先");
    let source = f.root.path().join("外部.txt");
    fs::create_dir(&folder)?;
    fs::write(&source, b"original")?;
    let id = f.app.tags.id_for_key("確認").unwrap();
    f.app.tags = Arc::new(sqlite::save(
        f.root.path(),
        Edit::Assign(id, Targets::Single(folder.clone()), true),
    )?);
    f.app.sync_tag_view(&f.workers);
    f.wait();
    let ctx = f.workers.ctx();
    view::install_fonts(&ctx);
    let mut screen = view::Screen::default();
    let mut draw = |external| {
        screen.external = external;
        let mut out = vec![];
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1250., 680.),
                )),
                ..Default::default()
            },
            |ui| out = screen.draw(ui, &mut f.app),
        );
        frame.textures_delta.clear();
        out.retain(|m| matches!(m, Message::DropFiles(_)));
        (frame, out)
    };
    draw(None);
    let (frame, _) = draw(None);
    let locate = |label: &str| {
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
    let target = locate("転送先");
    let file = locate("資料.txt");
    let path = locate(folder.to_str().unwrap());
    let blank = file + egui::vec2(0., 150.);
    for (start, end) in [
        (file, file),
        (path, path),
        (blank, blank),
        (file, target),
        (target, file),
    ] {
        let mut drag = test_drop(start, &source, &folder, false);
        drag.released = false;
        assert!(draw(Some(drag.clone())).1.is_empty());
        drag.pos = end;
        drag.released = true;
        assert!(draw(Some(drag)).1.is_empty());
    }
    for effect in [Effect::Copy, Effect::Move] {
        let mut drag = test_drop(target, &source, &folder, effect == Effect::Move);
        drag.released = false;
        assert!(draw(Some(drag.clone())).1.is_empty());
        drag.released = true;
        let (_, messages) = draw(Some(drag.clone()));
        assert!(matches!(messages.as_slice(), [Message::DropFiles(t)]
            if t.destination == folder && t.effect == effect && t.tab_probe.is_some()));
        assert!(draw(Some(drag)).1.is_empty());
    }
    // メッセージの発行まで検証し、実際のシェル転送は行わない。
    assert_eq!(fs::read(source)?, b"original");
    assert_eq!(fs::read_dir(folder)?.count(), 0);
    Ok(())
}

#[test]
fn right_click_uses_the_clicked_tag_result_even_when_names_are_identical() -> io::Result<()> {
    use crate::context_menu::tagged::{Choice, Menu};
    let mut f = Fixture::new()?;
    f.app
        .preferences
        .menu
        .add(crate::preferences::menu::Item::OpenWith);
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
    let (_, messages) = draw(click(row, PointerButton::Secondary));
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::TagSelection(_, _, 1, Action::Menu(..))))
    );
    // ネイティブメニューの組み立てと実行要求を検査する。TrackPopupMenu は呼ばない。
    let (view, item, id) = f.app.tag_row(1).unwrap();
    let menu = Menu::build(item, None, true, f.app.preferences, &f.app.tags, id).unwrap();
    assert!(menu.has_extensions());
    let actions: Vec<_> = menu
        .commands()
        .iter()
        .filter_map(|c| match c {
            Choice::Action(action) => Some(*action),
            _ => None,
        })
        .collect();
    for action in [
        Action::Parent,
        Action::CopyPath,
        Action::Edit,
        Action::Assign(id, false),
        Action::Unassign,
        Action::Properties,
    ] {
        assert!(actions.contains(&action));
    }
    // 「よく使う操作」と通常欄の「別のアプリを選択」の両方が同じ操作へ届く。
    assert_eq!(
        actions.iter().filter(|&&a| a == Action::OpenWith).count(),
        2
    );
    assert!(!actions.contains(&Action::Paste));
    let request = view.action(1, Action::Properties);
    f.app.update(request, &f.workers);
    f.wait();
    assert_eq!(f.app.properties.as_ref().unwrap().path, f.second);
    assert_eq!(f.app.tag_view.as_ref().unwrap().selected(), Some(1));
    assert!(f.app.tabs[0].single_path().is_none());
    Ok(())
}

#[test]
fn mixed_parents_keep_batch_actions_without_offering_an_invalid_shell_menu() -> io::Result<()> {
    use crate::context_menu::tagged::{Choice, Menu};
    let mut f = Fixture::new()?;
    let selected = f.selected_all();
    assert!(!selected.shared_menu_parent());
    assert!(selected.prepare_menu().is_err());
    f.app.tag_view.as_mut().unwrap().context_select(1);
    let (_, item, id) = f.app.tag_row(1).unwrap();
    let menu = Menu::build(
        item,
        Some(&selected),
        selected.shared_menu_parent(),
        f.app.preferences,
        &f.app.tags,
        id,
    )
    .unwrap();
    assert!(!menu.has_extensions());
    assert!(!menu.commands().iter().any(|c| matches!(c, Choice::Classic)));
    for action in [
        Action::Copy,
        Action::CopyPath,
        Action::GroupProperties,
        Action::Toggle(id),
        Action::Unassign,
    ] {
        assert!(
            menu.commands()
                .iter()
                .any(|c| matches!(c, Choice::Action(a) if *a == action))
        );
    }
    Ok(())
}

#[test]
fn tag_shell_menu_binds_same_parent_and_rechecks_identity() -> io::Result<()> {
    use crate::context_menu::tagged::{Choice, Menu};
    let mut f = Fixture::pair("A", "追加.txt")?;
    let selected = f.selected_all();
    assert!(selected.shared_menu_parent());
    f.app.tag_view.as_mut().unwrap().context_select(1);
    let (view, item, id) = f.app.tag_row(1).unwrap();
    let request = view.action(1, Action::Menu(0, 0));
    for hide_legacy in [false, true] {
        let mut prefs = f.app.preferences;
        prefs.hide_legacy = hide_legacy;
        let menu = Menu::build(
            item,
            Some(&selected),
            selected.shared_menu_parent(),
            prefs,
            &f.app.tags,
            id,
        )
        .unwrap();
        assert!(menu.has_extensions());
        let commands = menu.commands();
        assert_eq!(
            commands.iter().any(|c| matches!(c, Choice::Classic)),
            !hide_legacy
        );
        assert!(
            commands
                .iter()
                .any(|c| matches!(c, Choice::Action(Action::GroupProperties)))
        );
        assert!(!commands.iter().any(|c| matches!(
            c,
            Choice::Action(Action::Paste | Action::Properties | Action::OpenWith | Action::Open)
        )));
    }
    assert!(selected.prepare_menu().is_ok());
    fs::rename(&f.first, f.root.path().join("移動済み.txt"))?;
    fs::write(&f.first, b"test")?;
    assert!(selected.prepare_menu().is_err());
    // メニュー要求の後に選択件数だけ変えた場合、同じ行が残っていても無効。
    f.app.tag_view.as_mut().unwrap().select(1);
    f.app.update(request, &f.workers);
    assert!(f.app.tag_view.as_ref().unwrap().pending.is_none());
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
    let (view, _, id) = f.app.tag_row(1).unwrap();
    let one = TaggedSelection {
        rows: view.items.clone().unwrap(),
        selection: view.table.selection.clone(),
    };
    let tags = sqlite::Database::default().save(
        f.root.path(),
        &f.app.tags,
        Edit::SetTagged(one, [(id, false)].into()),
    )?;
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

#[test]
fn local_tag_drag_rechecks_source_and_folder_after_hover() -> io::Result<()> {
    for replace_source in [true, false] {
        let mut f = Fixture::new()?;
        let folder = f.root.path().join("宛先");
        fs::create_dir(&folder)?;
        let id = f.app.tags.id_for_key("確認").unwrap();
        f.app.tags = Arc::new(sqlite::save(
            f.root.path(),
            Edit::Assign(id, Targets::Single(folder.clone()), true),
        )?);
        f.app.sync_tag_view(&f.workers);
        f.wait();
        let ctx = f.workers.ctx();
        let view = f.app.tag_view.as_mut().unwrap();
        let locate = |path: &Path| {
            view.items
                .as_ref()
                .unwrap()
                .iter()
                .position(|i| i.path.as_ref() == path)
                .unwrap()
        };
        let (from, to, other) = (locate(&f.first), locate(&folder), locate(&f.second));
        let selected = view.begin_local_drag(from).unwrap();
        assert!(view.offer_local_copy(&selected, from, None, &ctx).is_none());
        assert!(
            view.offer_local_copy(&selected, other, None, &ctx)
                .is_none()
        );
        let (mut transfer, probe) = view.offer_local_copy(&selected, to, None, &ctx).unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        while !probe.ready() {
            assert!(!probe.rejected() && Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(2));
        }
        // プレビューで許可した後でも同じパスの別実体をコピーしない。
        let old = f.root.path().join("退避");
        if replace_source {
            fs::rename(&f.first, old)?;
            fs::write(&f.first, "別の実体")?;
        } else {
            fs::rename(&folder, old)?;
            fs::create_dir(&folder)?;
        }
        transfer.tab_probe = Some(probe);
        let Message::DropDone(done) = transfer.run(false) else {
            panic!("確認前に拒否")
        };
        assert!(done.result.is_err());
        assert_eq!(fs::read_dir(folder)?.count(), 0);
        assert!(f.first.exists() && f.second.exists());
        view.select(other);
        assert!(!view.holds_drag(&selected));
        assert!(view.offer_local_copy(&selected, to, None, &ctx).is_none());
    }
    Ok(())
}
