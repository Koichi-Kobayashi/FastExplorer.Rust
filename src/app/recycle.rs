//! 通常一覧からごみ箱へ移す確認。準備中もEscで閉じられる。
//! 確認文と実行に同じ計画を使い、一覧の再取得や遅れて届いた通知で対象を変えない。
use super::*;
use crate::{
    journal::{RecyclePlan, Recycled, prepare_recycle},
    language::{fill, selected_count, tr},
};

type Captured = Result<Arc<RecyclePlan>, String>;

pub(super) struct PendingMenu {
    token: Arc<()>,
    prompt: Prompt,
    revision: u64,
    index: usize,
    point: POINT,
}

pub struct Prompt {
    task: Task,
    tab: u64,
    generation: Generation,
    selection: Arc<Selection>,
    plan: Option<Arc<RecyclePlan>>,
    tagged: Option<(Arc<()>, Arc<Selection>)>,
}

impl Drop for Prompt {
    fn drop(&mut self) {
        self.task.cancel();
    }
}

impl Prompt {
    fn pending(tab: &Tab, task: Task) -> Self {
        Self {
            task,
            tab: tab.id,
            generation: tab.request,
            selection: tab.selection.clone(),
            plan: None,
            tagged: None,
        }
    }

    pub fn ready(&self) -> bool {
        self.plan.is_some()
    }

    pub fn question(&self) -> String {
        let Some(plan) = &self.plan else {
            return tr("読み込み中…").into();
        };
        let name = match plan.paths() {
            [path] => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            paths => selected_count(paths.len()),
        };
        fill("「{0}」をごみ箱に移動しますか？", name)
    }

    fn current(&self, tab: &Tab) -> bool {
        self.tab == tab.id
            && self.generation == tab.request
            && Arc::ptr_eq(&self.selection, &tab.selection)
    }

    fn matches_view(&self, app: &Explorer) -> bool {
        self.current(&app.tabs[app.active])
            && self.tagged.as_ref().is_none_or(|(ticket, selection)| {
                app.active_tag_view()
                    .is_some_and(|v| v.matches_selection(ticket, selection))
            })
    }
}

fn capture(paths: &SelectedPaths, task: &Task) -> Captured {
    // 1件の右クリックで、表示中の全行を2回走査しない。
    if paths.selection.count(paths.order.len()) == 1 {
        let index = paths.selection.totals.index_xor;
        let entry = paths
            .entries
            .get(index)
            .filter(|_| paths.selection.contains(index))
            .ok_or("選択内容を確認してください")?;
        let plan = prepare_recycle(vec![paths.parent.join(&entry.name)], || task.is_cancelled())?;
        if !plan.matches_rows(std::iter::once(entry)) {
            return Err("削除対象を確認できないか、項目が変更されました".into());
        }
        return Ok(Arc::new(plan));
    }
    let mut names = Vec::new();
    for entry in paths.rows() {
        if task.is_cancelled() {
            return Err("選択内容を確認してください".into());
        }
        names.push(paths.parent.join(&entry.name));
    }
    let plan = prepare_recycle(names, || task.is_cancelled())?;
    if !plan.matches_rows(paths.rows()) {
        return Err("削除対象を確認できないか、項目が変更されました".into());
    }
    Ok(Arc::new(plan))
}

impl Explorer {
    pub(super) fn prepare_tag_recycle(
        &mut self,
        ticket: Arc<()>,
        selected: tag_view::TaggedSelection,
        context: &Workers,
    ) {
        let id = self.edit_id.wrapping_add(1);
        let selection = selected.selection.clone();
        let task = context.submit(
            move |task| Message::RecycleReady(id, selected.capture_delete(&task)),
            Message::RecycleReady(id, Err("選択内容を確認してください".into())),
        );
        let mut prompt = Prompt::pending(&self.tabs[self.active], task);
        prompt.tagged = Some((ticket, selection));
        self.begin_edit(EditKind::Recycle(prompt), String::new());
    }
    // 同じフレームでは描画時の選択変更よりワーカーの応答が先に処理される。
    pub(crate) fn row_menu_input(&mut self, input: &egui::RawInput, frame_pressed: bool) {
        use egui::Event;
        if self.pending_row_menu.is_some()
            && (frame_pressed
                || !input.focused
                || input.events.iter().any(|event| {
                    matches!(
                        event,
                        Event::PointerButton { pressed: true, .. }
                            | Event::WindowFocused(false)
                            | Event::Key { pressed: true, .. }
                            | Event::MouseWheel { .. }
                            | Event::Text(_)
                            | Event::Ime(_)
                    )
                }))
        {
            self.pending_row_menu = None;
        }
    }

    pub(super) fn prepare_recycle(&mut self, paths: SelectedPaths, context: &Workers) {
        let tab = &self.tabs[self.active];
        let id = self.edit_id.wrapping_add(1);
        let task = context.submit(
            move |task| Message::RecycleReady(id, capture(&paths, &task)),
            Message::RecycleReady(id, Err("選択内容を確認してください".into())),
        );
        let prompt = Prompt::pending(tab, task);
        self.begin_edit(EditKind::Recycle(prompt), String::new());
    }

    // メニューを開いている間に同名の別物に替わっても、選択時にIDを取り直さない。
    // 準備できなかった場合も他の操作は使えるよう、エラーは削除を選んだ時だけ示す。
    pub(super) fn prepare_row_menu(
        &mut self,
        id: u64,
        revision: u64,
        index: usize,
        point: POINT,
        context: &Workers,
    ) {
        if self.modal_open() {
            return;
        }
        self.cancel_edit();
        let tab = &mut self.tabs[self.active];
        if tab.id != id
            || tab.order_revision != revision
            || tab.filtering()
            || tab.loading
            || index >= tab.entries.len()
        {
            return;
        }
        tab.last_click = None;
        if !tab.selection.contains(index) {
            tab.select(index, false, false);
        }
        let Some(folder) = tab.history.current() else {
            return;
        };
        let paths = tab.selected_paths(folder.into());
        let token = Arc::new(());
        let reply = token.clone();
        let limit = network_load::limit(folder);
        let candidates = paths.only_archives();
        let check_header = candidates
            && limit.is_none()
            && !self
                .places
                .0
                .iter()
                .any(|place| place.contains_cloud_path(folder));
        let failed = Message::RowMenuReady(
            token.clone(),
            Err("選択内容を確認してください".into()),
            candidates,
        );
        let work = move |task: Task| {
            let plan = capture(&paths, &task);
            // 対象照合済みのパスを使い、右クリックのために選択行を再走査しない。
            // 予備判定に失敗しても、削除など別のメニューには影響させない。
            let invalid = check_header
                && plan.as_ref().is_ok_and(|plan| {
                    crate::archive::invalid_header(plan.paths(), || task.is_cancelled())
                });
            Message::RowMenuReady(reply, plan, candidates && !invalid)
        };
        let task = if let Some(limit) = limit {
            let timeout = Message::RowMenuReady(
                token.clone(),
                Err("ネットワークへの接続がタイムアウトしました。".into()),
                candidates,
            );
            context.submit_share(limit, work, failed, timeout)
        } else {
            context.submit(work, failed)
        };
        self.pending_row_menu = Some(PendingMenu {
            token,
            prompt: Prompt::pending(tab, task),
            revision,
            index,
            point,
        });
    }

    pub(super) fn take_row_menu(&mut self, token: &Arc<()>) -> Option<(usize, POINT, Prompt)> {
        if !Arc::ptr_eq(&self.pending_row_menu.as_ref()?.token, token) {
            return None;
        }
        let pending = self.pending_row_menu.take()?;
        let tab = &self.tabs[self.active];
        if !pending.prompt.current(tab)
            || tab.order_revision != pending.revision
            || tab.filtering()
            || tab.loading
            || pending.index >= tab.entries.len()
            || !tab.selection.contains(pending.index)
            || self.edit.is_some()
            || self.modal_open()
        {
            return None;
        }
        Some((pending.index, pending.point, pending.prompt))
    }

    pub(super) fn context_recycle(&mut self, prompt: Prompt, plan: Captured) {
        if self.busy || !prompt.current(&self.tabs[self.active]) {
            return;
        }
        self.begin_edit(EditKind::Recycle(prompt), String::new());
        self.recycle_ready(self.edit_id, plan);
    }

    pub(super) fn recycle_ready(&mut self, id: u64, result: Result<Arc<RecyclePlan>, String>) {
        let Some(Edit {
            id: active,
            kind: EditKind::Recycle(prompt),
            ..
        }) = &mut self.edit
        else {
            return;
        };
        if *active != id || prompt.ready() {
            return;
        }
        if !prompt.current(&self.tabs[self.active]) {
            self.cancel_edit();
            return;
        }
        match result {
            Ok(plan) => prompt.plan = Some(plan),
            Err(error) => self.begin_edit(EditKind::DeleteFailure, tr(&error).into()),
        }
    }

    pub(super) fn confirm_recycle(&mut self, id: u64, context: &Workers) {
        let Some(Edit {
            id: active,
            kind: EditKind::Recycle(prompt),
            ..
        }) = &self.edit
        else {
            return;
        };
        if *active != id || self.busy {
            return;
        }
        if !prompt.matches_view(self) {
            self.cancel_edit();
            return;
        }
        let Some(plan) = prompt.plan.clone() else {
            return;
        };
        self.cancel_edit();
        self.run_background(
            move || Ok(Some(ItemChange::Recycled(Arc::new(plan.execute())))),
            true,
            context,
        );
    }
}

pub(super) fn notice(done: &Recycled) -> String {
    let count = done.record.len() + done.unrecorded;
    let mut message = fill("ごみ箱へ {0} 件移動しました", count);
    if let Some(reason) = &done.failure {
        message = format!(
            "{}  {}  {}  {}",
            tr("操作を完了できませんでした。"),
            fill("対象 {0} 件", done.requested),
            message,
            tr(reason)
        );
    }
    if done.unrecorded != 0 {
        message.push_str("  ");
        message.push_str(&fill(
            "履歴に記録できなかった項目が {0} 件あります",
            done.unrecorded,
        ));
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn menu_app(path: &Path) -> Explorer {
        let mut app = Explorer::create(None);
        let tab = app.current();
        tab.history.visit(path.into());
        tab.entries = Arc::new(vec![
            Entry::new("folder".into(), 0x10, 0, 0),
            Entry::new("b.txt".into(), 0, 1, 0),
        ]);
        tab.order = Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![0, 1]),
            Sort::default(),
            String::new(),
            || false,
        ));
        app
    }

    fn request_menu(app: &mut Explorer, workers: &Workers, index: usize) {
        let tab = app.current();
        let request = Message::RowMenu(tab.id, tab.order_revision, index, POINT::default());
        app.update(request, workers);
    }

    // Windowsのメニューを表示せず、表示直前と選択後の受け渡しを検証する。
    fn menu_reply(workers: &Workers) -> (Arc<()>, Captured) {
        let (token, plan, _) = row_reply(workers);
        (token, plan)
    }

    fn row_reply(workers: &Workers) -> (Arc<()>, Captured, bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < deadline);
            if let Some(Message::RowMenuReady(token, result, can_extract)) = workers.next() {
                return (token, result, can_extract);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn row_menu_checks_mixed_archives_without_changing_delete_or_probing_cloud() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let parent = temp.path();
        let workers = Workers::new(egui::Context::default());
        let mut app = menu_app(parent);
        let tab = app.current();
        tab.entries = Arc::new(vec![
            Entry::new("empty.zip".into(), 0, 22, 0),
            Entry::new("other.7z".into(), 0, 32, 0),
        ]);
        tab.order = Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![0, 1]),
            Sort::default(),
            String::new(),
            || false,
        ));
        tab.select_all();
        let mut empty = [0; 22];
        empty[..4].copy_from_slice(b"PK\x05\x06");
        fs::write(parent.join("empty.zip"), empty)?;
        let mut seven = [0; 32];
        seven[..6].copy_from_slice(b"7z\xbc\xaf\x27\x1c");
        fs::write(parent.join("other.7z"), seven)?;
        let check = |app: &mut Explorer, expected| {
            request_menu(app, &workers, 0);
            let (token, plan, can_extract) = row_reply(&workers);
            assert!(app.take_row_menu(&token).is_some());
            assert_eq!(plan.unwrap().paths().len(), 2);
            assert_eq!(can_extract, expected);
        };
        check(&mut app, true);
        fs::write(parent.join("other.7z"), [b'x'; 32])?;
        check(&mut app, false);
        app.places = Arc::new((
            vec![Place {
                label: "OneDrive".into(),
                path: parent.into(),
                cloud: true,
                network: false,
                capacity: None,
            }],
            vec![],
        ));
        check(&mut app, true);
        Ok(())
    }

    #[test]
    fn row_menu_reuses_the_entire_pre_menu_plan_after_replacement() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("folder");
        let b = temp.path().join("b.txt");
        let old = temp.path().join("old");
        fs::create_dir(&folder)?;
        fs::write(&b, "B")?;
        let workers = Workers::new(egui::Context::default());
        let mut app = menu_app(temp.path());
        app.current().select_all();
        request_menu(&mut app, &workers, 1);
        assert!(!app.busy && !app.modal_open());
        let (token, result) = menu_reply(&workers);
        let (index, _, prompt) = app.take_row_menu(&token).unwrap();
        let original = result.as_ref().unwrap().clone();
        assert_eq!(index, 1);
        assert_eq!(original.paths(), &[folder.clone(), b.clone()]);

        // メニューを開いている間に、同名の別の空フォルダーに置換する。
        fs::rename(&folder, &old)?;
        fs::create_dir(&folder)?;
        app.context_recycle(prompt, result);
        let Some(EditKind::Recycle(question)) = app.edit.as_ref().map(|edit| &edit.kind) else {
            panic!("削除確認が表示されていません");
        };
        assert!(Arc::ptr_eq(question.plan.as_ref().unwrap(), &original));
        app.update(Message::Cancel, &workers);
        assert!(folder.is_dir() && old.is_dir());
        assert_eq!(fs::read(&b)?, b"B");
        Ok(())
    }

    #[test]
    fn row_menu_keeps_other_commands_when_capture_fails_without_retrying_delete() -> io::Result<()>
    {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("folder");
        let b = temp.path().join("b.txt");
        fs::write(&b, "B")?;
        let workers = Workers::new(egui::Context::default());
        let mut app = menu_app(temp.path());
        app.current().select(1, false, false);
        request_menu(&mut app, &workers, 0);
        let (token, result) = menu_reply(&workers);
        assert!(result.is_err());
        let (_, _, prompt) = app.take_row_menu(&token).unwrap();
        assert_eq!(app.current().single_path().as_ref(), Some(&folder));
        assert!(!app.modal_open());
        fs::create_dir(&folder)?;
        app.context_recycle(prompt, result);
        assert!(matches!(
            app.edit.as_ref().map(|edit| &edit.kind),
            Some(EditKind::DeleteFailure)
        ));
        assert!(!app.busy);
        assert!(folder.is_dir());
        assert_eq!(fs::read(b)?, b"B");
        Ok(())
    }

    #[test]
    fn row_menu_rejects_superseded_cancelled_and_stale_responses() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let workers = Workers::new(egui::Context::default());
        let mut app = menu_app(temp.path());
        request_menu(&mut app, &workers, 0);
        let (old, _) = menu_reply(&workers);
        request_menu(&mut app, &workers, 1);
        let (token, _) = menu_reply(&workers);
        assert!(app.take_row_menu(&old).is_none());
        assert_eq!(app.take_row_menu(&token).unwrap().0, 1);
        assert!(app.take_row_menu(&token).is_none());

        request_menu(&mut app, &workers, 1);
        let (token, _) = menu_reply(&workers);
        app.current().select(1, false, false);
        assert!(app.take_row_menu(&token).is_none());
        request_menu(&mut app, &workers, 1);
        let (token, _) = menu_reply(&workers);
        app.current().invalidate_order();
        assert!(app.take_row_menu(&token).is_none());
        request_menu(&mut app, &workers, 1);
        let (token, _) = menu_reply(&workers);
        app.current().request.advance();
        assert!(app.take_row_menu(&token).is_none());
        request_menu(&mut app, &workers, 1);
        let (token, _) = menu_reply(&workers);
        app.update(Message::Cancel, &workers);
        assert!(app.take_row_menu(&token).is_none());

        request_menu(&mut app, &workers, 1);
        let (token, _) = menu_reply(&workers);
        let input = egui::RawInput {
            focused: true,
            events: vec![egui::Event::Text("a".into())],
            ..Default::default()
        };
        app.row_menu_input(&input, false);
        assert!(app.take_row_menu(&token).is_none());

        app.current().history.visit(PathBuf::new());
        request_menu(&mut app, &workers, 0);
        assert!(app.pending_row_menu.is_none());
        Ok(())
    }

    #[test]
    fn recycle_confirmation_ignores_late_and_unrelated_events() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("テスト😀.txt");
        std::fs::write(&path, "original")?;
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.update(Message::Navigate(temp.path().into()), &workers);
        let deadline = Instant::now() + Duration::from_secs(10);
        let pump = |app: &mut Explorer| {
            assert!(Instant::now() < deadline);
            if let Some(message) = workers.next() {
                app.update(message, &workers);
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        while app.current().loading || app.current().sort_task.is_some() {
            pump(&mut app);
        }
        app.current().select_all();
        app.update(Message::Keyboard(Key::Recycle), &workers);
        let old = app.edit.as_ref().unwrap().id;
        app.update(Message::Cancel, &workers);
        app.update(Message::Keyboard(Key::Recycle), &workers);
        let id = app.edit.as_ref().unwrap().id;
        app.update(Message::RecycleReady(old, Err("古い結果".into())), &workers);
        while let Some(EditKind::Recycle(p)) = app.edit.as_ref().map(|e| &e.kind) {
            if p.ready() {
                assert!(p.question().contains("テスト😀.txt"));
                break;
            }
            pump(&mut app);
        }
        assert!(
            matches!(app.edit.as_ref().map(|e| &e.kind), Some(EditKind::Recycle(p)) if p.ready())
        );
        app.update(Message::Submit, &workers);
        app.update(Message::ConfirmRecycle(old), &workers);
        assert!(app.modal_open() && !app.busy);
        app.current().selection = Arc::default();
        app.update(Message::ConfirmRecycle(id), &workers);
        assert!(!app.modal_open() && !app.busy);
        assert_eq!(std::fs::read_to_string(&path)?, "original");
        Ok(())
    }

    #[test]
    fn recycle_failure_counts_only_verified_items() {
        let done = Recycled {
            requested: 3,
            record: Arc::default(),
            unrecorded: 1,
            failure: Some("ごみ箱への移動を確認できません".into()),
        };
        let text = notice(&done);
        assert!(
            text.contains("対象 3 件")
                && text.contains("ごみ箱へ 1 件")
                && text.contains("確認できません")
        );
    }
}
