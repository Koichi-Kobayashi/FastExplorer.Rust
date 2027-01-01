//! テストごとに専用の設定パスを使い、普段の WPF 待機プロセスには通知しない。
use super::*;
use std::thread;
use windows::Win32::{
    Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{CreateEventW, WaitForSingleObject},
};

#[test]
fn launch_scope_identifies_the_profile_by_path() -> io::Result<()> {
    let profile = tempfile::tempdir()?;
    let a = scope_in(&profile.path().join("First"))?;
    let alias = scope_in(&profile.path().join("FIRST"))?;
    let b = scope_in(&profile.path().join("別窓"))?;
    assert_eq!(a, alias);
    assert_ne!(a, b);
    Ok(())
}

#[test]
fn notify_only_the_matching_wpf_profile_after_a_successful_launch() -> io::Result<()> {
    let profile = tempfile::tempdir()?;
    let a = scope_in(&profile.path().join("A"))?;
    let b = scope_in(&profile.path().join("B"))?;
    ready_in(&a)?; // WPF が待機していなくてもエラーにならない。
    let peer = HSTRING::from(format!("{a}.Retire.WPF"));
    let event = unsafe { CreateEventW(None, false, false, &peer) }.map_err(io::Error::other)?;
    let _peer = unsafe { OwnedHandle::from_raw_handle(event.0) };
    ready_in(&b)?;
    assert_eq!(unsafe { WaitForSingleObject(event, 0) }, WAIT_TIMEOUT);
    ready_in(&a)?;
    assert_eq!(unsafe { WaitForSingleObject(event, 0) }, WAIT_OBJECT_0);
    assert_eq!(unsafe { WaitForSingleObject(event, 0) }, WAIT_TIMEOUT);
    Ok(())
}

#[test]
#[ignore = "現行 WPF の待機枠に初回描画を通知する"]
fn wpf_retires_only_after_the_matching_rust_launch() -> io::Result<()> {
    use crate::interop::tests::wpf_peer;
    use std::time::{Duration, Instant};

    let profile = tempfile::Builder::new().prefix("待機📁").tempdir()?;
    let scope = scope_in(profile.path())?;
    let other = scope_in(&profile.path().join("別窓"))?;
    std::fs::write(profile.path().join("window_settings.json"), "{}")?;
    let mut wpf = wpf_peer(&profile, "claim")?.spawn()?;
    let started = Instant::now();
    while !profile.path().join("holding").exists() {
        if wpf.try_wait()?.is_some() || started.elapsed() > Duration::from_secs(8) {
            let status = wpf.wait()?;
            return Err(io::Error::other(format!(
                "WPF claim: 待機枠の取得を確認できませんでした ({status})"
            )));
        }
        thread::sleep(Duration::from_millis(10));
    }
    ready_in(&other)?;
    let denied = wpf_peer(&profile, "deny")?.status()?;
    assert!(denied.success(), "WPF deny: {denied}");
    assert!(wpf.try_wait()?.is_none());
    ready_in(&scope)?;
    let status = wpf.wait()?;
    assert!(status.success(), "WPF claim: {status}");
    Ok(())
}
