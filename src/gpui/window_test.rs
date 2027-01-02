//! 実際のウィンドウを使い、入力はテスト用 GPUI インスタンスに限定する。
use gpui::{Application, AsyncApp};
use std::{cell::Cell, rc::Rc, time::Duration};

use super::{
    Explorer,
    model::Action,
    profile::{Saved, Workspace},
    window_options,
};
use gpui::{AppContext, WindowHandle};

async fn wait_for_list(win: WindowHandle<Explorer>, cx: &mut AsyncApp) {
    for _ in 0..100 {
        cx.background_executor()
            .timer(Duration::from_millis(25))
            .await;
        if win.read_with(cx, |app, _| !app.tab().loading).unwrap() {
            return;
        }
    }
    panic!("一覧の読み込みが終わりません");
}

pub(super) async fn folder(path: std::path::PathBuf, cx: &mut AsyncApp) -> WindowHandle<Explorer> {
    let win = cx
        .open_window(window_options(), move |w, cx| {
            let shared = cx.new(|_| Workspace::default());
            cx.new(|cx| {
                let mut app = Explorer::new(
                    Saved::new(path),
                    std::time::Instant::now(),
                    false,
                    shared,
                    w,
                    cx,
                );
                // 実行版と同じく、窓の破棄時に UI Automation の接続を解除する。
                app.install_window(w, cx);
                app.go(Action::Refresh, cx);
                app
            })
        })
        .await
        .unwrap();
    win.update(cx, |_, w, _| w.activate_window()).unwrap();
    wait_for_list(win, cx).await;
    win
}

#[test]
#[ignore = "GPUI 検証窓を単独で実行"]
fn multiselect_rename_retries_conflict_in_place() {
    use gpui::Focusable;
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("A.txt");
        let second = dir.path().join("B.txt");
        let target = dir.path().join("資料😀.txt");
        std::fs::write(&first, b"keep").unwrap();
        std::fs::write(&second, b"move").unwrap();
        let win = folder(dir.path().into(), cx).await;
        win.update(cx, |app, w, cx| {
            app.pages[0].tab.select(0, false, false);
            app.pages[0].tab.select(1, true, false);
            app.focus_list(w, cx);
        })
        .unwrap();
        key(win, "f2", false, cx);
        for (name, expected) in [("A.txt", "B.txt"), ("資料😀.txt", "A.txt")] {
            for _ in 0..120 {
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
                if win
                    .read_with(cx, |app, _| app.rename_input(1).is_some())
                    .unwrap()
                {
                    break;
                }
            }
            win.update(cx, |app, w, cx| {
                assert!(app.rename_input(0).is_none());
                assert_eq!(app.tab().selection_count(), 1);
                let field = app.rename_input(1).unwrap();
                assert!(field.read(cx).focus_handle(cx).is_focused(w));
                assert_eq!(field.read(cx).text(), expected);
                field.update(cx, |field, cx| field.set_text(name.into(), cx));
            })
            .unwrap();
            key(win, "enter", false, cx);
        }
        for _ in 0..120 {
            cx.background_executor()
                .timer(Duration::from_millis(30))
                .await;
            if win
                .read_with(cx, |app, _| {
                    !app.ops.blocks_refresh() && !app.tab().loading && target.exists()
                })
                .unwrap()
            {
                break;
            }
        }
        assert_eq!(std::fs::read(first).unwrap(), b"keep");
        assert_eq!(std::fs::read(target).unwrap(), b"move");
        assert!(!second.exists());
        win.update(cx, |_, w, _| w.remove_window()).unwrap();
    });
}

#[test]
#[ignore = "GPUI 検証窓を単独で実行"]
fn keyboard_refresh_preserves_scroll_selection_and_filter_enter() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        for n in 0..96 {
            std::fs::write(dir.path().join(format!("資料{n:02}.txt")), b"").unwrap();
        }
        let win = folder(dir.path().into(), cx).await;
        win.update(cx, |app, _, cx| {
            let page = &mut app.pages[0];
            page.tab.select(1, false, false);
            page.tab.select(3, true, false);
            page.scroll
                .0
                .borrow()
                .base_handle
                .set_offset(gpui::point(gpui::px(0.), gpui::px(-400.)));
            cx.notify();
        })
        .unwrap();
        for name in ["f5", "ctrl-r"] {
            key(win, name, false, cx);
            wait_for_list(win, cx).await;
            win.read_with(cx, |app, _| {
                let tab = app.tab();
                assert!(tab.selected(1) && tab.selected(3));
                assert_eq!(tab.cursor, Some(3));
                assert_eq!(
                    app.pages[0].scroll.0.borrow().base_handle.offset().y,
                    gpui::px(-400.)
                );
            })
            .unwrap();
        }
        key(win, "shift-down", false, cx);
        win.read_with(cx, |app, _| {
            assert!(app.tab().selected(3) && app.tab().selected(4));
            assert_eq!(app.tab().selection_count(), 2);
        })
        .unwrap();
        key(win, "ctrl-f", false, cx);
        cx.background_executor()
            .timer(Duration::from_millis(70))
            .await;
        win.update(cx, |app, _, cx| {
            app.filter.update(cx, |f, cx| {
                f.set_text("資料9".into(), cx);
                cx.emit(super::InputEvent::Changed);
            })
        })
        .unwrap();
        key(win, "enter", false, cx);
        wait_for_list(win, cx).await;
        win.update(cx, |app, w, _| {
            assert_eq!(app.tab().len(), 6);
            assert_eq!(app.tab().selected_row(), Some(0));
            assert_eq!(app.tab().selection_count(), 1);
            assert!(app.focus.is_focused(w));
            w.remove_window();
        })
        .unwrap();
    });
}

#[test]
#[ignore = "GPUI 検証窓を単独で実行"]
fn invalid_address_preserves_the_current_selection_and_forward_history() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let b = dir.path().join("B");
        let c = dir.path().join("C");
        let file = c.join("資料.txt");
        std::fs::create_dir(&b).unwrap();
        std::fs::create_dir(&c).unwrap();
        std::fs::write(b.join("残す.txt"), b"").unwrap();
        std::fs::write(&file, b"").unwrap();
        let win = folder(dir.path().into(), cx).await;
        for action in [
            Action::Visit(b.clone()),
            Action::Visit(c.clone()),
            Action::Back,
        ] {
            win.update(cx, |app, _, cx| app.go(action, cx)).unwrap();
            wait_for_list(win, cx).await;
        }
        win.update(cx, |app, _, _| app.pages[0].tab.select(0, false, false))
            .unwrap();
        key(win, "ctrl-l", false, cx);
        let missing = dir.path().join("存在しない");
        for path in [&missing, &file] {
            let value = path.to_string_lossy();
            win.update(cx, |app, _, cx| {
                assert!(app.editing);
                app.address.update(cx, |field, cx| {
                    field.set_text(value.to_string(), cx);
                    cx.emit(super::InputEvent::Changed);
                });
            })
            .unwrap();
            cx.background_executor()
                .timer(Duration::from_millis(65))
                .await;
            key(win, "enter", false, cx);
            for _ in 0..100 {
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
                if win
                    .read_with(cx, |app, _| {
                        !app.editing
                            || app
                                .completion
                                .status
                                .as_deref()
                                .is_some_and(|s| s != crate::language::tr("読み込み中…"))
                    })
                    .unwrap()
                {
                    break;
                }
            }
            win.read_with(cx, |app, cx| {
                let tab = app.tab();
                assert!(tab.error.is_none());
                assert!(tab.selected(0));
                if path == &missing {
                    assert!(app.editing);
                    assert_eq!(app.address.read(cx).text(), value);
                    assert_ne!(
                        app.completion.status.as_deref().unwrap(),
                        crate::language::tr("読み込み中…")
                    );
                    assert_eq!(tab.path(), b);
                    assert_eq!(tab.history.forward(), Some(c.as_path()));
                } else {
                    assert!(!app.editing);
                    assert_eq!(tab.path(), c);
                    assert_eq!(tab.history.back(), Some(b.as_path()));
                }
            })
            .unwrap();
        }
        win.update(cx, |_, w, _| w.remove_window()).unwrap();
    });
}

pub(super) fn key(
    window: gpui::WindowHandle<super::Explorer>,
    name: &'static str,
    is_held: bool,
    cx: &mut AsyncApp,
) {
    gpui::AnyWindowHandle::from(window)
        .update(cx, |_, w, cx| {
            w.dispatch_event(
                gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
                    keystroke: gpui::Keystroke::parse(name).unwrap(),
                    is_held,
                    prefer_character_input: false,
                }),
                cx,
            );
        })
        .unwrap();
}

pub(super) fn desktop(run: impl AsyncFnOnce(&mut AsyncApp) + 'static) {
    let finished = Rc::new(Cell::new(false));
    let done = finished.clone();
    let platform = gpui_platform_windows::WindowsPlatform::new(false).unwrap();
    // 最後の窓を閉じた時点でループが終わると、終了確認を実行できない。
    Application::with_platform(Rc::new(platform))
        .with_quit_mode(gpui::QuitMode::Explicit)
        .run(move |cx| {
            super::input::bind(cx);
            // テストが途中で止まった場合もテスト用ウィンドウを残さない。
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(20))
                    .await;
                cx.update(|cx| cx.quit());
            })
            .detach();
            cx.spawn(async move |cx| {
                run(cx).await;
                // Windows 版は remove_window のあと、次のメッセージ処理で HWND を破棄する。
                // その前にテストスレッドを終了するとアクセシビリティの終了通知が遅れる。
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                assert!(cx.update(|cx| cx.windows().is_empty()));
                done.set(true);
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    assert!(finished.get());
}
