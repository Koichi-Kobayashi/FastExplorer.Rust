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
