//! タブの移動履歴と、古い読み込み結果を見分ける番号を管理する。

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

/// パンくずの表示名と、その項目を押したときに開くフォルダー。
pub struct Breadcrumb {
    pub label: String,
    pub path: PathBuf,
}

pub fn breadcrumbs(path: &Path) -> Vec<Breadcrumb> {
    let mut items: Vec<_> = path
        .ancestors()
        .take_while(|parent| parent.has_root())
        .map(|parent| Breadcrumb {
            label: parent
                .file_name()
                .unwrap_or(parent.as_os_str())
                .to_string_lossy()
                .into_owned(),
            path: parent.to_owned(),
        })
        .collect();
    items.reverse();

    // 同名の階層だけを区別し、実際のパスは元のPathBufから取得する。
    let mut used: HashSet<_> = items.iter().map(|item| item.label.clone()).collect();
    let mut seen = HashSet::new();
    for (index, item) in items.iter_mut().enumerate() {
        if seen.insert(item.label.clone()) {
            continue;
        }
        let mut suffix = format!("（階層{}）", index + 1);
        while !used.insert(format!("{}{suffix}", item.label)) {
            suffix.push('·');
        }
        item.label.push_str(&suffix);
    }
    items
}

#[derive(Default)]
pub struct History {
    entries: Vec<PathBuf>,
    cursor: usize,
}

impl History {
    // 履歴の空パスは仮想的なホームを表す。ファイル操作に渡す current() では
    // ホームを必ず None にし、誤ってプロセスの作業フォルダーを操作しないようにする。
    pub fn current(&self) -> Option<&Path> {
        self.location().filter(|p| !p.as_os_str().is_empty())
    }

    pub fn is_home(&self) -> bool {
        self.location().is_some_and(|p| p.as_os_str().is_empty())
    }

    pub fn location(&self) -> Option<&Path> {
        self.entries.get(self.cursor).map(PathBuf::as_path)
    }

    pub fn visit(&mut self, path: PathBuf) {
        if self.location() == Some(&path) {
            return;
        }
        // 「戻る」の後で別のフォルダーを開いたら、元の「進む」の履歴を消す。
        self.entries.truncate(self.cursor + 1);
        self.entries.push(path);
        self.cursor = self.entries.len() - 1;
    }

    pub fn back(&self) -> Option<&Path> {
        self.cursor
            .checked_sub(1)
            .and_then(|i| self.entries.get(i))
            .map(PathBuf::as_path)
    }

    pub fn forward(&self) -> Option<&Path> {
        self.entries.get(self.cursor + 1).map(PathBuf::as_path)
    }

    pub fn step(&mut self, direction: Direction) {
        match direction {
            Direction::Back if self.back().is_some() => self.cursor -= 1,
            Direction::Forward if self.forward().is_some() => self.cursor += 1,
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
pub enum Direction {
    Back,
    Forward,
}

/// 新しい処理を始めるたびに番号を進める。最新の番号と一致する結果だけを受け取る。
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub struct Generation(u64);

impl Generation {
    pub fn advance(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }

    pub fn accepts(self, ticket: u64) -> bool {
        self.0 == ticket
    }
}
