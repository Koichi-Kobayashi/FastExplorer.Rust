//! 左右の一覧は独立させ、表示設定と保存処理だけを共有する。
use super::*;

impl Explorer {
    pub fn other_pane(&self, ctx: &Workers) -> Self {
        let mut pane = Self::create(None);
        pane.waiting_session = false;
        pane.current().history.visit(PathBuf::new());
        pane.places = self.places.clone();
        pane.store = self.store.clone();
        pane.vertical = self.vertical;
        pane.sync_settings(self, ctx);
        pane
    }

    pub fn sync_settings(&mut self, other: &Self, ctx: &Workers) {
        self.pane = other.pane;
        if self.preferences != other.preferences {
            self.apply_preferences(other.preferences, ctx);
        }
        if self.column_version != other.column_version {
            self.column_version = other.column_version;
            self.columns = other.columns.clone();
            for tab in &mut self.tabs {
                tab.ensure_visible_sort(self.columns.layout, ctx);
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
        if self.places.0.is_empty() {
            self.places = left.places.clone();
        }
    }

    pub fn move_to(&mut self, id: u64, other: &mut Self) -> bool {
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        let tab = &self.tabs[index];
        if self.busy
            || other.busy
            || tab.locked
            || tab.loading
            || tab.filtering()
            || self.modal_open()
            || other.modal_open()
        {
            return false;
        }
        self.cancel_redirect(id);
        let mut tab = self.tabs.remove(index);
        // ファイル一覧そのものを移すため、大きなフォルダーでも再列挙や複製は不要。
        // 受け側の非同期メッセージと混ざらないようにタブIDを振り直す。
        tab.id = other.next_tab;
        other.next_tab = other.next_tab.wrapping_add(1);
        tab.group = None;
        tab.last_click = None;
        if self.tabs.is_empty() {
            let mut home = Tab::new(self.next_tab);
            self.next_tab = self.next_tab.wrapping_add(1);
            home.history.visit(PathBuf::new());
            home.set_density(self.preferences.density);
            self.tabs.push(home);
        }
        self.prune_groups();
        let next = if index < self.active {
            self.active - 1
        } else {
            self.active.min(self.tabs.len() - 1)
        };
        self.tab_history.close(id, self.tabs[next].id);
        self.switch(next);
        other.insert_tab(other.tabs.len(), tab);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(!left.move_to(0, &mut right));
        left.current().locked = false;
        assert!(left.move_to(0, &mut right));
        assert!(left.current().history.is_home());
        let moved = right.current();
        assert_eq!(moved.history.back(), Some(Path::new("親")));
        assert!(Arc::ptr_eq(&files, &moved.entries));
        assert!(moved.selection.contains(0));
        assert_eq!(moved.offset, 48.0);
        assert_ne!(moved.id, 0);
    }
}
