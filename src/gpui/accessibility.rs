//! Windows UI Automation へは GPUI が描画した範囲だけを公開する。
//! 行の選択はマウス座標を経由せず、キーボードと同じ一覧モデルに反映する。
use super::{Explorer, model::Tab, watch};
use crate::language::tr;
use fast_explorer::entries::Column;
use gpui::{
    AccessibleAction, App, Bounds, Context, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Role, ScrollStrategy, SharedString, Stateful, Window,
    accesskit, prelude::*,
};
use std::hash::{DefaultHasher, Hash, Hasher};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Accessibility::UiaReturnRawElementProvider,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::WM_DESTROY,
    },
};

// UIA は最後に渡した行を窓が閉じるまで保持し得る。HWND が失効した後の
// 座標問い合わせを減らすため、WM_DESTROY でこの窓のプロバイダーを切り離す。
// タブ受信用のフックは窓より早く解除されるので、ここでは窓自体の寿命に従う。
pub(super) fn track_window(hwnd: HWND) {
    unsafe extern "system" fn on_message(
        hwnd: HWND,
        msg: u32,
        w: WPARAM,
        l: LPARAM,
        id: usize,
        _: usize,
    ) -> LRESULT {
        // SAFETY: Windows がこの窓のスレッドで呼ぶ。参照やヒープ所有権は保持しない。
        unsafe {
            if msg == WM_DESTROY {
                let _ = RemoveWindowSubclass(hwnd, Some(on_message), id);
                let _ = UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None);
            }
            DefSubclassProc(hwnd, msg, w, l)
        }
    }
    // SAFETY: 作成中の自分の窓に UI スレッドから一度だけ登録する。
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(on_message), 1, 0);
    }
}

/// Div の公開属性にない複数選択フラグとソート方向だけを補う。
/// 描画、レイアウトと入力は元の Div に任せる。
pub(super) struct Accessible(Stateful<Div>, Kind);

enum Kind {
    List,
    Header(Option<accesskit::SortDirection>),
}

impl Element for Accessible {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.0)
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.0.source_location()
    }
    fn a11y_role(&self) -> Option<Role> {
        Some(match self.1 {
            Kind::List => Role::ListBox,
            Kind::Header(_) => Role::ColumnHeader,
        })
    }
    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.0.write_a11y_info(node);
        match self.1 {
            Kind::List => node.set_multiselectable(),
            Kind::Header(Some(direction)) => node.set_sort_direction(direction),
            Kind::Header(None) => {}
        }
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

// 右ペインへの要求でも、親のダイアログと名前変更を優先する。
fn blocked(window: &Window, cx: &App) -> bool {
    let Some(Some(root)) = window.root::<Explorer>() else {
        return true;
    };
    let root = root.read(cx);
    root.any_pane_blocked(cx)
        || root.dialog_open()
        || root
            .layout
            .right
            .as_ref()
            .is_some_and(|p| p.read(cx).dialog_open())
        || cx.has_active_drag()
}

pub(super) struct Row {
    pub position: usize,
    pub key: u64,
    pub selected: bool,
    pub current: bool,
}

impl Explorer {
    // GPUI 標準の中央座標クリックでは、スクロールで隠れたタブや背面を押し得る。
    // 窓とペインの状態を再確認してから、ID に対応するコマンドだけを実行する。
    pub(super) fn accessible_navigation(
        item: Stateful<Div>,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        Self::navigation_action(item, cx, AccessibleAction::Click, action)
    }

    pub(super) fn navigation_action(
        item: Stateful<Div>,
        cx: &Context<Self>,
        request: AccessibleAction,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let pane = cx.weak_entity();
        item.on_a11y_action(request, move |_, window, cx| {
            if blocked(window, cx) {
                return;
            }
            let _ = pane.update(cx, |app, cx| {
                if !app.editing && !app.dialog_open() {
                    action(app, window, cx);
                }
            });
        })
    }

    pub(super) fn accessible_column(
        &self,
        header: Stateful<Div>,
        column: Column,
        index: usize,
        cx: &Context<Self>,
    ) -> Accessible {
        let direction =
            (self.tab().sort.column == column).then_some(if self.tab().sort.descending {
                accesskit::SortDirection::Descending
            } else {
                accesskit::SortDirection::Ascending
            });
        let tab = self.tab().id;
        let pane = cx.weak_entity();
        let title = crate::language::column_title(column);
        // 方向を AriaProperties で取得しないクライアントにも現在の順序を伝える。
        let label = match direction {
            Some(accesskit::SortDirection::Ascending) => format!("{title}  {}", tr("昇順")),
            Some(accesskit::SortDirection::Descending) => format!("{title}  {}", tr("降順")),
            _ => title.to_owned(),
        };
        let header = header
            .accessibility_id(format!("Column.{column:?}"))
            .aria_label(label)
            .aria_column_index(index)
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                if blocked(window, cx) {
                    return;
                }
                let _ = pane.update(cx, |app, cx| {
                    if app.tab().id == tab
                        && !app.dialog_open()
                        && !app.editing
                        && app.tab().history.current().is_some()
                        && app.tab().details
                        && app.columns.shown(column)
                        && !app.columns.dragging()
                    {
                        app.focus_list(window, cx);
                        app.go(super::model::Action::Sort(column), cx);
                    }
                });
            });
        Accessible(header, Kind::Header(direction))
    }

    pub(super) fn accessible_list(&self, body: Stateful<Div>, count: usize) -> Accessible {
        let id = if self.layout.secondary {
            "FileList.Right"
        } else {
            "FileList.Left"
        };
        Accessible(
            body.accessibility_id(id)
                .aria_label(tr("一覧"))
                .aria_size_of_set(count),
            Kind::List,
        )
    }

    pub(super) fn accessible_row(
        &self,
        item: Stateful<Div>,
        name: SharedString,
        Row {
            position: row,
            key,
            selected,
            current,
        }: Row,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let virtual_list = self.tab().history.special().is_some();
        let mut item = item
            .role(Role::ListBoxOption)
            .aria_label(name)
            .aria_position_in_set(row)
            .aria_selected(selected)
            .when(self.focus.is_focused(window) && current, |d| {
                d.aria_active_descendant()
            });
        for action in [
            AccessibleAction::Focus,
            AccessibleAction::Click,
            AccessibleAction::ScrollIntoView,
        ] {
            let pane = cx.weak_entity();
            item = item.on_a11y_action(action, move |_, window, cx| {
                if blocked(window, cx) {
                    return;
                }
                let _ = pane.update(cx, |app, cx| {
                    if app.tab().loading || app.dialog_open() || app.editing {
                        return;
                    }
                    let line = if virtual_list {
                        if app.virtual_item_key(row) != Some(key) {
                            return;
                        }
                        app.virtual_item_action(row, action);
                        row
                    } else {
                        let tab = &mut app.pages[app.active].tab;
                        if file_key(tab, row) != Some(key) {
                            return;
                        }
                        match action {
                            // AccessKit は選択・解除で状態が変わる場合だけ Click を送る。
                            AccessibleAction::Click => tab.select(row, true, false),
                            AccessibleAction::Focus => {
                                tab.cursor = Some(row);
                                tab.header = None;
                                tab.row_focus = true;
                            }
                            _ => {}
                        }
                        tab.line(row) / app.columns.items_per_row()
                    };
                    app.pages[app.active]
                        .scroll
                        .scroll_to_item(line, ScrollStrategy::Nearest);
                    if action == AccessibleAction::ScrollIntoView {
                        cx.notify();
                        return;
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
