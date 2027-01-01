//! アドレスの展開と候補検索。UI から独立させ、列挙は各画面のワーカーに任せる。
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};
pub struct Suggestion {
    pub text: String,
    pub name: String,
    pub file: bool,
}

pub fn unquote(text: &str) -> &str {
    text.trim().trim_matches('"')
}

pub fn resolve(base: Option<&Path>, value: &str) -> Option<PathBuf> {
    let value = unquote(value);
    if value.is_empty() {
        return None;
    }
    if fast_explorer::navigation::virtual_place(Path::new(value)).is_some() {
        return Some(value.into());
    }
    let mut expanded = OsString::new();
    let mut rest = value;
    while let Some((left, right)) = rest.split_once('%') {
        let Some((key, tail)) = right.split_once('%') else {
            break;
        };
        expanded.push(left);
        expanded.push(std::env::var_os(key).unwrap_or_else(|| format!("%{key}%").into()));
        rest = tail;
    }
    expanded.push(rest);
    let path = PathBuf::from(expanded);
    let path = if path.is_absolute() {
        path
    } else {
        let base = base?;
        if let Some(value) = path.to_str()
            && value.as_bytes().get(1) == Some(&b':')
        {
            if !base
                .to_str()?
                .get(..2)?
                .eq_ignore_ascii_case(value.get(..2)?)
            {
                return None;
            }
            base.join(value.get(2..)?)
        } else {
            base.join(path)
        }
    };
    std::path::absolute(path).ok()
}

pub fn suggestions(
    base: Option<&Path>,
    text: &str,
    prefix: &str,
    cancel: impl Fn() -> bool,
) -> Vec<Suggestion> {
    let clean = unquote(text);
    let split = clean.rfind(['\\', '/']).map_or_else(
        || {
            if clean.as_bytes().get(1) == Some(&b':') {
                2
            } else {
                0
            }
        },
        |i| i + 1,
    );
    let (parent, part) = clean.split_at(split);
    let Some(folder) = (if parent.is_empty() {
        base.map(Path::to_owned)
    } else {
        resolve(base, parent)
    }) else {
        return Vec::new();
    };
    // サーバー名の入力途中に共有を探しに行かない。確定後に一覧側で取得する。
    if parent == r"\\" || fast_explorer::navigation::virtual_place(&folder).is_some() {
        return Vec::new();
    }
    let Ok(dir) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let part = part.to_lowercase();
    let mut found = Vec::<((bool, String), Suggestion)>::new();
    let directories_only = matches!(
        prefix
            .trim()
            .trim_start_matches('/')
            .to_ascii_lowercase()
            .as_str(),
        "cd" | "newtab"
    );
    // フォルダーを優先し、候補は最大10件だけ保持する。再帰検索はしない。
    for row in dir.flatten() {
        if cancel() {
            return Vec::new();
        }
        let Some(name) = row.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let key = name.to_lowercase();
        if !key.starts_with(&part) {
            continue;
        }
        let Ok(info) = row.file_type() else { continue };
        let file = !info.is_dir();
        if file && directories_only {
            continue;
        }
        let key = (file, key);
        let i = found.partition_point(|(other, _)| other < &key);
        if i >= 10 {
            continue;
        }
        let path = row.path();
        let Some(path) = path.to_str() else { continue };
        let end = if file { "" } else { "\\" };
        let value = if path.contains(' ') || text.starts_with('"') {
            format!("\"{path}{end}\"")
        } else {
            format!("{path}{end}")
        };
        found.insert(
            i,
            (
                key,
                Suggestion {
                    text: format!("{prefix}{value}"),
                    name,
                    file,
                },
            ),
        );
        found.truncate(10);
    }
    found.into_iter().map(|(_, c)| c).collect()
}
