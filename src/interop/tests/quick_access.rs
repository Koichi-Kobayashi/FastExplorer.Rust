use super::*;
use crate::preferences::RecentFolderLimit;

#[test]
fn home_limit_uses_shared_settings_and_preserves_other_changes() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let legacy = tmp.path().join("preferences-v1.txt");
    fs::write(&legacy, "recent_folders=9\n")?;
    for (value, expected) in [(json!(-1), 1), (json!(42), 10), (json!("3"), 3)] {
        let original = json!({"QuickAccessRecentFoldersMaxCount":value, "Future":1});
        fs::write(&path, original.to_string())?;
        let mut shared = Shared::open(tmp.path().into());
        let (mut prefs, design) = shared.preferences(&legacy)?;
        assert_eq!(prefs.recent_folders.get(), expected);
        shared.save_preferences(&prefs, &design)?;
        assert_eq!(file::read(&path, json!({}))?, original);

        let mut updated = original;
        updated["Future"] = json!(2);
        fs::write(&path, updated.to_string())?;
        prefs.recent_folders = RecentFolderLimit::new(4);
        shared.save_preferences(&prefs, &design)?;
        updated["QuickAccessRecentFoldersMaxCount"] = json!(4);
        assert_eq!(file::read(&path, json!({}))?, updated);
        assert_eq!(
            Shared::open(tmp.path().into())
                .preferences(&legacy)?
                .0
                .recent_folders
                .get(),
            4
        );
    }
    Ok(())
}

#[test]
fn first_visit_preserves_the_order_of_legacy_folders() -> io::Result<()> {
    for usages in [Value::Null, json!([])] {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("window_settings.json");
        let legacy = tmp.path().join("library-v1.txt");
        let original = json!({
            "QuickAccessFolderUsages":usages,
            "QuickAccessRecentFolderPaths":[r"C:\新しい",r"C:\Beta\",r"c:\beta",r"C:\古い"],
            "QuickAccessRecentFoldersMaxCount":4
        });
        fs::write(&path, original.to_string())?;
        let mut shared = Shared::open(tmp.path().into());
        assert_eq!(shared.library(Library::default())?.folders.len(), 3);
        assert_eq!(file::read(&path, json!({}))?, original);
        let list = shared.save_library(&legacy, Edit::Folder(r"C:\訪問先".into()))?;
        let expected = [r"C:\訪問先", r"C:\新しい", r"C:\Beta", r"C:\古い"];
        assert_eq!(list.folders, expected.map(PathBuf::from));
        let d = file::read(&path, json!({}))?;
        assert_eq!(d["QuickAccessRecentFolderPaths"], json!(expected));
        for (index, path) in expected.iter().enumerate() {
            let item = &d["QuickAccessFolderUsages"][index];
            assert_eq!(item["Path"], *path);
            assert_eq!(item["AccessCount"], 1);
            if index > 0 {
                assert!(
                    item["LastAccessedUtcTicks"].as_i64()
                        < d["QuickAccessFolderUsages"][index - 1]["LastAccessedUtcTicks"].as_i64()
                );
            }
        }

        let mut reopened = Shared::open(tmp.path().into());
        assert_eq!(reopened.library(Library::default())?.folders, list.folders);
        let updated = reopened.save_library(&legacy, Edit::Folder(r"C:\BETA".into()))?;
        assert_eq!(updated.folders[0], Path::new(r"C:\Beta"));
        assert_eq!(
            reopened.data["QuickAccessFolderUsages"][0]["AccessCount"],
            2
        );
        assert!(
            reopened
                .save_library(&legacy, Edit::ClearRecent)?
                .folders
                .is_empty()
        );
        for field in ["QuickAccessFolderUsages", "QuickAccessRecentFolderPaths"] {
            assert_eq!(reopened.data[field], json!([]));
        }
    }
    Ok(())
}

#[test]
fn usage_order_is_stable_and_the_latest_window_wins_before_incrementing() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let legacy = tmp.path().join("library-v1.txt");
    let mut d = json!({
        "QuickAccessRecentFoldersMaxCount":3,
        "QuickAccessRecentFolderPaths":[r"C:\stale"],
        "QuickAccessFolderUsages":[
            {"Path":r"C:\Z","AccessCount":1,"LastAccessedUtcTicks":42},
            {"Path":r"C:\B","AccessCount":1,"LastAccessedUtcTicks":42},
            {"Path":r"C:\A","AccessCount":1,"LastAccessedUtcTicks":42},
            {"Path":r"C:\X","AccessCount":2,"LastAccessedUtcTicks":5,"Future":42},
            {"Path":r"c:\x","AccessCount":3,"LastAccessedUtcTicks":7}
        ]
    });
    fs::write(&path, d.to_string())?;
    let mut shared = Shared::open(tmp.path().into());
    let list = shared.library(Library::default())?;
    assert_eq!(
        list.folders[..3],
        [r"C:\X", r"C:\A", r"C:\B"].map(PathBuf::from)
    );

    // 別のウィンドウが件数と回数を変更した直後に、こちらでも同じ場所を開く。
    d["QuickAccessRecentFoldersMaxCount"] = json!(2);
    d["QuickAccessFolderUsages"][3]["AccessCount"] = json!(6);
    fs::write(&path, d.to_string())?;
    let list = shared.save_library(&legacy, Edit::Folder(r"C:\x".into()))?;
    assert_eq!(list.folders, [r"C:\X", r"C:\A"].map(PathBuf::from));
    let first = &shared.data["QuickAccessFolderUsages"][0];
    assert_eq!(first["AccessCount"], 10);
    assert_eq!(first["Future"], 42);
    Ok(())
}

#[test]
fn unreadable_usage_is_not_replaced_by_a_single_visit() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let original = json!({
        "QuickAccessFolderUsages":[{"Path":r"C:\A","AccessCount":{"future":1}}],
        "QuickAccessRecentFolderPaths":[r"C:\A"]
    });
    fs::write(&path, original.to_string())?;
    let mut shared = Shared::open(tmp.path().into());
    shared.library(Library::default())?;
    assert!(shared.warnings.iter().any(|w| w.contains("AccessCount")));
    assert!(
        shared
            .save_library(
                &tmp.path().join("library-v1.txt"),
                Edit::Folder(r"C:\B".into())
            )
            .is_err()
    );
    assert_eq!(file::read(&path, json!({}))?, original);
    Ok(())
}
