//! タグ結果は別々の親にある同名ファイルを含む。F2 の行・選択・一覧を
//! 編集終了まで固定し、Enter では通常一覧と同じワーカーに絶対パスを渡す。
use super::*;
use crate::{
    app::{EditKind, RenameTarget, Selection},
    journal::rename::Hint,
};
use std::ffi::OsStr;

pub(in crate::app) struct Rename {
    ticket: Arc<()>,
    selection: Arc<Selection>,
    row: usize,
}

// 改名後はソート位置も行番号も変わり得る。別の親にある同名項目や
// 同じパスに置き直された別の実体へ選択を移さないよう、両方を照合する。
pub(super) struct Focus {
    path: Arc<Path>,
    source: TransferSource,
    selection: Arc<Selection>,
}

impl Results {
    fn selected_focus(&self) -> Option<Focus> {
        let item = self.items.as_ref()?.get(self.table.single_index()?)?;
        let Identity::Item(source) = item.identity.as_ref()? else {
            return None;
        };
        Some(Focus {
            path: item.path.clone(),
            source: source.clone(),
            selection: self.table.selection.clone(),
        })
    }

    pub(super) fn take_rename_focus(&mut self, table: &Tab) -> Option<Focus> {
        let mut focus = self.after_rename.take()?;
        // 設定スレッドの保存待ちに別の行をクリックしたら、最後の選択を優先する。
        if !Arc::ptr_eq(&focus.selection, &self.table.selection) {
            focus = self.selected_focus()?;
        }
        focus.selection = table.selection.clone();
        Some(focus)
    }

    pub(super) fn restore_rename_focus(&mut self) {
        let Some(focus) = self.after_rename.take() else {
            return;
        };
        if Arc::ptr_eq(&focus.selection, &self.table.selection)
            && let Some(rows) = &self.items
            && let Some((position, &row)) = self.table.order.visible.iter().enumerate().find(
                |&(_, &i)| {
                    rows[i].path == focus.path
                        && matches!(&rows[i].identity, Some(Identity::Item(source)) if source == &focus.source)
                },
            )
        {
            self.select(row);
            self.table.reveal_position = Some(position);
        }
    }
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
    pub(in crate::app) fn follow_tag_rename(&mut self, old: &Path, name: &OsStr) -> bool {
        if self.store.is_none() || self.active_tag_view().is_none() {
            return false;
        }
        let Some(view) = &mut self.tag_view else {
            return false;
        };
        view.after_rename = view.selected_focus().map(|mut focus| {
            if focus.path.as_ref() == old {
                focus.path = old.with_file_name(name).into();
            }
            focus
        });
        true
    }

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
