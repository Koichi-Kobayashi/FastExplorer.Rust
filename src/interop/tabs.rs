//! WPF はタブごとの情報を平行な配列で持つ。配列どうしを個別にマージしない。
use super::file::{guid, invalid};
use crate::{
    app::groups::Group,
    session::{SavedTab, Session, Split, Window},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io, path::Path};

fn dpi() -> f64 {
    // WPF の座標は 96 DPI 基準。Rust 側では WINDOWPLACEMENT の物理ピクセルで扱う。
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() };
    if dpi == 0 { 1. } else { dpi as f64 / 96. }
}

// SharedPersistence.Save と同じ単位で比較する。左右の配列と選択位置は分割しない。
const TABS: &[&str] = &[
    "IsSplitPaneEnabled",
    "TabPaths",
    "TabLocks",
    "TabGroupIds",
    "TabGroups",
    "SelectedTabIndex",
    "LeftPaneTabPaths",
    "LeftPaneTabLocks",
    "LeftPaneTabGroupIds",
    "LeftPaneTabGroups",
    "SelectedLeftPaneTabIndex",
    "RightPaneTabPaths",
    "RightPaneTabLocks",
    "RightPaneTabGroupIds",
    "RightPaneTabGroups",
    "SelectedRightPaneTabIndex",
    "LeftSideTabWidth",
    "RightSideTabWidth",
    "LeftSideTabVerticalOffset",
    "RightSideTabVerticalOffset",
];
const PLACEMENT: &[&str] = &["Width", "Height", "Left", "Top", "State"];
const PARTS: [&[&str]; 4] = [
    TABS,
    PLACEMENT,
    &["TabDisplayMode"],
    &["IsNavigationPaneOpen"],
];

fn same(a: &Value, b: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|&k| a.get(k) == b.get(k))
}

fn copy_part(from: &Value, to: &mut Value, keys: &[&str]) {
    for &k in keys {
        if let Some(value) = from.get(k) {
            to[k] = value.clone();
        }
    }
}

#[derive(Clone)]
pub(crate) struct Baseline {
    // 元の型・省略状態は他窓との比較に、復元後の表現は自分が変更した項目の判別に使う。
    original: Value,
    restored: Option<Value>,
}

impl Baseline {
    // 言語変更の再起動は同じ窓の続き。元の比較基準と復元後の表現の両方を
    // 1 行の JSON で渡し、子プロセス起動までに他窓が保存した更新も保護する。
    pub(crate) fn restart_header(&self) -> io::Result<String> {
        Ok(serde_json::to_string(&(&self.original, &self.restored))?)
    }

    pub(crate) fn from_restart(header: &str) -> io::Result<Self> {
        let (original, restored): (Value, Option<Value>) = serde_json::from_str(header)?;
        for data in std::iter::once(&original).chain(restored.as_ref()) {
            if !data.is_object() || Self::new(data).original != *data {
                return Err(invalid());
            }
        }
        Ok(Self { original, restored })
    }

    pub fn new(data: &Value) -> Self {
        let mut original = json!({});
        for keys in PARTS {
            copy_part(data, &mut original, keys);
        }
        Self {
            original,
            restored: None,
        }
    }

    fn project(&self, state: &Session) -> io::Result<Value> {
        let mut next = self.original.clone();
        save(state, &mut next)?;
        Ok(next)
    }

    pub fn remember(&mut self, state: &Session) -> io::Result<()> {
        self.restored = Some(self.project(state)?);
        Ok(())
    }

    pub fn owns_tabs(&self, data: &Value) -> bool {
        same(&self.original, data, TABS)
    }

    pub fn matches(&self, data: &Value) -> bool {
        PARTS.iter().all(|keys| same(&self.original, data, keys))
    }

    pub fn repaired(&mut self, data: &Value) {
        copy_part(data, &mut self.original, TABS);
    }

    // 他の窓の変更がある部分は次回の比較元も進めない。古い窓を閉じ直しても
    // 最初に保護した分割セッションを上書きしないため。
    pub fn merge(&mut self, state: &Session, disk: &mut Value) -> io::Result<bool> {
        let next = self.project(state)?;
        let changed = PARTS.map(|keys| {
            self.restored
                .as_ref()
                .is_none_or(|old| !same(old, &next, keys))
        });
        let unchanged = !changed.contains(&true);
        let mut conflict = false;
        for (keys, modified) in PARTS.into_iter().zip(changed) {
            if !same(&self.original, disk, keys) && !same(&next, disk, keys) {
                // 配置が未記録の初回は Windows が各窓を別の座標に置く。
                // 先に保存した配置を採用し、自動配置の差だけでトレイ格納を止めない。
                let initial_placement =
                    keys == PLACEMENT && keys.iter().all(|k| self.original.get(*k).is_none());
                conflict |= (modified && !initial_placement) || (unchanged && keys == TABS);
                continue;
            }
            // 配置だけ変えた窓が、タブの省略値を新しい書き込みに見せないようにする。
            if modified || unchanged {
                copy_part(&next, disk, keys);
                copy_part(&next, &mut self.original, keys);
                if let Some(old) = &mut self.restored {
                    copy_part(&next, old, keys);
                }
            }
        }
        Ok(conflict)
    }
}

fn number(d: &Value, key: &str, default: f64) -> f64 {
    let v = &d[key];
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn saved_window(d: &Value, scale: f64) -> Window {
    // 幅と高さは独立に検査する。Rustで保存できる小さい窓も維持する。
    let size = |key, min: f64, default: f64| {
        let dip = number(d, key, default);
        let value = if dip >= min && dip * scale <= 32768. {
            dip
        } else {
            default
        };
        (value * scale).round() as i32
    };
    let width = size("Width", 770., 1100.);
    let height = size("Height", 440., 650.);
    let coordinate = |key, length: i32| {
        let px = (number(d, key, f64::NAN) * scale).round();
        (i32::MIN as f64..=(i32::MAX - length) as f64)
            .contains(&px)
            .then_some(px as i32)
    };
    let origin = coordinate("Left", width).zip(coordinate("Top", height));
    Window::placement(
        origin,
        width,
        height,
        super::unsigned(&d["State"]) == Some(2) || d["State"] == "Maximized",
    )
}

#[test]
fn window_rejects_invalid_dimensions_independently_and_retains_maximized() {
    let d = json!({"Width":"invalid","Height":720,"Left":-1120,"Top":80,"State":"Maximized"});
    let w = saved_window(&d, 1.25);
    assert_eq!(w.bounds, [-1400, 100, -25, 1000]);
    assert!(w.maximized);
    let w = saved_window(
        &json!({"Width":810,"Height":1e100,"Left":0,"Top":"1.5"}),
        2.,
    );
    assert_eq!(w.bounds, [0, 3, 1620, 1303]);
    for bad in [json!(null), json!("NaN"), json!(1e100)] {
        let w = saved_window(&json!({"Left":bad,"Top":500,"Width":850,"Height":610}), 1.);
        assert_eq!(w, Window::placement(None, 850, 610, false));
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
fn warn(issue: &mut Option<String>, key: &str, reason: &str) {
    issue.get_or_insert_with(|| format!("window_settings.json の {key}（{reason}）"));
}

fn flag(v: &Value, fallback: bool, issue: &mut Option<String>, key: &str) -> bool {
    if v.is_null() {
        return fallback;
    }
    super::boolean(v).unwrap_or_else(|| {
        warn(issue, key, "真偽値が必要です");
        fallback
    })
}

fn group_info(
    rows: &[Value],
    key: &str,
    issue: &mut Option<String>,
) -> (crate::app::groups::Groups, BTreeMap<String, u64>) {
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

fn pane(
    d: &Value,
    prefix: &str,
    local: Option<&Session>,
    issue: &mut Option<String>,
    orphans: &mut Vec<(String, usize)>,
) -> Option<Session> {
    let property = |what: &str| format!("{prefix}Tab{what}");
    let side = if prefix == "RightPane" {
        "Right"
    } else {
        "Left"
    };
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
    let selected = super::unsigned(selected).unwrap_or_else(|| {
        if !selected.is_null() {
            warn(issue, &selected_key, "選択位置が無効です");
        }
        0
    }) as usize;
    let mut tabs = Vec::with_capacity(paths.len());
    let mut active = 0;
    for (i, p) in paths.iter().enumerate() {
        // WPF は null と空文字をホームとして扱う。未知の仮想パスは実ファイルとして開かない。
        let path = match p {
            Value::Null => Path::new(""),
            Value::String(s)
                if !s.contains('\0')
                    && (s.is_empty()
                        || Path::new(s).is_absolute()
                        || fast_explorer::navigation::virtual_place(Path::new(s)).is_some()) =>
            {
                Path::new(s)
            }
            _ => {
                warn(issue, &format!("{prefix}TabPaths[{i}]"), "未対応のパスです");
                continue;
            }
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
            super::boolean(v).unwrap_or_else(|| {
                warn(issue, &format!("{prefix}TabLocks[{i}]"), "真偽値が必要です");
                false
            })
        });
        // 除外したタブがあっても、選択位置・ロック・グループは元配列の添字で照合する。
        if i <= selected {
            active = tabs.len();
        }
        let prev = local
            .and_then(|s| s.tabs.get(i))
            .filter(|t| fast_explorer::navigation::same_location(&t.path, path));
        tabs.push(SavedTab {
            path: path.into(),
            group,
            locked,
            sort: prev.map(|t| t.sort).unwrap_or_default(),
            view: prev.map(|t| t.view).unwrap_or_default(),
            mode: prev
                .map(|t| t.mode)
                .unwrap_or(crate::view::grid::Mode::Details),
            font: prev.map(|t| t.font).unwrap_or(13.),
            filter: prev.map(|t| t.filter.clone()).unwrap_or_default(),
        });
    }
    if tabs.is_empty() {
        return None;
    }
    Some(Session {
        tabs,
        active,
        groups,
        split: None,
        window: None,
        pane: true,
        vertical: false,
        tab_width: number(d, &format!("{side}SideTabWidth"), 180.).clamp(96., 320.) as u16,
        tab_scroll: number(d, &format!("{side}SideTabVerticalOffset"), 0.).clamp(0., 1e8) as f32,
    })
}

fn home() -> io::Result<Session> {
    Session::parse("0 true false\n-\n0\tfalse\t13\t\t\n")
}

pub fn restore(
    d: &Value,
    local: Option<Session>,
    issue: &mut Option<String>,
    orphans: &mut Vec<(String, usize)>,
) -> io::Result<Option<Session>> {
    if d.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(local);
    }
    let split = flag(&d["IsSplitPaneEnabled"], false, issue, "IsSplitPaneEnabled");
    let left = if split { "LeftPane" } else { "" };
    let mut main = pane(d, left, local.as_ref(), issue, orphans);
    if split && main.is_none() {
        warn(
            issue,
            "LeftPaneTabPaths",
            "左ペインに復元できるタブがありません",
        );
        main = pane(d, "", None, issue, orphans);
    }
    let old = local.as_ref().and_then(|s| s.split.as_ref());
    let mut right = pane(
        d,
        "RightPane",
        old.map(|s| s.right.as_ref()),
        issue,
        orphans,
    );
    if split && right.is_none() {
        warn(
            issue,
            "RightPaneTabPaths",
            "右ペインに復元できるタブがありません",
        );
        right = Some(home()?);
    }
    let ratio = old.map_or(500, |s| s.ratio);
    let right_active = old.is_some_and(|s| s.right_active);
    let mut state = match (main, local) {
        (Some(main), _) => main,
        (None, Some(local)) if !split => local,
        _ => home()?,
    };
    if let Some(right) = right {
        state.split = Some(Split {
            visible: split,
            ratio,
            right_active,
            right: Box::new(right),
        });
    } else if d.get("IsSplitPaneEnabled").is_some() {
        state.split = None;
    }
    state.pane = flag(
        &d["IsNavigationPaneOpen"],
        state.pane,
        issue,
        "IsNavigationPaneOpen",
    );
    let mode = &d["TabDisplayMode"];
    if !mode.is_null() {
        state.vertical = match (super::unsigned(mode), mode.as_str()) {
            (Some(1), _) | (_, Some("Side")) => true,
            (Some(0), _) | (_, Some("Top")) => false,
            _ => {
                warn(issue, "TabDisplayMode", "未対応の配置です");
                state.vertical
            }
        };
    }
    // WPF のタブ配置は左右共通。右ペインの復元で初期値の横タブに戻さない。
    if let Some(split) = &mut state.split {
        split.right.vertical = state.vertical;
        split.right.pane = state.pane;
    }
    let window_state = &d["State"];
    if !window_state.is_null()
        && !matches!(super::unsigned(window_state), Some(0..=2))
        && !matches!(
            window_state.as_str(),
            Some("Normal" | "Minimized" | "Maximized")
        )
    {
        warn(issue, "State", "未対応のウィンドウ状態です");
    }
    if ["State", "Width", "Height", "Left", "Top"]
        .iter()
        .any(|key| d.get(key).is_some())
    {
        state.window = Some(saved_window(d, dpi()));
    }
    Ok(Some(state))
}

fn write_pane(s: &Session, d: &mut Value, prefix: &str, previous: &str) -> io::Result<()> {
    if s.tabs.is_empty() || s.active >= s.tabs.len() {
        return Err(invalid());
    }
    let mut groups = Vec::new();
    let mut ids = BTreeMap::new();
    for (&id, g) in &s.groups {
        let mut item = d[format!("{previous}TabGroups")]
            .get(id.saturating_sub(1) as usize)
            .cloned()
            .unwrap_or(json!({}));
        if !item.is_object() {
            return Err(invalid());
        }
        if item["Id"].as_str().is_none() {
            item["Id"] = json!(guid()?);
        }
        let [r, b, c] = g.color;
        if item["Color"].as_str().and_then(color) != Some(g.color) {
            item["Color"] = json!(format!("#FF{r:02X}{b:02X}{c:02X}"));
        }
        item["Header"] = json!(g.name);
        item["IsExpanded"] = json!(g.expanded);
        ids.insert(id, item["Id"].clone());
        groups.push(item);
    }
    let mut paths = Vec::new();
    let mut group_ids = Vec::new();
    for t in &s.tabs {
        paths.push(t.path.to_str().ok_or_else(invalid)?);
        group_ids.push(match t.group {
            None => Value::Null,
            Some(id) => ids.get(&id).ok_or_else(invalid)?.clone(),
        });
    }
    d[format!("{prefix}TabPaths")] = json!(paths);
    d[format!("{prefix}TabLocks")] = json!(s.tabs.iter().map(|t| t.locked).collect::<Vec<_>>());
    d[format!("{prefix}TabGroups")] = json!(groups);
    d[format!("{prefix}TabGroupIds")] = json!(group_ids);
    d[format!("Selected{prefix}TabIndex")] = json!(s.active);
    let side = if prefix == "RightPane" {
        "Right"
    } else {
        "Left"
    };
    d[format!("{side}SideTabWidth")] = json!(s.tab_width);
    d[format!("{side}SideTabVerticalOffset")] = json!(s.tab_scroll);
    Ok(())
}

pub fn save(s: &Session, d: &mut Value) -> io::Result<()> {
    let split = s.split.as_ref().is_some_and(|v| v.visible);
    let previous = if super::boolean(&d["IsSplitPaneEnabled"]) == Some(true) {
        "LeftPane"
    } else {
        ""
    };
    write_pane(s, d, if split { "LeftPane" } else { "" }, previous)?;
    if let Some(v) = &s.split {
        write_pane(&v.right, d, "RightPane", "RightPane")?;
    }
    d["IsSplitPaneEnabled"] = json!(split);
    d["TabDisplayMode"] = json!(u8::from(s.vertical));
    d["IsNavigationPaneOpen"] = json!(s.pane);
    if let Some(w) = s.window {
        let [x, y, r, b] = w.bounds;
        let scale = dpi();
        d["Left"] = json!(x as f64 / scale);
        d["Top"] = json!(y as f64 / scale);
        d["Width"] = json!((r - x) as f64 / scale);
        d["Height"] = json!((b - y) as f64 / scale);
        d["State"] = json!(if w.maximized { 2 } else { 0 });
    }
    Ok(())
}
