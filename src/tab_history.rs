//! フォルダーの「戻る・進む」とは独立した、タブを選んだ順番の記録。
//! タブの位置は閉じたり並べ替えたりすると変わるので、変化しないIDを使う。
use fast_explorer::navigation::Direction;

pub struct TabHistory {
    ids: Vec<u64>,
    cursor: usize,
}

impl TabHistory {
    pub fn new(id: u64) -> Self {
        Self {
            ids: vec![id],
            cursor: 0,
        }
    }

    pub fn peek(&self, direction: Direction) -> Option<u64> {
        let index = match direction {
            Direction::Back => self.cursor.checked_sub(1)?,
            Direction::Forward => self.cursor + 1,
        };
        self.ids.get(index).copied()
    }

    pub fn step(&mut self, direction: Direction) {
        if self.peek(direction).is_some() {
            match direction {
                Direction::Back => self.cursor -= 1,
                Direction::Forward => self.cursor += 1,
            }
        }
    }

    pub fn select(&mut self, id: u64) {
        if self.ids[self.cursor] == id {
            return;
        }
        self.ids.truncate(self.cursor + 1);
        self.ids.push(id);
        if self.ids.len() > 100 {
            self.ids.remove(0);
        }
        self.cursor = self.ids.len() - 1;
    }

    pub fn close(&mut self, id: u64, selected: u64) {
        // 過去と未来の両方から閉じたタブを取り除く。現在位置が消えたときは
        // 代わりに選ばれたタブをそこに置き、「進む」の履歴をできるだけ残す。
        let mut future = self.ids.split_off(self.cursor + 1);
        self.ids.retain(|&item| item != id);
        future.retain(|&item| item != id);
        self.ids.push(selected);
        self.ids.dedup();
        self.cursor = self.ids.len() - 1;
        self.ids.append(&mut future);
        self.ids.dedup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Direction::*;
    #[test]
    fn branch_close_and_step() {
        let mut h = TabHistory::new(1);
        for id in [2, 3, 2, 4] {
            h.select(id)
        }
        h.step(Back);
        h.close(2, 3);
        assert_eq!(h.peek(Back), Some(1));
        assert_eq!(h.peek(Forward), Some(4));
        h.step(Forward);
        h.step(Back);
        h.select(5);
        assert_eq!(h.peek(Forward), None);
        h.close(3, 5);
        assert_eq!(h.peek(Back), Some(1));
        h.close(1, 5);
        assert_eq!(h.peek(Back), None);
    }
    #[test]
    fn limit_counts_current_and_skips_repeated_selections() {
        let mut h = TabHistory::new(0);
        for id in 1..=110 {
            h.select(id);
            h.select(id)
        }
        assert_eq!(h.ids.len(), 100);
        for _ in 0..100 {
            h.step(Back);
        }
        assert_eq!(h.peek(Back), None);
        assert_eq!(h.peek(Forward), Some(12));
    }
}
