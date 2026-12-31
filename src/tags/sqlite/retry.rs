//! ファイル操作は完了済み。確認済みの移動でタグの書き込みを開始できなかった
//! 場合だけ、同じ設定スレッドで、最初の照合情報を維持したまま再試行する。
use super::*;
use crate::journal::{Guards, Step, Version};
use rusqlite::Transaction;
use std::{
    collections::{BTreeSet, HashMap},
    fs::{File, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::Component,
    time::Instant,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ,
};

fn conflict() -> io::Error {
    io::Error::other("タグが変更または削除されました。最新の一覧を確認してください")
}

// 表示用に大小文字の違いを統合する前の行を照合する。対象外のパスや
// 個人用タグへの同時書き込みは再試行を妨げない。
type Assignments = BTreeMap<(String, i64), (u64, String)>;

fn snapshot(
    c: &Connection,
    before: &Tags,
    moves: &Relocations<'_>,
    affected: &BTreeSet<PathBuf>,
) -> io::Result<Assignments> {
    if !version(c)? {
        return Err(invalid());
    }
    let mut stmt = c
        .prepare(
            "SELECT a.path,a.tag_id,t.tag_key_id,a.assigned_utc,k.key,k.created_utc
         FROM tag_assignments a JOIN tags t USING(tag_id)
         JOIN tag_keys k USING(tag_key_id) WHERE t.owner IS NULL",
        )
        .map_err(db)?;
    let mut rows = stmt.query([]).map_err(db)?;
    let mut result = Assignments::new();
    // 片方のタグだけ外れた場合も、残りの行だけで照合成功にしない。
    let mut missing: BTreeSet<_> = affected
        .iter()
        .filter_map(|k| before.paths.get(k).map(|(_, ids)| (k, ids)))
        .flat_map(|(k, ids)| ids.iter().map(move |&id| (k, id)))
        .collect();
    while let Some(row) = rows.next().map_err(db)? {
        let original: String = row.get(0).map_err(db)?;
        // 実際の移動と同じ表記で対象を判定し、行の同一性は元の表記で比較する。
        let cleaned = stored_path(&original);
        let path = Path::new(cleaned.as_ref());
        let old = key(path);
        let Some(k) = affected.get(&old) else {
            if moves.destination(&old, path).is_some() {
                return Err(conflict());
            }
            continue;
        };
        let id = u64::try_from(row.get::<_, i64>(2).map_err(db)?).map_err(|_| invalid())?;
        if !before.has(path, id)
            || before.key_for_id(id) != Some(row.get::<_, String>(4).map_err(db)?.as_str())
            || before.versions.get(&id).ok_or_else(conflict)?.created
                != row.get::<_, String>(5).map_err(db)?
        {
            return Err(conflict());
        }
        missing.remove(&(k, id));
        result.insert(
            (original, row.get(1).map_err(db)?),
            (id, row.get(3).map_err(db)?),
        );
    }
    if !missing.is_empty() {
        return Err(conflict());
    }
    Ok(result)
}

pub(super) fn begin<'a>(
    c: &'a mut Connection,
    before: &Tags,
    edit: &Edit,
    pause: impl FnOnce(),
    mut wait_if_idle: impl FnMut(Duration) -> bool,
) -> io::Result<(Transaction<'a>, Option<Vec<File>>)> {
    let (steps, forward) = match edit {
        Edit::Moved(steps, forward) => (steps, *forward),
        Edit::Transferred(steps, _) => (steps, true),
        _ => {
            return Ok((
                c.transaction_with_behavior(TransactionBehavior::Immediate)
                    .map_err(db)?,
                None,
            ));
        }
    };
    // 通常の busy_timeout の内側で待機が終わると、競合した事実を検出できない。
    // 履歴にある対象の移動ではまず待機なしで試し、従来の2回分を再照合側に集める。
    let retryable = !before.paths.is_empty()
        && steps.iter().any(|s| {
            if !s.moves_tags() {
                return false;
            }
            let (from, to) = s.paths(forward);
            let old = key(from);
            old != key(to)
                && before
                    .paths
                    .range(old.clone()..)
                    .next()
                    .is_some_and(|(path, _)| path.starts_with(&old))
        });
    if !retryable {
        return Ok((
            c.transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(db)?,
            None,
        ));
    }
    let timeout: u32 = c
        .pragma_query_value(None, "busy_timeout", |row| row.get(0))
        .map_err(db)?;
    let timeout = Duration::from_millis(timeout.into());
    // 失敗した接続を再利用するため共有参照で開始する。呼び出し元では接続を
    // 排他借用し、BEGIN に成功した後のエラーや COMMIT は再実行しない。
    let attempt = |wait| {
        c.busy_timeout(wait)?;
        let tx = Transaction::new_unchecked(c, TransactionBehavior::Immediate);
        c.busy_timeout(timeout)?;
        tx
    };
    let started = Instant::now();
    let first = match attempt(Duration::ZERO) {
        Ok(tx) => return Ok((tx, None)),
        Err(e) if busy(&e) => e,
        Err(e) => return Err(db(e)),
    };
    let moves = edit.relocations().ok_or_else(invalid)?;
    let verified: HashMap<_, &Step> = steps
        .iter()
        .filter(|s| s.moves_tags())
        .map(|s| (key(s.paths(forward).0), s))
        .collect();
    let mut targets = BTreeMap::new();
    let mut descendants = BTreeSet::new();
    let mut affected = BTreeSet::new();
    for (old, (path, _)) in &before.paths {
        let Some(root) = old.ancestors().find(|p| moves.0.contains_key(*p)) else {
            continue;
        };
        // Shell の通知だけの移動先には遅延適用しない。親の移動に子の個別指定が
        // 重なった場合は、実際の書き込みと同じく深い指定を優先する。
        let Some(&step) = verified.get(root) else {
            return Err(db(first));
        };
        let mut to = step.paths(forward).1.to_path_buf();
        if key(&to) == root || (root != old && !step.moves_directory()) {
            return Err(db(first));
        }
        for part in path.components().skip(root.components().count()) {
            let Component::Normal(name) = part else {
                return Err(conflict());
            };
            if name.as_encoded_bytes().contains(&b':') {
                return Err(conflict());
            }
            to.push(name);
            descendants.insert(to.clone());
        }
        targets.insert(root, step);
        affected.insert(old.clone());
        affected.insert(key(&to));
    }
    if targets.is_empty() {
        return Err(db(first));
    }
    let original = snapshot(c, before, &moves, &affected)?;
    if original.is_empty() {
        return Err(conflict());
    }
    // 親の一致だけで子の同一性を決めない。タグ付きの経路だけを親から順に開き、
    // 途中のリンクや差し替えを拒否する。待機中はハンドルを閉じておく。
    let inspect = || -> io::Result<_> {
        let mut parents = Guards::default();
        let mut files = Vec::with_capacity(targets.len() + descendants.len());
        for step in targets.values() {
            parents.check(step)?;
            files.push(step.guard_tag_move(forward)?);
        }
        let mut versions = Vec::with_capacity(descendants.len());
        for path in &descendants {
            let file = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES.0)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
                .share_mode(FILE_SHARE_READ.0)
                .open(path)?;
            versions.push(Version::inspect(&file)?);
            files.push(file);
        }
        Ok((versions, files))
    };
    let versions = inspect()?.0;
    pause();
    // WPF のタグ用接続と同じ30秒を上限にする。従来の待機時間を使い切ったら、
    // 次の保存要求・終了通知が届くまでの空き時間だけを使う。待機中には
    // トランザクションもファイルハンドルも保持せず、移動そのものは繰り返さない。
    const BUDGET: Duration = Duration::from_secs(30);
    let remaining = || BUDGET.saturating_sub(started.elapsed());
    let mut wait = timeout.saturating_mul(2).min(remaining());
    let tx = loop {
        match attempt(wait) {
            Ok(tx) => break tx,
            Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {
                let interval = remaining().min(Duration::from_millis(125));
                if interval.is_zero() || !wait_if_idle(interval) {
                    return Err(db(e));
                }
                wait = Duration::ZERO;
            }
            Err(e) => return Err(db(e)),
        }
    };
    if snapshot(&tx, before, &moves, &affected)? != original {
        return Err(conflict());
    }
    let (current, files) = inspect()?;
    if current != versions {
        return Err(conflict());
    }
    Ok((tx, Some(files)))
}

#[cfg(test)]
mod tests;
