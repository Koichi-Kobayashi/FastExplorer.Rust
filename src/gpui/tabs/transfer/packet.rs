//! 別プロセスへ渡すタブ一件。セッションと共通の表示形式に、一時的な操作状態を加える。
//! ディスク上の設定、一覧の中身、他のタブやライブラリは読み書きしない。
use super::{Page, TabUi};
use crate::gui::{
    model::{Scope, SelectionOffer},
    profile::Saved,
};
use fast_explorer::navigation::{History, virtual_place};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
};
use windows::Win32::Foundation::POINT;

const LIMIT: usize = 1024 * 1024;

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

// JSON 本文には生の NUL が出現しない。選択があるときだけ後ろに追加し、
// UI 側では従来どおり一件分のタブ情報だけを解釈する。
pub(super) fn with_selection(
    mut bytes: Vec<u8>,
    offer: Option<SelectionOffer>,
) -> io::Result<Vec<u8>> {
    if let Some(offer) = offer {
        let limit = LIMIT.checked_sub(bytes.len() + 1).ok_or_else(invalid)?;
        let selection = offer.encode(limit)?;
        bytes.push(0);
        bytes.extend_from_slice(&selection);
    }
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    Ok(bytes)
}

pub(super) fn split(mut bytes: Vec<u8>) -> io::Result<(Vec<u8>, Vec<u8>)> {
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    let Some(end) = bytes.iter().position(|&b| b == 0) else {
        return Ok((bytes, Vec::new()));
    };
    if end == 0 || end + 1 == bytes.len() {
        return Err(invalid());
    }
    let selection = bytes.split_off(end + 1);
    bytes.pop();
    Ok((bytes, selection))
}

fn location(text: &str) -> io::Result<&str> {
    let path = Path::new(text);
    if text.contains(char::is_control)
        || !(text.is_empty() || path.is_absolute() || virtual_place(path).is_some())
    {
        return Err(invalid());
    }
    Ok(text)
}

pub(super) fn encode(page: &Page, tabs: &TabUi, at: Option<POINT>) -> io::Result<Vec<u8>> {
    let tab = &page.tab;
    let (entries, cursor) = tab.history.snapshot();
    let offset = page.offset_y();
    if cursor >= entries.len() || !offset.is_finite() || offset > 1e9 {
        return Err(invalid());
    }
    // 欠損した文字を置換して別の場所へ移動しない。タグ名の区切りや末尾も保持する。
    let mut history = Vec::new();
    let mut remaining = LIMIT;
    for entry in entries {
        let text = location(entry.to_str().ok_or_else(invalid)?)?;
        remaining = remaining.checked_sub(text.len() + 2).ok_or_else(invalid)?;
        history.push(text);
    }
    let mut groups = BTreeMap::new();
    if let Some(id) = tab.group {
        let group = tabs.groups.get(&id).ok_or_else(invalid)?;
        groups.insert(1, group.clone());
    }
    let mut data = json!({
        "Version": 1,
        "History": history,
        "Cursor": cursor,
        "Scope": match tab.scope {
            Scope::All => "All",
            Scope::Files => "Files",
            Scope::Folders => "Folders",
        },
        "Folded": tab.folded_sections(),
    });
    if let Some(at) = at {
        data["DropAt"] = json!([at.x, at.y]);
    }
    Saved::store(&mut data, "", std::slice::from_ref(page), 0, &groups)?;
    // グループ番号はペイン内でのみ有効。受け渡し中は一組だけなので 1 に固定する。
    if tab.group.is_some() {
        data["TabGroupIds"][0] = json!("1");
    }
    data["TabView"][0]["Offset"] = json!(offset.abs());
    let bytes = serde_json::to_vec(&data)?;
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    Ok(bytes)
}

pub(super) fn decode(bytes: &[u8]) -> io::Result<(Page, TabUi, Option<POINT>)> {
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    let data: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if data["Version"] != 1
        || data["TabPaths"]
            .as_array()
            .is_none_or(|paths| paths.len() != 1)
        || data["TabGroups"]
            .as_array()
            .is_none_or(|groups| groups.len() > 1)
    {
        return Err(invalid());
    }
    // 座標が不完全なドロップを、アクティブ側へのメニュー操作に読み替えない。
    let at = if let Some(coords) = data.get("DropAt") {
        let [x, y]: [i32; 2] = serde_json::from_value(coords.clone()).map_err(|_| invalid())?;
        Some(POINT { x, y })
    } else {
        None
    };
    let mut saved = Saved::load(&data, "").ok_or_else(invalid)?;
    let mut page = saved.pages.pop().ok_or_else(invalid)?;
    let mut tabs = TabUi::new(page.tab.id);
    tabs.groups = saved.groups;
    let entries = data["History"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|v| location(v.as_str().ok_or_else(invalid)?).map(PathBuf::from))
        .collect::<io::Result<Vec<_>>>()?;
    let cursor = data["Cursor"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(invalid)?;
    let history = History::from_snapshot(entries, cursor).ok_or_else(invalid)?;
    if history.location().map(Path::as_os_str) != Some(page.tab.path().as_os_str()) {
        return Err(invalid());
    }
    page.tab.history = history;
    page.tab.scope = match data["Scope"].as_str() {
        Some("All") => Scope::All,
        Some("Files") => Scope::Files,
        Some("Folders") => Scope::Folders,
        _ => return Err(invalid()),
    };
    let folded = data["Folded"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|v| v.as_str().map(str::to_owned).ok_or_else(invalid))
        .collect::<io::Result<BTreeSet<_>>>()?;
    page.tab.restore_folded_sections(folded);
    // 共有設定の読込は部分復元を許すが、移動の受領確認では一件を完全に再現する。
    // 同じ実行ファイルが生成した形式に限り、既定値への置き換えや余分な項目も拒否する。
    if encode(&page, &tabs, at)? != bytes {
        return Err(invalid());
    }
    Ok((page, tabs, at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        gui::{columns::TabStyle, model::Action, tabs::Group},
        sections::By,
        tab_transport,
    };
    use fast_explorer::{
        entries::Column,
        navigation::{BIN, Direction, NETWORK},
    };
    use std::{fs, io::Write};

    #[test]
    fn pipe_restores_visible_files_cursor_and_shift_anchor_by_identity() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let file = |n| folder.path().join(format!("{n}資料😀.txt"));
        for n in 1..=4 {
            fs::write(file(n), b"")?;
        }
        fs::write(folder.path().join("5.dat"), b"")?;
        let mut source = Page::new(7, folder.path().to_owned());
        let tab = &mut source.tab;
        tab.sort.descending = true;
        tab.filter = "*.txt".into();
        let loaded = tab.request(Action::Refresh).unwrap().run();
        assert!(tab.apply(loaded));
        assert_eq!(tab.len(), 4);
        tab.select(0, false, false);
        tab.select(1, true, false);
        tab.select(3, true, false);
        tab.cursor = Some(2);
        tab.row_focus = true;
        let packet = with_selection(
            encode(&source, &TabUi::new(7), None)?,
            source.tab.outgoing_selection(),
        )?;

        // 転送中に 3 が消えて、先頭には別の 2 件が追加された。
        fs::rename(file(3), file(0))?;
        fs::write(file(5), b"")?;
        fs::write(file(6), b"")?;
        assert!(tab_transport::round_trip(
            &packet,
            false,
            |bytes, mut pipe| {
                let (bytes, selection) = split(bytes).unwrap();
                let (mut copy, _, _) = decode(&bytes).unwrap();
                let result = copy
                    .tab
                    .request(Action::Refresh)
                    .unwrap()
                    .run_transferred(&selection)
                    .unwrap();
                assert!(result.apply(&mut copy.tab));
                // 実際の受領処理も宛先のタブ ID で複製する。
                let mut tab = copy.tab.duplicate(19);
                assert_eq!(tab.len(), 6);
                assert_eq!(tab.selection_count(), 2);
                assert!(tab.selected(2) && tab.selected(4));
                assert_eq!(tab.entry(2).unwrap().name, "4資料😀.txt");
                assert_eq!(tab.entry(4).unwrap().name, "1資料😀.txt");
                assert_eq!(tab.cursor, Some(3));
                assert!(tab.row_focus && !tab.selected(3));
                tab.select(5, false, true);
                assert_eq!(tab.selection_count(), 2);
                assert!(tab.selected(4) && tab.selected(5));
                pipe.write_all(&[1]).unwrap();
            }
        )?);
        Ok(())
    }

    #[test]
    fn one_tab_preserves_view_history_group_and_folds() -> io::Result<()> {
        let mut page = Page::new(14, PathBuf::new());
        let mut tabs = TabUi::new(14);
        page.tab.history.visit(r"C:\資料😀".into());
        page.tab.history.visit("tag:品質/検査".into());
        page.tab.history.step(Direction::Back);
        page.tab.locked = true;
        page.tab.group = Some(8);
        page.tab.filter = "*報告書*.txt".to_owned();
        page.tab.scope = Scope::Files;
        page.tab.sort.column = Column::Tags;
        page.tab.sort.descending = true;
        page.tab.show_hidden = true;
        page.tab.by = Some(By::Kind);
        page.tab
            .restore_folded_sections(BTreeSet::from([".txt".into()]));
        page.restore_y = 123.25;
        page.list_style =
            TabStyle::from_json(&json!({"Mode":"Details","Zoom":137.5}), &Value::Null);
        tabs.groups.insert(
            8,
            Group {
                name: "仕事".into(),
                color: [3, 18, 251],
                expanded: false,
            },
        );
        tabs.groups.insert(9, Group::default());

        let bytes = encode(&page, &tabs, None)?;
        let (copy, ui, at) = decode(&bytes)?;
        assert_eq!(at, None);
        assert_eq!(ui.groups.len(), 1);
        assert_eq!(ui.groups.get(&1), tabs.groups.get(&8));
        assert_eq!(copy.tab.group, Some(1));
        assert_eq!(copy.tab.id, 1);
        assert!(copy.tab.locked && copy.tab.show_hidden);
        assert_eq!(copy.tab.filter, page.tab.filter);
        assert_eq!(copy.tab.scope, page.tab.scope);
        assert_eq!(copy.tab.sort, page.tab.sort);
        assert_eq!(copy.tab.by, page.tab.by);
        assert_eq!(copy.tab.folded_sections(), page.tab.folded_sections());
        assert_eq!(copy.offset_y(), page.offset_y());
        assert_eq!(copy.list_style.to_json(), page.list_style.to_json());
        assert_eq!(copy.tab.history.back(), Some(Path::new("")));
        assert_eq!(copy.tab.path(), Path::new(r"C:\資料😀"));
        assert_eq!(copy.tab.history.forward(), Some(Path::new("tag:品質/検査")));
        assert!(copy.tab.needs_load());
        assert_eq!(encode(&copy, &ui, None)?, bytes);
        Ok(())
    }

    #[test]
    fn home_virtual_locations_and_network_paths_round_trip_without_io() -> io::Result<()> {
        for path in [
            "",
            "TaG: 品質/検査😀 ",
            NETWORK,
            BIN,
            r"\\example",
            r"\\example\share",
        ] {
            let mut page = Page::new(44, path.into());
            page.tab.scope = Scope::Folders;
            page.list_style =
                TabStyle::from_json(&json!({"Mode":"Large","Zoom":110}), &Value::Null);
            page.tab.details = false;
            let drop_at = Some(POINT { x: -1928, y: 208 });
            let (copy, ui, at) = decode(&encode(&page, &TabUi::new(44), drop_at)?)?;
            assert_eq!(at, drop_at);
            assert_eq!(copy.tab.path().to_str(), Some(path));
            assert!(ui.groups.is_empty() && copy.tab.group.is_none());
            assert_eq!(copy.tab.scope, Scope::Folders);
            assert!(!copy.tab.details);
            assert_eq!(copy.list_style.to_json(), page.list_style.to_json());
        }
        Ok(())
    }

    #[test]
    fn malformed_or_extra_tabs_and_lossy_fallbacks_are_rejected() -> io::Result<()> {
        let mut page = Page::new(5, PathBuf::new());
        page.tab.history.visit("tag:品質/検査".into());
        let bytes = encode(&page, &TabUi::new(5), None)?;
        let original: Value = serde_json::from_slice(&bytes)?;
        for (key, value) in [
            ("Version", json!(2)),
            ("DropAt", json!(null)),
            ("DropAt", json!([12])),
            ("DropAt", json!([1.5, 23])),
            ("DropAt", json!([0, i64::MAX])),
            ("DropAt", json!([12, 15, 16])),
            ("TabPaths", json!(["tag:品質/検査", ""])),
            ("SelectedTabIndex", json!(1)),
            ("TabLocks", json!(["false"])),
            ("TabGroupIds", json!(["unknown"])),
            ("TabGroups", json!([{}, {}])),
            ("TabView", json!([{}])),
            ("RightPaneTabPaths", json!([""])),
            ("Cursor", json!(2)),
            ("History", json!(["relative", "tag:品質/検査"])),
            ("History", json!(["", r"tag:品質\検査"])),
            ("Scope", json!("unsupported")),
            ("Folded", json!(["a", "a"])),
        ] {
            let mut data = original.clone();
            data[key] = value;
            assert!(decode(&serde_json::to_vec(&data)?).is_err(), "{key}");
        }
        assert!(decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(decode(&[0xff]).is_err());
        Ok(())
    }

    #[test]
    fn oversized_packets_or_missing_sources_fail_without_a_partial_tab() {
        let mut page = Page::new(1, PathBuf::new());
        let tabs = TabUi::new(1);
        page.tab.group = Some(4);
        assert!(encode(&page, &tabs, None).is_err());
        page.tab.group = None;
        page.tab.filter = "x".repeat(LIMIT);
        assert!(encode(&page, &tabs, None).is_err());
        assert!(decode(&vec![0; LIMIT + 1]).is_err());
        assert!(split(vec![1; LIMIT + 1]).is_err());
        assert!(split(Vec::from(b"{}\0")).is_err());
        assert!(split(Vec::from(b"\0[]")).is_err());
        for path in ["tag:", "relative", "shell:Unknown", "C:\\bad\0name"] {
            assert!(encode(&Page::new(1, path.into()), &tabs, None).is_err());
        }
    }
}
