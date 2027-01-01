//! UI Automation が使う状態と操作を、実際の設定・サイドバーが出力したツリーで確認する。
use super::*;
use egui::{Event, Key};

fn press(key: Key) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
        .into()
}

#[test]
fn settings_switches_support_toggle_tab_and_space_without_saving() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    ctx.enable_accesskit();
    let mut app = Explorer::create(None);
    let before = app.preferences;
    let mut dialog = preferences::Dialog::new(before, app.background.design());
    let mut draw = |events| {
        let input = egui::RawInput {
            screen_rect: Some(rect(0., 0., 1360., 980.)),
            events,
            ..Default::default()
        };
        let mut out = Vec::new();
        let mut result = ctx.run_ui(input, |ui| {
            assert!(!dialog.show(ui, &mut app, &mut out));
        });
        result.textures_delta.clear();
        assert!(out.is_empty());
        result.platform_output.accesskit_update.unwrap()
    };
    draw(vec![]);
    let initial = draw(vec![]);
    assert!(
        !initial
            .nodes
            .iter()
            .any(|(_, node)| node.author_id() == Some("KeepRunningInBackgroundToggle"))
    );
    const SWIPE: &str = "TouchpadHistorySwipeToggle";
    const SIDEBAR: &str = "PaneToggleOnEmptySpaceToggle";
    for (key, value) in [
        (SIDEBAR, before.toggle_blank),
        ("MouseHistoryBackToggle", !before.mouse_parent),
        (SWIPE, before.swipe),
    ] {
        let node = &by_id(&initial, key).1;
        assert_eq!(node.role(), Role::Switch);
        assert!(node.label().is_some_and(|name| !name.is_empty()));
        assert_eq!(node.toggled(), Some(value.into()));
        assert!(node.supports_action(Action::Focus));
        assert!(node.supports_action(Action::Click));
    }
    // 物理クリックの後も Space を押して同じスイッチを戻せる。
    let &(sidebar, ref switch) = by_id(&initial, SIDEBAR);
    let area = switch.bounds().unwrap();
    let pos = pos2(area.x0 as f32 + 18., ((area.y0 + area.y1) * 0.5) as f32);
    for pressed in [true, false] {
        draw(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }
    let clicked = draw(vec![]);
    assert_eq!(clicked.focus, sidebar);
    assert_eq!(
        by_id(&clicked, SIDEBAR).1.toggled(),
        Some((!before.toggle_blank).into())
    );
    draw(press(Key::Space));
    assert_eq!(
        by_id(&draw(vec![]), SIDEBAR).1.toggled(),
        Some(before.toggle_blank.into())
    );
    // accesskit_windows の IToggleProvider.Toggle は Click に変換される。
    draw(vec![Event::AccessKitActionRequest(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: sidebar,
        data: None,
    })]);
    let changed = draw(vec![]);
    assert_eq!(changed.focus, sidebar);
    assert_eq!(
        by_id(&changed, SIDEBAR).1.toggled(),
        Some((!before.toggle_blank).into())
    );
    draw(press(Key::Space));
    assert_eq!(
        by_id(&draw(vec![]), SIDEBAR).1.toggled(),
        Some(before.toggle_blank.into())
    );
    // 間のマウス設定を経由し、タッチパッドまで Tab だけでたどる。
    let target = by_id(&initial, SWIPE).0;
    let mut reached = false;
    for _ in 0..16 {
        draw(press(Key::Tab));
        if draw(vec![]).focus == target {
            reached = true;
            break;
        }
    }
    assert!(reached);
    draw(press(Key::Space));
    assert_eq!(
        by_id(&draw(vec![]), SWIPE).1.toggled(),
        Some((!before.swipe).into())
    );
    assert_eq!(dialog.draft.toggle_blank, before.toggle_blank);
    assert_eq!(dialog.draft.swipe, !before.swipe);
    assert!(app.preferences == before);
}

#[test]
fn navigation_pane_and_compact_groups_support_idempotent_expand_collapse() {
    let mut list = List::new(2);
    list.app.pane = false;
    let tree = list.draw(vec![]);
    let pane = by_id(&tree, "NavigationToggleButton").0;
    let pinned = by_id(&tree, "NavigationGroup/Pinned").0;
    for (id, key) in [
        (pinned, "NavigationGroup/Pinned"),
        (pane, "NavigationToggleButton"),
    ] {
        for (action, expected) in [
            (Action::Expand, true),
            (Action::Expand, true),
            (Action::Collapse, false),
            (Action::Collapse, false),
        ] {
            let update = list.act(id, action, None);
            let node = &by_id(&update, key).1;
            assert_eq!(node.is_expanded(), Some(expected), "{key}: {action:?}");
            assert!(node.supports_action(if expected {
                Action::Collapse
            } else {
                Action::Expand
            }));
            assert_eq!(list.app.pane, id == pane && expected);
        }
    }
}
