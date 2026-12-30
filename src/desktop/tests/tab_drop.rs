//! ネットワークや実プロファイルを使わず、描画されたタブ欄と応答の有無を検証する。
use super::*;
use std::io::{Read, Seek};

fn incoming() -> session::Session {
    let mut source = Explorer::create(None);
    source.tabs[0].history.visit(PathBuf::new());
    session::Session::capture(&source, None)
}

#[test]
fn tab_drop_uses_the_visible_pane_orientation_and_group() {
    for vertical in [false, true] {
        for after in [false, true] {
            let mut desktop = split_desktop();
            // 左をアクティブにして、右にも同じ向きが反映された後の境界を調べる。
            desktop.left.explorer.vertical = vertical;
            let right = desktop.right.as_mut().unwrap();
            right.explorer.vertical = !vertical;
            right.explorer.groups.insert(7, Default::default());
            right.explorer.tabs[0].group = Some(7);
            desktop.right_active = false;
            draw(&mut desktop, vec![]);
            draw(&mut desktop, vec![]);
            assert_eq!(desktop.right.as_ref().unwrap().explorer.vertical, vertical);
            let r = desktop.right.as_ref().unwrap().view.tab_rect(0);
            let offset = if vertical {
                egui::vec2(0., 4.)
            } else {
                egui::vec2(4., 0.)
            };
            let pos = r.center() + if after { offset } else { -offset };
            let mut reply = tempfile::tempfile().unwrap();
            desktop.receive_at(incoming(), Some(pos), reply.try_clone().unwrap());
            assert!(desktop.right_active);
            assert_eq!(desktop.left.explorer.tabs.len(), 1);
            let app = &desktop.right.as_ref().unwrap().explorer;
            assert_eq!(app.tabs.len(), 2);
            assert_eq!(app.active, usize::from(after));
            let tab = &app.tabs[app.active];
            assert_eq!(tab.group, Some(7));
            assert!(tab.history.is_home());
            desktop.finish_tab_receipt(&desktop.left.workers.ctx());
            reply.rewind().unwrap();
            let mut response = vec![];
            reply.read_to_end(&mut response).unwrap();
            assert_eq!(response, [1]);
        }
    }
}

#[test]
fn tab_drop_outside_strip_is_declined_and_failed_ack_rolls_back_only_untouched_tabs() {
    let mut desktop = split_desktop();
    // 左ペインは通常起動ではセッション読込中なので、初期フォルダー指定済みの状態にする。
    desktop.left.explorer = Explorer::create(Some("テスト".into()));
    desktop.left.explorer.tabs[0].history.visit("テスト".into());
    desktop.right_active = false;
    draw(&mut desktop, vec![]);
    let mut reply = tempfile::tempfile().unwrap();
    let outside = desktop.bounds.unwrap()[0].center();
    desktop.receive_at(incoming(), Some(outside), reply.try_clone().unwrap());
    reply.rewind().unwrap();
    let mut response = vec![];
    reply.read_to_end(&mut response).unwrap();
    assert_eq!(response, [2]);
    assert_eq!(desktop.left.explorer.tabs.len(), 1);
    let ctx = desktop.left.workers.ctx();
    let no_write = tempfile::NamedTempFile::new().unwrap();
    for locked in [false, true] {
        let pos = desktop.left.view.tab_rect(0).center();
        desktop.receive_at(
            incoming(),
            Some(pos),
            std::fs::File::open(no_write.path()).unwrap(),
        );
        let app = &mut desktop.left.explorer;
        assert_eq!(app.tabs.len(), 2);
        app.tabs[app.active].locked = locked;
        desktop.finish_tab_receipt(&ctx);
        let app = &desktop.left.explorer;
        assert_eq!(app.tabs.len(), if locked { 2 } else { 1 });
        assert_eq!(app.tabs[app.active].history.is_home(), locked);
        assert!(!app.can_restore());
    }
}
