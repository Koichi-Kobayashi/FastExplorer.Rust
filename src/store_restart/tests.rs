use super::*;

fn snapshot() -> Snapshot {
    Snapshot {
        session: Session::parse(concat!(
            "0 false true\n12 34 990 620 true\n",
            "G\t7\t1\t2\t3\ttrue\tグループ\n7:L0\tfalse\t13\t\t資料📁\n",
            "S\ttrue\ttrue\t420\n0 true false\n-\n0\tfalse\t13\t\t画像\n"
        ))
        .unwrap(),
        primary: false,
    }
}

fn single_pane() -> Snapshot {
    let mut state = snapshot();
    state.session.split = None;
    state.session.tabs[0].filter = "表示中".into();
    state.primary = true;
    state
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
fn independent_windows_roundtrip_both_panes_and_primary_role() {
    let dir = tempfile::tempdir().unwrap();
    let a = Ticket::new(dir.path()).unwrap();
    let b = Ticket::new(dir.path()).unwrap();
    let other = single_pane();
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
fn legacy_background_ticket_restores_the_session_and_rewrites_only_the_flag() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let ticket = Ticket::new(dir.path())?;
    let mut state = snapshot();
    state.primary = true;
    ticket.write(&state)?;
    let current = fs::read(&ticket.path)?;
    assert_eq!(current[0], 0);

    let mut legacy = current.clone();
    legacy[0] = 1;
    fs::write(&ticket.path, &legacy)?;
    let (send, receive) = mpsc::channel();
    let (mut restart, session) = Restart::from_snapshot(Some(ticket.read()?), send, None);
    restart.checkpoint(session.unwrap(), false);
    let restored = receive.try_recv().unwrap();
    assert!(restored == state);
    ticket.write(&restored)?;
    assert_eq!(fs::read(&ticket.path)?, current);

    // 旧版の 0/1 以外を許容して壊れた券を復元しない。
    legacy[0] = 2;
    fs::write(&ticket.path, legacy)?;
    assert_eq!(
        ticket.read().err().unwrap().kind(),
        io::ErrorKind::InvalidData
    );
    Ok(())
}

#[test]
fn checkpoint_retries_the_latest_state_without_another_frame() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let ticket = Ticket::new(dir.path())?;
    let (send, receive) = mpsc::channel();
    let (report, attempts) = mpsc::channel();
    let worker = thread::spawn(move || {
        let mut attempt = 0;
        ticket.maintain(None, receive, Duration::from_millis(10), |ticket| {
            attempt += 1;
            report.send(ticket.read()?).unwrap();
            if attempt == 2 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(())
        })
    });
    let next = || attempts.recv_timeout(Duration::from_secs(10)).unwrap();
    send.send(single_pane()).unwrap();
    assert!(next() == single_pane());
    send.send(snapshot()).unwrap();
    assert!(next() == snapshot());
    // ここからは UI が停止したまま。登録に失敗した最新の分割状態を再送する。
    assert!(next() == snapshot());
    drop(send);
    let ticket = worker.join().unwrap();
    assert!(ticket.read()? == snapshot());
    Ok(())
}

#[test]
fn processes_resume_two_windows_and_reject_duplicate_activations() -> io::Result<()> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    const CHILD: &str = "FAST_EXPLORER_TEST_RESUME_ID";
    const DUPLICATE: &str = "FAST_EXPLORER_TEST_RESUME_DUPLICATE";
    const OK: &str = "verified-independent-resume";
    const PREFIX: &str = "fe-restart-test-";
    if let Some(id) = std::env::var_os(CHILD) {
        // 子は親が指定した専用の作業フォルダーだけを使う。実際の登録や解除は行わない。
        let dir = std::env::current_dir()?;
        assert!(dir.ends_with(Path::new("FastExplorer.Rust").join(DIRECTORY)));
        assert!(
            dir.ancestors()
                .nth(2)
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(PREFIX)
        );
        let args = [id];
        let id = activation(Some(OsStr::new(ARG)), &args, true)?.unwrap();
        if std::env::var_os(DUPLICATE).is_some() {
            assert!(Ticket::lock(&dir, id).is_err());
        } else {
            let (old, state) = Ticket::resume(&dir, id)?;
            assert!(state == snapshot() || state == single_pane());
            let (send, receive) = mpsc::channel();
            let (mut restart, session) = Restart::from_snapshot(Some(state), send, None);
            restart.checkpoint(session.unwrap(), false);
            drop(restart);
            let mut registered = false;
            let new = Ticket::new(&dir)?.maintain(Some(old), receive, INTERVAL, |_| {
                // 新しい券を書き終え、古い券をまだ保持した状態で親の合図を待つ。
                let mut go = [0];
                io::stdin().lock().read_exact(&mut go)?;
                assert_eq!(go, [1]);
                registered = true;
                Ok(())
            });
            assert!(registered && new.id != id);
        }
        println!("{OK}");
        return Ok(());
    }

    let root = tempfile::Builder::new().prefix(PREFIX).tempdir()?;
    let dir = root.path().join("FastExplorer.Rust").join(DIRECTORY);
    fs::create_dir_all(&dir)?;
    let issue = |state| -> io::Result<String> {
        let ticket = Ticket::new(&dir)?;
        ticket.write(&state)?;
        Ok(ticket.id)
    };
    let ids = [issue(snapshot())?, issue(single_pane())?];
    let command = |id: &str| -> io::Result<Command> {
        let mut child = Command::new(std::env::current_exe()?);
        child.args([
            "--exact",
            "store_restart::tests::processes_resume_two_windows_and_reject_duplicate_activations",
            "--nocapture",
        ])
        .current_dir(&dir)
        .creation_flags(CREATE_NO_WINDOW.0)
        .env(CHILD, id)
        .env_remove(DUPLICATE)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        Ok(child)
    };
    let sessions = || -> io::Result<Vec<PathBuf>> {
        Ok(fs::read_dir(&dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|path| path.extension() == Some(OsStr::new("session")))
            .collect())
    };
    let mut children = Vec::new();
    for id in &ids {
        children.push(command(id)?.stdin(Stdio::piped()).spawn()?);
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while sessions()?.len() < 4 {
        for child in &mut children {
            assert!(child.try_wait()?.is_none(), "再開処理が途中で終了しました");
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    let check = |out: std::process::Output| {
        assert!(
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains(OK),
            "{out:?}"
        );
    };
    for id in &ids {
        check(command(id)?.env(DUPLICATE, "1").output()?);
    }
    for mut child in children {
        child.stdin.take().unwrap().write_all(&[1])?;
        check(child.wait_with_output()?);
    }
    for id in ids {
        assert_eq!(
            Ticket::resume(&dir, &id).err().unwrap().kind(),
            io::ErrorKind::NotFound
        );
    }
    let mut remaining = vec![snapshot(), single_pane()];
    for path in sessions()? {
        let (_, state) = Ticket::resume(&dir, path.file_stem().unwrap().to_str().unwrap())?;
        remaining.remove(remaining.iter().position(|s| s == &state).unwrap());
    }
    assert!(remaining.is_empty());
    Ok(())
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
