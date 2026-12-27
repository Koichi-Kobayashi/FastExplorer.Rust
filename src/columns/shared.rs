//! 表示列は共通 JSON、場所別の列幅は WPF が使う SQLite に保存する。
use super::*;
use crate::interop::file::{self, invalid};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

fn id(column: Column) -> Option<&'static str> {
    match column {
        Column::Name => Some("Name"),
        Column::Size => Some("Size"),
        Column::Kind => Some("Extension"),
        Column::Modified => Some("LastModified"),
        Column::Tags => Some("TagsText"),
        Column::Cloud => Some("CloudStatus"),
        _ => None,
    }
}

fn column(name: &str) -> Option<Column> {
    COLUMNS.into_iter().find(|c| id(*c) == Some(name))
}

impl Settings {
    pub fn apply_shared(&mut self, d: &Value) {
        let Some(rows) = d["DetailsColumns"].as_array().filter(|v| !v.is_empty()) else {
            return;
        };
        self.layout.order.sort_by_key(|&c| {
            if c == Column::Name {
                return 0;
            }
            rows.iter()
                .find(|r| r["Id"].as_str().and_then(column) == Some(c))
                .and_then(|r| r["DisplayIndex"].as_u64())
                .unwrap_or(u64::MAX)
                .saturating_add(1)
        });
        for row in rows {
            if let Some(c) = row["Id"].as_str().and_then(column)
                && let Some(show) = row["IsVisible"].as_bool()
            {
                self.apply(Change::Show(c, show));
            }
        }
    }
    pub fn import_widths(&mut self, key: u64, widths: Widths) {
        let mut target = self.widths(key);
        for (dest, w) in target.iter_mut().zip(widths) {
            if w != 0 {
                *dest = w;
            }
        }
        self.remember(key, target);
    }
}

pub fn save_layout(root: &Path, change: Change) -> io::Result<()> {
    if matches!(change, Change::Width(..) | Change::ResetWidths(..)) {
        return Ok(());
    }
    file::update(&root.join("window_settings.json"), json!({}), |d| {
        let mut current = Settings::default();
        current.apply_shared(d);
        current.apply(change);
        let mut rows = d["DetailsColumns"].as_array().cloned().unwrap_or_default();
        for (index, c) in current.layout.order.into_iter().enumerate() {
            let Some(id) = id(c) else { continue };
            let row = if let Some(pos) = rows.iter().position(|row| row["Id"] == id) {
                &mut rows[pos]
            } else {
                rows.push(json!({"Id":id,"Width":0}));
                rows.last_mut().ok_or_else(invalid)?
            };
            row["DisplayIndex"] = json!(index);
            // 通常のフォルダーで他の列を変更しても、OneDrive の状態列設定は維持する。
            row["IsVisible"] = json!(current.layout.configured(c));
        }
        d["DetailsColumns"] = json!(rows);
        Ok(())
    })?;
    Ok(())
}

const DDL: &str = include_str!("../../docs/interoperability/widths-v1.sql");
fn db(c: rusqlite::Error) -> io::Error {
    io::Error::other(c)
}
fn open(root: &Path) -> io::Result<Connection> {
    fs::create_dir_all(root)?;
    let c = Connection::open(root.join("folder_column_widths.db")).map_err(db)?;
    c.busy_timeout(std::time::Duration::from_secs(2))
        .map_err(db)?;
    c.execute_batch(DDL).map_err(db)?;
    Ok(c)
}

pub fn widths(root: &Path) -> io::Result<Vec<(u64, Widths)>> {
    if !root.join("folder_column_widths.db").try_exists()? {
        return Ok(vec![]);
    }
    let db_file = open(root)?;
    let mut query=db_file.prepare("SELECT folder,column_id,width FROM folder_column_widths ORDER BY accessed DESC LIMIT 90000").map_err(db)?;
    let mut rows = query.query([]).map_err(db)?;
    let mut out = HashMap::<u64, Widths>::new();
    while let Some(row) = rows.next().map_err(db)? {
        let Some(c) = column(&row.get::<_, String>(1).map_err(db)?) else {
            continue;
        };
        let path = row.get::<_, String>(0).map_err(db)?;
        let key = folder_key(Path::new(&path));
        let width: f64 = row.get(2).map_err(db)?;
        if width > 0. && width <= 10000. && (out.len() < LIMIT || out.contains_key(&key)) {
            out.entry(key).or_default()[c as usize] = (width.round() as u16).max(minimum(c));
        }
    }
    Ok(out.into_iter().collect())
}

pub fn save_width(root: &Path, path: &Path, change: Change, stamp: i64) -> io::Result<()> {
    if !path.is_absolute() {
        return Ok(());
    }
    let mut folder = file::upper(path.to_str().ok_or_else(invalid)?).replace('/', r"\");
    if let Some(unc) = folder.strip_prefix(r"\\?\UNC\") {
        folder = format!(r"\\{unc}");
    } else if let Some(s) = folder.strip_prefix(r"\\?\") {
        folder = s.into();
    }
    if folder.len() > 3 {
        folder.truncate(folder.trim_end_matches('\\').len());
    }
    let mut c = open(root)?;
    let tx = c
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(db)?;
    match change {
        Change::Width(_, col, width) => {
            if let Some(id) = id(col) {
                tx.execute("INSERT INTO folder_column_widths(folder,column_id,width,modified,accessed) VALUES(?1,?2,?3,?4,?4)
             ON CONFLICT(folder,column_id) DO UPDATE SET width=excluded.width,modified=excluded.modified,accessed=excluded.accessed WHERE excluded.modified>=modified",
                params![folder,id,width.clamp(minimum(col),10000) as f64,stamp]).map_err(db)?;
                tx.execute("DELETE FROM folder_column_widths WHERE folder IN (SELECT folder FROM folder_column_widths GROUP BY folder ORDER BY MAX(accessed) DESC,folder LIMIT -1 OFFSET 10000)",[]).map_err(db)?;
            }
        }
        Change::ResetWidths(_) => {
            for id in COLUMNS.into_iter().filter_map(id) {
                tx.execute("DELETE FROM folder_column_widths WHERE folder=? AND column_id=? AND modified<=?",params![folder,id,stamp]).map_err(db)?;
            }
        }
        _ => {}
    }
    tx.commit().map_err(db)?;
    Ok(())
}
