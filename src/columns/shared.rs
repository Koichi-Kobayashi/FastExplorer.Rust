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
        let index = |c| {
            rows.iter()
                .find(|r| r["Id"].as_str().and_then(column) == Some(c))
                .and_then(|r| crate::interop::unsigned(&r["DisplayIndex"]))
        };
        self.layout.order.sort_by_key(|&c| {
            if c == Column::Name {
                return 0;
            }
            // WPF の DetailsColumnSetting.Normalize と同様、旧設定にない状態列は
            // 名前の直後へ。保存済みの DisplayIndex は末尾指定も含めて尊重する。
            if c == Column::Cloud && index(c).is_none() {
                return 1;
            }
            index(c).unwrap_or(u64::MAX).saturating_add(2)
        });
        for c in COLUMNS {
            let Some(row) = rows
                .iter()
                .find(|r| r["Id"].as_str().and_then(column) == Some(c))
            else {
                continue;
            };
            if let Some(w) = row["Width"]
                .as_f64()
                .or_else(|| row["Width"].as_str()?.parse().ok())
                && w.is_finite()
                && w > 0.0
            {
                self.shared_widths[c as usize] = (w.round() as u16).clamp(minimum(c), 10_000);
            }
            if let Some(show) = crate::interop::boolean(&row["IsVisible"]) {
                self.apply(Change::Show(c, show));
            }
        }
    }

    pub fn import_shared_widths(&mut self, rows: Vec<(u64, Widths)>) {
        // 旧設定と SQLite の合計が上限を超える場合、1件ごとに最大1万件を
        // 探し直さず、最初にあふれた時点の古い順を一度だけ用意する。
        let mut oldest = None;
        for (key, widths) in rows {
            if self.widths.len() == LIMIT && !self.widths.contains_key(&key) {
                let candidates = oldest.get_or_insert_with(|| {
                    let mut stamps: Vec<_> = self
                        .widths
                        .iter()
                        .map(|(&key, &(stamp, _))| (stamp, key))
                        .collect();
                    stamps.sort_unstable();
                    stamps.into_iter()
                });
                for (stamp, candidate) in candidates {
                    // 読み込み途中で更新した場所は既に新しいので残す。
                    if self.widths.get(&candidate).is_some_and(|v| v.0 == stamp) {
                        self.widths.remove(&candidate);
                        break;
                    }
                }
            }
            self.import_widths(key, widths);
        }
    }

    pub(super) fn import_widths(&mut self, key: u64, widths: Widths) {
        let mut target = self.local_widths(key);
        for (dest, w) in target.iter_mut().zip(widths) {
            if w != 0 {
                *dest = w;
            }
        }
        self.remember(key, target);
    }
}

pub fn save_layout(root: &Path, previous: Layout, change: Change) -> io::Result<()> {
    if matches!(change, Change::Width(..) | Change::ResetWidths(..)) {
        return Ok(());
    }
    file::update(&root.join("window_settings.json"), json!({}), |d| {
        // 初回の共有保存でも columns-v1.txt 由来の並びをリセットしない。
        // 他の窓が既に共有設定を更新していた場合は、そちらに今回の操作だけを反映。
        let mut current = Settings {
            layout: previous,
            ..Default::default()
        };
        current.apply_shared(d);
        current.apply(change);
        let mut rows = match &d["DetailsColumns"] {
            Value::Null => Vec::new(),
            Value::Array(rows) => rows.clone(),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "DetailsColumns に配列が必要です",
                ));
            }
        };
        // WPF 専用の列（元の場所など）の番号と重ならないようにする。
        let reserved: Vec<_> = rows
            .iter()
            .filter(|row| row["Id"].as_str().and_then(column).is_none())
            .filter_map(|row| crate::interop::unsigned(&row["DisplayIndex"]))
            .collect();
        let mut index = 0_u64;
        for c in current.layout.order {
            let Some(id) = id(c) else { continue };
            let row = if let Some(pos) = rows.iter().position(|row| row["Id"] == id) {
                &mut rows[pos]
            } else {
                rows.push(json!({"Id":id,"Width":0}));
                rows.last_mut().ok_or_else(invalid)?
            };
            while reserved.contains(&index) {
                index += 1;
            }
            row["DisplayIndex"] = json!(index);
            index += 1;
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

#[test]
fn busy_widths_keep_the_short_timeout_and_reject_stale_saves() -> io::Result<()> {
    // タグの延長待機を列幅に持ち込まない。別接続が確定した幅は古い要求で戻さない。
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let folder = root.join("資料");
    let change = |width| Change::Width(folder_key(&folder), Column::Name, width);
    save_width(root, &folder, change(240), 1)?;
    let peer = open(root)?;
    let timeout: i64 = peer
        .pragma_query_value(None, "busy_timeout", |row| row.get(0))
        .map_err(db)?;
    assert_eq!(timeout, 2000);
    peer.execute_batch("BEGIN IMMEDIATE; UPDATE folder_column_widths SET width=360, modified=3")
        .map_err(db)?;
    let err = save_width(root, &folder, change(280), 2).unwrap_err();
    assert_eq!(
        err.get_ref()
            .and_then(|e| e.downcast_ref::<rusqlite::Error>())
            .and_then(rusqlite::Error::sqlite_error_code),
        Some(rusqlite::ErrorCode::DatabaseBusy)
    );
    peer.execute_batch("COMMIT").map_err(db)?;
    save_width(root, &folder, change(280), 2)?;
    let stored = || -> io::Result<u16> {
        let rows = widths(root)?;
        assert_eq!(rows.len(), 1);
        Ok(rows[0].1[Column::Name as usize])
    };
    assert_eq!(stored()?, 360);
    save_width(root, &folder, change(400), 4)?;
    assert_eq!(stored()?, 400);
    Ok(())
}
