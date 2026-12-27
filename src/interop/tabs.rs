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
    d[key].as_f64().filter(|v| v.is_finite()).unwrap_or(default)
}

pub fn color(text: &str) -> Option<[u8; 3]> {
    let raw = text.strip_prefix('#')?;
    if !matches!(raw.len(), 6 | 8) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(raw, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

fn pane(d: &Value, prefix: &str, local: Option<&Session>) -> io::Result<Option<Session>> {
    let property = |what: &str| format!("{prefix}Tab{what}");
    let side = if prefix == "RightPane" {
        "Right"
    } else {
        "Left"
    };
    let Some(paths) = d[property("Paths")].as_array().filter(|a| !a.is_empty()) else {
        return Ok(None);
    };
    let mut groups = BTreeMap::new();
    let mut ids = BTreeMap::new();
    for (index, g) in d[property("Groups")]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let id = (index + 1) as u64;
        let key = g["Id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(invalid)?;
        if ids.insert(key, id).is_some() {
            return Err(invalid());
        }
        let name = g["Header"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && !s.contains(char::is_control))
            .ok_or_else(invalid)?;
        groups.insert(
            id,
            Group {
                name: name.into(),
                color: g["Color"].as_str().and_then(color).ok_or_else(invalid)?,
                expanded: g["IsExpanded"].as_bool().unwrap_or(true),
            },
        );
    }
    let mut tabs = Vec::with_capacity(paths.len());
    let locks = &d[property("Locks")];
    let group_ids = &d[property("GroupIds")];
    for (i, p) in paths.iter().enumerate() {
        let path = Path::new(p.as_str().ok_or_else(invalid)?);
        // 読めない仮想パスをホームに置き換えて次の終了時に消してしまわない。
        if !path.as_os_str().is_empty()
            && !path.is_absolute()
            && fast_explorer::navigation::virtual_place(path).is_none()
        {
            return Err(invalid());
        }
        let group = group_ids[i]
            .as_str()
            .filter(|k| !k.is_empty())
            .map(|k| ids.get(k).copied().ok_or_else(invalid))
            .transpose()?;
        let prev = local.and_then(|s| s.tabs.get(i)).filter(|t| t.path == path);
        tabs.push(SavedTab {
            path: path.into(),
            group,
            locked: locks[i].as_bool().unwrap_or(false),
            sort: prev.map(|t| t.sort).unwrap_or_default(),
            view: prev.map(|t| t.view).unwrap_or_default(),
            mode: prev
                .map(|t| t.mode)
                .unwrap_or(crate::view::grid::Mode::Details),
            font: prev.map(|t| t.font).unwrap_or(13.),
            filter: prev.map(|t| t.filter.clone()).unwrap_or_default(),
        });
    }
    let active =
        (d[format!("Selected{prefix}TabIndex")].as_u64().unwrap_or(0) as usize).min(tabs.len() - 1);
    Ok(Some(Session {
        tabs,
        active,
        groups,
        split: None,
        window: None,
        pane: d["IsNavigationPaneOpen"].as_bool().unwrap_or(true),
        vertical: d["TabDisplayMode"] == 1,
        tab_width: number(d, &format!("{side}SideTabWidth"), 180.).clamp(96., 320.) as u16,
        tab_scroll: number(d, &format!("{side}SideTabVerticalOffset"), 0.).clamp(0., 1e8) as f32,
    }))
}

pub fn restore(d: &Value, local: Option<Session>) -> io::Result<Option<Session>> {
    let split = d["IsSplitPaneEnabled"] == true;
    let left = if split { "LeftPane" } else { "" };
    let main = pane(d, left, local.as_ref())?;
    if split && main.is_none() {
        return Err(invalid());
    }
    let old = local.as_ref().and_then(|s| s.split.as_ref());
    let right = pane(d, "RightPane", old.map(|s| s.right.as_ref()))?;
    if split && right.is_none() {
        return Err(invalid());
    }
    let mut state = if let Some(mut s) = main {
        s.split = right.map(|right| Split {
            visible: split,
            right_active: old.is_some_and(|v| v.right_active),
            ratio: old.map_or(500, |v| v.ratio),
            right: Box::new(right),
        });
        s
    } else if let Some(s) = local {
        s
    } else if d.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(None);
    } else {
        Session::parse("0 true false\n-\n0\tfalse\t13\t\t\n")?
    };
    if let Some(v) = d["IsNavigationPaneOpen"].as_bool() {
        state.pane = v;
    }
    if let Some(v) = d["TabDisplayMode"].as_u64() {
        state.vertical = v == 1;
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
            maximized: d["State"] == 2,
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
    let previous = if d["IsSplitPaneEnabled"] == true {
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
