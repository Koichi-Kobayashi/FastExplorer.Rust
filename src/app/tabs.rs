//! タブの右クリック操作と、ロック中のフォルダー移動。
use super::*;
use crate::context_menu::TabCommand;
use crate::window_transfer::TransferError;

pub(super) enum Target {
    Peer(crate::window_transfer::peer::Peer),
    At(POINT),
}

impl Tab {
    // 複製と初回分割は同じ場所から始める。初期表示がホームのまま
    // 最初のフォルダーを読み込んでいる場合は、読込先のメタデータを優先する。
    pub(crate) fn copy_location(&self) -> Option<&Path> {
        self.history
            .location()
            .filter(|p| !p.as_os_str().is_empty())
            .or(self.pending_path.as_deref())
            .or_else(|| self.history.location())
    }
}

impl Explorer {
    pub fn receive_session(
        session: crate::session::Session,
        baseline: Option<crate::interop::tabs::Baseline>,
        context: &Workers,
    ) -> Option<Self> {
        let mut app = Self::create(None);
        app.waiting_session = false;
        app.update(Message::Start, context);
        if let Some(baseline) = baseline {
            // 設定スレッドは直列処理。終了や次の再起動の依頼より先に旧基準を渡す。
            if !app.store.as_ref()?.save(Save::InheritSession(baseline)) {
                return None;
            }
            app.save_session_on_close = true;
        }
        app.restore_session(session);
        Some(app)
    }

    // 別ウィンドウからは1タブ分の表示設定だけ受け取る。現在の分割や他のタブには触れない。
    pub(crate) fn accept_tab(
        &mut self,
        session: crate::session::Session,
        slot: TabSlot,
        context: &Workers,
    ) -> Option<(u64, PathBuf)> {
        if self.waiting_session || self.busy || self.modal_open() || self.edit.is_some() {
            return None;
        }
        let saved = session.tabs.into_iter().next()?;
        let mut tab = Tab::new(self.next_tab);
        self.next_tab = self.next_tab.wrapping_add(1);
        tab.history.visit(saved.path.clone());
        tab.sort = saved.sort;
        tab.mode = saved.mode;
        tab.restore_view(saved.view);
        tab.density = self.preferences.density;
        tab.font_size = saved.font;
        tab.filter = saved.filter;
        tab.group = slot.group;
        tab.explorer_order = self.preferences.explorer_order;
        let id = tab.id;
        tab.load(Destination::Refresh, context);
        self.insert_tab(slot.index, tab);
        Some((id, saved.path))
    }

    // 受領通知が返せなかった場合は、未操作の受信タブだけを撤回する。
    // 通常の「閉じる」とは異なり、閉じたタブ履歴には追加しない。
    pub(crate) fn discard_import(&mut self, id: u64, previous: u64, request: Generation) -> bool {
        let Some(old) = self
            .tabs
            .iter()
            .position(|t| t.id == previous && t.id != id)
        else {
            return false;
        };
        let tab = &self.tabs[self.active];
        if tab.id != id
            || tab.locked
            || tab.request != request
            || self.edit.is_some()
            || self.busy
            || self.modal_open()
        {
            return false;
        }
        self.cancel_redirect(id);
        self.tabs.remove(self.active).cancel_tasks();
        self.tab_history.close(id, previous);
        self.switch(old - usize::from(old > self.active));
        true
    }

    pub(crate) fn detachable(&self, id: u64) -> Option<usize> {
        if self.busy || self.edit.is_some() || self.modal_open() {
            return None;
        }
        self.tabs.iter().position(|tab| {
            tab.id == id
                && !tab.locked
                && !tab.loading
                && !tab.filtering()
                && tab.history.location().is_some()
        })
    }

    pub(super) fn detach_tab(&mut self, id: u64, point: POINT, context: &Workers) {
        // ドラッグ開始後に状態が変わることもある。閉じるのは子の受領確認後だけ。
        if let Some(index) = self.detachable(id)
            && let Some(path) = self.tabs[index].history.location()
        {
            self.launch_tab(
                Some(index),
                path.into(),
                true,
                Some(Target::At(point)),
                context,
            );
        }
    }

    pub(super) fn launch_tab(
        &mut self,
        index: Option<usize>,
        path: PathBuf,
        moving: bool,
        target: Option<Target>,
        context: &Workers,
    ) {
        if self.busy {
            return;
        }
        let original = index.and_then(|i| self.tabs.get(i));
        let source = original.filter(|_| moving).map(|t| (t.id, t.request));
        let session = crate::session::Session {
            split: None,
            tabs: vec![crate::session::SavedTab {
                view: original.map(Tab::view_state).unwrap_or_default(),
                mode: original.map(|t| t.mode).unwrap_or_default(),
                path,
                filter: original.map(|t| t.filter.clone()).unwrap_or_default(),
                sort: original.map(|t| t.sort).unwrap_or_default(),
                font: original.map_or(self.preferences.density.sizes().1, |t| t.font_size),
                locked: false,
                group: None,
            }],
            active: 0,
            groups: Default::default(),
            pane: self.pane,
            vertical: self.vertical,
            tab_width: self.tab_width,
            tab_scroll: 0.0,
            window: None,
        };
        self.busy = true;
        self.note.clear();
        _ = context.submit(
            move |_| {
                Message::WindowReady(
                    source,
                    match target {
                        Some(Target::Peer(peer)) => {
                            crate::window_transfer::peer::send(peer, session)
                                .map_err(|error| TransferError::Peer(error.to_string()))
                        }
                        Some(Target::At(point)) => {
                            match crate::window_transfer::peer::drop_at(point, &session) {
                                Ok(true) => Ok(()),
                                Ok(false) => crate::window_transfer::send(session, Some(point)),
                                Err(error) => Err(TransferError::Peer(error.to_string())),
                            }
                        }
                        None => crate::window_transfer::send(session, None),
                    },
                )
            },
            Message::WindowReady(source, Err(TransferError::Interrupted)),
        );
    }

    pub(super) fn move_tab(&mut self, from: usize, to: usize) {
        let active = self.tabs[self.active].id;
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if let Some(index) = self.tabs.iter().position(|t| t.id == active) {
            self.active = index;
        }
    }

    pub(super) fn tab_command(&mut self, index: usize, action: TabCommand, context: &Workers) {
        use TabCommand::*;
        let tab = &self.tabs[index];
        match action {
            Tag(command) => {
                if let Some(path) = tab.history.current() {
                    self.tag_command(command, crate::tags::Targets::Single(path.to_owned()));
                }
            }
            OtherPane => self.pane_action = Some(PaneAction::Move(TabUnit::Single(tab.id))),
            Vertical(vertical) => self.vertical = vertical,
            NewWindow | MoveWindow | Existing(..) => {
                let moving = matches!(action, MoveWindow | Existing(_, true));
                if (!moving || self.detachable(tab.id).is_some())
                    && let Some(path) = tab.history.location()
                {
                    self.launch_tab(
                        Some(index),
                        path.into(),
                        moving,
                        if let Existing(peer, _) = action {
                            Some(Target::Peer(peer))
                        } else {
                            None
                        },
                        context,
                    );
                }
            }
            CreateGroup => {
                let id = tab.id;
                self.cancel_edit();
                // WPFと同じく先に所属を確定する。Escでは名前と色の変更だけを取り消す。
                let group = groups::Group {
                    name: crate::language::tr("新しいタブグループ").into(),
                    ..Default::default()
                };
                self.group_action(groups::GroupAction::Create(id, group), context);
                if let Some(group) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.group) {
                    self.group_action(groups::GroupAction::Edit(group), context);
                }
            }
            Assign(group) => self.assign(index, group),
            ToggleLock => {
                let id = tab.id;
                let lock = !tab.locked;
                self.cancel_redirect(id);
                // ロック済みのタブを手前にまとめる。選択中のタブはIDで追いかける。
                self.tabs[index].locked = lock;
                self.normalize_tabs();
            }
            Duplicate => {
                let Some(path) = tab.copy_location() else {
                    return;
                };
                let mut copy = Tab::new(self.next_tab);
                self.next_tab = self.next_tab.wrapping_add(1);
                copy.history.visit(path.into());
                copy.group = tab.group;
                copy.sort = tab.sort;
                copy.mode = tab.mode;
                copy.restore_view(tab.view_state());
                copy.filter = tab.filter.clone();
                copy.grouping.scope = tab.filter_scope();
                copy.font_size = tab.font_size;
                copy.density = tab.density;
                copy.deferred = !copy.history.is_home();
                self.insert_tab(index + 1, copy);
            }
            Restore => self.update(Message::Keyboard(Key::ReopenTab), context),
            Close => self.update(Message::CloseTab(tab.id), context),
            CloseBefore | CloseAfter | CloseOthers => {
                // 位置が変わる前に対象のIDを確定する。まとめて閉じる場合はロック済みを保護。
                let ids: Vec<_> = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(i, t)| {
                        !t.locked
                            && match action {
                                CloseBefore => *i < index,
                                CloseAfter => *i > index,
                                _ => *i != index,
                            }
                    })
                    .map(|(_, t)| t.id)
                    .collect();
                for id in ids.into_iter().rev() {
                    self.update(Message::CloseTab(id), context);
                }
            }
        }
    }

    pub(super) fn cancel_redirect(&mut self, source: u64) {
        if let Some(mut pending) = self.redirects.remove(&source) {
            pending.cancel_tasks();
        }
    }

    /// ロックしたタブの履歴を守るため、移動先の読み込みに成功してから新しいタブを挿入する。
    pub(super) fn finish_redirect(
        &mut self,
        id: u64,
        ticket: u64,
        result: &io::Result<Loaded>,
    ) -> bool {
        let Some(source) = self
            .redirects
            .iter()
            .find_map(|(&source, t)| (t.id == id && t.request.accepts(ticket)).then_some(source))
        else {
            return false;
        };
        let Some(mut tab) = self.redirects.remove(&source) else {
            return true;
        };
        let Some(index) = self.tabs.iter().position(|t| t.id == source && t.locked) else {
            return true;
        };
        if let Err(error) = result {
            self.tabs[index].error = Some(commands::load_error(tab.pending.as_ref(), error));
            return true;
        }
        tab.receive(ticket, result);
        tab.group = self.tabs[index].group;
        self.tabs[index].error = None;
        if let Some(store) = &self.store
            && let Some(path) = tab.history.current()
        {
            store.save(Save::Library(library::Edit::Folder(path.into())));
        }
        self.insert_tab(index + 1, tab);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_reorder_duplicate_and_close_keep_selected_id() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        app.update(Message::AddTab, &workers);
        app.update(Message::AddTab, &workers);
        app.tab_command(1, TabCommand::ToggleLock, &workers);
        assert_eq!(app.tabs[0].id, 1);
        assert_eq!(app.current().id, 2);
        app.update(Message::MoveTab(2, 1), &workers);
        assert_eq!(app.active, 2);
        app.update(Message::MoveTab(2, 0), &workers);
        assert_eq!(app.active, 1);
        assert_eq!(app.current().id, 2);
        app.tab_command(0, TabCommand::Duplicate, &workers);
        assert_eq!(app.active, 1);
        assert!(!app.current().locked);
        app.tab_command(1, TabCommand::CloseOthers, &workers);
        assert_eq!(app.tabs.len(), 2);
        assert!(app.tabs[0].locked);
        app.tab_command(0, TabCommand::Close, &workers);
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.tabs[0].id, 1);
        app.tab_command(0, TabCommand::ToggleLock, &workers);
        app.tab_command(0, TabCommand::Close, &workers);
        assert_eq!(app.tabs.len(), 1);
        app.tab_command(0, TabCommand::Restore, &workers);
        assert_eq!(app.tabs.len(), 2);
        assert!(!app.current().locked);
    }

    #[test]
    fn cancel_new_group_editor_keeps_the_new_membership_and_default_style() {
        let ctx = egui::Context::default();
        let workers = Workers::new(ctx.clone());
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        app.current().locked = true;
        app.update(Message::AddTab, &workers);
        let selected = app.current().id;
        app.tab_command(0, TabCommand::CreateGroup, &workers);
        let group = app.tabs[0].group.expect("編集前にグループを作成");
        let initial = app.groups[&group].clone();
        let mut editor = app.group_editor.take().unwrap();
        let mut messages = Vec::new();
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                modifiers: Default::default(),
                repeat: false,
                physical_key: None,
            }],
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            assert!(editor.show(ui, &mut messages));
        })
        .textures_delta
        .clear();
        assert!(messages.is_empty());
        assert_eq!(app.tabs[0].group, Some(group));
        assert_eq!(app.groups[&group], initial);
        assert_eq!(app.current().id, selected);
        app.group_action(groups::GroupAction::Ungroup(group), &workers);
        assert!(app.tabs[0].locked && app.tabs[0].group.is_none());
        assert_eq!(app.tabs.len(), 2);
    }

    #[test]
    fn duplicate_from_home_uses_the_first_pending_location() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        let path = Path::new(r"C:\読込中");
        app.current().pending_path = Some(path.into());
        app.tab_command(0, TabCommand::Duplicate, &workers);
        assert_eq!(app.current().history.current(), Some(path));
        assert!(app.current().deferred);
        assert!(app.tabs[0].history.is_home());
    }

    #[test]
    fn duplicate_is_unlocked_after_group_locks_with_independent_view_and_history() {
        let workers = Workers::new(egui::Context::default());
        for vertical in [true, false] {
            let mut app = Explorer::create(None);
            app.vertical = vertical;
            app.groups.insert(1, groups::Group::default());
            app.tabs = (0..3)
                .map(|id| {
                    let mut tab = Tab::new(id);
                    tab.group = Some(1);
                    tab.locked = id < 2;
                    tab.history.visit(r"C:\親".into());
                    tab.history.visit(r"C:\親\資料".into());
                    tab
                })
                .collect();
            app.next_tab = 3;
            app.groups.get_mut(&1).unwrap().expanded = false;
            app.tabs[0].filter = "文書*".into();
            app.tabs[0].grouping.scope = sections::Scope::Folders;
            app.tabs[0].sort.column = Column::Size;
            app.tabs[0].sort.descending = true;
            app.tab_command(0, TabCommand::Duplicate, &workers);
            assert_eq!(app.active, 2);
            assert_eq!(
                app.tabs.iter().map(|t| t.id).collect::<Vec<_>>(),
                [0, 1, 3, 2]
            );
            let tab = &app.tabs[app.active];
            assert_eq!(tab.group, Some(1));
            assert!(app.groups[&1].expanded && !tab.locked);
            assert_eq!(tab.filter, "文書*");
            assert_eq!(tab.filter_scope(), sections::Scope::Folders);
            assert_eq!(tab.sort.column, Column::Size);
            assert!(tab.sort.descending);
            assert_eq!(tab.history.location(), app.tabs[0].history.location());
            assert!(tab.history.back().is_none());
            assert!(app.tabs[0].history.back().is_some());
            app.current().filter.clear();
            app.current().grouping.scope = sections::Scope::All;
            assert_eq!(app.tabs[0].filter_scope(), sections::Scope::Folders);
            assert_eq!(app.tabs[0].filter, "文書*");
        }
    }

    #[test]
    fn duplicating_a_tab_keeps_the_view_until_the_listing_is_ready() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let tab = app.current();
        tab.history.visit(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
        tab.preview = Some(320.0);
        tab.offset = 360.0;
        tab.font_size = 16.0;
        tab.grouping.by = sections::By::Name;
        tab.order_revision = 1;
        let view = tab.view_state();
        app.tab_command(0, TabCommand::Duplicate, &workers);
        assert_eq!(app.current().view_state(), view);
        assert_eq!(app.current().font_size, 16.0);
        assert_eq!(app.current().pending_view, Some(view));
        assert!(app.current().entries.is_empty());
        app.current().preview = None;
        assert_eq!(app.tabs[0].preview, Some(320.0));
    }

    #[test]
    fn locked_navigation_preserves_history_on_failure_and_success() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        let old = std::env::temp_dir();
        app.current().history.visit(old.clone());
        app.tab_command(0, TabCommand::ToggleLock, &workers);
        app.navigate(old.join("missing"), &workers);
        let pending = &app.redirects[&0];
        let id = pending.id;
        app.update(
            Message::Loaded(
                id,
                1,
                Arc::new(Err(io::Error::from(io::ErrorKind::NotFound))),
            ),
            &workers,
        );
        assert_eq!(app.tabs.len(), 1);
        assert!(app.redirects.is_empty());
        app.update(Message::History(Direction::Back), &workers);
        assert_eq!(app.tabs.len(), 2);
        assert!(app.current().history.is_home());
        assert_eq!(app.tabs[0].history.current(), Some(old.as_path()));
        assert_eq!(app.tabs[0].history.back(), Some(Path::new("")));
    }
}
