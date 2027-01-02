//! data.db を読み取る共通処理。接続先の選択・初期化・書き込みは呼び出し側で行う。
use crate::interop::file::invalid;
use rusqlite::{Connection, OptionalExtension};
use std::{
    io,
    path::{Path, PathBuf},
};

pub(crate) fn db(e: rusqlite::Error) -> io::Error {
    io::Error::other(e)
}
// WPF の GetTaggedItemsAsync と同じく、引用符や Win32 で無効な C0 だけを除去。
// 絵文字をつなぐ U+200D は有効。拡張パスの末尾空白とルートの区切りは残す。
pub(crate) fn stored_path(raw: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    let path = if raw.starts_with(r"\\?\") {
        raw
    } else {
        raw.trim().trim_matches('"')
    };
    let mut result = if path.bytes().any(|b| b < b' ' || b == b'/') {
        Cow::Owned(
            path.chars()
                .filter(|c| *c >= ' ')
                .map(|c| if c == '/' { '\\' } else { c })
                .collect::<String>(),
        )
    } else {
        Cow::Borrowed(path)
    };
    if result.ends_with('\\') && Path::new(result.as_ref()).parent().is_some() {
        let len = result.trim_end_matches('\\').len();
        result.to_mut().truncate(len);
    }
    result
}

pub(crate) fn ordinal(a: &str, b: &str) -> std::cmp::Ordering {
    let a: Vec<_> = a.encode_utf16().collect();
    let b: Vec<_> = b.encode_utf16().collect();
    let result = unsafe { windows::Win32::Globalization::CompareStringOrdinal(&a, &b, true) };
    result.0.cmp(&2)
}

pub(crate) fn register(c: &Connection) -> io::Result<()> {
    for name in ["WINDOWS_PATH", "ORDINAL_NOCASE"] {
        c.create_collation(name, ordinal).map_err(db)?;
    }
    // 旧データの解除時だけ明示的に使う。WPF の照合順序・テーブル・索引は変えない。
    c.create_collation("TAG_PATH", |a, b| ordinal(&stored_path(a), &stored_path(b)))
        .map_err(db)?;
    Ok(())
}

pub(crate) fn version(c: &Connection) -> io::Result<bool> {
    // 2回の問い合わせの間に他方が初期化を完了すると、正しい DB も未知と誤判定してしまう。
    let (meta, any): (bool, bool) = c
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='meta'),
                EXISTS(SELECT 1 FROM sqlite_master WHERE type='table')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(db)?;
    if !meta {
        return if any { Err(invalid()) } else { Ok(false) };
    }
    let v: Option<String> = c
        .query_row(
            "SELECT value FROM meta WHERE key='schema_version'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db)?;
    if v.as_deref() != Some("1") {
        return Err(invalid());
    }
    Ok(true)
}

// WPF の個人用タグはパスも含めて取得しない。
pub(crate) fn assignments(
    c: &Connection,
    mut assign: impl FnMut(u64, PathBuf) -> io::Result<()>,
) -> io::Result<bool> {
    let mut aliases = false;
    let mut stmt = c.prepare(
        "SELECT a.path,t.tag_key_id FROM tag_assignments a JOIN tags t USING(tag_id) WHERE t.owner IS NULL",
    ).map_err(db)?;
    let mut rows = stmt.query([]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let raw: String = row.get(0).map_err(db)?;
        let cleaned = stored_path(&raw);
        aliases |= cleaned != raw;
        let path = PathBuf::from(cleaned.as_ref());
        if path.is_absolute() {
            assign(
                u64::try_from(row.get::<_, i64>(1).map_err(db)?).map_err(|_| invalid())?,
                path,
            )?;
        }
    }
    Ok(aliases)
}
