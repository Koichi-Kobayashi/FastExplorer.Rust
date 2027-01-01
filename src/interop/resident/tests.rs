//! テストごとに専用の設定パスを使い、通常の待機プロセスには通知しない。
use super::*;
use std::thread;
use windows::Win32::Foundation::WAIT_TIMEOUT;

// Windows の Mutex は同一スレッドでの再取得を許すので、別の所有者は別スレッドで模擬。
fn contender(scope: &str) -> io::Result<()> {
    thread::scope(|s| s.spawn(|| Lease::claim_in(scope).map(drop)).join().unwrap())
}

#[test]
fn standby_lease_excludes_only_its_profile_and_can_be_reacquired_after_release() -> io::Result<()> {
    let profile = tempfile::tempdir()?;
    let a = scope_in(&profile.path().join("First"))?;
    let alias = scope_in(&profile.path().join("FIRST"))?;
    let b = scope_in(&profile.path().join("別窓"))?;
    assert_eq!(a, alias);
    assert_ne!(a, b);
    let owner = Lease::claim_in(&a)?;
    assert_eq!(
        contender(&alias).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
    contender(&b)?;
    assert!(!owner.requested());
    drop(owner);
    contender(&alias)?;
    Ok(())
}

#[test]
fn standby_ready_targets_only_the_other_implementation_and_resets_after_each_request()
-> io::Result<()> {
    let profile = tempfile::tempdir()?;
    let a = scope_in(&profile.path().join("A"))?;
    let b = scope_in(&profile.path().join("B"))?;
    let owner = Lease::claim_in(&a)?;
    let other = Lease::claim_in(&b)?;
    // WPF 側が未起動なら Rust 自身には返ってこない。
    ready_in(&a)?;
    assert!(!owner.requested());
    let rust = HSTRING::from(format!("{a}.Retire.Rust"));
    let event =
        unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &rust) }.map_err(io::Error::other)?;
    let signal = unsafe { OwnedHandle::from_raw_handle(event.0) };
    for _ in 0..2 {
        unsafe { SetEvent(event) }.map_err(io::Error::other)?;
        assert!(owner.requested());
        assert!(!owner.requested() && !other.requested());
    }
    drop(signal);
    drop(owner);
    assert!(unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &rust) }.is_err());
    let peer = HSTRING::from(format!("{a}.Retire.WPF"));
    let event = unsafe { CreateEventW(None, false, false, &peer) }.map_err(io::Error::other)?;
    let _peer = unsafe { OwnedHandle::from_raw_handle(event.0) };
    ready_in(&b)?;
    assert_eq!(unsafe { WaitForSingleObject(event, 0) }, WAIT_TIMEOUT);
    ready_in(&a)?;
    assert_eq!(unsafe { WaitForSingleObject(event, 0) }, WAIT_OBJECT_0);
    assert_eq!(unsafe { WaitForSingleObject(event, 0) }, WAIT_TIMEOUT);
    assert!(!other.requested());
    Ok(())
}

#[test]
#[ignore = "現行 WPF の StandbyLease と一時プロファイルで待機枠を交代"]
fn hand_over_the_same_profile_to_wpf_and_back_under_contention() -> io::Result<()> {
    use crate::interop::tests::wpf_peer;
    use std::time::{Duration, Instant};

    let profile = tempfile::Builder::new().prefix("待機📁").tempdir()?;
    let scope = scope_in(profile.path())?;
    let owner = Lease::claim_in(&scope)?;
    let other = Lease::claim_in(&scope_in(&profile.path().join("別窓"))?)?;
    std::fs::write(profile.path().join("window_settings.json"), "{}")?;

    // Rust が所有中は WPF が取得できず、WPF の Ready 通知で Rust だけが譲る。
    assert!(wpf_peer(&profile, "deny")?.status()?.success());
    assert!(!owner.requested());
    assert!(wpf_peer(&profile, "ready")?.status()?.success());
    assert!(owner.requested() && !owner.requested());
    drop(owner);

    // 交代後は WPF が所有中。Rust の複数スレッドが同時に取得を試みても譲渡前は取得不可。
    let mut wpf = wpf_peer(&profile, "claim")?.spawn()?;
    let started = Instant::now();
    while !profile.path().join("holding").exists() {
        if wpf.try_wait()?.is_some() || started.elapsed() > Duration::from_secs(8) {
            let _ = wpf.wait();
            return Err(io::Error::other("WPF が待機枠を取得できませんでした"));
        }
        thread::sleep(Duration::from_millis(10));
    }
    thread::scope(|s| {
        for _ in 0..16 {
            s.spawn(|| {
                assert!(
                    matches!(Lease::claim_in(&scope), Err(e) if e.kind() == io::ErrorKind::TimedOut)
                );
            });
        }
    });
    ready_in(&scope)?;
    assert!(wpf.wait()?.success());
    let new_owner = Lease::claim_in(&scope)?;
    assert!(!new_owner.requested() && !other.requested());
    Ok(())
}
