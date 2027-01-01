//! 左右の一覧は独立させ、表示設定・保存処理・ファイル操作履歴を共有する。
use super::*;

impl Explorer {
    pub fn start_split_at(&mut self, path: PathBuf, ctx: &Workers) {
        // 初期化用のホームを「戻る」に残さず、複製と同じく現在地だけを持つ。
        let tab = self.current();
        tab.history = Default::default();
        tab.history.visit(path);
        tab.deferred = true;
        self.activate_deferred(ctx);
    }

    pub fn other_pane(&self, ctx: &Workers) -> Self {
        let mut pane = Self::create(None);
        pane.waiting_session = false;
        pane.current().history.visit(PathBuf::new());
        pane.places = self.places.clone();
        pane.store = self.store.clone();
        // 分割前の操作も、左右どちらの Ctrl+Z / Ctrl+Y からでも扱える。
        pane.journal = self.journal.clone();
        // 閉じたタブは左右合わせて20件。復元が終わる時点の分割状態は Desktop が知っている。
        self.closed.borrow_mut().paired = true;
        pane.closed = self.closed.clone();
        pane.right_pane = true;
        pane.background = self.background.clone();
        pane.vertical = self.vertical;
        pane.sync_settings(self, ctx);
        pane
    }

    pub fn sync_settings(&mut self, other: &Self, ctx: &Workers) {
        // タブの向きはウィンドウ共通。ペイン固有の幅とスクロール位置は共有しない。
        self.vertical = other.vertical;
        self.pane = other.pane;
        self.display_language = other.display_language;
        if self.preferences != other.preferences {
            self.apply_preferences(other.preferences, ctx);
        }
        if self.column_version != other.column_version {
            self.column_version = other.column_version;
            let previous = self.columns.layout;
            self.columns = other.columns.clone();
            self.last_width_visit = None;
            for tab in &mut self.tabs {
                tab.columns_changed(previous, self.columns.layout, ctx);
            }
        }
        self.columns_loading = other.columns_loading;
    }

    pub fn sync_library(&mut self, left: &Self) {
        self.tags.clone_from(&left.tags);
        if !Arc::ptr_eq(&self.library, &left.library) {
            self.library = left.library.clone();
            self.library_ready = left.library_ready;
            self.invalidate_recent();
        }
        if !Arc::ptr_eq(&self.places, &left.places) {
            self.replace_places(left.places.clone());
        }
    }

    // 最後のタブを別ペイン・別ウィンドウへ渡した場合も、元のペインはホームで使える。
    pub(super) fn ensure_home_if_empty(&mut self) {
        if self.tabs.is_empty() {
            let mut home = Tab::new(self.next_tab);
            self.next_tab = self.next_tab.wrapping_add(1);
            home.history.visit(PathBuf::new());
            home.set_density(self.preferences.density);
            home.explorer_order = self.preferences.explorer_order;
            self.tabs.push(home);
        }
    }

    pub(crate) fn can_send_to_pane(&self, index: usize, split: bool) -> bool {
        self.tabs.get(index).is_some_and(|tab| {
            (split || !tab.locked)
                && !tab.loading
                && !tab.filtering()
                && !tab.bin.as_ref().is_some_and(|b| b.pending())
                && !self.busy
                && !self.modal_open()
                && self.edit.is_none()
        })
    }

    pub fn move_to(
        &mut self,
        unit: TabUnit,
        other: &mut Self,
        anchor: Option<(u64, bool)>,
    ) -> bool {
        let Some(range) = self.unit_range(unit) else {
            return false;
        };
        // 全メンバーと挿入先を先に確認し、途中まで移った状態を作らない。
        if self.busy
            || other.busy
            || self.modal_open()
            || other.modal_open()
            || self.edit.is_some()
            || other.edit.is_some()
            || self.tabs[range.clone()]
                .iter()
                .any(|t| t.loading || t.filtering() || t.bin.as_ref().is_some_and(|b| b.pending()))
        {
            return false;
        }
        let (index, group) = match anchor {
            None => (other.tabs.len(), None),
            Some((id, after)) => {
                let Some(i) = other.tabs.iter().position(|t| t.id == id) else {
                    return false;
                };
                if matches!(unit, TabUnit::Group(_)) {
                    let Some(boundary) = other.group_boundary(id, after) else {
                        return false;
                    };
                    (boundary, None)
                } else {
                    // ペインをまたいでもロック済みは未ロックより前。WPFと同じく
                    // 未ロックの直後を明示された場合は、意図しない位置へ移さない。
                    if self.tabs[range.start].locked && after && !other.tabs[i].locked {
                        return false;
                    }
                    (i + usize::from(after), other.tabs[i].group)
                }
            }
        };
        let group = if let TabUnit::Group(id) = unit {
            let Some(info) = self.groups.get(&id) else {
                return false;
            };
            // 別ペインが同じ番号を使っている場合や、閉じたタブの復元用に予約している場合がある。
            let Some(new_id) = (1..).find(|k| !other.groups.contains_key(k)) else {
                return false;
            };
            other.groups.insert(new_id, info.clone());
            Some(new_id)
        } else {
            group
        };
        let selected = if range.contains(&self.active) {
            self.active - range.start
        } else {
            0
        };
        let after_single =
            matches!(unit, TabUnit::Single(_)).then(|| self.after_close(range.start));
        let mut moving = self.tabs.drain(range.clone()).collect::<Vec<_>>();
        self.ensure_home_if_empty();
        let next = if let Some(next) = after_single {
            next
        } else if self.active >= range.end {
            self.active - range.len()
        } else {
            self.active.min(range.start).min(self.tabs.len() - 1)
        };
        // ファイル一覧・スクロール位置・履歴はそのまま移し、受け側のタブIDだけ振り直す。
        for tab in &mut moving {
            self.cancel_redirect(tab.id);
            self.tab_history.close(tab.id, self.tabs[next].id);
            tab.watch.pause();
            tab.id = other.next_tab;
            other.next_tab = other.next_tab.wrapping_add(1);
            tab.group = group;
            tab.last_click = None;
            tab.last_blank_click = None;
            tab.set_density(other.preferences.density);
        }
        self.prune_groups();
        self.switch(next);
        other.tabs.splice(index..index, moving);
        other.switch(index + selected);
        other.normalize_tabs();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_share_a_window_but_not_another_window() -> io::Result<()> {
        fn wait(app: &mut Explorer, workers: &Workers) {
            let deadline = Instant::now() + Duration::from_secs(10);
            while app.busy {
                assert!(Instant::now() < deadline);
                if let Some(message) = workers.next() {
                    app.update(message, workers);
                } else {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }

        let dir = tempfile::tempdir()?;
        let path = dir.path().join("ペイン別.txt");
        let workers = Workers::new(egui::Context::default());
        let other_workers = workers.for_pane();
        let mut left = Explorer::create(None);
        let file = NewItem::TextFile.create_exact(&path)?;
        left.journal
            .record(crate::journal::Step::created(&path, file));
        let mut right = left.other_pane(&other_workers);
        let separate = Explorer::create(None);
        assert!(separate.journal.next(false).is_none());

        // 分割前に左側で行った作成を右側から取り消す。連打しても実行は 1 回。
        right.update(Message::Keyboard(Key::Undo), &other_workers);
        assert!(right.busy);
        left.update(Message::Keyboard(Key::Undo), &workers);
        assert!(!left.busy);
        wait(&mut right, &other_workers);
        assert!(!path.try_exists()?);
        assert!(separate.journal.next(true).is_none());

        left.update(Message::Keyboard(Key::Redo), &workers);
        assert!(left.busy);
        right.update(Message::Keyboard(Key::Redo), &other_workers);
        assert!(!right.busy);
        wait(&mut left, &workers);
        assert!(path.is_file());
        assert!(right.journal.next(true).is_none());
        assert!(right.journal.next(false).is_some());
        Ok(())
    }

    #[test]
    fn group_transfer_preflights_all_members_and_keeps_destination_group_distinct() {
        let ctx = Workers::new(egui::Context::default());
        let mut left = Explorer::create(None);
        let mut right = left.other_pane(&ctx);
        left.tabs.push(Tab::new(1));
        left.next_tab = 2;
        left.tabs[0].locked = true;
        for tab in &mut left.tabs {
            tab.group = Some(1)
        }
        left.groups.insert(
            1,
            groups::Group {
                name: "作業".into(),
                ..Default::default()
            },
        );
        right.groups.insert(1, groups::Group::default());
        right.tabs[0].group = Some(1);
        let files = left.tabs[1].entries.clone();
        left.switch(1);
        left.tabs[1].loading = true;
        let unit = TabUnit::Group(1);
        assert!(!left.move_to(unit, &mut right, None));
        assert_eq!(
            (left.tabs.len(), right.tabs.len(), right.groups.len()),
            (2, 1, 1)
        );
        left.tabs[1].loading = false;
        assert!(!left.move_to(unit, &mut right, Some((999, false))));
        assert!(left.move_to(unit, &mut right, Some((0, false))));
        assert!(left.current().history.is_home());
        assert_eq!(left.tabs.len(), 1);
        assert!(left.groups.is_empty());
        assert!(right.tabs[0].locked);
        assert_eq!(right.tabs[0].group, Some(2));
        assert_eq!(right.tabs[2].group, Some(1));
        assert_eq!(right.groups[&2].name, "作業");
        assert_eq!(right.current().group, Some(2));
        assert!(Arc::ptr_eq(&files, &right.current().entries));
    }

    #[test]
    fn moving_group_past_another_keeps_both_groups_contiguous() {
        let ctx = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.tabs = (0..5).map(Tab::new).collect();
        for (i, tab) in app.tabs.iter_mut().enumerate() {
            tab.group = match i {
                0 | 1 => Some(1),
                2 | 3 => Some(2),
                _ => None,
            };
        }
        app.groups.insert(1, groups::Group::default());
        app.groups.insert(2, groups::Group::default());
        app.groups.get_mut(&1).unwrap().expanded = false;
        app.switch(3);
        app.group_action(groups::GroupAction::Place(1, 2, true), &ctx);
        let ids = |app: &Explorer| app.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids(&app), [2, 3, 0, 1, 4]);
        assert_eq!(app.current().id, 3);
        assert!(!app.groups[&1].expanded);
        app.group_action(groups::GroupAction::Place(1, 3, false), &ctx);
        assert_eq!(ids(&app), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn vertical_layout_changes_in_either_pane_keep_separate_widths() {
        let ctx = Workers::new(egui::Context::default());
        let mut left = Explorer::create(None);
        let mut right = left.other_pane(&ctx);
        left.tab_width = 222;
        right.tab_width = 275;
        for vertical in [true, false] {
            right.update(Message::Vertical(vertical), &ctx);
            left.sync_settings(&right, &ctx);
            assert_eq!(left.vertical, vertical);
            assert_eq!(
                crate::session::Session::capture(&left, None).vertical,
                vertical
            );
            left.update(Message::Vertical(!vertical), &ctx);
            right.sync_settings(&left, &ctx);
            assert_eq!(right.vertical, !vertical);
            assert_eq!((left.tab_width, right.tab_width), (222, 275));
        }
    }

    #[test]
    fn move_preserves_history_selection_and_list_without_copying() {
        let ctx = Workers::new(egui::Context::default());
        let mut left = Explorer::create(None);
        let mut right = left.other_pane(&ctx);
        let t = left.current();
        t.history.visit("親".into());
        t.history.visit("子".into());
        t.entries = Arc::new(vec![Entry::new("資料.txt".into(), 0, 1, 0)]);
        let files = t.entries.clone();
        t.order = Arc::new(ListOrder::new(
            &t.entries,
            Arc::new(vec![0]),
            Sort::default(),
            String::new(),
            || false,
        ));
        t.select(0, false, false);
        t.offset = 48.0;
        t.locked = true;
        assert!(!left.move_to(TabUnit::Single(0), &mut right, Some((0, true))));
        assert!(left.detachable(0).is_none());
        assert_eq!(left.tabs.len(), 1);
        assert!(left.move_to(TabUnit::Single(0), &mut right, None));
        assert!(left.current().history.is_home());
        assert_eq!(right.active, 0);
        let moved = right.current();
        assert!(moved.locked);
        assert_eq!(moved.history.back(), Some(Path::new("親")));
        assert!(Arc::ptr_eq(&files, &moved.entries));
        assert!(moved.selection.contains(0));
        assert_eq!(moved.offset, 48.0);
        assert_ne!(moved.id, 0);
    }
}
