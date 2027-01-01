//! ごみ箱の6列。一般の一覧には存在しない列を、列挙・削除の対象に混ぜない。
//! 共通 JSON の並びに専用列2個を挿し込み、非表示の状態列・タグ列も位置を維持する。
use super::{Change, Column, Layout, MIN_WIDTH, Settings, shared};
use crate::interop::{boolean, unsigned};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Field {
    Name,
    Origin,
    Deleted,
    Size,
    Kind,
    Modified,
}

impl Field {
    fn regular(self) -> Option<Column> {
        match self {
            Self::Name => Some(Column::Name),
            Self::Size => Some(Column::Size),
            Self::Kind => Some(Column::Kind),
            Self::Modified => Some(Column::Modified),
            _ => None,
        }
    }

    fn extra(self) -> Option<usize> {
        EXTRA.iter().position(|(field, _)| *field == self)
    }

    pub fn visibility(self, show: bool) -> Change {
        match self.regular() {
            Some(c) => Change::Show(c, show),
            None => Change::BinVisible(self, show),
        }
    }
}

const EXTRA: [(Field, &str); 2] = [
    (Field::Origin, "OriginalPath"),
    (Field::Deleted, "DeletedDate"),
];
// FullPath はタグ一覧だけの列。ここでは共有6列とごみ箱専用2列で順位を数える。
const COUNT: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct ExtraColumns {
    slot: [usize; 2],
    // ごみ箱で列を動かしても、タグの FullPath は共通設定の同じ位置に残す。
    tag_slot: Option<usize>,
    visible: [bool; 2],
    pub(super) widths: [f32; 2],
}

impl Default for ExtraColumns {
    fn default() -> Self {
        Self {
            slot: [2, 3],
            tag_slot: None,
            visible: [true; 2],
            widths: [420., 160.],
        }
    }
}

impl ExtraColumns {
    pub(super) fn read(rows: &[Value], index: impl Fn(Column) -> Option<u64>) -> Self {
        let mut columns = Self::default();
        let mut keys = [3, 4];
        for (i, (_, id)) in EXTRA.into_iter().enumerate() {
            if let Some(row) = rows.iter().find(|r| r["Id"] == id) {
                if let Some(index) = unsigned(&row["DisplayIndex"]) {
                    keys[i] = index;
                }
                columns.visible[i] = boolean(&row["IsVisible"]).unwrap_or(true);
                if let Some(w) = row["Width"]
                    .as_f64()
                    .or_else(|| row["Width"].as_str()?.parse().ok())
                    && w.is_finite()
                    && w > 0.
                {
                    columns.widths[i] = (w as f32).clamp(MIN_WIDTH, 10_000.);
                }
            }
        }
        // 未知の列や飛び番を除く。旧設定で状態列がない場合は名前の直後に補う。
        // 旧設定にないごみ箱列は DetailsColumnSetting.Defaults の3番と4番を補う。
        let mut order = [
            (index(Column::Cloud).unwrap_or(0), None),
            (keys[0], Some(0)),
            (keys[1], Some(1)),
            (index(Column::Size).unwrap_or(u64::MAX), None),
            (index(Column::Kind).unwrap_or(u64::MAX), None),
            (index(Column::Modified).unwrap_or(u64::MAX), None),
            (index(Column::Tags).unwrap_or(u64::MAX), None),
        ];
        order.sort_by_key(|&(position, _)| position);
        if let Some(tag) = rows
            .iter()
            .find(|r| r["Id"] == "FullPath")
            .and_then(|r| unsigned(&r["DisplayIndex"]))
        {
            columns.tag_slot = Some(1 + order.iter().take_while(|&&(n, _)| n < tag).count());
        }
        // 名前は常に第0列。
        for (next, (_, extra)) in order.into_iter().enumerate() {
            if let Some(i) = extra {
                columns.slot[i] = next + 1;
            }
        }
        columns
    }

    pub(super) fn show(&mut self, field: Field, visible: bool) {
        if let Some(i) = field.extra() {
            self.visible[i] = visible;
        }
    }
}

impl Layout {
    pub fn bin_visible(self, field: Field) -> bool {
        field.regular().is_some_and(|c| self.visible(c))
            || field.extra().is_some_and(|i| self.bin.visible[i])
    }

    // 状態列、タグ列はごみ箱では描画しない。作成日時はRust専用で共有番号を持たない。
    fn slots(self) -> [Option<Field>; COUNT] {
        let mut regular = self.order.into_iter().filter(|c| shared::id(*c).is_some());
        std::array::from_fn(|slot| {
            if let Some(i) = self.bin.slot.iter().position(|&n| n == slot) {
                return Some(EXTRA[i].0);
            }
            match regular.next()? {
                Column::Name => Some(Field::Name),
                Column::Size => Some(Field::Size),
                Column::Kind => Some(Field::Kind),
                Column::Modified => Some(Field::Modified),
                _ => None,
            }
        })
    }

    pub fn bin_order(self) -> impl Iterator<Item = Field> {
        self.slots().into_iter().flatten()
    }

    pub(super) fn move_bin_column(&mut self, from: Field, to: Field) {
        if from == Field::Name || to == Field::Name || from == to {
            return;
        }
        let mut fields: Vec<_> = self.bin_order().filter(|&f| self.bin_visible(f)).collect();
        let (Some(a), Some(b)) = (
            fields.iter().position(|f| *f == from),
            fields.iter().position(|f| *f == to),
        ) else {
            return;
        };
        fields.remove(a);
        fields.insert(b, from);
        let before = *self;
        let mut next = fields.into_iter();
        let mut hidden = before
            .order
            .into_iter()
            .filter(|c| matches!(c, Column::Cloud | Column::Tags));
        let mut regular = self.order.iter_mut().filter(|c| shared::id(**c).is_some());
        for (slot, field) in before.slots().into_iter().enumerate() {
            let Some(mut field) = field else {
                if let (Some(c), Some(dest)) = (hidden.next(), regular.next()) {
                    *dest = c;
                }
                continue;
            };
            if before.bin_visible(field)
                && let Some(moved) = next.next()
            {
                field = moved;
            }
            if let Some(i) = field.extra() {
                self.bin.slot[i] = slot;
            } else if let (Some(c), Some(dest)) = (field.regular(), regular.next()) {
                *dest = c;
            }
        }
        // 専用列が FullPath をまたぐと、直前にある通常列の数が変わる。
        if let Some(tag) = self.bin.tag_slot {
            let rank = tag - self.bin.slot.iter().filter(|&&n| n < tag).count();
            self.tag_path.after = self
                .order
                .into_iter()
                .filter(|&c| shared::id(c).is_some())
                .take(rank)
                .last()
                .unwrap_or(Column::Name);
        }
    }

    pub(super) fn remember_tag_slot(&mut self) {
        let mut slot = self
            .order
            .into_iter()
            .filter(|&c| shared::id(c).is_some())
            .position(|c| c == self.tag_path.after)
            .unwrap_or(0)
            + 1;
        let mut extra = self.bin.slot;
        extra.sort_unstable();
        for index in extra {
            if index <= slot {
                slot += 1;
            }
        }
        self.bin.tag_slot = Some(slot);
    }
}

impl Settings {
    pub fn bin_width(&self, field: Field) -> f32 {
        if let Some(c) = field.regular()
            && self.shared_widths[c as usize] > 0.
        {
            return self.shared_widths[c as usize];
        }
        match field {
            Field::Name => 350.,
            Field::Size => 100.,
            Field::Kind => 90.,
            Field::Modified => 200.,
            Field::Origin => self.layout.bin.widths[0],
            Field::Deleted => self.layout.bin.widths[1],
        }
    }
}

// 表示切替だけなら該当する既存行のフラグだけを更新。新規挿入や移動では、
// FullPath と将来の列を予約してから、元の場所と削除日時の番号を確定する。
pub(super) fn update(rows: &mut Vec<Value>, layout: Layout, change: Change) -> bool {
    match change {
        Change::BinVisible(field, visible) => {
            let Some(i) = field.extra() else {
                return true;
            };
            if let Some(row) = rows.iter_mut().find(|r| r["Id"] == EXTRA[i].1) {
                row["IsVisible"] = json!(visible);
                return true;
            }
        }
        Change::BinMove(..) => {}
        Change::ResetLayout
            if rows
                .iter()
                .any(|r| EXTRA.iter().any(|(_, id)| r["Id"] == *id)) => {}
        _ => return false,
    }
    let reset_tag = change == Change::ResetLayout && rows.iter().any(|r| r["Id"] == "FullPath");
    let mut reserved: Vec<_> = rows
        .iter()
        .filter(|r| {
            r["Id"].as_str().and_then(shared::column).is_none()
                && !(reset_tag && r["Id"] == "FullPath")
                && !EXTRA.iter().any(|(_, id)| r["Id"] == *id)
        })
        .filter_map(|r| unsigned(&r["DisplayIndex"]))
        .collect();
    reserved.sort_unstable();
    reserved.dedup();
    for (i, (_, id)) in EXTRA.into_iter().enumerate() {
        let mut position = layout.bin.slot[i] as u64 + u64::from(reset_tag);
        for &n in &reserved {
            if n <= position {
                position += 1;
            }
        }
        if let Some(row) = rows.iter_mut().find(|r| r["Id"] == id) {
            row["DisplayIndex"] = json!(position);
            if change == Change::ResetLayout {
                row["IsVisible"] = json!(true);
            }
        } else {
            rows.push(json!({"Id":id,"Width":layout.bin.widths[i],"DisplayIndex":position,"IsVisible":layout.bin.visible[i]}));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use Field::*;
    use std::{fs, io};

    fn shown(s: &Settings) -> Vec<Field> {
        s.layout
            .bin_order()
            .filter(|&field| s.layout.bin_visible(field))
            .collect()
    }

    #[test]
    fn recycle_columns_preserve_hidden_slots_widths_and_unknown_json() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("window_settings.json");
        let old = json!({"DetailsColumns":[
            {"Id":"Name","DisplayIndex":0,"Width":300},
            {"Id":"OriginalPath","DisplayIndex":1,"Width":"367.5","Extra":"keep"},
            {"Id":"CloudStatus","DisplayIndex":2,"Width":82,"IsVisible":true},
            {"Id":"FullPath","DisplayIndex":3,"Width":280,"IsVisible":false},
            {"Id":"DeletedDate","DisplayIndex":4,"Width":167},
            {"Id":"Size","DisplayIndex":5},
            {"Id":"Extension","DisplayIndex":6,"IsVisible":false},
            {"Id":"LastModified","DisplayIndex":7},
            {"Id":"TagsText","DisplayIndex":8},
            {"Id":"Future","DisplayIndex":9,"Extra":99}
        ]});
        fs::write(&file, old.to_string())?;
        let mut s = Settings::default();
        s.apply_shared(&old);
        assert_eq!(shown(&s), [Name, Origin, Deleted, Size, Modified]);
        assert_eq!(s.bin_width(Name), 300.);
        assert_eq!(s.bin_width(Origin), 367.5);
        assert_eq!(s.bin_width(Deleted), 167.);
        // 別窓から直前に行われた移動を上書きしない。
        let change = Change::BinMove(Origin, Size);
        shared::save_layout(temp.path(), s.layout, change)?;
        shared::save_layout(temp.path(), s.layout, Deleted.visibility(false))?;
        let saved: Value = serde_json::from_slice(&fs::read(&file)?)?;
        let rows = &saved["DetailsColumns"];
        for i in [2, 3, 6, 9] {
            assert_eq!(rows[i], old["DetailsColumns"][i]);
        }
        assert_eq!(rows[1]["DisplayIndex"], 5);
        assert_eq!(rows[1]["Extra"], "keep");
        assert_eq!(rows[1]["Width"], "367.5");
        assert_eq!(rows[4]["DisplayIndex"], 1);
        assert_eq!(rows[4]["IsVisible"], false);
        assert_eq!(rows[5]["DisplayIndex"], 4);
        let mut other = Settings::default();
        other.apply_shared(&saved);
        assert_eq!(shown(&other), [Name, Size, Origin, Modified]);
        other.apply(Change::ResetLayout);
        assert_eq!(shown(&other), [Name, Origin, Deleted, Size, Kind, Modified]);
        assert_eq!(other.bin_width(Origin), 367.5);
        let legacy = temp.path().join("columns-v1.txt");
        Settings::save_change(&legacy, change)?;
        assert!(!legacy.try_exists()?);
        assert!(!temp.path().join("folder_column_widths.db").try_exists()?);
        Ok(())
    }

    #[test]
    fn recycle_move_keeps_the_tag_path_at_its_original_shared_index() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("window_settings.json");
        let old = json!({"DetailsColumns":[
            {"Id":"Name","DisplayIndex":0},{"Id":"CloudStatus","DisplayIndex":1},
            {"Id":"Size","DisplayIndex":2},{"Id":"FullPath","DisplayIndex":3},
            {"Id":"OriginalPath","DisplayIndex":4},{"Id":"DeletedDate","DisplayIndex":5}
        ]});
        fs::write(&file, old.to_string())?;
        let mut s = Settings::default();
        s.apply_shared(&old);
        assert_eq!(s.layout.tag_path.after, Column::Size);
        for change in [Change::BinMove(Origin, Size), Change::ResetLayout] {
            shared::save_layout(root.path(), s.layout, change)?;
            s.apply(change);
            let saved: Value = serde_json::from_slice(&fs::read(&file)?)?;
            let mut loaded = Settings::default();
            loaded.apply_shared(&saved);
            assert_eq!(s.layout.tag_path.after, Column::Cloud);
            assert_eq!(s.layout.tag_path, loaded.layout.tag_path);
            assert_eq!(shown(&loaded), shown(&s));
            assert_eq!(
                saved["DetailsColumns"][3]["DisplayIndex"],
                if change == Change::ResetLayout { 2 } else { 3 }
            );
        }
        Ok(())
    }

    #[test]
    fn recycle_column_defaults_and_first_edit_round_trip() -> io::Result<()> {
        let mut s = Settings::default();
        assert_eq!(shown(&s), [Name, Origin, Deleted, Size, Kind, Modified]);
        assert_eq!(
            [Name, Origin, Deleted, Size, Kind, Modified].map(|f| s.bin_width(f)),
            [350., 420., 160., 100., 90., 200.]
        );
        let root = tempfile::tempdir()?;
        for change in [Origin.visibility(false), Change::BinMove(Size, Modified)] {
            shared::save_layout(root.path(), s.layout, change)?;
            s.apply(change);
        }
        let saved: Value =
            serde_json::from_slice(&fs::read(root.path().join("window_settings.json"))?)?;
        let mut loaded = Settings::default();
        loaded.apply_shared(&saved);
        assert_eq!(shown(&loaded), [Name, Deleted, Kind, Modified, Size]);
        // 作成日時は旧 Rust 専用の列で、共有 JSON では順序を保存しない。
        let shared_order = |layout: Layout| {
            layout
                .order
                .into_iter()
                .filter_map(shared::id)
                .collect::<Vec<_>>()
        };
        assert_eq!(shared_order(s.layout), shared_order(loaded.layout));
        // 非表示列はドラッグ対象にならず、名前は先頭に固定する。
        loaded.apply(Change::BinMove(Origin, Modified));
        loaded.apply(Change::BinMove(Deleted, Name));
        loaded.apply(Origin.visibility(true));
        loaded.apply(Name.visibility(false));
        assert_eq!(
            shown(&loaded),
            [Name, Origin, Deleted, Kind, Modified, Size]
        );
        Ok(())
    }
}
