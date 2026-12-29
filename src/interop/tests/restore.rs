//! Store 版の平行配列を JSON の読み込みから保存・再読込まで通す。
use super::*;
use crate::columns::{Change, Settings, shared::save_layout};
use fast_explorer::entries::Column;
use fast_explorer::navigation::{History, Virtual};

fn split_settings() -> Value {
    json!({
        "Theme":"Dark", "TabDisplayMode":1, "IsSplitPaneEnabled":true,
        "TabPaths":[r"C:\単一"], "SelectedTabIndex":0,
        "LeftPaneTabPaths":[r"C:\請求",r"C:\案件",""],
        "LeftPaneTabLocks":[true,false,false], "LeftPaneTabGroupIds":["A","A",null],
        "LeftPaneTabGroups":[{"Id":"A","Header":"仕事","Color":"#FF123456","IsExpanded":true,"Extra":42}],
        "SelectedLeftPaneTabIndex":1,
        "RightPaneTabPaths":[r"C:\報告",r"C:\保管"],
        "RightPaneTabLocks":[false,true], "RightPaneTabGroupIds":["B",null],
        "RightPaneTabGroups":[{"Id":"B","Header":"資料","Color":"FF112233","IsExpanded":false}],
        "SelectedRightPaneTabIndex":1, "Future":{"keep":true}
    })
}

#[test]
fn orphan_group_keeps_both_panes_and_protects_source() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let mut data = split_settings();
    data["LeftPaneTabGroupIds"][2] = json!("missing");
    let original = format!("\u{feff}{data}");
    fs::write(&path, &original)?;
    let mut shared = Shared::open(tmp.path().into());
    let s = shared.restore(&tmp.path().join("legacy"))?.unwrap();
    assert_eq!((s.tabs.len(), s.active), (3, 1));
    assert!(s.tabs[0].locked && s.groups[&1].expanded);
    assert_eq!(s.tabs[1].group, Some(1));
    assert_eq!(s.tabs[2].group, None);
    let r = s.split.as_ref().unwrap();
    assert!(r.visible && r.right.vertical && s.vertical);
    assert_eq!((r.right.tabs.len(), r.right.active), (2, 1));
    assert!(r.right.tabs[1].locked && !r.right.groups[&1].expanded);
    assert_eq!(r.right.groups[&1].color, [17, 34, 51]);
    let error = shared.save_session(&s).unwrap_err().to_string();
    assert!(error.contains("LeftPaneTabGroupIds[2]") && !error.contains("missing"));
    assert_eq!(fs::read_to_string(path)?, original);
    Ok(())
}

#[test]
fn unsupported_path_does_not_shift_metadata_or_discard_hidden_right() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let data = json!({
        "TabPaths":[null,"unknown:private",r"C:\選択"],"TabLocks":[false,false,true],
        "TabGroups":[{"Id":"x","Color":"#009988","Header":"例"}],
        "TabGroupIds":[null,null,"x"], "SelectedTabIndex":"2",
        "IsSplitPaneEnabled":false, "RightPaneTabPaths":[r"C:\右"], "RightPaneTabGroupIds":["unknown"]
    });
    fs::write(&path, data.to_string())?;
    let mut shared = Shared::open(tmp.path().into());
    let s = shared.restore(&tmp.path().join("legacy"))?.unwrap();
    assert!(s.tabs[0].path.as_os_str().is_empty());
    assert_eq!((s.tabs.len(), s.active), (2, 1));
    assert_eq!(s.tabs[1].path, Path::new(r"C:\選択"));
    assert!(s.tabs[1].locked && s.tabs[1].group == Some(1));
    assert!(
        s.split
            .as_ref()
            .is_some_and(|r| !r.visible && r.right.tabs.len() == 1)
    );
    assert!(
        shared
            .save_session(&s)
            .unwrap_err()
            .to_string()
            .contains("TabPaths[1]")
    );
    assert_eq!(file::read(&path, json!({}))?, data);
    Ok(())
}

#[test]
fn split_tag_at_left_index_12_survives_save_and_restart_without_a_tag_db() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let local = tmp.path().join("session-v1.txt");
    let mut data = split_settings();
    let left = [
        r"C:\先頭",
        "",
        "shell:RecycleBinFolder",
        "shell:NetworkPlacesFolder",
        r"\\server",
        r"\\server\share",
        "//server",
        "TAG:Home",
        "tag:Work/Plans",
        "tag:%USERPROFILE%",
        "tag:QA_123",
        r"D:\直前",
        "tag:品質",
        r"D:\直後",
    ];
    let mut locks = vec![false; left.len()];
    locks[12] = true;
    let mut groups = vec![Value::Null; left.len()];
    groups[12] = json!("A");
    groups[13] = json!("A");
    data["LeftPaneTabPaths"] = json!(left);
    data["LeftPaneTabLocks"] = json!(locks);
    data["LeftPaneTabGroupIds"] = json!(groups);
    data["SelectedLeftPaneTabIndex"] = json!(12);
    data["RightPaneTabPaths"] = json!(["tAg:Case_42", "tag:未登録😀"]);
    fs::write(&path, data.to_string())?;

    // 設定の復元はタグDBの読み込みより先。未登録でも位置・選択・所属を変えない。
    let mut shared = Shared::open(tmp.path().into());
    let mut state = shared.restore(&local)?.unwrap();
    assert!(shared.session_warning.is_none());
    assert_eq!((state.tabs.len(), state.active), (left.len(), 12));
    for (index, tab) in state.tabs.iter().enumerate() {
        assert_eq!(tab.path.to_str(), Some(left[index]));
        assert_eq!(tab.locked, locks[index]);
        assert_eq!(tab.group, (index >= 12).then_some(1));
    }
    // タブとして復元できても、仮想パスをファイル操作の宛先にしてはいけない。
    let mut history = History::default();
    for (index, expected) in [
        (2, Virtual::RecycleBin),
        (3, Virtual::Network),
        (4, Virtual::Server),
        (6, Virtual::Server),
        (7, Virtual::Tag),
        (8, Virtual::Tag),
        (9, Virtual::Tag),
        (10, Virtual::Tag),
        (12, Virtual::Tag),
    ] {
        history.visit(state.tabs[index].path.clone());
        assert_eq!(history.special(), Some(expected));
        assert!(history.current().is_none());
    }
    assert!(state.groups[&1].expanded);
    let split = state.split.as_ref().unwrap();
    assert!(split.visible && !split.right.groups[&1].expanded);
    assert_eq!((split.right.tabs.len(), split.right.active), (2, 1));
    assert_eq!(split.right.tabs[0].path.to_str(), Some("tAg:Case_42"));
    assert_eq!(split.right.tabs[0].group, Some(1));
    assert_eq!(split.right.tabs[1].path.to_str(), Some("tag:未登録😀"));
    assert!(split.right.tabs[1].locked);

    // 通常の終了時と同じ順で共有 JSON と Rust 固有の表示設定を保存する。
    state.tabs[12].font = 16.;
    shared.save_session(&state)?;
    state.save(&local)?;
    let saved = file::read(&path, json!({}))?;
    for key in [
        "TabPaths",
        "LeftPaneTabPaths",
        "LeftPaneTabLocks",
        "LeftPaneTabGroupIds",
        "SelectedLeftPaneTabIndex",
        "RightPaneTabPaths",
        "RightPaneTabLocks",
        "RightPaneTabGroupIds",
        "SelectedRightPaneTabIndex",
        "Future",
    ] {
        assert_eq!(saved[key], data[key], "{key}");
    }
    assert_eq!(Session::read(&local)?.unwrap(), state);
    let mut next = Shared::open(tmp.path().into());
    assert_eq!(next.restore(&local)?.unwrap(), state);
    assert!(next.session_warning.is_none());
    assert!(!tmp.path().join("data.db").exists());
    Ok(())
}

#[test]
fn single_pane_tag_session_remains_writable_and_preserves_the_literal_key() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let local = tmp.path().join("session-v1.txt");
    let data = json!({
        "TabPaths":["tag:private", "Tag:AbC_123", "tag:品質"],
        "TabLocks":[false,true,false], "SelectedTabIndex":1,
        "TabGroups":[{"Id":"x","Color":"#009988","Header":"例","IsExpanded":false}],
        "TabGroupIds":[null,"x","x"]
    });
    fs::write(&path, data.to_string())?;
    let mut shared = Shared::open(tmp.path().into());
    let mut state = shared.restore(&local)?.unwrap();
    assert!(state.split.is_none() && shared.session_warning.is_none());
    assert_eq!((state.tabs.len(), state.active), (3, 1));
    let tab = &state.tabs[state.active];
    assert!(tab.locked && tab.group == Some(1) && !state.groups[&1].expanded);
    assert_eq!(tab.path.to_str(), Some("Tag:AbC_123"));
    // 復元するだけでなく、後続の変更が保存できることも確認する。
    state.active = 2;
    state.tabs[2].locked = true;
    shared.save_session(&state)?;
    let mut next = Shared::open(tmp.path().into());
    assert_eq!(next.data["TabPaths"], data["TabPaths"]);
    assert_eq!(next.data["TabGroupIds"], data["TabGroupIds"]);
    assert_eq!(next.data["TabLocks"], json!([false, true, true]));
    assert_eq!(next.data["SelectedTabIndex"], 2);
    assert_eq!(next.restore(&local)?.unwrap(), state);
    assert!(next.session_warning.is_none());
    Ok(())
}

#[test]
fn malformed_tag_keys_do_not_shift_other_tabs_or_allow_partial_save() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    for invalid in ["tag:", "TAG: \u{3000}", "tag:a\tb", "tag:a\n", "tag:a\0b"] {
        let mut data = split_settings();
        data["LeftPaneTabPaths"] = json!(["tag:品質", invalid, r"C:\残す"]);
        data["LeftPaneTabLocks"] = json!([false, false, true]);
        data["LeftPaneTabGroupIds"] = json!([null, null, "A"]);
        data["SelectedLeftPaneTabIndex"] = json!(2);
        let original = data.to_string();
        fs::write(&path, &original)?;
        let mut shared = Shared::open(tmp.path().into());
        let s = shared.restore(&tmp.path().join("session-v1.txt"))?.unwrap();
        assert_eq!((s.tabs.len(), s.active), (2, 1), "{invalid:?}");
        assert_eq!(s.tabs[0].path.to_str(), Some("tag:品質"));
        assert_eq!(s.tabs[1].path, Path::new(r"C:\残す"));
        assert!(s.tabs[1].locked && s.tabs[1].group == Some(1));
        assert_eq!(s.split.as_ref().unwrap().right.tabs.len(), 2);
        let error = shared.save_session(&s).unwrap_err().to_string();
        assert!(error.contains("LeftPaneTabPaths[1]") && !error.contains(invalid));
        assert_eq!(fs::read_to_string(&path)?, original);
    }
    Ok(())
}

#[test]
fn bom_and_mixed_types_survive_round_trip() -> io::Result<()> {
    for le in [true, false] {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("window_settings.json");
        let legacy = tmp.path().join("legacy");
        let encode = |d: Value| {
            format!("\u{feff}{d}")
                .encode_utf16()
                .flat_map(|c| if le { c.to_le_bytes() } else { c.to_be_bytes() })
                .collect::<Vec<_>>()
        };
        let mut data = split_settings();
        data["IsSplitPaneEnabled"] = json!("True");
        data["LeftPaneTabLocks"][0] = json!(1);
        data["TabDisplayMode"] = json!("Side");
        data["DisplayDensity"] = json!("2");
        data["DetailsColumns"] = json!([{"Id":"Size","DisplayIndex":"1","IsVisible":"false"}]);
        fs::write(&path, encode(data))?;
        fs::write(
            tmp.path().join("favorites.json"),
            encode(json!([
                {"Path":r"C:\資料😀","Name":"資料😀","IsPinned":"False"}
            ])),
        )?;
        let mut shared = Shared::open(tmp.path().into());
        let (p, _) = shared.preferences(&legacy)?;
        assert_eq!(p.theme, ThemePreference::Dark);
        assert_eq!(p.density, crate::preferences::Density::Comfortable);
        let mut columns = Settings::default();
        columns.apply_shared(&shared.data);
        assert!(!columns.layout.visible(Column::Size));
        assert_eq!(columns.layout.order[2], Column::Size);
        let list = shared.library(Library::default())?;
        assert_eq!(list.favorites[0].path, Path::new(r"C:\資料😀"));
        assert!(!list.favorites[0].pinned);
        let s = shared.restore(&legacy)?.unwrap();
        assert!(s.vertical && s.tabs[0].locked && s.split.as_ref().unwrap().visible);
        shared.save_session(&s)?;
        let mut next = Shared::open(tmp.path().into());
        assert_eq!(next.data["Future"]["keep"], true);
        assert_eq!(next.data["LeftPaneTabGroups"][0]["Extra"], 42);
        assert_eq!(next.data["LeftPaneTabGroupIds"][1], "A");
        assert_eq!(next.data["IsSplitPaneEnabled"], true);
        assert_eq!(next.data["TabDisplayMode"], 1);
        assert_eq!(
            next.restore(&legacy)?.unwrap().split.unwrap().right.active,
            1
        );
    }
    Ok(())
}

#[test]
fn syntax_errors_keep_line_numbers_and_block_writes_independently() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let legacy = tmp.path().join("legacy");
    let bytes = b"{/*\n*/\n\"TabPaths\": [}";
    fs::write(&path, bytes)?;
    let mut shared = Shared::open(tmp.path().into());
    fs::write(shared.favorites(), r#"[{"Path":"C:\\QA"}]"#)?;
    let error = shared.preferences(&legacy).err().unwrap().to_string();
    assert!(
        error.contains("window_settings.json") && error.contains("line 3"),
        "{error}"
    );
    assert!(shared.restore(&legacy).is_err());
    assert!(
        shared
            .save_preferences(&Preferences::default(), &Design::default())
            .is_err()
    );
    assert_eq!(shared.library(Library::default())?.favorites.len(), 1);
    assert_eq!(fs::read(&path)?, bytes);
    fs::write(&path, split_settings().to_string())?;
    fs::write(shared.favorites(), [0xff, 0xfe, 0x5b])?;
    let mut shared = Shared::open(tmp.path().into());
    assert!(shared.restore(&legacy)?.unwrap().split.is_some());
    let error = shared
        .library(Library::default())
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("favorites.json") && error.contains("UTF-16"));
    assert!(
        shared
            .save_library(&legacy, Edit::Save(Favorite::new(Path::new(r"C:\QA"))))
            .is_err()
    );
    assert_eq!(fs::read(shared.favorites())?, [0xff, 0xfe, 0x5b]);
    Ok(())
}

#[test]
fn malformed_pane_uses_other_tabs_without_committing_defaults() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    for missing in ["LeftPaneTabPaths", "RightPaneTabPaths"] {
        let mut data = split_settings();
        data[missing] = json!({"unsupported":true});
        fs::write(&path, data.to_string())?;
        let mut shared = Shared::open(tmp.path().into());
        let s = shared.restore(&tmp.path().join("legacy"))?.unwrap();
        let split = s.split.as_ref().unwrap();
        assert!(split.visible);
        if missing == "LeftPaneTabPaths" {
            assert_eq!(s.tabs[0].path, Path::new(r"C:\単一"));
            assert_eq!(split.right.tabs.len(), 2);
        } else {
            assert_eq!(s.tabs.len(), 3);
            assert!(split.right.tabs[0].path.as_os_str().is_empty());
        }
        assert!(
            shared
                .save_session(&s)
                .unwrap_err()
                .to_string()
                .contains(missing)
        );
        assert_eq!(file::read(&path, json!({}))?, data);
    }
    Ok(())
}

#[test]
fn damaged_auxiliary_data_cannot_hide_shared_tabs_or_reset_columns() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let legacy = tmp.path().join("session-v1.txt");
    fs::write(&legacy, "broken")?;
    let data = json!({"TabPaths":[r"C:\QA"],"DetailsColumns":{"other":true}});
    fs::write(&path, data.to_string())?;
    let mut shared = Shared::open(tmp.path().into());
    let s = shared.restore(&legacy)?.unwrap();
    assert_eq!(s.tabs[0].path, Path::new(r"C:\QA"));
    assert!(shared.save_session(&s).is_err());
    assert!(shared.warnings.iter().any(|w| w.contains("DetailsColumns")));
    assert!(save_layout(tmp.path(), Default::default(), Change::ResetLayout).is_err());
    assert_eq!(file::read(&path, json!({}))?, data);
    Ok(())
}
