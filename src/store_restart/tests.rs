use super::*;

fn snapshot() -> Snapshot {
    Snapshot {
        session: Session::parse(concat!(
            "0 false true\n12 34 990 620 true\n",
            "G\t7\t1\t2\t3\ttrue\tグループ\n7:L0\tfalse\t13\t\t資料📁\n",
            "S\ttrue\ttrue\t420\n0 true false\n-\n0\tfalse\t13\t\t画像\n"
        ))
        .unwrap(),
        resident: true,
        primary: false,
    }
}

#[test]
fn reserved_arguments_never_become_folder_requests() {
    let rust = Some(OsStr::new(ARG));
    let id = "abcde0123456789abcdef01234567890";
    let args = [OsString::from(id)];
    for enabled in [true, false] {
        assert!(activation(Some(OsStr::new("--store-restart")), &args, enabled).is_err());
        assert!(activation(rust, &[], enabled).is_err());
        assert!(activation(rust, &[id.into(), "extra".into()], enabled).is_err());
        assert!(activation(rust, &[r"..\window_settings.json".into()], enabled).is_err());
        assert!(
            activation(Some(OsStr::new(r"C:\資料")), &[], enabled)
                .unwrap()
                .is_none()
        );
    }
    assert!(activation(rust, &args, false).is_err());
    assert_eq!(activation(rust, &args, true).unwrap(), Some(id));
}

#[test]
fn independent_windows_roundtrip_both_panes_and_resident_state() {
    let dir = tempfile::tempdir().unwrap();
    let a = Ticket::new(dir.path()).unwrap();
    let b = Ticket::new(dir.path()).unwrap();
    let mut other = snapshot();
    other.session.split = None;
    other.resident = false;
    other.primary = true;
    a.write(&snapshot()).unwrap();
    b.write(&other).unwrap();
    assert_ne!(a.id, b.id);
    assert!(Ticket::lock(dir.path(), &a.id).is_err());
    assert!(b.read().unwrap() == other);
    let id = a.id.clone();
    drop(a);
    let resumed = Ticket::lock(dir.path(), &id).unwrap();
    assert!(resumed.read().unwrap() == snapshot());
}

#[test]
fn previous_ticket_survives_failed_write_and_registration_then_is_consumed_once() {
    let dir = tempfile::tempdir().unwrap();
    let original = Ticket::new(dir.path()).unwrap();
    let id = original.id.clone();
    original.write(&snapshot()).unwrap();
    let mut invalid = snapshot();
    invalid.session.tabs.clear();
    assert!(original.write(&invalid).is_err());
    assert!(original.read().unwrap() == snapshot());
    let mut old = Some(original);
    let new = Ticket::new(dir.path()).unwrap();
    // テストプロセス自身は Windows に登録しない。
    assert!(
        new.publish(&snapshot(), &mut old, |_| Err(
            io::ErrorKind::PermissionDenied.into()
        ))
        .is_err()
    );
    assert!(old.as_ref().unwrap().read().unwrap() == snapshot());
    new.publish(&snapshot(), &mut old, |_| Ok(())).unwrap();
    assert!(old.is_none());
    assert!(Ticket::lock(dir.path(), &id).unwrap().read().is_err());
    assert!(new.read().unwrap() == snapshot());
}

#[test]
fn missing_expired_or_truncated_ticket_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let ticket = Ticket::new(dir.path()).unwrap();
    assert!(ticket.read().is_err());
    ticket.write(&snapshot()).unwrap();
    File::options()
        .write(true)
        .open(&ticket.path)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - LIFETIME - Duration::from_secs(60))
        .unwrap();
    assert!(ticket.read().is_err());
    ticket.write(&snapshot()).unwrap();
    let mut bytes = fs::read(&ticket.path).unwrap();
    bytes.pop();
    fs::write(&ticket.path, bytes).unwrap();
    assert!(ticket.read().is_err());
}

#[test]
fn collection_only_removes_expired_unused_rust_tickets() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path().join("FastExplorer.Rust").join(DIRECTORY);
    fs::create_dir_all(&dir)?;
    let age = |path: &Path| {
        File::options()
            .write(true)
            .open(path)?
            .set_modified(std::time::SystemTime::now() - LIFETIME - Duration::from_secs(60))
    };
    let issue = || -> io::Result<PathBuf> {
        let ticket = Ticket::new(&dir)?;
        ticket.write(&snapshot())?;
        Ok(ticket.path)
    };
    let stale = issue()?;
    age(&stale)?;
    let fresh = issue()?;
    let active = Ticket::new(&dir)?;
    active.write(&snapshot())?;
    age(&active.path)?;
    let corrupt = issue()?;
    fs::write(&corrupt, b"invalid")?;
    age(&corrupt)?;
    let outside = root.path().join(stale.file_name().unwrap());
    let unrelated = dir.join("notes.session");
    let zero = dir.join("00000000000000000000000000000000.session");
    let wpf = stale.with_extension("json");
    let bytes = fs::read(&stale)?;
    for path in [&unrelated, &zero, &outside, &wpf] {
        fs::write(path, &bytes)?;
        age(path)?;
    }
    let linked = issue()?;
    fs::hard_link(&linked, root.path().join("link"))?;
    age(&linked)?;
    let extra = issue()?;
    let mut stream = extra.as_os_str().to_owned();
    stream.push(":extra");
    fs::write(&stream, "追加データ")?;
    age(&extra)?;
    assert!(collect_expired(root.path()).is_err());
    collect_expired(&dir)?;
    assert!(!stale.try_exists()?);
    for path in [
        &fresh,
        &active.path,
        &unrelated,
        &zero,
        &outside,
        &wpf,
        &linked,
        &extra,
    ] {
        assert_eq!(fs::read(path)?, bytes);
    }
    assert_eq!(fs::read(&corrupt)?, b"invalid");
    assert_eq!(fs::read_to_string(stream)?, "追加データ");
    let released = active.path.clone();
    drop(active);
    collect_expired(&dir)?;
    assert!(!released.try_exists()?);
    Ok(())
}

#[test]
fn native_restart_registration_is_patch_only_and_reversible() -> io::Result<()> {
    use std::{os::windows::process::CommandExt, process::Command};
    use windows::Win32::System::{
        Recovery::GetApplicationRestartSettings,
        Threading::{CREATE_NO_WINDOW, GetCurrentProcess},
    };
    // 再起動登録はプロセス単位。並行テストを登録しないよう、この試験だけを
    // 専用の子プロセスで実行する。更新や再起動自体は要求しない。
    const CHILD: &str = "FAST_EXPLORER_TEST_RESTART_REGISTRATION";
    const PASSED: &str = "verified-patch-registration";
    if std::env::var_os(CHILD).is_none() {
        let child = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "store_restart::tests::native_restart_registration_is_patch_only_and_reversible",
                "--nocapture",
            ])
            .creation_flags(CREATE_NO_WINDOW.0)
            .env(CHILD, "1")
            .output()?;
        assert!(
            child.status.success() && String::from_utf8_lossy(&child.stdout).contains(PASSED),
            "{child:?}"
        );
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    let ticket = Ticket::new(dir.path())?;
    ticket.register()?;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    let mut flags = 0;
    let readback = unsafe {
        GetApplicationRestartSettings(
            GetCurrentProcess(),
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut len,
            Some(&mut flags),
        )
    };
    // 読み戻しの検査に失敗しても、自分で追加した登録を先に解除する。
    unsafe { UnregisterApplicationRestart() }.map_err(io::Error::other)?;
    readback.map_err(io::Error::other)?;
    let command = buffer.split(|&v| v == 0).next().unwrap();
    assert_eq!(
        String::from_utf16_lossy(command),
        format!("{ARG} {}", ticket.id)
    );
    assert_eq!(flags, 0x0b);
    println!("{PASSED}");
    Ok(())
}
