//! 実際の通知領域が必要なので、通常のテストからは除外する。
//! cargo test --release --test resident -- --ignored
use std::{
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::{Shell::NIN_SELECT, WindowsAndMessaging::*},
    },
    core::BOOL,
};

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

#[test]
#[ignore = "Windowsデスクトップにテスト用のRust版を起動する"]
fn close_restore_and_exit() {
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
    let mut target = TestWindow {
        pid: child.0.id(),
        hwnd: HWND::default(),
    };
    wait("初回表示", || {
        unsafe {
            EnumWindows(Some(find), LPARAM(&mut target as *mut TestWindow as isize)).unwrap();
        }
        !target.hwnd.is_invalid()
    });
    let hwnd = target.hwnd;
    let post = |msg, lp| unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(lp)).unwrap() };
    let visible = || unsafe { IsWindowVisible(hwnd) }.as_bool();
    std::thread::sleep(Duration::from_secs(1));
    for i in 0..4 {
        post(WM_CLOSE, 0);
        wait("待機", || !visible());
        std::thread::sleep(Duration::from_millis(250));
        assert!(child.0.try_wait().unwrap().is_none() && !visible());
        match i {
            // Windowsの通知領域が発行するメッセージをテスト対象にだけ送る。
            0 => post(WM_APP + 0x4fe, (1 << 16) | NIN_SELECT as isize),
            1 => post(
                unsafe { RegisterWindowMessageW(windows::core::w!("TaskbarCreated")) },
                0,
            ),
            2 => {
                let mut next = TestApp(
                    Command::new(env!("CARGO_BIN_EXE_FastExplorer"))
                        .env("FAST_EXPLORER_SETTINGS_DIR", profile.path())
                        .env_remove("FAST_EXPLORER_METRICS")
                        .env_remove("FAST_EXPLORER_BENCHMARK")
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
        std::thread::sleep(Duration::from_millis(300));
    }
    post(WM_CLOSE, 0);
    wait("待機状態からの完全終了", || {
        child.0.try_wait().unwrap().is_some()
    });
    assert!(child.0.wait().unwrap().success());
}
