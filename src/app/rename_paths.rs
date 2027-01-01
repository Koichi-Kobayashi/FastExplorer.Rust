//! フォルダー名の変更は、表示中の一覧を維持したまま履歴と監視先に反映する。
use super::*;
use fast_explorer::navigation::renamed_folder;

#[derive(Clone, Default)]
pub struct Completion {
    pub(super) record: crate::journal::Group,
    pub(super) directory: bool,
}

pub(super) fn hint(tab: &Tab, path: &Path) -> Option<crate::journal::rename::Hint> {
    let index = tab.single_index()?;
    if tab.path(index).as_deref() != Some(path) {
        return None;
    }
    tab.entries.get(index).map(Into::into)
}

impl Explorer {
    pub(crate) fn follow_folder_changes(&mut self, message: &Message, ctx: &Workers) {
        match message {
            Message::OperationDone(_, _, _, result) => {
                if let Ok(Some(ItemChange::Renamed(old, name, change))) = result.as_ref()
                    && change.directory
                {
                    self.rename_folder(old, &old.with_file_name(name), ctx);
                }
            }
            // 一覧外の /move は単独の移動として完了する。Shell が結合した
            // 子の履歴は対象にせず、大量転送の履歴を UI 側で全走査しない。
            Message::DropDone(outcome) => {
                if let [step] = outcome.history.as_slice()
                    && step.follows_folder()
                {
                    self.rename_folder(&step.from, &step.to, ctx);
                }
            }
            Message::Replayed(redo, _, _, Some(report)) => {
                for step in report.done.iter().filter(|step| step.follows_folder()) {
                    let (from, to) = step.paths(*redo);
                    self.rename_folder(from, to, ctx);
                }
            }
            _ => {}
        }
    }

    fn rename_folder(&mut self, old: &Path, new: &Path, ctx: &Workers) {
        // ロックしたタブから移動中の新規タブも、通常のタブとは別に列挙を待っている。
        for tab in self.tabs.iter_mut().chain(self.redirects.values_mut()) {
            let previous = tab.request;
            tab.rename_folder(old, new, ctx);
            if let Some((id, request, text)) = &mut self.address_retry
                && *id == tab.id
                && *request == previous
                && previous != tab.request
                && let Some(Destination::Address(path)) = &tab.pending
            {
                *request = tab.request;
                *text = path.to_string_lossy().into_owned();
            }
        }
        if let Some(Edit {
            kind: EditKind::Rename(path),
            ..
        }) = &mut self.edit
            && let Some(updated) = renamed_folder(path, old, new)
        {
            *path = updated;
        }
        // 閉じたタブは左右で共有する。復元中の列挙だけは、その要求を発行した側で再開する。
        let mut closed = self.closed.borrow_mut();
        for entry in &mut closed.recent {
            entry.history.rename_folder(old, new);
        }
        if closed.loading_right == self.right_pane {
            if let Some((_, tab)) = &mut closed.restoring {
                tab.rename_folder(old, new, ctx);
            }
            if let Some(ready) = &mut closed.ready {
                ready.tab.rename_folder(old, new, ctx);
            }
        }
    }
}

impl Tab {
    fn rename_folder(&mut self, old: &Path, new: &Path, ctx: &Workers) {
        if self.history.rename_folder(old, new) {
            // Entry は相対名だけを持つ。各行を作り直さずに選択、表示位置、絞り込みを保つ。
            // watch_folder が新しいパスに登録し直し、中断中の差分も取得する。
            self.folder_key = self
                .history
                .current()
                .map(columns::folder_key)
                .unwrap_or_default();
            self.watch.pause();
            self.dataset = self.dataset.wrapping_add(1);
            self.invalidate_order();
            self.last_click = None;
            self.last_blank_click = None;
            if !self.loading {
                self.request.advance();
                if let Some((task, _)) = self.sort_task.take() {
                    task.cancel();
                    self.request_order(ctx);
                }
            }
        }

        // 移動先が変わったときだけ旧世代の列挙を中止する。別の場所へ移動中の要求や
        // 初回表示まで保留しているタブには、読み込みを追加しない。
        if let Some(path) = self
            .pending_path
            .as_deref()
            .and_then(|p| renamed_folder(p, old, new))
            && let Some(mut destination) = self.pending.take()
        {
            match &mut destination {
                Destination::Visit(p) | Destination::Address(p) | Destination::BackToParent(p) => {
                    *p = path
                }
                // これらは load で更新済みの履歴から移動先を決める。
                Destination::Step(_)
                | Destination::Refresh
                | Destination::Reconcile
                | Destination::Paste(..)
                | Destination::Reveal(_) => {}
            }
            self.load(destination, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn settle(app: &mut Explorer, ctx: &Workers, peer: &mut Explorer, peer_ctx: &Workers) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.busy || app.tabs.iter().any(|tab| tab.loading) || !app.redirects.is_empty() {
            assert!(Instant::now() < deadline, "{}", app.note);
            if let Some(message) = ctx.next() {
                peer.follow_folder_changes(&message, peer_ctx);
                app.update(message, ctx);
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    #[test]
    fn replacing_the_edited_row_before_submit_never_renames_the_new_item() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("folder");
        fs::create_dir(&folder)?;
        let source = folder.join("資料.txt");
        fs::write(&source, b"original")?;
        let ctx = Workers::new(egui::Context::default());
        let other = ctx.for_pane();
        let mut app = Explorer::create(None);
        let mut peer = app.other_pane(&other);
        app.navigate(folder.clone(), &ctx);
        settle(&mut app, &ctx, &mut peer, &other);
        app.current().select(0, false, false);
        app.update(Message::Keyboard(Key::Rename), &ctx);
        assert!(app.edit.is_some());
        fs::rename(&source, root.path().join("old.txt"))?;
        fs::write(&source, b"replacement")?;
        // 編集中に一覧だけが新しい情報に更新されても、編集開始時の行を照合する。
        app.current().entries = Arc::new(entries::enumerate(&folder, ENUMERATION, || false)?);
        app.update(Message::EditText("new.txt".into()), &ctx);
        app.update(Message::Submit, &ctx);
        settle(&mut app, &ctx, &mut peer, &other);
        assert!(app.edit.is_none());
        assert_eq!(fs::read(source)?, b"replacement");
        assert_eq!(fs::read(root.path().join("old.txt"))?, b"original");
        assert!(!folder.join("new.txt").try_exists()?);
        Ok(())
    }

    #[test]
    fn folder_rename_follows_split_tabs_selection_session_watch_and_undo_redo() -> io::Result<()> {
        check_folder_change(false)
    }

    #[test]
    fn external_move_folder_follows_split_tabs_selection_session_watch_and_undo_redo()
    -> io::Result<()> {
        check_folder_change(true)
    }

    fn check_folder_change(command: bool) -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let old = temp.path().join(if command { r"移動元\親" } else { "親" });
        let new = temp.path().join("改名📁");
        let child = old.join("子");
        let moved = new.join("子");
        fs::create_dir_all(&child)?;
        fs::write(child.join("sample.txt"), b"text")?;
        let ctx = Workers::new(egui::Context::default());
        let other = ctx.for_pane();
        let mut left = Explorer::create(None);
        let mut right = left.other_pane(&other);
        left.navigate(temp.path().to_owned(), &ctx);
        right.navigate(child.clone(), &other);
        settle(&mut left, &ctx, &mut right, &other);
        settle(&mut right, &other, &mut left, &ctx);
        right.current().select(0, false, false);
        right.current().locked = true;
        right.current().offset = 32.;
        right.watch_folder(2, &other);
        assert!(right.current().watch.active());
        let list = right.current().entries.clone();

        let mut deferred = Tab::new(1);
        deferred.history.visit(old.clone());
        deferred.deferred = true;
        left.tabs.push(deferred);
        left.next_tab = 2;
        let mut closed = Tab::new(2);
        closed.history.visit(child.clone());
        right.closed.borrow_mut().record(closed, 0, true);

        if command {
            left.execute(r"/move 移動元\親 改名📁", &ctx);
            settle(&mut left, &ctx, &mut right, &other);
            let prompt = left.command_prompt.clone().expect("フォルダーの移動を確認");
            assert_eq!(prompt.source(), Some(old.as_path()));
            assert_eq!(prompt.destination(), new);
            assert!(prompt.moving() && child.is_dir() && !new.try_exists()?);
            left.update(Message::DecideCommand(prompt, true), &ctx);
        } else {
            left.current().select(0, false, false);
            left.update(Message::Keyboard(Key::Rename), &ctx);
            left.update(Message::EditText("改名📁".into()), &ctx);
            left.update(Message::Submit, &ctx);
        }
        settle(&mut left, &ctx, &mut right, &other);
        assert!(moved.is_dir(), "{}", left.note);
        assert_eq!(left.current().single_path(), Some(new.clone()));
        assert_eq!(left.tabs[1].history.current(), Some(new.as_path()));
        assert!(left.tabs[1].deferred && !left.tabs[1].loading);
        assert_eq!(right.tabs.len(), 1);
        assert!(right.current().locked);
        assert_eq!(
            right.current().single_path(),
            Some(moved.join("sample.txt"))
        );
        assert_eq!(right.current().offset, 32.);
        assert_eq!(right.current().folder_key, columns::folder_key(&moved));
        assert!(Arc::ptr_eq(&list, &right.current().entries));
        assert!(!right.current().watch.active());
        assert_eq!(
            right.closed.borrow().recent[0].history.current(),
            Some(moved.as_path())
        );
        let mut restored = Explorer::create(None);
        restored.restore_session(crate::session::Session::capture(&right, None));
        assert_eq!(restored.current().history.current(), Some(moved.as_path()));
        assert!(restored.current().locked);

        right.update(Message::Keyboard(Key::Undo), &other);
        settle(&mut right, &other, &mut left, &ctx);
        assert!(child.is_dir(), "{}", right.note);
        assert_eq!(right.current().history.current(), Some(child.as_path()));
        assert_eq!(left.tabs[1].history.current(), Some(old.as_path()));
        left.update(Message::Keyboard(Key::Redo), &ctx);
        settle(&mut left, &ctx, &mut right, &other);
        assert_eq!(right.current().history.current(), Some(moved.as_path()));
        assert_eq!(left.tabs[1].history.current(), Some(new.as_path()));

        // 新しい場所への監視再登録と、監視を休止していた間の変更の取り込みを確認する。
        fs::write(moved.join("追加.txt"), b"new")?;
        let deadline = Instant::now() + Duration::from_secs(10);
        while right.current().entries.len() != 2 {
            assert!(Instant::now() < deadline);
            right.watch_folder(2, &other);
            while let Some(message) = other.next() {
                right.update(message, &other);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(right.current().watch.active());
        assert_eq!(
            right.current().single_path(),
            Some(moved.join("sample.txt"))
        );
        Ok(())
    }

    #[test]
    fn folder_rename_reissues_pending_history_and_locked_address_but_not_unrelated_navigation()
    -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let old = temp.path().join("old");
        let new = temp.path().join("NEW");
        fs::create_dir(&new)?;
        let ctx = Workers::new(egui::Context::default());
        let other = ctx.for_pane();
        let mut app = Explorer::create(None);
        let mut peer = app.other_pane(&other);
        let tab = app.current();
        tab.history.visit(old.clone());
        tab.history.visit(temp.path().to_owned());
        tab.load(Destination::Step(Direction::Back), &ctx);
        let stale = tab.request;
        app.rename_folder(&old, &new, &ctx);
        assert!(app.current().request != stale);
        assert_eq!(app.current().pending_path.as_deref(), Some(new.as_path()));
        settle(&mut app, &ctx, &mut peer, &other);
        assert_eq!(app.current().history.current(), Some(new.as_path()));
        assert_eq!(app.current().history.forward(), Some(temp.path()));

        let tab = app.current();
        tab.load(Destination::Step(Direction::Forward), &ctx);
        let keep = tab.request;
        app.rename_folder(&new, &old, &ctx);
        assert!(app.current().request == keep);
        settle(&mut app, &ctx, &mut peer, &other);
        assert_eq!(app.current().history.current(), Some(temp.path()));
        assert_eq!(app.current().history.back(), Some(old.as_path()));

        app.current().locked = true;
        app.address(old.to_str().unwrap(), &ctx);
        let source = app.current().id;
        let stale = app.redirects[&source].request;
        app.rename_folder(&old, &new, &ctx);
        assert!(app.redirects[&source].request != stale);
        settle(&mut app, &ctx, &mut peer, &other);
        assert_eq!(app.tabs.len(), 2);
        assert!(app.tabs[0].locked);
        assert_eq!(app.tabs[0].history.current(), Some(temp.path()));
        assert_eq!(app.current().history.current(), Some(new.as_path()));
        assert!(app.address_retry.is_none());
        Ok(())
    }
}
