use super::*;
use crate::worker::Workers;
use accesskit::{ActionRequest, Node, NodeId, TreeId, TreeUpdate};
use std::sync::Arc;

struct List {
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
            ctx,
            app,
            screen: Screen::default(),
            workers,
        }
    }

    fn draw(&mut self, events: Vec<egui::Event>) -> TreeUpdate {
        let input = egui::RawInput {
            screen_rect: Some(rect(0., 0., 1320., 660.)),
            events,
            ..Default::default()
        };
        let mut messages = Vec::new();
        let mut output = self.ctx.run_ui(input, |ui| {
            messages = self.screen.draw(ui, &mut self.app);
        });
        output.textures_delta.clear();
        for message in messages {
            if let Message::Row(_, _, _, control, shift, click) = &message {
                assert!(*control && !*shift && !click.name_cell);
                self.app.update(message, &self.workers);
            }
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
    let (_, modified) = by_id(&tree, &format!("{key}/column-key/modified"));
    assert!(!modified.value().unwrap().is_empty());
    Arc::get_mut(&mut list.app.tabs[0].order).unwrap().visible = Arc::new(vec![2, 1, 0]);
    let sorted = list.draw(vec![]);
    assert_eq!(row(&sorted, 0).1.row_index(), Some(2));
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
fn accessible_scroll_reaches_last_and_first_rows_without_building_all_nodes() {
    let mut list = List::new(10_000);
    list.draw(vec![]);
    let top = list.draw(vec![]);
    assert!(top.nodes.len() < 1000);
    assert!(row(&top, 0).1.supports_action(Action::ScrollIntoView));
    let (bar, position) = by_id(&top, "vertical-scroll");
    let max = position.max_numeric_value().unwrap();
    assert!(max > 0.);
    let bottom = list.act(*bar, Action::SetValue, Some(ActionData::NumericValue(max)));
    assert!(bottom.nodes.len() < 1000);
    assert_eq!(row(&bottom, 9_999).1.position_in_set(), Some(9_999));
    let again = list.act(*bar, Action::SetValue, Some(ActionData::NumericValue(0.)));
    assert_eq!(row(&again, 0).1.row_index(), Some(0));
}
