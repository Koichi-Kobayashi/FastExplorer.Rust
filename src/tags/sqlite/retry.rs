//! タグの書き込み開始時だけ再試行する。待機中はファイルも DB もロックせず、
//! 書き込み権を得た後で選択対象や移動結果が変わっていないことを照合する。
use super::*;
use crate::journal::{Guards, ParentCache, Step, TransferSource, Version};
use rusqlite::Transaction;
use std::{
    collections::{BTreeSet, HashMap},
    fs::{File, OpenOptions},
    os::windows::fs::OpenOptionsExt,
    path::Component,
    time::Instant,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_READ, FILE_SHARE_WRITE,
};

fn conflict() -> io::Error {
    io::Error::other("タグが変更または削除されました。最新の一覧を確認してください")
}

// 表示用に大小文字の違いを統合する前の行を照合する。対象外のパスや
// 個人用タグへの同時書き込みは再試行を妨げない。
type Assignments = BTreeMap<(String, i64), (u64, String)>;

pub(super) struct Retried {
    // 書き込み権を得てから再照合した実体を COMMIT まで保護する。
    _files: Vec<File>,
    pub(super) database_unchanged: bool,
}

// data_version は同じ接続の待機前後だけで比較する。取得できないときは
// 個人用の追従を許可しない。共有タグは従来どおり割当単位で再照合する。
fn data_version(c: &Connection) -> Option<i64> {
    c.pragma_query_value(None, "data_version", |row| row.get(0))
        .ok()
}

fn snapshot(
    c: &Connection,
    before: &Tags,
    moves: Option<&Relocations<'_>>,
    affected: &BTreeSet<PathBuf>,
    included: impl Fn(u64) -> bool,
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
        .filter(|&(_, id)| included(id))
        .collect();
    while let Some(row) = rows.next().map_err(db)? {
        let original: String = row.get(0).map_err(db)?;
        // 実際の移動と同じ表記で対象を判定し、行の同一性は元の表記で比較する。
        let cleaned = stored_path(&original);
        let path = Path::new(cleaned.as_ref());
        let old = key(path);
        let Some(k) = affected.get(&old) else {
            if moves.is_some_and(|m| m.destination(&old, path).is_some()) {
                return Err(conflict());
            }
            continue;
        };
        let id = u64::try_from(row.get::<_, i64>(2).map_err(db)?).map_err(|_| invalid())?;
        if !included(id) {
            continue;
        }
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

// タグの編集は同じパスでも、変更するタグ以外の操作とは競合させない。
// 定義だけの操作は、ロック取得後の check_targets と使用中判定で照合できる。
fn retry_edit<'a>(
    c: &Connection,
    before: &Tags,
    edit: &Edit,
    resume: impl FnOnce() -> io::Result<Transaction<'a>>,
) -> io::Result<(Transaction<'a>, Option<Retried>)> {
    let paths = match edit {
        Edit::Add(_, Some(targets)) | Edit::Assign(_, targets, _) | Edit::Toggle(_, targets) => {
            targets.clone().paths()
        }
        Edit::Set(path, _) => vec![path.clone()],
        Edit::SetTagged(selected, _) => selected.paths(),
        Edit::Add(_, None) | Edit::Update(..) | Edit::Remove(..) => return Ok((resume()?, None)),
        _ => return Err(invalid()),
    };
    let affected = paths.iter().map(|p| key(p)).collect();
    let assignments = |db: &Connection| {
        // 新しい定義の ID はトランザクション内で初めて決まる。
        if matches!(edit, Edit::Add(..)) {
            return Ok(Assignments::new());
        }
        snapshot(db, before, None, &affected, |id| match edit {
            Edit::Assign(target, ..) | Edit::Toggle(target, _) => *target == id,
            Edit::Set(_, changes) | Edit::SetTagged(_, changes) => changes.contains_key(&id),
            _ => false,
        })
    };
    // 親ごと入れ替わった場合も検出する。タグ結果では一覧取得時の ID も再確認する。
    #[derive(PartialEq)]
    enum Identity {
        Root(Version),
        Item(TransferSource),
    }
    let inspect = || {
        let mut parents = ParentCache::default();
        paths
            .iter()
            .map(|path| {
                if path.parent().is_none() {
                    return Version::read(path).map(Identity::Root);
                }
                TransferSource::capture(path, &mut parents)
                    .map(Identity::Item)
                    .ok_or_else(|| io::Error::other("選択内容を確認してください"))
            })
            .collect::<io::Result<Vec<_>>>()
    };
    let identities = inspect()?;
    let original = assignments(c)?;
    let tx = resume()?;
    if assignments(&tx)? != original {
        return Err(conflict());
    }
    // 確定直前の照合から COMMIT までだけ移動・削除を防ぐ。本文は開かない。
    let files = paths
        .iter()
        .map(|path| {
            OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES.0)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
                .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
                .open(path)
        })
        .collect::<io::Result<Vec<_>>>()?;
    if identities != inspect()? {
        return Err(io::Error::other("選択内容を確認してください"));
    }
    check_selection(edit)?;
    Ok((
        tx,
        Some(Retried {
            _files: files,
            database_unchanged: false,
        }),
    ))
}

pub(super) fn begin<'a>(
    c: &'a mut Connection,
    before: &Tags,
    edit: &Edit,
    pause: impl FnOnce(),
    mut wait_if_idle: impl FnMut(Duration, bool) -> bool,
) -> io::Result<(Transaction<'a>, Option<Retried>)> {
    let movement = match edit {
        Edit::Moved(steps, forward) => Some((steps, *forward)),
        Edit::Transferred(steps, _) => Some((steps, true)),
        _ => None,
    };
    // 通常の busy_timeout の内側で待機が終わると、競合した事実を検出できない。
    // 履歴で確認できない移動は、後から同名の項目を根拠に再試行しない。
    let retryable = movement.map_or(!matches!(edit, Edit::Rename(..)), |(steps, forward)| {
        !before.paths.is_empty()
            && steps.iter().any(|s| {
                if !s.moves_tags() {
                    return false;
                }
                let (from, to) = s.paths(forward);
                let old = key(from);
                from != to
                    && before
                        .paths
                        .range(old.clone()..)
                        .next()
                        .is_some_and(|(path, _)| path.starts_with(&old))
            })
    });
    let timeout: u32 = c
        .pragma_query_value(None, "busy_timeout", |row| row.get(0))
        .map_err(db)?;
    let timeout = Duration::from_millis(timeout.into());
    // 失敗した接続を再利用するため共有参照で開始する。呼び出し元では接続を
    // 排他借用し、BEGIN に成功した後のエラーや COMMIT は再実行しない。
    let mut baseline = None;
    let mut attempt = |record_version: bool| {
        c.busy_timeout(Duration::ZERO)?;
        if record_version {
            // 競合を検出した直後に相手が COMMIT する場合も見落とさないよう、
            // 再試行可能な移動の最初の BEGIN より前に一度だけ記録する。
            baseline = data_version(c);
        }
        let tx = Transaction::new_unchecked(c, TransactionBehavior::Immediate);
        c.busy_timeout(timeout)?;
        tx
    };
    let started = Instant::now();
    let first = match attempt(retryable && movement.is_some()) {
        Ok(tx) => return Ok((tx, None)),
        Err(e) if retryable && busy(&e) => e,
        Err(e) => return Err(db(e)),
    };
    // WPF と同じ30秒を上限にする。SQLite 内で数秒ブロックすると終了要求に
    // 応じられないため、通常の待機中も延長中も保存スレッド側で短く待つ。
    let resume = |initial: Duration| {
        pause();
        let remaining = || Duration::from_secs(30).saturating_sub(started.elapsed());
        loop {
            match attempt(false) {
                Ok(tx) => return Ok(tx),
                Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {
                    let interval = remaining().min(Duration::from_millis(125));
                    if interval.is_zero()
                        || !wait_if_idle(interval, started.elapsed() < initial)
                        || remaining().is_zero()
                    {
                        return Err(db(e));
                    }
                }
                Err(e) => return Err(db(e)),
            }
        }
    };
    let Some((steps, forward)) = movement else {
        return retry_edit(c, before, edit, || resume(timeout));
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
        let Some(destination) = moves.destination(old, path) else {
            continue;
        };
        // Shell が移動した親に加えて子の完了も通知する場合がある。確認済みの
        // 親から辿って同じ移動先になる子だけを扱い、採番などで異なる先は推測しない。
        let Some((root, step)) = old
            .ancestors()
            .find_map(|p| verified.get(p).map(|&s| (p, s)))
        else {
            return Err(db(first));
        };
        let mut to = step.paths(forward).1.to_path_buf();
        if step.paths(forward).0 == to || (root != old && !step.moves_directory()) {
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
        if to != destination {
            return Err(db(first));
        }
        targets.insert(root, step);
        affected.insert(old.clone());
        affected.insert(key(&to));
    }
    if targets.is_empty() {
        return Err(db(first));
    }
    let assignments = |db: &Connection| snapshot(db, before, Some(&moves), &affected, |_| true);
    let original = assignments(c)?;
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
    let tx = resume(timeout.saturating_mul(2))?;
    if assignments(&tx)? != original {
        return Err(conflict());
    }
    let (current, files) = inspect()?;
    if current != versions {
        return Err(conflict());
    }
    let database_unchanged = baseline.is_some() && baseline == data_version(&tx);
    Ok((
        tx,
        Some(Retried {
            _files: files,
            database_unchanged,
        }),
    ))
}

#[cfg(test)]
mod tests;
