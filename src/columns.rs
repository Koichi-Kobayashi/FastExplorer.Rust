//! 詳細一覧の列設定。表示と順序は全タブで共有し、手動で変えた幅だけを場所別に記録する。
mod bin;
pub(crate) mod shared;
mod tag_path;
use crate::language::tr;
use crate::settings::{self, Save, Store};
pub use bin::Field as BinField;
use fast_explorer::entries::Column;
use std::{
    collections::HashMap,
    fs,
    hash::{DefaultHasher, Hasher},
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::Path,
};
pub use tag_path::{PathChange, PathColumn};

// columns-v1.txt の列幅の保存順。表示順を変えても、この並びは変更しない。
pub const COLUMNS: [Column; 7] = [
    Column::Name,
    Column::Size,
    Column::Kind,
    Column::Modified,
    Column::Created,
    Column::Cloud,
    Column::Tags,
];
const DEFAULT_ORDER: [Column; COLUMNS.len()] = [
    Column::Name,
    Column::Cloud,
    Column::Size,
    Column::Kind,
    Column::Modified,
    Column::Created,
    Column::Tags,
];
pub type Widths = [f32; COLUMNS.len()]; // 0 は未指定。フォルダー別、共有設定、列の既定幅の順で決める。
const LIMIT: usize = 10_000;
// columns-v1.txt の最上位ビット。未指定の旧設定では状態列を既定で有効にする。
const CLOUD_CONFIGURED: u8 = 1 << 7;

pub fn title(column: Column) -> &'static str {
    match column {
        Column::Name => tr("名前"),
        Column::Size => tr("サイズ"),
        Column::Kind => tr("種類"),
        Column::Modified => tr("更新日時"),
        Column::Created => tr("作成日時"),
        Column::Cloud => tr("状態"),
        Column::Tags => tr("タグ"),
    }
}

pub const MIN_WIDTH: f32 = 24.0;

// 表示設定の照合用。パスそのものを保存せず、ネットワークにも問い合わせない。
// この値はファイル操作やパスの同一性判定には使用しない。
pub fn folder_key(path: &Path) -> u64 {
    let mut hash = DefaultHasher::new();
    for part in path.components() {
        for unit in part.as_os_str().encode_wide() {
            hash.write_u16(match unit {
                97..=122 => unit - 32,
                47 => 92,
                other => other,
            });
        }
        hash.write_u16(0);
    }
    hash.finish()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    BinVisible(BinField, bool),
    BinMove(BinField, BinField),
    TagPath(PathChange),
    Show(Column, bool),
    Move {
        from: Column,
        to: Column,
        one_drive: bool,
    },
    Width(u64, Column, f32),
    ResetWidths(u64),
    ResetLayout,
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub order: [Column; COLUMNS.len()],
    pub tag_path: PathColumn,
    bin: bin::ExtraColumns,
    visible: u8,
    // この値は表示中のタブだけで使い、共有設定には保存しない。
    one_drive: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            order: DEFAULT_ORDER,
            tag_path: PathColumn::default(),
            bin: bin::ExtraColumns::default(),
            visible: 0b01111 | (1 << Column::Tags as u8),
            one_drive: false,
        }
    }
}

impl Layout {
    pub fn for_cloud(self, one_drive: bool) -> Self {
        Self { one_drive, ..self }
    }

    // WPF版の CloudStatus.IsVisible は OneDrive 内で表示するかどうかを表す。
    fn configured(self, column: Column) -> bool {
        (column == Column::Cloud && self.visible & CLOUD_CONFIGURED == 0)
            || self.visible & (1 << column as u8) != 0
    }

    pub fn available(self, column: Column) -> bool {
        column != Column::Cloud || self.one_drive
    }

    pub fn visible(self, column: Column) -> bool {
        self.available(column) && self.configured(column)
    }

    pub fn move_request(self, from: Column, to: Column) -> Change {
        Change::Move {
            from,
            to,
            one_drive: self.one_drive,
        }
    }

    fn move_column(&mut self, from: Column, to: Column) {
        if from == Column::Name || to == Column::Name || !self.visible(from) || !self.visible(to) {
            return;
        }
        // 非表示の列は元の位置を残し、見えている列だけを移動する。
        let mut shown: Vec<_> = self
            .order
            .iter()
            .copied()
            .filter(|&c| self.visible(c))
            .collect();
        if let (Some(a), Some(b)) = (
            shown.iter().position(|&c| c == from),
            shown.iter().position(|&c| c == to),
        ) {
            shown.remove(a);
            shown.insert(b, from);
            let previous = *self;
            for (slot, c) in self
                .order
                .iter_mut()
                .filter(|c| previous.visible(**c))
                .zip(shown)
            {
                *slot = c;
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct Settings {
    pub layout: Layout,
    shared_widths: Widths,
    widths: HashMap<u64, (u64, Widths)>,
    sequence: u64,
    // 起動時、共通JSONを渡してからSQLiteの読み込みが終わるまでの手操作だけを保持する。
    pending_widths: Option<Vec<Change>>,
}

impl Settings {
    pub fn widths(&self, key: u64) -> Widths {
        let mut widths = self.local_widths(key);
        for (w, default) in widths.iter_mut().zip(self.shared_widths) {
            if *w == 0.0 {
                *w = default;
            }
        }
        widths
    }

    // 名前列を狭く保存しても、改名中だけは文字の入力に必要な幅を確保する。
    pub fn editing_widths(&self, key: u64, renaming: bool) -> Widths {
        let mut widths = self.widths(key);
        let name = &mut widths[Column::Name as usize];
        if renaming && *name > 0.0 {
            *name = name.max(120.0);
        }
        widths
    }

    // 頻繁に開くフォルダーを件数制限で追い出さない。幅のない場所は記録しない。
    pub fn visit(&mut self, key: u64) -> bool {
        let Some((order, _)) = self.widths.get_mut(&key) else {
            return false;
        };
        self.sequence += 1;
        *order = self.sequence;
        true
    }

    // 共有幅を場所別の値に混ぜると、WPFで後から変えた共有幅を反映できなくなる。
    fn local_widths(&self, key: u64) -> Widths {
        self.widths.get(&key).map(|pair| pair.1).unwrap_or_default()
    }

    fn remember(&mut self, key: u64, widths: Widths) {
        self.sequence += 1;
        self.widths.insert(key, (self.sequence, widths));
        if self.widths.len() > LIMIT
            && let Some((&oldest, _)) = self.widths.iter().min_by_key(|(_, (stamp, _))| *stamp)
        {
            self.widths.remove(&oldest);
        }
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::BinVisible(field, visible) => self.layout.bin.show(field, visible),
            Change::BinMove(from, to) => self.layout.move_bin_column(from, to),
            Change::TagPath(change) => {
                self.layout.tag_path.apply(change);
                self.layout.align_tag_path();
                if matches!(change, PathChange::After(_)) {
                    self.layout.remember_tag_slot();
                }
            }
            Change::Show(c, show) if c != Column::Name => {
                if c == Column::Cloud {
                    self.layout.visible |= CLOUD_CONFIGURED;
                }
                let bit = 1 << c as u8;
                if show {
                    self.layout.visible |= bit;
                } else {
                    self.layout.visible &= !bit;
                }
            }
            Change::Show(..) => {}
            Change::Move {
                from,
                to,
                one_drive,
            } => {
                // 列を移動したタブの表示対象を使う。状態列をまたいで移動する場合も同じ。
                let mut layout = self.layout.for_cloud(one_drive);
                layout.move_column(from, to);
                self.layout.keep_tag_slot(layout);
                self.layout.order = layout.order;
            }
            Change::ResetLayout => {
                let width = self.layout.tag_path.width;
                let bin_widths = self.layout.bin.widths;
                self.layout = Layout::default();
                self.layout.tag_path.width = width;
                self.layout.bin.widths = bin_widths;
                self.layout.align_tag_path();
                self.layout.remember_tag_slot();
            }
            Change::ResetWidths(key) => {
                self.widths.remove(&key);
            }
            Change::Width(key, column, width) => {
                let mut widths = self.local_widths(key);
                widths[column as usize] = width.clamp(MIN_WIDTH, 10_000.0);
                self.remember(key, widths);
            }
        }
    }

    // 先頭行が表示マスクと列順、以降はフォルダー識別値と各列の幅。
    pub fn read(path: &Path) -> io::Result<Self> {
        let data = match fs::read_to_string(path) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut lines = data.lines();
        let mut settings = Self::default();
        if let Some(header) = lines.next() {
            let mut fields = header.split_whitespace();
            let mask = fields.next().and_then(|v| v.parse::<u8>().ok());
            let order = fields
                .map(|v| {
                    let id = v.parse::<u8>().ok()?;
                    COLUMNS.into_iter().find(|c| *c as u8 == id)
                })
                .collect::<Option<Vec<_>>>();
            if let (Some(visible), Some(mut order)) = (mask, order)
                && (order.len() == 5 || order.len() == COLUMNS.len())
                && order[0] == Column::Name
                && COLUMNS[..order.len()].iter().all(|c| order.contains(c))
            {
                // 旧5列形式には状態列の指定がない。7列形式は旧既定順でも保存値を優先。
                if order.len() == 5 {
                    order.insert(1, Column::Cloud);
                    order.push(Column::Tags);
                }
                settings.layout.order.copy_from_slice(&order);
                settings.layout.visible = visible | 1;
            }
        }
        for line in lines.take(LIMIT) {
            let mut fields = line.split_whitespace();
            let Some(key) = fields.next().and_then(|v| v.parse().ok()) else {
                continue;
            };
            let mut widths = Widths::default();
            for c in COLUMNS {
                if let Some(w) = fields.next().and_then(|v| v.parse::<f32>().ok())
                    && (MIN_WIDTH..=10_000.0).contains(&w)
                {
                    widths[c as usize] = w;
                }
            }
            settings.remember(key, widths);
        }
        Ok(settings)
    }

    pub fn save_change(path: &Path, change: Change) -> io::Result<()> {
        // 仮想フォルダー専用列は共有 JSON のみ。旧形式は通常の7列だけ。
        if matches!(
            change,
            Change::TagPath(_) | Change::BinVisible(..) | Change::BinMove(..)
        ) {
            return Ok(());
        }
        let _lock = settings::lock(path)?;
        let mut next = Self::read(path)?;
        next.apply(change);
        let tmp = path.with_extension("tmp");
        let mut file = io::BufWriter::new(fs::File::create(&tmp)?);
        write!(file, "{}", next.layout.visible)?;
        for c in next.layout.order {
            write!(file, " {}", c as u8)?;
        }
        writeln!(file)?;
        let mut rows: Vec<_> = next.widths.into_iter().collect();
        rows.sort_unstable_by_key(|(_, (stamp, _))| *stamp);
        for (key, (_, widths)) in rows {
            write!(file, "{key}")?;
            for c in COLUMNS {
                write!(file, " {}", widths[c as usize])?;
            }
            writeln!(file)?;
        }
        file.flush()?;
        drop(file);
        fs::rename(tmp, path)
    }
}

impl Settings {
    pub fn begin_width_import(&mut self) {
        self.pending_widths = Some(Vec::new());
    }

    pub fn edit(&mut self, change: Change, store: Option<&Store>) {
        let previous = self.layout;
        if let Some(pending) = &mut self.pending_widths
            && matches!(change, Change::Width(..) | Change::ResetWidths(..))
        {
            pending.push(change);
        }
        self.apply(change);
        if let Some(store) = store {
            store.save(Save::Columns(previous, change));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Column::*;

    #[test]
    fn late_width_import_keeps_only_local_edits_and_resets() {
        let mut s = Settings::default();
        s.begin_width_import();
        s.edit(Change::Width(1, Name, 101.25), None);
        s.edit(Change::ResetWidths(2), None);
        s.edit(Change::Width(2, Kind, 48.5), None);
        let mut incoming = Widths::default();
        incoming[Name as usize] = 100.5;
        incoming[Size as usize] = 78.25;
        s.import_shared_widths(vec![(1, incoming), (2, incoming), (3, incoming)]);
        assert_eq!(s.widths(1)[Name as usize], 101.25);
        assert_eq!(s.widths(1)[Size as usize], 78.25);
        assert_eq!(s.widths(2)[Name as usize], 0.0);
        assert_eq!(s.widths(2)[Kind as usize], 48.5);
        assert_eq!(s.widths(3), incoming);
        assert!(s.pending_widths.is_none());
    }

    #[test]
    fn startup_width_batch_preserves_updates_and_evicts_in_the_same_order() {
        let mut settings = Settings::default();
        for key in 0..LIMIT as u64 {
            settings.remember(key, [120.0; COLUMNS.len()]);
        }
        let mut name_only = Widths::default();
        name_only[Name as usize] = 420.0;
        // 先頭の場所を追い出し、次に古い場所を更新。最後に先頭の場所を再登録する。
        let rows = vec![(LIMIT as u64, name_only), (1, name_only), (0, name_only)];
        let mut reference = settings.clone();
        for &(key, widths) in &rows {
            reference.import_widths(key, widths);
        }
        settings.import_shared_widths(rows);
        assert_eq!(settings.widths.len(), LIMIT);
        assert_eq!(settings.widths, reference.widths);
        assert_eq!(settings.sequence, reference.sequence);
        assert_eq!(settings.widths(0)[Size as usize], 0.0);
        assert_eq!(settings.widths(1)[Size as usize], 120.0);
        assert!(!settings.widths.contains_key(&2));
    }

    #[test]
    #[ignore = "Releaseで旧設定とSQLiteの列幅が各1万件ある場合の統合時間を比較する"]
    fn measure_width_import() {
        let mut base = Settings::default();
        for key in 0..LIMIT as u64 {
            base.remember(key, [120.0; COLUMNS.len()]);
        }
        let rows: Vec<_> = (LIMIT as u64..2 * LIMIT as u64)
            .map(|key| (key, [180.0; COLUMNS.len()]))
            .collect();
        for i in 0..=6 {
            let mut previous = base.clone();
            let mut batch = base.clone();
            for old in [i % 2 == 0, i % 2 != 0] {
                let data = rows.clone();
                let start = std::time::Instant::now();
                if old {
                    for (key, widths) in data {
                        previous.import_widths(key, widths);
                    }
                } else {
                    batch.import_shared_widths(data);
                }
                println!(
                    "width_import,{i},{old},{:.3}",
                    start.elapsed().as_secs_f64() * 1000.0
                );
            }
            assert_eq!(batch.widths, previous.widths);
        }
    }

    #[test]
    fn cloud_position_is_per_layout_but_visibility_is_per_pane() {
        let s = Settings::default();
        let visible = |cloud| {
            let layout = s.layout.for_cloud(cloud);
            layout
                .order
                .into_iter()
                .filter(|&c| layout.visible(c))
                .collect::<Vec<_>>()
        };
        assert_eq!(visible(true), [Name, Cloud, Size, Kind, Modified, Tags]);
        assert_eq!(visible(false), [Name, Size, Kind, Modified, Tags]);
        assert_eq!(visible(true)[1], Cloud);
    }

    #[test]
    fn shared_widths_are_fallbacks_and_never_leak_into_folder_overrides() {
        use serde_json::json;
        let mut s = Settings::default();
        s.apply_shared(&json!({"DetailsColumns":[
            {"Id":"Name","Width":290}, {"Id":"Size","Width":"44.6"},
            {"Id":"Size","Width":123}, {"Id":"CloudStatus","Width":56},
            {"Id":"Extension","Width":-1}, {"Id":"TagsText","IsVisible":false}
        ]}));
        assert_eq!(s.widths(1)[Name as usize], 290.0);
        assert_eq!(s.widths(1)[Size as usize], 44.6);
        assert_eq!(s.widths(1)[Cloud as usize], 56.0);
        assert_eq!(s.widths(1)[Kind as usize], 0.0);
        assert!(!s.layout.visible(Tags));
        s.apply(Change::Width(1, Kind, 25.0));
        let mut db = Widths::default();
        db[Name as usize] = 420.0;
        s.import_widths(1, db);
        s.apply_shared(
            &json!({"DetailsColumns":[{"Id":"Name","Width":375},{"Id":"Size","Width":54}]}),
        );
        assert_eq!(s.widths(1)[Size as usize], 54.0);
        assert_eq!(s.widths(1)[Kind as usize], 25.0);
        assert_eq!(s.widths(1)[Name as usize], 420.0);
        assert_eq!(s.widths(2)[Name as usize], 375.0);
        s.apply(Change::ResetWidths(1));
        assert_eq!(s.widths(1), s.widths(2));
    }

    #[test]
    fn legacy_wpf_adds_cloud_but_explicit_position_and_width_survive() -> io::Result<()> {
        use serde_json::json;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("window_settings.json");
        let mut data = json!({"DetailsColumns":[
            {"Id":"Name","DisplayIndex":0,"Width":330},
            {"Id":"LastModified","DisplayIndex":1},
            {"Id":"OriginalPath","DisplayIndex":2,"Width":420},
            {"Id":"Extension","DisplayIndex":3},
            {"Id":"Size","DisplayIndex":4}
        ]});
        let mut s = Settings::default();
        s.apply_shared(&data);
        assert_eq!(&s.layout.order[..5], &[Name, Cloud, Modified, Kind, Size]);
        data["DetailsColumns"]
            .as_array_mut()
            .unwrap()
            .push(json!({"Id":"CloudStatus","DisplayIndex":5,"IsVisible":true,"Width":114}));
        s.apply_shared(&data);
        assert_eq!(&s.layout.order[..5], &[Name, Modified, Kind, Size, Cloud]);
        fs::write(&path, data.to_string())?;
        shared::save_layout(dir.path(), s.layout, Change::Show(Tags, true))?;
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
        let rows = saved["DetailsColumns"].as_array().unwrap();
        assert_eq!(rows[2], data["DetailsColumns"][2]);
        assert_eq!(rows[5]["Width"], 114);
        assert_eq!(rows.iter().filter(|r| r["DisplayIndex"] == 2).count(), 1);
        let mut reopened = Settings::default();
        reopened.apply_shared(&saved);
        assert_eq!(
            &reopened.layout.order[..5],
            &[Name, Modified, Kind, Size, Cloud]
        );
        Ok(())
    }

    #[test]
    fn saved_order_is_not_a_default_even_when_it_matches_the_previous_default() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("columns-v1.txt");
        fs::write(&path, "15 0 3 2 1 4 5 6\n42 300 110 90 140 180 96 120\n")?;
        let s = Settings::read(&path)?;
        assert_eq!(s.layout.order, COLUMNS);
        assert_eq!(s.widths(42)[Cloud as usize], 96.0);
        shared::save_layout(dir.path(), s.layout, Change::Show(Tags, true))?;
        let mut next = Settings::default();
        next.apply_shared(&serde_json::from_slice(&fs::read(
            dir.path().join("window_settings.json"),
        )?)?);
        assert_eq!(
            &next.layout.order[..5],
            &[Name, Size, Kind, Modified, Cloud]
        );
        let reorder = s.layout.for_cloud(true).move_request(Cloud, Kind);
        Settings::save_change(&path, reorder)?;
        let reopened = Settings::read(&path)?;
        // 非表示の作成日時は元のスロットに残る。
        assert_eq!(
            reopened.layout.order,
            [Name, Size, Cloud, Kind, Created, Modified, Tags]
        );
        assert_eq!(reopened.widths(42), s.widths(42));
        Ok(())
    }

    #[test]
    fn fixed_name_and_hidden_columns_keep_their_position() {
        let mut s = Settings::default();
        s.apply(Change::Show(Name, false));
        s.apply(s.layout.move_request(Size, Name));
        assert!(s.layout.visible(Name));
        assert_eq!(s.layout.order, DEFAULT_ORDER);
        s.apply(Change::Show(Kind, false));
        s.apply(s.layout.move_request(Modified, Size));
        assert_eq!(
            s.layout.order,
            [Name, Cloud, Modified, Kind, Size, Created, Tags]
        );
        s.apply(Change::ResetLayout);
        assert_eq!(s.layout.order, DEFAULT_ORDER);
        assert!(!s.layout.visible(Created));
        assert!(s.layout.visible(Kind));
    }

    #[test]
    fn moving_across_cloud_keeps_hidden_columns_in_place() {
        let mut s = Settings::default();
        s.apply(Change::Show(Cloud, true));
        s.apply(s.layout.for_cloud(true).move_request(Cloud, Size));
        assert_eq!(&s.layout.order[..4], &[Name, Size, Cloud, Kind]);
        s.apply(s.layout.for_cloud(false).move_request(Size, Kind));
        assert_eq!(&s.layout.order[..4], &[Name, Kind, Cloud, Size]);
        s.apply(s.layout.for_cloud(true).move_request(Size, Kind));
        assert_eq!(&s.layout.order[..4], &[Name, Size, Kind, Cloud]);
    }

    #[test]
    fn shared_cloud_setting_survives_edits_outside_one_drive() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("window_settings.json");
        for (change, expected) in [
            (Change::Show(Tags, true), true),
            (Change::Show(Cloud, false), false),
            (Change::Show(Tags, false), false),
            (Change::Show(Cloud, true), true),
            (Change::Show(Cloud, false), false),
            (Change::ResetLayout, true),
        ] {
            shared::save_layout(dir.path(), Layout::default(), change)?;
            let mut columns = Settings::default();
            columns.apply_shared(&serde_json::from_slice(&fs::read(&path)?)?);
            assert!(!columns.layout.for_cloud(false).visible(Cloud));
            assert_eq!(columns.layout.for_cloud(true).visible(Cloud), expected);
        }
        Ok(())
    }

    #[test]
    fn width_and_layout_survive_reopening() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "FastExplorer-columns-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let file = dir.join("columns-v1.txt");
        let a = folder_key(Path::new(r"C:\テスト😀\A"));
        let b = folder_key(Path::new(r"C:\テスト😀\B"));
        assert_eq!(a, folder_key(Path::new("c:/テスト😀/a/")));
        for change in [
            Change::Width(a, Name, 100.5),
            Change::Width(b, Name, 412.0),
            Change::Width(a, Kind, 5.0),
            Layout::default().move_request(Kind, Size),
            Change::Show(Created, true),
        ] {
            Settings::save_change(&file, change)?;
        }
        let stored = Settings::read(&file)?;
        assert_eq!(stored.widths(a)[Name as usize], 100.5);
        assert_eq!(stored.widths(a)[Kind as usize], MIN_WIDTH);
        assert_eq!(stored.widths(b)[Name as usize], 412.0);
        assert_eq!(
            stored.layout.order,
            [Name, Cloud, Kind, Size, Modified, Created, Tags]
        );
        assert!(stored.layout.visible(Created));
        Settings::save_change(&file, Change::ResetWidths(a))?;
        let reset = Settings::read(&file)?;
        assert_eq!(reset.widths(a), Widths::default());
        assert_eq!(reset.widths(b), stored.widths(b));
        fs::write(&file, "999 0 0 0 0 0\n42 -1 0 50000 0 0\n")?;
        let invalid = Settings::read(&file)?;
        assert_eq!(invalid.layout.order, DEFAULT_ORDER);
        assert_eq!(invalid.widths(42), Widths::default());
        fs::write(&file, "15 0 1 2 3 4\n42 300 100 90 140 180\n")?;
        let mut old = Settings::read(&file)?;
        assert_eq!(old.widths(42)[Name as usize], 300.0);
        assert_eq!(
            old.layout.order,
            [Name, Cloud, Modified, Kind, Size, Created, Tags]
        );
        assert!(old.layout.for_cloud(true).visible(Cloud));
        old.apply(old.layout.for_cloud(true).move_request(Cloud, Modified));
        assert_eq!(old.layout.order[2], Cloud);
        assert!(!old.layout.for_cloud(false).visible(Cloud));
        old.apply(Change::Show(Cloud, false));
        assert!(!old.layout.for_cloud(true).visible(Cloud));
        fs::remove_file(file.with_extension("lock"))?;
        fs::remove_file(file)?;
        fs::remove_dir(dir)
    }
}
