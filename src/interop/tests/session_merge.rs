use super::*;

fn open(root: &Path) -> io::Result<(Shared, Session)> {
    let mut shared = Shared::open(root.to_owned());
    let s = shared.restore(&root.join("session-v1.txt"))?.unwrap();
    assert!(shared.session_warning.is_none());
    Ok((shared, s))
}

#[test]
fn placement_and_tabs_survive_in_either_save_order() -> io::Result<()> {
    for placement_first in [true, false] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let path = root.join("window_settings.json");
        let local = root.join("session-v1.txt");
        // 配列の一部を省略した旧形式。幅だけを変えた窓はタブ配列を補完しない。
        fs::write(
            &path,
            json!({
                "Width":900, "TabPaths":[r"C:\元"],
                "TabGroups":[{"Id":"G","Header":"作業","Extra":{"keep":1}}],
                "TabGroupIds":["G"], "FutureTabPaths":["初期値"]
            })
            .to_string(),
        )?;
        let (mut a, mut first) = open(root)?;
        let (mut b, mut second) = open(root)?;
        first.window.as_mut().unwrap().bounds[2] += 200;
        first.vertical = true;
        second.tabs[0].path = r"C:\変更".into();
        second.pane = false;
        file::update(&path, json!({}), |data| {
            data["FutureTabPaths"] = json!(["別の窓で保存"]);
            Ok(())
        })?;
        if placement_first {
            a.persist_session(&first, &local)?;
            assert!(a.data.get("TabLocks").is_none());
            b.persist_session(&second, &local)?;
        } else {
            b.persist_session(&second, &local)?;
            let saved = fs::read(&local)?;
            a.persist_session(&first, &local)?;
            assert_eq!(fs::read(&local)?, saved);
        }
        let (latest, restored) = open(root)?;
        assert_eq!(restored.window, first.window);
        assert_eq!(restored.tabs[0].path, Path::new(r"C:\変更"));
        assert!(restored.vertical && !restored.pane);
        assert_eq!(latest.data["FutureTabPaths"], json!(["別の窓で保存"]));
        assert_eq!(latest.data["TabGroups"][0]["Extra"]["keep"], 1);
        assert_eq!(latest.data["TabGroupIds"], json!(["G"]));
    }
    Ok(())
}

#[test]
fn stale_split_keeps_the_newer_arrays_and_still_saves_placement() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    fs::write(&path, json!({"Width":900,"TabPaths":[""]}).to_string())?;
    let (mut a, mut next) = open(root)?;
    let (mut b, mut stale) = open(root)?;
    next.tabs[0].locked = true;
    next.split = Some(crate::session::Split {
        visible: true,
        right_active: true,
        ratio: 600,
        right: Box::new(Session::parse("0 true false\n-\n0\tfalse\t13\t\t\n")?),
    });
    a.persist_session(&next, &local)?;
    let saved = fs::read(&local)?;
    stale.tabs[0].path = r"C:\古い".into();
    stale.window.as_mut().unwrap().bounds[2] += 150;
    for _ in 0..2 {
        assert!(b.persist_session(&stale, &local).is_err());
        let (latest, restored) = open(root)?;
        assert_eq!(restored.window, stale.window);
        assert!(restored.split.unwrap().visible);
        assert_eq!(latest.data["TabPaths"], json!([""]));
        assert_eq!(latest.data["LeftPaneTabLocks"], json!([true]));
        assert_eq!(latest.data["RightPaneTabPaths"], json!([""]));
        assert_eq!(fs::read(&local)?, saved);
    }
    Ok(())
}
