//! タグ結果は別々の親にある同名ファイルを含む。F2 の行・選択・一覧を
//! 編集終了まで固定し、Enter では通常一覧と同じワーカーに絶対パスを渡す。
use super::*;
use crate::{
    app::{EditKind, RenameTarget, Selection},
    journal::rename::Hint,
};

pub(in crate::app) struct Rename {
    ticket: Arc<()>,
    selection: Arc<Selection>,
    row: usize,
}

impl Rename {
    pub(super) fn current(&self, app: &Explorer) -> bool {
        app.active_tag_view().is_some_and(|view| {
            !view.loading()
                && view.matches_selection(&self.ticket, &self.selection)
                && view.table.single_index() == Some(self.row)
        })
    }

    pub(in crate::app) fn hint(&self, app: &Explorer, path: &Path) -> Option<Hint> {
        let (view, item, _) = app.tag_row(self.row)?;
        if !self.current(app) || item.path.as_ref() != path {
            return None;
        }
        let Identity::Item(source) = item.identity.as_ref()? else {
            return None;
        };
        Some(Hint::tagged(view.table.entries.get(self.row)?, source))
    }
}

impl Explorer {
    pub(super) fn start_tag_rename(&mut self, row: usize) {
        let Some(view) = self.tag_view.as_mut() else {
            return;
        };
        let Some(item) = view.items.as_ref().and_then(|items| items.get(row)) else {
            return;
        };
        let Some(name) = item.path.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        let target = Rename {
            ticket: view.ticket.clone(),
            selection: view.table.selection.clone(),
            row,
        };
        view.table.reveal_position = view.table.order.visible.iter().position(|&i| i == row);
        self.note.clear();
        let kind = EditKind::Rename(item.path.to_path_buf());
        let name = name.to_owned();
        self.begin_edit(kind, name);
        self.rename_hint = Some(RenameTarget::Tagged(target));
    }
}
