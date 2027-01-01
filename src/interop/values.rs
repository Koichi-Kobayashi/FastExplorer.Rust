//! WPF と両方の Rust UI が使う JSON の読み取り規則。ファイルや描画の状態は持たない。
use super::file::{self, invalid};
use fast_explorer::navigation::virtual_place;
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    io,
    path::{Component, Path, PathBuf},
};

// 共有 JSON は PascalCase の Value を項目ごとに読む。互換のある文字列表現も
// 受け付けるが、読み込んだだけでは元のノードを置き換えない。
pub fn unsigned(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

// WPF は数値、数値文字列、列挙名のどの形式でも保存し得る。
pub fn enumeration(value: &Value, names: &[&str]) -> Option<u64> {
    unsigned(value).or_else(|| {
        let name = value.as_str()?;
        names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))
            .map(|i| i as u64)
    })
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

pub(crate) fn normalize(path: &Path) -> Cow<'_, Path> {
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
pub(crate) enum FavoriteKey {
    Folder(PathBuf),
    // tag:a/b と tag:a\b は別のタグ。Path にすると同じと判定されてしまう。
    Virtual(String),
}

pub(crate) fn favorite_key(path: &Path) -> io::Result<FavoriteKey> {
    let text = file::upper(path.to_str().ok_or_else(invalid)?);
    Ok(if virtual_place(path).is_some() {
        FavoriteKey::Virtual(text)
    } else {
        FavoriteKey::Folder(text.into())
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub color: [u8; 3],
    pub expanded: bool,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            name: "新しいグループ".into(),
            color: [30, 144, 255],
            expanded: true,
        }
    }
}

pub fn color(text: &str) -> Option<[u8; 3]> {
    // WPF の FastColorConverter は # なしの RRGGBB / AARRGGBB も受け付ける。
    let raw = text.strip_prefix('#').unwrap_or(text);
    if !matches!(raw.len(), 6 | 8) || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(raw, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

// 値にファイル名などが含まれるので、最初の問題のプロパティと理由だけを残す。
pub(super) fn warn(issue: &mut Option<String>, key: &str, reason: &str) {
    issue.get_or_insert_with(|| format!("window_settings.json の {key}（{reason}）"));
}

pub(crate) fn flag(v: &Value, fallback: bool, issue: &mut Option<String>, key: &str) -> bool {
    if v.is_null() {
        return fallback;
    }
    boolean(v).unwrap_or_else(|| {
        warn(issue, key, "真偽値が必要です");
        fallback
    })
}

fn group_info(
    rows: &[Value],
    key: &str,
    issue: &mut Option<String>,
) -> (BTreeMap<u64, Group>, BTreeMap<String, u64>) {
    let mut groups = BTreeMap::new();
    let mut ids = BTreeMap::new();
    for (index, g) in rows.iter().enumerate() {
        let id = (index + 1) as u64;
        let Some(name) = g["Id"].as_str().filter(|s| !s.is_empty()) else {
            warn(issue, &format!("{key}[{index}].Id"), "ID がありません");
            continue;
        };
        if ids.contains_key(name) {
            warn(issue, &format!("{key}[{index}].Id"), "ID が重複しています");
            continue;
        }
        ids.insert(name.to_owned(), id);
        let mut group = Group::default();
        if let Some(header) = g["Header"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && !s.contains(char::is_control))
        {
            group.name = header.to_owned();
        } else {
            warn(
                issue,
                &format!("{key}[{index}].Header"),
                "グループ名が無効です",
            );
        }
        if let Some(rgb) = g["Color"].as_str().and_then(color) {
            group.color = rgb;
        } else if g.get("Color").is_some() {
            warn(
                issue,
                &format!("{key}[{index}].Color"),
                "色を解釈できません",
            );
        }
        group.expanded = flag(
            &g["IsExpanded"],
            true,
            issue,
            &format!("{key}[{index}].IsExpanded"),
        );
        groups.insert(id, group);
    }
    (groups, ids)
}

fn array<'a>(d: &'a Value, key: &str, issue: &mut Option<String>) -> &'a [Value] {
    match &d[key] {
        Value::Array(rows) => rows,
        Value::Null => &[],
        _ => {
            warn(issue, key, "配列が必要です");
            &[]
        }
    }
}

pub(crate) fn location(v: &Value) -> Option<&Path> {
    if v.is_null() {
        return Some(Path::new(""));
    }
    let s = v.as_str()?;
    let path = Path::new(s);
    (!s.contains('\0') && (s.is_empty() || path.is_absolute() || virtual_place(path).is_some()))
        .then_some(path)
}

pub(crate) struct Pane<T> {
    pub tabs: Vec<T>,
    pub active: usize,
    pub groups: BTreeMap<u64, Group>,
}

// 読み飛ばしたパスで添字がずれないよう、元配列の添字を各 UI の追加情報の復元にも渡す。
pub(crate) fn pane<T>(
    d: &Value,
    prefix: &str,
    issue: &mut Option<String>,
    orphans: &mut Vec<(String, usize)>,
    mut tab: impl FnMut(usize, &Path, Option<u64>, bool) -> T,
) -> Option<Pane<T>> {
    let property = |what: &str| format!("{prefix}Tab{what}");
    let paths = array(d, &property("Paths"), issue);
    if paths.is_empty() {
        return None;
    }
    let group_key = property("Groups");
    let (groups, ids) = group_info(array(d, &group_key, issue), &group_key, issue);
    let locks = array(d, &property("Locks"), issue);
    let group_ids = array(d, &property("GroupIds"), issue);
    let selected_key = format!("Selected{prefix}TabIndex");
    let selected = &d[&selected_key];
    let selected = unsigned(selected).unwrap_or_else(|| {
        if !selected.is_null() {
            warn(issue, &selected_key, "選択位置が無効です");
        }
        0
    }) as usize;
    let mut tabs = Vec::with_capacity(paths.len());
    let mut active = 0;
    for (i, p) in paths.iter().enumerate() {
        // WPF は null と空文字をホームとして扱う。未知の仮想パスは実ファイルとして開かない。
        let Some(path) = location(p) else {
            warn(issue, &format!("{prefix}TabPaths[{i}]"), "未対応のパスです");
            continue;
        };
        let group = match group_ids.get(i) {
            None | Some(Value::Null) => None,
            Some(v) if v == "" => None,
            Some(Value::String(id)) => {
                let found = ids.get(id).copied();
                if found.is_none() {
                    orphans.push((property("GroupIds"), i));
                }
                found
            }
            Some(_) => {
                warn(
                    issue,
                    &format!("{prefix}TabGroupIds[{i}]"),
                    "グループ ID が無効です",
                );
                None
            }
        };
        let locked = locks.get(i).is_some_and(|v| {
            boolean(v).unwrap_or_else(|| {
                warn(issue, &format!("{prefix}TabLocks[{i}]"), "真偽値が必要です");
                false
            })
        });
        // 除外したタブがあっても、選択位置・ロック・グループは元配列の添字で照合する。
        if i <= selected {
            active = tabs.len();
        }
        tabs.push(tab(i, path, group, locked));
    }
    (!tabs.is_empty()).then_some(Pane {
        tabs,
        active,
        groups,
    })
}
