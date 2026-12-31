//! 実体と表示用の属性は同じ添字で固定し、並べ替えるのは表示順だけ。
//! 別フォルダーにある同名ファイルを名前から引き直すことはしない。
use super::*;
use crate::{app::ListOrder, keyboard::Key};
use fast_explorer::entries::{self, Column, Sort};

// 結果用の一時テーブルでは OneDrive 列は常に非表示。そのスロットを
// フルパス順の識別にだけ使う。実タブの Sort や共通の列設定には渡さない。
pub const FULL_PATH: Column = Column::Cloud;

#[derive(Default)]
pub struct Rows {
    paths: Arc<Vec<Item>>,
    pub(super) entries: Arc<Vec<Entry>>,
    pub(super) order: Arc<ListOrder>,
}

impl std::ops::Deref for Rows {
    type Target = [Item];
    fn deref(&self) -> &[Item] {
        &self.paths
    }
}

impl Rows {
    pub(super) fn new(
        paths: Vec<Item>,
        entries: Vec<Entry>,
        sort: Sort,
        explorer_order: bool,
        tags: &Tags,
        task: &Task,
    ) -> Option<Arc<Self>> {
        let data = Self {
            paths: Arc::new(paths),
            entries: Arc::new(entries),
            ..Default::default()
        };
        data.sorted(sort, explorer_order, Some(tags), task)
    }

    fn sorted(
        &self,
        sort: Sort,
        explorer_order: bool,
        tags: Option<&Tags>,
        task: &Task,
    ) -> Option<Arc<Self>> {
        let mut keys = Vec::new();
        if sort.column == FULL_PATH {
            keys.reserve(self.len());
            for item in self.iter() {
                if task.is_cancelled() {
                    return None;
                }
                keys.push(
                    crate::interop::file::upper(&item.path.to_string_lossy())
                        .encode_utf16()
                        .collect(),
                );
            }
        } else if let Some(tags) = tags.filter(|_| sort.column == Column::Tags) {
            keys.reserve(self.len());
            for item in self.iter() {
                if task.is_cancelled() {
                    return None;
                }
                let names = tags
                    .badges(&item.path)
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                keys.push(crate::interop::file::upper(&names).encode_utf16().collect());
            }
        }
        if task.is_cancelled() {
            return None;
        }
        // フルパスとタグは共に、名前とは別の文字列キーを比較する。
        let by = if sort.column == FULL_PATH {
            Sort {
                column: Column::Tags,
                ..sort
            }
        } else {
            sort
        };
        let order = entries::sort_indices_with_tags(&self.entries, by, &keys);
        let order = ListOrder::build(
            &self.entries,
            Arc::new(order),
            sort,
            String::new(),
            explorer_order && sort.descending,
            || task.is_cancelled(),
        );
        (!task.is_cancelled()).then(|| {
            Arc::new(Self {
                paths: self.paths.clone(),
                entries: self.entries.clone(),
                order: Arc::new(order),
            })
        })
    }
}

impl Results {
    pub fn click(&mut self, row: usize, control: bool, shift: bool) {
        if row < self.table.entries.len() {
            self.pending = None;
            self.table.select(row, control, shift);
        }
    }

    pub fn clear(&mut self) {
        self.pending = None;
        self.table.selection = Arc::default();
        self.table.anchor = self.table.cursor;
    }

    pub fn select_range(&mut self, rows: std::ops::Range<usize>, append: bool, upwards: bool) {
        self.pending = None;
        self.table.select_marquee(rows, append, upwards);
    }

    pub(super) fn selected(&self) -> Option<usize> {
        let table = &self.table;
        match table.selection.count(table.entries.len()) {
            0 => None,
            1 => table.single_index(),
            _ => table
                .cursor
                .filter(|&i| table.selection.contains(i))
                .or_else(|| {
                    table
                        .order
                        .visible
                        .iter()
                        .copied()
                        .find(|&i| table.selection.contains(i))
                }),
        }
    }

    pub fn sort_request(&self, column: Column) -> Message {
        Message::TagSort(self.ticket.clone(), column)
    }
}

impl Explorer {
    pub(crate) fn active_tag_view(&self) -> Option<&Results> {
        let tab = &self.tabs[self.active];
        let key = tag_key(tab.history.location()?)?;
        self.tag_view.as_ref().filter(|v| {
            v.tab == tab.id
                && v.request == tab.request
                && !tab.loading
                && v.source.ptr_eq(&Arc::downgrade(&self.tags))
                && v.id == self.tags.id_for_key(key)
        })
    }

    pub(in crate::app) fn sort_tag_view(
        &mut self,
        ticket: &Arc<()>,
        column: Column,
        workers: &Workers,
    ) {
        if !self
            .active_tag_view()
            .is_some_and(|v| Arc::ptr_eq(ticket, &v.ticket))
        {
            return;
        }
        let Some(view) = &mut self.tag_view else {
            return;
        };
        let Some(rows) = view.items.clone() else {
            return;
        };
        let sort = Sort {
            column,
            descending: view.table.sort.column == column && !view.table.sort.descending,
        };
        // 旧順序で開いたメニューや遅れて届いた確認結果を採用しない。
        view.pending = None;
        if let Some(task) = view.task.take() {
            task.cancel();
        }
        view.table.sort = sort;
        view.ticket = Arc::new(());
        let token = view.ticket.clone();
        let tags = self.tags.clone();
        let explorer_order = self.preferences.explorer_order;
        view.task = Some(workers.submit(
            move |task| {
                Message::Tagged(token, rows.sorted(sort, explorer_order, Some(&tags), &task))
            },
            Message::Tagged(view.ticket.clone(), None),
        ));
    }

    pub(in crate::app) fn tag_key_command(&mut self, key: Key, workers: &Workers) -> bool {
        if self.tabs[self.active]
            .history
            .location()
            .and_then(tag_key)
            .is_none()
        {
            return false;
        }
        match key {
            Key::Move(..)
            | Key::Horizontal(_)
            | Key::FocusRow(_)
            | Key::ToggleRow
            | Key::SelectAll
            | Key::ClearSelection
            | Key::Enter => {}
            Key::Copy
            | Key::Cut
            | Key::Paste
            | Key::Recycle
            | Key::PermanentDelete
            | Key::Rename => {
                let action = match key {
                    Key::Copy => Action::Copy,
                    Key::Cut => Action::Cut,
                    Key::Paste => Action::Paste,
                    Key::Rename => Action::Rename,
                    Key::PermanentDelete => Action::Permanent,
                    _ => Action::Recycle,
                };
                return self.selected_tag_action(action, workers);
            }
            // サイドバーや通常一覧の操作へタグの選択を渡さない。
            Key::Group(_) | Key::Extract(_) | Key::NewFolder | Key::NewTextFile => return true,
            _ => return false,
        }
        if self.edit.is_some()
            || self.modal_open()
            || eframe::egui::Popup::is_any_open(&workers.ctx())
            || self.active_tag_view().is_none()
        {
            return true;
        }
        let Some(view) = &mut self.tag_view else {
            return true;
        };
        match key {
            Key::Horizontal(direction) => {
                view.table.scroll_columns(direction);
                return true;
            }
            Key::ClearSelection => {
                if !workers
                    .ctx()
                    .input(|i| i.pointer.primary_down() || i.pointer.primary_released())
                {
                    view.clear();
                }
                return true;
            }
            Key::Enter => {
                if view.table.single_index().is_some() {
                    self.selected_tag_action(Action::Open, workers);
                }
                return true;
            }
            Key::Move(movement, extend) => view.table.move_cursor(movement, extend),
            Key::FocusRow(movement) => view.table.focus_row(movement),
            Key::ToggleRow => view.table.toggle_cursor(),
            Key::SelectAll => view.table.select_all(),
            _ => return false,
        }
        view.pending = None;
        true
    }
}
