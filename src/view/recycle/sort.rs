//! ごみ箱の表示順。Shell から受け取った行自体や、操作に使う行番号は動かさない。
use fast_explorer::shell::recycle::Snapshot;
use std::{cmp::Ordering, ffi::OsStr, os::windows::ffi::OsStrExt};
use windows::{
    Win32::{Globalization::CompareStringOrdinal, UI::Shell::StrCmpLogicalW},
    core::PCWSTR,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Field {
    Name,
    Origin,
    Deleted,
    Size,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Sort {
    pub field: Field,
    pub descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        // recycle::list が返す順序。見出しを押すまでは追加のソートを省く。
        Self {
            field: Field::Deleted,
            descending: true,
        }
    }
}

impl Sort {
    pub fn clicked(self, field: Field) -> Self {
        Self {
            field,
            descending: self.field == field && !self.descending,
        }
    }

    fn compare(self, a: &Key, b: &Key) -> Ordering {
        let by_name = || {
            // Key::new で終端の 0 を一度だけ付け、通常の一覧と同じ自然順で比較する。
            unsafe { StrCmpLogicalW(PCWSTR(a.name.as_ptr()), PCWSTR(b.name.as_ptr())) }
                .cmp(&0)
                .then_with(|| a.name.cmp(&b.name))
        };
        let by_origin = || {
            // WPF の OriginalPath 比較は自然順ではなく OrdinalIgnoreCase。
            unsafe { CompareStringOrdinal(&a.origin, &b.origin, true) }
                .0
                .cmp(&2)
        };
        let result = match self.field {
            Field::Name => by_name().then_with(by_origin),
            Field::Origin => by_origin().then_with(by_name),
            Field::Deleted | Field::Size => {
                let primary = if self.field == Field::Deleted {
                    a.deleted.cmp(&b.deleted)
                } else {
                    a.size.cmp(&b.size)
                };
                primary.then_with(by_name).then_with(by_origin)
            }
        }
        .then_with(|| a.deleted.cmp(&b.deleted));
        if self.descending {
            result.reverse()
        } else {
            result
        }
    }
}

struct Key {
    name: Vec<u16>,
    origin: Vec<u16>,
    deleted: u64,
    size: u64,
}

impl Key {
    fn new(name: &OsStr, origin: &OsStr, deleted: u64, size: Option<u64>) -> Self {
        Self {
            name: name.encode_wide().chain([0]).collect(),
            origin: origin.encode_wide().collect(),
            deleted,
            size: size.unwrap_or_default(),
        }
    }
}

#[derive(Default)]
pub struct Order {
    pub(super) sort: Option<Sort>,
    rows: Vec<usize>,
    positions: Vec<usize>,
}

impl Order {
    pub(super) fn new(data: &Snapshot, sort: Option<Sort>) -> Self {
        let Some(sort) = sort else {
            return Self::default();
        };
        let keys: Vec<_> = data
            .rows
            .iter()
            .map(|row| Key::new(row.display_name(), &row.origin, row.deleted, row.size))
            .collect();
        Self::sorted(&keys, sort)
    }

    fn sorted(keys: &[Key], sort: Sort) -> Self {
        let mut rows: Vec<_> = (0..keys.len()).collect();
        rows.sort_unstable_by(|&a, &b| {
            // 同名・同じ削除日時でも必ず個別の行として扱い、完全同値なら列挙順を保つ。
            sort.compare(&keys[a], &keys[b]).then_with(|| a.cmp(&b))
        });
        let mut positions = vec![0; rows.len()];
        for (position, &row) in rows.iter().enumerate() {
            positions[row] = position;
        }
        Self {
            sort: Some(sort),
            rows,
            positions,
        }
    }

    pub(super) fn row(&self, position: usize) -> usize {
        self.sort.map_or(position, |_| self.rows[position])
    }

    pub(super) fn position(&self, row: usize) -> usize {
        self.sort.map_or(row, |_| self.positions[row])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::recycle::{Dialog, selected_rows};
    use std::sync::Arc;

    fn sample() -> [Key; 4] {
        [
            Key::new("資料10".as_ref(), r"C:\B".as_ref(), 80, Some(10)),
            Key::new("資料2".as_ref(), r"C:\D".as_ref(), 70, None),
            Key::new("資料2".as_ref(), r"C:\b".as_ref(), 60, Some(5)),
            Key::new("資料2".as_ref(), r"C:\b".as_ref(), 60, Some(5)),
        ]
    }

    #[test]
    fn sortable_headers_follow_the_displayed_fields_and_reverse_on_second_click() {
        let initial = Sort::default();
        assert!(initial.descending && initial.field == Field::Deleted);
        let rows = |sort| Order::sorted(&sample(), sort).rows;
        let name = initial.clicked(Field::Name);
        assert_eq!(rows(name), [2, 3, 1, 0]);
        assert_eq!(rows(name.clicked(Field::Name)), [0, 1, 2, 3]);
        assert_eq!(rows(name.clicked(Field::Origin)), [2, 3, 0, 1]);
        assert_eq!(rows(name.clicked(Field::Size)), [1, 2, 3, 0]);
        assert_eq!(rows(initial.clicked(Field::Deleted)), [2, 3, 1, 0]);
    }

    #[test]
    fn duplicate_names_keep_the_same_restore_and_delete_targets_across_sort_and_shift() {
        // 実際のごみ箱には触れず、表示情報が同じ行にも固有の識別子を割り当てる。
        let ids = [101, 102, 103, 104];
        let mut dialog = Dialog::default();
        dialog.select(0, false, false);
        dialog.select(3, true, false);
        let before = selected_rows(&ids, &dialog.selection);
        assert_eq!(before, [&101, &104]);

        let order = Arc::new(Order::sorted(
            &sample(),
            Sort::default().clicked(Field::Name),
        ));
        dialog.sorting = Some(Default::default());
        let token = dialog.request.clone();
        dialog.sorted(&Arc::new(()), Some(&order));
        assert!(dialog.pending() && dialog.order.sort.is_none());
        dialog.ask_permanent();
        assert!(!dialog.blocked());
        dialog.sorted(&token, Some(&order));
        assert_eq!(selected_rows(&ids, &dialog.selection), before);
        assert_eq!(dialog.anchor, Some(3));
        assert_eq!(dialog.order.position(dialog.reveal.unwrap()), 1);

        // 表示位置 1 から 3 への Shift 選択。位置 0 の同名行は巻き込まない。
        dialog.select(3, false, true);
        assert_eq!(selected_rows(&ids, &dialog.selection), [&101, &102, &104]);
        dialog.select(1, true, false);
        assert_eq!(selected_rows(&ids, &dialog.selection), [&101, &102]);
        dialog.select(0, false, false);
        assert_eq!(selected_rows(&ids, &dialog.selection), [&103]);
        dialog.ask_permanent();
        dialog.clear_selection();
        assert!(dialog.blocked());
        assert_eq!(selected_rows(&ids, &dialog.selection), [&103]);
    }
}
