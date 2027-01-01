//! 通常版と同じ TagsText の順序。ファイル本体やタグの割り当てを複製しない。
use crate::gui::profile::Library;
use fast_explorer::entries::{self, Entry, Sort};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

#[derive(Default)]
pub(super) struct Tags(Vec<(String, Arc<Vec<PathBuf>>)>);

// 非表示のタブが変更前の割り当てを保持しないよう、比較には弱参照だけを使う。
#[derive(Default, Clone)]
pub(super) struct Stamp(Vec<(String, Weak<Vec<PathBuf>>)>);

impl Stamp {
    pub(super) fn matches(&self, source: &Library) -> bool {
        self.0.len() == source.tags.len()
            && self
                .0
                .iter()
                .zip(&source.tags)
                .all(|((text, last), (key, paths))| {
                    text == source.tag_label(key) && last.as_ptr() == Arc::as_ptr(paths)
                })
    }
}

impl Tags {
    pub(super) fn capture(source: &Library) -> Self {
        Self(
            source
                .tags
                .iter()
                .map(|(key, paths)| (source.tag_label(key).to_owned(), paths.clone()))
                .collect(),
        )
    }

    pub(super) fn stamp(&self) -> Stamp {
        Stamp(
            self.0
                .iter()
                .map(|(text, paths)| (text.clone(), Arc::downgrade(paths)))
                .collect(),
        )
    }

    pub(super) fn sort(
        &self,
        rows: &[Entry],
        parent: &Path,
        sort: Sort,
        cancelled: impl Fn() -> bool,
    ) -> Vec<usize> {
        // 描画と同じキー順で表示名を結合し、比較のたびに全タグを調べずに済むようにする。
        let mut names = HashMap::new();
        for (label, paths) in &self.0 {
            for path in paths.iter() {
                if cancelled() {
                    return Vec::new();
                }
                if path.parent() == Some(parent)
                    && let Some(name) = path.file_name()
                {
                    let value = names.entry(name).or_insert_with(String::new);
                    if !value.is_empty() {
                        value.push_str(", ");
                    }
                    value.push_str(label);
                }
            }
        }
        if names.is_empty() {
            return entries::sort_indices(rows, sort);
        }
        let mut keys = Vec::with_capacity(rows.len());
        for row in rows {
            if cancelled() {
                return Vec::new();
            }
            keys.push(
                names
                    .get(row.name.as_os_str())
                    .map(|s| crate::interop::file::upper(s).encode_utf16().collect())
                    .unwrap_or_default(),
            );
        }
        entries::sort_indices_with_tags(rows, sort, &keys)
    }
}
