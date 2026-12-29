//! WPF の TagsText は表示順のタグ名を「, 」で区切った文字列。
//! 比較のたびにパスを作ったりデータベースに問い合わせたりしない。
use super::*;
use std::sync::Weak;

// タグを変更するたびに新しい Arc が届く。以前の一覧は比較用の参照だけを残し、
// バックグラウンドタブのために過去の全割り当てをメモリに残さない。
#[derive(Clone, Default)]
pub(super) struct Source(Weak<Tags>);

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

impl Source {
    pub(super) fn sort(
        &self,
        rows: &[Entry],
        sort: Sort,
        parent: &Path,
        task: &Task,
    ) -> Vec<usize> {
        if sort.column != Column::Tags {
            return entries::sort_indices(rows, sort);
        }
        let Some(tags) = self.0.upgrade().filter(|tags| !tags.empty()) else {
            return entries::sort_indices(rows, sort);
        };
        let mut keys = Vec::with_capacity(rows.len());
        let mut path = parent.to_owned();
        let mut names = String::new();
        for row in rows {
            if task.is_cancelled() {
                return Vec::new();
            }
            path.push(&row.name);
            names.clear();
            for tag in tags.badges(&path) {
                if !names.is_empty() {
                    names.push_str(", ");
                }
                names.push_str(&tag.name);
            }
            path.pop();
            // 数字を含むタグ名も文字列順。タグ名が同じときだけファイル名を自然順で比較。
            keys.push(if names.is_empty() {
                Vec::new()
            } else {
                crate::interop::file::upper(&names).encode_utf16().collect()
            });
        }
        entries::sort_indices_with_tags(rows, sort, &keys)
    }
}

impl Tab {
    pub(super) fn sort_source(&self) -> Source {
        if self.sort.column == Column::Tags {
            self.tag_source.clone()
        } else {
            Source::default()
        }
    }
}

impl Explorer {
    pub(super) fn sync_tag_sort(&mut self, workers: &Workers) {
        let tab = &mut self.tabs[self.active];
        if tab.tag_source.0.as_ptr() == Arc::as_ptr(&self.tags) {
            return;
        }
        tab.tag_source = Source(Arc::downgrade(&self.tags));
        // 読み込み中は受信時の ensure_order が新旧の参照を比較する。
        if tab.sort.column == Column::Tags
            && tab.history.current().is_some()
            && !tab.loading
            && !tab.deferred
        {
            tab.request_order(workers);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::{Edit, Tag, Targets, sqlite};

    fn settle(app: &mut Explorer, workers: &Workers) {
        let end = Instant::now() + Duration::from_secs(15);
        while app.current().loading || app.current().sort_task.is_some() {
            assert!(Instant::now() < end, "並べ替えが完了しませんでした");
            if let Some(msg) = workers.next() {
                app.update(msg, workers);
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        assert!(app.current().error.is_none());
    }

    fn names(app: &Explorer) -> Vec<String> {
        let tab = &app.tabs[app.active];
        tab.order
            .visible
            .iter()
            .map(|&i| tab.entries[i].name.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn tag_sort_tracks_assignments_late_loading_refresh_and_direction() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let parent = root.path().join("資料");
        std::fs::create_dir_all(parent.join("フォルダー"))?;
        for name in ["file2", "file10", "A", "B", "C"] {
            std::fs::write(parent.join(name), b"")?;
        }
        let add = |name: &str, order, file: &str| {
            sqlite::save(
                root.path(),
                Edit::Add(
                    Tag {
                        name: name.into(),
                        order,
                        ..Default::default()
                    },
                    Some(Targets::Single(parent.join(file))),
                ),
            )
        };
        add("Tag2", 10, "A")?;
        add("tag10", 20, "B")?;
        let initial = add("品質", 30, "C")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.update(Message::Navigate(parent.clone()), &workers);
        settle(&mut app, &workers);
        app.update(Message::Sort(Column::Tags), &workers);
        // 最初の並べ替えが完了する前に、後から設定ファイルのタグが届く。
        app.tags = Arc::new(initial);
        app.sync_tag_view(&workers);
        settle(&mut app, &workers);
        assert_eq!(
            names(&app),
            ["フォルダー", "file2", "file10", "B", "A", "C"]
        );
        let index = app.current().order.visible[4];
        app.current().select(index, false, false);
        app.update(Message::Sort(Column::Tags), &workers);
        settle(&mut app, &workers);
        assert_eq!(
            names(&app),
            ["フォルダー", "C", "A", "B", "file10", "file2"]
        );
        assert_eq!(app.current().single_path(), Some(parent.join("A")));

        // 同じタグ名の接頭辞を持つ場合、表示順に結合した文字列全体で比較する。
        let id = app.tags.id_for_key("Tag2").unwrap();
        app.tags = Arc::new(sqlite::save(
            root.path(),
            Edit::Assign(id, Targets::Single(parent.join("c")), true),
        )?);
        app.sync_tag_view(&workers);
        settle(&mut app, &workers);
        assert_eq!(
            names(&app),
            ["フォルダー", "C", "A", "B", "file10", "file2"]
        );
        let id = app.tags.id_for_key("tag10").unwrap();
        app.tags = Arc::new(sqlite::save(
            root.path(),
            Edit::Assign(id, Targets::Single(parent.join("file2")), true),
        )?);
        app.sync_tag_view(&workers);
        settle(&mut app, &workers);
        assert_eq!(
            names(&app),
            ["フォルダー", "C", "A", "file2", "B", "file10"]
        );
        let loaded = app.current().order.clone();
        app.sync_tag_view(&workers);
        assert!(app.current().sort_task.is_none());
        app.current().load(Destination::Refresh, &workers);
        settle(&mut app, &workers);
        assert!(!Arc::ptr_eq(&loaded, &app.current().order));
        assert_eq!(
            names(&app),
            ["フォルダー", "C", "A", "file2", "B", "file10"]
        );
        Ok(())
    }
}
