//! 共有ファイルは WPF と同じディレクトリ。Rust 固有の情報は従来の保存先に残す。
pub(crate) mod file;
mod preferences;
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
    baseline: Value,
    previous: Value,
    read_error: Option<String>,
    // 復元できなかった要素を含む配列は、部分的な表示結果で書き戻さない。
    pub session_warning: Option<String>,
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
            baseline: tabs::snapshot(&data),
            data,
            root,
            read_error,
            session_warning: None,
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
        tabs::restore(&self.data, local, &mut self.session_warning)
    }

    pub fn save_session(&mut self, state: &Session) -> io::Result<()> {
        if let Some(reason) = &self.session_warning {
            return Err(io::Error::new(io::ErrorKind::InvalidData, reason.clone()));
        }
        self.data = file::update(&self.path()?, json!({}), |d| {
            // 他の窓が先に保存した場合、その窓のセッション全体を優先する。
            if tabs::snapshot(d) != self.baseline {
                return Err(io::Error::other("他のウィンドウのセッションを保持しました"));
            }
            tabs::save(state, d)
        })?;
        self.baseline = tabs::snapshot(&self.data);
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
        if let Some(folders) = self.data["QuickAccessRecentFolderPaths"].as_array() {
            local.folders = folders
                .iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .collect();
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
                    let limit = d["QuickAccessRecentFoldersMaxCount"]
                        .as_u64()
                        .unwrap_or(10)
                        .min(10000) as usize;
                    let mut rows = d["QuickAccessFolderUsages"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    if let Edit::Folder(folder) = &edit {
                        let folder = folder.to_str().ok_or_else(invalid)?;
                        let key = file::upper(folder);
                        let pos = rows.iter().position(|r| {
                            r["Path"].as_str().is_some_and(|p| file::upper(p) == key)
                        });
                        let mut row = pos
                            .map(|i| rows.remove(i))
                            .unwrap_or_else(|| json!({"Path":folder}));
                        row["AccessCount"] = json!(
                            (row["AccessCount"]
                                .as_u64()
                                .unwrap_or(0)
                                .min(i32::MAX as u64 - 1))
                                + 1
                        );
                        row["LastAccessedUtcTicks"] = json!(ticks());
                        rows.insert(0, row);
                        rows.sort_by_key(|r| {
                            std::cmp::Reverse((
                                r["AccessCount"].as_u64(),
                                r["LastAccessedUtcTicks"].as_u64(),
                            ))
                        });
                        rows.truncate(limit);
                    } else {
                        rows.clear()
                    }
                    d["QuickAccessRecentFolderPaths"] =
                        json!(rows.iter().map(|v| &v["Path"]).collect::<Vec<_>>());
                    d["QuickAccessFolderUsages"] = json!(rows);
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
