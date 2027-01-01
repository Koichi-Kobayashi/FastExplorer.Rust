//! WPF の FavoriteService と同様に、同じパスは最初の登録だけを表示する。
//! JSON 全体を表示用の一覧で置き換えず、明示的に編集した行だけを書き戻す。
use super::{Favorite, Value, boolean, file, invalid, io, json};
use fast_explorer::navigation::virtual_place;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet, hash_map::Entry},
    path::{Component, Path, PathBuf},
};

fn normalize(path: &Path) -> Cow<'_, Path> {
    // 実在確認は不要。通常の Path 比較で吸収できない「..」だけを解決する。
    if virtual_place(path).is_none()
        && path.components().any(|c| c == Component::ParentDir)
        && let Ok(full) = std::path::absolute(path)
    {
        return Cow::Owned(full);
    }
    Cow::Borrowed(path)
}

#[derive(Eq, PartialEq, Hash)]
pub(super) enum Key {
    Folder(PathBuf),
    // tag:a/b と tag:a\b は別のタグ。Path にすると同じと判定されてしまう。
    Virtual(String),
}

fn key(path: &Path) -> io::Result<Key> {
    let text = file::upper(path.to_str().ok_or_else(invalid)?);
    Ok(if virtual_place(path).is_some() {
        Key::Virtual(text)
    } else {
        Key::Folder(text.into())
    })
}

pub(super) struct Row {
    index: usize,
    id: Option<String>,
    duplicate_id: bool,
    duplicate_path: bool,
    name: String,
    pinned: bool,
}

pub(super) type Baseline = HashMap<Key, Row>;

pub(super) fn restore(
    data: &Value,
    warnings: &mut Vec<String>,
) -> io::Result<(Vec<Favorite>, Baseline)> {
    let mut visible = Vec::new();
    let mut baseline = Baseline::new();
    let mut ids = HashSet::new();
    for (index, row) in data.as_array().ok_or_else(invalid)?.iter().enumerate() {
        // WPF の保存処理は、画面に出ない重複パスも含む元の配列を Id または Path で
        // 先頭から探す。非表示の先行行と Id が重なると、そちらに編集が届いてしまう。
        // Id はパスと違い大文字小文字を区別し、Id がない旧形式はそのまま扱う。
        let id = row["Id"].as_str();
        let duplicate_id = id.is_some_and(|s| s.trim().is_empty() || !ids.insert(s));
        let Some(path) = row["Path"]
            .as_str()
            .map(Path::new)
            .filter(|p| Favorite::accepts(p))
        else {
            if warnings.len() < 6 {
                warnings.push(format!("favorites.json[{index}].Path（未対応のパスです）"));
            }
            continue;
        };
        let path = normalize(path);
        let entry = match baseline.entry(key(&path)?) {
            Entry::Occupied(mut old) => {
                old.get_mut().duplicate_path = true;
                continue;
            }
            Entry::Vacant(entry) => entry,
        };
        let mut item = Favorite::new(&path);
        if let Some(name) = row["Name"].as_str().filter(|n| !n.trim().is_empty()) {
            item.name = name.into();
        }
        item.pinned = boolean(&row["IsPinned"]).unwrap_or(true);
        entry.insert(Row {
            index,
            id: id.map(str::to_owned),
            duplicate_id,
            duplicate_path: false,
            name: item.name.clone(),
            pinned: item.pinned,
        });
        visible.push(item);
    }
    Ok((visible, baseline))
}

fn conflict() -> io::Error {
    io::Error::other("他のウィンドウで変更されたお気に入りを保持しました")
}

pub(super) fn update(
    data: &mut Value,
    path: &Path,
    edited: Option<&mut Favorite>,
    baseline: &Baseline,
) -> io::Result<()> {
    let key = key(&normalize(path))?;
    let before = baseline.get(&key);
    // ロック中に再読込した配列で行を探す。古い添字や重複した Id では別の行を編集し得る。
    let (_, latest) = restore(data, &mut Vec::new())?;
    let rows = data.as_array_mut().ok_or_else(invalid)?;
    let Some(current) = latest.get(&key) else {
        if let Some(item) = edited {
            if before.is_some() {
                return Err(conflict());
            }
            rows.push(
                json!({"Id":file::guid()?, "Path":path.to_str().ok_or_else(invalid)?,
                "Name":item.name, "IsPinned":item.pinned}),
            );
        }
        return Ok(());
    };
    // 同じ Id で別のパスに移された登録や、削除後に同じパスで追加された登録を保護する。
    let old = before
        .filter(|old| old.id == current.id)
        .ok_or_else(conflict)?;
    let Some(item) = edited else {
        if current.duplicate_path {
            return Err(io::Error::other(
                "同じパスのお気に入りが複数あるため削除を中止しました",
            ));
        }
        if current.name != old.name || current.pinned != old.pinned {
            return Err(conflict());
        }
        rows.remove(current.index);
        return Ok(());
    };
    let row = &mut rows[current.index];
    let edited_name = item.name != old.name;
    let edited_pin = item.pinned != old.pinned;
    if edited_name {
        if current.name != old.name && current.name != item.name {
            return Err(conflict());
        }
        row.as_object_mut()
            .ok_or_else(invalid)?
            .remove("NameResourceKey");
        row["Name"] = json!(item.name);
    } else {
        item.name.clone_from(&current.name);
    }
    if edited_pin {
        row["IsPinned"] = json!(item.pinned);
    } else {
        item.pinned = current.pinned;
    }
    // 読み込み時や無関係な変更では、重複している行もそのまま残す。
    if current.duplicate_id && (edited_name || edited_pin) {
        row["Id"] = json!(file::guid()?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        interop::Shared,
        library::{Edit, Library},
    };
    use std::fs;

    fn shared_rows() -> Value {
        json!([
            {"Id":"X","Path":"shell:Future","Name":"未対応","Extra":[1,2]},
            {"Id":"X","Path":"tag:資料","Name":"資料","IsPinned":false,"Extra":42},
            {"Id":"A","Path":"tag:作業","Name":"作業","IsPinned":false},
            {"Id":"B","Path":"TAG:作業","Name":"重複","IsPinned":false},
            {"Id":"B","Path":"tag:後発","Name":"後発","IsPinned":false},
            {"Id":"C","Path":"tag:解除","Name":"解除","IsPinned":true}
        ])
    }

    #[test]
    fn hidden_rows_reserve_ids_for_wpf_first_match() -> io::Result<()> {
        let mut rows = shared_rows();
        let mut expected = rows.clone();
        let (visible, baseline) = restore(&rows, &mut Vec::new())?;
        assert_eq!(visible.len(), 4);
        for (item, index) in visible.into_iter().zip([1, 2, 4, 5]) {
            let mut edited = item.clone();
            edited.pinned = !item.pinned;
            update(&mut rows, &item.path, Some(&mut edited), &baseline)?;
            expected[index]["IsPinned"] = json!(edited.pinned);
            if index == 1 || index == 4 {
                assert_eq!(rows[index]["Id"].as_str().unwrap().len(), 36);
                expected[index]["Id"] = rows[index]["Id"].clone();
            }
            assert_eq!(rows, expected);
        }
        Ok(())
    }

    // scripts/Prepare-Interop.ps1 -FavoritesOnly -Revision <WPFのコミット> で実 DLL を用意。
    #[test]
    #[ignore = "同じ一時プロファイルを WPF の FavoriteService と別プロセスで編集"]
    fn concurrent_wpf_edits() -> io::Result<()> {
        use std::{
            io::{BufRead, BufReader, Write},
            process::{Command, Stdio},
        };
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let legacy = root.join("library-v1.txt");
        let mut shared = Shared::open(root.into());
        let file = shared.favorites();
        let original = shared_rows();
        fs::write(root.join(".interop-test"), "favorites")?;
        fs::write(&file, original.to_string())?;
        let list = shared.library(Library::default())?;
        let mut child = Command::new("dotnet")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("target/wpf-favorites"))
            .env("FAST_EXPLORER_SETTINGS_DIR", root)
            .args([
                "exec",
                "--runtimeconfig",
                "FastExplorer.runtimeconfig.json",
                "--depsfile",
                "FastExplorer.deps.json",
                "Peer.dll",
                "favorites",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut input = child.stdin.take().unwrap();
        assert_eq!(output.next().transpose()?.as_deref(), Some("loaded"));
        assert_eq!(fs::read_to_string(&file)?, original.to_string());
        for index in [0, 2] {
            let mut item = list.favorites[index].clone();
            item.name.push_str("更新");
            shared.save_library(&legacy, Edit::Save(item))?;
        }
        writeln!(input, "renamed")?;
        assert_eq!(output.next().transpose()?.as_deref(), Some("saved"));
        // 古い一覧からの改名でも WPF で解除した項目を復活させず、別項目のピンを残す。
        let mut removed = list.favorites[3].clone();
        removed.name.push_str("更新");
        assert!(shared.save_library(&legacy, Edit::Save(removed)).is_err());
        let mut item = list.favorites[1].clone();
        item.name.push_str("更新");
        let saved = shared.save_library(&legacy, Edit::Save(item))?;
        writeln!(input, "verify")?;
        assert!(child.wait()?.success());
        assert_eq!(saved.favorites.len(), 3);
        assert!(saved.favorites.iter().all(|item| item.pinned));
        let result = file::read(&file, json!([]))?;
        assert_eq!(result[0], original[0]);
        assert_eq!(result[1]["Extra"], 42);
        assert_ne!(result[1]["Id"], "X");
        assert_eq!(result[3], original[3]);
        Ok(())
    }

    #[test]
    fn duplicate_paths_edit_only_the_first_visible_row() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut shared = Shared::open(dir.path().into());
        let legacy = dir.path().join("library-v1.txt");
        let mut rows = json!([
            {"Id":"a","Path":"C:/Équipe/資料/","Name":"先頭","NameResourceKey":"Old","Extra":42},
            {"Id":"b","Path":r"c:\équipe\資料","Name":"次","IsPinned":false},
            {"Id":"c","Path":r"C:\Équipe\仮\..\資料","Name":"末尾"},
            {"Id":"d","Path":"shell:Future","Extra":[1]}
        ]);
        let file = shared.favorites();
        fs::write(&file, rows.to_string())?;
        let list = shared.library(Library::default())?;
        assert_eq!(list.favorites.len(), 1);
        assert_eq!(fs::read_to_string(&file)?, rows.to_string());
        let path = Path::new(r"c:\équipe\資料");
        let mut item = list.find(path).unwrap().clone();
        assert_eq!(item.name, "先頭");
        item.name = "改名".into();
        let saved = shared.save_library(&legacy, Edit::Save(item.clone()))?;
        assert_eq!(saved.favorites, [item]);
        rows[0].as_object_mut().unwrap().remove("NameResourceKey");
        rows[0]["Name"] = json!("改名");
        assert_eq!(file::read(&file, json!([]))?, rows);
        let before = fs::read(&legacy)?;
        assert!(
            shared
                .save_library(&legacy, Edit::Remove(path.into()))
                .is_err()
        );
        assert_eq!(fs::read(&legacy)?, before);
        assert_eq!(file::read(&file, json!([]))?, rows);
        Ok(())
    }

    #[test]
    fn repair_duplicate_id_only_on_explicit_edit_of_the_later_path() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut shared = Shared::open(dir.path().into());
        let legacy = dir.path().join("library-v1.txt");
        let mut rows = json!([
            {"Id":"A","Path":r"C:\one","Name":"first"},
            {"Id":"A","Path":r"C:\two","Name":"second","Extra":"keep"},
            {"Id":"a","Path":r"C:\three","Name":"third"}
        ]);
        let file = shared.favorites();
        fs::write(&file, rows.to_string())?;
        let list = shared.library(Library::default())?;
        assert_eq!(list.favorites.len(), 3);
        assert_eq!(fs::read_to_string(&file)?, rows.to_string());
        for i in [0, 2, 1] {
            let mut item = list.favorites[i].clone();
            item.pinned = false;
            shared.save_library(&legacy, Edit::Save(item))?;
            let saved = file::read(&file, json!([]))?;
            rows[i]["IsPinned"] = json!(false);
            if i == 1 {
                assert_eq!(saved[i]["Id"].as_str().unwrap().len(), 36);
                rows[i]["Id"] = saved[i]["Id"].clone();
            }
            assert_eq!(saved, rows);
        }
        Ok(())
    }

    #[test]
    fn concurrent_favorite_rename_merges_pin_but_rejects_conflicting_rename() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut shared = Shared::open(dir.path().into());
        let legacy = dir.path().join("library-v1.txt");
        let file = shared.favorites();
        let mut rows = json!([{"Id":"abc","Name":"old","Path":r"C:\test","IsPinned":false}]);
        fs::write(&file, rows.to_string())?;
        let mut item = shared.library(Library::default())?.favorites.remove(0);
        rows[0]["Name"] = json!("other");
        fs::write(&file, rows.to_string())?;
        item.name = "mine".into();
        assert!(
            shared
                .save_library(&legacy, Edit::Save(item.clone()))
                .is_err()
        );
        assert!(!legacy.exists());
        assert_eq!(fs::read_to_string(&file)?, rows.to_string());
        item.name = "old".into();
        item.pinned = true;
        let list = shared.save_library(&legacy, Edit::Save(item))?;
        assert_eq!(list.favorites[0].name, "other");
        assert!(list.favorites[0].pinned);
        assert_eq!(Library::read(&legacy)?.favorites, list.favorites);
        rows[0]["IsPinned"] = json!(true);
        assert_eq!(file::read(&file, json!([]))?, rows);
        Ok(())
    }
}
