//! Store 版の平行配列を JSON の読み込みから保存・再読込まで通す。
use super::*;
use crate::columns::{Change, Settings, shared::save_layout};
use fast_explorer::entries::Column;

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
        "TabPaths":[null,"tag:private",r"C:\選択"],"TabLocks":[false,false,true],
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
