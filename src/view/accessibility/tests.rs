use super::*;
use crate::worker::Workers;
use accesskit::{ActionRequest, Node, NodeId, TreeId, TreeUpdate};
use std::sync::Arc;

mod controls;

struct List {
    width: f32,
    ctx: egui::Context,
    app: Explorer,
    screen: Screen,
    workers: Workers,
}

impl List {
    fn new(count: usize) -> Self {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.enable_accesskit();
        let mut app = Explorer::create(None);
        let tab = &mut app.tabs[0];
        tab.history.visit(r"C:\資料 A".into());
        tab.entries = Arc::new(
            (0..count)
                .map(|i| Entry::new(format!("A{i}.txt").into(), 0, 1025, 133_800_000_000_000_000))
                .collect(),
        );
        Arc::get_mut(&mut tab.order).unwrap().visible = Arc::new((0..count).collect());
        let workers = Workers::new(ctx.clone());
        Self {
            width: 1320.,
            ctx,
            app,
            screen: Screen::default(),
            workers,
        }
    }

    fn draw(&mut self, events: Vec<egui::Event>) -> TreeUpdate {
        let input = egui::RawInput {
            screen_rect: Some(rect(0., 0., self.width, 660.)),
            events,
            ..Default::default()
        };
        let mut messages = Vec::new();
        let mut output = self.ctx.run_ui(input, |ui| {
            messages = self.screen.draw(ui, &mut self.app);
        });
        output.textures_delta.clear();
        for message in messages {
            match &message {
                Message::Row(_, _, _, control, shift, click) => {
                    assert!(*control && !*shift && !click.name_cell);
                }
                Message::Pane(_)
                | Message::Columns(Change::TagPath(_))
                | Message::Columns(Change::BinMove(..))
                | Message::Switch(_)
                | Message::Group(_)
                | Message::EditText(_) => {}
                _ => continue,
            }
            self.app.update(message, &self.workers);
        }
        output.platform_output.accesskit_update.unwrap()
    }

    fn act(&mut self, node: NodeId, action: Action, data: Option<ActionData>) -> TreeUpdate {
        self.draw(vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: node,
            data,
        })]);
        self.draw(vec![])
    }

    fn drag_header(&mut self, y: f32, start: f32, end: f32) -> TreeUpdate {
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let start = egui::pos2(start, y);
        let end = egui::pos2(end, y);
        self.draw(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
        self.draw(vec![egui::Event::PointerMoved(end)]);
        self.draw(vec![pointer(end, false)]);
        self.draw(vec![])
    }
}

fn by_id<'a>(tree: &'a TreeUpdate, key: &str) -> &'a (NodeId, Node) {
    tree.nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .unwrap_or_else(|| panic!("見つからない AutomationId {key}"))
}

fn row(tree: &TreeUpdate, i: usize) -> &(NodeId, Node) {
    by_id(
        tree,
        &format!("row-key/C%3A%5C%E8%B3%87%E6%96%99%20A%5CA{i}.txt"),
    )
}

// accesskit_windows は位置を 1 始まりに直し、総数は accesskit_consumer の
// size_of_set_from_container で親からたどる。egui が生成した実際の親子関係を検査する。
fn position_and_total(tree: &TreeUpdate, (id, node): &(NodeId, Node)) -> (usize, usize) {
    let mut child = *id;
    while let Some((parent_id, parent)) = tree
        .nodes
        .iter()
        .find(|(_, parent)| parent.children().contains(&child))
    {
        if !matches!(parent.role(), Role::GenericContainer | Role::TextRun)
            && let Some(total) = parent.size_of_set()
        {
            return (node.position_in_set().unwrap() + 1, total);
        }
        child = *parent_id;
    }
    panic!("総数を持つ親がありません {:?}", node.author_id())
}

#[test]
fn details_exposes_stable_path_keys_headers_and_cell_values() {
    let mut list = List::new(3);
    let tree = list.draw(vec![]);
    let (_, grid) = by_id(&tree, "FastDataGridTrial");
    assert_eq!(grid.role(), Role::Grid);
    assert_eq!(grid.row_count(), Some(3));
    assert!(grid.is_multiselectable());
    let (_, headers) = by_id(&tree, "column-headers");
    let (size_id, header) = by_id(&tree, "column-key/size");
    assert!(headers.children().contains(size_id));
    assert_eq!(header.role(), Role::ColumnHeader);
    assert_eq!(header.label(), Some(columns::title(Column::Size)));
    let (_, item) = row(&tree, 1);
    assert_eq!(item.label(), Some("A1.txt"));
    assert_eq!(item.position_in_set(), Some(1));
    assert_eq!(item.children().len(), grid.column_count().unwrap());
    let key = item.author_id().unwrap();
    let (cell_id, cell) = by_id(&tree, &format!("{key}/column-key/size"));
    assert!(item.children().contains(cell_id));
    assert_eq!(cell.role(), Role::Cell);
    assert_eq!(cell.column_index(), header.column_index());
    assert_eq!(cell.row_index(), Some(1));
    assert_eq!(cell.value(), Some("2 KB"));
    assert_eq!(cell.label(), cell.value());
    let (_, tags) = by_id(&tree, &format!("{key}/column-key/tags"));
    assert_eq!(tags.value(), Some(""));
    assert_eq!(tags.placeholder(), Some(columns::title(Column::Tags)));
    let (_, modified) = by_id(&tree, &format!("{key}/column-key/modified"));
    assert!(!modified.value().unwrap().is_empty());
    Arc::get_mut(&mut list.app.tabs[0].order).unwrap().visible = Arc::new(vec![2, 1, 0]);
    let sorted = list.draw(vec![]);
    assert_eq!(row(&sorted, 0).1.row_index(), Some(2));
}

#[test]
fn accessible_indices_follow_sort_and_only_count_shown_columns() {
    let mut list = List::new(3);
    let before = list.draw(vec![]);
    let (_, old_size) = by_id(&before, "column-key/size");
    assert_eq!(old_size.column_index_text(), Some("2"));
    let count = by_id(&before, "FastDataGridTrial")
        .1
        .column_count()
        .unwrap();
    assert_eq!(
        position_and_total(&before, by_id(&before, "column-key/size")),
        (2, count)
    );
    let reorder = list
        .app
        .current_layout()
        .move_request(Column::Tags, Column::Size);
    list.app.columns.edit(reorder, None);
    list.app
        .columns
        .edit(Change::Show(Column::Size, false), None);
    Arc::get_mut(&mut list.app.tabs[0].order).unwrap().visible = Arc::new(vec![2, 1, 0]);
    let tree = &list.draw(vec![]);
    let (_, item) = row(tree, 0);
    assert_eq!(item.row_index(), Some(2));
    assert_eq!(item.row_index_text(), Some("3"));
    assert_eq!(position_and_total(tree, row(tree, 0)), (3, 3));
    for (column, position) in [("name", 1), ("tags", 2), ("type", 3)] {
        let key = format!("column-key/{column}");
        let cell_key = format!("{}/{key}", item.author_id().unwrap());
        let (_, header) = by_id(tree, &key);
        let (_, cell) = by_id(tree, &cell_key);
        for name in [&key, &cell_key] {
            assert_eq!(
                position_and_total(tree, by_id(tree, name)),
                (position, count - 1)
            );
        }
        assert_eq!(
            header.column_index_text(),
            Some(position.to_string().as_str())
        );
        assert_eq!(cell.column_index_text(), header.column_index_text());
        assert_eq!(cell.row_index_text(), item.row_index_text());
    }
}

#[test]
fn detail_columns_keep_wpf_widths_at_1024_and_scroll_to_the_last_cell_in_split_view() {
    for split in [false, true] {
        let mut list = List::new(100);
        // 幅1024、閉じたサイドバー52、均等分割の境界4。縦タブは Screen に描画させる。
        list.width = if split {
            (1024. - 52. - 4.) / 2.
        } else {
            1024.
        };
        list.app.pane = false;
        list.screen.split = split;
        list.app.vertical = split;
        list.draw(vec![]);
        let tree = list.draw(vec![]);
        let grid = bounds(list.screen.delete_focus.body.unwrap());
        let key = row(&tree, 0).1.author_id().unwrap();
        for (column, width) in [
            ("name", 350.),
            ("size", 100.),
            ("type", 90.),
            ("modified", 200.),
            ("tags", 150.),
        ] {
            let cell = by_id(&tree, &format!("{key}/column-key/{column}"))
                .1
                .bounds()
                .unwrap();
            // セル間の 8 DIP は列境界のドラッグ領域。
            assert_eq!(cell.x1 - cell.x0 + 8., width, "{column}");
        }
        let last = format!("{key}/column-key/tags");
        let (id, tags) = by_id(&tree, &last);
        assert_eq!(tags.bounds().unwrap().x1 > grid.x1, split);
        let right = list.act(*id, Action::ScrollIntoView, None);
        let visible = by_id(&right, &last).1.bounds().unwrap();
        assert!(visible.x0 >= grid.x0 && visible.x1 <= grid.x1);
        assert_eq!(list.app.tabs[0].horizontal_offset > 0., split);
    }
}

#[test]
fn cell_scroll_reveals_the_requested_column_without_moving_the_visible_row() {
    let mut list = List::new(10_000);
    list.app.tabs[0].folder_key = 42;
    list.app
        .columns
        .edit(Change::Width(42, Column::Name, 1800.0), None);
    list.app.tabs[0].offset = list.app.tabs[0].row_height() * 4.;
    list.draw(vec![]);
    let tree = list.draw(vec![]);
    let horizontal = &by_id(&tree, "horizontal-scroll").1;
    assert_eq!(horizontal.numeric_value_step(), Some(1.));
    let y = list.app.tabs[0].offset;
    assert!(y > 0.);
    let (_, item) = row(&tree, 8);
    let key = item.author_id().unwrap();
    let tags_id = format!("{key}/column-key/tags");
    let name_id = format!("{key}/column-key/name");
    let grid = bounds(list.screen.delete_focus.body.unwrap());
    let (target, tags) = by_id(&tree, &tags_id);
    assert!(tags.supports_action(Action::ScrollIntoView));
    assert!(tags.bounds().unwrap().x0 > grid.x1);
    let right = list.act(*target, Action::ScrollIntoView, None);
    assert!(right.nodes.len() < 1000);
    let x = list.app.tabs[0].horizontal_offset;
    assert!(x > 0.);
    assert_eq!(list.app.tabs[0].offset, y);
    assert!(by_id(&right, &tags_id).1.bounds().unwrap().x1 <= grid.x1);
    list.act(*target, Action::ScrollIntoView, None);
    assert_eq!(list.app.tabs[0].horizontal_offset, x);
    assert_eq!(list.app.tabs[0].offset, y);
    let left = list.act(by_id(&right, &name_id).0, Action::ScrollIntoView, None);
    assert!(by_id(&left, &name_id).1.bounds().unwrap().x0 >= grid.x0);
    assert!(list.app.tabs[0].horizontal_offset < x);
    assert_eq!(list.app.tabs[0].offset, y);
    assert_eq!(row(&left, 8).1.is_selected(), Some(false));
}

#[test]
fn selection_item_click_adds_and_removes_without_opening_or_renaming() {
    let mut list = List::new(3);
    let tree = list.draw(vec![]);
    let first = row(&tree, 0).0;
    let second = row(&tree, 1).0;
    assert_eq!(row(&tree, 0).1.is_selected(), Some(false));
    assert_eq!(row(&tree, 0).1.toggled(), None);
    list.act(first, Action::Click, None);
    let both = list.act(second, Action::Click, None);
    assert_eq!(row(&both, 0).1.is_selected(), Some(true));
    assert_eq!(row(&both, 1).1.is_selected(), Some(true));
    let one = list.act(second, Action::Click, None);
    assert_eq!(row(&one, 0).1.is_selected(), Some(true));
    assert_eq!(row(&one, 1).1.is_selected(), Some(false));
    assert!(list.app.edit.is_none() && !list.app.busy && !list.app.rename_delay.waiting());
}

#[test]
fn multiselect_outlines_only_the_cursor_name_even_with_full_row_selection() {
    let mut list = List::new(3);
    list.app.preferences.full_row = true;
    let tree = list.draw(vec![]);
    list.act(row(&tree, 0).0, Action::Click, None);
    let selected = list.act(row(&tree, 1).0, Action::Click, None);
    let first = row(&selected, 0).1.bounds().unwrap();
    let second = row(&selected, 1).1.bounds().unwrap();
    let mut frame = list.ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(rect(0., 0., 1320., 660.)),
            ..Default::default()
        },
        |ui| {
            list.screen.draw(ui, &mut list.app);
        },
    );
    frame.textures_delta.clear();
    let outline = |area: accesskit::Rect| {
        frame.shapes.iter().any(|shape| {
            matches!(&shape.shape,egui::Shape::Rect(r) if
            r.stroke.width==1. &&
            (r.rect.top()-area.y0 as f32).abs()<1. &&
            (r.rect.bottom()-area.y1 as f32).abs()<1. &&
            r.rect.width()>32. && r.rect.width()<(area.x1-area.x0) as f32 &&
            (r.rect.left()-area.x0 as f32).abs()<12.)
        })
    };
    assert!(!outline(first));
    assert!(outline(second));
}

#[test]
fn tagged_results_expose_distinct_paths_and_virtual_scroll() {
    let mut list = List::new(0);
    list.app.tabs[0].history.visit("tag:確認".into());
    list.app.sync_tag_view(&list.workers);
    let path = |i| std::path::PathBuf::from(format!(r"C:\資料{i:05}\同名.txt"));
    list.app
        .tag_view
        .as_mut()
        .unwrap()
        .populate_for_test((0..10_000).rev().map(path), &list.app.tags);
    list.draw(vec![]);
    let tree = list.draw(vec![]);
    let (_, grid) = by_id(&tree, "FastDataGridTrial");
    assert_eq!(grid.row_count(), Some(10_000));
    let count = grid.column_count().unwrap();
    let header = by_id(&tree, "column-key/path");
    let keys: Vec<_> = by_id(&tree, "column-headers")
        .1
        .children()
        .iter()
        .filter_map(|id| {
            tree.nodes
                .iter()
                .find(|(node_id, node)| node_id == id && node.role() == Role::ColumnHeader)?
                .1
                .author_id()
        })
        .collect();
    assert_eq!(keys.len(), count);
    assert_eq!(
        &keys[..3],
        &["column-key/name", "column-key/path", "column-key/size"]
    );
    assert_eq!(header.1.role(), Role::ColumnHeader);
    assert!(header.1.supports_action(Action::Click));
    assert_eq!(header.1.sort_direction(), Some(SortDirection::Ascending));
    assert_eq!(position_and_total(&tree, header), (2, count));
    assert_eq!(
        position_and_total(&tree, by_id(&tree, "column-key/size")),
        (3, count)
    );
    assert!(
        !tree
            .nodes
            .iter()
            .any(|(_, n)| n.author_id() == Some("column-key/CloudStatus"))
    );
    for i in [0, 1] {
        let key = row_key(&path(i));
        let item = by_id(&tree, &key);
        assert_eq!(item.1.role(), Role::ListItem);
        assert_eq!(position_and_total(&tree, item), (i + 1, 10_000));
        let cell = by_id(&tree, &format!("{key}/column-key/path"));
        assert_eq!(position_and_total(&tree, cell), (2, count));
        assert_eq!(cell.1.value(), path(i).to_str());
        assert_eq!(cell.1.placeholder(), Some(tr("フルパス")));
        assert!(cell.1.supports_action(Action::ScrollIntoView));
        assert_eq!(cell.1.bounds().unwrap().x0, header.1.bounds().unwrap().x0);
    }
    let second = row_key(&path(1));
    let selected = list.act(by_id(&tree, &second).0, Action::Click, None);
    assert_eq!(by_id(&selected, &second).1.is_selected(), Some(true));
    assert_eq!(
        by_id(&selected, &row_key(&path(0))).1.is_selected(),
        Some(false)
    );
    assert_eq!(
        list.app.active_tag_view().unwrap().table.single_index(),
        Some(9998)
    );
    assert!(list.app.tabs[0].single_index().is_none());

    let (bar, position) = by_id(&tree, "vertical-scroll");
    for (value, index) in [
        (position.numeric_value_step().unwrap() * 5000., 5000),
        (position.max_numeric_value().unwrap(), 9999),
        (0., 0),
    ] {
        let moved = list.act(
            *bar,
            Action::SetValue,
            Some(ActionData::NumericValue(value)),
        );
        assert!(moved.nodes.len() < 1000);
        let item = by_id(&moved, &row_key(&path(index)));
        assert_eq!(position_and_total(&moved, item), (index + 1, 10_000));
    }
}

#[test]
fn tag_path_reorder_resize_and_toggle_are_reflected_in_the_visible_grid() {
    use crate::columns::PathChange;
    let mut list = List::new(0);
    list.app.tabs[0].history.visit("tag:品質".into());
    list.app.sync_tag_view(&list.workers);
    list.app.tag_view.as_mut().unwrap().populate_for_test(
        [std::path::PathBuf::from(r"C:\資料\確認.txt")].into_iter(),
        &list.app.tags,
    );
    list.draw(vec![]);
    let tree = list.draw(vec![]);
    let column = |tree: &TreeUpdate, key: &str| by_id(tree, key).1.bounds().unwrap();
    let full = column(&tree, "column-key/path");
    let size = column(&tree, "column-key/size");
    let center = (full.y0 + full.y1) as f32 / 2.;
    let moved = list.drag_header(center, full.x0 as f32 + 42., size.x0 as f32 + 22.);
    let moved = column(&moved, "column-key/path");
    assert!(moved.x0 > full.x0);
    let edge = moved.x1 as f32 + 4.;
    let resized = list.drag_header(center, edge, edge - 50.);
    let narrower = column(&resized, "column-key/path");
    assert!((moved.x1 - narrower.x1 - 50.).abs() < 1.);
    for visible in [false, true] {
        list.app.update(
            Message::Columns(Change::TagPath(PathChange::Visible(visible))),
            &list.workers,
        );
        let tree = list.draw(vec![]);
        assert_eq!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.author_id() == Some("column-key/path")),
            visible
        );
    }
}

#[test]
fn recycle_grid_uses_shared_order_visibility_and_tab_local_resizes() {
    use crate::columns::BinField;
    let mut list = List::new(0);
    list.app
        .columns
        .apply_shared(&serde_json::json!({"DetailsColumns":[
            {"Id":"Name","DisplayIndex":0,"Width":160},
            {"Id":"OriginalPath","DisplayIndex":1,"Width":210},
            {"Id":"DeletedDate","DisplayIndex":2,"Width":140},
            {"Id":"Size","DisplayIndex":3},
            {"Id":"Extension","DisplayIndex":4,"IsVisible":false},
            {"Id":"LastModified","DisplayIndex":5}
        ]}));
    let tab = &mut list.app.tabs[0];
    tab.history.visit(fast_explorer::navigation::BIN.into());
    let mut row = fast_explorer::shell::recycle::Row::default();
    row.name = "確認.txt".into();
    row.origin = r"C:\元の場所".into();
    tab.bin = Some(Box::new(crate::view::recycle::Dialog::with_rows(vec![row])));
    list.draw(vec![]);
    let tree = list.draw(vec![]);
    let column = |tree: &TreeUpdate, key: &str| by_id(tree, key).1.bounds().unwrap();
    let origin = column(&tree, "column-key/original");
    let deleted = column(&tree, "column-key/deleted");
    assert_eq!(deleted.x0 - origin.x0, 210.);
    let y = (origin.y0 + origin.y1) as f32 / 2.;
    let moved = list.drag_header(y, origin.x0 as f32 + 24., deleted.x0 as f32 + 28.);
    let origin = column(&moved, "column-key/original");
    let edge = origin.x1 as f32 + 5.;
    let tree = list.drag_header(y, edge, edge - 20.);
    let resized = column(&tree, "column-key/original");
    assert!((origin.x1 - resized.x1 - 20.).abs() < 1.);
    assert_eq!(list.app.columns.bin_width(BinField::Origin), 210.);
    let item = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::ListItem && n.row_index() == Some(0))
        .unwrap();
    let key = item.1.author_id().unwrap();
    for (i, field) in ["name", "deleted", "original", "size", "modified"]
        .into_iter()
        .enumerate()
    {
        let head = by_id(&tree, &format!("column-key/{field}"));
        let cell = by_id(&tree, &format!("{key}/column-key/{field}"));
        assert_eq!(position_and_total(&tree, head), (i + 1, 5));
        assert_eq!(position_and_total(&tree, cell), (i + 1, 5));
        assert_eq!(cell.1.bounds().unwrap().x0, head.1.bounds().unwrap().x0);
    }
    assert_eq!(
        by_id(&tree, &format!("{key}/column-key/original"))
            .1
            .value(),
        Some(r"C:\元の場所")
    );
    assert!(!list.app.modal_open() && !list.app.busy);
}

#[test]
fn recycle_grid_distinguishes_duplicates_and_scrolls_without_invoking_commands() {
    let mut list = List::new(0);
    list.width = 760.;
    let tab = &mut list.app.tabs[0];
    tab.history.visit(fast_explorer::navigation::BIN.into());
    // 実際のごみ箱を開かず、元の場所も削除日時も一致するデータを渡す。
    let mut data = Vec::new();
    data.resize_with(10_000, || {
        let mut row = fast_explorer::shell::recycle::Row::default();
        row.name = "同名.txt".into();
        row.origin = r"C:\資料".into();
        row.size = Some(1025);
        row.deleted = 133_800_000_000_000_000;
        row
    });
    tab.bin = Some(Box::new(crate::view::recycle::Dialog::with_rows(data)));
    list.draw(vec![]);
    let tree = list.draw(vec![]);
    let grid = &by_id(&tree, "FastDataGridTrial").1;
    assert_eq!(grid.role(), Role::Grid);
    assert_eq!(grid.row_count(), Some(10_000));
    assert_eq!(grid.column_count(), Some(6));
    let item = |tree: &TreeUpdate, n: usize| {
        let (id, node) = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::ListItem && node.row_index() == Some(n))
            .unwrap();
        (*id, node.author_id().unwrap().to_owned())
    };
    let (first, key) = item(&tree, 0);
    let (second, other) = item(&tree, 1);
    assert_ne!(key, other);
    for (col, field) in ["name", "original", "deleted", "size", "type", "modified"]
        .into_iter()
        .enumerate()
    {
        let head = by_id(&tree, &format!("column-key/{field}"));
        let cell = by_id(&tree, &format!("{key}/column-key/{field}"));
        assert_eq!(head.1.role(), Role::ColumnHeader);
        assert_eq!(position_and_total(&tree, head), (col + 1, 6));
        assert_eq!(position_and_total(&tree, cell), (col + 1, 6));
        assert_eq!(cell.1.bounds().unwrap().x0, head.1.bounds().unwrap().x0);
    }
    assert_eq!(
        by_id(&tree, "column-key/deleted").1.sort_direction(),
        Some(SortDirection::Descending)
    );
    assert_eq!(
        by_id(&tree, &format!("{key}/column-key/size")).1.value(),
        Some("2 KB")
    );
    assert_eq!(
        by_id(&tree, &format!("{key}/column-key/original"))
            .1
            .value(),
        Some(r"C:\資料")
    );
    list.act(first, Action::Click, None);
    let both = list.act(second, Action::Click, None);
    assert_eq!(by_id(&both, &key).1.is_selected(), Some(true));
    assert_eq!(by_id(&both, &other).1.is_selected(), Some(true));
    let one = list.act(first, Action::Click, None);
    assert_eq!(by_id(&one, &key).1.is_selected(), Some(false));
    assert_eq!(by_id(&one, &other).1.is_selected(), Some(true));
    for axis in ["horizontal-scroll", "vertical-scroll"] {
        let (bar, info) = by_id(&one, axis);
        let max = info.max_numeric_value().unwrap();
        assert!(max > 0.);
        list.act(*bar, Action::SetValue, Some(ActionData::NumericValue(max)));
        let end = list.draw(vec![]);
        assert_eq!(by_id(&end, axis).1.numeric_value(), Some(max));
        assert!(end.nodes.len() < 1000);
        if axis == "vertical-scroll" {
            let (_, last) = item(&end, 9999);
            assert_eq!(
                position_and_total(&end, by_id(&end, &last)),
                (10_000, 10_000)
            );
        }
    }
    assert!(!list.app.modal_open() && !list.app.busy);
}

#[test]
fn accessible_scroll_reaches_last_and_first_rows_without_building_all_nodes() {
    let mut list = List::new(10_000);
    list.draw(vec![]);
    let top = list.draw(vec![]);
    assert!(top.nodes.len() < 1000);
    assert!(row(&top, 0).1.supports_action(Action::ScrollIntoView));
    let (bar, position) = by_id(&top, "vertical-scroll");
    let max = position.max_numeric_value().unwrap();
    assert!(max > 0.);
    let step = position.numeric_value_step().unwrap();
    assert_eq!(step, f64::from(list.app.tabs[0].row_height()));
    // SmallChange と同じ単位で未生成の中間行へ移動し、そこから 1 行進める。
    for index in [5_000, 5_001] {
        let offset = step * index as f64;
        let middle = list.act(
            *bar,
            Action::SetValue,
            Some(ActionData::NumericValue(offset)),
        );
        assert!(middle.nodes.len() < 1000);
        assert_eq!(
            by_id(&middle, "vertical-scroll").1.numeric_value(),
            Some(offset)
        );
        assert_eq!(
            position_and_total(&middle, row(&middle, index)),
            (index + 1, 10_000)
        );
    }
    let bottom = list.act(*bar, Action::SetValue, Some(ActionData::NumericValue(max)));
    assert!(bottom.nodes.len() < 1000);
    assert_eq!(row(&bottom, 9_999).1.position_in_set(), Some(9_999));
    let again = list.act(*bar, Action::SetValue, Some(ActionData::NumericValue(0.)));
    assert_eq!(row(&again, 0).1.row_index(), Some(0));
}

#[test]
fn accessible_tab_selection_and_group_actions_work_in_both_orientations() {
    for vertical in [false, true] {
        let mut list = List::new(3);
        list.app.vertical = vertical;
        list.app.update(Message::AddTab, &list.workers);
        list.app.active = 0;
        list.app
            .groups
            .insert(7, crate::app::groups::Group::default());
        list.app.tabs[1].group = Some(7);
        let tree = list.draw(vec![]);
        let (_, tabs) = by_id(&tree, "FileTabs");
        assert_eq!(tabs.role(), Role::TabList);
        assert_eq!(
            tabs.orientation(),
            Some(if vertical {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
        );
        assert_eq!(by_id(&tree, "tab/0").1.is_selected(), Some(true));
        let (group, heading) = by_id(&tree, "TabGroup/7");
        assert!(heading.supports_action(Action::Collapse));
        let collapsed = list.act(*group, Action::Collapse, None);
        assert_eq!(by_id(&collapsed, "TabGroup/7").1.is_expanded(), Some(false));
        assert!(
            !collapsed
                .nodes
                .iter()
                .any(|(_, node)| node.author_id() == Some("tab/1"))
        );
        list.act(*group, Action::Collapse, None);
        assert!(!list.app.groups[&7].expanded);
        let expanded = list.act(*group, Action::Expand, None);
        let (tab, item) = by_id(&expanded, "tab/1");
        assert_eq!(item.role(), Role::Tab);
        let selected = list.act(*tab, Action::Click, None);
        assert_eq!(list.app.active, 1);
        assert_eq!(by_id(&selected, "tab/1").1.is_selected(), Some(true));
        assert_eq!(by_id(&selected, "tab/0").1.is_selected(), Some(false));
    }
}

#[test]
fn sidebar_and_visible_selection_report_their_current_state() {
    let mut list = List::new(2);
    list.app.pane = false;
    let tree = list.draw(vec![]);
    let (toggle, button) = by_id(&tree, "NavigationToggleButton");
    assert!(button.supports_action(Action::Click));
    let opened = list.act(*toggle, Action::Click, None);
    let (group, _) = by_id(&opened, "NavigationGroup/Pinned");
    let closed = list.act(*group, Action::Collapse, None);
    assert_eq!(
        by_id(&closed, "NavigationGroup/Pinned").1.is_expanded(),
        Some(false)
    );
    let target = row(&closed, 0).0;
    let selected = list.act(target, Action::Click, None);
    assert_eq!(selected.focus, target);
    let (_, status) = by_id(&selected, "StatusSelectionText");
    assert_eq!(status.live(), Some(accesskit::Live::Polite));
    assert!(
        status
            .label()
            .unwrap()
            .contains(&crate::language::selected_count(1))
    );
}

#[test]
fn rename_value_uses_wpf_identifier_and_accepts_unicode_without_committing() {
    let mut list = List::new(1);
    list.app.edit = Some(Edit {
        id: 1,
        kind: EditKind::Rename(list.app.tabs[0].path(0).unwrap()),
        text: "A0.txt".into(),
    });
    let tree = list.draw(vec![]);
    let (edit, field) = by_id(&tree, "FastDataGridTrialRename");
    assert_eq!(field.label(), Some(tr("名前の変更")));
    assert_eq!(tree.focus, *edit);
    assert!(field.supports_action(Action::SetValue));
    let new_value = "見積書😀.txt";
    list.act(
        *edit,
        Action::SetValue,
        Some(ActionData::Value(new_value.into())),
    );
    assert_eq!(list.app.edit.as_ref().unwrap().text, new_value);
    assert_eq!(list.app.tabs[0].entries[0].name, "A0.txt");
    assert!(!list.app.busy);
}
