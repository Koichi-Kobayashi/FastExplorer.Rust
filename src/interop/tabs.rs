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

pub fn snapshot(d: &Value) -> Value {
    let mut out = json!({});
    for (name, value) in d.as_object().into_iter().flatten() {
        if matches!(
            name.as_str(),
            "Width"
                | "Height"
                | "Left"
                | "Top"
                | "State"
                | "IsSplitPaneEnabled"
                | "TabDisplayMode"
                | "IsNavigationPaneOpen"
        ) || [
            "TabGroups",
            "TabPaths",
            "TabLocks",
            "TabGroupIds",
            "TabIndex",
            "SideTabWidth",
            "SideTabVerticalOffset",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
        {
            out[name] = value.clone();
        }
    }
    out
}

fn number(d: &Value, key: &str, default: f64) -> f64 {
    let v = &d[key];
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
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
            Some(v) => v.as_str().and_then(|id| ids.get(id).copied()).or_else(|| {
                warn(
                    issue,
                    &format!("{prefix}TabGroupIds[{i}]"),
                    "対応するグループがありません",
                );
                None
            }),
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
) -> io::Result<Option<Session>> {
    if d.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(local);
    }
    let split = flag(&d["IsSplitPaneEnabled"], false, issue, "IsSplitPaneEnabled");
    let left = if split { "LeftPane" } else { "" };
    let mut main = pane(d, left, local.as_ref(), issue);
    if split && main.is_none() {
        warn(
            issue,
            "LeftPaneTabPaths",
            "左ペインに復元できるタブがありません",
        );
        main = pane(d, "", None, issue);
    }
    let old = local.as_ref().and_then(|s| s.split.as_ref());
    let mut right = pane(d, "RightPane", old.map(|s| s.right.as_ref()), issue);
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
    if d.get("State").is_some() || d.get("Width").is_some() {
        let scale = dpi();
        let x = (number(d, "Left", 60.) * scale).round() as i32;
        let y = (number(d, "Top", 60.) * scale).round() as i32;
        state.window = Some(Window {
            bounds: [
                x,
                y,
                x.saturating_add((number(d, "Width", 1100.) * scale).round() as i32),
                y.saturating_add((number(d, "Height", 650.) * scale).round() as i32),
            ],
            maximized: super::unsigned(&d["State"]) == Some(2) || d["State"] == "Maximized",
        });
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
