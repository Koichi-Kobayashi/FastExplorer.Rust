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
    Kind,
    Modified,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Sort {
    pub field: Field,
    pub descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        // WPF 版と同じく、初回は各グループで削除日時の新しい順。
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
        // 降順の反転はグループ内だけ。Explorer 順の切り替えは Order で扱う。
        if a.directory != b.directory {
            return b.directory.cmp(&a.directory);
        }
        let by_name = || {
            // Key::new で終端の 0 を一度だけ付け、通常の一覧と同じ自然順で比較する。
            unsafe { StrCmpLogicalW(PCWSTR(a.name.as_ptr()), PCWSTR(b.name.as_ptr())) }
                .cmp(&0)
                .then_with(|| a.name.cmp(&b.name))
        };
        let result = match self.field {
            Field::Name => Ordering::Equal,
            Field::Origin => ordinal(&a.path[..a.origin_len], &b.path[..b.origin_len]),
            Field::Deleted => a.deleted.cmp(&b.deleted),
            Field::Size => a.size.cmp(&b.size),
            Field::Kind => ordinal(&a.kind, &b.kind),
            Field::Modified => a.modified.cmp(&b.modified),
        }
        .then_with(by_name)
        .then_with(|| ordinal(&a.path, &b.path))
        .then_with(|| a.deleted.cmp(&b.deleted));
        if self.descending {
            result.reverse()
        } else {
            result
        }
    }
}

// WPF の OriginalPath・FullPath・Extension は OrdinalIgnoreCase で比較する。
fn ordinal(a: &[u16], b: &[u16]) -> Ordering {
    // フォルダーと拡張子のないファイルの種類は空。長さ 0 は API に渡さない。
    if a.is_empty() || b.is_empty() {
        return a.len().cmp(&b.len());
    }
    unsafe { CompareStringOrdinal(a, b, true) }.0.cmp(&2)
}

struct Key {
    name: Vec<u16>,
    path: Vec<u16>,
    origin_len: usize,
    deleted: u64,
    size: u64,
    kind: Box<[u16]>,
    modified: u64,
    directory: bool,
}

impl Key {
    fn new(name: &OsStr, origin: &OsStr, deleted: u64, size: Option<u64>, directory: bool) -> Self {
        let name: Vec<_> = name.encode_wide().chain([0]).collect();
        // 元の場所にはファイル名を含む場合もある。同名時の比較用にだけフルパスを作る。
        let mut path = Vec::with_capacity(origin.len() + name.len());
        path.extend(origin.encode_wide());
        let origin_len = path.len();
        let separator = |&unit: &u16| unit == u16::from(b'\\') || unit == u16::from(b'/');
        let leaf = path.rsplit(separator).next().unwrap_or_default();
        let file = &name[..name.len() - 1];
        if leaf.is_empty() || !ordinal(leaf, file).is_eq() {
            if !leaf.is_empty() {
                path.push(u16::from(b'\\'));
            }
            path.extend_from_slice(file);
        }
        Self {
            name,
            path,
            origin_len,
            deleted,
            size: size.unwrap_or_default(),
            kind: Box::default(),
            modified: deleted,
            directory,
        }
    }

    fn with_details(mut self, kind: &OsStr, modified: Option<u64>) -> Self {
        if !kind.is_empty() {
            self.kind = kind.encode_wide().collect();
        }
        // 更新日時を取得できない項目は表示に合わせて削除日時で比較する。
        self.modified = modified.unwrap_or(self.deleted);
        self
    }
}

#[derive(Default)]
pub struct Order {
    pub(super) sort: Option<Sort>,
    rows: Vec<usize>,
    positions: Vec<usize>,
    folders: usize,
}

impl Order {
    pub(super) fn new(data: &Snapshot, sort: Option<Sort>) -> Self {
        let sort = sort.unwrap_or_default();
        let keys: Vec<_> = data
            .rows
            .iter()
            .map(|row| {
                // 初回の削除日時順など、種類列で比較しないときは拡張子を変換しない。
                let kind = if sort.field == Field::Kind {
                    row.kind()
                } else {
                    OsStr::new("")
                };
                Key::new(
                    row.display_name(),
                    &row.origin,
                    row.deleted,
                    row.size,
                    row.directory,
                )
                .with_details(kind, row.modified)
            })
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
            folders: rows.partition_point(|&i| keys[i].directory),
            rows,
            positions,
        }
    }

    // Explorer 順の降順だけファイルを先に表示する。境界をずらすだけで
    // 設定変更中に再列挙や再ソートを行わず、選択中の識別子を維持できる。
    fn files_first(&self, explorer_order: bool) -> bool {
        explorer_order
            && self.folders > 0
            && self.folders < self.rows.len()
            && self.sort.is_some_and(|sort| sort.descending)
    }

    pub(super) fn row(&self, position: usize, explorer_order: bool) -> usize {
        if self.files_first(explorer_order) {
            self.rows[(position + self.folders) % self.rows.len()]
        } else {
            self.sort.map_or(position, |_| self.rows[position])
        }
    }

    pub(super) fn position(&self, row: usize, explorer_order: bool) -> usize {
        if self.files_first(explorer_order) {
            (self.positions[row] + self.rows.len() - self.folders) % self.rows.len()
        } else {
            self.sort.map_or(row, |_| self.positions[row])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::recycle::{Dialog, selected_rows};
    use std::sync::Arc;

    fn sample() -> [Key; 4] {
        [
            Key::new("資料10".as_ref(), r"C:\B".as_ref(), 80, Some(10), false),
            Key::new("資料2".as_ref(), r"C:\D".as_ref(), 70, None, false),
            Key::new("資料2".as_ref(), r"C:\b".as_ref(), 60, Some(5), false),
            Key::new("資料2".as_ref(), r"C:\b".as_ref(), 60, Some(5), false),
        ]
    }

    fn mixed() -> [Key; 5] {
        [
            Key::new("資料10".as_ref(), r"C:\B".as_ref(), 80, Some(10), false),
            Key::new("資料10.old".as_ref(), r"C:\B".as_ref(), 80, Some(10), true),
            Key::new("資料2".as_ref(), r"C:\A".as_ref(), 60, None, false),
            Key::new("資料2".as_ref(), r"C:\A".as_ref(), 60, None, true),
            Key::new("資料2".as_ref(), r"C:\A".as_ref(), 60, None, true),
        ]
    }

    #[test]
    fn folder_priority_and_stable_duplicates_follow_both_modes_for_every_column() {
        let keys = mixed();
        let visible = |order: &Order, explorer| {
            (0..keys.len())
                .map(|position| {
                    let row = order.row(position, explorer);
                    assert_eq!(order.position(row, explorer), position);
                    row
                })
                .collect::<Vec<_>>()
        };
        let default = Order::sorted(&keys, Sort::default());
        assert_eq!(visible(&default, false), [1, 3, 4, 0, 2]);
        assert_eq!(visible(&default, true), [0, 2, 1, 3, 4]);
        for field in [
            Field::Name,
            Field::Origin,
            Field::Deleted,
            Field::Size,
            Field::Kind,
            Field::Modified,
        ] {
            let ascending = Sort {
                field,
                descending: false,
            };
            let order = Order::sorted(&keys, ascending);
            assert_eq!(visible(&order, false), [3, 4, 1, 2, 0]);
            assert_eq!(visible(&order, true), [3, 4, 1, 2, 0]);
            let order = Order::sorted(&keys, ascending.clicked(field));
            assert_eq!(visible(&order, false), [1, 3, 4, 0, 2]);
            assert_eq!(visible(&order, true), [0, 2, 1, 3, 4]);
        }
    }

    #[test]
    fn kind_ignores_case_and_modified_falls_back_to_deleted_in_both_directions() {
        let file = |name: &str, kind: &str, deleted, modified| {
            Key::new(name.as_ref(), r"C:\資料".as_ref(), deleted, None, false)
                .with_details(kind.as_ref(), modified)
        };
        let keys = [
            file("資料10.TXT", ".TXT", 20, Some(10)),
            file("資料2.txt", ".txt", 30, None),
            file("拡張子なし", "", 90, Some(20)),
            file("資料.zip", ".zip", 50, Some(40)),
        ];
        // .TXT と .txt は同じ種類なので、名前の自然順で「2」が「10」より先になる。
        let kind = Sort::default().clicked(Field::Kind);
        assert_eq!(Order::sorted(&keys, kind).rows, [2, 1, 0, 3]);
        assert_eq!(
            Order::sorted(&keys, kind.clicked(Field::Kind)).rows,
            [3, 0, 1, 2]
        );
        let modified = kind.clicked(Field::Modified);
        assert_eq!(Order::sorted(&keys, modified).rows, [0, 2, 1, 3]);
        assert_eq!(
            Order::sorted(&keys, modified.clicked(Field::Modified)).rows,
            [3, 1, 2, 0]
        );
    }

    #[test]
    fn changing_folder_priority_preserves_targets_and_shift_uses_the_visible_order() {
        let ids = [101, 102, 103, 104, 105];
        let mut dialog = Dialog::default();
        dialog.order = Arc::new(Order::sorted(&mixed(), Sort::default()));
        dialog.select(1, false, false);
        dialog.set_explorer_order(true);
        assert_eq!(selected_rows(&ids, &dialog.selection), [&104]);
        assert_eq!(dialog.order.position(dialog.reveal.unwrap(), true), 3);
        // 表示順は [101, 103, 102, 104, 105]。同名の 105 は選択に含めない。
        dialog.select(1, false, true);
        dialog.set_explorer_order(false);
        assert_eq!(selected_rows(&ids, &dialog.selection), [&102, &103, &104]);
        assert_eq!(dialog.order.position(dialog.reveal.unwrap(), false), 1);
    }

    #[test]
    fn equal_display_names_compare_full_paths_before_deletion_times() {
        let keys = [
            Key::new("同名".as_ref(), r"C:\a".as_ref(), 90, None, true),
            Key::new("同名".as_ref(), r"C:\a\同名".as_ref(), 80, None, true),
            Key::new("同名".as_ref(), r"C:\a2".as_ref(), 100, None, true),
        ];
        let sort = Sort::default().clicked(Field::Name);
        // 元の場所には名前を含む場合もある。a2 は a\同名 より辞書順で先。
        assert_eq!(Order::sorted(&keys, sort).rows, [2, 1, 0]);
        assert_eq!(
            Order::sorted(&keys, sort.clicked(Field::Origin)).rows,
            [0, 2, 1]
        );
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
        assert_eq!(dialog.order.position(dialog.reveal.unwrap(), false), 1);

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
