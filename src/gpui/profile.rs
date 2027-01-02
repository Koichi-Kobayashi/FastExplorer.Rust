//! GPUI 専用プロファイル。既存の WPF / egui のファイルは初回の読み取りだけに限定する。
use super::{Explorer, Page, tabs::Group};
use crate::{
    interop::values, journal::Step, json_file, language::Language, preferences::colors::Scheme,
};
use fast_explorer::{
    entries::{Column, Sort},
    navigation,
};
use gpui::{App, DisplayId};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

mod close;
mod merge;
mod placement;
pub(super) use close::SaveFailure;
mod tag_edit;
pub(super) use tag_edit::TagTarget;
mod tag_import;
mod tag_writeback;
#[cfg(test)]
mod window_test;

pub const FILE: &str = "gpui-session-v1.json";
#[derive(Clone)]
pub struct Profile {
    // 保存時に補われる既定値を編集と区別する。起動時の JSON 自体は排他確認用に残す。
    starting_ui: Option<Value>,
    pub(super) preferences_only: bool,
    path: Option<PathBuf>,
    display: Option<DisplayId>,
    original: Arc<Value>,
    pub data: Value,
    pub warning: Option<String>,
}

// ライブラリと元の窓の保存情報に加え、切り取り元の取得結果も全窓で共有する。
// Explorer 本体、一覧や監視ジョブは、各ウィンドウと共に解放する。
#[derive(Default)]
pub(super) struct Workspace {
    pub(super) cut: crate::cut::Monitor,
    pub(super) cut_pending: bool,
    pub(super) library: Rc<RefCell<Library>>,
    session: Option<Profile>,
    windows: Vec<gpui::AnyWindowHandle>,
}

impl Workspace {
    pub(super) fn new(library: Library) -> Self {
        Self {
            library: Rc::new(RefCell::new(library)),
            ..Self::default()
        }
    }

    fn capture(&mut self, profile: Profile) -> io::Result<()> {
        if self.session.is_some() {
            return Err(io::Error::other(
                "元のウィンドウの設定はすでに確定しています。",
            ));
        }
        self.session = Some(profile);
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        let Some(profile) = self.session.as_mut() else {
            return Ok(());
        };
        // 読み込み時から原本を保護している場合も、終了時の編集を成功扱いで捨てない。
        // 親を先に閉じた場合は最後の子窓からもコピーを退避できる。
        if let Some(reason) = &profile.warning {
            return Err(io::Error::other(reason.clone()));
        }
        let library = self.library.try_borrow().map_err(io::Error::other)?;
        let mut data = profile.data.clone();
        library.save(&mut data)?;
        // 起動時の original を保持し、JSON の排他取得後に外部更新を再確認する。
        profile.save_with_tags(data, &library)?;
        self.session = None;
        Ok(())
    }
}

pub(super) fn root() -> Option<PathBuf> {
    std::env::var_os("FAST_EXPLORER_SETTINGS_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(|s| PathBuf::from(s).join("FastExplorer.Rust").join("GPUI"))
        })
        .filter(|p| p.is_absolute())
}
pub fn flag(v: &Value, default: bool) -> bool {
    values::boolean(v)
        .or_else(|| match v.as_str()?.trim() {
            "1" => Some(true),
            "0" => Some(false),
            s => s.to_ascii_lowercase().parse().ok(),
        })
        .unwrap_or(default)
}
pub fn num(v: &Value, default: f32, min: f32, max: f32) -> f32 {
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .map(|v| v as f32)
        .filter(|v| v.is_finite())
        .unwrap_or(default)
        .clamp(min, max)
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn folder(v: &Value) -> Option<PathBuf> {
    values::location(v).map(Path::to_owned)
}

// お気に入りには仮想パスも使えるが、ホームを示す空文字は登録しない。
fn favorite(v: &Value) -> Option<&Path> {
    values::location(v).filter(|path| !path.as_os_str().is_empty())
}

pub(super) const MAX_TABS: usize = 4096;

fn session_warning(data: &Value, filename: &str) -> Option<String> {
    let mut issue = None;
    let mut orphans = Vec::new();
    let split = values::flag(
        &data["IsSplitPaneEnabled"],
        false,
        &mut issue,
        "IsSplitPaneEnabled",
    );
    for prefix in ["", "LeftPane", "RightPane"] {
        let key = format!("{prefix}TabPaths");
        if rows(&data[&key]).len() > MAX_TABS {
            return Some(format!(
                "{filename} の {key} のタブ数が上限を超えています。設定の保存を停止中です。"
            ));
        }
        // 全タブのモデルは作らず、非表示の右ペインも含めて保存前に検査する。
        let pane = values::pane(data, prefix, &mut issue, &mut orphans, |_, _, _, _| ());
        if split && !prefix.is_empty() && pane.is_none() && issue.is_none() {
            issue = Some(format!("{key}（復元できるタブがありません）"));
        }
    }
    let reason = issue.or_else(|| {
        orphans
            .first()
            .map(|(key, i)| format!("{key}[{i}]（対応するグループがありません）"))
    })?;
    let reason = reason
        .strip_prefix("window_settings.json の ")
        .unwrap_or(&reason);
    Some(format!("{filename} の {reason}。設定の保存を停止中です。"))
}

impl Profile {
    /// 言語は UI スレッド全体で共有する。保存時点の値を読むのは起動時の一度だけ。
    pub(super) fn activate_language(&self) {
        self.data["LanguageCode"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(Language::shared)
            .unwrap_or_else(Language::system)
            .activate();
    }

    // 同一プロセスの子ウィンドウでは保存先がない。既定パスを推測して表示しない。
    pub(super) fn session_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub(super) fn forget_right_tabs(&mut self) {
        if !self.preferences_only {
            self.data["RightPaneTabPaths"] = json!([]);
        }
    }
    pub fn load() -> Self {
        if std::env::var_os("FAST_EXPLORER_BENCHMARK").is_some() {
            // egui の初期表示と同じサイズで計測する。通常の既定値や保存済みサイズには影響させない。
            return Self {
                data: json!({"Width":1100,"Height":650}),
                ..Self::empty()
            };
        }
        let loaded = if std::env::var_os(tag_writeback::OPT_IN).as_deref()
            == Some(std::ffi::OsStr::new("1"))
        {
            // 検証モードに通常の保存先を流用しない。明示した隔離先がない場合は読み書きともに行わない。
            std::env::var_os("FAST_EXPLORER_SETTINGS_DIR")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .ok_or_else(json_file::invalid)
                .and_then(|root| Self::read_profile(&root, tag_writeback::SESSION))
        } else {
            return Self::open_normal(root().as_deref());
        };
        // 安全性が確認できなかった検証用ディレクトリには退避ファイルも書かない。
        loaded.unwrap_or_else(|error| Self::protected(error, None))
    }

    fn open_normal(root: Option<&Path>) -> Self {
        let Some(root) = root else {
            return Self::protected(json_file::invalid(), None);
        };
        Self::read(root).unwrap_or_else(|error| Self::protected(error, Some(root.join(FILE))))
    }

    fn protected(error: io::Error, path: Option<PathBuf>) -> Self {
        // 壊れた JSON 自体は更新しない。退避先を決めるために通常の保存先だけは残す。
        Self {
            path,
            warning: Some(format!(
                "設定の読み込みに失敗しました。保存を停止中です（{error}）"
            )),
            ..Self::empty()
        }
    }
    pub fn empty() -> Self {
        Self {
            starting_ui: None,
            preferences_only: false,
            path: None,
            display: None,
            original: Arc::new(json!({})),
            data: json!({}),
            warning: None,
        }
    }
    fn read(root: &Path) -> io::Result<Self> {
        Self::read_profile(root, FILE)
    }
    fn read_profile(root: &Path, filename: &str) -> io::Result<Self> {
        let path = root.join(filename);
        let testing = filename == tag_writeback::SESSION;
        if testing {
            tag_writeback::check_root(root)?;
        }
        let original = json_file::read(&path, json!({}))?;
        if testing
            && [
                "Tags",
                "TagLabels",
                "TagColors",
                "SystemTags",
                "ProtectedTags",
                "TagSortOrder",
            ]
            .into_iter()
            .any(|key| original.get(key).is_some())
        {
            return Err(json_file::invalid());
        }
        // 配列そのものが破損している場合は従来どおり読み込みを中止する。
        for key in ["TabPaths", "LeftPaneTabPaths", "RightPaneTabPaths"] {
            if let Some(value) = original.get(key)
                && value.as_array().is_none_or(|v| {
                    v.len() > MAX_TABS || v.iter().any(|path| !path.is_null() && !path.is_string())
                })
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{key} に復元できないパスがあります"),
                ));
            }
        }
        Library::validate(&original)?;
        let mut data = original.clone();
        let importing = !testing && original.as_object().is_some_and(|o| o.is_empty());
        let mut warning = None;
        if importing {
            let source = json_file::read(&root.join("window_settings.json"), json!({}))?;
            for key in [
                "Theme",
                "ThemeColorName",
                "ThemeColorCode",
                "ThemeSecondaryColorCode",
                "ThemeThirdColorCode",
                "LanguageCode",
                "TabDisplayMode",
                "IsNavigationPaneOpen",
                "IsSplitPaneEnabled",
                "LeftSideTabWidth",
                "RightSideTabWidth",
                "QuickAccessRecentFolderPaths",
                "QuickAccessRecentFoldersMaxCount",
                "Width",
                "Height",
                "State",
                "IsQuickAccessWidgetEnabled",
                "IsRecentFilesWidgetEnabled",
                "IsNetworkPlacesWidgetEnabled",
                "DetailsColumns",
                "DisplayDensity",
                "DateFormat",
                "FolderSortMode",
                "ShowVerticalGridLines",
                "ShowHorizontalGridLines",
                "BackgroundImagePath",
                "BackgroundImageOpacity",
                "BackgroundImageStretch",
                "BackgroundImageHorizontalAlignment",
                "BackgroundImageVerticalAlignment",
                "ShowWindowBorder",
                "IsTouchpadHistorySwipeEnabled",
                "IsPaneToggleOnEmptySpaceEnabled",
                "IsRowSelectionFirstColumnOnly",
                "SideTabInsertionPosition",
                "IsCommandBarVisible",
                "ShowLegacyContextMenu",
                "ContextMenuFavorites",
            ] {
                if let Some(value) = source.get(key) {
                    data[key] = value.clone()
                }
            }
            // 初回だけ通常版の利用回数・最終訪問順を復元する。専用の履歴を再起動時に
            // 過去の順位で置き換えないよう、利用回数の原本は共有設定に残す。
            let usages = &source["QuickAccessFolderUsages"];
            if !usages.is_null() && !usages.as_array().is_some_and(Vec::is_empty) {
                match crate::interop::quick_access::folders(&source) {
                    Ok(Some(paths)) => {
                        data["QuickAccessRecentFolderPaths"] = serde_json::to_value(paths)?
                    }
                    Ok(None) => {}
                    Err(error) => warning = Some(format!("{error}。設定の保存を停止中です。")),
                }
            }
            // WPF の Left / Top は GPUI と同じく論理ピクセル。
            for (field, key) in [("Left", "X"), ("Top", "Y")] {
                if let Some(n) = source[field]
                    .as_f64()
                    .or_else(|| source[field].as_str()?.parse().ok())
                    .filter(|n| n.is_finite())
                {
                    data[key] = json!(n);
                }
            }
            for prefix in ["", "LeftPane", "RightPane"] {
                for name in ["Paths", "Locks", "Groups", "GroupIds"] {
                    let key = format!("{prefix}Tab{name}");
                    if let Some(value) = source.get(&key) {
                        data[key] = value.clone()
                    }
                }
                let key = format!("Selected{prefix}TabIndex");
                if let Some(value) = source.get(&key) {
                    data[key] = value.clone()
                }
            }
            // お気に入りだけが破損しても、正常なタブは開く。修復後に再取り込みできるよう保存は止める。
            match json_file::read(&root.join("favorites.json"), json!([])) {
                Ok(items) => {
                    if let Some(index) = rows(&items)
                        .iter()
                        .position(|item| favorite(&item["Path"]).is_none())
                    {
                        warning = Some(format!(
                            "favorites.json[{index}].Path（未対応のパスです）。設定の保存を停止中です。"
                        ));
                    }
                    data["Favorites"] = items;
                }
                Err(e) => {
                    warning = Some(format!("favorites.json（{e}）。設定の保存を停止中です。"))
                }
            }
        }
        let filename = if importing {
            "window_settings.json"
        } else {
            filename
        };
        let warning = session_warning(&data, filename).or(warning);
        Ok(Self {
            starting_ui: None,
            preferences_only: false,
            path: Some(path),
            display: None,
            original: Arc::new(original),
            data,
            warning,
        })
    }
    pub fn write(&mut self, next: Value) -> io::Result<()> {
        self.write_checked(next, || Ok(()))
    }
    fn write_checked(
        &mut self,
        mut next: Value,
        before: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if self.warning.is_some() {
            return Ok(());
        }
        // 別ウィンドウで更新済みなら古いスナップショットで置き換えない。
        let result = json_file::update(path, json!({}), |current| {
            if current != self.original.as_ref() {
                // SQLite 検証用や基準を取れない直接書き込みは従来どおり厳格に扱う。
                let Some(initial) = self.starting_ui.as_ref().filter(|_| !self.testing_tags())
                else {
                    return Err(io::Error::other("別のウィンドウで設定が更新されています。"));
                };
                next = merge::changes(&self.original, initial, &next, current)?;
            }
            before()?;
            std::mem::swap(current, &mut next);
            Ok(())
        })?;
        self.original = Arc::new(result);
        Ok(())
    }
}

#[derive(Clone, Default, Debug)]
pub struct Library {
    pub favorites: Vec<(PathBuf, String, bool)>,
    pub recent: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
    // 表示中のタグタブとパス配列を共有し、編集したタグだけを更新する。
    pub tags: BTreeMap<String, Arc<Vec<PathBuf>>>,
    pub tag_colors: BTreeMap<String, u32>,
    // 取り込んだタグは表示名を変えても tag: の固定キーを維持する。
    pub(super) tag_labels: BTreeMap<String, String>,
    rules: tag_edit::TagRules,
    pub(super) tag_import_pending: bool,
    pub(super) tag_import_error: Option<String>,
    tag_copy: Option<Arc<tag_writeback::Snapshot>>,
}
impl Library {
    // 未知の形式を「空」と解釈してそのまま書き戻さない。検証するのは自前の JSON のみ。
    fn validate(d: &Value) -> io::Result<()> {
        let invalid = |name: &str| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{name} の形式を確認してください"),
            )
        };
        let path_ok = |s: &Value| folder(s).is_some_and(|path| path.is_absolute());
        if let Some(favorites) = d.get("Favorites")
            && !favorites.as_array().is_some_and(|items| {
                items.iter().all(|f| {
                    favorite(&f["Path"]).is_some()
                        && f["Name"].is_string()
                        && f["IsPinned"].is_boolean()
                })
            })
        {
            return Err(invalid("Favorites"));
        }
        if let Some(tags) = d.get("Tags")
            && !tags.as_object().is_some_and(|tags| {
                tags.values().all(|list| {
                    list.as_array()
                        .is_some_and(|items| items.iter().all(path_ok))
                })
            })
        {
            return Err(invalid("Tags"));
        }
        if let Some(colors) = d.get("TagColors")
            && !colors.as_object().is_some_and(|colors| {
                colors
                    .values()
                    .all(|v| v.as_u64().is_some_and(|rgb| rgb <= 0xff_ffff))
            })
        {
            return Err(invalid("TagColors"));
        }
        if let Some(labels) = d.get("TagLabels")
            && !labels.as_object().is_some_and(|labels| {
                labels.iter().all(|(key, label)| {
                    d["Tags"].get(key).is_some()
                        && label.as_str().is_some_and(|s| !s.trim().is_empty())
                })
            })
        {
            return Err(invalid("TagLabels"));
        }
        tag_edit::TagRules::validate(d)
    }
    pub fn tag_label<'a>(&'a self, key: &'a str) -> &'a str {
        self.tag_labels.get(key).map(String::as_str).unwrap_or(key)
    }
    pub(super) fn favorite_label<'a>(&'a self, path: &'a Path, name: &'a str) -> &'a str {
        // 利用者が付けたお気に入りの別名は残す。
        match navigation::tag_key(path) {
            Some(key) if key == name => self.tag_label(key),
            _ => name,
        }
    }

    pub fn rename_tag(&mut self, key: &str, next: &str) -> bool {
        if self.can_edit(key).is_err() || next.trim().is_empty() || next.contains(char::is_control)
        {
            return false;
        }
        if self.tag_label(key) == next {
            return true;
        }
        let folded = next.to_lowercase();
        if self
            .tags
            .keys()
            .any(|other| other != key && self.tag_label(other).to_lowercase() == folded)
        {
            return false;
        }
        // tag: の後半は履歴・左右のタブ・お気に入りで共有する固定キー。
        // 旧 GPUI の TagLabels がない定義でも、パスや割り当てを移動しない。
        self.tag_labels.insert(key.to_owned(), next.to_owned());
        self.sort_tags();
        true
    }

    // 入力は表示名。改名前のキーと同じ名前で作り直しても、既存の定義に割り当てない。
    pub(super) fn find_or_create_tag(&mut self, text: &str) -> Option<String> {
        if text.trim().is_empty() || text.contains(char::is_control) {
            return None;
        }
        let folded = text.to_lowercase();
        let mut matches = self
            .tags
            .keys()
            .filter(|k| self.tag_label(k).to_lowercase() == folded);
        if let Some(key) = matches.next() {
            return matches.next().is_none().then(|| key.clone());
        }
        self.can_create().ok()?;
        let mut key = text.to_owned();
        let mut n = 1;
        while self.tags.contains_key(&key) {
            n += 1;
            key = format!("{text}#{n}");
        }
        self.tags.insert(key.clone(), Arc::default());
        self.tag_labels.insert(key.clone(), text.to_owned());
        self.sort_tags();
        Some(key)
    }

    /// ファイル ID の照合に成功した履歴だけを渡す。取り消しでは移動方向が逆になる。
    /// GPUI 専用のタグはパスで紐付くので、フォルダーなら配下の相対位置も維持する。
    pub(super) fn follow_tag_moves(&mut self, steps: &[Step], forward: bool) -> bool {
        self.follow_transfer(steps, forward, &[])
    }

    // 結合した親と「両方保持」で改名した子の移動を一緒に解決する。
    // 親のパスを先に書き換えると、子の実際の移動先が見つからなくなる。
    pub(super) fn follow_transfer(
        &mut self,
        steps: &[Step],
        forward: bool,
        extra: &[(PathBuf, PathBuf)],
    ) -> bool {
        if self.tags.is_empty() || (steps.is_empty() && extra.is_empty()) {
            return false;
        }
        let moves: HashMap<_, _> = steps
            .iter()
            .filter(|s| s.moves_tags())
            .map(|s| s.paths(forward))
            .chain(extra.iter().map(|(a, b)| (a.as_path(), b.as_path())))
            .filter(|(from, to)| from != to && to.to_str().is_some())
            .collect();
        if moves.is_empty() {
            return false;
        }
        let mut changed = false;
        for paths in self.tags.values_mut() {
            let mut destinations = HashMap::new();
            for index in 0..paths.len() {
                let path = &paths[index];
                // 完全一致から親へ遡る。文字列の前方一致だと「資料集」まで巻き込んでしまう。
                let Some((from, to)) = path.ancestors().find_map(|p| moves.get_key_value(p)) else {
                    continue;
                };
                let Ok(rest) = path.strip_prefix(from) else {
                    continue;
                };
                if rest
                    .components()
                    .any(|c| c == std::path::Component::ParentDir)
                {
                    continue;
                }
                let mut next = to.to_path_buf();
                next.extend(rest.components());
                destinations.insert(next.clone(), false);
                // 反対ペインで表示中でも、該当パスがなければ一覧を複製しない。
                Arc::make_mut(paths)[index] = next;
            }
            if !destinations.is_empty() {
                changed = true;
                // 移動先に同じタグの古い記録があった場合も表示は 1 件にする。
                Arc::make_mut(paths).retain(|path| {
                    destinations
                        .get_mut(path)
                        .is_none_or(|seen| !std::mem::replace(seen, true))
                });
            }
        }
        changed
    }
    pub const COLORS: [u32; 8] = [
        0x398bf7, 0x8b5cf6, 0xef4444, 0xe8a015, 0x23b966, 0x10abb2, 0xdf5588, 0x8290a5,
    ];
    pub fn tag_color(&self, name: &str) -> u32 {
        self.tag_colors
            .get(name)
            .copied()
            .unwrap_or(Self::COLORS[0])
    }
    pub fn load(data: &Value) -> Self {
        let paths = |v: &Value| {
            rows(v)
                .iter()
                .filter_map(folder)
                .filter(|p| p.is_absolute())
                .collect::<Vec<_>>()
        };
        let mut seen = HashSet::new();
        let favorites = rows(&data["Favorites"])
            .iter()
            .filter_map(|f| {
                let path = values::normalize(favorite(&f["Path"])?);
                if !seen.insert(values::favorite_key(&path).ok()?) {
                    return None;
                }
                let label = f["Name"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| navigation::location_name(&path).into_owned());
                Some((path.into_owned(), label, flag(&f["IsPinned"], true)))
            })
            .collect();
        let tags = data["Tags"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, v)| (name.clone(), Arc::new(paths(v))))
            .collect();
        let mut lib = Self {
            favorites,
            recent: paths(&data["QuickAccessRecentFolderPaths"]),
            files: paths(&data["RecentFiles"]),
            tag_colors: serde_json::from_value(data["TagColors"].clone()).unwrap_or_default(),
            tag_labels: serde_json::from_value(data["TagLabels"].clone()).unwrap_or_default(),
            rules: tag_edit::TagRules::load(data),
            tags,
            ..Default::default()
        };
        lib.sort_tags();
        lib
    }
    fn save(&self, v: &mut Value) -> io::Result<()> {
        // 将来の版が付けた項目も、並べ替え・改名後に同じお気に入りへ戻す。
        // 配列の添字では別のパスへ誤って移すため、取り込み時と同じキーを使う。
        let mut extended = HashMap::new();
        for row in rows(&v["Favorites"]) {
            if row.as_object().is_some_and(|fields| {
                fields
                    .keys()
                    .any(|k| !matches!(k.as_str(), "Path" | "Name" | "IsPinned"))
            }) && let Some(path) = favorite(&row["Path"])
            {
                extended
                    .entry(values::favorite_key(&values::normalize(path))?)
                    .or_insert(row);
            }
        }
        v["Favorites"] = Value::Array(
            self.favorites
                .iter()
                .map(|(path, name, pin)| {
                    let mut row = if extended.is_empty() {
                        Value::Null
                    } else {
                        extended
                            .remove(&values::favorite_key(&values::normalize(path))?)
                            .cloned()
                            .unwrap_or_default()
                    };
                    row["Path"] = json!(path.to_str().ok_or_else(json_file::invalid)?);
                    row["Name"] = json!(name);
                    row["IsPinned"] = json!(pin);
                    Ok(row)
                })
                .collect::<io::Result<Vec<_>>>()?,
        );
        v["QuickAccessRecentFolderPaths"] = serde_json::to_value(&self.recent)?;
        v["RecentFiles"] = serde_json::to_value(&self.files)?;
        if self.tag_copy.is_some() {
            return Ok(());
        }
        // 初回読込を待たずに終了しても、次回「空のタグを保存済み」と判断させない。
        if self.tags.is_empty() && (self.tag_import_pending || self.tag_import_error.is_some()) {
            return Ok(());
        }
        v["Tags"] = Value::Object(
            self.tags
                .iter()
                .map(|(name, paths)| Ok((name.clone(), serde_json::to_value(paths.as_slice())?)))
                .collect::<io::Result<_>>()?,
        );
        v["TagColors"] = serde_json::to_value(&self.tag_colors)?;
        v["TagLabels"] = serde_json::to_value(&self.tag_labels)?;
        self.rules.save(v)
    }
    pub fn remember(list: &mut Vec<PathBuf>, path: PathBuf) {
        if path.is_absolute() {
            list.retain(|p| p != &path);
            list.insert(0, path);
            list.truncate(20);
        }
    }
}

pub struct Saved {
    pub pages: Vec<Page>,
    pub active: usize,
    pub groups: BTreeMap<u64, Group>,
}
impl Saved {
    pub fn new(path: PathBuf) -> Self {
        Self {
            pages: vec![Page::new(1, path)],
            active: 0,
            groups: Default::default(),
        }
    }
    pub fn load(data: &Value, prefix: &str) -> Option<Self> {
        if rows(&data[format!("{prefix}TabPaths")]).len() > MAX_TABS {
            return None;
        }
        let extra = &data[format!("{prefix}TabView")];
        let layout = &data[format!("{prefix}GPUIColumns")];
        let mut next_id = 0;
        let pane = values::pane(
            data,
            prefix,
            &mut None,
            &mut Vec::new(),
            |i, path, group, locked| {
                next_id += 1;
                let mut page = Page::new(next_id, path.to_owned());
                let t = &mut page.tab;
                t.locked = locked;
                t.group = group;
                let extra = &extra[i];
                page.list_style = super::columns::TabStyle::from_json(&extra["Display"], layout);
                t.show_hidden = flag(&extra["Hidden"], false);
                super::grouping::read(t, &extra["GroupBy"], &page.list_style);
                t.filter = extra["Filter"].as_str().unwrap_or_default().to_owned();
                let column = match extra["Sort"].as_u64() {
                    Some(1) => Column::Modified,
                    Some(2) => Column::Kind,
                    Some(3) => Column::Size,
                    Some(4) => Column::Created,
                    Some(6) => Column::Tags,
                    _ => Column::Name,
                };
                t.sort = Sort {
                    column,
                    descending: flag(&extra["Desc"], false),
                };
                page.restore_y = num(&extra["Offset"], 0., 0., 1e9);
                page
            },
        )?;
        Some(Self {
            pages: pane.tabs,
            active: pane.active,
            groups: pane.groups,
        })
    }

    // パスと対応するロック・グループ・選択位置を同じ順番で書く。
    // 仮想パスも正規化せず、WPF から受け取ったキーの表記をそのまま残す。
    pub(super) fn store(
        data: &mut Value,
        prefix: &str,
        pages: &[Page],
        active: usize,
        groups: &BTreeMap<u64, Group>,
    ) -> io::Result<()> {
        if pages.len() > MAX_TABS || active >= pages.len() {
            return Err(json_file::invalid());
        }
        let groups=groups.iter().map(|(id,g)|{
            let [r,gc,b]=g.color;
            json!({"Id":id.to_string(),"Header":g.name,"Color":format!("#FF{r:02X}{gc:02X}{b:02X}"),"IsExpanded":g.expanded})
        }).collect::<Vec<_>>();
        data[format!("{prefix}TabGroups")] = json!(groups);
        let mut paths = Vec::new();
        let mut locks = Vec::new();
        let mut ids = Vec::new();
        let mut view = Vec::new();
        for page in pages {
            let t = &page.tab;
            paths.push(t.path().to_str().ok_or_else(json_file::invalid)?);
            locks.push(t.locked);
            ids.push(t.group.map(|id| id.to_string()));
            let offset = if page.restore_y > 0. {
                page.restore_y
            } else {
                -f32::from(page.scroll.0.borrow().base_handle.offset().y)
            };
            view.push(json!({
                "Sort":t.sort.column as u8, "Desc":t.sort.descending, "Filter":t.filter, "Hidden":t.show_hidden,
                "Offset":offset, "Display":page.list_style.to_json(),"GroupBy":super::grouping::write(t.by)
            }));
        }
        data[format!("{prefix}TabPaths")] = json!(paths);
        data[format!("{prefix}TabLocks")] = json!(locks);
        data[format!("{prefix}TabGroupIds")] = json!(ids);
        data[format!("{prefix}TabView")] = json!(view);
        data[format!("Selected{prefix}TabIndex")] = json!(active);
        Ok(())
    }
}

impl Explorer {
    pub fn scheme(data: &Value) -> Scheme {
        Scheme::read_shared(data, Scheme::default())
    }
    fn save_pane(&self, data: &mut Value, prefix: &str) -> io::Result<()> {
        Saved::store(data, prefix, &self.pages, self.active, &self.tab_ui.groups)?;
        data[format!("{prefix}GPUIColumns")] = self.columns.to_json();
        data[if self.layout.secondary {
            "RightSideTabWidth"
        } else {
            "LeftSideTabWidth"
        }] = json!(self.layout.tab_width);
        Ok(())
    }
    fn save_ui(&self, mut d: Value, cx: &App) -> io::Result<Value> {
        self.background.write_shared(&mut d);
        self.general.save(&mut d);
        d["TabDisplayMode"] = json!(u8::from(self.vertical));
        d["Theme"] = json!(match self.dark {
            None => "System",
            Some(true) => "Dark",
            Some(false) => "Light",
        });
        d["ThemeColorName"] = json!(self.scheme.key);
        for (key, color) in [
            ("ThemeColorCode", self.scheme.main),
            ("ThemeSecondaryColorCode", self.scheme.bar),
            ("ThemeThirdColorCode", self.scheme.secondary),
        ] {
            d[key] = json!(format!("#{:06X}", color.0));
        }
        d["LanguageCode"] = json!(crate::language::current().code());
        d["IsNavigationPaneOpen"] = json!(self.sidebar);
        d["SidebarWidth"] = json!(self.layout.sidebar_width);
        if self.profile.preferences_only {
            // 独立起動の一覧設定は、読み込んだ側に戻す。タブや窓の位置は起動前のまま。
            let key = if flag(&self.profile.data["IsSplitPaneEnabled"], false) {
                "LeftPaneGPUIColumns"
            } else {
                "GPUIColumns"
            };
            d[key] = self.columns.to_json();
            if let Some(right) = &self.layout.right {
                d["RightPaneGPUIColumns"] = right.read(cx).columns.to_json();
            }
        } else {
            d["IsSplitPaneEnabled"] = json!(self.layout.shown);
            d["Ratio"] = json!(self.layout.ratio);
            d["RightActive"] = json!(self.layout.right_active);
            if let Some(state) = self.layout.bounds {
                self.profile.save_placement(&mut d, state, cx);
            }
            self.save_pane(&mut d, if self.layout.shown { "LeftPane" } else { "" })?;
            if let Some(right) = &self.layout.right {
                right.read(cx).save_pane(&mut d, "RightPane")?;
            }
        }
        Ok(d)
    }
    pub fn setup_appearance(&mut self, d: &Value) {
        self.general = super::general::General::load(d);
        self.background.read_shared(d);
        self.vertical = flag(&d["TabDisplayMode"], d["TabDisplayMode"] != "Top");
        self.sidebar = flag(&d["IsNavigationPaneOpen"], true);
        self.dark = match d["Theme"].as_str() {
            Some("Dark") => Some(true),
            Some("Light") => Some(false),
            _ => None,
        };
        self.scheme = Self::scheme(d);
        self.layout.sidebar_width = num(&d["SidebarWidth"], 200., 160., 480.);
        self.layout.tab_width = num(
            &d[if self.layout.secondary {
                "RightSideTabWidth"
            } else {
                "LeftSideTabWidth"
            }],
            172.,
            96.,
            320.,
        );
        self.layout.ratio = num(&d["Ratio"], 0.5, 0.2, 0.8);
        let prefix = if self.layout.secondary {
            "RightPane"
        } else if flag(&d["IsSplitPaneEnabled"], false) {
            "LeftPane"
        } else {
            ""
        };
        let saved = &d[format!("{prefix}GPUIColumns")];
        self.columns =
            super::columns::Columns::from_json(if saved.is_object() { saved } else { d });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_writer_preserves_previous_session_and_allows_retry() -> io::Result<()> {
        use std::{env, fs, process};
        const CHILD: &str = "FAST_EXPLORER_TEST_INTERRUPTED_WRITER";
        let previous = json!({"TabPaths":["tag:確認"],"Theme":"Dark","Future":{"value":3}});
        let mut next = previous.clone();
        next["Theme"] = json!("Light");
        if let Some(folder) = env::var_os(CHILD) {
            // この試験の子プロセスだけ。排他を取得し原本を読んだ直後に、
            // デストラクターや通常の終了処理を経由せずに終了する。
            let folder = PathBuf::from(folder);
            assert_eq!(folder, env::current_dir()?);
            let mut session = Profile::read(&folder)?;
            assert_eq!(session.original.as_ref(), &previous);
            session.write_checked(next, || process::exit(77))?;
            panic!("保存処理に到達できませんでした");
        }
        let dir = tempfile::tempdir()?;
        let path = dir.path().join(FILE);
        let mut session = Profile::read(dir.path())?;
        session.write(previous)?;
        let bytes = fs::read(&path)?;
        let status = process::Command::new(env::current_exe()?)
            .args(["--exact", "gui::profile::tests::interrupted_writer_preserves_previous_session_and_allows_retry"])
            .current_dir(dir.path())
            .env(CHILD, dir.path())
            .env("FAST_EXPLORER_SETTINGS_DIR", dir.path())
            .env("FAST_EXPLORER_GPUI_TEST_TAG_WRITES", "0")
            .status()?;
        assert_eq!(status.code(), Some(77));
        assert_eq!(fs::read(&path)?, bytes);
        session.write(next.clone())?;
        assert_eq!(Profile::read(dir.path())?.original.as_ref(), &next);
        Ok(())
    }

    #[test]
    fn denied_session_replacement_preserves_bytes_and_retry_base() -> io::Result<()> {
        use std::{fs, os::windows::fs::OpenOptionsExt};
        use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join(FILE);
        let mut session = Profile::read(dir.path())?;
        let previous = json!({"TabPaths":["tag:資料"],"Theme":"Dark"});
        session.write(previous.clone())?;
        let bytes = fs::read(&path)?;
        let mut next = previous.clone();
        next["Theme"] = json!("Light");
        // 読み取りは許可し、一時ファイルを原本に置き換える段階だけ失敗させる。
        let lock = fs::File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .open(&path)?;
        let error = session.write(next.clone()).unwrap_err();
        assert!(matches!(error.raw_os_error(), Some(5 | 32 | 33)), "{error}");
        assert_eq!(session.original.as_ref(), &previous);
        assert_eq!(fs::read(&path)?, bytes);
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        drop(lock);
        session.write(next.clone())?;
        assert_eq!(Profile::read(dir.path())?.original.as_ref(), &next);
        Ok(())
    }

    #[test]
    fn last_detached_window_saves_shared_changes_with_the_original_panes() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut root = Profile::read(dir.path())?;
        root.data = json!({
            "IsSplitPaneEnabled": true, "LeftPaneTabPaths": ["C:\\a"], "RightPaneTabPaths": ["C:\\b"]
        });
        let mut shared = Workspace::default();
        let child = shared.library.clone();
        let grandchild = child.clone();
        shared.capture(root)?;
        child
            .borrow_mut()
            .favorites
            .push((r"C:\work".into(), "資料".into(), true));
        drop(child);
        grandchild
            .borrow_mut()
            .tags
            .insert("品質".into(), Arc::new(vec![r"C:\work".into()]));
        drop(grandchild);
        assert!(!dir.path().join(FILE).exists());
        shared.flush()?;
        let saved = Profile::read(dir.path())?;
        assert_eq!(saved.data["LeftPaneTabPaths"][0], r"C:\a");
        assert_eq!(saved.data["RightPaneTabPaths"][0], r"C:\b");
        assert_eq!(saved.data["Favorites"][0]["Name"], "資料");
        assert_eq!(saved.data["Tags"]["品質"][0], r"C:\work");
        Ok(())
    }

    #[test]
    fn delayed_save_rejects_replacement_and_a_newer_session_on_disk() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut shared = Workspace::default();
        shared.capture(Profile::read(dir.path())?)?;
        assert!(shared.capture(Profile::empty()).is_err());
        Profile::read(dir.path())?.write(json!({"Theme":"Dark"}))?;
        assert!(shared.flush().is_err());
        assert!(shared.session.is_some());
        assert!(shared.flush().is_err());
        assert_eq!(Profile::read(dir.path())?.data, json!({"Theme":"Dark"}));
        Ok(())
    }

    #[test]
    fn independent_launch_keeps_the_settings_path_but_not_the_tabs() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut normal = Profile::read(dir.path())?;
        assert_eq!(normal.session_path(), Some(dir.path().join(FILE).as_path()));
        for arg in [r"C:\資料", "--new-window", "--single-tab"] {
            let launch = crate::gui::window::Launch::parse([arg.into()].into_iter())?;
            let (_, split, _) = launch.open(&mut normal);
            assert!(!split && normal.preferences_only);
            normal.forget_right_tabs();
            assert!(normal.data.get("RightPaneTabPaths").is_none());
            assert_eq!(normal.session_path(), Some(dir.path().join(FILE).as_path()));
        }
        assert!(Profile::empty().session_path().is_none());
        Ok(())
    }

    #[test]
    fn imported_colors_coordinates_and_virtual_favorites_survive_first_save() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let settings = dir.path().join("window_settings.json");
        let favorites = dir.path().join("favorites.json");
        let shared = json!({
            "TabPaths":["tag:品質",null],"TabLocks":["1","false"],"SelectedTabIndex":"1",
            "QuickAccessRecentFoldersMaxCount":"4",
            "ThemeColorName":"Blue","ThemeColorCode":"#FF123456",
            "ThemeSecondaryColorCode":"#334455","ThemeThirdColorCode":"#ABCDEF",
            "FolderSortMode":"Explorer",
            "Left":"-1200.5","Top":54
        })
        .to_string();
        let items = json!([
            {"Path":r"C:\作業\..\資料", "Name":"文書", "IsPinned":"0"},
            {"Path":r"c:\資料", "Name":"重複"},
            {"Path":"tag:品質/管理", "IsPinned":1},
            {"Path":r"tag:品質\管理", "IsPinned":"false"},
            {"Path":navigation::BIN, "Name":"ごみ箱"}
        ])
        .to_string();
        std::fs::write(&settings, &shared)?;
        std::fs::write(&favorites, format!("\u{feff}{items}"))?;
        let mut profile = Profile::read(dir.path())?;
        assert!(profile.warning.is_none());
        let pane = Saved::load(&profile.data, "").unwrap();
        assert!(pane.pages[0].tab.locked);
        assert_eq!(pane.active, 1);
        assert_eq!(profile.data["X"], -1200.5);
        assert!(crate::gui::general::General::explorer_order(&profile.data));
        assert_eq!(profile.data["Y"], 54.0);
        assert_eq!(
            crate::gui::general::General::load(&profile.data).recent_folders,
            4
        );
        let color = Explorer::scheme(&profile.data);
        assert_eq!(
            (color.main.0, color.bar.0, color.secondary.0),
            (0x123456, 0x334455, 0xabcdef)
        );
        let lib = Library::load(&profile.data);
        assert_eq!(lib.favorites.len(), 4);
        assert_eq!(
            lib.favorites[0],
            (PathBuf::from(r"C:\資料"), "文書".to_owned(), false)
        );
        assert!(lib.favorites[1].2 && !lib.favorites[2].2);
        assert_eq!(lib.favorites[1].0.to_str(), Some("tag:品質/管理"));
        assert_eq!(lib.favorites[2].0.to_str(), Some(r"tag:品質\管理"));
        let mut data = profile.data.clone();
        lib.save(&mut data)?;
        profile.write(data)?;
        let saved = Profile::read(dir.path())?;
        assert_eq!(Library::load(&saved.data).favorites, lib.favorites);
        assert_eq!(std::fs::read_to_string(settings)?, shared);
        assert_eq!(
            std::fs::read_to_string(favorites)?,
            format!("\u{feff}{items}")
        );
        Ok(())
    }

    #[test]
    fn future_favorite_fields_follow_their_path_across_reorder_and_another_save() -> io::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let mut profile = Profile::read(dir.path())?;
        profile.write(json!({
            "KeepRunningInBackground": true,
            "Future": {"Display": "custom"},
            "Favorites": [
                {"Path": r"C:\資料", "Name":"仕事", "IsPinned":false, "Extension":{"Code":7}},
                {"Path": "tag:検査/品質", "Name":"タグ", "IsPinned":true, "Extra":1},
                {"Path": r"tag:検査\品質", "Name":"タグ2", "IsPinned":true, "Extra":2}
            ]
        }))?;
        let mut profile = Profile::read(dir.path())?;
        let mut library = Library::load(&profile.data);
        library.favorites.reverse();
        library.favorites[2] = (r"c:\資料".into(), "変更".into(), true);
        let mut next = profile.data.clone();
        library.save(&mut next)?;
        profile.write(next)?;
        let saved = Profile::read(dir.path())?.data;
        assert_eq!(saved["KeepRunningInBackground"], true);
        assert_eq!(saved["Future"]["Display"], "custom");
        assert_eq!(saved["Favorites"][0]["Extra"], 2);
        assert_eq!(saved["Favorites"][1]["Extra"], 1);
        assert_eq!(saved["Favorites"][2]["Extension"]["Code"], 7);
        assert_eq!(saved["Favorites"][2]["Name"], "変更");
        assert_eq!(saved["Favorites"][2]["IsPinned"], true);
        Ok(())
    }

    #[test]
    fn home_import_uses_shared_ranking_only_on_first_load() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("window_settings.json");
        let original = json!({
            "QuickAccessRecentFoldersMaxCount":"2",
            "QuickAccessRecentFolderPaths":[r"C:\古い一覧"],
            "QuickAccessFolderUsages":[
                {"Path":r"C:\資料\", "AccessCount":"3", "LastAccessedUtcTicks":"20"},
                {"Path":r"c:\資料", "AccessCount":2, "LastAccessedUtcTicks":10},
                {"Path":r"C:\新着", "AccessCount":4, "LastAccessedUtcTicks":70},
                {"Path":r"C:\作業", "AccessCount":4, "LastAccessedUtcTicks":50}
            ]
        })
        .to_string();
        std::fs::write(&source, &original)?;
        let mut profile = Profile::read(dir.path())?;
        assert!(profile.warning.is_none());
        let mut lib = Library::load(&profile.data);
        assert_eq!(
            lib.recent,
            [r"C:\資料", r"C:\新着", r"C:\作業"].map(PathBuf::from)
        );
        Library::remember(&mut lib.recent, PathBuf::from(r"C:\今回"));
        let mut next = profile.data.clone();
        lib.save(&mut next)?;
        profile.write(next)?;
        let saved = Profile::read(dir.path())?;
        assert_eq!(Library::load(&saved.data).recent, lib.recent);
        assert!(saved.data.get("QuickAccessFolderUsages").is_none());
        assert_eq!(std::fs::read_to_string(source)?, original);
        Ok(())
    }

    #[test]
    fn damaged_optional_data_cannot_replace_a_partially_restored_session() -> io::Result<()> {
        for (settings, favorites, expected) in [
            (
                json!({"TabPaths":["tag:品質"],"QuickAccessFolderUsages":[{"Path":r"C:\A","AccessCount":"?"}]}),
                "[]",
                "QuickAccessFolderUsages.AccessCount",
            ),
            (json!({"TabPaths":["tag:品質"]}), "{", "favorites.json"),
            (
                json!({"TabPaths":["tag:品質"]}),
                r#"[{"Path":"private:?"}]"#,
                "favorites.json[0].Path",
            ),
            (
                json!({"TabPaths":["tag:品質"],"TabGroupIds":["unknown"]}),
                "[]",
                "TabGroupIds[0]",
            ),
            (
                json!({"TabPaths":["tag:品質"],"TabLocks":["??"]}),
                "[]",
                "TabLocks[0]",
            ),
            (
                json!({"TabPaths":["tag:品質"],"IsSplitPaneEnabled":true,"LeftPaneTabPaths":["tag:品質"]}),
                "[]",
                "RightPaneTabPaths",
            ),
        ] {
            let dir = tempfile::tempdir()?;
            std::fs::write(
                dir.path().join("window_settings.json"),
                settings.to_string(),
            )?;
            std::fs::write(dir.path().join("favorites.json"), favorites)?;
            let mut profile = Profile::read(dir.path())?;
            assert!(profile.warning.as_deref().unwrap().contains(expected));
            let pane = Saved::load(&profile.data, "").unwrap();
            assert_eq!(pane.pages[0].tab.path().to_str(), Some("tag:品質"));
            profile.write(json!({"TabPaths":[null]}))?;
            assert!(!dir.path().join(FILE).exists());
        }
        Ok(())
    }

    #[test]
    fn wpf_virtual_tabs_round_trip_both_panes_without_the_tag_database() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("window_settings.json");
        let left = [
            r"C:\先頭",
            "",
            navigation::BIN,
            navigation::NETWORK,
            r"\\server",
            r"\\server\share",
            "//server",
            "TaG:Work",
            "tag:作業/資料",
            "tag:%TEMP%",
            "tag:未登録😀",
            r"D:\前",
            "tag:品質",
            r"D:\後",
        ];
        let mut locks = vec![false; left.len()];
        locks[12] = true;
        let mut groups = vec![Value::Null; left.len()];
        groups[12] = json!("g");
        groups[13] = json!("g");
        let wpf = json!({
            "IsSplitPaneEnabled":true,
            "LeftPaneTabPaths":left, "LeftPaneTabLocks":locks, "SelectedLeftPaneTabIndex":12,
            "LeftPaneTabGroups":[{"Id":"g","Header":"検査","IsExpanded":true}],
            "LeftPaneTabGroupIds":groups,
            "RightPaneTabPaths":["TaG:右","tag:未登録😀"],
            "SelectedRightPaneTabIndex":1, "RightPaneTabLocks":[false,true]
        })
        .to_string();
        std::fs::write(&source, &wpf)?;
        let mut profile = Profile::read(dir.path())?;
        let mut data = profile.data.clone();
        for prefix in ["LeftPane", "RightPane"] {
            let restored = Saved::load(&data, prefix).unwrap();
            assert!(restored.pages[restored.active].tab.locked);
            Saved::store(
                &mut data,
                prefix,
                &restored.pages,
                restored.active,
                &restored.groups,
            )?;
        }
        profile.write(data)?;
        let reopened = Profile::read(dir.path())?;
        assert!(reopened.warning.is_none());
        assert!(reopened.data["IsSplitPaneEnabled"].as_bool().unwrap());
        assert_eq!(reopened.data["LeftPaneTabPaths"], json!(left));
        let restored = Saved::load(&reopened.data, "LeftPane").unwrap();
        assert_eq!((restored.pages.len(), restored.active), (14, 12));
        let active = &restored.pages[12].tab;
        assert!(active.locked && active.group == Some(1) && !active.needs_load());
        assert_eq!(navigation::location_name(active.path()), "品質");
        assert_eq!(restored.pages[13].tab.group, Some(1));
        assert_eq!(restored.groups[&1].name, "検査");
        let right = Saved::load(&reopened.data, "RightPane").unwrap();
        assert_eq!((right.pages.len(), right.active), (2, 1));
        assert_eq!(right.pages[1].tab.path().to_str(), Some("tag:未登録😀"));
        assert_eq!(std::fs::read_to_string(source)?, wpf);
        Ok(())
    }

    #[test]
    fn unknown_locations_do_not_disable_other_tabs_or_overwrite_the_session() -> io::Result<()> {
        for filename in [FILE, "window_settings.json"] {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join(filename);
            let text = json!({
                "TabPaths":[null,"unknown:private","tag:品質"],
                "TabLocks":[false,false,true], "SelectedTabIndex":2
            })
            .to_string();
            std::fs::write(&path, &text)?;
            let mut profile = Profile::read(dir.path())?;
            assert!(profile.warning.as_deref().unwrap().contains("TabPaths[1]"));
            let saved = Saved::load(&profile.data, "").unwrap();
            assert_eq!((saved.pages.len(), saved.active), (2, 1));
            assert!(saved.pages[1].tab.locked);
            profile.write(json!({"TabPaths":[null]}))?;
            assert_eq!(std::fs::read_to_string(path)?, text);
            if filename != FILE {
                assert!(!dir.path().join(FILE).exists());
            }
        }
        Ok(())
    }

    #[test]
    fn read_parallel_arrays_preserves_indices_and_locks() {
        let v = json!({"LeftPaneTabPaths":[null,r"C:\資料","relative",r"C:\別"],"LeftPaneTabGroups":[{"Header":"グループ","Color":"#ff336699","Id":"x","IsExpanded":false}],"LeftPaneTabGroupIds":[null,"x",null,"x"],"LeftPaneTabLocks":[false,true],"SelectedLeftPaneTabIndex":3});
        let s = Saved::load(&v, "LeftPane").unwrap();
        assert_eq!((s.pages.len(), s.active), (3, 2));
        assert!(s.pages[1].tab.locked);
        assert_eq!(s.pages[2].tab.group, Some(1));
        assert!(!s.groups[&1].expanded);
        assert_eq!(s.groups[&1].color, [51, 102, 153]);
    }
    #[test]
    fn do_not_convert_a_damaged_library_to_an_empty_one() {
        for value in [
            json!({"Tags":{"資料":[42]}}),
            json!({"TagColors":{"資料":"blue"}}),
            json!({"Favorites":[{"Path":null}]}),
        ] {
            assert!(Library::validate(&value).is_err());
        }
        assert!(Library::validate(&json!({"Favorites":[],"Tags":{}})).is_ok());
    }
    #[test]
    fn invalid_path_array_cannot_be_saved_over() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join(FILE);
        let document = br#"{"TabPaths":[null,{"Path":42}]}"#;
        std::fs::write(&file, document)?;
        assert!(Profile::read(dir.path()).is_err());
        assert_eq!(std::fs::read(file)?, document);
        Ok(())
    }
    #[test]
    fn tag_rename_keeps_members_and_does_not_overwrite_other_tags() -> io::Result<()> {
        let mut lib = Library::load(
            &json!({"Tags":{"資料":[r"C:\demo.txt"],"作業":[]},"TagColors":{"資料":42}}),
        );
        assert!(!lib.rename_tag("資料", "作業"));
        assert!(lib.rename_tag("資料", "文書"));
        let mut data = json!({});
        lib.save(&mut data)?;
        let loaded = Library::load(&data);
        assert_eq!(loaded.tag_label("資料"), "文書");
        assert_eq!(loaded.tag_color("資料"), 42);
        assert_eq!(loaded.favorite_label(Path::new("tag:資料"), "資料"), "文書");
        assert_eq!(loaded.favorite_label(Path::new("tag:資料"), "別名"), "別名");
        assert!(!loaded.tags.contains_key("文書"));
        assert_eq!(
            loaded.tags["資料"].as_slice(),
            [PathBuf::from(r"C:\demo.txt")]
        );
        Ok(())
    }

    #[test]
    fn tag_input_never_assigns_by_an_old_key_or_an_ambiguous_label() {
        let mut lib = Library::default();
        let old = lib.find_or_create_tag("資料").unwrap();
        assert!(lib.rename_tag(&old, "文書"));
        assert_eq!(lib.find_or_create_tag("文書").as_ref(), Some(&old));
        let new = lib.find_or_create_tag("資料").unwrap();
        assert_ne!(old, new);
        assert_eq!(lib.tag_label(&new), "資料");
        assert!(lib.rename_tag(&new, "Work"));
        assert!(!lib.rename_tag(&old, "WORK"));
        lib.tag_labels.insert(old, "work".into());
        assert!(lib.find_or_create_tag("Work").is_none());
        assert_eq!(lib.tags.len(), 2);
    }

    fn confirmed_move(old: &Path, new: &Path) -> io::Result<Step> {
        use crate::journal::{ParentCache, Version};
        let pending = ParentCache::default()
            .prepare(old, new, Version::read(old)?)
            .ok_or_else(|| io::Error::other("親フォルダーを確認できません"))?;
        std::fs::rename(old, new)?;
        assert!(pending.confirmed());
        Ok(pending)
    }

    #[test]
    fn file_tags_follow_confirmed_rename_undo_and_redo_only() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let old = dir.path().join("初稿.txt");
        let new = dir.path().join("校正済み.txt");
        std::fs::write(&old, b"original")?;
        let mut lib = Library::load(&json!({"Tags":{"資料":[old],"作業":[old]}}));
        let steps = [confirmed_move(&old, &new)?];
        assert!(lib.follow_tag_moves(&steps, true));
        let mut value = json!({});
        lib.save(&mut value)?;
        let mut lib = Library::load(&value);
        assert_eq!(lib.tags["資料"].as_slice(), std::slice::from_ref(&new));
        let undo = crate::journal::replay(&steps, false);
        assert!(lib.follow_tag_moves(&undo.done, false));
        assert_eq!(lib.tags["作業"].as_slice(), [old]);
        let redo = crate::journal::replay(&undo.done, true);
        assert!(lib.follow_tag_moves(&redo.done, true));
        assert_eq!(lib.tags["資料"].as_slice(), std::slice::from_ref(&new));

        // 同名の別ファイルを置いても、失敗した取り消しでタグのパスは変えない。
        std::fs::rename(&new, dir.path().join("original.txt"))?;
        std::fs::write(&new, b"original")?;
        let rejected = crate::journal::replay(&redo.done, false);
        assert!(rejected.done.is_empty());
        assert!(!lib.follow_tag_moves(&rejected.done, false));
        assert_eq!(lib.tags["作業"].as_slice(), [new]);
        Ok(())
    }

    #[test]
    fn folder_tags_move_descendants_but_not_similar_names() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let old = dir.path().join("資料");
        let new = dir.path().join("保管");
        let other = dir.path().join("資料集");
        std::fs::create_dir(&old)?;
        std::fs::write(old.join("子.txt"), b"test")?;
        let mut lib =
            Library::load(&json!({"Tags":{"資料":[old, old.join("子.txt"), other, new]}}));
        assert!(lib.follow_tag_moves(&[confirmed_move(&old, &new)?], true));
        assert_eq!(
            lib.tags["資料"].as_slice(),
            [new.clone(), new.join("子.txt"), other]
        );
        Ok(())
    }
    #[test]
    fn competing_writer_and_invalid_source_are_protected() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let wpf = dir.path().join("window_settings.json");
        std::fs::write(&wpf, b"{")?;
        assert!(Profile::read(dir.path()).is_err());
        std::fs::write(&wpf, br#"{"TabPaths":[null]}"#)?;
        let mut a = Profile::read(dir.path())?;
        let mut b = Profile::read(dir.path())?;
        a.write(json!({"a":1}))?;
        assert!(b.write(json!({"b":2})).is_err());
        assert_eq!(std::fs::read(&wpf)?, br#"{"TabPaths":[null]}"#);
        Ok(())
    }
}
