//! ファイル操作は完了済み。タグの書き込みを開始できなかった場合だけ、
//! 同じ設定スレッド上で次の操作に進む前に一度だけ再試行する。
use super::*;
use crate::journal::{Guards, Step};
use rusqlite::Transaction;
use std::{collections::HashMap, fs::File};

fn conflict() -> io::Error {
    io::Error::other("タグが変更または削除されました。最新の一覧を確認してください")
}

// 表示用に大小文字の違いを統合する前の行を照合する。対象外のパスや
// 個人用タグへの同時書き込みは再試行を妨げない。
type Assignments = BTreeMap<(String, i64), (u64, String)>;

fn snapshot(c: &Connection, before: &Tags, moves: &Relocations<'_>) -> io::Result<Assignments> {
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
    while let Some(row) = rows.next().map_err(db)? {
        let original: String = row.get(0).map_err(db)?;
        // 実際の移動と同じ表記で対象を判定し、行の同一性は元の表記で比較する。
        let cleaned = stored_path(&original);
        let path = Path::new(cleaned.as_ref());
        if !path.is_absolute() || moves.destination(&key(path), path).is_none() {
            continue;
        }
        let id = u64::try_from(row.get::<_, i64>(2).map_err(db)?).map_err(|_| invalid())?;
        if !before.has(path, id)
            || before.key_for_id(id) != Some(row.get::<_, String>(4).map_err(db)?.as_str())
            || before.versions.get(&id).ok_or_else(conflict)?.created
                != row.get::<_, String>(5).map_err(db)?
        {
            return Err(conflict());
        }
        result.insert(
            (original, row.get(1).map_err(db)?),
            (id, row.get(3).map_err(db)?),
        );
    }
    Ok(result)
}

pub(super) fn begin<'a>(
    c: &'a mut Connection,
    before: &Tags,
    edit: &Edit,
    pause: impl FnOnce(),
) -> io::Result<(Transaction<'a>, Option<Vec<File>>)> {
    // 失敗した接続を再利用するため共有参照で開始する。呼び出し元では接続を
    // 排他借用し、BEGIN に成功した後のエラーや COMMIT は再実行しない。
    let first = match Transaction::new_unchecked(c, TransactionBehavior::Immediate) {
        Ok(tx) => return Ok((tx, None)),
        Err(e) if busy(&e) => e,
        Err(e) => return Err(db(e)),
    };
    let (steps, forward) = match edit {
        Edit::Moved(steps, forward) => (steps, *forward),
        Edit::Transferred(steps, _) => (steps, true),
        _ => return Err(db(first)),
    };
    let moves = edit.relocations().ok_or_else(invalid)?;
    let verified: HashMap<_, &Step> = steps
        .iter()
        .filter(|s| s.moves_tags())
        .map(|s| (key(s.paths(forward).0), s))
        .collect();
    let mut targets = Vec::new();
    for (old, (path, _)) in &before.paths {
        let Some(to) = moves.destination(old, path) else {
            continue;
        };
        // Shell の通知だけの移動先や、親しか確認できない子孫には遅延適用しない。
        let Some(step) = verified.get(old) else {
            return Err(db(first));
        };
        if step.paths(forward).1 != to || key(&to) == *old {
            return Err(db(first));
        }
        targets.push(*step);
    }
    if targets.is_empty() {
        return Err(db(first));
    }
    let original = snapshot(c, before, &moves)?;
    if original.is_empty() {
        return Err(conflict());
    }
    pause();
    let tx = Transaction::new_unchecked(c, TransactionBehavior::Immediate).map_err(db)?;
    if snapshot(&tx, before, &moves)? != original {
        return Err(conflict());
    }
    let mut parents = Guards::default();
    let mut files = Vec::with_capacity(targets.len());
    for step in targets {
        parents.check(step)?;
        files.push(step.guard_tag_move(forward)?);
    }
    Ok((tx, Some(files)))
}

#[cfg(test)]
mod tests;
