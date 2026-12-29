//! 実際の通知領域が必要なので、通常のテストからは除外する。
//! cargo test --release --test resident -- --ignored
use std::{
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        Graphics::Gdi::*,
        UI::{
            Shell::{
                NIM_DELETE, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
                Shell_NotifyIconGetRect, Shell_NotifyIconW,
            },
            WindowsAndMessaging::*,
        },
    },
    core::BOOL,
};

// ウィンドウの可視状態だけでなく、対象プロセスのアイコンが Shell に存在するか確認する。
fn icon_rect(hwnd: HWND) -> Option<RECT> {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe { Shell_NotifyIconGetRect(&id) }.ok()
}

// テスト用プロセスが作ったポップアップだけを対象にする。デスクトップの画素は読まない。
fn tray_menu(pid: u32) -> Option<HWND> {
    let mut after = None;
    unsafe {
        while let Ok(menu) = FindWindowExW(None, after, windows::core::w!("#32768"), None) {
            let mut owner = 0;
            GetWindowThreadProcessId(menu, Some(&mut owner));
            if owner == pid && IsWindowVisible(menu).as_bool() {
                return Some(menu);
            }
            after = Some(menu);
        }
    }
    None
}

fn check_tray_preview(menu: HWND) {
    // 枠・説明文・コマンドを除いた画像の内側が単色なら、空のフレームを撮っている。
    // テスト対象のメニューだけをメモリ上に描き、色を確認したらその場で解放する。
    unsafe {
        let mut area = RECT::default();
        GetClientRect(menu, &mut area).unwrap();
        let (w, h) = (area.right, area.bottom);
        assert!(w > 0 && h > w * 3 / 4, "プレビューがないメニュー {w}×{h}");
        let source = GetDC(Some(menu));
        assert!(!source.is_invalid());
        let dc = CreateCompatibleDC(Some(source));
        let bitmap = CreateCompatibleBitmap(source, w, h);
        let old = SelectObject(dc, bitmap.into());
        let copied = BitBlt(dc, 0, 0, w, h, Some(source), 0, 0, SRCCOPY);
        ReleaseDC(Some(menu), source);
        let mut colors = std::collections::HashSet::new();
        for y in (h / 3..h * 2 / 3).step_by(3) {
            for x in (w / 6..w * 5 / 6).step_by(3) {
                colors.insert(GetPixel(dc, x, y).0);
            }
        }
        let _ = SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        copied.unwrap();
        assert!(
            colors.len() > 8,
            "縮小画像の中に {} 色しかありません",
            colors.len()
        );
    }
}

struct TestWindow {
    pid: u32,
    hwnd: HWND,
}
unsafe extern "system" fn find(hwnd: HWND, data: LPARAM) -> BOOL {
    // EnumWindows はこのスレッドで同期的に列挙する。自分で起動した子のみが対象。
    let target = unsafe { &mut *(data.0 as *mut TestWindow) };
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == target.pid && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        let mut name = [0; 64];
        let n = unsafe { GetWindowTextW(hwnd, &mut name) } as usize;
        if String::from_utf16_lossy(&name[..n]) == "Fast Explorer" {
            target.hwnd = hwnd;
        }
    }
    true.into()
}

struct TestApp(Child);
impl Drop for TestApp {
    fn drop(&mut self) {
        // テスト失敗時にもテスト専用プロファイルのプロセスを残さない。
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn wait(phase: &str, mut predicate: impl FnMut() -> bool) {
    let start = Instant::now();
    while !predicate() {
        assert!(start.elapsed() < Duration::from_secs(10), "{phase}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn wait_for_window(pid: u32) -> HWND {
    let mut target = TestWindow {
        pid,
        hwnd: HWND::default(),
    };
    wait("デスクトップへの初回表示", || {
        // IsWindowVisible だけでは、描画前に最大化したウィンドウまで表示済みと判定する。
        unsafe {
            EnumWindows(Some(find), LPARAM(&mut target as *mut TestWindow as isize)).unwrap();
            if target.hwnd.is_invalid() {
                return false;
            }
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(
                target.hwnd,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
            .unwrap();
            cloaked == 0
        }
    });
    target.hwnd
}

#[test]
#[ignore = "Windowsデスクトップで通常・最大化の初回表示を確認する"]
fn restored_window_appears_after_first_layout() {
    for (maximized, theme) in [(false, "Dark"), (true, "Light")] {
        let profile = tempfile::tempdir().unwrap();
        let folder = profile.path().join("表示テスト");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("sample.txt"), b"test").unwrap();
        let log = profile.path().join("metrics.csv");
        let session = format!(
            "0 true false\n74 56 983 657 {maximized}\n0\tfalse\t13\t{}\t\n",
            folder.display()
        );
        std::fs::write(profile.path().join("session-v1.txt"), session).unwrap();
        std::fs::write(
            profile.path().join("preferences-v1.txt"),
            format!("hide_windows_history=true\ntheme={theme}\n"),
        )
        .unwrap();
        let mut child = TestApp(
            Command::new(env!("CARGO_BIN_EXE_FastExplorer"))
                .env("FAST_EXPLORER_SETTINGS_DIR", profile.path())
                .env("FAST_EXPLORER_METRICS", &log)
                .env("FAST_EXPLORER_BENCHMARK", "startup")
                .spawn()
                .unwrap(),
        );
        let hwnd = wait_for_window(child.0.id());
        assert_eq!(unsafe { IsZoomed(hwnd) }.as_bool(), maximized);
        let events = std::fs::read_to_string(&log).unwrap();
        assert!(
            events.lines().any(|line| line.starts_with("first_layout,")),
            "{events}"
        );
        wait("計測用ウィンドウの終了", || {
            child.0.try_wait().unwrap().is_some()
        });
        assert!(child.0.wait().unwrap().success());
        let events = std::fs::read_to_string(&log).unwrap();
        assert_eq!(
            events
                .lines()
                .filter(|line| line.starts_with("reveal,"))
                .count(),
            1
        );
    }
}

#[test]
#[ignore = "scripts/Test-Interop.ps1 の C# テストプログラムと Windows デスクトップが必要"]
fn only_hidden_owner_yields_to_wpf() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path();
    std::fs::write(profile.join(".interop-test"), "standby").unwrap();
    std::fs::write(
        profile.join("window_settings.json"),
        r#"{"KeepRunningInBackground":true,"TabPaths":[""]}"#,
    )
    .unwrap();
    let start = || {
        TestApp(
            Command::new(env!("CARGO_BIN_EXE_FastExplorer"))
                .env("FAST_EXPLORER_SETTINGS_DIR", profile)
                .env_remove("FAST_EXPLORER_METRICS")
                .env_remove("FAST_EXPLORER_BENCHMARK")
                .args([
                    "--fast-launch-v1",
                    "Rust",
                    "1234567890abcdef1234567890abcdef",
                    "NewWindow",
                ])
                .spawn()
                .unwrap(),
        )
    };
    let notify = || {
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/wpf-interop");
        let r = Command::new("dotnet")
            .current_dir(out)
            .env("FAST_EXPLORER_SETTINGS_DIR", profile)
            .args([
                "exec",
                "--runtimeconfig",
                "FastExplorer.runtimeconfig.json",
                "--depsfile",
                "FastExplorer.deps.json",
                "Peer.dll",
                "ready",
            ])
            .status()
            .unwrap();
        assert!(r.success());
    };
    let mut first = start();
    let a = wait_for_window(first.0.id());
    let mut second = start();
    let b = wait_for_window(second.0.id());
    assert_ne!(a, b);
    let close = |hwnd| unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
    close(a);
    wait("最初のウィンドウだけ待機", || {
        !unsafe { IsWindowVisible(a) }.as_bool()
    });
    notify();
    wait("WPF 起動成功後に待機を解除して終了", || {
        first.0.try_wait().unwrap().is_some()
    });
    assert!(first.0.wait().unwrap().success());
    assert!(unsafe { IsWindowVisible(b) }.as_bool());
    close(b);
    wait("次のウィンドウが待機", || {
        !unsafe { IsWindowVisible(b) }.as_bool()
    });
    notify();
    wait("引き継いだ待機枠を返却", || {
        second.0.try_wait().unwrap().is_some()
    });
    assert!(second.0.wait().unwrap().success());
}

#[test]
#[ignore = "Windowsデスクトップにテスト用のRust版を起動する"]
fn close_restore_and_exit() {
    // 起動引数付きの独立したウィンドウで検証する。
    let profile = tempfile::tempdir().unwrap();
    std::fs::write(profile.path().join("preferences-v1.txt"), "resident=true\n").unwrap();
    let mut child = TestApp(
        Command::new(env!("CARGO_BIN_EXE_FastExplorer"))
            .env("FAST_EXPLORER_SETTINGS_DIR", profile.path())
            .env_remove("FAST_EXPLORER_METRICS")
            .arg(profile.path())
            .spawn()
            .unwrap(),
    );
    let hwnd = wait_for_window(child.0.id());
    let post = |msg, lp| unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(lp)).unwrap() };
    let visible = || unsafe { IsWindowVisible(hwnd) }.as_bool();
    std::thread::sleep(Duration::from_secs(1));
    for i in 0..5 {
        post(WM_CLOSE, 0);
        wait("待機", || !visible());
        wait("通知アイコンの登録", || icon_rect(hwnd).is_some());
        std::thread::sleep(Duration::from_millis(250));
        assert!(child.0.try_wait().unwrap().is_none() && !visible());
        match i {
            // Windowsの通知領域が発行するメッセージをテスト対象にだけ送る。
            0 => {
                post(WM_DISPLAYCHANGE, 0);
                std::thread::sleep(Duration::from_millis(750));
                assert!(!visible() && icon_rect(hwnd).is_some());
                post(WM_APP + 0x4fe, (1 << 16) | NIN_SELECT as isize);
            }
            1 => {
                // Explorer を終了せず、テスト用の登録だけを消して再起動通知を再現する。
                let data = NOTIFYICONDATAW {
                    cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: 1,
                    ..Default::default()
                };
                assert!(unsafe { Shell_NotifyIconW(NIM_DELETE, &data) }.as_bool());
                wait("テスト用の登録を削除", || {
                    icon_rect(hwnd).is_none()
                });
                let restart =
                    unsafe { RegisterWindowMessageW(windows::core::w!("TaskbarCreated")) };
                assert_ne!(restart, 0);
                post(restart, 0);
                wait("通知アイコンの再登録", || {
                    icon_rect(hwnd).is_some()
                });
                assert!(!visible(), "再登録で本体を表示しない");
                post(WM_APP + 0x4fe, (1 << 16) | NIN_SELECT as isize);
            }
            2 | 3 => {
                let path = profile.path().join("再表示😀");
                if i == 3 {
                    std::fs::create_dir(&path).unwrap();
                }
                let mut next = TestApp(
                    Command::new(env!("CARGO_BIN_EXE_FastExplorer"))
                        .env("FAST_EXPLORER_SETTINGS_DIR", profile.path())
                        .env_remove("FAST_EXPLORER_METRICS")
                        .env_remove("FAST_EXPLORER_BENCHMARK")
                        .args((i == 3).then_some(path))
                        .spawn()
                        .unwrap(),
                );
                wait(
                    "通常起動を待機中のウィンドウへ引き継ぐ",
                    || next.0.try_wait().unwrap().is_some(),
                );
                assert!(next.0.wait().unwrap().success());
            }
            _ => break,
        }
        wait("同じウィンドウの復帰", visible);
        wait("復帰時の通知アイコンの削除", || {
            icon_rect(hwnd).is_none()
        });
        std::thread::sleep(Duration::from_millis(300));
    }
    post(WM_APP + 0x4fe, (1 << 16) | WM_CONTEXTMENU as isize);
    let mut menu = None;
    wait("トレイの右クリックメニュー", || {
        menu = tray_menu(child.0.id());
        menu.is_some()
    });
    assert!(!visible());
    std::thread::sleep(Duration::from_millis(500));
    check_tray_preview(menu.unwrap());
    post(WM_CANCELMODE, 0);
    wait("メニューを閉じる", || {
        tray_menu(child.0.id()).is_none()
    });
    post(WM_CLOSE, 0);
    let start = Instant::now();
    while child.0.try_wait().unwrap().is_none() {
        assert!(!visible(), "完全終了時に本体が再表示されました");
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "待機状態からの完全終了"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(child.0.wait().unwrap().success());
    wait("完全終了時の通知アイコンの削除", || {
        icon_rect(hwnd).is_none()
    });
}
