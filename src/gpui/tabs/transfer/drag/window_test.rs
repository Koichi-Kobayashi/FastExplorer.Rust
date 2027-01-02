//! Windows の実ウィンドウに描画したタブを使う手動実行用の結合テスト。
//! 入力はテスト用 GPUI インスタンスにだけ渡す。OS のマウスや利用者の設定は操作しない。
use super::*;
use crate::gui::{
    model::Action,
    profile::{Saved, Workspace},
    window_options,
};
use gpui::{
    AnyWindowHandle, Application, AsyncApp, Bounds, Entity, MouseButton, MouseDownEvent,
    MouseMoveEvent, PlatformInput, WindowBounds, WindowHandle, WindowOptions, prelude::*, size,
};
use std::{
    cell::Cell,
    process::Command,
    rc::Rc,
    time::{Duration, Instant},
};

const CHILD: &str = "FAST_EXPLORER_GPUI_TEST_DROP_POINT";
const FILES: &str = "FAST_EXPLORER_GPUI_TEST_TAB_DIR";

async fn open(
    cx: &mut AsyncApp,
    workspace: Entity<Workspace>,
    target: bool,
) -> WindowHandle<Explorer> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(20.), px(if target { 20. } else { 260. })),
            size(px(840.), px(440.)),
        ))),
        ..window_options()
    };
    let window = cx
        .open_window(options, move |window, cx| {
            cx.new(|cx| {
                let folder = std::env::var_os(FILES).filter(|_| std::env::var_os(CHILD).is_some());
                let mut saved = Saved::new(folder.clone().unwrap_or_default().into());
                saved.pages[0].tab.show_hidden = !target;
                if folder.is_some() {
                    let tab = &mut saved.pages[0].tab;
                    let result = tab.request(Action::Refresh).unwrap().run();
                    assert!(tab.apply(result));
                    assert_eq!(tab.len(), 3);
                    tab.select(0, false, false);
                    tab.select(2, true, false);
                }
                let mut app = Explorer::new(saved, Instant::now(), false, workspace, window, cx);
                app.setup_appearance(&serde_json::Value::Null);
                app.vertical = target;
                app.install_window(window, cx);
                if target {
                    app.split(window, cx);
                }
                app
            })
        })
        .await
        .unwrap();
    window.update(cx, |_, w, _| w.activate_window()).unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(450))
        .await;
    window
}

fn tab_center(pane: &Explorer) -> Point<Pixels> {
    let scroll = &pane.tab_ui.scroll;
    let bounds = scroll.bounds_for_item(usize::from(pane.vertical)).unwrap();
    bounds.center() + scroll.offset() - point(px(3.), px(3.))
}

fn destination(target: WindowHandle<Explorer>, right: bool, cx: &mut AsyncApp) -> POINT {
    target
        .update(cx, |root, w, cx| {
            let hwnd = root.remote.hwnd().unwrap();
            let pane = if right {
                root.layout.right.as_ref().unwrap().read(cx)
            } else {
                root
            };
            let mut at = physical(tab_center(pane), w.scale_factor());
            assert!(unsafe { ClientToScreen(hwnd, &mut at) }.as_bool());
            assert_eq!(top_window(at), Some(hwnd));
            at
        })
        .unwrap()
}

async fn gesture(
    source: WindowHandle<Explorer>,
    right: bool,
    mut at: POINT,
    cancel: bool,
    preview: Option<(WindowHandle<Explorer>, bool)>,
    cx: &mut AsyncApp,
) {
    let (start, hwnd) = source
        .read_with(cx, |root, cx| {
            let pane = if right {
                root.layout.right.as_ref().unwrap().read(cx)
            } else {
                root
            };
            (tab_center(pane), root.remote.hwnd().unwrap())
        })
        .unwrap();
    assert!(unsafe { ScreenToClient(hwnd, &mut at) }.as_bool());
    // 借用中の Explorer にイベントが再入しないよう、窓だけを借りて入力する。
    let end = logical(at, unsafe { GetDpiForWindow(hwnd) }).unwrap();
    let button = MouseButton::Left;
    let modifiers = Default::default();
    AnyWindowHandle::from(source)
        .update(cx, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    position: start,
                    button,
                    modifiers,
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            for position in [start + point(px(15.), px(0.)), end] {
                window.dispatch_event(
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        pressed_button: Some(button),
                        modifiers,
                    }),
                    cx,
                );
            }
            assert!(cx.has_active_drag());
        })
        .unwrap();
    // 受け取り側のメッセージループに挿入線の描画機会を与える。
    cx.background_executor()
        .timer(Duration::from_millis(160))
        .await;
    if let Some((target, to_right)) = preview {
        target
            .read_with(cx, |root, cx| {
                let right = root.layout.right.as_ref().unwrap().read(cx);
                let (pane, other) = if to_right {
                    (right, root)
                } else {
                    (root, right)
                };
                let (_, line) = pane.tab_ui.guide.expect("挿入線が表示されませんでした");
                assert!(other.tab_ui.guide.is_none());
                if pane.vertical {
                    assert_eq!(line.size.height, px(2.));
                    assert!(line.bottom() < tab_center(pane).y);
                } else {
                    let scroll = &pane.tab_ui.scroll;
                    let second = scroll.bounds_for_item(1).unwrap() + scroll.offset();
                    assert_eq!(line.size.width, px(2.));
                    assert!(line.left() > second.center().x);
                }
            })
            .unwrap();
    }
    AnyWindowHandle::from(source)
        .update(cx, |_, window, cx| {
            if cancel {
                window.dispatch_event(
                    PlatformInput::KeyDown(gpui::KeyDownEvent {
                        keystroke: gpui::Keystroke::parse("escape").unwrap(),
                        is_held: false,
                        prefer_character_input: false,
                    }),
                    cx,
                );
                assert!(!cx.has_active_drag());
            }
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    position: end,
                    button,
                    modifiers,
                    click_count: 1,
                }),
                cx,
            );
            assert!(!cx.has_active_drag());
        })
        .unwrap();
    if let Some((target, _)) = preview {
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        target
            .read_with(cx, |root, cx| {
                assert!(root.tab_ui.guide.is_none());
                assert!(
                    root.layout
                        .right
                        .as_ref()
                        .unwrap()
                        .read(cx)
                        .tab_ui
                        .guide
                        .is_none()
                );
            })
            .unwrap();
    }
}

async fn send(
    source: WindowHandle<Explorer>,
    at: POINT,
    target: Option<WindowHandle<Explorer>>,
    cx: &mut AsyncApp,
) {
    let preview = target.map(|t| (t, true));
    gesture(source, false, at, true, preview, cx).await;
    cx.background_executor()
        .timer(Duration::from_millis(120))
        .await;
    source
        .read_with(cx, |pane, _| {
            assert_eq!(pane.tab().id, 1);
            assert!(!pane.remote.sending());
        })
        .unwrap();
    gesture(source, false, at, false, preview, cx).await;
    for _ in 0..100 {
        if !source
            .read_with(cx, |root, _| root.remote.sending())
            .unwrap()
        {
            break;
        }
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
    }
    source
        .read_with(cx, |pane, _| {
            assert_eq!(pane.pages.len(), 1);
            assert_ne!(
                pane.tab().id,
                1,
                "元タブが閉じていません。通知 {:?}",
                pane.remote.status()
            );
            assert!(pane.tab().history.is_home());
        })
        .unwrap();
    source.update(cx, |_, w, _| w.remove_window()).unwrap();
}

async fn move_between_panes(target: WindowHandle<Explorer>, cx: &mut AsyncApp) {
    target
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(150))
        .await;
    // 同じ番号のタブが左右にある状態から往復する。
    for from_right in [false, true] {
        let at = destination(target, !from_right, cx);
        gesture(
            target,
            from_right,
            at,
            false,
            Some((target, !from_right)),
            cx,
        )
        .await;
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        target
            .read_with(cx, |root, cx| {
                let right = root.layout.right.as_ref().unwrap().read(cx);
                assert_eq!(root.layout.right_active, !from_right);
                let counts = (root.pages.len(), right.pages.len());
                assert_eq!(counts, if from_right { (2, 2) } else { (1, 3) });
                let dest = if from_right { root } else { right };
                assert_eq!(dest.active, 0);
                assert!(dest.tab().show_hidden);
                assert_eq!(dest.tab().selection_count(), 2);
            })
            .unwrap();
    }
}

async fn horizontal_reorder(target: WindowHandle<Explorer>, cx: &mut AsyncApp) {
    target
        .update(cx, |root, _, cx| {
            root.vertical = false;
            cx.notify();
        })
        .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(180))
        .await;
    // 同じペインの 1 枚目を 2 枚目の後ろへ。繰り返すと元の順序に戻る。
    for expected in [1, 0] {
        let at = target
            .update(cx, |root, window, _| {
                let scroll = &root.tab_ui.scroll;
                let second = scroll.bounds_for_item(1).unwrap() + scroll.offset();
                screen_point(window, second.intersect(&root.tab_strip()).center())
                    .unwrap()
                    .1
            })
            .unwrap();
        gesture(target, false, at, false, Some((target, false)), cx).await;
        target
            .read_with(cx, |root, _| {
                assert_eq!(root.pages.len(), 2);
                assert_eq!(root.active, expected);
                assert_eq!(root.tab().selection_count(), 2);
            })
            .unwrap();
    }
}

async fn detach(target: WindowHandle<Explorer>, cx: &mut AsyncApp) {
    let at = target
        .update(cx, |root, w, _| {
            let mut at = physical(
                point(w.viewport_size().width + px(45.), px(70.)),
                w.scale_factor(),
            );
            assert!(unsafe { ClientToScreen(root.remote.hwnd().unwrap(), &mut at) }.as_bool());
            at
        })
        .unwrap();
    gesture(target, false, at, true, None, cx).await;
    cx.background_executor()
        .timer(Duration::from_millis(150))
        .await;
    assert_eq!(cx.update(|cx| cx.windows().len()), 1);
    gesture(target, false, at, false, None, cx).await;
    for _ in 0..60 {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        if target
            .read_with(cx, |root, _| root.pages.len() == 1)
            .unwrap()
        {
            break;
        }
    }
    let child = cx.update(|cx| {
        let windows = cx.windows();
        assert_eq!(windows.len(), 2);
        windows
            .into_iter()
            .find(|w| *w != target.into())
            .unwrap()
            .downcast::<Explorer>()
            .unwrap()
    });
    target
        .read_with(cx, |root, cx| {
            assert_eq!(root.pages.len(), 1);
            assert!(!root.tab().show_hidden);
            let detached = child.read(cx).unwrap();
            assert_eq!(detached.pages.len(), 1);
            assert!(detached.tab().show_hidden);
            assert!(detached.tab().selected(0) && detached.tab().selected(2));
            assert_eq!(detached.workspace.entity_id(), root.workspace.entity_id());
        })
        .unwrap();
    child.update(cx, |_, w, _| w.remove_window()).unwrap();
}

async fn run(cx: &mut AsyncApp) {
    let workspace = cx.new(|_| Workspace::default());
    if let Ok(value) = std::env::var(CHILD) {
        let [x, y]: [i32; 2] = serde_json::from_str(&value).unwrap();
        let source = open(cx, workspace, false).await;
        send(source, POINT { x, y }, None, cx).await;
        return;
    }
    let target = open(cx, workspace.clone(), true).await;
    let files = tempfile::tempdir().unwrap();
    for i in 1..=3 {
        std::fs::write(files.path().join(format!("{i}資料😀.txt")), []).unwrap();
    }
    for right in [true, false] {
        let at = destination(target, right, cx);
        if right {
            let source = open(cx, workspace.clone(), false).await;
            send(source, at, Some(target), cx).await;
        } else {
            // 同じテストバイナリの独立した GPUI から、非アクティブな左側へ送る。
            let folder = files.path().to_owned();
            let status = cx.background_executor().spawn(async move {
                Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--ignored",
                        "--exact",
                        concat!(module_path!(), "::drag_between_windows")
                            .split_once("::")
                            .unwrap()
                            .1,
                        "--nocapture",
                    ])
                    .env(CHILD, format!("[{},{}]", at.x, at.y))
                    .env(FILES, folder)
                    .status()
            });
            let mut previewed = false;
            for _ in 0..150 {
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
                if target
                    .read_with(cx, |root, _| root.tab_ui.guide.is_some())
                    .unwrap()
                {
                    previewed = true;
                    break;
                }
            }
            assert!(status.await.unwrap().success());
            assert!(previewed, "別プロセスからの挿入線を確認できませんでした");
        }
        target
            .read_with(cx, |root, cx| {
                assert_eq!(root.layout.right_active, right);
                let pane = if right {
                    root.layout.right.as_ref().unwrap().read(cx)
                } else {
                    root
                };
                assert_eq!(pane.pages.len(), 2);
                assert_eq!(pane.active, 0);
                assert!(pane.tab().show_hidden);
                assert!(!pane.pages[1].tab.show_hidden);
                assert!(pane.tab_ui.guide.is_none());
                if !right {
                    assert_eq!(pane.tab().selection_count(), 2);
                    assert!(pane.tab().selected(0) && pane.tab().selected(2));
                    assert_eq!(pane.tab().entry(2).unwrap().name, "3資料😀.txt");
                }
            })
            .unwrap();
    }
    move_between_panes(target, cx).await;
    horizontal_reorder(target, cx).await;
    detach(target, cx).await;
    target.update(cx, |_, w, _| w.remove_window()).unwrap();
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn drag_between_windows() {
    let finished = Rc::new(Cell::new(false));
    let done = finished.clone();
    let platform = gpui_platform_windows::WindowsPlatform::new(false).unwrap();
    // 最後の窓を閉じた時点でループが終わると、終了確認を実行できない。
    Application::with_platform(Rc::new(platform))
        .with_quit_mode(gpui::QuitMode::Explicit)
        .run(move |cx| {
            // 受領通知が欠けた場合もテスト用ウィンドウを残さない。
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
