//! 離れたフォルダーをまたぐため、タグの行を単一の親＋名前へ変換しない。
//! 対象を選んだ時の不変な一覧と選択を共有し、ワーカーで絶対パスを取り出す。
use super::*;
use crate::{
    app::Selection,
    file_drop::{Effect, Items, TabProbe, Transfer},
    journal::RecyclePlan,
};

#[derive(Clone)]
pub struct TaggedSelection {
    pub(super) rows: Arc<Rows>,
    pub(in crate::app) selection: Arc<Selection>,
}

impl Action {
    pub(super) fn batch(self) -> bool {
        matches!(
            self,
            Self::Menu(..)
                | Self::Copy
                | Self::CopyPath
                | Self::GroupProperties
                | Self::OpenWith
                | Self::DragCopy
                | Self::Cut
                | Self::Paste
                | Self::Rename
                | Self::Recycle
                | Self::Permanent
                | Self::Assign(..)
                | Self::Toggle(_)
                | Self::Edit
                | Self::Create
                | Self::Unassign
        )
    }
}

impl Item {
    pub(super) fn paste(&self, sequence: u32) -> Option<Transfer> {
        let Identity::Item(source) = self.identity.as_ref()? else {
            return None;
        };
        let destination = self.path.to_path_buf();
        (self.directory && sequence != 0).then(|| Transfer {
            tab_probe: Some(TabProbe::tagged(
                destination.clone(),
                source.clone(),
                sequence,
            )),
            items: Items::Clipboard(Some(sequence)),
            destination,
            effect: Effect::Copy,
        })
    }
}

impl Results {
    pub fn context_select(&mut self, row: usize) {
        if self.table.selection.contains(row) {
            // 選択済みの行なら右クリックしても一括選択を崩さない。
            self.pending = None;
            self.table.cursor = Some(row);
        } else {
            self.select(row);
        }
    }

    pub(in crate::app) fn matches_selection(
        &self,
        ticket: &Arc<()>,
        selected: &Arc<Selection>,
    ) -> bool {
        Arc::ptr_eq(&self.ticket, ticket) && Arc::ptr_eq(&self.table.selection, selected)
    }
}

impl TaggedSelection {
    pub(crate) fn tag_counts(
        &self,
        tags: &crate::tags::Tags,
    ) -> (usize, std::collections::BTreeMap<u64, usize>) {
        let paths = self.indices().map(|i| self.rows[i].path.as_ref());
        (
            self.selection.count(self.rows.len()),
            tags.tagged_menu_counts(paths),
        )
    }

    pub(super) fn matches(&self, view: &Results) -> bool {
        Arc::ptr_eq(&self.selection, &view.table.selection)
            && view
                .items
                .as_ref()
                .is_some_and(|rows| Arc::ptr_eq(rows, &self.rows))
    }

    fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows
            .order
            .visible
            .iter()
            .copied()
            .filter(|&i| self.selection.contains(i))
    }

    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.indices()
            .map(|i| self.rows[i].path.to_path_buf())
            .collect()
    }

    // Shell の項目メニューは同じ親の選択を要求する。絶対 PIDL の配列を
    // 作れた場合でも、別々の親では BHID_SFUIObject を取得できない。
    // 表示済みのパスだけで判定し、メニューのための追加のファイル照会は行わない。
    pub(super) fn shared_menu_parent(&self) -> bool {
        let mut parents = self.indices().map(|i| self.rows[i].path.parent());
        let Some(Some(first)) = parents.next() else {
            return false;
        };
        parents.all(|p| p.is_some_and(|folder| crate::file_drop::same_folder(folder, first)))
    }

    pub(crate) fn unchanged(&self) -> bool {
        self.validate(&Task::default(), Action::Create)
    }

    // 表示順の絶対パスを使う。Shell へ渡す直前にも全項目の親と実体を照合し、
    // 1件でも差し替わっていればクリップボードや外部アプリには何も渡さない。
    pub(super) fn run_shell(&self, action: Action) -> Result<(), String> {
        use fast_explorer::shell::{Operation, menu::Command};
        let invalid = "選択内容を確認してください";
        if !self.validate(&Task::default(), action) {
            return Err(invalid.into());
        }
        let command = match action {
            Action::Copy | Action::Cut => {
                return Operation::Clipboard(self.paths(), action == Action::Cut).run();
            }
            Action::CopyPath => Command::CopyPaths,
            Action::GroupProperties if self.selection.count(self.rows.len()) > 1 => {
                Command::Properties
            }
            Action::OpenWith if self.selection.count(self.rows.len()) == 1 => Command::OpenWith,
            _ => return Err(invalid.into()),
        };
        command.run(&self.paths()).map_err(|e| e.to_string())
    }

    pub(super) fn validate(&self, task: &Task, action: Action) -> bool {
        self.validate_until(action, || task.is_cancelled())
    }

    pub(super) fn validate_until(&self, action: Action, cancelled: impl Fn() -> bool) -> bool {
        let mut parents = ParentCache::default();
        let mut count = 0;
        for i in self.indices() {
            let item = &self.rows[i];
            if cancelled()
                || item.identity.is_none()
                // リンク自体の ID が変わらなくても、参照先が消えたり種別が変わる場合がある。
                || (matches!(action, Action::Menu(..) | Action::OpenWith | Action::CopyPath | Action::GroupProperties)
                    && !item.path.metadata().is_ok_and(|m| m.is_dir() == item.directory))
                || (matches!(
                    action,
                    Action::Cut | Action::Copy | Action::Paste | Action::DragCopy
                ) && item.path.parent().is_none())
                || Identity::capture(&item.path, &mut parents) != item.identity
            {
                return false;
            }
            count += 1;
        }
        count != 0 && count == self.selection.count(self.rows.len())
    }

    // ごみ箱への移動と完全削除で共用する、実行を伴わない対象確認。
    pub(in crate::app) fn capture_delete(&self, task: &Task) -> Result<Arc<RecyclePlan>, String> {
        let error = "削除対象を確認できないか、項目が変更されました";
        let mut paths = Vec::new();
        let mut folders = std::collections::HashSet::new();
        for i in self.indices() {
            let item = &self.rows[i];
            if task.is_cancelled() || !matches!(item.identity, Some(Identity::Item(_))) {
                return Err(error.into());
            }
            if item.directory {
                folders.insert(crate::tags::key(&item.path));
            }
            paths.push(item.path.to_path_buf());
        }
        // 親子を同時に処理すると、親を移した後で子を別の実体と誤認する恐れがある。
        if paths.len() != self.selection.count(self.rows.len())
            || (!folders.is_empty()
                && paths.iter().any(|p| {
                    p.ancestors()
                        .skip(1)
                        .any(|a| folders.contains(&crate::tags::key(a)))
                }))
        {
            return Err(error.into());
        }
        let plan = crate::journal::prepare_recycle(paths, || task.is_cancelled())?;
        if !plan.matches_rows(self.indices().map(|i| &self.rows.entries[i]))
            || !self.indices().all(|i| {
                let item = &self.rows[i];
                matches!(&item.identity, Some(Identity::Item(source)) if plan.matches_source(&item.path, source))
            })
        {
            return Err(error.into());
        }
        Ok(Arc::new(plan))
    }
}
