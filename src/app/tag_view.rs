//! タグタブには異なる親フォルダーの項目が並ぶ。通常の一覧とは別に絶対パスを保持する。
use super::{Explorer, Generation, Message, Tags, Task, Workers};
use fast_explorer::navigation::tag_key;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

pub struct Item {
    pub path: Arc<Path>,
    pub directory: bool,
}

pub struct Results {
    tab: u64,
    request: Generation,
    source: Weak<Tags>,
    ticket: Arc<()>,
    task: Option<Task>,
    pub id: Option<u64>,
    pub items: Option<Arc<Vec<Item>>>,
    pub selected: Option<usize>,
}

impl Results {
    pub fn loading(&self) -> bool {
        self.task.is_some()
    }

    pub(super) fn receive(&mut self, ticket: &Arc<()>, items: Option<Arc<Vec<Item>>>) {
        if Arc::ptr_eq(&self.ticket, ticket) {
            self.task = None;
            self.items = items;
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
    // WPF の SelectedItem と同様に、複数選択中でも編集するのは現在の 1 件だけ。
    // 選択範囲を残したまま、表示中の一覧に含まれている項目から対象を決める。
    fn selected_tag_target(&self) -> Option<PathBuf> {
        let tab = &self.tabs[self.active];
        if tab.loading || tab.filtering() {
            return None;
        }
        if tab.history.location().and_then(tag_key).is_some() {
            let view = self.tag_view.as_ref()?;
            if view.tab != tab.id
                || view.request != tab.request
                || !view.source.ptr_eq(&Arc::downgrade(&self.tags))
            {
                return None;
            }
            return Some(view.items.as_ref()?.get(view.selected?)?.path.to_path_buf());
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
        if !self.busy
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
        // 未登録キーは空のまま保持する。search(None, ...) は全件検索なので渡さない。
        let task = id.map(|id| {
            let tags = self.tags.clone();
            let token = ticket.clone();
            workers.submit(
                move |task| {
                    let items = tags
                        .search(Some(id), "")
                        .into_iter()
                        .take_while(|_| !task.is_cancelled())
                        .filter_map(|path| {
                            let metadata = path.metadata().ok()?;
                            Some(Item {
                                path,
                                directory: metadata.is_dir(),
                            })
                        })
                        .collect();
                    Message::Tagged(token, Some(Arc::new(items)))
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
            id,
            items: id.is_none().then(Arc::default),
            selected: None,
        });
    }
}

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
        app.tag_view.as_mut().unwrap().selected = Some(0);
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
