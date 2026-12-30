//! 別ペインで移動が終わったら、移動元だけを通常の変更通知と同じ待ち行列に入れる。
use super::*;

impl Explorer {
    pub(crate) fn refresh_drop_sources(&mut self, outcome: &Outcome) {
        if outcome.sources.is_empty() {
            return;
        }
        // 直後の watch_folder で監視通知とまとめる。共有など通知のない場所でも、
        // 編集終了を待ち、更新時点で選択されていた名前だけを再選択する。
        let due = Instant::now() + Duration::from_millis(150);
        for tab in &mut self.tabs {
            if !tab.deferred
                && let Some(path) = tab.history.current()
                && outcome
                    .sources
                    .iter()
                    .any(|source| file_drop::same_folder(source, path))
            {
                tab.watch.due.get_or_insert(due);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_move_reuses_one_watch_refresh_and_keeps_edit_and_selection() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("移動元");
        let destination = temp.path().join("移動先");
        std::fs::create_dir(&source)?;
        std::fs::write(source.join("残す.txt"), b"keep")?;
        std::fs::write(source.join("新規.txt"), b"new")?;
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let tab = app.current();
        tab.history.visit(source.clone());
        tab.entries = Arc::new(vec![
            Entry::new("移動済み.txt".into(), 0, 0, 0),
            Entry::new("残す.txt".into(), 0, 4, 0),
        ]);
        tab.order = Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![0, 1]),
            Sort::default(),
            String::new(),
            || false,
        ));
        tab.select_all();
        let flag = Arc::new(AtomicBool::new(false));
        tab.watch.dirty = Some(flag.clone());
        let mut unrelated = Tab::new(1);
        unrelated.history.visit(destination.clone());
        app.tabs.push(unrelated);
        let mut outcome = Outcome::failed(destination);
        outcome.result = Ok(());
        app.refresh_drop_sources(&outcome);
        assert!(app.current().watch.due.is_none());
        outcome.sources.push(source.clone());
        app.refresh_drop_sources(&outcome);
        assert!(app.current().watch.due.is_some());
        assert!(app.tabs[1].watch.due.is_none());

        // OSの変更通知と転送完了が重なっても既存の期限を後ろにずらさない。
        let now = Instant::now();
        app.current().watch.due = Some(now);
        flag.store(true, Ordering::Release);
        app.refresh_drop_sources(&outcome);
        app.begin_edit(EditKind::Rename(source.join("残す.txt")), "編集中".into());
        app.watch_folder(5, &workers);
        assert_eq!(app.current().watch.due, Some(now));
        assert!(app.watcher.task.is_none());
        assert_eq!(app.edit.as_ref().unwrap().text, "編集中");
        app.cancel_edit();
        app.watch_folder(5, &workers);
        assert!(app.watcher.task.is_some());
        let end = Instant::now() + Duration::from_secs(10);
        while app.watcher.task.is_some() {
            assert!(Instant::now() < end);
            if let Some(message) = workers.next() {
                app.update(message, &workers);
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        app.watch_folder(5, &workers);
        assert!(app.watcher.task.is_none() && app.current().watch.due.is_none());
        assert_eq!(app.current().single_path(), Some(source.join("残す.txt")));
        Ok(())
    }
}
