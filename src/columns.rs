//! 詳細一覧の列設定。表示と順序は全タブで共有し、手動で変えた幅だけを場所別に記録する。
pub(crate) mod shared;
use crate::language::tr;
use crate::settings::{self, Save, Store};
use fast_explorer::entries::Column;
use std::{
    collections::HashMap,
    fs,
    hash::{DefaultHasher, Hasher},
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::Path,
};

pub const COLUMNS: [Column; 7] = [
    Column::Name,
    Column::Size,
    Column::Kind,
    Column::Modified,
    Column::Created,
    Column::Cloud,
    Column::Tags,
];
pub type Widths = [u16; COLUMNS.len()]; // 0 はウィンドウ幅に合わせて自動調整する。
const LIMIT: usize = 10_000;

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

pub fn minimum(column: Column) -> u16 {
    match column {
        Column::Name => 120,
        Column::Size => 76,
        Column::Kind => 60,
        Column::Cloud | Column::Tags => 64,
        Column::Modified | Column::Created => 92,
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Show(Column, bool),
    Move(Column, Column),
    Width(u64, Column, u16),
    ResetWidths(u64),
    ResetLayout,
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub order: [Column; COLUMNS.len()],
    visible: u8,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            order: COLUMNS,
            visible: 0b01111,
        }
    }
}

impl Layout {
    // 上位ビットは状態列を手動で切り替えた印。未設定時だけOneDrive配下で自動表示する。
    pub fn for_cloud(mut self, cloud: bool) -> Self {
        if cloud && self.visible & 128 == 0 {
            self.visible |= 1 << Column::Cloud as u8;
        }
        self
    }
    pub fn visible(self, column: Column) -> bool {
        self.visible & (1 << column as u8) != 0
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
    widths: HashMap<u64, (u64, Widths)>,
    sequence: u64,
}

impl Settings {
    pub fn widths(&self, key: u64) -> Widths {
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
            Change::Show(c, show) if c != Column::Name => {
                if c == Column::Cloud {
                    self.layout.visible |= 128;
                }
                let bit = 1 << c as u8;
                if show {
                    self.layout.visible |= bit;
                } else {
                    self.layout.visible &= !bit;
                }
            }
            Change::Show(..) => {}
            Change::Move(from, to) => {
                // OneDrive内で自動表示された状態列も移動できる。ほかの場所での表示設定は維持する。
                let mut layout = self
                    .layout
                    .for_cloud(from == Column::Cloud || to == Column::Cloud);
                layout.move_column(from, to);
                self.layout.order = layout.order;
            }
            Change::ResetLayout => self.layout = Layout::default(),
            Change::ResetWidths(key) => {
                self.widths.remove(&key);
            }
            Change::Width(key, column, width) => {
                let mut widths = self.widths(key);
                widths[column as usize] = width.clamp(minimum(column), 10_000);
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
                // 以前の5列の配置と幅をそのまま引き継ぎ、追加列を末尾に置く。
                order.extend_from_slice(&COLUMNS[order.len()..]);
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
                if let Some(w) = fields.next().and_then(|v| v.parse::<u16>().ok())
                    && (minimum(c)..=10_000).contains(&w)
                {
                    widths[c as usize] = w;
                }
            }
            settings.remember(key, widths);
        }
        Ok(settings)
    }

    pub fn save_change(path: &Path, change: Change) -> io::Result<()> {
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
    pub fn edit(&mut self, change: Change, store: Option<&Store>) {
        self.apply(change);
        if let Some(store) = store {
            store.save(Save::Columns(change));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Column::*;

    #[test]
    fn fixed_name_and_hidden_columns_keep_their_position() {
        let mut s = Settings::default();
        s.apply(Change::Show(Name, false));
        s.apply(Change::Move(Size, Name));
        assert!(s.layout.visible(Name));
        assert_eq!(s.layout.order, COLUMNS);
        s.apply(Change::Show(Kind, false));
        s.apply(Change::Move(Modified, Size));
        assert_eq!(
            s.layout.order,
            [Name, Modified, Kind, Size, Created, Cloud, Tags]
        );
        s.apply(Change::ResetLayout);
        assert_eq!(s.layout.order, COLUMNS);
        assert!(!s.layout.visible(Created));
        assert!(s.layout.visible(Kind));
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
            Change::Width(a, Name, 340),
            Change::Width(b, Name, 412),
            Change::Width(a, Kind, 5),
            Change::Move(Kind, Size),
            Change::Show(Created, true),
        ] {
            Settings::save_change(&file, change)?;
        }
        let stored = Settings::read(&file)?;
        assert_eq!(stored.widths(a)[Name as usize], 340);
        assert_eq!(stored.widths(a)[Kind as usize], minimum(Kind));
        assert_eq!(stored.widths(b)[Name as usize], 412);
        assert_eq!(
            stored.layout.order,
            [Name, Kind, Size, Modified, Created, Cloud, Tags]
        );
        assert!(stored.layout.visible(Created));
        Settings::save_change(&file, Change::ResetWidths(a))?;
        let reset = Settings::read(&file)?;
        assert_eq!(reset.widths(a), Widths::default());
        assert_eq!(reset.widths(b), stored.widths(b));
        fs::write(&file, "999 0 0 0 0 0\n42 -1 0 50000 0 0\n")?;
        let invalid = Settings::read(&file)?;
        assert_eq!(invalid.layout.order, COLUMNS);
        assert_eq!(invalid.widths(42), Widths::default());
        fs::write(&file, "15 0 1 2 3 4\n42 300 100 90 140 180\n")?;
        let mut old = Settings::read(&file)?;
        assert_eq!(old.widths(42)[Name as usize], 300);
        assert_eq!(
            old.layout.order,
            [Name, Modified, Kind, Size, Created, Cloud, Tags]
        );
        assert!(old.layout.for_cloud(true).visible(Cloud));
        old.apply(Change::Move(Cloud, Modified));
        assert_eq!(old.layout.order[1], Cloud);
        assert!(!old.layout.for_cloud(false).visible(Cloud));
        old.apply(Change::Show(Cloud, false));
        assert!(!old.layout.for_cloud(true).visible(Cloud));
        fs::remove_file(file.with_extension("lock"))?;
        fs::remove_file(file)?;
        fs::remove_dir(dir)
    }
}
