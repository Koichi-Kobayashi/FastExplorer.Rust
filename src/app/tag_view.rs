//! タグタブには異なる親フォルダーの項目が並ぶ。通常の一覧とは別に絶対パスを保持する。
use super::{Explorer, Generation, Message, ShellUi, Tab, Tags, Task, Workers};
use crate::journal::{ParentCache, TransferSource, Version};
use fast_explorer::{entries::Entry, navigation::tag_key};
use std::{
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

mod table;
pub use table::{FULL_PATH, Rows};
mod batch;
pub use batch::TaggedSelection;
mod drag;
mod menu;
mod rename;
pub(super) use rename::Rename;

pub struct Item {
    pub path: Arc<Path>,
    pub directory: bool,
    identity: Option<Identity>,
}

#[derive(PartialEq, Eq)]
enum Identity {
    Item(TransferSource),
    Root(Version),
}

impl Identity {
    fn capture(path: &Path, parents: &mut ParentCache) -> Option<Self> {
        if path.parent().is_some() {
            TransferSource::capture(path, parents).map(Self::Item)
        } else {
            Version::read(path).ok().map(Self::Root)
        }
    }
}

impl Item {
    fn read(path: Arc<Path>, parents: &mut ParentCache) -> Option<(Self, Entry)> {
        if !path.is_absolute() || fast_explorer::navigation::virtual_place(&path).is_some() {
            return None;
        }
        let metadata = path.metadata().ok()?;
        let mut entry = Entry::new(
            path.file_name().unwrap_or(path.as_os_str()).to_owned(),
            metadata.file_attributes(),
            metadata.file_size(),
            metadata.last_write_time(),
        );
        entry.created = metadata.creation_time();
        let identity = Identity::capture(&path, parents);
        Some((
            Self {
                path,
                directory: entry.directory,
                identity,
            },
            entry,
        ))
    }

    fn current(&self) -> bool {
        self.identity.is_some()
            && self
                .path
                .metadata()
                .is_ok_and(|m| m.is_dir() == self.directory)
            && Identity::capture(&self.path, &mut ParentCache::default()) == self.identity
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Menu(i32, i32),
    Open,
    OpenWith,
    NewTab,
    NewWindow,
    Terminal,
    Pin,
    Parent,
    CopyPath,
    Copy,
    DragCopy,
    Cut,
    Paste,
    Rename,
    Recycle,
    Permanent,
    Assign(u64, bool),
    Toggle(u64),
    Create,
    Edit,
    Unassign,
    Properties,
    GroupProperties,
}

impl Action {
    // 通常欄と「よく使う操作」は同じ条件で作り、遅れて届いた要求も再確認する。
    // 異なる親にまたがるタグ一覧では、通常タブの親フォルダーを前提とする操作は出さない。
    pub fn available(self, item: &Item, single: bool) -> bool {
        match self {
            Self::OpenWith => single && !item.directory,
            Self::NewTab | Self::NewWindow | Self::Terminal | Self::Pin => single && item.directory,
            Self::Paste => single && item.directory && item.path.parent().is_some(),
            Self::Rename => {
                single
                    && item.path.file_name().is_some_and(|n| n.to_str().is_some())
                    && matches!(item.identity, Some(Identity::Item(_)))
            }
            Self::Parent => single && item.path.parent().is_some(),
            Self::Open | Self::Edit | Self::Properties => single,
            Self::GroupProperties => !single,
            _ => true,
        }
    }
}

struct Pending {
    token: Arc<()>,
    task: Task,
    row: usize,
    action: Action,
    batch: Option<TaggedSelection>,
    sequence: Option<u32>,
    drag: Option<drag::Drag>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.task.cancel();
    }
}

pub struct Results {
    tab: u64,
    request: Generation,
    source: Weak<Tags>,
    ticket: Arc<()>,
    task: Option<Task>,
    pending: Option<Pending>,
    after_rename: Option<rename::Focus>,
    pub id: Option<u64>,
    pub items: Option<Arc<Rows>>,
    // 選択・幅・表示順だけ通常一覧と共用する。実タブの一覧や履歴には項目を入れない。
    pub table: Box<Tab>,
    pub interaction: crate::view::tags::Interaction,
}

impl Results {
    // 画面テスト用。ディスクに大量の同名ファイルやタグ割当を作らず、実際のソートを通す。
    #[cfg(test)]
    pub(crate) fn populate_for_test(&mut self, paths: impl Iterator<Item = PathBuf>, tags: &Tags) {
        let (items, entries) = paths
            .map(|path| {
                let entry = Entry::new(path.file_name().unwrap().to_owned(), 0, 1025, 0);
                (
                    Item {
                        path: path.into(),
                        directory: false,
                        identity: None,
                    },
                    entry,
                )
            })
            .unzip();
        self.table.sort.column = FULL_PATH;
        self.table.sort.descending = false;
        let rows = Rows::new(
            items,
            entries,
            self.table.sort,
            false,
            tags,
            &Task::default(),
        )
        .unwrap();
        self.table.entries = rows.entries.clone();
        self.table.set_order(&rows.order);
        self.items = Some(rows);
    }

    pub fn select(&mut self, row: usize) {
        self.click(row, false, false);
    }

    pub fn action(&self, row: usize, action: Action) -> Message {
        let action = if action == Action::Properties && self.table.single_index().is_none() {
            Action::GroupProperties
        } else {
            action
        };
        if action.batch() {
            return Message::TagSelection(
                self.ticket.clone(),
                self.table.selection.clone(),
                row,
                action,
            );
        }
        Message::TagRow(self.ticket.clone(), row, action)
    }

    pub fn loading(&self) -> bool {
        self.task.is_some()
    }

    pub(super) fn receive(&mut self, ticket: &Arc<()>, items: Option<Arc<Rows>>) {
        if self.task.is_some() && Arc::ptr_eq(&self.ticket, ticket) {
            self.task = None;
            if let Some(items) = items {
                let initial = self.items.is_none();
                self.table.entries = items.entries.clone();
                self.table.set_order(&items.order);
                self.items = Some(items);
                if initial {
                    self.restore_rename_focus();
                }
            }
            self.table.sort = self.table.order.sort;
        }
    }
}

impl Drop for Results {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.cancel();
        }
    }
}

impl Explorer {
    pub(super) fn selected_tag_action(&mut self, action: Action, context: &Workers) -> bool {
        if self.tabs[self.active]
            .history
            .location()
            .and_then(tag_key)
            .is_none()
        {
            return false;
        }
        if let Some(view) = self.active_tag_view()
            && let Some(row) = view.selected()
            && !eframe::egui::Popup::is_any_open(&context.ctx())
        {
            // キーボードのプロパティも右クリックと同じ選択範囲を固定する。
            self.update(view.action(row, action), context);
        }
        true
    }

    // タグの結果行は通常一覧の行番号として扱わない。検証を待つ間にタグ・タブ・
    // 選択のどれかが変わったら、別の項目へ操作を引き継がない。
    fn tag_row(&self, row: usize) -> Option<(&Results, &Item, u64)> {
        let tab = &self.tabs[self.active];
        let view = self.tag_view.as_ref()?;
        let key = tag_key(tab.history.location()?)?;
        let id = view.id?;
        let item = view.items.as_ref()?.get(row)?;
        (view.tab == tab.id
            && view.request == tab.request
            && !tab.loading
            && view.selected() == Some(row)
            && view.source.ptr_eq(&Arc::downgrade(&self.tags))
            && self.tags.id_for_key(key) == Some(id)
            && self.tags.has(&item.path, id))
        .then_some((view, item, id))
    }

    pub(super) fn request_tag_action(
        &mut self,
        ticket: Arc<()>,
        row: usize,
        action: Action,
        ctx: &Workers,
    ) {
        if self.busy || self.edit.is_some() || self.modal_open() {
            return;
        }
        let Some((view, item, _)) = self.tag_row(row) else {
            return;
        };
        if !Arc::ptr_eq(&ticket, &view.ticket)
            || view.loading()
            || !action.available(item, view.table.single_index().is_some())
        {
            return;
        }
        let Some(items) = view.items.clone() else {
            return;
        };
        let batch = action.batch().then(|| TaggedSelection {
            rows: items.clone(),
            selection: view.table.selection.clone(),
        });
        if matches!(action, Action::Recycle | Action::Permanent) {
            if let Some(selected) = batch {
                if action == Action::Permanent {
                    self.prepare_tag_permanent(ticket, selected, ctx);
                } else {
                    self.prepare_tag_recycle(ticket, selected, ctx);
                }
            }
            return;
        }
        let sequence = if action == Action::Paste {
            if view.table.single_index() != Some(row) || !items[row].directory {
                return;
            }
            let sequence =
                unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
            if sequence == 0 {
                return;
            }
            Some(sequence)
        } else {
            None
        };
        let checked = batch.clone();
        let drag = if action == Action::DragCopy {
            let Some(drag) = drag::Drag::begin(&ctx.ctx()) else {
                return;
            };
            Some(drag)
        } else {
            None
        };
        let prepare = drag.clone();
        let token = Arc::new(());
        let reply = token.clone();
        let task = ctx.submit_home(
            move |t| {
                Message::TagRowReady(
                    reply,
                    match checked {
                        Some(selected) => {
                            selected.validate(&t, action)
                                && prepare.is_none_or(|d| d.prepare(&selected, &t))
                        }
                        None => !t.is_cancelled() && items[row].current(),
                    },
                )
            },
            Message::TagRowReady(token.clone(), false),
        );
        if let Some(view) = self.tag_view.as_mut() {
            view.pending = Some(Pending {
                token,
                task,
                row,
                action,
                batch,
                sequence,
                drag,
            });
        }
    }

    pub(super) fn finish_tag_action(&mut self, token: &Arc<()>, valid: bool, ctx: &Workers) {
        use crate::{properties, view::tags::Dialog};
        let Some(pending) = self
            .tag_view
            .as_mut()
            .and_then(|view| view.pending.take_if(|p| Arc::ptr_eq(&p.token, token)))
        else {
            return;
        };
        if self.busy || self.edit.is_some() || self.modal_open() {
            return;
        }
        let Some((view, item, id)) = self.tag_row(pending.row) else {
            return;
        };
        if pending.batch.as_ref().is_some_and(|b| !b.matches(view))
            || !pending
                .action
                .available(item, view.table.single_index().is_some())
        {
            return;
        }
        if pending.drag.as_ref().is_some_and(|d| !d.held(&ctx.ctx())) {
            return;
        }
        if !valid {
            self.note = crate::language::tr("選択内容を確認してください").into();
            self.tag_view = None;
            return;
        }
        let directory = item.directory;
        let path = item.path.as_ref();
        match pending.action {
            Action::Menu(x, y) => {
                if let Some(selected) = pending.batch.clone() {
                    self.show_tag_menu(
                        pending.row,
                        windows::Win32::Foundation::POINT { x, y },
                        selected,
                        ctx,
                    );
                }
            }
            Action::DragCopy => {
                if let Some(drag) = &pending.drag
                    && let Err(error) = drag.start()
                {
                    self.note = format!(
                        "{} {error}",
                        crate::language::tr("操作を完了できませんでした。")
                    );
                }
            }
            Action::GroupProperties => {
                let Some(selected) = pending.batch.clone() else {
                    return;
                };
                if !selected.shared_menu_parent() {
                    self.note =
                        crate::language::tr("同じフォルダーの項目を選択してください").into();
                    return;
                }
                self.prepare_shell(ShellUi::Properties, move || selected.prepare_menu(), ctx);
            }
            action @ (Action::Copy | Action::Cut | Action::CopyPath | Action::OpenWith) => {
                let Some(selected) = pending.batch.clone() else {
                    return;
                };
                self.run_background(
                    move || selected.run_shell(action).map(|()| None),
                    false,
                    ctx,
                );
            }
            Action::Paste => {
                if let Some(sequence) = pending.sequence
                    && let Some(transfer) = item.paste(sequence)
                {
                    self.update(Message::DropFiles(transfer), ctx);
                }
            }
            Action::Rename => self.start_tag_rename(pending.row),
            Action::Assign(other, add) if self.tags.definitions.contains_key(&other) => {
                if let Some(selected) = pending.batch.clone() {
                    self.save_tags(crate::tags::Edit::Assign(
                        other,
                        crate::tags::Targets::Tagged(selected),
                        add,
                    ));
                }
            }
            Action::Toggle(other) => {
                if self.tags.definitions.contains_key(&other)
                    && let Some(selected) = pending.batch.clone()
                {
                    self.save_tags(crate::tags::Edit::Toggle(
                        other,
                        crate::tags::Targets::Tagged(selected),
                    ));
                }
            }
            Action::Assign(..) | Action::Recycle | Action::Permanent => {}
            Action::Create => {
                if let Some(selected) = pending.batch.clone() {
                    self.tag_dialog = Some(Dialog::create(crate::tags::Targets::Tagged(selected)));
                }
            }
            Action::Open if directory => self.navigate(path.into(), ctx),
            Action::Open => self.update(Message::OpenRecent(path.into()), ctx),
            Action::NewTab => self.add_tab(Some(path.into()), ctx),
            Action::NewWindow => self.launch_tab(None, path.into(), false, None, ctx),
            Action::Terminal => self.run(
                fast_explorer::shell::Operation::Terminal(path.into()),
                false,
                ctx,
            ),
            Action::Pin => self.pin_folder(path.into(), ctx),
            Action::Parent if !directory => self.navigate_to(path.into(), true, ctx),
            Action::Parent => {
                if let Some(parent) = path.parent() {
                    self.navigate(parent.into(), ctx);
                }
            }
            Action::Edit => {
                if let Some(selected) = pending.batch.clone()
                    && view.table.single_index().is_some()
                {
                    self.tag_dialog = Some(Dialog::assign_tagged(
                        path.into(),
                        self.tags.clone(),
                        selected,
                    ));
                }
            }
            Action::Unassign => {
                if let Some(selected) = pending.batch.clone() {
                    self.save_tags(crate::tags::Edit::Assign(
                        id,
                        crate::tags::Targets::Tagged(selected),
                        false,
                    ));
                }
            }
            Action::Properties => {
                self.properties = Some(properties::Dialog::load(path.into(), ctx))
            }
        }
    }

    // WPF の SelectedItem と同様に、複数選択中でも編集するのは現在の 1 件だけ。
    // 選択範囲を残したまま、表示中の一覧に含まれている項目から対象を決める。
    fn selected_tag_target(&self) -> Option<PathBuf> {
        let tab = &self.tabs[self.active];
        if tab.loading || tab.filtering() {
            return None;
        }
        if tab.history.location().and_then(tag_key).is_some() {
            let (_, item, _) = self.tag_row(self.tag_view.as_ref()?.selected()?)?;
            return Some(item.path.to_path_buf());
        }
        let rows = &tab.order.visible;
        match tab.selection.count(rows.len()) {
            0 => None,
            1 => tab.single_path(),
            _ => {
                let index = tab
                    .cursor
                    .filter(|i| tab.selection.contains(*i) && rows.contains(i))
                    .or_else(|| rows.iter().copied().find(|&i| tab.selection.contains(i)))?;
                tab.path(index)
            }
        }
    }

    pub(super) fn edit_selected_tags(&mut self, context: &Workers) {
        if !self.selected_tag_action(Action::Edit, context)
            && !self.busy
            && self.edit.is_none()
            && !self.modal_open()
            && !eframe::egui::Popup::is_any_open(&context.ctx())
            && let Some(path) = self.selected_tag_target()
        {
            self.tag_dialog = Some(crate::view::tags::Dialog::assign(path, self.tags.clone()));
        }
    }

    pub fn sync_tag_view(&mut self, workers: &Workers) {
        self.sync_tag_sort(workers);
        // 別窓からのタグ変更などで編集中の行が消えたら、見えない入力欄を残さない。
        if let Some(super::RenameTarget::Tagged(target)) = &self.rename_hint
            && !target.current(self)
        {
            self.cancel_edit();
        }
        let tab = &self.tabs[self.active];
        let Some(key) = tab.history.location().and_then(tag_key) else {
            self.tag_view = None;
            return;
        };
        // 設定スレッドがタグを読み終えたとき、更新時、タブ切り替え時だけ再検索する。
        let source = Arc::downgrade(&self.tags);
        if self.tag_view.as_ref().is_some_and(|v| {
            v.tab == tab.id && v.request == tab.request && v.source.ptr_eq(&source)
        }) {
            return;
        }
        let id = self.tags.id_for_key(key);
        let ticket = Arc::new(());
        let mut table = Box::new(Tab::new(tab.id));
        table.folder_key = tab
            .history
            .location()
            .map(crate::columns::folder_key)
            .unwrap_or_default();
        table.font_size = tab.font_size;
        table.explorer_order = tab.explorer_order;
        let interaction = crate::view::tags::Interaction::default();
        let mut after_rename = None;
        // F5 や別窓のタグ変更で同じ一覧を再構築する場合だけ表示順と位置を継承する。
        // 通常フォルダーへ戻った際の並び順や、古い行の選択を上書きしない。
        if let Some(old) = self.tag_view.as_mut()
            && old.tab == tab.id
            && old.id == id
            && old.table.folder_key == table.folder_key
        {
            table.sort = old.table.sort;
            table.offset = old.table.offset;
            table.horizontal_offset = old.table.horizontal_offset;
            if old.request == tab.request {
                after_rename = old.take_rename_focus(&table);
            }
        }
        let (sort, explorer_order) = (table.sort, table.explorer_order);
        // 未登録キーは空のまま保持する。search(None, ...) は全件検索なので渡さない。
        let task = id.map(|id| {
            let tags = self.tags.clone();
            let token = ticket.clone();
            workers.submit(
                move |task| {
                    let mut parents = ParentCache::default();
                    let (items, entries) = tags
                        .search(Some(id), "")
                        .into_iter()
                        .take_while(|_| !task.is_cancelled())
                        .filter_map(|path| Item::read(path, &mut parents))
                        .unzip();
                    Message::Tagged(
                        token,
                        Rows::new(items, entries, sort, explorer_order, &tags, &task),
                    )
                },
                Message::Tagged(ticket.clone(), None),
            )
        });
        self.tag_view = Some(Results {
            tab: tab.id,
            request: tab.request,
            source,
            ticket,
            task,
            pending: None,
            after_rename,
            id,
            items: id.is_none().then(Arc::default),
            table,
            interaction,
        });
    }
}

#[cfg(test)]
mod menu_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        interop::Shared,
        session::Session,
        tags::{Edit, Tag, Targets, sqlite},
    };
    use std::{
        io,
        time::{Duration, Instant},
    };

    #[test]
    fn ctrl_k_edits_one_selected_item_without_stealing_the_tab_shortcuts() {
        use crate::keyboard::{Key, command};
        use eframe::egui::{Event, Key as K, Modifiers};
        use fast_explorer::entries::{Entry, Sort};
        let press = |key, modifiers, repeat| {
            command(
                &Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    physical_key: None,
                    repeat,
                },
                1,
                1,
            )
        };
        let ctrl = Modifiers::CTRL;
        assert!(matches!(press(K::T, ctrl, false), Some(Key::NewTab)));
        assert!(matches!(
            press(K::T, ctrl | Modifiers::SHIFT, false),
            Some(Key::ReopenTab)
        ));
        assert!(press(K::K, ctrl, true).is_none());
        assert!(press(K::K, ctrl | Modifiers::ALT, false).is_none());
        let key = press(K::K, ctrl, false).unwrap();
        assert!(matches!(key, Key::EditTags));

        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        let open = |app: &mut Explorer| app.update(Message::Keyboard(key), &workers);
        open(&mut app);
        assert!(app.tag_dialog.is_none());
        let tab = app.current();
        tab.history.visit(r"C:\資料".into());
        tab.entries = Arc::new(vec![
            Entry::new("a.txt".into(), 0, 1, 0),
            Entry::new("b.txt".into(), 0, 1, 0),
        ]);
        tab.order = Arc::new(crate::app::ListOrder::new(
            &tab.entries,
            Arc::new(vec![0, 1]),
            Sort::default(),
            String::new(),
            || false,
        ));
        open(&mut app);
        assert!(app.tag_dialog.is_none());
        app.current().select(0, false, false);
        assert_eq!(
            app.selected_tag_target().unwrap(),
            Path::new(r"C:\資料\a.txt")
        );
        app.current().select(1, true, false);
        assert_eq!(
            app.selected_tag_target().unwrap(),
            Path::new(r"C:\資料\b.txt")
        );
        app.current().loading = true;
        open(&mut app);
        assert!(app.tag_dialog.is_none());
        app.current().loading = false;
        open(&mut app);
        assert!(app.tag_dialog.is_some());
        assert_eq!(app.current().selection.count(2), 2);
        assert_eq!(app.tabs.len(), 1);
    }

    #[test]
    fn restored_tag_can_load_late_and_stale_results_do_not_leak_to_another_tab() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let settings = serde_json::json!({
            "TabPaths":["tag:未登録","tag:品質"],
            "TabLocks":[false,true], "SelectedTabIndex":1,
            "TabGroups":[{"Id":"G","Header":"確認","IsExpanded":true}],
            "TabGroupIds":["G","G"]
        });
        std::fs::write(root.join("window_settings.json"), settings.to_string())?;
        let mut shared = Shared::open(root.into());
        let state = shared.restore(&root.join("session-v1.txt"))?.unwrap();
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.restore_session(state);
        app.activate_deferred(&workers);
        app.sync_tag_view(&workers);
        let tab = &app.tabs[app.active];
        assert!(tab.locked && tab.group == Some(1));
        assert_eq!(tab.history.location().and_then(tag_key), Some("品質"));
        assert!(tab.network.is_none() && tab.bin.is_none() && tab.history.current().is_none());
        assert!(
            app.tag_view
                .as_ref()
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .is_empty()
        );
        let item = root.join("確認.txt");
        std::fs::write(&item, b"test")?;
        let tags = sqlite::save(
            root,
            Edit::Add(
                Tag {
                    name: "品質".into(),
                    ..Default::default()
                },
                Some(Targets::Single(item.clone())),
            ),
        )?;
        let id = tags.id_for_key("品質").unwrap();
        app.tags = Arc::new(sqlite::save(
            root,
            Edit::Assign(id, Targets::Single(root.join("欠落.txt")), true),
        )?);
        app.sync_tag_view(&workers);
        let stale = app.tag_view.as_ref().unwrap().ticket.clone();
        let start = Instant::now();
        while app.tag_view.as_ref().unwrap().loading() {
            assert!(start.elapsed() < Duration::from_secs(10));
            if let Some(message) = workers.next() {
                app.update(message, &workers)
            } else {
                std::thread::sleep(Duration::from_millis(5))
            }
        }
        let rows = app.tag_view.as_ref().unwrap().items.clone().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path.as_ref(), item);
        app.tag_view.as_mut().unwrap().select(0);
        assert_eq!(app.selected_tag_target().as_ref(), Some(&item));
        app.update(Message::Switch(Some(1)), &workers);
        assert!(app.selected_tag_target().is_none());
        app.activate_deferred(&workers);
        app.sync_tag_view(&workers);
        app.update(Message::Tagged(stale, Some(rows)), &workers);
        assert!(
            app.tag_view
                .as_ref()
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .is_empty()
        );
        shared.save_session(&Session::capture(&app, None))?;
        let reopened = shared.restore(&root.join("session-v1.txt"))?.unwrap();
        assert_eq!(reopened.tabs[reopened.active].path, Path::new("tag:未登録"));
        assert!(reopened.tabs[0].locked && reopened.tabs[0].group == Some(1));
        Ok(())
    }
}
