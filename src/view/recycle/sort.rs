//! 表示順は両 UI で共有する。ここでは egui の選択・確認との連携を検証する。
pub use crate::recycle_order::{Field, Order};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        recycle_order::Sort,
        view::recycle::{Dialog, selected_rows},
    };
    use fast_explorer::shell::recycle::{Row, Snapshot};
    use std::sync::Arc;

    fn order(data: Vec<Row>, sort: Sort) -> Arc<Order> {
        Arc::new(Order::new(
            &Snapshot {
                rows: data,
                skipped: 0,
            },
            Some(sort),
        ))
    }

    fn item(name: &str, origin: &str, deleted: u64, size: Option<u64>, directory: bool) -> Row {
        let mut row = Row::default();
        row.name = name.into();
        row.origin = origin.into();
        row.deleted = deleted;
        row.size = size;
        row.directory = directory;
        row
    }

    fn sample() -> Vec<Row> {
        vec![
            item("資料10", r"C:\B", 80, Some(10), false),
            item("資料2", r"C:\D", 70, None, false),
            item("資料2", r"C:\b", 60, Some(5), false),
            item("資料2", r"C:\b", 60, Some(5), false),
        ]
    }

    fn mixed() -> Vec<Row> {
        vec![
            item("資料10", r"C:\B", 80, Some(10), false),
            item("資料10.old", r"C:\B", 80, Some(10), true),
            item("資料2", r"C:\A", 60, None, false),
            item("資料2", r"C:\A", 60, None, true),
            item("資料2", r"C:\A", 60, None, true),
        ]
    }

    #[test]
    fn changing_folder_priority_preserves_targets_and_shift_uses_the_visible_order() {
        let ids = [101, 102, 103, 104, 105];
        let mut dialog = Dialog::default();
        dialog.order = order(mixed(), Sort::default());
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
    fn duplicate_names_keep_the_same_restore_and_delete_targets_across_sort_and_shift() {
        // 実際のごみ箱には触れず、表示情報が同じ行にも固有の識別子を割り当てる。
        let ids = [101, 102, 103, 104];
        let mut dialog = Dialog::default();
        dialog.select(0, false, false);
        dialog.select(3, true, false);
        let before = selected_rows(&ids, &dialog.selection);
        assert_eq!(before, [&101, &104]);

        let order = order(sample(), Sort::default().clicked(Field::Name));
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
