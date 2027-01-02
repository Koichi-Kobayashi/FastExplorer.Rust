//! 同じ GPUI 設定を開いた別プロセスの変更を、ファイルの排他中に照合する。
use super::*;
use crate::language::fill;
use std::collections::BTreeSet;

fn conflict(key: &str) -> io::Error {
    io::Error::other(fill("別のウィンドウでも変更されています（{0}）", key))
}

// 添字で対応する配列、分割の有無、選択位置はまとめて扱う。
// 片側のタブ順にもう片側のロックや表示位置を結び付けない。
fn group(key: &str) -> &str {
    let pane = key
        .strip_prefix("LeftPane")
        .or_else(|| key.strip_prefix("RightPane"))
        .unwrap_or(key);
    if matches!(
        pane,
        "TabPaths" | "TabLocks" | "TabGroupIds" | "TabGroups" | "TabView"
    ) || matches!(
        key,
        "IsSplitPaneEnabled"
            | "RightActive"
            | "Ratio"
            | "SelectedTabIndex"
            | "SelectedLeftPaneTabIndex"
            | "SelectedRightPaneTabIndex"
    ) {
        return "TabPaths";
    }
    match key {
        "X" | "Y" | "Width" | "Height" | "State" | "GPUIDisplay" => "GPUIDisplay",
        "ThemeColorName" | "ThemeColorCode" | "ThemeSecondaryColorCode" | "ThemeThirdColorCode" => {
            "ThemeColorName"
        }
        "Tags" | "TagColors" | "TagLabels" | "SystemTags" | "ProtectedTags" | "TagSortOrder" => {
            "Tags"
        }
        k if k.starts_with("BackgroundImage") => "BackgroundImagePath",
        k => k,
    }
}

fn validate(data: &Value) -> io::Result<()> {
    if !data.is_object() {
        return Err(json_file::invalid());
    }
    Library::validate(data)?;
    if let Some(error) = session_warning(data, FILE) {
        return Err(io::Error::other(error));
    }
    Ok(())
}

pub(super) fn changes(
    original: &Value,
    initial: &Value,
    local: &Value,
    disk: &Value,
) -> io::Result<Value> {
    validate(disk)?;
    if disk == &json!({}) && original != disk {
        return Err(conflict(FILE));
    }
    let mut base = original.clone();
    // 古い JSON で省略されていた空のライブラリを編集扱いしない。
    if original != &json!({}) {
        Library::load(original).save(&mut base)?;
    }
    let object = |v: &Value| v.as_object().cloned().ok_or_else(json_file::invalid);
    base.as_object_mut()
        .ok_or_else(json_file::invalid)?
        .extend(object(initial)?);
    let mut groups: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for doc in [&base, local, disk, original] {
        for key in doc.as_object().ok_or_else(json_file::invalid)?.keys() {
            groups.entry(group(key)).or_default().insert(key);
        }
    }
    let mut result = disk.clone();
    for (name, keys) in groups {
        let same = |a: &Value, b: &Value| keys.iter().all(|k| a.get(*k) == b.get(*k));
        if same(local, &base) || same(local, disk) || (name == "Tags" && same(local, original)) {
            continue;
        }
        if !same(disk, original) && !same(disk, &base) {
            result[name] = match name {
                "Favorites" => favorites(&base[name], &local[name], &disk[name])?,
                "QuickAccessRecentFolderPaths" | "RecentFiles" => {
                    recent(name, &base[name], &local[name], &disk[name])?
                }
                _ => return Err(conflict(name)),
            };
            continue;
        }
        for key in keys {
            if let Some(value) = local.get(key) {
                result[key] = value.clone();
            } else if let Some(o) = result.as_object_mut() {
                o.remove(key);
            }
        }
    }
    validate(&result)?;
    Ok(result)
}

fn favorite_id(item: &Value) -> io::Result<values::FavoriteKey> {
    values::favorite_key(&values::normalize(
        favorite(&item["Path"]).ok_or_else(json_file::invalid)?,
    ))
}

fn index(items: &Value) -> io::Result<HashMap<values::FavoriteKey, &Value>> {
    let mut map = HashMap::new();
    for item in rows(items) {
        if map.insert(favorite_id(item)?, item).is_some() {
            return Err(conflict("Favorites"));
        }
    }
    Ok(map)
}

fn favorites(base: &Value, local: &Value, disk: &Value) -> io::Result<Value> {
    let old = index(base)?;
    let mine = index(local)?;
    let other = index(disk)?;
    // 両方で残した既存項目の並べ替えも検出し、順序が衝突したら選択を求める。
    let order = |items: &Value| -> io::Result<Vec<_>> {
        let mut keys = Vec::new();
        for item in rows(items) {
            let id = favorite_id(item)?;
            if old.contains_key(&id) && mine.contains_key(&id) && other.contains_key(&id) {
                keys.push(id);
            }
        }
        Ok(keys)
    };
    let (before, left, right) = (order(base)?, order(local)?, order(disk)?);
    let (first, second) = if left != before {
        if right != before && right != left {
            return Err(conflict("Favorites"));
        }
        (local, disk)
    } else {
        (disk, local)
    };
    let mut merged = Vec::new();
    let mut seen = HashSet::new();
    for item in rows(first).iter().chain(rows(second)) {
        let id = favorite_id(item)?;
        let (was, a, b) = (old.get(&id), mine.get(&id), other.get(&id));
        let take = if a == was {
            b
        } else if b == was || a == b {
            a
        } else {
            return Err(conflict("Favorites"));
        };
        if let Some(value) = take
            && seen.insert(id)
        {
            merged.push((**value).clone());
        }
    }
    Ok(Value::Array(merged))
}

fn recent(key: &str, base: &Value, local: &Value, disk: &Value) -> io::Result<Value> {
    // 履歴の明示的な削除を他方の古い履歴で打ち消さない。
    let mut items = Vec::new();
    for list in [local, disk] {
        let list = list.as_array().ok_or_else(|| conflict(key))?;
        if rows(base).iter().any(|old| !list.contains(old)) {
            return Err(conflict(key));
        }
        for path in list {
            if !folder(path).is_some_and(|p| p.is_absolute()) {
                return Err(conflict(key));
            }
            if !rows(base).contains(path) && !items.contains(path) {
                items.push(path.clone());
            }
        }
    }
    items.extend(rows(base).iter().cloned());
    items.truncate(20);
    Ok(Value::Array(items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_edits_preserve_external_tabs_placement_and_unknown_fields() -> io::Result<()> {
        let base = json!({"TabPaths":["tag:旧"],"Theme":"Dark","X":10,"Extra":1});
        let local = json!({"TabPaths":["tag:旧"],"Theme":"Light","X":10,"Extra":1});
        let disk = json!({"TabPaths":["tag:新"],"TabLocks":[true],"Theme":"Dark","X":20,"Extra":2});
        let mut expected = disk.clone();
        expected["Theme"] = json!("Light");
        assert_eq!(changes(&base, &json!({}), &local, &disk)?, expected);
        Ok(())
    }

    #[test]
    fn concurrent_reorder_and_lock_or_corrupt_data_cannot_be_combined() {
        let base = json!({"TabPaths":["tag:一","tag:二"],"TabLocks":[false,false]});
        let mut local = base.clone();
        local["TabLocks"][0] = json!(true);
        for disk in [
            json!({"TabPaths":["tag:二","tag:一"],"TabLocks":[false,false]}),
            json!({"TabPaths":["unknown:場所"]}),
            json!({"Favorites":[{}]}),
            json!({}),
            Value::Null,
        ] {
            assert!(changes(&base, &json!({}), &local, &disk).is_err());
        }
    }

    #[test]
    fn favorites_merge_by_windows_identity_and_protect_removal() -> io::Result<()> {
        let item = |path: &str, name: &str| json!({"Name":name,"Path":path,"IsPinned":true});
        let old = item(r"C:\資料", "旧");
        let new = item(r"c:\資料", "新");
        let other = item("tag:別", "別");
        let base = json!([old]);
        assert_eq!(
            favorites(&base, &json!([new]), &json!([old, other]))?,
            json!([new, other])
        );
        assert_eq!(
            favorites(&base, &json!([]), &json!([old, other]))?,
            json!([other])
        );
        assert!(favorites(&base, &json!([]), &json!([new])).is_err());
        assert!(favorites(&json!([]), &json!([new]), &base).is_err());
        Ok(())
    }

    #[test]
    fn concurrent_history_additions_preserve_both_but_do_not_undo_clear() -> io::Result<()> {
        let base = json!([r"C:\既存"]);
        let local = json!([r"C:\左", r"C:\既存"]);
        let disk = json!([r"C:\右", r"C:\既存"]);
        let result = recent("RecentFiles", &base, &local, &disk)?;
        assert_eq!(result, json!([local[0], disk[0], base[0]]));
        assert!(rows(&result).contains(&disk[0]));
        assert!(recent("RecentFiles", &base, &json!([]), &disk).is_err());
        Ok(())
    }
}
