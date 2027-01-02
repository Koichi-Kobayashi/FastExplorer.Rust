//! 実際のウィンドウを使い、入力はテスト用 GPUI インスタンスに限定する。
use gpui::{Application, AsyncApp};
use std::{cell::Cell, rc::Rc, time::Duration};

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
