//! 共有ファイルは WPF と同じディレクトリ。Rust 固有の情報は従来の保存先に残す。
pub(crate) mod file;
pub(crate) mod initial_favorites;
mod preferences;
mod quick_access;
pub(crate) mod resident;
pub(crate) mod tabs;
#[cfg(test)]
mod tests;
use crate::{
    background::Design,
    library::{Edit, Favorite, Library},
    preferences::Preferences,
    session::Session,
};
use file::invalid;
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub fn directory() -> io::Result<PathBuf> {
    std::env::var_os("FAST_EXPLORER_SETTINGS_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("FastExplorer")))
        .filter(|p| p.is_absolute())
        .ok_or_else(invalid)
}

// 共有 JSON は PascalCase の Value を項目ごとに読む。互換のある文字列表現も
// 受け付けるが、読み込んだだけでは元のノードを置き換えない。
pub fn unsigned(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

pub fn boolean(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| match value.as_str() {
        Some(s) if s.eq_ignore_ascii_case("true") => Some(true),
        Some(s) if s.eq_ignore_ascii_case("false") => Some(false),
        _ => match unsigned(value) {
            Some(0) => Some(false),
            Some(1) => Some(true),
            _ => None,
        },
    })
}

pub fn ticks() -> i64 {
    let duration = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    621355968000000000 + (duration.as_nanos() / 100) as i64
}

pub struct Shared {
    pub root: PathBuf,
    pub data: Value,
    pub(crate) baseline: tabs::Baseline,
    previous: Value,
    read_error: Option<String>,
    // 復元できなかった要素を含む配列は、部分的な表示結果で書き戻さない。
    pub session_warning: Option<String>,
    // 修復候補は存在しないグループを指す文字列だけ。未知の値そのものは通知しない。
    orphan_groups: Vec<(String, usize)>,
    pub warnings: Vec<String>,
}

impl Shared {
    pub fn open(root: PathBuf) -> Self {
        let raw = file::read(&root.join("window_settings.json"), json!({}));
        let (data, read_error) = match raw {
            Ok(data) => (data, None),
            Err(e) => (json!({}), Some(format!("window_settings.json（{e}）"))),
        };
        let mut warnings = Vec::new();
        if !data["DetailsColumns"].is_null() && !data["DetailsColumns"].is_array() {
            warnings.push("window_settings.json の DetailsColumns（配列が必要です）".into());
        }
        Self {
            baseline: tabs::Baseline::new(&data),
            data,
            root,
            read_error,
            session_warning: None,
            orphan_groups: Vec::new(),
            warnings,
            previous: Value::Null,
        }
    }

    fn path(&self) -> io::Result<PathBuf> {
        if let Some(reason) = &self.read_error {
            return Err(io::Error::new(io::ErrorKind::InvalidData, reason.clone()));
        }
        Ok(self.root.join("window_settings.json"))
    }

    pub fn preferences(&mut self, legacy: &Path) -> io::Result<(Preferences, Design)> {
        self.path()?;
        let (mut prefs, mut design) = Preferences::read(legacy).unwrap_or_else(|e| {
            self.warnings.push(format!("preferences-v1.txt（{e}）"));
            Default::default()
        });
        preferences::read(&self.data, &mut prefs, &mut design);
        self.previous = preferences::snapshot(&prefs, &design);
        Ok((prefs, design))
    }

    pub fn save_preferences(&mut self, prefs: &Preferences, design: &Design) -> io::Result<()> {
        let now = preferences::snapshot(prefs, design);
        self.data = file::update(&self.path()?, json!({}), |d| {
            let before = if d.as_object().is_some_and(|o| o.is_empty()) {
                &Value::Null
            } else {
                &self.previous
            };
            preferences::merge(d, before, &now);
            Ok(())
        })?;
        self.previous = now;
        Ok(())
    }

    pub fn save_language(&mut self, language: crate::language::Language) -> io::Result<()> {
        self.data = file::update(&self.path()?, json!({}), |d| {
            let object = d.as_object_mut().ok_or_else(invalid)?;
            object.insert("LanguageCode".into(), json!(language.code()));
            Ok(())
        })?;
        self.previous["LanguageCode"] = json!(language.code());
        Ok(())
    }

    pub fn restore(&mut self, legacy: &Path) -> io::Result<Option<Session>> {
        self.path()?;
        let local = match Session::read(legacy) {
            Ok(local) => local,
            Err(e)
                if ["TabPaths", "LeftPaneTabPaths", "RightPaneTabPaths"]
                    .iter()
                    .any(|key| self.data[*key].is_array()) =>
            {
                self.session_warning = Some(format!("session-v1.txt（{e}）"));
                None
            }
            Err(e) => return Err(e),
        };
        let mut orphans = Vec::new();
        let state = tabs::restore(&self.data, local, &mut self.session_warning, &mut orphans)?;
        if let Some(s) = &state
            && self.session_warning.is_none()
        {
            self.baseline.remember(s)?;
            if let Some((key, index)) = orphans.first() {
                self.session_warning = Some(format!(
                    "window_settings.json の {key}[{index}]（対応するグループがありません）"
                ));
                self.orphan_groups = orphans;
            }
        }
        Ok(state)
    }

    pub fn can_repair_session(&self) -> bool {
        !self.orphan_groups.is_empty()
    }

    // 明示的な修復操作でだけ、読み込み時に孤立していた所属を外す。
    // 元の BOM、コメント、未知の項目も含む復旧用ファイルを先に確定する。
    pub fn repair_session(&mut self) -> io::Result<PathBuf> {
        if !self.can_repair_session() {
            return Err(invalid());
        }
        let path = self.path()?;
        let mut backup = None;
        self.data = file::update(&path, json!({}), |disk| {
            if !self.baseline.matches(disk) {
                return Err(io::Error::other("他のウィンドウのセッションを保持しました"));
            }
            for (key, index) in &self.orphan_groups {
                let item = disk
                    .get_mut(key)
                    .and_then(|v| v.get_mut(*index))
                    .ok_or_else(invalid)?;
                if !item.is_string() {
                    return Err(invalid());
                }
                *item = Value::Null;
            }
            let mut copy = tempfile::Builder::new()
                .prefix("window_settings.json.")
                .suffix(".bak")
                .tempfile_in(&self.root)?;
            io::copy(&mut fs::File::open(&path)?, &mut copy)?;
            copy.as_file().sync_all()?;
            let (_, saved) = copy.keep().map_err(|e| e.error)?;
            backup = Some(saved);
            Ok(())
        })?;
        self.baseline.repaired(&self.data);
        self.orphan_groups.clear();
        self.session_warning = None;
        backup.ok_or_else(invalid)
    }

    // 他の版にしか分からない仮想パスは通常設定に残す。利用者が明示した場合だけ、
    // 現在のタブを独立した復旧用フォルダーに書き、別プロファイルとして読めるか確かめる。
    pub fn export_session(&self, state: &Session) -> io::Result<PathBuf> {
        let dir = tempfile::Builder::new()
            .prefix("recovered-tabs-")
            .tempdir_in(&self.root)?;
        let mut data = json!({});
        tabs::save(state, &mut data)?;
        let mut json = fs::File::create_new(dir.path().join("window_settings.json"))?;
        serde_json::to_writer_pretty(&mut json, &data)?;
        json.sync_all()?;
        drop(json);
        let path = dir.path().join("session-v1.txt");
        let mut local = fs::File::create_new(&path)?;
        state.write_to(&mut local)?;
        local.sync_all()?;
        drop(local);
        let mut check = Self::open(dir.path().to_owned());
        if check.restore(&path)?.is_none() || check.session_warning.is_some() {
            return Err(invalid());
        }
        Ok(dir.keep())
    }

    pub fn save_session(&mut self, state: &Session) -> io::Result<()> {
        if let Some(reason) = &self.session_warning {
            return Err(io::Error::new(io::ErrorKind::InvalidData, reason.clone()));
        }
        let mut baseline = self.baseline.clone();
        let mut conflict = false;
        self.data = file::update(&self.path()?, json!({}), |disk| {
            conflict = baseline.merge(state, disk)?;
            Ok(())
        })?;
        self.baseline = baseline;
        // 競合しなかった配置などの保存を終えてから、採用できなかった変更を通知する。
        if conflict {
            return Err(io::Error::other("他のウィンドウのセッションを保持しました"));
        }
        Ok(())
    }

    pub fn persist_session(&mut self, state: &Session, local: &Path) -> io::Result<()> {
        self.save_session(state)?;
        // タブを更新したのが別窓なら、Rust 固有の表示状態もその窓のものを残す。
        if self.baseline.owns_tabs(&self.data) {
            state.save(local)?;
        }
        Ok(())
    }

    fn favorites(&self) -> PathBuf {
        self.root.join("favorites.json")
    }

    pub fn library(&mut self, mut local: Library) -> io::Result<Library> {
        let path = self.favorites();
        if path.try_exists()? {
            let data = file::read(&path, json!([]))
                .map_err(|e| io::Error::new(e.kind(), format!("favorites.json（{e}）")))?;
            local.favorites.clear();
            for (index, row) in data.as_array().ok_or_else(invalid)?.iter().enumerate() {
                let Some(path) = row["Path"].as_str().map(PathBuf::from).filter(|p| {
                    Favorite::accepts(p) && !p.as_os_str().as_encoded_bytes().contains(&0)
                }) else {
                    if self.warnings.len() < 6 {
                        self.warnings
                            .push(format!("favorites.json[{index}].Path（未対応のパスです）"));
                    }
                    continue;
                };
                let mut f = Favorite::new(&path);
                if let Some(name) = row["Name"].as_str().filter(|n| !n.is_empty()) {
                    f.name = name.into()
                }
                f.pinned = boolean(&row["IsPinned"]).unwrap_or(true);
                local.favorites.push(f);
            }
        }
        match quick_access::folders(&self.data) {
            Ok(Some(folders)) => local.folders = folders,
            Err(e) if self.warnings.len() < 6 => self.warnings.push(e.to_string()),
            _ => {}
        }
        Ok(local)
    }

    pub fn save_library(&mut self, legacy: &Path, edit: Edit) -> io::Result<Library> {
        match &edit {
            Edit::Save(_) | Edit::Remove(_) => {
                let existing = self.library(Library::read(legacy)?)?;
                let mut next = existing;
                next.apply(edit.clone())?;
                let path = match &edit {
                    Edit::Save(f) => &f.path,
                    Edit::Remove(p) => p,
                    _ => return Err(invalid()),
                };
                let id = file::upper(path.to_str().ok_or_else(invalid)?);
                file::update(&self.favorites(), json!([]), |d| {
                    let list = d.as_array_mut().ok_or_else(invalid)?;
                    let found = list
                        .iter()
                        .position(|row| row["Path"].as_str().is_some_and(|s| file::upper(s) == id));
                    if let Some(f) = next.find(path) {
                        let i = if let Some(i) = found {
                            i
                        } else {
                            list.push(json!({"Id":file::guid()?,"Path":path.to_str().ok_or_else(invalid)?}));
                            list.len() - 1
                        };
                        if list[i]["Name"] != f.name {
                            list[i]
                                .as_object_mut()
                                .ok_or_else(invalid)?
                                .remove("NameResourceKey");
                        }
                        list[i]["Name"] = json!(f.name);
                        list[i]["IsPinned"] = json!(f.pinned);
                    } else if let Some(i) = found {
                        list.remove(i);
                    }
                    Ok(())
                })?;
            }
            Edit::Folder(_) | Edit::ClearRecent => {
                self.data = file::update(&self.path()?, json!({}), |d| {
                    // 別のウィンドウで増えた回数も含め、ロック取得後の最新 JSON で集計する。
                    let rows = if let Edit::Folder(folder) = &edit {
                        quick_access::record(d, folder, &self.previous)?
                    } else {
                        Vec::new()
                    };
                    d["QuickAccessRecentFolderPaths"] =
                        json!(rows.iter().map(|v| &v["Path"]).collect::<Vec<_>>());
                    d["QuickAccessFolderUsages"] = Value::Array(rows);
                    Ok(())
                })?;
            }
            Edit::File(_) => {}
        }
        self.library(Library::save(legacy, edit)?)
    }

    // WAL への追記は本体の更新時刻にまだ反映されない場合がある。
    pub fn stamp(&self) -> [Option<(u64, std::time::SystemTime)>; 2] {
        ["data.db", "data.db-wal"].map(|f| {
            let m = fs::metadata(self.root.join(f)).ok()?;
            Some((m.len(), m.modified().ok()?))
        })
    }
}
