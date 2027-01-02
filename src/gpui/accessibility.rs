//! Windows UI Automation へは GPUI が描画した範囲だけを公開する。
//! 行の選択はマウス座標を経由せず、キーボードと同じ一覧モデルに反映する。
use super::{Explorer, model::Tab, watch};
use crate::language::tr;
use gpui::{
    AccessibleAction, App, Bounds, Context, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Role, ScrollStrategy, SharedString, Stateful, Window,
    accesskit, prelude::*,
};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Div の公開属性にない複数選択フラグだけを補う。描画と入力は元の Div に任せる。
pub(super) struct FileList(Stateful<Div>);

impl Element for FileList {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.0)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.0.source_location()
    }
    fn a11y_role(&self) -> Option<Role> {
        Some(Role::ListBox)
    }
    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.0.write_a11y_info(node);
        node.set_multiselectable();
    }
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector, window, cx)
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0.prepaint(id, inspector, bounds, state, window, cx)
    }
    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        paint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0
            .paint(id, inspector, bounds, layout, paint, window, cx)
    }
}

// 行番号を再利用しても、別タブや並べ替え後の別ファイルに古い要求を渡さない。
pub(super) fn file_key(tab: &Tab, row: usize) -> Option<u64> {
    let mut hash = DefaultHasher::new();
    (tab.id, tab.path(), watch::identity(tab.entry(row)?)).hash(&mut hash);
    Some(hash.finish())
}

impl Explorer {
    pub(super) fn accessible_list(&self, body: Stateful<Div>, count: usize) -> FileList {
        let id = if self.layout.secondary {
            "FileList.Right"
        } else {
            "FileList.Left"
        };
        FileList(
            body.accessibility_id(id)
                .aria_label(tr("一覧"))
                .aria_size_of_set(count),
        )
    }

    pub(super) fn accessible_row(
        &self,
        item: Stateful<Div>,
        name: SharedString,
        (row, key): (usize, u64),
        selected: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let tab = self.tab();
        let mut item = item
            .role(Role::ListBoxOption)
            .aria_label(name)
            .aria_position_in_set(row)
            .aria_selected(selected)
            .when(
                self.focus.is_focused(window) && tab.header.is_none() && tab.cursor == Some(row),
                |d| d.aria_active_descendant(),
            );
        for action in [
            AccessibleAction::Focus,
            AccessibleAction::Click,
            AccessibleAction::ScrollIntoView,
        ] {
            let pane = cx.weak_entity();
            item = item.on_a11y_action(action, move |_, window, cx| {
                // 右ペインへの要求でも、親のダイアログと名前変更を優先する。
                let Some(Some(root)) = window.root::<Explorer>() else {
                    return;
                };
                if root.read(cx).any_pane_blocked(cx) || cx.has_active_drag() {
                    return;
                }
                let _ = pane.update(cx, |app, cx| {
                    if app.tab().loading
                        || app.dialog_open()
                        || app.editing
                        || file_key(app.tab(), row) != Some(key)
                    {
                        return;
                    }
                    let stride = app.columns.items_per_row();
                    let page = &mut app.pages[app.active];
                    page.scroll
                        .scroll_to_item(page.tab.line(row) / stride, ScrollStrategy::Nearest);
                    match action {
                        // AccessKit は選択・解除で状態が変わる場合だけ Click を送る。
                        AccessibleAction::Click => page.tab.select(row, true, false),
                        AccessibleAction::Focus => {
                            page.tab.cursor = Some(row);
                            page.tab.header = None;
                            page.tab.row_focus = true;
                        }
                        _ => {
                            cx.notify();
                            return;
                        }
                    }
                    app.focus_list(window, cx);
                });
            });
        }
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::model::Action;

    #[test]
    fn item_identity_tracks_the_file_across_reordering_but_not_across_tabs() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("B.txt"), b"").unwrap();
        let mut tab = Tab::new(1, dir.path().into());
        let job = tab.request(Action::Refresh).unwrap();
        assert!(tab.apply(job.run()));
        let before = file_key(&tab, 0).unwrap();
        assert_ne!(Some(before), file_key(&tab.duplicate(2), 0));
        std::fs::write(dir.path().join("A.txt"), b"").unwrap();
        let job = tab.request(Action::Refresh).unwrap();
        assert!(tab.apply(job.run()));
        assert_ne!(Some(before), file_key(&tab, 0));
        assert_eq!(Some(before), file_key(&tab, 1));
        assert_eq!(None, file_key(&tab, 2));
    }
}
