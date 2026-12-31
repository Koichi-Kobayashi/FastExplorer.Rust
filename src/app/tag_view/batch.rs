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
            Self::Copy
                | Self::DragCopy
                | Self::Cut
                | Self::Paste
                | Self::Recycle
                | Self::Assign(..)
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

    pub(crate) fn unchanged(&self) -> bool {
        self.validate(&Task::default(), Action::Create)
    }

    pub(super) fn validate(&self, task: &Task, action: Action) -> bool {
        let mut parents = ParentCache::default();
        let mut count = 0;
        for i in self.indices() {
            let item = &self.rows[i];
            if task.is_cancelled()
                || item.identity.is_none()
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

    pub(in crate::app) fn capture_recycle(&self, task: &Task) -> Result<Arc<RecyclePlan>, String> {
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
