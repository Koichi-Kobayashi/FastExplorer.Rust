//! 絞り込み前後で同じ entries を参照する間だけ、表示され続ける行を引き継ぐ。
use super::*;

pub struct Restored {
    previous: RowState,
    next: RowState,
    position: Option<usize>,
}

impl Restored {
    pub(super) fn prepare(
        tab: &Tab,
    ) -> impl FnOnce(&ListOrder, &[Entry], &Task) -> Option<Self> + use<> {
        let previous = RowState {
            selection: tab.selection.clone(),
            cursor: tab.cursor,
            anchor: tab.anchor,
        };
        let visible = tab.order.visible.clone();
        move |order, entries, task| {
            let count = previous.selection.count(visible.len());
            if count == 0 && previous.cursor.is_none() && previous.anchor.is_none() {
                return None;
            }
            // Ctrl+A は旧一覧の範囲だけを指す。解除時に増えた行をコピー・削除対象に含めない。
            let mut old_all = Vec::new();
            if previous.selection.all {
                old_all.resize(entries.len(), false);
                for &i in visible.iter() {
                    if task.is_cancelled() {
                        return None;
                    }
                    old_all[i] = true;
                }
            }
            let mut next = RowState::default();
            let mut first = None;
            let mut position = None;
            let mut selected = if count > order.visible.len() / 2 {
                Selection {
                    all: true,
                    totals: order.totals,
                    ..Default::default()
                }
            } else {
                Selection::default()
            };
            for (pos, &i) in order.visible.iter().enumerate() {
                if task.is_cancelled() {
                    return None;
                }
                let keep =
                    previous.selection.contains(i) && (!previous.selection.all || old_all[i]);
                if keep != selected.all {
                    selected.toggle(i, &entries[i]);
                }
                if keep {
                    first.get_or_insert((pos, i));
                }
                if previous.cursor == Some(i) {
                    next.cursor = Some(i);
                    position = Some(pos);
                }
                if previous.anchor == Some(i) {
                    next.anchor = Some(i);
                }
            }
            if next.cursor.is_none()
                && let Some((pos, i)) = first
            {
                next.cursor = Some(i);
                position = Some(pos);
            }
            next.anchor = next.anchor.or(next.cursor);
            next.selection = Arc::new(selected);
            Some(Self {
                previous,
                next,
                position,
            })
        }
    }
}

impl Tab {
    pub(super) fn apply_order(&mut self, order: &Arc<ListOrder>, rows: Option<&Restored>) {
        let offset = self.offset;
        // 処理中に Esc や別の選択操作が入った場合は、古い選択を復活させない。
        let rows = rows.filter(|r| {
            !self.select_first
                && Arc::ptr_eq(&self.selection, &r.previous.selection)
                && self.cursor == r.previous.cursor
                && self.anchor == r.previous.anchor
        });
        self.set_order(order);
        if let Some(rows) = rows {
            self.selection = rows.next.selection.clone();
            self.cursor = rows.next.cursor;
            self.anchor = rows.next.anchor;
            if rows.position.is_some() {
                self.offset = offset;
                self.reveal_position = rows.position;
            }
        }
    }
}
