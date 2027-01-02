//! WPF 版の最近のフォルダー。旧版のパス一覧と利用回数を同じ順序で保存する。
use super::file;
use crate::preferences::RecentFolderLimit;
use fast_explorer::navigation::{Virtual, virtual_place};
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

pub fn ticks() -> i64 {
    let duration = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    621355968000000000 + (duration.as_nanos() / 100) as i64
}

fn integer(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

pub(crate) fn limit(d: &Value) -> Option<RecentFolderLimit> {
    integer(&d["QuickAccessRecentFoldersMaxCount"]).map(RecentFolderLimit::new)
}

fn invalid(field: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("window_settings.json の {field}（未対応の形式のため履歴を保護しました）"),
    )
}

struct Usage {
    count: i32,
    last: i64,
    // 未知のプロパティはこの行を更新しても残す。
    row: Value,
}

fn normalized(s: &str) -> &str {
    let s = s.trim();
    let path = Path::new(s);
    if path.is_absolute() && path.parent().is_some() {
        s.trim_end_matches(['/', '\\'])
    } else {
        s
    }
}

fn key(path: &str) -> PathBuf {
    // 区切り文字も Path で比較する。実在確認やネットワーク接続は行わない。
    PathBuf::from(file::upper(path))
}

fn restore(d: &Value, now: i64) -> io::Result<BTreeMap<PathBuf, Usage>> {
    let mut history = BTreeMap::<PathBuf, Usage>::new();
    let usages = &d["QuickAccessFolderUsages"];
    let paths = &d["QuickAccessRecentFolderPaths"];
    if !usages.is_null() && !usages.is_array() {
        return Err(invalid("QuickAccessFolderUsages"));
    }
    if !paths.is_null() && !paths.is_array() {
        return Err(invalid("QuickAccessRecentFolderPaths"));
    }
    if let Some(rows) = usages.as_array().filter(|rows| !rows.is_empty()) {
        for row in rows {
            if row.is_null() {
                continue;
            }
            let path = normalized(
                row["Path"]
                    .as_str()
                    .ok_or_else(|| invalid("QuickAccessFolderUsages.Path"))?,
            );
            if path.is_empty() {
                continue;
            }
            let number = |field: &str| match &row[field] {
                Value::Null => Ok(0),
                v => integer(v).ok_or_else(|| invalid(&format!("QuickAccessFolderUsages.{field}"))),
            };
            let count = number("AccessCount")?.clamp(1, i32::MAX as i64) as i32;
            let last = number("LastAccessedUtcTicks")?;
            let item = history.entry(key(path)).or_insert_with(|| {
                let mut row = row.clone();
                row["Path"] = json!(path);
                Usage {
                    count: 0,
                    last,
                    row,
                }
            });
            item.count = item.count.saturating_add(count);
            item.last = item.last.max(last);
        }
    } else if let Some(paths) = paths.as_array() {
        // 旧履歴は先頭が最新。利用回数を 1 とし、新しい訪問より前の時刻を順に割り当てる。
        for value in paths.iter().filter(|value| !value.is_null()) {
            let path = normalized(
                value
                    .as_str()
                    .ok_or_else(|| invalid("QuickAccessRecentFolderPaths"))?,
            );
            if path.is_empty() {
                continue;
            }
            let last = now - 1 - history.len() as i64;
            history.entry(key(path)).or_insert_with(|| Usage {
                count: 1,
                last,
                row: json!({"Path":path}),
            });
            if history.len() == RecentFolderLimit::MAX {
                break;
            }
        }
    }
    Ok(history)
}

fn ranked(history: BTreeMap<PathBuf, Usage>, limit: RecentFolderLimit) -> Vec<(PathBuf, Usage)> {
    // 同率・同時刻の場合は BTreeMap の大文字パス順を安定ソートで維持する。
    let mut rows: Vec<_> = history.into_iter().collect();
    rows.sort_by_key(|(_, item)| Reverse((item.count, item.last)));
    rows.truncate(limit.get());
    rows
}

pub(crate) fn folders(d: &Value) -> io::Result<Option<Vec<PathBuf>>> {
    if d["QuickAccessFolderUsages"].is_null() && d["QuickAccessRecentFolderPaths"].is_null() {
        return Ok(None); // 共有履歴のない環境では Rust 独自の履歴を引き続き使う。
    }
    // 設定画面で件数を増やした直後にも表示できるよう、最大 10 件は保持する。
    let rows = ranked(restore(d, ticks())?, RecentFolderLimit::default());
    Ok(Some(
        rows.into_iter()
            .filter_map(|(_, item)| item.row["Path"].as_str().map(PathBuf::from))
            .filter(|p| {
                p.is_absolute()
                    || matches!(
                        virtual_place(p),
                        Some(Virtual::RecycleBin | Virtual::Network)
                    )
            })
            .collect(),
    ))
}

pub fn record(d: &Value, folder: &Path, fallback: &Value) -> io::Result<Vec<Value>> {
    let limit = limit(d).or_else(|| limit(fallback)).unwrap_or_default();
    let now = ticks();
    let path = normalized(folder.to_str().ok_or_else(file::invalid)?);
    let mut history = restore(d, now)?;
    // 上限を下げた場合、すでに対象外の古い回数を次の訪問に加算しない。
    if history.len() > limit.get() {
        history = ranked(history, limit).into_iter().collect();
    }
    let item = history.entry(key(path)).or_insert_with(|| Usage {
        count: 0,
        last: now,
        row: json!({"Path":path}),
    });
    item.count = item.count.saturating_add(1);
    item.last = now;
    Ok(ranked(history, limit)
        .into_iter()
        .map(|(_, mut item)| {
            item.row["AccessCount"] = json!(item.count);
            item.row["LastAccessedUtcTicks"] = json!(item.last);
            item.row
        })
        .collect())
}
