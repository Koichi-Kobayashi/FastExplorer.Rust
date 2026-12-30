//! 通常一覧からごみ箱へ移す確認。準備中もEscで閉じられる。
//! 確認文と実行に同じ計画を使い、一覧の再取得や遅れて届いた通知で対象を変えない。
use super::*;
use crate::{
    journal::{RecyclePlan, Recycled, prepare_recycle},
    language::{fill, selected_count, tr},
};

pub struct Prompt {
    task: Task,
    tab: u64,
    generation: Generation,
    selection: Arc<Selection>,
    plan: Option<Arc<RecyclePlan>>,
}

impl Drop for Prompt {
    fn drop(&mut self) {
        self.task.cancel();
    }
}

impl Prompt {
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
}

impl Explorer {
    pub(super) fn prepare_recycle(&mut self, paths: SelectedPaths, context: &Workers) {
        let tab = &self.tabs[self.active];
        let selection = paths.selection.clone();
        let id = self.edit_id.wrapping_add(1);
        let task = context.submit(
            move |task| {
                let prepare = || -> Result<_, String> {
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
                };
                Message::RecycleReady(id, prepare())
            },
            Message::RecycleReady(id, Err("選択内容を確認してください".into())),
        );
        let prompt = Prompt {
            task,
            tab: tab.id,
            generation: tab.request,
            selection,
            plan: None,
        };
        self.begin_edit(EditKind::Recycle(prompt), String::new());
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
        if !prompt.current(&self.tabs[self.active]) {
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
