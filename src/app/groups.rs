//! グループの所属と並び順。描画する方向が変わっても同じ順番を使う。
use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub color: [u8; 3],
    pub expanded: bool,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            name: "新しいグループ".into(),
            color: [30, 144, 255],
            expanded: true,
        }
    }
}

pub type Groups = std::collections::BTreeMap<u64, Group>;

#[derive(Clone)]
pub enum GroupAction {
    Create(u64, Group),
    Change(u64, Group),
    Toggle(u64),
    Edit(u64),
    Ungroup(u64),
    AddTab(u64),
    OtherPane(u64),
    Place(u64, u64, bool),
}

impl Explorer {
    /// キーでの巡回は見えているタブだけを使う。明示的な履歴復元は switch で展開できる。
    pub(super) fn cycle_tab(&self, reverse: bool) -> usize {
        let len = self.tabs.len();
        (1..len)
            .map(|step| (self.active + if reverse { len - step } else { step }) % len)
            .find(|&i| {
                self.tabs[i]
                    .group
                    .and_then(|id| self.groups.get(&id))
                    .is_none_or(|g| g.expanded)
            })
            .unwrap_or(self.active)
    }

    /// グループの末尾を閉じても、同じグループの前のタブを優先する。
    pub(super) fn after_close(&self, index: usize) -> usize {
        if index != self.active {
            return self.active - usize::from(index < self.active);
        }
        if let Some(group) = self.tabs[index].group
            && self.tabs.get(index + 1).and_then(|t| t.group) != Some(group)
            && index > 0
            && self.tabs[index - 1].group == Some(group)
        {
            return index - 1;
        }
        index.min(self.tabs.len().saturating_sub(2))
    }

    /// ＋の追加位置。縦タブの末尾設定だけはグループ外に作る。
    pub(super) fn new_tab_position(&self) -> (usize, Option<u64>) {
        if self.vertical && !self.preferences.after_selected {
            return (self.tabs.len(), None);
        }
        let source = &self.tabs[self.active];
        let group = source.group.filter(|id| self.groups.contains_key(id));
        // 新規タブ自体は常に未ロック。同じグループのロック領域を分断しない。
        let after = if source.locked {
            self.tabs
                .iter()
                .rposition(|tab| tab.locked && tab.group == group)
                .unwrap_or(self.active)
        } else {
            self.active
        };
        (after + 1, group)
    }

    pub(super) fn unit_range(&self, unit: TabUnit) -> Option<std::ops::Range<usize>> {
        let member = |t: &Tab| match unit {
            TabUnit::Single(id) => t.id == id,
            TabUnit::Group(id) => t.group == Some(id),
        };
        let first = self.tabs.iter().position(member)?;
        let last = self.tabs.iter().rposition(member)?;
        self.tabs[first..=last]
            .iter()
            .all(member)
            .then_some(first..last + 1)
    }

    pub(super) fn group_boundary(&self, target: u64, after: bool) -> Option<usize> {
        let tab = self.tabs.iter().find(|t| t.id == target)?;
        let range = self.unit_range(tab.group.map_or(TabUnit::Single(target), TabUnit::Group))?;
        Some(if after { range.end } else { range.start })
    }

    /// 同じグループは最初のメンバーの位置にまとめる。グループ内のロック済みタブは先頭へ。
    pub(super) fn normalize_tabs(&mut self) {
        let active = self.tabs[self.active].id;
        let mut first = HashMap::new();
        let mut ranks = HashMap::new();
        for (i, t) in self.tabs.iter().enumerate() {
            let rank = match t.group {
                Some(group) => *first.entry(group).or_insert(i + 1),
                None if t.locked => 0,
                None => i + 1,
            };
            ranks.insert(t.id, rank);
        }
        self.tabs.sort_by_key(|t| (ranks[&t.id], !t.locked));
        self.active = self
            .tabs
            .iter()
            .position(|t| t.id == active)
            .unwrap_or_default();
    }

    pub fn group_visible(&self, id: u64) -> bool {
        self.tabs.iter().any(|t| t.group == Some(id))
    }

    pub(super) fn assign(&mut self, index: usize, group: Option<u64>) {
        if let Some(id) = group {
            let Some(g) = self.groups.get_mut(&id) else {
                return;
            };
            g.expanded = true;
        }
        let old = self.tabs[index].group;
        if group == old {
            return;
        }
        let destination = self.tabs.iter().rposition(|t| t.group == group.or(old));
        self.tabs[index].group = group;
        if let Some(to) = destination {
            self.move_tab(index, if index > to { to + 1 } else { to });
        }
        self.normalize_tabs();
        self.prune_groups();
    }

    pub(crate) fn prune_groups(&mut self) {
        // 閉じたタブの復元に必要なグループだけは、最後のメンバーを閉じても一時的に残す。
        let closed = self.closed.borrow();
        self.groups.retain(|&id, _| {
            self.tabs.iter().any(|t| t.group == Some(id))
                || closed
                    .recent
                    .iter()
                    .any(|t| t.right == self.right_pane && t.group == Some(id))
                || closed
                    .ready
                    .as_ref()
                    .is_some_and(|t| t.right == self.right_pane && t.tab.group == Some(id))
        });
    }

    pub(super) fn group_action(&mut self, action: GroupAction, ctx: &Workers) {
        use GroupAction::*;
        match action {
            Create(tab, group) => {
                let Some(index) = self.tabs.iter().position(|t| t.id == tab) else {
                    return;
                };
                let id = (1..)
                    .find(|id| !self.groups.contains_key(id))
                    .unwrap_or_default();
                self.groups.insert(id, group);
                self.assign(index, Some(id));
            }
            Change(id, group) => {
                if let Some(existing) = self.groups.get_mut(&id) {
                    *existing = group;
                }
            }
            Toggle(id) => {
                if let Some(group) = self.groups.get_mut(&id) {
                    group.expanded = !group.expanded;
                }
            }
            Edit(id) => {
                self.cancel_edit();
                if let Some(group) = self.groups.get(&id) {
                    self.group_editor = Some(view::groups::Editor::edit(id, group.clone()));
                }
            }
            Ungroup(id) => {
                for t in &mut self.tabs {
                    if t.group == Some(id) {
                        t.group = None;
                    }
                }
                {
                    let mut closed = self.closed.borrow_mut();
                    // 左右で同じグループ番号が使われていても、反対側の履歴は変更しない。
                    for t in &mut closed.recent {
                        if t.right == self.right_pane && t.group == Some(id) {
                            t.group = None;
                        }
                    }
                    if let Some(ready) = &mut closed.ready
                        && ready.right == self.right_pane
                        && ready.tab.group == Some(id)
                    {
                        ready.tab.group = None;
                    }
                }
                self.groups.remove(&id);
                self.normalize_tabs();
            }
            OtherPane(id) => {
                if self.group_visible(id) {
                    self.pane_action = Some(PaneAction::Move(TabUnit::Group(id)));
                }
            }
            Place(id, target, after) => {
                let (Some(range), Some(dest)) = (
                    self.unit_range(TabUnit::Group(id)),
                    self.group_boundary(target, after),
                ) else {
                    return;
                };
                // 挿入先のグループを分断しない。タブの一覧はその場で回転し、選択はIDで追跡する。
                let active = self.tabs[self.active].id;
                if dest < range.start {
                    self.tabs[dest..range.end].rotate_right(range.len());
                } else if dest > range.end {
                    self.tabs[range.start..dest].rotate_left(range.len());
                }
                self.active = self
                    .tabs
                    .iter()
                    .position(|t| t.id == active)
                    .unwrap_or_default();
                self.normalize_tabs();
            }
            AddTab(id) => {
                if self.group_visible(id) {
                    self.update(Message::AddTab, ctx);
                    self.assign(self.active, Some(id));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context_menu::TabCommand;

    #[test]
    fn plus_uses_selected_group_and_lock_boundary_except_at_end_of_vertical_tabs() {
        let workers = Workers::new(egui::Context::default());
        for (vertical, after_selected) in
            [(false, false), (false, true), (true, true), (true, false)]
        {
            for group in [None, Some(1)] {
                for expanded in [false, true] {
                    for (source, locks) in [(0, 2), (1, 2), (0, 0), (1, 0), (2, 2), (3, 0)] {
                        let mut app = Explorer::create(None);
                        app.vertical = vertical;
                        app.preferences.after_selected = after_selected;
                        app.groups.insert(
                            1,
                            Group {
                                expanded,
                                ..Default::default()
                            },
                        );
                        app.tabs = (0..4)
                            .map(|id| {
                                let mut tab = Tab::new(id);
                                tab.history.visit(PathBuf::new());
                                tab.group = group;
                                tab.locked = id < locks;
                                tab
                            })
                            .collect();
                        app.next_tab = 4;
                        app.active = source;
                        app.update(Message::AddTab, &workers);
                        let after = !vertical || after_selected;
                        let index = if after {
                            (source + 1).max(locks as usize)
                        } else {
                            4
                        };
                        assert_eq!(app.active, index);
                        let added = &app.tabs[index];
                        assert_eq!(added.id, 4);
                        assert!(!added.locked);
                        assert_eq!(added.group, if after { group } else { None });
                        assert_eq!(
                            app.groups[&1].expanded,
                            expanded || (after && group.is_some())
                        );
                        let old: Vec<_> = app
                            .tabs
                            .iter()
                            .filter(|t| t.id != 4)
                            .map(|t| t.id)
                            .collect();
                        assert_eq!(old, [0, 1, 2, 3]);
                    }
                }
            }
        }
    }

    #[test]
    fn plus_uses_pending_location_and_only_the_source_groups_locks() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        for id in [1, 2] {
            app.groups.insert(
                id,
                Group {
                    expanded: false,
                    ..Default::default()
                },
            );
        }
        app.tabs = (0..6)
            .map(|id| {
                let mut tab = Tab::new(id);
                tab.group = Some(1 + id / 3);
                tab.locked = id % 3 != 2;
                tab.history.visit(PathBuf::new());
                tab
            })
            .collect();
        app.next_tab = 6;
        app.tabs[0].pending_path = Some("tag:読み込み中".into());
        app.update(Message::AddTab, &workers);
        assert_eq!(app.active, 2);
        assert_eq!(app.tabs[2].group, Some(1));
        assert_eq!(
            app.tabs[2].history.location(),
            Some(Path::new("tag:読み込み中"))
        );
        assert!(app.groups[&1].expanded && !app.groups[&2].expanded);
        assert!(app.tabs[0].locked && app.tabs[1].locked && !app.tabs[2].locked);
        app.vertical = true;
        app.preferences.after_selected = false;
        app.tab_command(4, TabCommand::Duplicate, &workers);
        assert_eq!(app.active, 6);
        assert_eq!(app.tabs[6].group, Some(2));
        assert!(app.groups[&2].expanded && !app.tabs[6].locked);
        app.update(Message::OpenInTab(PathBuf::new()), &workers);
        assert_eq!(app.active, app.tabs.len() - 1);
        assert_eq!(app.tabs[app.active].group, None);
    }

    #[test]
    fn cycling_skips_closed_groups_and_closing_last_member_prefers_its_neighbor() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        for _ in 0..3 {
            app.update(Message::AddTab, &workers);
        }
        app.groups.insert(
            7,
            Group {
                expanded: false,
                ..Default::default()
            },
        );
        app.tabs[1].group = Some(7);
        app.tabs[2].group = Some(7);
        app.switch(0);
        app.update(Message::Keyboard(Key::NextTab), &workers);
        assert_eq!(app.active, 3);
        app.update(Message::Keyboard(Key::PreviousTab), &workers);
        assert_eq!(app.active, 0);
        assert!(!app.groups[&7].expanded);
        app.switch(2);
        app.remove_tab(2);
        assert_eq!(app.current().group, Some(7));
        assert_eq!(app.active, 1);
        app.remove_tab(0);
        assert_eq!(app.active, 0);
    }

    #[test]
    fn groups_keep_selection_and_locks_when_moving_closing_and_restoring() {
        let context = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        for _ in 0..3 {
            app.update(Message::AddTab, &context);
        }
        app.group_action(GroupAction::Create(0, Group::default()), &context);
        app.assign(2, Some(1));
        assert_eq!(
            app.tabs.iter().map(|t| t.id).collect::<Vec<_>>(),
            [0, 2, 1, 3]
        );
        app.tab_command(1, TabCommand::ToggleLock, &context);
        assert_eq!(app.tabs[0].id, 2);
        assert_eq!(app.current().id, 3);
        app.group_action(GroupAction::Toggle(1), &context);
        assert!(!app.groups[&1].expanded);
        app.update(Message::Switch(Some(1)), &context);
        assert!(app.groups[&1].expanded);
        app.update(Message::CloseTab(0), &context);
        app.update(Message::CloseTab(2), &context);
        assert!(app.group_visible(1));
        assert!(app.tabs[0].locked);
        assert_eq!(app.tabs[0].id, 2);
        app.update(Message::Keyboard(Key::ReopenTab), &context);
        assert_eq!(app.current().group, Some(1));
        assert!(!app.current().locked);
        assert_eq!(app.tabs[0].id, 2);
        assert!(app.tabs[0].locked);
        app.group_action(GroupAction::Ungroup(1), &context);
        assert!(app.groups.is_empty());
        assert!(app.tabs.iter().all(|t| t.group.is_none()));
    }
}
