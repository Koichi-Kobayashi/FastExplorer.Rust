//! 完全削除を「選択の確認 → ダイアログ → 実行」の順に進める。
//! 準備と実行はワーカーに任せ、確認を待つ間はファイルをロックしない。
use super::*;
use crate::journal::permanent::{Plan, Report};
use crate::language::{fill, tr};

impl Explorer {
    pub(crate) fn cancel_permanent(&mut self) -> bool {
        if matches!(
            self.edit.as_ref().map(|edit| &edit.kind),
            Some(EditKind::Permanent(_) | EditKind::DeleteFailure)
        ) {
            self.cancel_edit();
            true
        } else {
            self.current()
                .bin
                .as_mut()
                .is_some_and(|bin| bin.cancel_permanent())
        }
    }

    pub(super) fn prepare_permanent(&mut self, context: &Workers) {
        if self.busy || self.edit.is_some() || self.modal_open() {
            return;
        }
        let tab = self.current();
        if tab.loading || tab.filtering() || tab.sort_task.is_some() || tab.deferred {
            return;
        }
        if let Some(bin) = tab.bin.as_mut() {
            // ごみ箱では元のパスに別ファイルがあるかもしれない。必ず Shell の項目を使う。
            bin.ask_permanent();
            return;
        }
        let Some(folder) = tab.history.current() else {
            return;
        };
        if tab.selection.count(tab.order.visible.len()) == 0 {
            return;
        }
        let paths = tab.selected_paths(folder.into());
        let selection = paths.selection.clone();
        let (id, generation) = (tab.id, tab.request);
        self.busy = true;
        self.note.clear();
        let failed = Message::DeleteReady(id, generation, selection.clone(), None);
        _ = context.submit(
            move |_| {
                let plan = Plan::capture(&paths.parent, paths.rows());
                Message::DeleteReady(id, generation, selection, plan.map(Arc::new))
            },
            failed,
        );
    }

    pub(super) fn delete_ready(
        &mut self,
        id: u64,
        generation: Generation,
        selection: &Arc<Selection>,
        plan: Option<Arc<Plan>>,
    ) {
        self.busy = false;
        let tab = &self.tabs[self.active];
        if !tab.accepts_operation(id, generation)
            || !Arc::ptr_eq(&tab.selection, selection)
            || self.edit.is_some()
            || self.modal_open()
            || tab.filtering()
        {
            return;
        }
        if let Some(plan) = plan {
            self.begin_edit(EditKind::Permanent(plan), String::new());
        } else {
            self.begin_edit(
                EditKind::DeleteFailure,
                tr("選択内容を確認してください").into(),
            );
        }
    }

    pub(super) fn confirm_permanent(&mut self, id: u64, context: &Workers) {
        let Some(Edit {
            kind: EditKind::Permanent(plan),
            id: current,
            ..
        }) = &self.edit
        else {
            return;
        };
        if self.busy || *current != id {
            return;
        }
        let plan = plan.clone();
        self.cancel_edit();
        self.busy = true;
        let tab = self.current();
        let (tab_id, generation) = (tab.id, tab.request);
        _ = context.submit(
            move |_| Message::Deleted(tab_id, generation, Some(Arc::new(plan.execute()))),
            Message::Deleted(tab_id, generation, None),
        );
    }

    pub(super) fn deleted(
        &mut self,
        id: u64,
        generation: Generation,
        report: Option<&Report>,
        context: &Workers,
    ) {
        self.busy = false;
        self.note = if let Some(report) = report {
            let mut text = format!("{}  {}", tr("完全削除"), fill("{0} 件完了", report.done));
            if let Some((name, reason)) = &report.first_error {
                text.push_str(&format!(
                    " / {}  {} ({})",
                    fill("{0} 件失敗", report.failed),
                    name.to_string_lossy(),
                    tr(reason)
                ));
            }
            text
        } else {
            tr("操作を完了できませんでした。").into()
        };
        // 一部の子だけが消えた場合も再列挙する。別の場所に移動済みなら触れない。
        if let Some(index) = self
            .tabs
            .iter()
            .position(|t| t.accepts_operation(id, generation))
        {
            let tab = &mut self.tabs[index];
            tab.watch.acknowledge();
            tab.load(Destination::Reconcile, context);
            if index == self.active
                && report.is_none_or(|r| r.failed != 0)
                && self.edit.is_none()
                && !self.modal_open()
            {
                self.begin_edit(EditKind::DeleteFailure, self.note.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn permanent_delete_uses_confirmed_rows_and_reselects_survivors() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = |name: &str| temp.path().join(name);
        for name in ["A.txt", "B.txt", "選択外.log"] {
            fs::write(path(name), b"original")?;
        }
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let wait = |app: &mut Explorer| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while app.busy || app.current().loading || app.current().sort_task.is_some() {
                assert!(Instant::now() < deadline);
                if let Some(message) = workers.next() {
                    app.update(message, &workers);
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        };
        app.update(Message::Navigate(temp.path().into()), &workers);
        wait(&mut app);
        app.current().filter = "*.txt".into();
        app.current().request_order(&workers);
        wait(&mut app);
        app.current().select_all();
        app.prepare_permanent(&workers);
        let first = app.current().order.visible[0];
        app.current().select(first, false, false);
        wait(&mut app);
        assert!(!app.modal_open(), "準備中に選択が変われば確認を取り下げる");

        app.current().select_all();
        app.prepare_permanent(&workers);
        wait(&mut app);
        let edit = app.edit.as_ref().unwrap();
        let EditKind::Permanent(plan) = &edit.kind else {
            panic!()
        };
        assert_eq!(plan.question().1, "選択した2件の項目を完全に削除しますか？");
        let id = edit.id;
        app.update(Message::ConfirmPermanent(id.wrapping_sub(1)), &workers);
        assert!(app.modal_open() && !app.busy);
        fs::rename(path("B.txt"), path("移動先.log"))?;
        fs::write(path("B.txt"), b"replacement")?;
        fs::write(path("C.txt"), b"new")?;
        app.update(Message::ConfirmPermanent(id), &workers);
        wait(&mut app);
        assert!(matches!(
            app.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::DeleteFailure)
        ));
        assert!(app.note.contains("1 件失敗") && app.note.contains("B.txt"));
        assert!(!path("A.txt").try_exists()?);
        assert_eq!(fs::read(path("B.txt"))?, b"replacement");
        assert_eq!(fs::read(path("選択外.log"))?, b"original");
        assert_eq!(fs::read(path("C.txt"))?, b"new");
        assert_eq!(app.current().single_path(), Some(path("B.txt")));
        assert!(app.journal.next(false).is_none());
        Ok(())
    }
}
