//! WPF の FullPath はタグ結果だけに表示する共有列。tag: はフォルダー別の
//! SQLite のキーにならないので、幅も DetailsColumns の値を使う。
use super::{Change, Column, Layout, MIN_WIDTH, shared};
use crate::interop::{boolean, unsigned};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathChange {
    Width(f32),
    After(Column),
    Visible(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathColumn {
    pub width: f32,
    pub visible: bool,
    pub after: Column,
}

impl Default for PathColumn {
    fn default() -> Self {
        Self {
            width: 420.,
            visible: true,
            after: Column::Name,
        }
    }
}

impl PathColumn {
    pub(super) fn read(
        rows: &[Value],
        layout: Layout,
        index: impl Fn(Column) -> Option<u64>,
    ) -> Self {
        let Some(row) = rows.iter().find(|row| row["Id"] == "FullPath") else {
            return Self::default();
        };
        let mut path = Self::default();
        if let Some(width) = row["Width"]
            .as_f64()
            .or_else(|| row["Width"].as_str()?.parse().ok())
            .filter(|v| v.is_finite() && *v > 0.)
        {
            path.apply(PathChange::Width(width.min(10_000.) as f32));
        }
        path.visible = boolean(&row["IsVisible"]).unwrap_or(true);
        if let Some(position) = unsigned(&row["DisplayIndex"]) {
            // ごみ箱の専用列などは通常列の配列には含まれない。JSONの番号を
            // 配列添字として使わず、直前の通常列を特定する。
            path.after = layout
                .order
                .into_iter()
                .rev()
                .find(|&column| index(column).is_some_and(|n| n < position))
                .unwrap_or(Column::Name);
        }
        path
    }

    pub(super) fn apply(&mut self, change: PathChange) {
        match change {
            PathChange::Visible(value) => self.visible = value,
            PathChange::After(column) => self.after = column,
            PathChange::Width(width) if width.is_finite() => {
                self.width = width.clamp(MIN_WIDTH, 10_000.);
            }
            PathChange::Width(_) => {}
        }
    }

    pub fn anchor(self, layout: Layout) -> Column {
        // 指定した列が一時的に非表示なら、その手前の表示列に続ける。
        let mut anchor = Column::Name;
        for column in layout.order {
            if layout.visible(column) {
                anchor = column;
            }
            if column == self.after {
                break;
            }
        }
        anchor
    }
}

impl Layout {
    pub(super) fn align_tag_path(&mut self) {
        // WPF の初期順は名前、状態、フルパス。タグでは状態列が非表示になる。
        if self.tag_path.after == Column::Name && self.order[1] == Column::Cloud {
            self.tag_path.after = Column::Cloud;
        }
    }

    pub(super) fn keep_tag_slot(&mut self, reordered: Layout) {
        // 通常列を移動するとき JSON 上で FullPath の番号は固定される。
        // 再起動前の描画順も、移動元の列に引きずられないようにする。
        let shared_order = |layout: Layout| {
            layout
                .order
                .into_iter()
                .filter(|c| shared::id(*c).is_some())
        };
        for (old, new) in shared_order(*self).zip(shared_order(reordered)) {
            if old == self.tag_path.after {
                self.tag_path.after = new;
                break;
            }
        }
    }
}

/// true は既存行の更新だけで完了。false は通常列の番号付けが後続する。
pub(super) fn update(rows: &mut Vec<Value>, layout: Layout, change: Change) -> bool {
    let pos = rows.iter().position(|row| row["Id"] == "FullPath");
    if !(matches!(change, Change::TagPath(_)) || change == Change::ResetLayout && pos.is_some()) {
        return false;
    }
    let path = layout.tag_path;
    if let Some(i) = pos {
        match change {
            Change::TagPath(PathChange::Width(_)) => {
                rows[i]["Width"] = json!(path.width);
                return true;
            }
            Change::TagPath(PathChange::Visible(_)) => {
                rows[i]["IsVisible"] = json!(path.visible);
                return true;
            }
            Change::ResetLayout => rows[i]["IsVisible"] = json!(true),
            _ => {}
        }
    }
    // 通常列だけを数えて新しい位置を決める。未知の列、元の場所、削除日時は
    // 元の番号を占有したままにし、通常列の保存処理でも同じ番号を避ける。
    let mut rank = 0;
    for column in layout.order {
        if shared::id(column).is_some() {
            rank += 1;
        }
        if column == path.after {
            break;
        }
    }
    let mut reserved: Vec<_> = rows
        .iter()
        .filter(|r| r["Id"] != "FullPath" && r["Id"].as_str().and_then(shared::column).is_none())
        .filter_map(|row| unsigned(&row["DisplayIndex"]))
        .collect();
    reserved.sort_unstable();
    reserved.dedup();
    for index in reserved {
        if index <= rank {
            rank += 1;
        }
    }
    if let Some(i) = pos {
        rows[i]["DisplayIndex"] = json!(rank);
    } else {
        rows.push(json!({
            "Id":"FullPath", "Width":path.width, "IsVisible":path.visible, "DisplayIndex":rank
        }));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::columns::Settings;
    use std::{fs, io};

    #[test]
    fn wpf_tag_path_keeps_peer_changes_and_reserved_columns() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("window_settings.json");
        let old = json!({"DetailsColumns":[
            {"Id":"Name","DisplayIndex":0,"Width":204.5},
            {"Id":"CloudStatus","DisplayIndex":1,"Width":51.5,"IsVisible":false},
            {"Id":"OriginalPath","DisplayIndex":2,"Width":533},
            {"Id":"FullPath","DisplayIndex":3,"Width":"273.5","IsVisible":false,"Extra":99},
            {"Id":"DeletedDate","DisplayIndex":4,"Width":280},
            {"Id":"Size","DisplayIndex":5,"Width":105},
            {"Id":"Extension","DisplayIndex":6},
            {"Id":"Unknown","DisplayIndex":7,"Width":111}
        ]});
        fs::write(&file, old.to_string())?;
        let read = || -> io::Result<Value> { Ok(serde_json::from_slice(&fs::read(&file)?)?) };
        let mut first = Settings::default();
        first.apply_shared(&old);
        let stale = first.layout;
        assert!(!stale.tag_path.visible);
        assert_eq!(stale.tag_path.width, 273.5);
        assert_eq!(stale.tag_path.anchor(stale), Column::Name);
        // 2つの窓から異なる属性を変更しても、最新の JSON に差分だけを適用する。
        for change in [PathChange::Visible(true), PathChange::Width(333.25)] {
            shared::save_layout(temp.path(), stale, Change::TagPath(change))?;
        }
        let mut expected = old.clone();
        expected["DetailsColumns"][3]["Width"] = json!(333.25);
        expected["DetailsColumns"][3]["IsVisible"] = json!(true);
        assert_eq!(read()?, expected);
        shared::save_layout(
            temp.path(),
            stale,
            Change::TagPath(PathChange::After(Column::Size)),
        )?;
        shared::save_layout(temp.path(), stale, Change::Show(Column::Tags, false))?;
        let saved = read()?;
        for i in [2, 4, 7] {
            assert_eq!(saved["DetailsColumns"][i], old["DetailsColumns"][i]);
        }
        assert_eq!(saved["DetailsColumns"][3]["Extra"], 99);
        let columns = saved["DetailsColumns"].as_array().unwrap();
        let indices: std::collections::HashSet<_> = columns
            .iter()
            .filter_map(|r| unsigned(&r["DisplayIndex"]))
            .collect();
        assert_eq!(indices.len(), columns.len());
        let mut next = Settings::default();
        next.apply_shared(&saved);
        assert_eq!(next.layout.tag_path.after, Column::Size);
        assert!(next.layout.tag_path.visible);
        assert_eq!(next.layout.tag_path.width, 333.25);
        assert!(!next.layout.for_cloud(true).visible(Column::Cloud));
        assert!(!next.layout.visible(Column::Tags));
        let reorder = next.layout.move_request(Column::Size, Column::Kind);
        shared::save_layout(temp.path(), next.layout, reorder)?;
        next.edit(reorder, None);
        first.apply_shared(&read()?);
        assert_eq!(next.layout.tag_path.after, Column::Kind);
        assert_eq!(next.layout.tag_path, first.layout.tag_path);
        shared::save_layout(temp.path(), stale, Change::ResetLayout)?;
        next.apply_shared(&read()?);
        assert_eq!(next.layout.tag_path.anchor(next.layout), Column::Name);
        assert_eq!(next.layout.tag_path.width, 333.25);
        Ok(())
    }
}
