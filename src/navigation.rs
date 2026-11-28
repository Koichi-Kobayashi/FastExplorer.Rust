//! タブの移動履歴と、古い読み込み結果を見分ける番号を管理する。

use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct History {
    entries: Vec<PathBuf>,
    cursor: usize,
}

impl History {
    pub fn current(&self) -> Option<&Path> {
        self.entries.get(self.cursor).map(PathBuf::as_path)
    }

    pub fn visit(&mut self, path: PathBuf) {
        if self.current() == Some(&path) {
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
#[derive(Clone, Copy, Default)]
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
