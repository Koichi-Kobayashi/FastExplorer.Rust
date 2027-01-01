//! 実デスクトップ上に専用プロファイルで起動した子だけを確認する。
//! cargo test --release --test window_lifecycle -- --ignored --test-threads=1
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, IsZoomed,
            PostMessageW, WM_CLOSE,
        },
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

fn wait_for_window(pid: u32) -> HWND {
    let mut target = TestWindow {
        pid,
        hwnd: HWND::default(),
    };
    wait("デスクトップへの初回表示", || {
        target.hwnd = HWND::default();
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

impl TestApp {
    fn open(profile: &Path, args: &[&str]) -> (Self, HWND) {
        let app = Self(
            Command::new(env!("CARGO_BIN_EXE_FastExplorer"))
                .env("FAST_EXPLORER_SETTINGS_DIR", profile)
                .env_remove("FAST_EXPLORER_METRICS")
                .env_remove("FAST_EXPLORER_BENCHMARK")
                .args(args)
                .spawn()
                .unwrap(),
        );
        let hwnd = wait_for_window(app.0.id());
        (app, hwnd)
    }

    fn assert_visible(&mut self, hwnd: HWND) {
        assert!(self.0.try_wait().unwrap().is_none());
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        assert_eq!(pid, self.0.id());
        assert!(unsafe { IsWindowVisible(hwnd) }.as_bool());
    }

    fn close(mut self, hwnd: HWND) {
        self.assert_visible(hwnd);
        unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
        // 非表示になっただけでは合格にしない。保存を終えて正常終了するまで待つ。
        wait(
            "ウィンドウを閉じた後のプロセス終了",
            || self.0.try_wait().unwrap().is_some(),
        );
        assert!(self.0.wait().unwrap().success());
    }
}

#[test]
#[ignore = "Windowsデスクトップで旧設定の保持と通常終了を確認する"]
fn close_exits_and_preserves_wpf_background_preference() {
    for enabled in [Some(true), Some(false), None] {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("日本語📁");
        fs::create_dir(&folder).unwrap();
        let path = root.path().join("window_settings.json");
        let mut initial = json!({"TabPaths":[folder], "TabLocks":[true]});
        if let Some(value) = enabled {
            initial["KeepRunningInBackground"] = json!(value);
        }
        fs::write(&path, initial.to_string()).unwrap();
        // 古い Rust 専用設定にも true が残っている場合を含む。
        fs::write(root.path().join("preferences-v1.txt"), "resident=true\n").unwrap();
        for _ in 0..2 {
            let (app, hwnd) = TestApp::open(root.path(), &[]);
            app.close(hwnd);
            let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(
                saved.get("KeepRunningInBackground"),
                initial.get("KeepRunningInBackground")
            );
            assert_eq!(saved["TabPaths"], initial["TabPaths"]);
            assert_eq!(saved["TabLocks"], initial["TabLocks"]);
            // 読んだだけで終わらず、終了時に配置も書き込まれたことを確かめる。
            assert!(saved["Width"].is_number() && saved["Height"].is_number());
        }
    }
}

#[test]
#[ignore = "Windowsデスクトップで多重起動と個別の終了を確認する"]
fn normal_and_explicit_launches_open_and_close_independently() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("試験用");
    fs::create_dir(&folder).unwrap();
    let path = root.path().join("window_settings.json");
    fs::write(
        &path,
        json!({"KeepRunningInBackground":true, "TabPaths":[folder]}).to_string(),
    )
    .unwrap();
    let (first, a) = TestApp::open(root.path(), &[]);
    let (mut second, b) = TestApp::open(root.path(), &[]);
    assert_ne!(first.0.id(), second.0.id());
    assert_ne!(a, b);
    first.close(a);
    second.assert_visible(b);

    let (third, c) = TestApp::open(
        root.path(),
        &[
            "--fast-launch-v1",
            "Rust",
            "1234567890abcdef1234567890abcdef",
            "NewWindow",
        ],
    );
    assert_ne!(second.0.id(), third.0.id());
    assert_ne!(b, c);
    third.close(c);
    second.close(b);
    let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["KeepRunningInBackground"], true);
    assert_eq!(saved["TabPaths"], json!([folder]));
}
