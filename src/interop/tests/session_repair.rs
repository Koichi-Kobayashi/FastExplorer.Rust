use super::*;

fn source() -> Value {
    json!({
        "TabPaths":[r"C:\作業",""], "TabLocks":[true,false], "SelectedTabIndex":1,
        "TabGroupIds":["A","orphan"],
        "TabGroups":[{"Id":"A","Header":"資料","Color":"#112233","Extra":123}],
        "IsSplitPaneEnabled":false, "RightPaneTabPaths":[r"C:\右"],
        "RightPaneTabGroupIds":["other"], "Future":{"Keep":true}
    })
}

#[test]
fn explicit_repair_backs_up_original_bytes_and_clears_only_unknown_memberships() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    let mut expected = source();
    let original = format!("\u{feff}{expected}");
    fs::write(&path, &original)?;
    let mut shared = Shared::open(root.to_owned());
    let mut state = shared.restore(&local)?.unwrap();
    assert!(shared.can_repair_session());
    assert!(shared.save_session(&state).is_err());
    assert_eq!(fs::read_to_string(&path)?, original);
    let backup = shared.repair_session()?;
    assert_eq!(backup.parent(), Some(root));
    assert_eq!(fs::read_to_string(&backup)?, original);
    expected["TabGroupIds"][1] = Value::Null;
    expected["RightPaneTabGroupIds"][0] = Value::Null;
    assert_eq!(file::read(&path, json!({}))?, expected);
    assert!(!shared.can_repair_session() && shared.session_warning.is_none());
    assert!(shared.repair_session().is_err());

    state.tabs[1].path = r"C:\追加".into();
    shared.persist_session(&state, &local)?;
    let mut next = Shared::open(root.to_owned());
    let restored = next.restore(&local)?.unwrap();
    assert!(next.session_warning.is_none());
    assert_eq!(restored.tabs[1].path, Path::new(r"C:\追加"));
    assert!(restored.tabs[0].locked && restored.tabs[0].group.is_some());
    assert!(restored.tabs[1].group.is_none());
    assert!(!restored.split.unwrap().visible);
    assert_eq!(next.data["TabGroups"][0]["Extra"], 123);
    assert_eq!(fs::read_to_string(backup)?, original);
    Ok(())
}

#[test]
fn unsupported_paths_allow_an_explicit_separate_copy_only() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    let original =
        json!({"TabPaths":[r"C:\資料","future:新機能"],"Unknown":7,"SelectedTabIndex":0});
    fs::write(&path, original.to_string())?;
    let mut shared = Shared::open(root.to_owned());
    let state = shared.restore(&local)?.unwrap();
    assert!(shared.session_warning.is_some());
    assert!(!shared.can_repair_session());
    let copy = shared.export_session(&state)?;
    assert_ne!(copy, shared.export_session(&state)?);
    assert_eq!(copy.parent(), Some(root));
    let mut other = Shared::open(copy.clone());
    assert!(other.restore(&copy.join("session-v1.txt"))?.is_some());
    assert_eq!(other.data["TabPaths"][0], r"C:\資料");
    assert!(other.session_warning.is_none());
    assert!(shared.persist_session(&state, &local).is_err());
    assert!(!local.exists());
    assert_eq!(fs::read_to_string(&path)?, original.to_string());
    Ok(())
}

#[test]
fn repair_never_applies_to_a_newer_session_or_hides_another_error() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    for key in ["RightPaneTabPaths", "RightPaneTabGroupIds", "State"] {
        let mut data = source();
        data[key] = json!([42]);
        fs::write(&path, data.to_string())?;
        let mut shared = Shared::open(root.to_owned());
        let restored = shared.restore(&local)?.unwrap();
        assert!(!shared.can_repair_session());
        assert!(shared.repair_session().is_err());
        assert!(shared.save_session(&restored).is_err());
        assert_eq!(file::read(&path, json!({}))?, data);
    }
    let mut data = source();
    fs::write(&path, data.to_string())?;
    let mut shared = Shared::open(root.to_owned());
    shared.restore(&local)?;
    assert!(shared.can_repair_session());
    data["TabGroupIds"][1] = json!("A");
    fs::write(&path, data.to_string())?;
    assert!(shared.repair_session().is_err());
    assert_eq!(file::read(&path, json!({}))?, data);
    assert_eq!(fs::read_dir(root)?.count(), 1);
    Ok(())
}
