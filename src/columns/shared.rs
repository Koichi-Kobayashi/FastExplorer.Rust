//! 表示列は共通 JSON、場所別の列幅は WPF が使う SQLite に保存する。
use super::*;
use crate::interop::file::{self, invalid};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

pub(super) fn id(column: Column) -> Option<&'static str> {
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

pub(super) fn column(name: &str) -> Option<Column> {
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
        self.layout.tag_path = PathColumn::read(rows, self.layout, index);
        self.layout.bin = bin::ExtraColumns::read(rows, index);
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
                self.shared_widths[c as usize] = (w as f32).clamp(MIN_WIDTH, 10_000.0);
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
        // 先に編集された列だけを上書きし、未編集の列にはDBの値を適用する。
        for change in self.pending_widths.take().unwrap_or_default() {
            self.apply(change);
        }
    }

    pub(super) fn import_widths(&mut self, key: u64, widths: Widths) {
        let mut target = self.local_widths(key);
        for (dest, w) in target.iter_mut().zip(widths) {
            if w != 0.0 {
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
        if bin::update(&mut rows, current.layout, change)
            || tag_path::update(&mut rows, current.layout, change)
        {
            // 幅と可視性だけの変更なら、通常列や未対応の列には一切触れない。
            d["DetailsColumns"] = Value::Array(rows);
            return Ok(());
        }
        // 仮想フォルダー専用列や未知の列の番号と重ならないようにする。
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

pub(crate) fn busy(error: &io::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
    matches!(
        error
            .get_ref()
            .and_then(|e| e.downcast_ref::<rusqlite::Error>())
            .and_then(rusqlite::Error::sqlite_error_code),
        Some(DatabaseBusy | DatabaseLocked)
    )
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
    // 起動時は読み取りだけに限定する。別窓のロック中にテーブル作成や
    // SQLite 内の待機を挟まず、設定スレッドへ制御を戻す。
    let db_file = Connection::open_with_flags(
        root.join("folder_column_widths.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(db)?;
    db_file
        .busy_timeout(std::time::Duration::ZERO)
        .map_err(db)?;
    let mut query = db_file
        .prepare("SELECT folder,column_id,width FROM folder_column_widths ORDER BY accessed DESC,folder,column_id LIMIT 90000")
        .map_err(db)?;
    let mut rows = query.query([]).map_err(db)?;
    // 順序のない HashMap から戻すと起動直後に最近使った場所が追い出される。
    // 各フォルダーの最初の行が MAX(accessed)。同順位は削除時と同じパス順で決める。
    let mut positions = HashMap::<u64, usize>::new();
    let mut out = Vec::<(u64, Widths)>::new();
    while let Some(row) = rows.next().map_err(db)? {
        let Some(c) = column(&row.get::<_, String>(1).map_err(db)?) else {
            continue;
        };
        let path = row.get::<_, String>(0).map_err(db)?;
        let key = folder_key(Path::new(&path));
        let width: f64 = row.get(2).map_err(db)?;
        if width > 0. && width <= 10000. && (out.len() < LIMIT || positions.contains_key(&key)) {
            let index = *positions.entry(key).or_insert_with(|| {
                out.push((key, Widths::default()));
                out.len() - 1
            });
            out[index].1[c as usize] = (width as f32).max(MIN_WIDTH);
        }
    }
    out.reverse();
    Ok(out)
}

fn folder_name(path: &Path) -> io::Result<String> {
    let mut folder = file::upper(path.to_str().ok_or_else(invalid)?).replace('/', r"\");
    if let Some(unc) = folder.strip_prefix(r"\\?\UNC\") {
        folder = format!(r"\\{unc}");
    } else if let Some(s) = folder.strip_prefix(r"\\?\") {
        folder = s.into();
    }
    if folder.len() > 3 {
        folder.truncate(folder.trim_end_matches('\\').len());
    }
    Ok(folder)
}

// 参照でDBを作成したり、幅の保存を待たせたりしない。変更日時には触れない。
pub fn visit(root: &Path, path: &Path, stamp: i64) -> io::Result<()> {
    if !path.is_absolute() {
        return Ok(());
    }
    let c = Connection::open_with_flags(
        root.join("folder_column_widths.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .map_err(db)?;
    c.busy_timeout(std::time::Duration::ZERO).map_err(db)?;
    c.execute(
        "UPDATE folder_column_widths SET accessed=?2 WHERE folder=?1 AND accessed<?2",
        params![folder_name(path)?, stamp],
    )
    .map_err(db)?;
    Ok(())
}

#[cfg(test)]
pub fn save_width(root: &Path, path: &Path, change: Change, stamp: i64) -> io::Result<()> {
    if !path.is_absolute() {
        return Ok(());
    }
    write(&mut open(root)?, &folder_name(path)?, change, stamp, None)
}

fn write(
    c: &mut Connection,
    folder: &str,
    change: Change,
    stamp: i64,
    version: Option<i64>,
) -> io::Result<()> {
    let tx = c
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(db)?;
    if let Some(version) = version
        && data_version(&tx)? != version
    {
        // 初回のロック中に別プロセスが削除・リセットした幅も復活させない。
        return Err(io::Error::other(
            "列幅の保存待ちの間にほかの接続がデータベースを変更しました",
        ));
    }
    match change {
        Change::Width(_, col, width) => {
            if let Some(id) = id(col) {
                tx.execute("INSERT INTO folder_column_widths(folder,column_id,width,modified,accessed) VALUES(?1,?2,?3,?4,?4)
             ON CONFLICT(folder,column_id) DO UPDATE SET width=excluded.width,modified=excluded.modified,accessed=MAX(accessed,excluded.accessed) WHERE excluded.modified>=modified",
                params![folder,id,width.clamp(MIN_WIDTH,10_000.0) as f64,stamp]).map_err(db)?;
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

fn data_version(c: &Connection) -> io::Result<i64> {
    c.pragma_query_value(None, "data_version", |row| row.get(0))
        .map_err(db)
}

// SQLite の競合だけを再試行する。data_version は同じ接続でだけ比較できる。
// 待機中はトランザクションを保持せず、設定スレッドはほかの保存を処理できる。
pub struct Retry {
    connection: Connection,
    folder: String,
    change: Change,
    stamp: i64,
    version: i64,
    deadline: std::time::Instant,
    remaining_attempts: u8,
}

impl Retry {
    pub fn save(root: &Path, path: &Path, change: Change, stamp: i64) -> io::Result<Option<Self>> {
        if !path.is_absolute() {
            return Ok(None);
        }
        let folder = folder_name(path)?;
        let mut connection = open(root)?;
        let version = data_version(&connection)?;
        if let Err(error) = write(&mut connection, &folder, change, stamp, None) {
            if !busy(&error) {
                return Err(error);
            }
            return Ok(Some(Self {
                connection,
                folder,
                change,
                stamp,
                version,
                deadline: std::time::Instant::now() + std::time::Duration::from_secs(2),
                remaining_attempts: 3,
            }));
        }
        Ok(None)
    }

    pub fn remaining(&self) -> std::time::Duration {
        self.deadline
            .saturating_duration_since(std::time::Instant::now())
    }

    pub fn retry(mut self, allow_wait: bool) -> io::Result<Option<Self>> {
        self.connection
            .busy_timeout(std::time::Duration::ZERO)
            .map_err(db)?;
        let result = write(
            &mut self.connection,
            &self.folder,
            self.change,
            self.stamp,
            Some(self.version),
        );
        if allow_wait && self.remaining_attempts > 1 && result.as_ref().is_err_and(busy) {
            self.remaining_attempts -= 1;
            self.deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            return Ok(Some(self));
        }
        result.map(|()| None)
    }
}

#[test]
fn fractional_widths_and_visits_survive_reopen_and_the_folder_limit() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let folder = root.join("幅 例");
    let key = folder_key(&folder);
    let name = Column::Name as usize;
    let change = |w| Change::Width(key, Column::Name, w);
    // 参照だけではDBを作らない。WPFの実数幅を変更するまで保持する。
    let _ = visit(root, &folder, 1);
    assert!(!root.join("folder_column_widths.db").exists());
    let c = open(root)?;
    c.execute(
        "INSERT INTO folder_column_widths VALUES(?1,'Name',100.5,1,1)",
        [folder_name(&folder)?],
    )
    .map_err(db)?;
    let mut settings = Settings::default();
    settings.import_shared_widths(widths(root)?);
    assert_eq!(settings.editing_widths(key, false)[name], 100.5);
    assert_eq!(settings.editing_widths(key, true)[name], 120.0);
    assert_eq!(settings.widths(key)[name], 100.5);
    assert_eq!(settings.widths(key + 1)[name], 0.0);
    visit(root, &folder, 50_000)?;
    save_width(root, &folder, change(99.25), 2)?;
    visit(root, &folder, 3)?;
    let times: (i64, i64) = c
        .query_row(
            "SELECT modified, accessed FROM folder_column_widths",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(db)?;
    assert_eq!(times, (2, 50_000));
    // ファイルは増やさず、上限+1か所の記録をSQLite内だけで生成する。
    c.execute(
        r"WITH RECURSIVE seq(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM seq WHERE n<?1)
          INSERT INTO folder_column_widths SELECT 'C:\F' || n, 'Name', 43.75, n, n FROM seq",
        [LIMIT as i64],
    )
    .map_err(db)?;
    let newest = root.join("新規");
    save_width(
        root,
        &newest,
        Change::Width(folder_key(&newest), Column::Name, 13.0),
        60_000,
    )?;
    let mut reopened = Settings::default();
    reopened.import_shared_widths(widths(root)?);
    assert_eq!(reopened.widths.len(), LIMIT);
    assert_eq!(reopened.widths(key)[name], 99.25);
    assert_eq!(reopened.widths(folder_key(&newest))[name], MIN_WIDTH);
    let id = |n| folder_key(Path::new(&format!(r"C:\F{n}")));
    assert_eq!(reopened.widths(id(2))[name], 0.0);
    assert_eq!(reopened.widths(id(3))[name], 43.75);
    assert!(reopened.visit(id(3)));
    reopened.apply(Change::Width(id(LIMIT + 1), Column::Size, 55.5));
    assert_eq!(reopened.widths(id(3))[name], 43.75);
    assert_eq!(reopened.widths(id(4))[name], 0.0);
    Ok(())
}

#[test]
fn busy_width_retry_saves_after_unlock_but_never_revives_a_peer_reset() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let folder = root.join("資料");
    let change = Change::Width(folder_key(&folder), Column::Name, 100.5);
    let peer = open(root)?;
    peer.execute_batch("BEGIN IMMEDIATE").map_err(db)?;
    let wait = Retry::save(root, &folder, change, 1)?.expect("一時的な競合は再試行する");
    let wait = wait.retry(true)?.expect("競合が続くときは再度待機");
    peer.execute_batch("COMMIT").map_err(db)?;
    let wait = wait.retry(false)?;
    assert!(wait.is_none());
    assert_eq!(widths(root)?[0].1[Column::Name as usize], 100.5);
    peer.execute_batch("BEGIN IMMEDIATE; DELETE FROM folder_column_widths")
        .map_err(db)?;
    let wait = Retry::save(root, &folder, change, 2)?.expect("競合中");
    let wait = wait.retry(true)?.expect("別窓のリセット確定を待つ");
    peer.execute_batch("COMMIT").map_err(db)?;
    assert!(wait.retry(false).is_err());
    assert!(widths(root)?.is_empty());
    Ok(())
}

#[test]
fn busy_widths_keep_the_short_timeout_and_reject_stale_saves() -> io::Result<()> {
    // タグの延長待機を列幅に持ち込まない。別接続が確定した幅は古い要求で戻さない。
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let folder = root.join("資料");
    let change = |width| Change::Width(folder_key(&folder), Column::Name, width);
    save_width(root, &folder, change(240.0), 1)?;
    let peer = open(root)?;
    let timeout: i64 = peer
        .pragma_query_value(None, "busy_timeout", |row| row.get(0))
        .map_err(db)?;
    assert_eq!(timeout, 2000);
    peer.execute_batch("BEGIN IMMEDIATE; UPDATE folder_column_widths SET width=360, modified=3")
        .map_err(db)?;
    let err = save_width(root, &folder, change(280.0), 2).unwrap_err();
    assert_eq!(
        err.get_ref()
            .and_then(|e| e.downcast_ref::<rusqlite::Error>())
            .and_then(rusqlite::Error::sqlite_error_code),
        Some(rusqlite::ErrorCode::DatabaseBusy)
    );
    peer.execute_batch("COMMIT").map_err(db)?;
    save_width(root, &folder, change(280.0), 2)?;
    let stored = || -> io::Result<f32> {
        let rows = widths(root)?;
        assert_eq!(rows.len(), 1);
        Ok(rows[0].1[Column::Name as usize])
    };
    assert_eq!(stored()?, 360.0);
    save_width(root, &folder, change(400.0), 4)?;
    assert_eq!(stored()?, 400.0);
    Ok(())
}
