//! 左右の実際の一覧を通し、キー入力が両ペインで二重処理されないことも確かめる。
use super::*;
use crate::gui::{operations::Command, profile::Workspace, window_options, window_test};
use gpui::{AnyWindowHandle, AsyncApp, KeyDownEvent, Keystroke, PlatformInput, WindowHandle};
use std::{fs, time::Duration};

type TestWindow = WindowHandle<Explorer>;

fn key(window: TestWindow, name: &'static str, cx: &mut AsyncApp) {
    AnyWindowHandle::from(window)
        .update(cx, |_, w, cx| {
            w.dispatch_event(
                PlatformInput::KeyDown(KeyDownEvent {
                    keystroke: Keystroke::parse(name).unwrap(),
                    is_held: false,
                    prefer_character_input: false,
                }),
                cx,
            );
        })
        .unwrap();
}

async fn wait_for(window: TestWindow, left: &str, right: &str, cx: &mut AsyncApp) {
    for _ in 0..150 {
        cx.background_executor()
            .timer(Duration::from_millis(20))
            .await;
        if window
            .read_with(cx, |root, cx| {
                let ready = |pane: &Explorer, name: &str| {
                    !pane.tab().loading
                        && !pane.ops.blocks_refresh()
                        && pane.tab().entry(0).is_some_and(|e| e.name == name)
                        && pane.tab().path().join(name).is_file()
                };
                ready(root, left) && ready(root.layout.right.as_ref().unwrap().read(cx), right)
            })
            .unwrap()
        {
            return;
        }
    }
    window
        .read_with(cx, |root, cx| {
            for pane in [root, root.layout.right.as_ref().unwrap().read(cx)] {
                eprintln!(
                    "表示 {:?} 編集中 {} 通知 {:?}",
                    pane.tab().entry(0).map(|e| &e.name),
                    pane.rename_input(0).is_some(),
                    pane.ops.status()
                );
            }
        })
        .unwrap();
    panic!("左右の実ファイルと表示が一致しません。左 {left}、右 {right}");
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn split_history_replays_the_latest_action_across_panes() {
    window_test::desktop(async |cx| {
        let temp = tempfile::tempdir().unwrap();
        let left = temp.path().join("左");
        let right = temp.path().join("右");
        for (path, name) in [(&left, "A.txt"), (&right, "B.txt")] {
            fs::create_dir(path).unwrap();
            fs::write(path.join(name), name).unwrap();
        }
        let workspace = cx.new(|_| Workspace::default());
        let window = cx
            .open_window(window_options(), move |w, cx| {
                cx.new(|cx| {
                    let mut root =
                        Explorer::new(Saved::new(left), Instant::now(), false, workspace, w, cx);
                    root.setup_appearance(&serde_json::Value::Null);
                    root.go(Action::Refresh, cx);
                    root.split(w, cx);
                    root.layout
                        .right
                        .as_ref()
                        .unwrap()
                        .update(cx, |pane, cx| pane.go(Action::Visit(right), cx));
                    root
                })
            })
            .await
            .unwrap();
        window.update(cx, |_, w, _| w.activate_window()).unwrap();
        wait_for(window, "A.txt", "B.txt", cx).await;
        let rename = |right, name: &str, cx: &mut AsyncApp| {
            window
                .update(cx, |root, w, cx| {
                    let edit = |pane: &mut Explorer, cx: &mut Context<Explorer>| {
                        pane.pages[pane.active].tab.select(0, false, false);
                        pane.suggest_rename(name.to_owned(), w, cx);
                    };
                    if right {
                        root.layout.right.as_ref().unwrap().update(cx, edit);
                    } else {
                        let mut edit = edit;
                        edit(root, cx);
                    }
                })
                .unwrap();
        };
        for (right, name) in [(false, "変更A.txt"), (true, "変更B.txt")] {
            rename(right, name, cx);
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            key(window, "enter", cx);
            wait_for(window, "変更A.txt", if right { name } else { "B.txt" }, cx).await;
        }
        for (right, shortcut, a, b) in [
            (false, "ctrl-z", "変更A.txt", "B.txt"),
            (true, "ctrl-z", "A.txt", "B.txt"),
            (true, "ctrl-y", "変更A.txt", "B.txt"),
            (false, "ctrl-y", "変更A.txt", "変更B.txt"),
            (false, "ctrl-z", "変更A.txt", "B.txt"),
        ] {
            window
                .update(cx, |root, w, cx| {
                    if right {
                        root.layout
                            .right
                            .as_ref()
                            .unwrap()
                            .update(cx, |pane, cx| pane.focus_list(w, cx));
                    } else {
                        root.focus_list(w, cx);
                    }
                })
                .unwrap();
            key(window, shortcut, cx);
            wait_for(window, a, b, cx).await;
        }
        rename(false, "別名.txt", cx);
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        key(window, "enter", cx);
        wait_for(window, "別名.txt", "B.txt", cx).await;
        window
            .update(cx, |root, w, cx| {
                assert!(!root.can_operate(Command::Redo));
                assert!(
                    !root
                        .layout
                        .right
                        .as_ref()
                        .unwrap()
                        .read(cx)
                        .can_operate(Command::Redo)
                );
                w.remove_window();
            })
            .unwrap();
    });
}
