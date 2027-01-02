//! Windows の実ウィンドウに描画したタブを使う手動実行用の結合テスト。
//! 入力はテスト用 GPUI インスタンスにだけ渡す。OS のマウスや利用者の設定は操作しない。
use super::*;
use crate::gui::{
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
                let mut saved = Saved::new(Default::default());
                // ホーム同士でも移動したタブを識別できるようにする。
                saved.pages[0].tab.show_hidden = !target;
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

fn gesture(source: WindowHandle<Explorer>, mut at: POINT, cancel: bool, cx: &mut AsyncApp) {
    let (start, hwnd) = source
        .read_with(cx, |pane, _| {
            (tab_center(pane), pane.remote.hwnd().unwrap())
        })
        .unwrap();
    assert!(unsafe { ScreenToClient(hwnd, &mut at) }.as_bool());
    // 借用中の Explorer にイベントが再入しないよう、窓だけを借りて入力する。
    AnyWindowHandle::from(source)
        .update(cx, |_, window, cx| {
            let end = logical(at, unsafe { GetDpiForWindow(hwnd) }).unwrap();
            let button = MouseButton::Left;
            let modifiers = Default::default();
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
}

async fn send(source: WindowHandle<Explorer>, at: POINT, cx: &mut AsyncApp) {
    gesture(source, at, true, cx);
    cx.background_executor()
        .timer(Duration::from_millis(120))
        .await;
    source
        .read_with(cx, |pane, _| {
            assert_eq!(pane.tab().id, 1);
            assert!(!pane.remote.sending());
        })
        .unwrap();
    gesture(source, at, false, cx);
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

async fn run(cx: &mut AsyncApp) {
    let workspace = cx.new(|_| Workspace::default());
    if let Ok(value) = std::env::var(CHILD) {
        let [x, y]: [i32; 2] = serde_json::from_str(&value).unwrap();
        let source = open(cx, workspace, false).await;
        send(source, POINT { x, y }, cx).await;
        return;
    }
    let target = open(cx, workspace.clone(), true).await;
    for right in [true, false] {
        let at = destination(target, right, cx);
        if right {
            let source = open(cx, workspace.clone(), false).await;
            send(source, at, cx).await;
        } else {
            // 同じテストバイナリの独立した GPUI から、非アクティブな左側へ送る。
            let status = cx
                .background_executor()
                .spawn(async move {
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
                        .status()
                })
                .await
                .unwrap();
            assert!(status.success());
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
            })
            .unwrap();
    }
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
