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
